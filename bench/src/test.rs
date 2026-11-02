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

//! What the user can ask for: the three tests with their settings.
//!
//! The numbers are the decisions of docs/internal/research/README.md, "The tests". Nothing here
//! knows a place or a drive: [`Schedule`](crate::schedule::Schedule) joins the two.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{limit::RunLimit, speed::Speed};

/// 1 KiB in bytes.
pub const KIB: u64 = 1 << 10;
/// 1 MiB in bytes.
pub const MIB: u64 = 1 << 20;
/// 1 GiB in bytes.
pub const GIB: u64 = 1 << 30;

/// How long writing a test file may take before a smaller one is used (the slow-drive rule).
pub const FILE_WRITING_TIME: Duration = Duration::from_secs(15);

/// A test, with its settings and the limit of the whole run, if it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Test {
    /// Which test, with its settings.
    pub kind: Kind,
    /// The budget of the whole run. It can only shorten a test.
    pub limit: Option<RunLimit>,
}

/// Which test, with its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The speed of four ways of working, in several rounds.
    Quick(Quick),
    /// The speed at 13 block sizes, in three rounds.
    BlockSizes,
    /// One long write, to find out whether the drive slows down.
    SustainedWrite(SustainedWrite),
}

/// The settings of a quick test.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quick {
    /// The size of the test file.
    pub file_size: FileSizeSetting,
    /// How often every value is measured.
    pub rounds: Rounds,
    /// Whether writing is measured too.
    pub directions: Directions,
    /// All four workloads, or one.
    pub workloads: Workloads,
}

/// How often every value of a quick test is measured: 1 to 9 times, five unless the user changes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct Rounds(u8);

impl Rounds {
    /// `rounds`, if it is from 1 to 9.
    #[must_use]
    pub const fn new(rounds: u8) -> Option<Self> {
        if rounds >= 1 && rounds <= 9 {
            Some(Self(rounds))
        } else {
            None
        }
    }

    /// The number.
    #[must_use]
    pub const fn count(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for Rounds {
    type Error = &'static str;

    fn try_from(rounds: u8) -> Result<Self, Self::Error> {
        Self::new(rounds).ok_or("the rounds are not from 1 to 9")
    }
}

impl From<Rounds> for u8 {
    fn from(rounds: Rounds) -> Self {
        rounds.0
    }
}

impl Default for Rounds {
    fn default() -> Self {
        Self(5)
    }
}

/// Whether a quick test measures writing. Every round writes its test file in either case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Directions {
    /// Reading, then writing.
    #[default]
    ReadingAndWriting,
    /// Reading only.
    ReadingOnly,
}

/// The workloads a quick test measures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Workloads {
    /// All four.
    #[default]
    All,
    /// One of them.
    One(Workload),
}

impl Workloads {
    /// The workloads, in the order in which they are measured: random ones last.
    #[must_use]
    pub fn list(self) -> Vec<Workload> {
        match self {
            Self::All => Workload::ALL.to_vec(),
            Self::One(workload) => vec![workload],
        }
    }
}

/// One of the four ways of working a quick test measures.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Workload {
    /// Large files, many requests at once.
    LargeMany,
    /// Large files, one request at a time.
    LargeOne,
    /// Small pieces, many requests at once.
    SmallMany,
    /// Small pieces, one request at a time.
    SmallOne,
}

impl Workload {
    /// All four, in the order in which they are measured.
    pub const ALL: [Self; 4] = [
        Self::LargeMany,
        Self::LargeOne,
        Self::SmallMany,
        Self::SmallOne,
    ];

    /// The shape of its requests.
    #[must_use]
    pub const fn shape(self) -> Shape {
        match self {
            Self::LargeMany => Shape::sequential(MIB, 8),
            Self::LargeOne => Shape::sequential(MIB, 1),
            Self::SmallMany => Shape::random(4 * KIB, 32),
            Self::SmallOne => Shape::random(4 * KIB, 1),
        }
    }

