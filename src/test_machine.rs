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

use std::path::Path;

use machine::synthetic::{Connection, Disk, Machine, On, Volume};

/// Where the stick is mounted.
pub(crate) const STICK: &str = "/run/media/alex/KINGSTON";
const GB: u64 = 1_000_000_000;

const fn sata(model: &'static str, bytes: u64) -> Disk {
    Disk {
        model,
        serial: model,
        bytes,
        connection: Connection::Sata,
        partitions: 1,
        from_windows: false,
    }
}

const fn partition(disk: usize) -> On {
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

/// The internal drives, with the application's own storage at `own_storage` on the first.
pub(crate) fn computer(own_storage: &Path) -> Machine {
    let mut machine = Machine::new();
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
