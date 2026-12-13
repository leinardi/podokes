// Copyright 2026 Roberto Leinardi.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! The drives of hand-built machines, and the one behind each filesystem. No tree has a `/dev`, as the
//! sandbox has none of the host's.

use machine::{
    Failure, Fakes, Reading, Reason, Root, Space,
    drives::{self, Behind, Drive, IdentityKey, Layer, NotOneDrive, Transport, Use},
    places,
    test_util::Tree,
};

const MOUNTINFO: &str = "/proc/self/mountinfo";
const NVME: &str = "/sys/devices/pci0000:00/0000:00:01.1/0000:01:00.0/nvme/nvme0/nvme0n1";
const SATA: &str = "/sys/devices/pci0000:00/0000:00:01.3/ata6/host5/target5:0:0/5:0:0:0/block/sda";
const USB: &str = "/sys/devices/pci0000:00/0000:00:08.1/usb4/4-2/4-2:1.0/host6/target6:0:0/6:0:0:0/\
                   block/sdb";
const UUID: &str = "0a1b2c3d-1111-4222-8333-444455556666";

/// Adds the block device at `directory` with `number`, and the links to it.
fn add_device(tree: &Tree, directory: &str, number: &str) {
    let name = directory.rsplit('/').next().unwrap_or_default();
    let below = directory.trim_start_matches("/sys/");
    tree.file(&format!("{directory}/dev"), format!("{number}\n"))
        .link(
            &format!("/sys/class/block/{name}"),
            &format!("../../{below}"),
        )
        .link(
            &format!("/sys/dev/block/{number}"),
            &format!("../../{below}"),
        );
}

/// Adds the disk at `directory`, of 1 MiB, with a partition for each of `partitions`.
fn add_disk(tree: &Tree, directory: &str, number: &str, partitions: &[(&str, &str)]) {
    let name = directory.rsplit('/').next().unwrap_or_default();
    add_device(tree, directory, number);
    tree.file(&format!("{directory}/size"), "2048\n")
        .file(&format!("{directory}/removable"), "0\n")
        .file(&format!("{directory}/queue/rotational"), "1\n")
        .dir(&format!("{directory}/slaves"))
        .dir(&format!("{directory}/holders"))
        .link(
            &format!("/sys/block/{name}"),
            &directory.replacen("/sys", "..", 1),
        );
    for (index, (partition, number)) in partitions.iter().enumerate() {
        let directory = format!("{directory}/{partition}");
        add_device(tree, &directory, number);
        tree.file(
            &format!("{directory}/partition"),
            format!("{}\n", index + 1),
        )
        .dir(&format!("{directory}/holders"));
    }
}

/// Adds the device-mapper device `dm-<minor>` made of the devices at `members`.
fn add_mapped(tree: &Tree, minor: u32, name: &str, uuid: &str, members: &[&str]) {
    let directory = format!("/sys/devices/virtual/block/dm-{minor}");
    add_device(tree, &directory, &format!("252:{minor}"));
    tree.file(&format!("{directory}/dm/name"), format!("{name}\n"))
        .file(&format!("{directory}/dm/uuid"), format!("{uuid}\n"))
        .file(&format!("{directory}/size"), "2048\n")
        .dir(&format!("{directory}/slaves"))
        .link(
            &format!("/sys/block/dm-{minor}"),
            &format!("../devices/virtual/block/dm-{minor}"),
        );
    for member in members {
        let own = member.rsplit('/').next().unwrap_or_default();
        tree.link(&format!("{directory}/slaves/{own}"), member)
            .link(&format!("{member}/holders/dm-{minor}"), &directory);
    }
}