    /// How much is written when its writing is measured, unless the time runs out first.
    #[must_use]
    pub const fn write_amount(self) -> u64 {
        match self {
            Self::LargeMany | Self::LargeOne => 512 * MIB,
            Self::SmallMany => 128 * MIB,
            Self::SmallOne => 32 * MIB,
        }
    }
}

/// The shape of the requests of a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Shape {
    /// The order of the requests.
    pub access: Access,
    /// The size of a request, in bytes.
    pub block_size: u64,
    /// How many requests are waiting at once.
    pub depth: u8,
}

impl Shape {
    /// One request after the other through the file.
    #[must_use]
    pub const fn sequential(block_size: u64, depth: u8) -> Self {
        Self {
            access: Access::Sequential,
            block_size,
            depth,
        }
    }

    /// Requests all over the file.
    #[must_use]
    pub const fn random(block_size: u64, depth: u8) -> Self {
        Self {
            access: Access::Random,
            block_size,
            depth,
        }
    }
}

/// The order of the requests of a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    /// One after the other.
    Sequential,
    /// All over the file.
    Random,
}

/// The size of the test file, as the user sets it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileSizeSetting {
    /// It follows the drive: see [`FileSize::for_speed`].
    #[default]
    Automatic,
    /// The same on every drive.
    Fixed(FileSize),
}

/// The size of a test file. Results are compared only when theirs are equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileSize {
    /// 64 MiB.
    Mib64,
    /// 256 MiB.
    Mib256,
    /// 1 GiB.
    Gib1,
    /// 4 GiB, which is never chosen automatically.
    Gib4,
}

impl FileSize {
    /// The sizes an automatic choice can give, the largest first.
    pub const AUTOMATIC: [Self; 3] = [Self::Gib1, Self::Mib256, Self::Mib64];

    /// The size in bytes.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        match self {
            Self::Mib64 => 64 * MIB,
            Self::Mib256 => 256 * MIB,
            Self::Gib1 => GIB,
            Self::Gib4 => 4 * GIB,
        }
    }

    /// The size for a drive that writes its first test file at `speed`: the largest that is written
    /// in [`FILE_WRITING_TIME`], and 64 MiB on a drive that is slower than that.
    #[must_use]
    pub fn for_speed(speed: Speed) -> Self {
        Self::AUTOMATIC
            .into_iter()
            .find(|size| speed.time_for(size.bytes()) <= FILE_WRITING_TIME)
            .unwrap_or(Self::Mib64)
    }
}

/// The settings of a sustained write: it ends at whichever limit comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "SustainedWriteFields")]
pub struct SustainedWrite {
    time: Duration,
    amount: Amount,
}

/// A sustained write as a record has it, not checked yet.
#[derive(Deserialize)]
struct SustainedWriteFields {
    time: Duration,
    amount: Amount,
}

impl TryFrom<SustainedWriteFields> for SustainedWrite {
    type Error = SustainedWriteError;

    fn try_from(fields: SustainedWriteFields) -> Result<Self, Self::Error> {
        Self::new(fields.time, fields.amount)
    }
}

/// How much a sustained write may write. Less, where less than 10 % of the free space would remain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Amount {
    /// This many percent of the drive's capacity.
    ShareOfCapacity(u8),
    /// This many bytes.
    Bytes(u64),
}

/// Why the settings of a sustained write are refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SustainedWriteError {
    /// The time is not from 1 to 240 minutes.
    #[error("the time is not from 1 to 240 minutes")]
    Time,
    /// The share is not from 1 to 90 percent.
    #[error("the share of the capacity is not from 1 to 90 percent")]
    Share,
    /// The amount is less than one block.
    #[error("the amount is less than 1 MiB")]
    Amount,
}

impl SustainedWrite {
    /// The shape of its requests: those of large files, many at once.
    pub const SHAPE: Shape = Workload::LargeMany.shape();

