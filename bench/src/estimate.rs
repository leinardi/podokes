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

//! How long steps take, from the speeds known so far.

use std::time::Duration;

use crate::{
    limit::{Budget, LimitReached},
    schedule::{Action, Folder, Job, Step, Work},
    speed::Speed,
    test::Shape,
};

/// What is known of the speed of a place: from an earlier run or its connection before a start, and
/// from the run itself after that.
#[derive(Clone, Debug)]
pub struct Speeds {
    writing: Speed,
    seen: Vec<(Folder, Shape, Seen)>,
}

/// What was seen of a write job.
#[derive(Clone, Copy, Debug)]
struct Seen {
    speed: Speed,
    /// What it took beyond the time in which it was to write.
    beyond: Duration,
}

impl Speeds {
    /// Only the speed at which a test file is written is known.
    #[must_use]
    pub const fn new(writing: Speed) -> Self {
        Self {
            writing,
            seen: Vec::new(),
        }
    }

    /// The speed at which a test file is written, seen again.
    pub const fn set_writing(&mut self, speed: Speed) {
        self.writing = speed;
    }

    /// The highest speed that was seen: of the file, or of a write job.
    #[must_use]
    pub fn fastest(&self) -> Speed {
        let seen = self.seen.iter().map(|(_, _, seen)| seen.speed);
        seen.fold(self.writing, Speed::max)
    }

    /// The speed a write job reached, and how long it took from its start to its end, if that is
    /// known. The last one seen of a kind counts.
    pub fn saw(&mut self, job: &Job, speed: Speed, took: Option<Duration>) {
        let scheduled = match job.work {
            Work::Read { time, .. } => time,
            Work::Write { amount, at_most } => speed.time_for(amount).min(at_most),
        };
        let now = Seen {
            speed,
            beyond: took
                .unwrap_or_default()
                .saturating_sub(scheduled)
                .max(JOB_OVERHEAD),
        };
        match self
            .seen
            .iter_mut()
            .find(|(folder, shape, _)| (*folder, *shape) == (job.folder, job.shape))
        {
            Some((_, _, seen)) => *seen = now,
            None => self.seen.push((job.folder, job.shape, now)),
        }
    }

    /// A write that was not seen, as fast as the test file, which has `waiting` bytes left to write
    /// when its time is over.
    fn file_like(&self, waiting: u64) -> Seen {
        Seen {
            speed: self.writing,
            beyond: JOB_OVERHEAD.saturating_add(self.writing.time_for(waiting)),
        }
    }

    fn of(&self, job: &Job) -> Option<Seen> {
        self.seen
            .iter()
            .find(|(folder, shape, _)| (*folder, *shape) == (job.folder, job.shape))
            .map(|(_, _, seen)| *seen)
    }
}

/// How long something takes: exact when both ends are equal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Estimate {
    /// If every write whose speed was not seen is as fast as writing a test file.
    pub shortest: Duration,
    /// If every such write takes all its time and writes next to nothing in it.
    pub longest: Duration,
}

/// What is assumed of a write whose speed was not seen.
#[derive(Clone, Copy, Debug)]
enum Unseen {
    AsFastAsTheFile,
    AsSlowAsItMay,
}

/// How long `steps` take from `now` on at `speeds`: those of a whole schedule, or those that are
/// left. With a limit, `budget` is what is left of it: the steps end where the run would. Every job
/// counts the 0.4 s that fio takes to start and end, and a read its warm-up twice.
#[must_use]
pub fn estimate(
    steps: &[Step],
    speeds: &Speeds,
    budget: Option<&Budget>,
    now: Duration,
) -> Estimate {
    let walk = |unseen| walk(steps, speeds, unseen, budget.cloned(), now);
    Estimate {
        shortest: walk(Unseen::AsFastAsTheFile),
        longest: walk(Unseen::AsSlowAsItMay),
    }
}

/// What a job takes beyond its own time: fio starting and ending (M2, task 8: real quick tests took
/// 36 s more than their estimate on a hard disk, for 40 jobs and 20 warm-ups). A write that was seen
/// may take more: a slow stick needed 16 s for its last requests (M3, task 9).
const JOB_OVERHEAD: Duration = Duration::from_millis(400);

/// Goes through `steps` as the runner does, on a clock that only the steps move.
fn walk(
    steps: &[Step],
    speeds: &Speeds,
    unseen: Unseen,
    mut budget: Option<Budget>,
    start: Duration,
) -> Duration {
    let mut now = start;
    for step in steps {
        let Ok(action) = allowed(budget.as_ref(), now, step.action) else {
            break;
        };
        let (takes, writes) = cost(action, speeds, unseen);
        now = now.saturating_add(takes);
        if let Some(budget) = &mut budget {
            budget.count_request(writes);
        }
    }
    let end = budget.map_or(now, |budget| now.min(budget.deadline()));
    end.saturating_sub(start)
}

/// `action` as far as the budget lets it run.
fn allowed(budget: Option<&Budget>, now: Duration, action: Action) -> Result<Action, LimitReached> {
    let Some(budget) = budget else {
        return Ok(action);
    };
    match action {
        Action::WriteFile { bytes, .. } => budget.allow_file(now, bytes).map(|()| action),
        Action::ReserveFile { .. } => Ok(action),
        Action::Run(job) => budget.allow_job(now, &job).map(Action::Run),
    }
}

/// The time an action takes and the bytes it writes.
fn cost(action: Action, speeds: &Speeds, unseen: Unseen) -> (Duration, u64) {
    match action {
        Action::WriteFile { bytes, .. } => (speeds.writing.time_for(bytes), bytes),
        Action::ReserveFile { .. } => (Duration::ZERO, 0),
        Action::Run(job) => match job.work {
            // A warm-up lasts about twice its length.
            Work::Read { warm_up, time } => (
                JOB_OVERHEAD
                    .saturating_add(warm_up.saturating_mul(2))
                    .saturating_add(time),
                0,
            ),
            Work::Write { amount, at_most } => {
                let (Seen { speed, beyond }, waiting) = match (speeds.of(&job), unseen) {
                    // What it took beyond its time has its last requests.
                    (Some(seen), _) => (seen, 0),
                    (None, Unseen::AsFastAsTheFile) => {
                        let left = amount.saturating_sub(speeds.writing.bytes_in(at_most));
                        let waiting = queue(&job.shape).min(left);
                        (speeds.file_like(waiting), waiting)
                    }
                    (None, Unseen::AsSlowAsItMay) => {
                        let Seen { beyond, .. } = speeds.file_like(queue(&job.shape).min(amount));
                        return (beyond.saturating_add(at_most), 0);
                    }
                };
                (
                    beyond.saturating_add(speed.time_for(amount).min(at_most)),
                    speed.bytes_in(at_most).saturating_add(waiting).min(amount),
                )
            }
        },
    }
}

/// The bytes of the requests that wait at once. When the time of a write is over, fio begins no other
/// request and lets these end: a stick that writes 6 MB/s needs 20 s more for eight of 16 MiB (M4,
/// task 5).
fn queue(shape: &Shape) -> u64 {
    shape.block_size.saturating_mul(u64::from(shape.depth))
}
