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

use std::path::Path;

use machine::{
    Failure, Fakes, Root,
    synthetic::{Connection, Disk, Machine},
};

use super::*;
use crate::share::tests::{
    DRIVE, HOST, LABEL, SERIAL, SERVER, SHARE, USER, UUID, data, hash, machine, records,
};

/// The place and the drive of a record, with names of its own.
fn recorded(model: &str, data: &Path) -> (PlaceInfo, DriveInfo) {
    let record = records().remove("stick-quick").expect("the record").info;
    let mut place = record.place;
    place.label = Some(LABEL.to_owned());
    place.path = format!("/run/media/{USER}/{LABEL}");
    place.folder = Some(format!("/{SHARE}"));
    place.identity = PlaceIdentity::FileSystem(UUID.to_owned());
    let mut drive = record.drive.expect("its drive");
    drive.transport = Transport::Usb;
    drive.id.model = Some(model.to_owned());
    drive.id.serial_hash = hash(data);
    drive.is_hash_of_one_serial = true;
    (place, drive)
}

fn model_on(computer: &Computer, model: &str, data: &Path) -> Model {
    let (place, drive) = recorded(model, data);
    Model::of(&place, Some(&drive), computer)
}

fn known(model: &str) -> Model {
    Model::Known(model.to_owned())
}

const PRIVATE: Model = Model::LeftOut(LeftOut::Private);
const UNSURE: Model = Model::LeftOut(LeftOut::Unsure);

#[test]
fn an_ordinary_model_is_whole() {
    let data = data();
    for there in [DRIVE, "Another Drive"] {
        let computer = Computer::read(&machine(there).root(), data.path());
        for model in [
            DRIVE,
            "Samsung SSD 990 PRO 4TB",
            "WDC  WD20EZAZ-00G",
            "Ultra Fit",
        ] {
            assert_eq!(model_on(&computer, model, data.path()), known(model));
        }
        assert_eq!(
            model_on(&computer, "  Acme\u{1b}[1m\n ", data.path()),
            known("Acme[1m")
        );
        let long = "Fast ".repeat(20);
        assert_eq!(
            model_on(&computer, &long, data.path()),
            known(long[..64].trim_end())
        );
        assert_eq!(model_on(&computer, " \n", data.path()), Model::Nameless);
    }
}

#[test]
fn a_private_name_in_the_model_leaves_it_out() {
    let data = data();
    let mut without_drives = Machine::new();
    without_drives.file("/proc/sys/kernel/hostname", HOST);
    without_drives.file("/proc/self/status", "Uid:\t1000\t1000\t1000\t1000\n");
    without_drives.file(
        "/etc/passwd",
        format!("{USER}:x:1000:1000::/home/{USER}:/bin/sh\n"),
    );
    for machine in [machine(DRIVE), without_drives] {
        let computer = Computer::read(&machine.root(), data.path());
        let swapped = |name: &str| -> String {
            let swap = |character: char| {
                if character.is_lowercase() {
                    character.to_ascii_uppercase()
                } else {
                    character.to_ascii_lowercase()
                }
            };
            name.chars().map(swap).collect()
        };
        for name in [HOST, USER, LABEL, SHARE, SERIAL, UUID] {
            for written in [name.to_owned(), swapped(name)] {
                for model in [
                    written.clone(),
                    format!("Acme {written} 1TB"),
                    format!("Acme-{written}"),
                    // Beyond what is shown it does not count, and before that it does even when it is cut.
                    format!("{}{written}", "x ".repeat(4)),
                ] {
                    let found = model_on(&computer, &model, data.path());
                    assert_eq!(found, PRIVATE, "{model}");
                }
            }
        }
    }
}

/// The server and the label of a place that this computer does not have any more are in the record.
#[test]
fn the_names_of_an_old_record_are_looked_for() {
    let data = data();
    let computer = Computer::read(&machine(DRIVE).root(), data.path());
    let (mut place, mut drive) = recorded("x", data.path());
    place.identity = PlaceIdentity::Mount {
        source: format!("//{SERVER}/old"),
        mount_point: "/mnt/attic".to_owned(),
    };
    for (model, expected) in [
        (SERVER, PRIVATE),
        ("Driftwood Disk", PRIVATE),
        ("Attic 2TB", PRIVATE),
        ("Acme 2TB", known("Acme 2TB")),
        // A folder that every system has is no name.
        ("Media Drive", known("Media Drive")),
    ] {
        drive.id.model = Some(model.to_owned());
        assert_eq!(
            Model::of(&place, Some(&drive), &computer),
            expected,
            "{model}"
        );
    }
}

/// Each part of what a model is compared with is missing in turn.
#[test]
fn without_everything_to_compare_with_the_model_is_left_out() {
    let data = data();
    let base = tempfile::tempdir().expect("a directory");
    let built = machine(DRIVE).build_in(base.path()).expect("the files");
    let on = |root: &Root, data: &Path| Computer::read(root, data);
    // The control: with all of it the model is given.
    let whole = on(&built, data.path());
    assert_eq!(model_on(&whole, DRIVE, data.path()), known(DRIVE));

    let mut with_serial = Vec::new();
    files_with(base.path(), SERIAL, &mut with_serial);
    assert!(
        !with_serial.is_empty(),
        "the computer has the serial number"
    );
    let mut hidden: Vec<String> = [
        "/proc/sys/kernel/hostname",
        "/proc/self/status",
        "/etc/passwd",
    ]
    .map(str::to_owned)
    .into();
    hidden.extend(with_serial.iter().map(|path| {
        let below = path.strip_prefix(base.path()).expect("it is below");
        format!("/{}", below.display())
    }));
    for path in hidden {
        let fakes = Fakes::new().failure(&path, Failure::Denied);
        let computer = on(&Root::live_with(base.path(), fakes), data.path());
        assert_eq!(model_on(&computer, DRIVE, data.path()), UNSURE, "{path}");
    }

    let no_key = tempfile::tempdir().expect("a directory");
    let computer = on(&built, no_key.path());
    assert_eq!(model_on(&computer, DRIVE, data.path()), UNSURE);
}

