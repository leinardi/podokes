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

//! A made-up machine is read as a real one is.

use machine::{
    Reading, Snapshot,
    drives::{Behind, Layer, NotOneDrive, Transport, Use},
    links::{Hint, PcieGeneration, PcieLink},
    places::{self, Kind, Obstacle, PlaceIdentity},
    synthetic::{Connection, Disk, Machine, On, Volume},
};

const OWN_STORAGE: &str = "/home/alex/podokes";

fn disk(connection: Connection) -> Disk {
    Disk {
        model: "Some Drive",
        serial: "made-up",
        bytes: 1_000_204_886_016,
        connection,
        partitions: 2,
        from_windows: false,
    }
}

fn volume(point: &str, on: On) -> Volume {
    Volume {
        point: point.to_owned(),
        file_system: "ext4",
        on,
        label: None,
        uuid: None,
        total: 1_000,
        free: 400,
        is_read_only: false,
        is_writable: true,
    }
}

const fn partition(disk: usize, is_encrypted: bool) -> On {
    On::Partition {
        disk,
        number: 1,
        is_encrypted,
    }
}

fn machine() -> Machine {
    let link = |generation| PcieLink {
        generation,
        lanes: 4,
    };
    let mut machine = Machine::new();
    machine.disk(&disk(Connection::Nvme {
        drive: link(PcieGeneration::Gen4),
        slot: link(PcieGeneration::Gen3),
    }));
    machine.disk(&disk(Connection::Usb {
        speed: 5_000,
        port: 10_000,
    }));
    machine.disk(&Disk {
        from_windows: true,
        ..disk(Connection::Sata)
    });
    machine.mount(&volume("/", partition(0, true)));
    machine.mount(&Volume {
        file_system: "btrfs",
        label: Some("Backup"),
        uuid: None,
        ..volume("/run/media/alex/My Backup", partition(1, false))
    });
    machine.mount(&Volume {
        file_system: "zfs",
        is_read_only: true,
        ..volume("/tank", On::Elsewhere("tank"))
    });
    machine.folder_on(OWN_STORAGE, "/");
    machine
}

#[test]
fn a_synthetic_machine_has_its_drives_and_places() {
    let snapshot = Snapshot::read(&machine().root(), OWN_STORAGE);
    let drives = snapshot.drives.value().expect("the drives");
    let facts: Vec<_> = drives
        .iter()
        .map(|drive| {
            (
                drive.name.as_str(),
                drive.transport,
                drive.in_use,
                drive.from_windows,
            )
        })
        .collect();
    assert_eq!(
        facts,
        [
            ("nvme0n1", Transport::Nvme, Use::Mounted, false),
            ("sdb", Transport::Usb, Use::Mounted, false),
            ("sdc", Transport::Sata, Use::NotSeen, true),
        ]
    );
    for drive in drives {
        assert_eq!(drive.model, Reading::Value("Some Drive".to_owned()));
        assert_eq!(drive.size, Reading::Value(1_000_204_886_016));
        assert_eq!(drive.partitions, 2);
    }
    assert!(matches!(drives[0].hint, Some(Hint::SlotLimitsDrive { .. })));
    assert_eq!(
        drives[1].hint,
        Some(Hint::PortAllowsMore {
            speed: 5_000,
            port: 10_000
        })
    );

    let places = snapshot.places.value().expect("the places");
    let paths: Vec<&str> = places.iter().map(|place| place.path.as_str()).collect();
    assert_eq!(
        paths,
        [OWN_STORAGE, "/", "/run/media/alex/My Backup", "/tank"]
    );
    let mounts: Vec<_> = places
        .iter()
        .map(|place| place.mount.value().expect("the facts of a mount"))
        .collect();
    let encrypted = Behind::Drive {
        name: "nvme0n1".to_owned(),
        layers: vec![
            Layer::Encrypted("luks-1".to_owned()),
            Layer::Partition("nvme0n1p1".to_owned()),
        ],
    };
    assert_eq!((&mounts[0].behind, mounts[0].obstacle), (&encrypted, None));
    assert_eq!(mounts[2].label.as_deref(), Some("Backup"));
    assert!(matches!(&mounts[2].behind, Behind::Drive { name, .. } if name == "sdb"));
    assert!(matches!(mounts[2].identity, PlaceIdentity::FileSystem(_)));
    assert_eq!(mounts[3].behind, Behind::NotOneDrive(NotOneDrive::Zfs));
    assert_eq!(
        (mounts[3].kind, mounts[3].obstacle),
        (Kind::Zfs, Some(Obstacle::ReadOnly))
    );
}

#[test]
fn a_folder_that_was_picked_has_the_facts_of_its_mount() {
    let mut machine = machine();
    let folder = "/run/media/alex/My Backup/Projects";
    machine.folder_on(folder, "/run/media/alex/My Backup");
    let root = machine.root();
    let place = places::read_folder(&root, folder);
    let place = place.value().expect("the folder is there");
    assert_eq!((place.path.as_str(), place.is_own_storage), (folder, false));
    let mount = place.mount.value().expect("the facts of its mount");
    assert_eq!(mount.mount_point, "/run/media/alex/My Backup");
    assert_eq!(mount.obstacle, None);
    // What is not there has no facts of the mount above it.
    assert_eq!(places::read_folder(&root, "/tank/gone").value(), None);
}

/// What is built on disk is read as what is in memory, but for the IDs of the mounts that were asked for.
#[test]
fn a_machine_on_disk_is_the_one_in_memory() {
    let machine = |before| {
        let mut machine = Machine::new();
        machine.number_mounts_after(before);
        machine.disk(&disk(Connection::Usb {
            speed: 480,
            port: 5_000,
        }));
        machine.moved(0, 4_096, 8_192);
        for (number, point) in [(1, "/"), (2, "/media/stick")] {
            let on = On::Partition {
                disk: 0,
                number,
                is_encrypted: false,
            };
            machine.mount(&volume(point, on));
        }
        machine.folder_on(OWN_STORAGE, "/");
        machine
    };
    let base = tempfile::tempdir().unwrap();
    let on_disk = machine(700).build_in(base.path()).unwrap();
    let ids = |snapshot: &Snapshot| -> Vec<u64> {
        let places = snapshot.places.value().unwrap();
        places
            .iter()
            .map(|place| place.mount.value().unwrap().mount_id)
            .collect()
    };
    let (built, kept) = (
        Snapshot::read(&on_disk, OWN_STORAGE),
        Snapshot::read(&machine(700).root(), OWN_STORAGE),
    );
    assert_eq!(built.places, kept.places);
    assert_eq!(built.drives, kept.drives);
    assert_eq!(ids(&built).iter().max(), Some(&702));
    let moved = |root| *machine::counters::read(root, "sda").value().unwrap();
    assert_eq!(moved(&on_disk).written_bytes, 8_192);
}