/// Adds what the kernel says of a Btrfs filesystem: its `devices`, and for each member of `devinfo`
/// whether it is missing.
fn add_btrfs(tree: &Tree, devices: &[&str], members: &[&str]) {
    let directory = format!("/sys/fs/btrfs/{UUID}");
    tree.dir(&format!("{directory}/devices"));
    tree.dir("/sys/fs/btrfs/features");
    for device in devices {
        let name = device.rsplit('/').next().unwrap_or_default();
        tree.link(&format!("{directory}/devices/{name}"), device);
    }
    for (index, missing) in members.iter().enumerate() {
        tree.file(
            &format!("{directory}/devinfo/{}/missing", index + 1),
            format!("{missing}\n"),
        );
    }
}

/// The machine with one filesystem mounted at `/mnt/disk`: `number` type source.
fn mounted(tree: &Tree, number: &str, file_system: &str, source: &str) -> Root {
    let line = format!("40 1 {number} / /mnt/disk rw - {file_system} {source} rw\n");
    let space = Space {
        total: 1,
        free: 1,
        available: 1,
        read_only: false,
    };
    let fakes = Fakes::new()
        .fresh(MOUNTINFO, [Ok(line)])
        .mount_ids("/mnt/disk", [Ok(40)])
        .space("/mnt/disk", [Ok(space)])
        .writable("/mnt/disk", [Ok(true)])
        .failure(
            &format!("/sys/fs/btrfs/{UUID}/devinfo/9/missing"),
            Failure::Denied,
        );
    Root::live_with(tree.path(), fakes)
}

/// What is behind the filesystem mounted at `/mnt/disk`.
fn behind(tree: &Tree, number: &str, file_system: &str, source: &str) -> Behind {
    let root = mounted(tree, number, file_system, source);
    places::read(&root, "/none")
        .value()
        .and_then(|places| places.iter().find(|place| place.path == "/mnt/disk"))
        .and_then(|place| place.mount.value())
        .map_or_else(|| panic!("no facts"), |mount| mount.behind.clone())
}

fn drive(name: &str, layers: &[Layer]) -> Behind {
    Behind::Drive {
        name: name.to_owned(),
        layers: layers.to_vec(),
    }
}

fn partition(name: &str) -> Layer {
    Layer::Partition(name.to_owned())
}

/// The only drive of the machine.
fn only_drive(root: &Root) -> Drive {
    let drives = drives::read(root);
    match drives.value().map(Vec::as_slice) {
        Some([drive]) => drive.clone(),
        Some(_) | None => panic!("not one drive: {drives:?}"),
    }
}

#[test]
fn an_encrypted_volume_leads_to_its_drive() {
    let tree = Tree::new();
    add_disk(&tree, NVME, "259:0", &[("nvme0n1p3", "259:3")]);
    let partition_path = format!("{NVME}/nvme0n1p3");
    add_mapped(
        &tree,
        0,
        "cryptlvm",
        "CRYPT-LUKS2-x-cryptlvm",
        &[&partition_path],
    );
    let crypt = "/sys/devices/virtual/block/dm-0";
    add_mapped(&tree, 1, "vg-home", "LVM-x", &[crypt]);
    assert_eq!(
        behind(&tree, "252:1", "ext4", "/dev/mapper/vg-home"),
        drive(
            "nvme0n1",
            &[
                Layer::LogicalVolume("vg-home".to_owned()),
                Layer::Encrypted("cryptlvm".to_owned()),
                partition("nvme0n1p3"),
            ]
        )
    );
}

#[test]
fn a_partition_and_a_whole_disk_lead_to_their_drive() {
    for (directory, name) in [(NVME, "nvme0n1"), (SATA, "sda"), (USB, "sdb")] {
        let tree = Tree::new();
        let part = format!("{name}1");
        add_disk(&tree, directory, "8:0", &[(&part, "8:1")]);
        assert_eq!(
            behind(&tree, "8:1", "ext4", "/dev/x"),
            drive(name, &[partition(&part)])
        );
        assert_eq!(behind(&tree, "8:0", "vfat", "/dev/x"), drive(name, &[]));
    }
}