fn files_with(folder: &Path, text: &str, found: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
        let path = entry.path();
        let kind = entry.file_type().expect("its kind");
        if kind.is_dir() {
            files_with(&path, text, found);
        } else if kind.is_file()
            && std::fs::read(&path)
                .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(text))
        {
            found.push(path);
        }
    }
}

/// A record that has no hash does not say whether the drive has a serial number: the drive does, while it is there.
#[test]
fn without_a_hash_the_drive_has_to_be_there() {
    let data = data();
    let with_drive = |serial| {
        let mut machine = Machine::new();
        machine.file("/proc/sys/kernel/hostname", HOST);
        machine.file("/proc/self/status", "Uid:\t1000\t1000\t1000\t1000\n");
        machine.file(
            "/etc/passwd",
            format!("{USER}:x:1000:1000::/home/{USER}:/bin/sh\n"),
        );
        machine.disk(&Disk {
            model: DRIVE,
            serial,
            bytes: 1_000_000_000_000,
            connection: Connection::Usb {
                speed: 5_000,
                port: 5_000,
            },
            partitions: 1,
            from_windows: false,
        });
        machine.root()
    };
    for (serial, expected) in [("", known(DRIVE)), (SERIAL, UNSURE)] {
        let root = with_drive(serial);
        let computer = Computer::read(&root, data.path());
        let (place, mut drive) = recorded(DRIVE, data.path());
        drive.id.serial_hash = None;
        let there = computer.drives.as_ref().expect("the drives")[0].clone();
        drive.size = there.size;
        assert_eq!(
            Model::of(&place, Some(&drive), &computer),
            expected,
            "{serial:?}"
        );
        // One that is not there says nothing.
        drive.id.model = Some("Acme Gone 2TB".to_owned());
        assert_eq!(Model::of(&place, Some(&drive), &computer), UNSURE);
    }
}

/// The hash of a drive in a USB enclosure can cover two serial numbers, or one and the place in the enclosure. Neither of
/// them can be found by it, so its drive has to be there.
#[test]
fn a_hash_of_several_parts_needs_its_drive() {
    let data = data();
    let key = known_identity_key(data.path()).expect("it can be read");
    let key = key.expect("a key");
    let away = Computer::read(&machine("Another Drive").root(), data.path());
    for parts in [
        "DOCK-0001\nKEEL-0002".to_owned(),
        "KEEL-0002\n0:0:1".to_owned(),
    ] {
        for model in ["Acme KEEL-0002", "KEEL-0002", DRIVE] {
            let (place, mut drive) = recorded(model, data.path());
            drive.id.serial_hash = key.hash(&parts);
            drive.is_hash_of_one_serial = false;
            assert_eq!(Model::of(&place, Some(&drive), &away), UNSURE, "{model}");
            // Only a USB drive has more than one.
            drive.transport = Transport::Sata;
            assert_eq!(Model::of(&place, Some(&drive), &away), known(model));
        }
    }
    // The control: the hash of one alone finds it.
    let (place, mut drive) = recorded("Acme KEEL-0002", data.path());
    drive.id.serial_hash = key.hash("KEEL-0002");
    assert_eq!(Model::of(&place, Some(&drive), &away), PRIVATE);

    // A record from before this was kept says nothing of it, and its drive does.
    let there = Computer::read(&machine(DRIVE).root(), data.path());
    let (place, mut drive) = recorded(DRIVE, data.path());
    drive.is_hash_of_one_serial = false;
    assert_eq!(Model::of(&place, Some(&drive), &there), known(DRIVE));
    assert_eq!(Model::of(&place, Some(&drive), &away), UNSURE);
}

/// The name that a computer had once is known to nobody. On a drive whose model can be anything it does not come out. On
/// one of the kinds that have a model it does: that is the exception that the documents name.
#[test]
fn an_old_name_of_the_computer_comes_out_on_a_real_drive_alone() {
    let data = data();
    let computer = Computer::read(&machine(DRIVE).root(), data.path());
    let old = "oldname-vm disk";
    let (place, mut drive) = recorded(old, data.path());
    for (transport, expected) in [
        (Transport::Virtio, Model::LeftOut(LeftOut::Kind)),
        (Transport::Other, Model::LeftOut(LeftOut::Kind)),
        (Transport::Usb, known(old)),
        (Transport::Sata, known(old)),
        (Transport::Nvme, known(old)),
        (Transport::Mmc, known(old)),
    ] {
        drive.transport = transport;
        let found = Model::of(&place, Some(&drive), &computer);
        assert_eq!(found, expected, "{transport:?}");
    }
}

#[test]
fn a_short_name_is_found_as_a_word_alone() {
    assert!(holds_name("Acme ana 1TB", "ana"));
    assert!(!holds_name("Banana 1TB", "ana"));
    assert!(holds_name("my-pc-disk", "my.pc"));
    assert!(holds_name("xkelpforestx", HOST));
    assert!(!holds_name(DRIVE, ""));
    assert!(!holds_name("Acme - 1TB", "/"));
}
