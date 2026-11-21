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

//! The machines of the tests, made up: a computer with an internal drive, one from Windows that is not
//! opened, and what is plugged in.

use std::{
    fs,
    path::{Path, PathBuf},
};

use bench::{
    file::{Location, Pending, RunFolder, RunId},
    lock::ActiveRun,
    schedule::Folder,
};
use machine::{
    Root,
    places::read_folder,
    synthetic::{Connection, Disk, Machine, On, Volume},
};

use crate::paths::Paths;

/// Where the stick is mounted.
pub(crate) const STICK: &str = "/run/media/alex/KINGSTON";
const GB: u64 = 1_000_000_000;

pub(crate) const fn sata(model: &'static str, bytes: u64) -> Disk {
    Disk {
        model,
        serial: model,
        bytes,
        connection: Connection::Sata,
        partitions: 1,
        from_windows: false,
    }
}

/// The first partition of `disk`.
pub(crate) const fn partition(disk: usize) -> On {
    On::Partition {
        disk,
        number: 1,
        is_encrypted: false,
    }
}

/// A volume of 500 GB with 100 GB free on `on`.
pub(crate) fn volume(point: &str, on: On) -> Volume {
    Volume {
        point: point.to_owned(),
        file_system: "ext4",
        on,
        label: None,
        uuid: None,
        total: 500 * GB,
        free: 100 * GB,
        is_read_only: false,
        is_writable: true,
    }
}

/// The computer with nothing plugged in.
pub(crate) fn computer(own_storage: &Path) -> Machine {
    computer_on(Machine::new(), own_storage)
}

/// `machine` with the internal drives, and with the application's own storage at `own_storage` on the first.
pub(crate) fn computer_on(mut machine: Machine, own_storage: &Path) -> Machine {
    machine.disk(&sata("Internal", 500 * GB));
    machine.disk(&Disk {
        partitions: 4,
        from_windows: true,
        ..sata("ST2000DM008-2FR102", 2_000 * GB)
    });
    machine.mount(&volume("/", partition(0)));
    machine.folder_on(&own_storage.to_string_lossy(), "/");
    machine
}

/// Plugs a USB stick into `machine`, the computer with nothing else, and mounts it at `point`.
pub(crate) fn plug_in_at(machine: &mut Machine, point: &str) {
    plug_in(machine, false);
    machine.mount(&Volume {
        file_system: "exfat",
        total: 15 * GB,
        free: 10 * GB,
        ..volume(point, partition(2))
    });
}

/// Plugs a USB stick into `machine`, the computer with nothing else. Not mounted yet, it is not opened.
pub(crate) fn plug_in(machine: &mut Machine, is_mounted: bool) {
    machine.disk(&Disk {
        connection: Connection::Usb {
            speed: 480,
            port: 5_000,
        },
        ..sata("DataTraveler 2.0", 16 * GB)
    });
    if is_mounted {
        machine.mount(&Volume {
            file_system: "exfat",
            total: 15 * GB,
            free: 10 * GB,
            ..volume(STICK, partition(2))
        });
    }
}

/// Leaves the folder of a test in the application's own storage of `paths`, as a crash does. The folder is
/// really there, so its mount is the real one.
pub(crate) fn abandon(paths: &Paths) -> PathBuf {
    let place = read_folder(&Root::live("/"), &paths.data.to_string_lossy());
    let mut place = place.value().expect("the temporary directory").clone();
    place.is_own_storage = true;
    let location = Location::of(&place).expect("its mount");
    let run = ActiveRun::acquire(&paths.data).expect("no other run");
    let mut pending = Pending::open(&paths.state, &run).expect("the list");
    let id: RunId = "00112233445566778899aabbccddeeff".parse().expect("an ID");
    let folder = RunFolder::create(&mut pending, location, id).expect("a folder");
    fs::write(folder.file_path(Folder::Drive), [0; 4096]).expect("a test file");
    folder.path()
}