#[test]
fn a_volume_on_two_drives_is_not_on_one() {
    let tree = Tree::new();
    add_disk(&tree, NVME, "259:0", &[]);
    add_disk(&tree, SATA, "8:0", &[]);
    add_mapped(&tree, 1, "vg-films", "LVM-x", &[NVME, SATA]);
    let several = NotOneDrive::Several(vec!["nvme0n1".to_owned(), "sda".to_owned()]);
    assert_eq!(
        behind(&tree, "252:1", "ext4", "/dev/mapper/vg-films"),
        Behind::NotOneDrive(several)
    );
    // Two partitions of one drive are on one.
    let tree = Tree::new();
    add_disk(&tree, SATA, "8:0", &[("sda1", "8:1"), ("sda2", "8:2")]);
    let parts = [format!("{SATA}/sda1"), format!("{SATA}/sda2")];
    add_mapped(&tree, 1, "vg-films", "LVM-x", &[&parts[0], &parts[1]]);
    let Behind::Drive { name, .. } = behind(&tree, "252:1", "ext4", "/dev/mapper/vg-films") else {
        panic!("one drive");
    };
    assert_eq!(name, "sda");
}

#[test]
fn an_array_is_never_one_drive() {
    let tree = Tree::new();
    add_disk(&tree, SATA, "8:0", &[]);
    let array = "/sys/devices/virtual/block/md0";
    add_device(&tree, array, "9:0");
    tree.dir(&format!("{array}/md"))
        .link(&format!("{array}/slaves/sda"), SATA);
    assert_eq!(
        behind(&tree, "9:0", "ext4", "/dev/md0"),
        Behind::NotOneDrive(NotOneDrive::Several(vec!["sda".to_owned()]))
    );
}

#[test]
fn what_is_no_drive_says_what_it_is() {
    let tree = Tree::new();
    let not = |what| Behind::NotOneDrive(what);
    assert_eq!(
        behind(&tree, "0:50", "cifs", "//nas/films"),
        not(NotOneDrive::Network)
    );
    assert_eq!(
        behind(&tree, "0:51", "zfs", "tank/films"),
        not(NotOneDrive::Zfs)
    );

    let image = "/sys/devices/virtual/block/loop3";
    add_device(&tree, image, "7:3");
    tree.dir(&format!("{image}/slaves"));
    assert_eq!(
        behind(&tree, "7:3", "ext4", "/dev/loop3"),
        not(NotOneDrive::Loop)
    );
    // Also below an encrypted volume in a file.
    add_mapped(&tree, 4, "vault", "CRYPT-LUKS2-x-vault", &[image]);
    assert_eq!(
        behind(&tree, "252:4", "ext4", "/dev/mapper/vault"),
        not(NotOneDrive::Loop)
    );

    let memory = "/sys/devices/virtual/block/zram0";
    add_device(&tree, memory, "251:0");
    tree.dir(&format!("{memory}/slaves"));
    assert_eq!(
        behind(&tree, "251:0", "ext4", "/dev/zram0"),
        not(NotOneDrive::Virtual)
    );
}

#[test]
fn a_device_the_machine_does_not_show_is_unknown() {
    let tree = Tree::new();
    tree.dir("/sys/dev/block");
    assert_eq!(
        behind(&tree, "8:1", "ext4", "/dev/sda1"),
        Behind::Unknown(Reason::NotListed)
    );
    assert_eq!(
        behind(&tree, "0:60", "bcachefs", "/dev/sda1"),
        Behind::Unknown(Reason::NotListed)
    );
}

/// A drive with one partition, mounted as Btrfs with what the kernel says of its members.
fn btrfs_on_partition(devices: &[&str], members: &[&str]) -> Tree {
    let tree = Tree::new();
    add_disk(&tree, USB, "8:16", &[("sdb1", "8:17")]);
    add_disk(&tree, SATA, "8:0", &[("sda1", "8:1")]);
    add_btrfs(&tree, devices, members);
    tree
}

