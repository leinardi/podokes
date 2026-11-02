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

//! What a drive has read and written since it was plugged in, and how long it was busy
//! (`/sys/block/<disk>/stat`).
//!
//! One reading says nothing of a test. Two say how much reached the drive between them, whoever asked
//! for it.

use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{
    reading::{Reading, Reason, read_string},
    root::Root,
};

/// The unit of the counted sectors, whatever the drive's own sectors are.
const SECTOR: u64 = 512;

/// The counters of a drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counters {
    /// The bytes read from it.
    pub read_bytes: u64,
    /// The bytes written to it.
    pub written_bytes: u64,
    /// The milliseconds in which it had something to do.
    pub busy_milliseconds: u64,
}

impl Counters {
    /// What happened since the reading `before`; `None` when a counter went back, because the drive
    /// is another one or was plugged in again.
    #[must_use]
    pub fn since(self, before: Self) -> Option<Self> {
        Some(Self {
            read_bytes: self.read_bytes.checked_sub(before.read_bytes)?,
            written_bytes: self.written_bytes.checked_sub(before.written_bytes)?,
            busy_milliseconds: self
                .busy_milliseconds
                .checked_sub(before.busy_milliseconds)?,
        })
    }

    /// The share of `elapsed` in which the drive was busy, from 0 to 1, for what
    /// [`since`](Self::since) gives of two readings `elapsed` apart; `None` when no time passed.
    #[must_use]
    pub fn busy_share(self, elapsed: Duration) -> Option<f64> {
        let busy = Duration::from_millis(self.busy_milliseconds);
        // The kernel counts in its own ticks, so it can be a little over.
        (!elapsed.is_zero()).then(|| (busy.as_secs_f64() / elapsed.as_secs_f64()).min(1.0))
    }
}

/// The counters of the drive `name`, such as `sda`.
#[must_use]
pub fn read(root: &Root, name: &str) -> Reading<Counters> {
    match read_string(root, &format!("/sys/block/{name}/stat")) {
        Reading::Value(text) => {
            parse(&text).map_or(Reading::NoValue(Reason::Malformed), Reading::Value)
        }
        Reading::NoValue(reason) => Reading::NoValue(reason),
    }
}

/// The counters of each of the drives `names`.
#[must_use]
pub fn read_each<'name>(
    root: &Root,
    names: impl IntoIterator<Item = &'name str>,
) -> BTreeMap<String, Reading<Counters>> {
    names
        .into_iter()
        .map(|name| (name.to_owned(), read(root, name)))
        .collect()
}

/// The fields of the kernel's Documentation/block/stat.rst: sectors read are the third, sectors
/// written the seventh, and the time with requests (`io_ticks`) the tenth.
fn parse(text: &str) -> Option<Counters> {
    let fields: Vec<u64> = text
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    Some(Counters {
        read_bytes: fields.get(2)?.checked_mul(SECTOR)?,
        written_bytes: fields.get(6)?.checked_mul(SECTOR)?,
        busy_milliseconds: *fields.get(9)?,
    })
}
