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

//! How long and how much a sustained write may write in a place, as its row and its dialog offer it (ui.md,
//! "Sustained Write").

use std::time::Duration;

use bench::{
    schedule::Refusal,
    test::{Amount, Kind, SustainedWrite, Test},
};

use crate::{
    place_entry::PlaceEntry,
    place_view::{facts_of, schedule},
    settings::TestSettings,
};

const GB: u64 = 1_000_000_000;
/// The least amount that can be asked for, and the step of small ones.
pub(crate) const LEAST: u64 = GB / 10;
/// From here on amounts are whole gigabytes.
const WHOLE_FROM: u64 = 10 * GB;
/// The least and the most minutes.
pub(crate) const MINUTES: (u64, u64) = (1, 240);
/// The share of the free space that a test may take, in percent.
const OF_FREE: u8 = 90;

/// What a sustained write ends at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WriteLimit {
    pub(crate) minutes: u64,
    pub(crate) bytes: u64,
}

impl WriteLimit {
    /// The limits of `write`, on a drive or in a place of `capacity` bytes.
    fn of(write: SustainedWrite, capacity: u64) -> Self {
        let bytes = match write.amount() {
            Amount::Bytes(bytes) => bytes,
            Amount::ShareOfCapacity(percent) => share(capacity, percent),
        };
        Self {
            minutes: write.time().as_secs() / 60,
            bytes,
        }
        .rounded()
    }

    /// What the rows of the dialog can show of it: never more, but for a time or an amount below the least.
    pub(crate) fn rounded(self) -> Self {
        let step = if self.bytes < WHOLE_FROM { LEAST } else { GB };
        Self {
            minutes: self.minutes.clamp(MINUTES.0, MINUTES.1),
            bytes: (self.bytes - self.bytes % step).max(LEAST),
        }
    }

    /// Whether its amount is shown in tenths of a gigabyte.
    pub(crate) const fn is_in_tenths(self) -> bool {
        self.bytes < WHOLE_FROM
    }

    /// The test with these limits.
    pub(crate) fn test(self) -> Option<Test> {
        let time = Duration::from_secs(self.minutes * 60);
        let write = SustainedWrite::new(time, Amount::Bytes(self.bytes)).ok()?;
        Some(Test {
            kind: Kind::SustainedWrite(write),
            limit: None,
        })
    }
}

/// What a place offers to a sustained write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    /// The limits of the settings.
    pub(crate) usual: WriteLimit,
    /// The most that leaves enough free space.
    pub(crate) most: u64,
    /// What is free.
    pub(crate) free: u64,
    /// The size of the drive, if it is known.
    drive: Option<u64>,
    /// That, or else the size of the place.
    capacity: u64,
}

impl Offer {
    /// What `entry` offers with `settings`.
    ///
    /// # Errors
    ///
    /// Why no sustained write can run there.
    pub(crate) fn of(entry: &PlaceEntry, settings: TestSettings) -> Result<Self, Refusal> {
        let write = settings.sustained_write();
        schedule(
            entry,
            Test {
                kind: Kind::SustainedWrite(write),
                limit: None,
            },
        )?;
        let facts = facts_of(entry).ok_or(Refusal::NoAccess)?;
        let limit = share(facts.free_bytes, OF_FREE);
        if limit < LEAST {
            return Err(Refusal::NotEnoughSpace {
                free: facts.free_bytes,
                needed: (LEAST * 100).div_ceil(u64::from(OF_FREE)),
            });
        }
        let capacity = facts.drive_bytes.unwrap_or(facts.total_bytes);
        let whole = |bytes| WriteLimit { minutes: 1, bytes }.rounded().bytes;
        let most = whole(limit);
        let usual = WriteLimit::of(write, capacity);
        Ok(Self {
            usual: WriteLimit {
                bytes: usual.bytes.min(most),
                ..usual
            },
            most,
            free: facts.free_bytes,
            drive: facts.drive_bytes,
            capacity,
        })
    }

    /// The limits of `write`, a test of the past, as far as they fit today.
    pub(crate) fn again(self, write: SustainedWrite) -> WriteLimit {
        self.in_force(WriteLimit::of(write, self.capacity))
    }

    /// `asked`, with no more than leaves enough free space.
    pub(crate) fn in_force(self, asked: WriteLimit) -> WriteLimit {
        WriteLimit {
            bytes: asked.bytes.min(self.most),
            ..asked
        }
    }

    /// How many percent of the drive `bytes` are, when they are so many that it is worth a word.
    pub(crate) fn wears(self, bytes: u64) -> Option<u64> {
        let drive = u128::from(self.drive.filter(|drive| *drive > 0)?);
        let bytes = u128::from(bytes);
        let is_much = bytes * 1_000 > drive * 105;
        is_much
            .then(|| u64::try_from((bytes * 100 + drive / 2) / drive).ok())
            .flatten()
    }
}

/// `percent` of `bytes`, rounded down.
fn share(bytes: u64, percent: u8) -> u64 {
    u64::try_from(u128::from(bytes) * u128::from(percent) / 100).unwrap_or(u64::MAX)
}
