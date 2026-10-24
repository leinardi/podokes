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

//! The data files of udev, `/run/udev/data`.

/// Where udev keeps what it knows about each device.
pub(crate) const DATA: &str = "/run/udev/data/";

/// The type of a partition: a GUID (GPT) or a number (MBR) that is the same on every computer.
pub(crate) const PARTITION_TYPE: &str = "ID_PART_ENTRY_TYPE";
/// The model of a drive.
pub(crate) const MODEL: &str = "ID_MODEL";

/// The properties the readers use, and so the only ones a recording keeps.
pub(crate) const PROPERTIES: [&str; 8] = [
    "ID_BUS",
    "ID_FS_LABEL",
    "ID_FS_TYPE",
    "ID_FS_UUID",
    MODEL,
    PARTITION_TYPE,
    "ID_PART_TABLE_TYPE",
    "ID_SERIAL_SHORT",
];

/// The name and the value of a property line, `E:NAME=value`.
pub(crate) fn property(line: &str) -> Option<(&str, &str)> {
    line.strip_prefix("E:")?.split_once('=')
}