#[test]
fn btrfs_on_one_device_leads_to_its_drive() {
    let member = format!("{USB}/sdb1");
    let tree = btrfs_on_partition(&[&member], &["0"]);
    assert_eq!(
        behind(&tree, "0:45", "btrfs", "/dev/sdb1"),
        drive("sdb", &[partition("sdb1")])
    );

    let tree = Tree::new();
    add_disk(&tree, NVME, "259:0", &[("nvme0n1p2", "259:2")]);
    let part = format!("{NVME}/nvme0n1p2");
    add_mapped(&tree, 0, "luks-home", "CRYPT-LUKS2-x-luks-home", &[&part]);
    add_btrfs(&tree, &["/sys/devices/virtual/block/dm-0"], &["0"]);
    assert_eq!(
        behind(&tree, "0:45", "btrfs", "/dev/mapper/luks-home"),
        drive(
            "nvme0n1",
            &[
                Layer::Encrypted("luks-home".to_owned()),
                partition("nvme0n1p2")
            ]
        )
    );
}

#[test]
fn btrfs_on_two_devices_is_not_on_one() {
    let members = [format!("{SATA}/sda1"), format!("{USB}/sdb1")];
    let tree = btrfs_on_partition(&[&members[0], &members[1]], &["0", "0"]);
    let several = |names: &[&str]| {
        let names = names.iter().map(|name| (*name).to_owned()).collect();
        Behind::NotOneDrive(NotOneDrive::Several(names))
    };
    assert_eq!(
        behind(&tree, "0:45", "btrfs", "/dev/sdb1"),
        several(&["sda", "sdb"])
    );

    // One of the two is gone: the kernel links only the other.
    let tree = btrfs_on_partition(&[&members[1]], &["0", "1"]);
    assert_eq!(
        behind(&tree, "0:45", "btrfs", "/dev/sdb1"),
        several(&["sdb"])
    );
}

#[test]
fn btrfs_without_proof_of_its_members_is_unknown() {
    let member = format!("{USB}/sdb1");
    let other = format!("{SATA}/sda1");
    let unknown = |devices: &[&str], members: &[&str]| {
        let tree = btrfs_on_partition(devices, members);
        match behind(&tree, "0:45", "btrfs", "/dev/sdb1") {
            Behind::Unknown(reason) => reason,
            known @ (Behind::Drive { .. } | Behind::NotOneDrive(_)) => {
                panic!("{devices:?} {members:?}: {known:?}")
            }
        }
    };
    // No devinfo, as before Linux 5.6; its only member missing; no link; the link of another.
    assert_eq!(unknown(&[&member], &[]), Reason::NoSuchFile);
    assert_eq!(unknown(&[&member], &["1"]), Reason::Inconsistent);
    assert_eq!(unknown(&[], &["0"]), Reason::NotListed);
    assert_eq!(unknown(&[&other], &["0"]), Reason::NotListed);

    // A member that may not be read.
    let tree = btrfs_on_partition(&[&member], &[]);
    tree.file(&format!("/sys/fs/btrfs/{UUID}/devinfo/9/missing"), "0\n");
    assert_eq!(
        behind(&tree, "0:45", "btrfs", "/dev/sdb1"),
        Behind::Unknown(Reason::NeedsPrivileges)
    );

    // The sandbox without its permission: nothing of Btrfs at all.
    let tree = Tree::new();
    add_disk(&tree, USB, "8:16", &[("sdb1", "8:17")]);
    assert_eq!(
        behind(&tree, "0:45", "btrfs", "/dev/sdb1"),
        Behind::Unknown(Reason::NoSuchFile)
    );
    // An empty devinfo, and a member that does not say whether it is there.
    let tree = btrfs_on_partition(&[&member], &[]);
    tree.dir(&format!("/sys/fs/btrfs/{UUID}/devinfo"));
    assert_eq!(
        behind(&tree, "0:45", "btrfs", "/dev/sdb1"),
        Behind::Unknown(Reason::Inconsistent)
    );
    tree.dir(&format!("/sys/fs/btrfs/{UUID}/devinfo/1"));
    assert_eq!(
        behind(&tree, "0:45", "btrfs", "/dev/sdb1"),
        Behind::Unknown(Reason::NoSuchFile)
    );
}

