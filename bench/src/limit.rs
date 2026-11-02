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

//! The limit of a whole run, and what is left of it (docs/internal/research/README.md, "The tests").
//!
//! The runner asks the [`Budget`] before every request of its own and before every job, and tells it
//! what was written. The budget reads no clock: every question brings the time with it.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{
    schedule::{Job, Work},
    test::MIB,
};

/// The least a step is started for. With less left the run ends.
const LEAST_TIME: Duration = Duration::from_secs(1);

/// The budget of a run: every byte it writes, and the time from its first write to the end of its
/// last job.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RunLimitFields")]
pub struct RunLimit {
    bytes: u64,
    time: Duration,
}

impl RunLimit {
    /// A limit of `bytes` and `time`, unless no step could start within it: less than 1 MiB or
    /// less than 1 s.
    #[must_use]
    pub fn new(bytes: u64, time: Duration) -> Option<Self> {
        (bytes >= MIB && time >= LEAST_TIME).then_some(Self { bytes, time })
    }

    /// The most the run writes.
    #[must_use]
    pub const fn bytes(self) -> u64 {
        self.bytes
    }

    /// The longest the run takes.
    #[must_use]
    pub const fn time(self) -> Duration {
        self.time
    }
}

/// A limit as a record has it, not checked yet.
#[derive(Deserialize)]
struct RunLimitFields {
    bytes: u64,
    time: Duration,
}

impl TryFrom<RunLimitFields> for RunLimit {
    type Error = &'static str;

    fn try_from(fields: RunLimitFields) -> Result<Self, Self::Error> {
        Self::new(fields.bytes, fields.time).ok_or("no step can start within the limit")
    }
}

/// The limit is reached: the step is not started, and the run ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the limit of the run is reached")]
pub struct LimitReached;

/// Whether a run kept to the bytes of its limit, by its own count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kept {
    /// It wrote no more than the limit.
    Yes,
    /// It wrote more than the limit.
    No,
    /// A job did not say how much it wrote, so the count is not complete.
    Inconclusive,
}

/// What is left of the limit of a run.
#[derive(Clone, Debug)]
pub struct Budget {
    limit: RunLimit,
    deadline: Duration,
    /// What was reported as written.
    counted: u64,
    /// What jobs that reported nothing may have written.
    uncounted: u64,
    is_complete: bool,
}

impl Budget {
    /// The budget of a run whose first write starts `now`.
    #[must_use]
    pub fn start(limit: RunLimit, now: Duration) -> Self {
        Self {
            limit,
            deadline: now.saturating_add(limit.time),
            counted: 0,
            uncounted: 0,
            is_complete: true,
        }
    }

    /// When a stop has to be asked for, whatever is running.
    #[must_use]
    pub const fn deadline(&self) -> Duration {
        self.deadline
    }

    /// The time left.
    #[must_use]
    pub fn time_left(&self, now: Duration) -> Duration {
        self.deadline.saturating_sub(now)
    }

    /// The bytes left. A job that did not report is taken to have written all it was allowed.
    #[must_use]
    pub const fn bytes_left(&self) -> u64 {
        self.limit
            .bytes
            .saturating_sub(self.counted.saturating_add(self.uncounted))
    }

    /// Whether writing a test file of `bytes` may start: only when all of it fits, because no job
    /// can use a part of a file.
    ///
    /// # Errors
    ///
    /// [`LimitReached`], also with less than a second left.
    pub fn allow_file(&self, now: Duration, bytes: u64) -> Result<(), LimitReached> {
        if bytes > self.bytes_left() || self.time_left(now) < LEAST_TIME {
            return Err(LimitReached);
        }
        Ok(())
    }

    /// Whether the application may submit a request that writes `bytes` now.
    ///
    /// # Errors
    ///
    /// [`LimitReached`] from the deadline on, and for a request larger than what is left.
    pub fn allow_request(&self, now: Duration, bytes: u64) -> Result<(), LimitReached> {
        if now >= self.deadline || bytes > self.bytes_left() {
            return Err(LimitReached);
        }
        Ok(())
    }

