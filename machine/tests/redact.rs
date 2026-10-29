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

//! Each kind of private value is replaced, the same way everywhere, and nothing else is.

use machine::{
    identity::Identity,
    redact::{Mapping, Redactor},
};

fn redactor() -> Redactor {
    let mut identity = Identity::default();
    identity.set_host("my-tower");
    identity.add_login("alexandra");
    identity.add_home("/data/homes/sasha");
    Redactor::new(&identity, Mapping::default())
}

/// The file `path` redacted on its own.
fn redacted(path: &str, contents: impl AsRef<[u8]>) -> Vec<u8> {
    let mut redactor = redactor();
    redactor.learn_path(path);
    redactor.learn_contents(path, contents.as_ref());
    redactor.contents(path, contents.as_ref())
}

fn redacted_text(path: &str, contents: &str) -> String {
    String::from_utf8(redacted(path, contents)).unwrap_or_else(|error| panic!("not text: {error}"))
}

#[test]
fn serial_attributes_are_replaced() {
    for name in ["serial", "wwid", "eui", "nguid", "device/cid"] {
        let path = format!("/sys/block/nvme0n1/{name}");
        assert_eq!(
            redacted_text(&path, "S7KGNX0W12  \n"),
            "REDACTED-SERIAL-1  \n",
            "{name}"
        );
    }
    assert_eq!(
        redacted_text(
            "/sys/block/nvme0n1/uuid",
            "0a1b2c3d-1111-4222-8333-444455556666\n"
        ),
        "REDACTED-UUID-1\n"
    );
}

#[test]
fn a_filler_is_kept() {
    let path = "/sys/devices/pci0000:00/usb1/serial";
    for filler in ["0000000000\n", "None\n", "\n", "0000:00:14.0\n"] {
        assert_eq!(redacted_text(path, filler), filler);
    }
}

#[test]
fn the_pages_of_a_drive_keep_no_identifier() {
    let serial = redacted(
        "/sys/block/sda/device/vpd_pg80",
        b"\x00\x80\x00\x0a  A1B2C3D4",
    );
    assert_eq!(serial, b"\x00\x80\x00\x11REDACTED-SERIAL-1");
    let names = redacted(
        "/sys/block/sda/device/vpd_pg83",
        b"\x00\x83\x00\x02\x50\x01",
    );
    assert_eq!(names, b"\x00\x83\x00\x00");

    let mut page = vec![b'x'; 572];
    page[1] = 0x89;
    page[114..154].copy_from_slice(b"aSDnsi kDSSHD23000G                     ");
    let ata = redacted("/sys/block/sda/device/vpd_pg89", &page);
    assert_eq!(ata.len(), page.len());
    assert_eq!(ata[..60], page[..60], "the header");
    assert_eq!(ata[114..154], page[114..154], "the model");
    assert!(
        ata[60..114]
            .iter()
            .chain(&ata[154..])
            .all(|byte| *byte == 0)
    );
}

#[test]
fn a_udev_file_keeps_only_what_is_read() {
    let data = "S:disk/by-id/ata-Disk_A1B2C3D4\nE:ID_MODEL=Disk\nE:ID_SERIAL=Disk_A1B2C3D4\n\
                E:ID_SERIAL_SHORT=A1B2C3D4\nE:ID_WWN=0x5001b448b1a2c3d4\nE:ID_FS_UUID=1A2B-3C4D\n\
                E:ID_FS_LABEL=Holiday\nE:ID_PART_ENTRY_UUID=0a1b2c3d-1111-4222-8333-444455556666\n\
                E:ID_PART_ENTRY_TYPE=ebd0a0a2-b9e5-4433-87c0-68b6b72699c7\n";
    assert_eq!(
        redacted_text("/run/udev/data/b8:1", data),
        "E:ID_MODEL=Disk\nE:ID_SERIAL_SHORT=REDACTED-SERIAL-1\nE:ID_FS_UUID=REDACTED-UUID-1\n\
         E:ID_FS_LABEL=Holiday\nE:ID_PART_ENTRY_TYPE=ebd0a0a2-b9e5-4433-87c0-68b6b72699c7\n"
    );
}

