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

//! What happens in a run of the demo: the events the runner would tell, made from the schedule of the test
//! and the speeds of the drive.

use std::time::Duration;

use bench::{
    analysis::{Course as Seen, course},
    event::{
        End, EndedBy, EventKind, How, Leftover, Measurement, RunEvent, StopFor, WriteEnd, Written,
    },
    fio::{Engine, Processor, Report},
    schedule::{Action, FioVersion, Folder, Job, Schedule, ScheduledSize, Step, Work},
    speed::Speed,
    state::Direction,
    test::{Access, Workload},
    verify::{Check, Counted, Unverified},
};
use machine::counters::Counters;

use super::performance::{Course, Performance, Repeats, sway};

/// The fio of the demo.
pub(crate) const FIO: FioVersion = FioVersion {
    major: 3,
    minor: 43,
};
/// How often the live value changes.
const LIVE: Duration = Duration::from_millis(250);
/// What a job needs before it measures.
const LAUNCH: Duration = Duration::from_millis(200);
/// When the runner settles the size of the first test file.
const SETTLE_AFTER: Duration = Duration::from_secs(3);
/// How long fio still writes when it is asked to stop.
const LAST_REQUESTS: Duration = Duration::from_millis(500);
/// How long the folder of the run takes to be removed.
const CLEAN_UP: Duration = Duration::from_millis(300);
/// How the live value swings, in thousandths of the drive's swing.
const SWINGS: [i64; 7] = [-600, 200, 900, -300, 500, -900, 100];

/// Where the data of a run comes from, as far as it can be seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Evidence {
    /// The drive counts it.
    #[default]
    Counted,
    /// Small reads come from memory.
    SmallReadsFromMemory,
    /// The drive counts it, and what another program moves beside it.
    Shared,
    /// That program moves something only during the small writes.
    SmallWritesShared,
    /// The drive is not known.
    Unknown,
}

/// What a run is made from.
#[derive(Clone, Debug)]
pub(super) struct Script<'drive> {
    /// The steps.
    pub(super) schedule: Schedule,
    /// The drive.
    pub(super) performance: &'drive Performance,
    /// What its counters show.
    pub(super) evidence: Evidence,
    /// How fast this run was, for each workload reading and writing, in thousandths. The first is that of block sizes
    /// too, and in a sustained write its second is how much there is room for before the speed falls.
    pub(super) factors: [[u64; 2]; 4],
}

/// A run in which nothing is different.
pub(super) const AS_USUAL: [[u64; 2]; 4] = [[1_000; 2]; 4];

impl Script<'_> {
    /// Every event of the run, which finishes.
    pub(super) fn events(self) -> Vec<RunEvent> {
        let mut writer = Writer {
            script: self,
            at: Duration::ZERO,
            events: Vec::new(),
        };
        let mut number = 0;
        // By number, because settling the size changes the steps.
        while let Some(step) = writer.script.schedule.steps().get(number).copied() {
            writer.step(number, step);
            number += 1;
        }
        let mut events = writer.events;
        close(
            &mut events,
            writer.at,
            CLEAN_UP,
            How::Finished,
            Leftover::None,
        );
        events
    }
}

/// Adds the end of a run to `events`: its folder is removed from `at` on, which takes `time`.
pub(super) fn close(
    events: &mut Vec<RunEvent>,
    at: Duration,
    time: Duration,
    how: How,
    leftover: Leftover,
) {
    let end = End {
        how,
        after: at + time,
        written: written(events),
        limit: None,
        on_drive: None,
    };
    events.extend([
        RunEvent {
            at,
            kind: EventKind::CleaningUp,
        },
        RunEvent {
            at: at + time,
            kind: EventKind::CleanedUp(leftover),
        },
        RunEvent {
            at: at + time,
            kind: EventKind::Ended(end),
        },
    ]);
}

fn written(events: &[RunEvent]) -> Written {
    let bytes = events
        .iter()
        .map(|event| match &event.kind {
            EventKind::FileWritten { bytes, .. } => *bytes,
            EventKind::Measured(measurement)
                if Direction::of(measurement.job.work) == Direction::Writing =>
            {
                measurement.report.bytes
            }
            EventKind::Measured(_)
            | EventKind::Step { .. }
            | EventKind::Live(_)
            | EventKind::Second(_)
            | EventKind::Unseen { .. }
            | EventKind::StopAsked(_)
            | EventKind::WriteEnded(_)
            | EventKind::Settling(_)
            | EventKind::SizeSettled(_)
            | EventKind::Stopping
            | EventKind::CleaningUp
            | EventKind::CleanedUp(_)
            | EventKind::Ended(_) => 0,
        })
        .sum();
    Written {
        bytes,
        is_incomplete: false,
    }
}

struct Writer<'drive> {
    script: Script<'drive>,
    at: Duration,
    events: Vec<RunEvent>,
}

