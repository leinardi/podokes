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

//! Whether a job measured the drive: what fio says it moved against what the drive counted
//! (docs/architecture.md, "Verification and analysis").

use std::time::Duration;

use serde::{Deserialize, Serialize};

use machine::{counters::Counters, drives::Behind};

use crate::{
    fio::{Processor, Report},
    schedule::{Job, Work},
    share::{is_at_least, is_more_than},
};

/// The share of fio's bytes, in percent, that has to be on the drive's counters. Less came from
/// memory. Direct reads gave 100 % and cached ones 1 to 5 % on every drive of spike 3.
const VERIFIED_PERCENT: u64 = 90;
/// Provisional. What other programs moved, in percent of the job's own bytes, above which it is
/// said. Writes of a job reach the counters one to one on ext4, Btrfs, NTFS and exFAT, and no job on
/// the idle laptops of spike 4 passes this.
const OTHER_ACTIVITY_PERCENT: u64 = 10;
/// Provisional. How much faster than the measured time a warm-up can be: the drive counts it and fio
/// does not say it. The most on the idle laptops of spike 4 was 1.9 times, in random reads.
const WARM_UP_FACTOR: u64 = 2;
/// The time fio used a processor core, in percent, from which on the processor is the limit (spike
/// 2).
const PROCESSOR_PERCENT: f64 = 90.0;

/// Whether a value is the drive's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trust {
    /// The drive counted what fio says.
    Verified,
    /// The drive counted less: the rest came from memory.
    NotFromDrive,
    /// It cannot be told.
    NotVerified(Unverified),
}

/// Why a value cannot be verified.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unverified {
    /// There is not one known drive behind the place.
    NoDrive,
    /// The drive's counters could not be read before or after the job, or went back: it is another
    /// drive, or was plugged in again.
    NoCounters,
    /// The job moved nothing.
    NothingMoved,
}

/// What a drive counted from before a job until after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counted {
    /// What it moved, for anyone.
    pub moved: Counters,
    /// The time between the two readings.
    pub elapsed: Duration,
}

impl Counted {
    /// What the drive `behind` a place counted between two readings that are `elapsed` apart; `None`
    /// stands for one that failed.
    ///
    /// # Errors
    ///
    /// Why the counters say nothing of the job.
    pub fn between(
        behind: &Behind,
        before: Option<Counters>,
        after: Option<Counters>,
        elapsed: Duration,
    ) -> Result<Self, Unverified> {
        match behind {
            Behind::Drive { .. } => {}
            Behind::NotOneDrive(_) | Behind::Unknown(_) => return Err(Unverified::NoDrive),
        }
        let moved = before
            .zip(after)
            .and_then(|(before, after)| after.since(before))
            .ok_or(Unverified::NoCounters)?;
        Ok(Self { moved, elapsed })
    }
}

/// What the counters and the processor say of the value of a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Check {
    /// Whether it is the drive's.
    pub trust: Trust,
    /// Whether other programs used the drive meanwhile, as far as the counters show it. When they are
    /// not known, neither is this, and it is `false`.
    pub other_activity: bool,
    /// Whether the processor was the limit, and the drive could probably do more.
    pub limited_by_processor: bool,
}

impl Check {
    /// Judges the `report` of `job`.
    #[must_use]
    pub fn of(job: &Job, report: &Report, counted: Result<Counted, Unverified>) -> Self {
        Self {
            trust: trust(job, report, counted),
            other_activity: counted.is_ok_and(|counted| {
                let own = report.bytes;
                own > 0 && is_more_than(others(job, report, counted), OTHER_ACTIVITY_PERCENT, own)
            }),
            limited_by_processor: is_limited(report.processor),
        }
    }
}

fn trust(job: &Job, report: &Report, counted: Result<Counted, Unverified>) -> Trust {
    let counted = match counted {
        Ok(counted) => counted,
        Err(why) => return Trust::NotVerified(why),
    };
    if report.bytes == 0 {
        return Trust::NotVerified(Unverified::NothingMoved);
    }
    // The drive counted the warm-up too, which is no proof for the bytes that fio says.
    let warm_up = match job.work {
        Work::Read { warm_up, .. } => amount(report.bytes_per_second, warm_up),
        Work::Write { .. } => 0,
    };
    let on_drive = own_direction(job, counted.moved).0.saturating_sub(warm_up);
    // More than fio's bytes proves nothing: other programs use the drive too.
    if is_at_least(on_drive, VERIFIED_PERCENT, report.bytes) {
        Trust::Verified
    } else {
        Trust::NotFromDrive
    }
}

/// The least that other programs moved while `job` ran. What they read is only seen beyond what the
/// warm-up of the job can have read.
fn others(job: &Job, report: &Report, counted: Counted) -> u64 {
    let (same, opposite) = own_direction(job, counted.moved);
    let warm_up = match job.work {
        Work::Read { warm_up, .. } if !warm_up.is_zero() => {
            let time = counted.elapsed.saturating_sub(report.time);
            amount(report.bytes_per_second, time).saturating_mul(WARM_UP_FACTOR)
        }
        Work::Read { .. } | Work::Write { .. } => 0,
    };
    let own = report.bytes.saturating_add(warm_up);
    same.saturating_sub(own).saturating_add(opposite)
}

/// The bytes counted in the direction of `job`, and those in the other one.
const fn own_direction(job: &Job, moved: Counters) -> (u64, u64) {
    match job.work {
        Work::Read { .. } => (moved.read_bytes, moved.written_bytes),
        Work::Write { .. } => (moved.written_bytes, moved.read_bytes),
    }
}

fn is_limited(processor: Processor) -> bool {
    processor.user + processor.system >= PROCESSOR_PERCENT
}

fn amount(bytes_per_second: u64, time: Duration) -> u64 {
    let bytes = u128::from(bytes_per_second) * time.as_millis() / 1000;
    u64::try_from(bytes).unwrap_or(u64::MAX)
}