#[test]
fn the_mount_table_keeps_no_name_and_no_option_of_a_user() {
    let table = "\
40 22 8:1 / /run/media/alexandra/My\\040Disk rw shared:1 - vfat /dev/sda1 rw,uid=1000
41 22 0:50 / /home/sasha rw - cifs //nas/films rw,username=alexandra,password=x,addr=192.0.2.7
42 22 0:51 / /mnt/nas rw - nfs4 nas:/export/films rw,vers=4.2
43 22 0:52 /@alexandra /mnt/my-tower rw - btrfs /dev/mapper/my--tower-home rw,subvol=/@alexandra
44 22 0:53 / /var/x rw - overlay overlay ro,lowerdir=/a:/b
45 22 0:54 /0123456789abcdef0123456789abcdef01234567 /x rw - ext4 /dev/sdb1 rw
";
    assert_eq!(
        redacted_text("/proc/self/mountinfo", table),
        "\
40 22 8:1 / /run/media/USER/My\\040Disk rw shared:1 - vfat /dev/sda1 rw
41 22 0:50 / /home/USER rw - cifs //REDACTED-SERVER-1/REDACTED-SHARE-1 rw
42 22 0:51 / /mnt/REDACTED-SERVER-1 rw - nfs4 REDACTED-SERVER-1:/REDACTED-SHARE-2 rw
43 22 0:52 /@USER /mnt/redacted-host rw - btrfs /dev/mapper/redacted--host-home rw,subvol=/@USER
44 22 0:53 / /var/REDACTED-PATH-1 rw - overlay overlay ro
45 22 0:54 /REDACTED-ID-1 /x rw - ext4 /dev/sdb1 rw
"
    );
}

#[test]
fn device_mapper_keeps_its_owner_and_its_relations() {
    let uuid = "0a1b2c3d-1111-4222-8333-444455556666";
    let mut redactor = redactor();
    let files = [
        ("/run/udev/data/b8:2", format!("E:ID_FS_UUID={uuid}\n")),
        (
            "/sys/block/dm-0/dm/uuid",
            format!("CRYPT-LUKS2-{}-luks-{uuid}\n", uuid.replace('-', "")),
        ),
        ("/sys/block/dm-0/dm/name", format!("luks-{uuid}\n")),
        (
            "/sys/block/dm-1/dm/uuid",
            format!("LVM-{}\n", "Ab3dEf9h".repeat(8)),
        ),
        ("/sys/block/dm-1/dm/name", "my--tower-root\n".to_owned()),
    ];
    for (path, contents) in &files {
        redactor.learn_contents(path, contents.as_bytes());
    }
    let texts = files.map(|(path, contents)| {
        String::from_utf8(redactor.contents(path, contents.as_bytes())).expect("text")
    });
    assert_eq!(
        texts,
        [
            "E:ID_FS_UUID=REDACTED-UUID-1\n",
            "CRYPT-LUKS2-REDACTED-UUID-1-luks-REDACTED-UUID-1\n",
            "luks-REDACTED-UUID-1\n",
            "LVM-REDACTED-UUID-2\n",
            "redacted--host-root\n",
        ]
    );
}

#[test]
fn names_are_left_alone_where_the_kernel_chooses_the_words() {
    let mut identity = Identity::default();
    identity.add_login("block");
    identity.set_host("data");
    let redactor = Redactor::new(&identity, Mapping::default());
    for path in ["/sys/block/sda", "/run/udev/data/b8:1"] {
        assert_eq!(redactor.text(path), path);
    }
    assert_eq!(
        redactor.text("/media/block/data"),
        "/media/USER/redacted-host"
    );
    let model = redactor.contents("/sys/block/sda/device/model", b"data block\n");
    assert_eq!(model, b"data block\n");
}

#[test]
fn a_private_directory_name_is_replaced_in_paths() {
    let path = "/sys/fs/btrfs/0a1b2c3d-1111-4222-8333-444455556666/devices";
    let mut redactor = redactor();
    redactor.learn_path(path);
    assert_eq!(redactor.text(path), "/sys/fs/btrfs/REDACTED-UUID-1/devices");
}

#[test]
fn a_short_value_is_replaced_as_a_whole_word_only() {
    let mut redactor = redactor();
    redactor.learn_contents("/sys/block/sda/device/serial", b"A1B2\n");
    assert_eq!(
        redactor.text("/media/A1B2/XA1B2"),
        "/media/REDACTED-SERIAL-1/XA1B2"
    );
}