/// The ATA information page of a drive with `model`.
fn ata_page(model: &str) -> Vec<u8> {
    let mut page = vec![0_u8; 572];
    let padded = format!("{model:<40}");
    for (pair, place) in padded
        .as_bytes()
        .chunks(2)
        .zip(page[114..154].chunks_mut(2))
    {
        place.copy_from_slice(&[pair[1], pair[0]]);
    }
    page
}

#[test]
fn a_sata_drive_has_its_whole_model() {
    let tree = Tree::new();
    add_disk(&tree, SATA, "8:0", &[("sda1", "8:1")]);
    let device = SATA.replace("/block/sda", "");
    tree.link(&format!("{SATA}/device"), &device)
        .file(&format!("{device}/model"), "SanDisk SDSSDH32\n")
        .file(&format!("{device}/vpd_pg80"), b"\x00\x80\x00\x0a  A1B2C3D4")
        .file(
            &format!("{device}/vpd_pg89"),
            ata_page("SanDisk SDSSDH32000G"),
        );
    let root = Root::live(tree.path());
    let drive = only_drive(&root);
    assert_eq!(
        drive.model,
        Reading::Value("SanDisk SDSSDH32000G".to_owned())
    );
    assert_eq!(drive.transport, Transport::Sata);
    assert!(!drive.is_usb());
    assert_eq!(drive.size, Reading::Value(1024 * 1024));
    assert_eq!(drive.removable, Reading::Value(false));
    assert_eq!(drive.rotational, Reading::Value(true));
    assert_eq!(
        drive.serial.map(|serial| serial.expose().clone()),
        Some("A1B2C3D4".to_owned())
    );

    // Without the page, the name the kernel cut.
    let fakes = Fakes::new().failure(&format!("{device}/vpd_pg89"), Failure::Denied);
    let drive = only_drive(&Root::live_with(tree.path(), fakes));
    assert_eq!(drive.model, Reading::Value("SanDisk SDSSDH32".to_owned()));
}

#[test]
fn a_usb_drive_has_the_serial_number_of_its_device() {
    let tree = Tree::new();
    add_disk(&tree, USB, "8:16", &[]);
    let usb = "/sys/devices/pci0000:00/0000:00:08.1/usb4/4-2";
    let device = USB.replace("/block/sdb", "");
    tree.link(&format!("{USB}/device"), &device)
        .file(&format!("{device}/model"), "Extreme SSD     \n")
        .file(&format!("{usb}/speed"), "5000\n")
        .file(&format!("{usb}/devnum"), "3\n")
        .file(&format!("{usb}/serial"), "31393430\n")
        .file(
            "/sys/devices/pci0000:00/0000:00:08.1/usb4/serial",
            "0000:00:08.1\n",
        );
    let drive = only_drive(&Root::live(tree.path()));
    assert_eq!(drive.transport, Transport::Usb);
    assert!(drive.is_usb());
    assert_eq!(drive.model, Reading::Value("Extreme SSD".to_owned()));
    assert_eq!(
        drive.serial.map(|serial| serial.expose().clone()),
        Some("31393430".to_owned())
    );
}

/// The serial number page of a drive with `serial`.
fn serial_page(serial: &str) -> Vec<u8> {
    let length = u8::try_from(serial.len()).unwrap_or_else(|error| panic!("{serial}: {error}"));
    [&[0, 0x80, 0, length], serial.as_bytes()].concat()
}

