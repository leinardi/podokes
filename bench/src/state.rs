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

//! The state of a run (docs/architecture.md, "Run state"): a plain value that only
//! [`RunState::apply`] changes, so that the runner, the window and the history, which replays a
//! record, see the same run the same way. It has no text: who shows it words it.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{
    analysis::{Course, Summary, course, full_speed, is_uneven, total},
    event::{End, EventKind, How, Leftover, Measurement, RunEvent},
    schedule::{BLOCK_SIZE_ROUNDS, Folder, Step, Work, block_sizes},
    speed::Speed,
    test::{FileSize, Shape},
    verify::Trust,
};

/// Where a run is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Nothing runs yet.
    #[default]
    Starting,
    /// The steps run.
    Working,
    /// It was asked to stop, and what runs is ending.
    Stopping,
    /// Its folder is being removed.
    CleaningUp,
    /// It is over.
    Over,
}

/// Whether a value is of reading or of writing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Reading.
    Reading,
    /// Writing.
    Writing,
}

impl Direction {
    /// What a job does.
    #[must_use]
    pub const fn of(work: Work) -> Self {
        match work {
            Work::Read { .. } => Self::Reading,
            Work::Write { .. } => Self::Writing,
        }
    }
}

/// Which value of a test it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ValueId {
    /// The folder of the file.
    pub folder: Folder,
    /// The shape of the requests.
    pub shape: Shape,
    /// What was done.
    pub direction: Direction,
}

/// A value with its repeats, in the order they were measured.
#[derive(Clone, Debug, PartialEq)]
pub struct Value {
    /// Which one.
    pub id: ValueId,
    /// The repeats, at least one.
    pub repeats: Vec<Measurement>,
}

impl Value {
    /// The median and the range of its repeats.
    #[must_use]
    pub fn summary(&self) -> Option<Summary> {
        let speeds: Vec<u64> = self
            .repeats
            .iter()
            .map(|repeat| repeat.report.bytes_per_second)
            .collect();
        Summary::of(&speeds)
    }

    /// What the history shows of it.
    #[must_use]
    pub fn result(&self) -> Option<ValueResult> {
        let summary = self.summary()?;
        Some(ValueResult {
            id: self.id,
            summary,
            trust: self.trust()?,
            varied_a_lot: summary.varied_a_lot(),
            other_activity: self.has_other_activity(),
            limited_by_processor: self.is_limited_by_processor(),
        })
    }

    /// Whether it is the drive's: what the least trusted repeat is.
    #[must_use]
    pub fn trust(&self) -> Option<Trust> {
        let doubt = |trust| match trust {
            Trust::Verified => 0,
            Trust::NotVerified(_) => 1,
            Trust::NotFromDrive => 2,
        };
        self.repeats
            .iter()
            .map(|repeat| repeat.check.trust)
            .max_by_key(|trust| doubt(*trust))
    }

    /// Whether other programs used the drive during a repeat.
    #[must_use]
    pub fn has_other_activity(&self) -> bool {
        self.repeats
            .iter()
            .any(|repeat| repeat.check.other_activity)
    }

    /// Whether the processor was the limit in a repeat.
    #[must_use]
    pub fn is_limited_by_processor(&self) -> bool {
        self.repeats
            .iter()
            .any(|repeat| repeat.check.limited_by_processor)
    }
}

/// The step that runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurrentStep {
    /// Which one of the schedule, from 0.
    pub number: usize,
    /// The step.
    pub step: Step,
    /// When it started, in the time of the run.
    pub since: Duration,
}

/// A run, as far as it is known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunState {
    /// Where it is.
    pub phase: Phase,
    /// What runs.
    pub step: Option<CurrentStep>,
    /// The round it is in, or was in when it ended, from 1; 0 before the first step.
    pub round: u8,
    /// The size of the test file, once it is settled, if it is an automatic one.
    pub file_size: Option<FileSize>,
    /// How fast the application wrote its last test file.
    pub writing: Option<Speed>,
    /// What the run wrote, in bytes: its test files and what fio says of its jobs.
    pub written: u64,
    /// The values so far, in the order they were first measured.
    pub values: Vec<Value>,
    /// What a sustained write wrote in each second so far.
    pub seconds: Vec<u64>,
    /// How fast the drive is at the moment, in bytes per second.
    pub live: Option<u64>,
    /// What is left on the drive, once that is known.
    pub leftover: Option<Leftover>,
    /// How the run ended.
    pub end: Option<End>,
}

