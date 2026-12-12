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
    analysis::{Course, Drop, JUDGED_FROM, Summary, course, full_speed, is_uneven, total},
    event::{End, EndedBy, EventKind, How, Leftover, Measurement, RunEvent, StopFor, WriteEnd},
    schedule::{Action, BLOCK_SIZE_ROUNDS, Folder, Job, Step, Work, block_sizes},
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

/// A time in which the counters of the drive could not be followed during a sustained write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gap {
    /// How many whole seconds were counted before it.
    pub after: usize,
    /// How long it is, or was when the run or its journal ended.
    pub time: Duration,
    /// What the drive counted in it, if that is known.
    pub bytes: Option<u64>,
}

/// Whether the counters of the drive were followed all the time of a sustained write, until the
/// runner asked fio to end it or it ended by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Coverage {
    /// They were.
    #[default]
    Whole,
    /// There is a gap.
    WithGap,
    /// A record of format 1 does not say.
    NotRecorded,
    /// They were not followed at all, as a record of format 1 of a place without counters shows.
    NotFollowed,
}

/// The request of the runner that fio ends a sustained write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StopAsked {
    /// What for.
    pub what_for: StopFor,
    /// How many whole seconds were counted before it.
    pub after: usize,
}

/// A run, as far as it is known.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RunState {
    /// Where it is.
    pub phase: Phase,
    /// What runs.
    pub step: Option<CurrentStep>,
    /// The last job that was started, which stays when nothing runs any more: its limits are those that
    /// the runner gave it.
    pub job: Option<Job>,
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
    /// What the drive counted in each second of a sustained write so far.
    pub seconds: Vec<u64>,
    /// The gaps between them.
    pub gaps: Vec<Gap>,
    /// Whether there is a gap that keeps the seconds from having a course.
    pub coverage: Coverage,
    /// How long the counters could not be followed before the runner asked fio to end the write. A gap
    /// can go on after that.
    pub unseen: Duration,
    /// When a sustained write was asked to end, if it was.
    pub stop_asked: Option<StopAsked>,
    /// How a sustained write ended, once it has.
    pub write_end: Option<WriteEnd>,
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
                // Another attempt at the same step replaces what the one before gave.
                if self.step.is_some_and(|current| current.number == *number) {
                    self.forget_write();
                }
                if let Action::Run(job) = step.action {
                    self.job = Some(job);
                }
                self.step = Some(CurrentStep {
                    number: *number,
                    step: *step,
                    since: event.at,
                });
            }
            EventKind::Live(speed) => self.live = *speed,
            EventKind::Second(bytes) => self.seconds.push(*bytes),
            EventKind::Unseen { time, bytes } => self.add_unseen(*time, *bytes),
            EventKind::StopAsked(what_for) => {
                self.stop_asked = Some(StopAsked {
                    what_for: *what_for,
                    after: self.seconds.len(),
                });
            }
            EventKind::WriteEnded(end) => self.write_end = Some(*end),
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

    fn forget_write(&mut self) {
        self.seconds.clear();
        self.gaps.clear();
        self.coverage = Coverage::default();
        self.unseen = Duration::ZERO;
        self.stop_asked = None;
        self.write_end = None;
    }

    fn add_unseen(&mut self, time: Duration, bytes: Option<u64>) {
        if self.stop_asked.is_none() {
            self.coverage = Coverage::WithGap;
            self.unseen = self.unseen.saturating_add(time);
        }
        let after = self.seconds.len();
        match self.gaps.last_mut() {
            Some(gap) if gap.after == after => {
                gap.time = gap.time.saturating_add(time);
                gap.bytes = bytes;
            }
            Some(_) | None => self.gaps.push(Gap { after, time, bytes }),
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

    /// The seconds that a course is told of: those before the runner asked fio to end the write.
    #[must_use]
    pub fn course_seconds(&self) -> &[u64] {
        let asked = self.stop_asked.map_or(usize::MAX, |asked| asked.after);
        self.seconds.get(..asked).unwrap_or(&self.seconds)
    }

    /// The gaps between those seconds, and one behind them that had begun before the request. Of one that went on after
    /// the request nobody knows what the drive had counted by then.
    #[must_use]
    pub fn course_gaps(&self) -> Vec<Gap> {
        let Some(asked) = self.stop_asked else {
            return self.gaps.clone();
        };
        let (before, rest) = self
            .gaps
            .split_at(self.gaps.partition_point(|gap| gap.after < asked.after));
        let between: Duration = before.iter().map(|gap| gap.time).sum();
        let left = self.unseen.saturating_sub(between);
        let last = rest.first().filter(|_| !left.is_zero()).map(|gap| Gap {
            time: gap.time.min(left),
            bytes: gap.bytes.filter(|_| gap.time <= left),
            ..*gap
        });
        before.iter().copied().chain(last).collect()
    }

    /// What the seconds of a sustained write show so far; `None` when nothing can be told of them,
    /// because of a gap or because the drive did not write what fio did.
    #[must_use]
    pub fn course(&self) -> Option<Course> {
        let is_of_drive = self
            .values
            .iter()
            .all(|value| value.trust() != Some(Trust::NotFromDrive));
        let is_followed = match self.coverage {
            Coverage::Whole | Coverage::NotRecorded => true,
            Coverage::WithGap | Coverage::NotFollowed => false,
        };
        (is_followed && is_of_drive).then(|| course(self.course_seconds()))
    }

    /// What the history shows of the run.
    #[must_use]
    pub fn results(&self) -> Results {
        let was_followed =
            !self.seconds.is_empty() || !self.gaps.is_empty() || self.write_end.is_some();
        let sustained = was_followed.then(|| {
            let course = self.course();
            Sustained {
                course,
                is_uneven: course.is_some() && is_uneven(self.course_seconds()),
                seconds: self.seconds.len(),
                after_request: self.seconds.len() - self.course_seconds().len(),
                counted: total(&self.seconds),
                gaps: self.gaps.clone(),
                end: self.write_end,
            }
        });
        Results {
            values: self.value_results(),
            sustained,
        }
    }

    /// What Podokes wrote of this run when its records had format 1: every curve had a course.
    pub(crate) fn results_of_format_1(&self) -> Results {
        let sustained = (!self.seconds.is_empty()).then(|| Sustained {
            course: Some(course(&self.seconds)),
            is_uneven: is_uneven(&self.seconds),
            seconds: self.seconds.len(),
            after_request: 0,
            counted: total(&self.seconds),
            gaps: Vec::new(),
            end: None,
        });
        Results {
            values: self.value_results(),
            sustained,
        }
    }

    fn value_results(&self) -> Vec<ValueResult> {
        self.values.iter().filter_map(Value::result).collect()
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

    /// What a sustained write found, for everyone who says it. `None` where its seconds have no course, and for a
    /// record that `is_damaged`. Of a test that failed only a drop is certain: that there was none until then says
    /// nothing.
    #[must_use]
    pub fn finding(&self, how: &How, is_damaged: bool) -> Option<Finding> {
        let sustained = self.sustained.as_ref().filter(|_| !is_damaged)?;
        let course = sustained.course?;
        let ended_by = match how {
            How::Stopped => EndedBy::User,
            How::Failed(_) if !matches!(course, Course::Dropped(_)) => return None,
            How::Finished | How::LimitReached | How::Failed(_) => {
                sustained.end.map_or(EndedBy::Unknown, |end| end.by)
            }
        };
        Some(Finding { course, ended_by })
    }
}

/// What a sustained write found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    /// Whether its speed dropped.
    pub course: Course,
    /// What ended it.
    pub ended_by: EndedBy,
}

impl Finding {
    /// The drop, if there was one.
    #[must_use]
    pub const fn drop(&self) -> Option<Drop> {
        match self.course {
            Course::Dropped(drop) => Some(drop),
            Course::TooShort | Course::NoDrop | Course::TooLate => None,
        }
    }
}

impl Sustained {
    /// Whether the text has to say that the speed swings: it does, for long enough to tell that from a fall.
    #[must_use]
    pub const fn swings(&self) -> bool {
        self.is_uneven && self.course_seconds() >= JUDGED_FROM
    }

    /// How many seconds its course is told of.
    #[must_use]
    pub const fn course_seconds(&self) -> usize {
        self.seconds.saturating_sub(self.after_request)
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

/// What a sustained write showed, all of it by the drive's counters, which count every program.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sustained {
    /// Whether the speed dropped; `None` when that cannot be told.
    #[serde(default)]
    pub course: Option<Course>,
    /// Whether it swings around its level.
    pub is_uneven: bool,
    /// How many seconds were counted.
    pub seconds: usize,
    /// How many of them came after the runner had asked fio to end the write: the course says nothing of
    /// them.
    #[serde(default)]
    pub after_request: usize,
    /// What the drive counted in them.
    #[serde(alias = "written")]
    pub counted: u64,
    /// The gaps between them.
    #[serde(default)]
    pub gaps: Vec<Gap>,
    /// How it ended; `None` when it has not, or in the results of format 1.
    #[serde(default)]
    pub end: Option<WriteEnd>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_gaps_of_a_course_end_with_the_request() {
        let gap = |after, seconds| Gap {
            after,
            time: Duration::from_secs(seconds),
            bytes: Some(1),
        };
        let mut state = RunState {
            seconds: vec![1; 20],
            gaps: vec![gap(5, 2), gap(12, 4), gap(15, 3)],
            unseen: Duration::from_secs(9),
            ..RunState::default()
        };
        assert_eq!(
            (state.course_seconds().len(), state.course_gaps()),
            (20, state.gaps.clone())
        );
        let ask = |state: &mut RunState, after, unseen| {
            state.unseen = Duration::from_secs(unseen);
            state.stop_asked = Some(StopAsked {
                what_for: StopFor::User,
                after,
            });
            assert_eq!(state.course_seconds().len(), after);
            state.course_gaps()
        };
        // The last one began with the request.
        assert_eq!(ask(&mut state, 15, 6), [gap(5, 2), gap(12, 4)]);
        // It had ended before.
        assert_eq!(ask(&mut state, 15, 9), state.gaps);
        // It had begun before and went on: its bytes are those of the time after the request too.
        let open = Gap {
            bytes: None,
            ..gap(15, 1)
        };
        assert_eq!(ask(&mut state, 15, 7), [gap(5, 2), gap(12, 4), open]);
        assert_eq!(ask(&mut state, 0, 0), []);
    }
}