    /// `job` as it may run now. Reading is cut by the time only and stays the same workload; writing
    /// also by the bytes, in whole blocks.
    ///
    /// # Errors
    ///
    /// [`LimitReached`] when it would measure for less than a second or write less than a block.
    pub fn allow_job(&self, now: Duration, job: &Job) -> Result<Job, LimitReached> {
        let time_left = self.time_left(now);
        let work = match job.work {
            Work::Read { warm_up, time } => {
                let left = time_left.saturating_sub(warm_up);
                if left < LEAST_TIME {
                    return Err(LimitReached);
                }
                Work::Read {
                    warm_up,
                    time: time.min(left),
                }
            }
            Work::Write { amount, at_most } => {
                let left = amount.min(self.bytes_left());
                let block = job.shape.block_size.max(1);
                let whole_blocks = left - left % block;
                if whole_blocks == 0 || time_left < LEAST_TIME {
                    return Err(LimitReached);
                }
                Work::Write {
                    amount: whole_blocks,
                    at_most: at_most.min(time_left),
                }
            }
        };
        Ok(Job { work, ..*job })
    }

    /// Counts what a request of the application wrote.
    pub fn count_request(&mut self, written: u64) {
        self.counted = self.counted.saturating_add(written);
    }

    /// Counts a job that ran as `allowed`: what fio reported as written, `None` when it left no
    /// complete report.
    pub fn count_job(&mut self, allowed: &Job, reported: Option<u64>) {
        match (reported, allowed.work) {
            (Some(written), _) => self.counted = self.counted.saturating_add(written),
            (None, Work::Read { .. }) => self.is_complete = false,
            (None, Work::Write { amount, .. }) => {
                self.is_complete = false;
                self.uncounted = self.uncounted.saturating_add(amount);
            }
        }
    }

    /// What was reported as written so far.
    #[must_use]
    pub const fn counted(&self) -> u64 {
        self.counted
    }

    /// Whether the run kept to the bytes of its limit. What was reported can prove that it did not;
    /// that it did, only a complete count can.
    #[must_use]
    pub const fn kept(&self) -> Kept {
        if self.counted > self.limit.bytes {
            Kept::No
        } else if self.is_complete {
            Kept::Yes
        } else {
            Kept::Inconclusive
        }
    }

    /// How long after the limit the work ended, if it ended `ended` and that was late.
    #[must_use]
    pub fn lateness(&self, ended: Duration) -> Option<Duration> {
        ended
            .checked_sub(self.deadline)
            .filter(|late| !late.is_zero())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        schedule::Folder,
        test::{GIB, Workload},
    };

    const SECOND: Duration = Duration::from_secs(1);
    /// When the runs of these tests start on their clock.
    const START: Duration = Duration::from_secs(100);

    fn budget(bytes: u64, seconds: u32) -> Budget {
        let limit = RunLimit::new(bytes, seconds * SECOND).expect("a valid limit");
        Budget::start(limit, START)
    }

    fn read() -> Job {
        Job {
            folder: Folder::Drive,
            shape: Workload::LargeMany.shape(),
            file_bytes: GIB,
            work: Work::Read {
                warm_up: SECOND,
                time: 3 * SECOND,
            },
        }
    }

    fn write(amount: u64) -> Job {
        Job {
            work: Work::Write {
                amount,
                at_most: 5 * SECOND,
            },
            ..read()
        }
    }

    #[test]
    fn a_limit_in_which_nothing_can_start_is_refused() {
        assert!(RunLimit::new(MIB, SECOND).is_some());
        assert!(RunLimit::new(MIB - 1, SECOND).is_none());
        assert!(RunLimit::new(MIB, SECOND / 2).is_none());
    }

    #[test]
    fn a_job_within_the_limit_runs_as_it_is() {
        let budget = budget(4 * GIB, 30);
        assert_eq!(budget.allow_job(START, &read()), Ok(read()));
        assert_eq!(
            budget.allow_job(START, &write(512 * MIB)),
            Ok(write(512 * MIB))
        );
    }