    /// A sustained write that ends after `time` or `amount`.
    ///
    /// # Errors
    ///
    /// A setting outside what the interface offers.
    pub fn new(time: Duration, amount: Amount) -> Result<Self, SustainedWriteError> {
        const MINUTE: Duration = Duration::from_mins(1);
        if time < MINUTE || time > 240 * MINUTE {
            return Err(SustainedWriteError::Time);
        }
        match amount {
            Amount::ShareOfCapacity(1..=90) => {}
            Amount::ShareOfCapacity(_) => return Err(SustainedWriteError::Share),
            Amount::Bytes(bytes) if bytes < Self::SHAPE.block_size => {
                return Err(SustainedWriteError::Amount);
            }
            Amount::Bytes(_) => {}
        }
        Ok(Self { time, amount })
    }

    /// The longest it writes.
    #[must_use]
    pub const fn time(self) -> Duration {
        self.time
    }

    /// The most it writes.
    #[must_use]
    pub const fn amount(self) -> Amount {
        self.amount
    }
}

impl Default for SustainedWrite {
    fn default() -> Self {
        Self {
            time: Duration::from_mins(2),
            amount: Amount::ShareOfCapacity(10),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mb_per_second(speed: u64) -> Speed {
        Speed::new(speed * 1_000_000).expect("not zero")
    }

    #[test]
    fn the_file_follows_the_speeds_of_spike_5() {
        // The USB stick at first, the USB hard disk, the SATA SSD.
        assert_eq!(FileSize::for_speed(mb_per_second(20)), FileSize::Mib256);
        assert_eq!(FileSize::for_speed(mb_per_second(105)), FileSize::Gib1);
        assert_eq!(FileSize::for_speed(mb_per_second(475)), FileSize::Gib1);
        // The stick after its drop.
        assert_eq!(FileSize::for_speed(mb_per_second(7)), FileSize::Mib64);
        // Slower than any size allows.
        assert_eq!(FileSize::for_speed(mb_per_second(1)), FileSize::Mib64);
    }

    #[test]
    fn a_size_is_kept_up_to_exactly_15_seconds() {
        let exact = Speed::new(GIB.div_ceil(15)).expect("not zero");
        let below = Speed::new(GIB.div_ceil(15) - 1).expect("not zero");
        assert_eq!(FileSize::for_speed(exact), FileSize::Gib1);
        assert_eq!(FileSize::for_speed(below), FileSize::Mib256);
    }

    #[test]
    fn rounds_are_from_1_to_9() {
        assert_eq!(Rounds::new(0), None);
        assert_eq!(Rounds::new(1).map(Rounds::count), Some(1));
        assert_eq!(Rounds::new(9).map(Rounds::count), Some(9));
        assert_eq!(Rounds::new(10), None);
        assert_eq!(Rounds::default().count(), 5);
    }

    #[test]
    fn a_sustained_write_stays_within_what_is_offered() {
        let minute = Duration::from_mins(1);
        let share = Amount::ShareOfCapacity;
        assert!(SustainedWrite::new(minute, share(1)).is_ok());
        assert!(SustainedWrite::new(240 * minute, share(90)).is_ok());
        assert!(SustainedWrite::new(minute, Amount::Bytes(MIB)).is_ok());
        for (time, amount, error) in [
            (minute / 2, share(10), SustainedWriteError::Time),
            (241 * minute, share(10), SustainedWriteError::Time),
            (minute, share(0), SustainedWriteError::Share),
            (minute, share(91), SustainedWriteError::Share),
            (minute, Amount::Bytes(MIB - 1), SustainedWriteError::Amount),
        ] {
            assert_eq!(SustainedWrite::new(time, amount), Err(error));
        }
    }

    #[test]
    fn the_default_sustained_write_is_a_valid_one() {
        let default = SustainedWrite::default();
        assert_eq!(
            SustainedWrite::new(default.time(), default.amount()),
            Ok(default)
        );
    }
}