impl Writer<'_> {
    fn say(&mut self, kind: EventKind) {
        self.events.push(RunEvent { at: self.at, kind });
    }

    fn step(&mut self, number: usize, step: Step) {
        self.say(EventKind::Step { number, step });
        match step.action {
            Action::WriteFile { folder, bytes } => self.write_file(folder, bytes),
            Action::ReserveFile { .. } => self.at += Duration::from_millis(10),
            Action::Run(job) => self.job(step.round, job),
        }
    }

    fn write_file(&mut self, folder: Folder, mut bytes: u64) {
        let speed = self.script.performance.file * 1_000;
        let started = self.at;
        if let Some(ScheduledSize::Provisional(_)) = self.script.schedule.file_size() {
            let after = time_for(bytes, speed).min(SETTLE_AFTER);
            let so_far = in_time(speed, after);
            let seen = Speed::of(so_far, after);
            if let Some(seen) = seen {
                self.script.schedule = self.script.schedule.clone().settle(seen);
            }
            self.live_for(speed, after);
            if let Some(seen) = seen {
                self.say(EventKind::Settling(seen.bytes_per_second()));
            }
            if let Some(size) = self.script.schedule.file_size().map(ScheduledSize::size) {
                self.say(EventKind::SizeSettled(size));
                bytes = size.bytes().max(so_far);
            }
        }
        let time = time_for(bytes, speed);
        self.live_for(speed, (started + time).saturating_sub(self.at));
        self.at = started + time;
        self.say(EventKind::FileWritten {
            folder,
            bytes,
            time,
        });
    }

    /// Tells the live value `speed`, as far as the drive counts it.
    fn say_live(&mut self, speed: u64) {
        let is_counted = self.script.evidence != Evidence::Unknown;
        self.say(EventKind::Live(is_counted.then_some(speed)));
    }

    /// Tells the live value for `time`, around `speed` in bytes per second.
    fn live_for(&mut self, speed: u64, time: Duration) {
        let end = self.at + time;
        while self.at + LIVE <= end {
            self.at += LIVE;
            let swing = SWINGS[self.events.len() % SWINGS.len()];
            let live = sway(speed, self.script.performance.swing, swing);
            self.say_live(live);
        }
        self.at = end;
    }

    fn job(&mut self, round: u8, job: Job) {
        if self.script.schedule.sustained_limit().is_some() {
            self.sustained_write(round, job);
            return;
        }
        let speed = self.speed(round, &job) * 1_000;
        self.at += LAUNCH;
        let (elapsed, time) = match job.work {
            Work::Read { warm_up, time } => (warm_up + time, time),
            Work::Write { amount, at_most } => {
                let time = time_for(amount, speed).min(at_most);
                (time, time)
            }
        };
        self.live_for(speed, elapsed);
        self.measured(round, job, in_time(speed, time), time, elapsed);
    }

    /// The speed of `job` in `round`, in kB/s.
    fn speed(&self, round: u8, job: &Job) -> u64 {
        let performance = self.script.performance;
        let direction = Direction::of(job.work);
        let Some((index, workload)) = workload(job) else {
            let curve = match direction {
                Direction::Reading => performance.curve_reading,
                Direction::Writing => performance.curve_writing,
            };
            let [reading, writing] = self.script.factors[0];
            let factor = match direction {
                Direction::Reading => reading,
                Direction::Writing => writing,
            };
            let most = curve.at(job.shape.block_size) * factor / 1_000;
            return Repeats::Around(most, performance.curve_spread).of(round);
        };
        let cell = performance.cell(workload);
        let [reading, writing] = self.script.factors[index];
        let (repeats, factor) = match (direction, job.folder, cell.normal_files) {
            (Direction::Reading, ..) => (cell.reading, reading),
            (Direction::Writing, Folder::NormalFiles, Some(speed)) => {
                (Repeats::Around(speed, 40), writing)
            }
            (Direction::Writing, ..) => (cell.writing, writing),
        };
        repeats.of(round) * factor / 1_000
    }

    /// The seconds are what the drive counts, also of other programs: without its counters there are none.
    fn sustained_write(&mut self, round: u8, job: Job) {
        let Work::Write { amount, at_most } = job.work else {
            return;
        };
        let (mut bytes, mut elapsed) = (0, Duration::ZERO);
        let mut seconds = Vec::new();
        let mut has_dropped = false;
        let mut index = 0;
        // Thousandths of an amount in MB are kB.
        let room = self.script.factors[0][1] * 1_000;
        while elapsed < at_most && bytes < amount {
            let speed = match self.script.performance.sustained {
                Course::Drops(after, before, _) if bytes < after * room => before,
                Course::Drops(_, _, speed) | Course::Steady(speed) => speed,
            };
            let swing = SWINGS[index % SWINGS.len()];
            let swinging = sway(speed * 1_000, self.script.performance.swing, swing);
            let left = amount - bytes;
            if left < swinging {
                // As the runner: a second that the amount cuts short is none.
                let time = time_for(left, swinging);
                bytes = amount;
                elapsed += time;
                self.at += time;
                break;
            }
            let written = swinging;
            bytes += written;
            index += 1;
            elapsed += Duration::from_secs(1);
            self.at += Duration::from_secs(1);
            let second = match self.script.evidence {
                Evidence::Shared => written + of_others(written),
                Evidence::Counted
                | Evidence::SmallReadsFromMemory
                | Evidence::SmallWritesShared
                | Evidence::Unknown => written,
            };
            if self.script.evidence != Evidence::Unknown {
                seconds.push(second);
                self.say(EventKind::Second(second));
            }
            self.say_live(second);
            has_dropped = matches!(course(&seconds), Seen::Dropped(_));
            if has_dropped {
                self.say(EventKind::StopAsked(StopFor::Drop));
                break;
            }
        }
        let by = match (has_dropped, bytes >= amount, elapsed >= at_most) {
            (true, ..) => EndedBy::Drop,
            (false, true, false) => EndedBy::Amount,
            (false, true, true) => EndedBy::AmountAndTime,
            (false, false, _) => EndedBy::Time,
        };
        if has_dropped {
            self.at += LAST_REQUESTS;
        }
        self.say(EventKind::WriteEnded(WriteEnd { by, after: elapsed }));
        self.measured(round, job, bytes, elapsed, elapsed);
    }

    /// Tells that `job` has moved `bytes` in `time`, and as the drive counts it in `elapsed`.
    fn measured(&mut self, round: u8, job: Job, bytes: u64, time: Duration, elapsed: Duration) {
        let shape = job.shape;
        let bytes_per_second = Speed::of(bytes, time).map_or(0, Speed::bytes_per_second);
        let requests = (bytes_per_second / shape.block_size).max(1);
        let latency = Duration::from_nanos(u64::from(shape.depth) * 1_000_000_000 / requests);
        let is_small = shape.access == Access::Random;
        let limited = self.script.performance.limited_by_processor;
        let is_limited = is_small && shape.depth > 1 && limited.contains(&Direction::of(job.work));
        let report = Report {
            fio: format!("fio-{}.{}", FIO.major, FIO.minor),
            error: 0,
            bytes,
            time,
            bytes_per_second,
            requests_per_second: f64::from(u32::try_from(requests).unwrap_or(u32::MAX)),
            latency: Some(latency),
            latency_99: Some(latency * self.script.performance.latency_99 / 10),
            processor: if is_limited {
                Processor {
                    user: 31.0,
                    system: 66.0,
                }
            } else {
                Processor {
                    user: 4.0,
                    system: 9.0,
                }
            },
        };
        let counted = self.counted(&job, in_time(bytes_per_second, elapsed), elapsed);
        let check = Check::of(&job, &report, counted);
        self.say(EventKind::Measured(Box::new(Measurement {
            round,
            job,
            engine: Engine::IoUring,
            report,
            counted,
            check,
        })));
    }

    /// What the drive counts of the `bytes` that `job` moved.
    fn counted(&self, job: &Job, bytes: u64, elapsed: Duration) -> Result<Counted, Unverified> {
        let is_small = job.shape.access == Access::Random;
        let is_reading = Direction::of(job.work) == Direction::Reading;
        let (own, others) = match self.script.evidence {
            Evidence::Unknown => return Err(Unverified::NoDrive),
            Evidence::SmallReadsFromMemory if is_small && is_reading => (bytes / 50, 0),
            Evidence::SmallWritesShared if is_small && !is_reading => (bytes, of_others(bytes)),
            Evidence::Counted | Evidence::SmallReadsFromMemory | Evidence::SmallWritesShared => {
                (bytes, 0)
            }
            Evidence::Shared => (bytes, of_others(bytes)),
        };
        let (read_bytes, written_bytes) = match Direction::of(job.work) {
            Direction::Reading => (own, others),
            Direction::Writing => (others, own),
        };
        Ok(Counted {
            moved: Counters {
                read_bytes,
                written_bytes,
                busy_milliseconds: u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
            },
            elapsed,
        })
    }
}

/// The workload of a quick test that `job` is of, with its number.
fn workload(job: &Job) -> Option<(usize, Workload)> {
    [
        Workload::LargeMany,
        Workload::LargeOne,
        Workload::SmallMany,
        Workload::SmallOne,
    ]
    .into_iter()
    .enumerate()
    .find(|(_, workload)| workload.shape() == job.shape)
}

/// What other programs move beside `bytes` of the test.
const fn of_others(bytes: u64) -> u64 {
    bytes / 4
}

/// What is moved in `time` with `speed` bytes per second.
fn in_time(speed: u64, time: Duration) -> u64 {
    let bytes = u128::from(speed) * time.as_millis() / 1_000;
    u64::try_from(bytes).unwrap_or(u64::MAX)
}

/// How long `bytes` take with `speed` bytes per second, in whole milliseconds.
fn time_for(bytes: u64, speed: u64) -> Duration {
    let milliseconds = u128::from(bytes) * 1_000 / u128::from(speed.max(1));
    Duration::from_millis(u64::try_from(milliseconds).unwrap_or(u64::MAX)).max(LIVE / 250)
}