    #[test]
    fn a_preparation_that_uses_up_the_time_starts_no_job() {
        let mut budget = budget(4 * GIB, 30);
        budget.count_request(GIB);
        let at_the_end = START + 30 * SECOND;
        assert_eq!(budget.allow_request(at_the_end, MIB), Err(LimitReached));
        assert_eq!(budget.allow_job(at_the_end, &read()), Err(LimitReached));
        assert_eq!(budget.allow_job(at_the_end, &write(MIB)), Err(LimitReached));
        assert_eq!(budget.allow_file(at_the_end, MIB), Err(LimitReached));
    }

    #[test]
    fn a_read_keeps_its_workload_and_loses_only_time() {
        let mut budget = budget(4 * GIB, 30);
        // No byte is left, which does not concern a read.
        budget.count_request(4 * GIB);
        let job = budget
            .allow_job(START + 27 * SECOND, &read())
            .expect("a read of 2 s");
        assert_eq!(
            job,
            Job {
                work: Work::Read {
                    warm_up: SECOND,
                    time: 2 * SECOND,
                },
                ..read()
            }
        );
    }

    #[test]
    fn a_read_that_would_measure_less_than_a_second_is_not_started() {
        let budget = budget(4 * GIB, 30);
        assert!(budget.allow_job(START + 28 * SECOND, &read()).is_ok());
        let later = START + 28 * SECOND + Duration::from_millis(1);
        assert_eq!(budget.allow_job(later, &read()), Err(LimitReached));
    }

    #[test]
    fn a_write_gets_whole_blocks_of_what_is_left() {
        let mut budget = budget(GIB, 30);
        budget.count_request(GIB - 10 * MIB - 1);
        let job = budget
            .allow_job(START + 28 * SECOND, &write(512 * MIB))
            .expect("a write of 10 blocks");
        assert_eq!(
            job.work,
            Work::Write {
                amount: 10 * MIB,
                at_most: 2 * SECOND,
            }
        );
        budget.count_request(9 * MIB + 2);
        assert_eq!(
            budget.allow_job(START, &write(512 * MIB)),
            Err(LimitReached)
        );
    }

    #[test]
    fn no_request_and_no_file_passes_the_bytes_left() {
        let mut budget = budget(GIB, 30);
        assert_eq!(budget.allow_file(START, GIB), Ok(()));
        assert_eq!(budget.allow_file(START, GIB + 1), Err(LimitReached));
        budget.count_request(GIB - MIB);
        assert_eq!(budget.allow_request(START, MIB), Ok(()));
        assert_eq!(budget.allow_request(START, MIB + 1), Err(LimitReached));
    }

    #[test]
    fn a_job_without_a_report_makes_the_count_inconclusive() {
        let mut budget = budget(GIB, 30);
        budget.count_job(&write(256 * MIB), Some(256 * MIB));
        assert_eq!(budget.kept(), Kept::Yes);
        budget.count_job(&write(256 * MIB), None);
        assert_eq!(budget.kept(), Kept::Inconclusive);
        assert_eq!(budget.counted(), 256 * MIB);
        // What it may have written is not there for the next job.
        assert_eq!(budget.bytes_left(), 512 * MIB);
    }

    #[test]
    fn a_read_without_a_report_is_inconclusive_too() {
        let mut budget = budget(GIB, 30);
        budget.count_job(&read(), None);
        assert_eq!(budget.kept(), Kept::Inconclusive);
        assert_eq!(budget.bytes_left(), GIB);
    }

    #[test]
    fn more_than_the_limit_is_told_whatever_is_missing() {
        let mut budget = budget(GIB, 30);
        budget.count_job(&write(MIB), None);
        budget.count_job(&write(GIB), Some(GIB + 1));
        assert_eq!(budget.kept(), Kept::No);
    }

    #[test]
    fn an_end_after_the_deadline_is_late() {
        let budget = budget(GIB, 30);
        assert_eq!(budget.lateness(budget.deadline()), None);
        assert_eq!(budget.lateness(START), None);
        assert_eq!(
            budget.lateness(START + 33 * SECOND),
            Some(3 * SECOND),
            "ended 3 s after the limit"
        );
    }
}