impl RunState {
    /// Changes the state by what happened. After its end nothing does.
    pub fn apply(&mut self, event: &RunEvent) {
        if self.end.is_some() {
            return;
        }
        match &event.kind {
            EventKind::Step { number, step } => {
                self.phase = Phase::Working;
                self.round = step.round;
                self.live = None;
                self.step = Some(CurrentStep {
                    number: *number,
                    step: *step,
                    since: event.at,
                });
            }
            EventKind::Live(speed) => self.live = *speed,
            EventKind::Second(bytes) => self.seconds.push(*bytes),
            EventKind::FileWritten { bytes, time, .. } => {
                self.live = None;
                self.written = self.written.saturating_add(*bytes);
                self.writing = Speed::of(*bytes, *time);
            }
            EventKind::Settling(_) => {}
            EventKind::SizeSettled(size) => self.file_size = Some(*size),
            EventKind::Measured(measurement) => {
                self.live = None;
                self.add(measurement);
            }
            EventKind::Stopping => self.phase = Phase::Stopping,
            EventKind::CleaningUp => {
                self.phase = Phase::CleaningUp;
                self.step = None;
                self.live = None;
            }
            EventKind::CleanedUp(leftover) => self.leftover = Some(*leftover),
            EventKind::Ended(end) => {
                self.phase = Phase::Over;
                self.step = None;
                self.live = None;
                self.end = Some(end.clone());
            }
        }
    }

    fn add(&mut self, measurement: &Measurement) {
        if let Work::Write { .. } = measurement.job.work {
            self.written = self.written.saturating_add(measurement.report.bytes);
        }
        let id = ValueId {
            folder: measurement.job.folder,
            shape: measurement.job.shape,
            direction: Direction::of(measurement.job.work),
        };
        let measurement = measurement.clone();
        match self.values.iter_mut().find(|value| value.id == id) {
            Some(value) => value.repeats.push(measurement),
            None => self.values.push(Value {
                id,
                repeats: vec![measurement],
            }),
        }
    }

    /// Whether anything was measured. A run without is not kept.
    #[must_use]
    pub const fn has_values(&self) -> bool {
        !self.values.is_empty() || !self.seconds.is_empty()
    }

    /// What the history shows of the run.
    #[must_use]
    pub fn results(&self) -> Results {
        let values = self.values.iter().filter_map(Value::result).collect();
        let sustained = (!self.seconds.is_empty()).then(|| Sustained {
            course: course(&self.seconds),
            is_uneven: is_uneven(&self.seconds),
            seconds: self.seconds.len(),
            written: total(&self.seconds),
        });
        Results { values, sustained }
    }
}

/// What the history shows of a run.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Results {
    /// Its values, in the order they were first measured.
    pub values: Vec<ValueResult>,
    /// What a sustained write showed.
    pub sustained: Option<Sustained>,
}

impl Results {
    /// What a test of block sizes found, for everyone who says it. `None` unless the test, which ended as `how`
    /// says, finished with three repeats of every size in both directions, none of them known not to come from the
    /// drive. A record that `is_damaged` has nothing to say either, which its values alone do not show.
    #[must_use]
    pub fn full_speeds(&self, how: &How, is_damaged: bool) -> Option<FullSpeeds> {
        if *how != How::Finished || is_damaged {
            return None;
        }
        let of = |direction| {
            let median = |size| {
                let value = self.values.iter().find(|value| {
                    value.id.folder == Folder::Drive
                        && value.id.direction == direction
                        && value.id.shape.block_size == size
                })?;
                let counts = value.summary.repeats == usize::from(BLOCK_SIZE_ROUNDS)
                    && value.trust != Trust::NotFromDrive;
                counts.then_some((size, value.summary.median))
            };
            let medians: Vec<(u64, u64)> = block_sizes()
                .into_iter()
                .map(median)
                .collect::<Option<_>>()?;
            Some(FullSpeed {
                highest: medians.iter().map(|(_, median)| *median).max()?,
                from: full_speed(&medians)?,
            })
        };
        Some(FullSpeeds {
            reading: of(Direction::Reading)?,
            writing: of(Direction::Writing)?,
        })
    }
}

/// What a test of block sizes found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FullSpeeds {
    /// Reading.
    pub reading: FullSpeed,
    /// Writing.
    pub writing: FullSpeed,
}

/// The full speed of a direction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FullSpeed {
    /// The highest median, in bytes per second.
    pub highest: u64,
    /// The smallest block size that reaches 90 % of it.
    pub from: u64,
}

/// A value of a run without its repeats.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueResult {
    /// Which one.
    pub id: ValueId,
    /// The median and the range.
    pub summary: Summary,
    /// Whether it is the drive's.
    pub trust: Trust,
    /// Whether its repeats lie far apart.
    pub varied_a_lot: bool,
    /// Whether other programs used the drive meanwhile.
    pub other_activity: bool,
    /// Whether the processor was the limit.
    pub limited_by_processor: bool,
}

/// What a sustained write showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sustained {
    /// Whether the speed dropped.
    pub course: Course,
    /// Whether it swings around its level.
    pub is_uneven: bool,
    /// How many seconds were recorded.
    pub seconds: usize,
    /// What was written in them, by the drive's counters.
    pub written: u64,
}