/// The drives of a USB enclosure with the serial number `enclosure`: for each unit, the serial number
/// the page of the drive has, if it has the page.
fn enclosure(enclosure: &str, units: &[(u8, Option<&str>)]) -> Vec<Drive> {
    let usb = "/sys/devices/pci0000:00/0000:00:08.1/usb4/4-2";
    let tree = Tree::new();
    tree.file(&format!("{usb}/speed"), "5000\n")
        .file(&format!("{usb}/devnum"), "3\n")
        .file(&format!("{usb}/serial"), format!("{enclosure}\n"));
    for (unit, serial) in units {
        let device = format!("{usb}/4-2:1.0/host6/target6:0:0/6:0:0:{unit}");
        let disk = format!("{device}/block/sd{}", char::from(b'b' + unit));
        add_disk(&tree, &disk, &format!("8:{}", 16 * (unit + 1)), &[]);
        tree.link(&format!("{disk}/device"), &device)
            .file(&format!("{device}/model"), "Disk\n");
        if let Some(serial) = serial {
            tree.file(&format!("{device}/vpd_pg80"), serial_page(serial));
        }
    }
    let drives = drives::read(&Root::live(tree.path()));
    drives.value().cloned().unwrap_or_default()
}

/// The hash of the serial numbers of each of `drives`, with one key.
fn hashes(drives: &[Drive]) -> Vec<Option<String>> {
    let key = IdentityKey::new([1; 32]);
    drives
        .iter()
        .map(|drive| drive.id(&key).serial_hash)
        .collect()
}

#[test]
fn two_drives_of_one_enclosure_are_two() {
    const ENCLOSURE: &str = "31393430";
    // By their own serial numbers; by their units, where the enclosure hides those or says its own.
    for serials in [
        [Some("A1B2C3D4"), Some("A1B2C3D5")],
        [None, None],
        [Some(ENCLOSURE), Some(ENCLOSURE)],
    ] {
        let drives = enclosure(ENCLOSURE, &[(0, serials[0]), (1, serials[1])]);
        let [Some(first), Some(second)] = &hashes(&drives)[..] else {
            panic!("not two hashes: {drives:?}");
        };
        assert_ne!(first, second, "{serials:?}");
    }

    // One after the other in the same bay.
    let first = hashes(&enclosure(ENCLOSURE, &[(0, Some("A1B2C3D4"))]));
    assert_ne!(
        first,
        hashes(&enclosure(ENCLOSURE, &[(0, Some("A1B2C3D5"))]))
    );
    assert_eq!(
        first,
        hashes(&enclosure(ENCLOSURE, &[(0, Some("A1B2C3D4"))]))
    );
    // A unit alone tells no drive from another.
    assert_eq!(hashes(&enclosure("0000", &[(1, None)])), [None]);
}

/// Then a text can be compared with its hash, and otherwise not.
#[test]
fn a_drive_says_whether_one_serial_number_is_all_it_is_known_by() {
    const ENCLOSURE: &str = "31393430";
    let is_one = |unit: (u8, Option<&str>)| {
        let drives = enclosure(ENCLOSURE, &[unit]);
        let alone = IdentityKey::new([1; 32]).hash(ENCLOSURE);
        assert_eq!(
            hashes(&drives) == [alone],
            drives[0].is_known_by_one_serial(),
            "{unit:?}"
        );
        drives[0].is_known_by_one_serial()
    };
    assert!(is_one((0, None)));
    assert!(is_one((0, Some(ENCLOSURE))));
    assert!(!is_one((0, Some("A1B2C3D4"))));
    assert!(!is_one((1, None)));
    assert!(!enclosure("0000", &[(0, None)])[0].is_known_by_one_serial());
}