#[test]
fn a_mapping_continues_in_the_next_capture() {
    let mut first = redactor();
    first.learn_contents("/sys/block/sda/serial", b"FIRST-0001");
    first.learn_contents("/sys/block/sdb/serial", b"SECOND-0002");
    let mapping = first.into_mapping();
    assert!(!format!("{mapping:?}").contains("FIRST"), "{mapping:?}");

    let mut second = Redactor::new(&Identity::default(), mapping);
    second.learn_contents("/sys/block/sdb/serial", b"SECOND-0002");
    second.learn_contents("/sys/block/sdc/serial", b"THIRD-0003");
    assert_eq!(
        second.text("SECOND-0002 THIRD-0003"),
        "REDACTED-SERIAL-2 REDACTED-SERIAL-3"
    );
}

#[test]
fn a_file_that_is_not_text_is_never_kept_as_it_is() {
    let serial = redacted("/sys/block/sda/device/serial", b"A1B2C3\xff\n");
    assert_eq!(serial, [0xFF]);
    let udev = redacted(
        "/run/udev/data/b8:1",
        b"E:ID_FS_LABEL=Caf\xe9\nE:ID_WWN=0x5001\nE:ID_FS_TYPE=vfat\n",
    );
    assert_eq!(udev, b"E:ID_FS_TYPE=vfat\n");
    let mounts = redacted(
        "/proc/self/mountinfo",
        b"40 22 8:1 / /media/Caf\xe9 rw - vfat /dev/sda1 rw\n\
          41 22 8:2 / /media/alexandra rw - cifs //nas/x rw,username=alexandra\n",
    );
    assert_eq!(
        String::from_utf8_lossy(&mounts),
        "41 22 8:2 / /media/USER rw - cifs //REDACTED-SERVER-1/REDACTED-SHARE-1 rw\n"
    );
}

#[test]
fn the_server_of_every_form_of_share_is_replaced() {
    for source in ["someone@nas:", "nas:films", "nas:/films", "//nas/films"] {
        let table = format!("41 22 0:50 / /mnt/nas rw - fuse.sshfs {source} rw\n");
        let redacted = redacted_text("/proc/self/mountinfo", &table);
        assert!(redacted.contains(" /mnt/REDACTED-SERVER-1 "), "{redacted}");
        assert!(!redacted.contains("nas"), "{redacted}");
    }
}

#[test]
fn what_is_installed_is_replaced_in_mounts_that_are_no_place() {
    let table = "\
22 1 8:2 / / rw - ext4 /dev/sda2 rw
23 22 0:20 / /sys/kernel/debug rw - debugfs debugfs rw
24 22 8:3 / /boot/efi rw - vfat /dev/sda3 rw
25 22 0:21 / /run rw - tmpfs tmpfs rw
26 25 0:22 / /run/media rw - tmpfs tmpfs rw
50 25 0:4 net:[1] /run/docker/netns/690fbb59c961 rw - nsfs nsfs rw
51 22 0:5 / /var/lib/docker/overlay2/8e0ypou0r6bynq0r1/merged rw - overlay overlay rw
52 22 8:1 / /media/690fbb59c962 rw - ext4 /dev/sda1 rw
53 22 7:1 / /snap/firefox/70 ro - squashfs /dev/loop1 ro
54 25 0:21 /snapd/ns /run/snapd/ns rw - tmpfs tmpfs rw
55 26 8:17 /snapd/ns /run/media/disk rw - ext4 /dev/sdb1 rw
";
    let redacted = redacted_text("/proc/self/mountinfo", table);
    assert_eq!(
        redacted,
        "\
22 1 8:2 / / rw - ext4 /dev/sda2 rw
23 22 0:20 / /sys/kernel/debug rw - debugfs debugfs rw
24 22 8:3 / /boot/efi rw - vfat /dev/sda3 rw
25 22 0:21 / /run rw - tmpfs tmpfs rw
26 25 0:22 / /run/media rw - tmpfs tmpfs rw
50 25 0:4 net:[1] /run/REDACTED-PATH-1/REDACTED-PATH-2/REDACTED-PATH-3 rw - nsfs nsfs rw
51 22 0:5 / /var/REDACTED-PATH-4/REDACTED-PATH-5/REDACTED-PATH-6/REDACTED-PATH-7/REDACTED-PATH-8 rw - overlay overlay rw
52 22 8:1 / /media/690fbb59c962 rw - ext4 /dev/sda1 rw
53 22 7:1 / /snap/REDACTED-PATH-9/REDACTED-PATH-10 ro - squashfs /dev/loop1 ro
54 25 0:21 /REDACTED-PATH-13/REDACTED-PATH-14 /run/REDACTED-PATH-11/REDACTED-PATH-12 rw - tmpfs tmpfs rw
55 26 8:17 /snapd/ns /run/media/disk rw - ext4 /dev/sdb1 rw
"
    );
}

