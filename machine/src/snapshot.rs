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

//! Everything the readers say about a machine at one moment.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    Reading, Root,
    counters::{self, Counters},
    drives::{self, Drive},
    load::{self, CpuTimes},
    places::{self, Place},
    power::{self, PowerSource},
    reading::read_string,
};

/// Where the kernel gives its release.
const KERNEL: &str = "/proc/sys/kernel/osrelease";

/// What the readers say about a machine.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    /// Whether the machine is seen from inside a Flatpak sandbox.
    pub flatpak: bool,
    /// The release of the kernel.
    pub kernel: Reading<String>,
    /// The application's own storage, as the caller names it.
    pub own_storage: String,
    /// The places a test can run in, or could.
    pub places: Reading<Vec<Place>>,
    /// The drives of the computer.
    pub drives: Reading<Vec<Drive>>,
    /// The counters of each of the drives, by its name.
    pub counters: BTreeMap<String, Reading<Counters>>,
    /// What the computer runs on.
    pub power: Reading<PowerSource>,
    /// The counters of the processor.
    pub load: Reading<CpuTimes>,
}

impl Snapshot {
    /// Reads the machine through `root`. `own_storage` is the directory where the application keeps
    /// its data.
    #[must_use]
    pub fn read(root: &Root, own_storage: &str) -> Self {
        let drives = drives::read(root);
        let names = drives.value().into_iter().flatten();
        Self {
            counters: counters::read_each(root, names.map(|drive| drive.name.as_str())),
            power: power::read(root),
            load: load::read(root),
            flatpak: root.is_flatpak(),
            kernel: read_string(root, KERNEL),
            own_storage: own_storage.to_owned(),
            places: places::read(root, own_storage),
            drives,
        }
    }
}