#[test]
fn a_filler_does_not_hide_a_serial_number() {
    let shown = |drive: &Drive| drive.serial.as_ref().map(|serial| serial.expose().clone());
    let drives = enclosure("000000000000", &[(0, Some("A1B2C3D4"))]);
    assert_eq!(
        drives.iter().map(shown).collect::<Vec<_>>(),
        [Some("A1B2C3D4".to_owned())]
    );

    let tree = Tree::new();
    add_disk(&tree, SATA, "8:0", &[]);
    let device = SATA.replace("/block/sda", "");
    tree.link(&format!("{SATA}/device"), &device)
        .file(&format!("{device}/vpd_pg80"), serial_page("        "))
        .file("/run/udev/data/b8:0", "E:ID_SERIAL_SHORT=A1B2C3D4\n");
    assert_eq!(
        shown(&only_drive(&Root::live(tree.path()))),
        Some("A1B2C3D4".to_owned())
    );
}

#[test]
fn a_sata_drive_of_another_controller_has_its_whole_model() {
    let device = "/sys/devices/pci0000:00/0000:00:06.0/host1/target1:0:0/1:0:0:0";
    let disk = format!("{device}/block/sdq");
    let tree = Tree::new();
    add_disk(&tree, &disk, "65:0", &[]);
    tree.link(&format!("{disk}/device"), device)
        .file(&format!("{device}/model"), "SanDisk SDSSDH32\n")
        .file(
            &format!("{device}/vpd_pg89"),
            ata_page("SanDisk SDSSDH32000G"),
        );
    let drive = only_drive(&Root::live(tree.path()));
    assert_eq!(drive.transport, Transport::Other);
    assert_eq!(
        drive.model,
        Reading::Value("SanDisk SDSSDH32000G".to_owned())
    );
}

#[test]
fn other_drives_are_told_by_where_they_are() {
    let card = "/sys/devices/platform/mmc/mmc_host/mmc0/mmc0:0001/block/mmcblk0";
    let machine = "/sys/devices/pci0000:00/0000:00:05.0/virtio2/block/vda";
    let several_paths = "/sys/devices/virtual/nvme-subsystem/nvme-subsys0/nvme1n1";
    for (directory, transport) in [
        (card, Transport::Mmc),
        (machine, Transport::Virtio),
        (several_paths, Transport::Nvme),
        (
            "/sys/devices/pci0000:00/0000:00:06.0/host1/block/sdq",
            Transport::Other,
        ),
    ] {
        let tree = Tree::new();
        add_disk(&tree, directory, "179:0", &[]);
        tree.file("/run/udev/data/b179:0", "E:ID_MODEL=From_udev\n");
        let drive = only_drive(&Root::live(tree.path()));
        assert_eq!(drive.transport, transport);
        assert_eq!(drive.model, Reading::Value("From_udev".to_owned()));
        assert!(drive.serial.is_none());
    }
}

#[test]
fn what_is_no_drive_is_not_listed() {
    let tree = Tree::new();
    add_disk(&tree, NVME, "259:0", &[]);
    add_disk(&tree, "/sys/devices/virtual/block/loop0", "7:0", &[]);
    add_disk(
        &tree,
        "/sys/devices/pci0000:00/ata1/host0/block/sr0",
        "11:0",
        &[],
    );
    add_disk(
        &tree,
        "/sys/devices/platform/mmc0/block/mmcblk0boot0",
        "179:8",
        &[],
    );
    let hidden = "/sys/devices/pci0000:00/0000:00:02.0/nvme/nvme1/nvme1c1n1";
    add_disk(&tree, hidden, "259:9", &[]);
    tree.file(&format!("{hidden}/hidden"), "1\n");
    add_mapped(&tree, 0, "vg-home", "LVM-x", &[NVME]);
    let empty_reader = "/sys/devices/pci0000:00/usb1/1-2/host7/block/sdz";
    add_disk(&tree, empty_reader, "65:0", &[]);
    tree.file(&format!("{empty_reader}/size"), "0\n");
    assert_eq!(only_drive(&Root::live(tree.path())).name, "nvme0n1");
}