#[test]
fn a_dataset_is_replaced_wherever_it_is_named() {
    let table = "\
30 1 0:30 / / ro - zfs boot/ROOT/25 ro
31 30 0:31 / /mnt/tank rw - zfs tank rw
32 31 0:32 / /mnt/tank/wiki rw - zfs tank/wiki rw
33 32 0:33 / /mnt/tank/wiki/my\\040db rw - zfs tank/wiki/my\\040db rw
";
    let path = "/proc/self/mountinfo";
    let mut first = redactor();
    first.learn_contents(path, table.as_bytes());
    let redacted = first.contents(path, table.as_bytes());
    assert_eq!(
        String::from_utf8_lossy(&redacted),
        "\
30 1 0:30 / / ro - zfs boot/REDACTED-DATASET-1/REDACTED-DATASET-2 ro
31 30 0:31 / /mnt/REDACTED-DATASET-4 rw - zfs REDACTED-DATASET-3 rw
32 31 0:32 / /mnt/REDACTED-DATASET-4/REDACTED-DATASET-6 rw - zfs REDACTED-DATASET-3/REDACTED-DATASET-5 rw
33 32 0:33 / /mnt/REDACTED-DATASET-4/REDACTED-DATASET-6/REDACTED-DATASET-8 rw - zfs REDACTED-DATASET-3/REDACTED-DATASET-5/REDACTED-DATASET-7 rw
"
    );
    // In a probed path, in the label udev gives a drive of the pool, and in the next capture.
    let mut second = Redactor::new(&Identity::default(), first.into_mapping());
    second.learn_mapped();
    assert_eq!(
        second.text("/mnt/tank/wiki/my db"),
        "/mnt/REDACTED-DATASET-4/REDACTED-DATASET-6/REDACTED-DATASET-8"
    );
    assert_eq!(
        second.contents("/run/udev/data/b8:1", b"E:ID_FS_LABEL=tank\n"),
        b"E:ID_FS_LABEL=REDACTED-DATASET-3\n"
    );
}

#[test]
fn a_pool_that_is_not_mounted_is_replaced_in_the_labels_of_its_drives() {
    let table = "31 1 0:31 / /wiki rw - zfs tank/apps/wiki rw\n";
    let mut redactor = redactor();
    redactor.learn_contents("/proc/self/mountinfo", table.as_bytes());
    assert_eq!(
        String::from_utf8_lossy(&redactor.contents("/proc/self/mountinfo", table.as_bytes())),
        "31 1 0:31 / /REDACTED-DATASET-4 rw - zfs REDACTED-DATASET-1/REDACTED-DATASET-2/REDACTED-DATASET-3 rw\n"
    );
    assert_eq!(
        redactor.contents("/run/udev/data/b8:1", b"E:ID_FS_LABEL=tank\n"),
        b"E:ID_FS_LABEL=REDACTED-DATASET-1\n"
    );
    assert_eq!(
        redactor.text("tank/apps"),
        "REDACTED-DATASET-1/REDACTED-DATASET-2"
    );
}

#[test]
fn the_first_folder_of_a_dataset_is_kept_only_when_every_system_has_it() {
    let table = "\
31 1 0:31 / /tank rw - zfs tank rw
32 31 0:32 / /tank/wiki rw - zfs tank/wiki rw
33 1 0:33 / /home rw - zfs tank/home rw
";
    let mut redactor = redactor();
    redactor.learn_contents("/proc/self/mountinfo", table.as_bytes());
    assert_eq!(
        String::from_utf8_lossy(&redactor.contents("/proc/self/mountinfo", table.as_bytes())),
        "\
31 1 0:31 / /REDACTED-DATASET-2 rw - zfs REDACTED-DATASET-1 rw
32 31 0:32 / /REDACTED-DATASET-2/REDACTED-DATASET-4 rw - zfs REDACTED-DATASET-1/REDACTED-DATASET-3 rw
33 1 0:33 / /home rw - zfs REDACTED-DATASET-1/REDACTED-DATASET-5 rw
"
    );
}