#[test]
fn an_unmounted_drive_says_what_is_on_it() {
    let tree = Tree::new();
    let parts = [
        ("sda1", "8:1"),
        ("sda2", "8:2"),
        ("sda3", "8:3"),
        ("sda4", "8:4"),
    ];
    add_disk(&tree, SATA, "8:0", &parts);
    let basic = "E:ID_PART_ENTRY_TYPE=ebd0a0a2-b9e5-4433-87c0-68b6b72699c7\n";
    tree.file(
        "/run/udev/data/b8:1",
        format!("{basic}E:ID_FS_TYPE=exfat\n"),
    );
    let root = Root::live(tree.path());
    let drive = only_drive(&root);
    assert_eq!((drive.partitions, drive.in_use), (4, Use::NotSeen));
    assert!(
        !drive.from_windows,
        "a shared volume is not from Windows alone"
    );

    for (partition, data) in [
        (
            "8:2",
            "E:ID_PART_ENTRY_TYPE=de94bba4-06d1-4d40-a16a-bfd50179d6ac\n",
        ),
        ("8:3", "E:ID_FS_TYPE=ntfs\n"),
        ("8:0", "E:ID_FS_TYPE=ntfs\n"),
        ("8:4", "E:ID_FS_TYPE=BitLocker\n"),
    ] {
        let path = format!("/run/udev/data/b{partition}");
        tree.file(&path, data);
        assert!(only_drive(&root).from_windows, "{data}");
        tree.file(&path, "");
    }
}

#[test]
fn a_drive_in_use_says_so() {
    let tree = Tree::new();
    add_disk(&tree, SATA, "8:0", &[("sda1", "8:1")]);
    let root = mounted(&tree, "8:1", "ext4", "/dev/sda1");
    assert_eq!(only_drive(&root).in_use, Use::Mounted);

    add_mapped(
        &tree,
        0,
        "vault",
        "CRYPT-LUKS2-x-vault",
        &[&format!("{SATA}/sda1")],
    );
    assert_eq!(only_drive(&Root::live(tree.path())).in_use, Use::Held);
    let root = mounted(&tree, "252:0", "ext4", "/dev/mapper/vault");
    assert_eq!(only_drive(&root).in_use, Use::Mounted);

    // Mounted, though it cannot be told that it is the only drive of the filesystem.
    let root = mounted(&tree, "0:45", "btrfs", "/dev/sda1");
    assert_eq!(only_drive(&root).in_use, Use::Mounted);
}

#[test]
fn a_drive_is_known_by_its_model_and_a_keyed_hash() {
    let tree = Tree::new();
    add_disk(&tree, NVME, "259:0", &[]);
    let device = NVME.replace("/nvme0n1", "");
    tree.link(&format!("{NVME}/device"), &device)
        .file(&format!("{device}/model"), "Disk\n")
        .file(&format!("{device}/serial"), "S7KGNX0W123456      \n");
    let id = |key| only_drive(&Root::live(tree.path())).id(&IdentityKey::new([key; 32]));
    let first = id(1);
    assert_eq!(first, id(1));
    assert_eq!(first.model.as_deref(), Some("Disk"));
    assert_ne!(first.serial_hash, id(2).serial_hash);
    let hash = first
        .serial_hash
        .clone()
        .expect("a serial number has a hash");
    // printf S7KGNX0W123456 | openssl dgst -sha256 -mac HMAC -macopt hexkey:0101...01
    assert_eq!(hash, "128e0788f5223d15dc7efce94d0094fc");

    tree.file(&format!("{device}/serial"), "S7KGNX0W123457\n");
    assert_ne!(id(1).serial_hash, Some(hash));
    let shown = format!("{:?}", only_drive(&Root::live(tree.path())));
    assert!(!shown.contains("S7KG"), "{shown}");
    assert_eq!(
        format!("{:?}", IdentityKey::new([7; 32])),
        "IdentityKey(..)"
    );

    tree.file(&format!("{device}/serial"), "0000000000\n");
    assert_eq!(id(1).serial_hash, None);
}
