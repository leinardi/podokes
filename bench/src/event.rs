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

//! What happens in a run, told by the runner in order: to the window or the command line while it
//! runs, and to its record (docs/architecture.md, "The runner").

use std::time::Duration;

use machine::counters::Counters;
use serde::{Deserialize, Serialize};

use crate::{
    fio::{Engine, Report},
    limit::Kept,
    schedule::{Folder, Job, Step, Work},
    test::FileSize,
    verify::{Check, Counted, Unverified},
};

/// Something that happened in a run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunEvent {
    /// The time into the run.
    pub at: Duration,
    /// What happened.
    pub kind: EventKind,
}

/// What happened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    /// A step of the schedule starts.
    Step {
        /// Which one, from 0.
        number: usize,
        /// The step. A limit can have made its job smaller.
        step: Step,
    },
    /// How fast the drive is at the moment, by its counters, in bytes per second. It comes four times
    /// a second while a step runs, also where the drive has no counters that can be read: then it only
    /// says that the time goes on. It is not kept in the journal.
    Live(Option<u64>),
    /// Another second of a sustained write is over, in which the drive counted this many bytes.
    Second(u64),
    /// The counters of the drive could not be followed during a sustained write: a reading failed, one
    /// went back, or the end of a second was read too late. It is told while that goes on, once for each
    /// second, and once for the rest when the counters are back or the job ends. Those that come one
    /// after the other are one gap.
    Unseen {
        /// The time since the last second, or since the last event of this kind.
        time: Duration,
        /// What the drive counted in the whole gap; only the last event of a gap has it, if it is known.
        bytes: Option<u64>,
    },
    /// The runner asks fio to end a sustained write. What the drive counts from then on is no part of
    /// its course.
    StopAsked(StopFor),
    /// A sustained write has ended.
    WriteEnded(WriteEnd),
    /// The application has written a test file.
    FileWritten {
        /// Where.
        folder: Folder,
        /// What was written: its size, or more when it was made smaller on the way.
        bytes: u64,
        /// How long it took.
        time: Duration,
    },
    /// How fast the first test file was written so far, in bytes per second, by which its size is
    /// settled next. It is not kept in the journal.
    Settling(u64),
    /// The automatic size of the test file is settled.
    SizeSettled(FileSize),
    /// A job has its result.
    Measured(Box<Measurement>),
    /// The run was asked to stop.
    Stopping,
    /// The folder of the run is being removed.
    CleaningUp,
    /// It is, or is not.
    CleanedUp(Leftover),
    /// The run is over. Nothing comes after it.
    Ended(End),
}

/// What the runner asked a sustained write to end for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopFor {
    /// Its speed has dropped: there is nothing more to learn.
    Drop,
    /// The user stopped the run.
    User,
    /// The time of the limit of the run is over.
    RunLimit,
    /// fio did not end by itself.
    Overtime,
}

/// The end of a sustained write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteEnd {
    /// What ended it.
    pub by: EndedBy,
    /// How long it took, by the clock of the runner.
    pub after: Duration,
}

/// What ended a sustained write, by what fio and its guard say of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndedBy {
    /// Its drop.
    Drop,
    /// All was written before the time was over.
    Amount,
    /// The time was over with less.
    Time,
    /// All was written, and the time was over.
    AmountAndTime,
    /// The limit of the run.
    RunLimit,
    /// The user.
    User,
    /// An error of the drive.
    Error,
    /// Something else, or it is not known.
    Unknown,
}

impl EndedBy {
    /// Which of its own limits ended `job`, by the `report` alone; `None` when that shows neither.
    #[must_use]
    pub fn limit_of(job: &Job, report: &Report) -> Option<Self> {
        let Work::Write { amount, at_most } = job.work else {
            return None;
        };
        // fio takes and gives whole milliseconds.
        let is_over = report.time.as_millis() >= at_most.as_millis();
        match (report.bytes >= amount, is_over) {
            (true, true) => Some(Self::AmountAndTime),
            (true, false) => Some(Self::Amount),
            (false, true) => Some(Self::Time),
            (false, false) => None,
        }
    }
}

/// The result of a job.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    /// The round it belongs to, from 1.
    pub round: u8,
    /// The job, as it ran.
    pub job: Job,
    /// The engine it ran with.
    pub engine: Engine,
    /// What fio says.
    pub report: Report,
    /// What the drive counted, or why that says nothing.
    pub counted: Result<Counted, Unverified>,
    /// What both together say.
    pub check: Check,
}

/// Whether something of the test is left on the drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leftover {
    /// Nothing.
    None,
    /// The folder, which is removed at the next start or when its drive is back.
    Folder,
}

/// The end of a run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct End {
    /// How it ended.
    pub how: How,
    /// How long it ran.
    pub after: Duration,
    /// What it wrote, by its own count: the test files and what fio says.
    pub written: Written,
    /// Whether it kept to its limit, if it had one.
    pub limit: Option<LimitKept>,
    /// What the drive counted from the start to the end, for anyone. It is evidence beside the own
    /// count, not a check of it.
    pub on_drive: Option<Counters>,
}

/// How a run ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// Every step ran.
    Finished,
    /// The user stopped it.
    Stopped,
    /// Its limit was reached before its last step.
    LimitReached,
    /// It could not go on.
    Failed(Failure),
}

/// Why a run could not go on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Failure {
    /// There is no fio.
    FioMissing,
    /// fio, or the program that starts it, does not work: what is known of it, in English.
    FioFailed(String),
    /// The system has neither engine.
    NoEngine,
    /// The folder of the test could not be made or is not the one that was made: why, in English.
    Folder(String),
    /// The drive was unplugged.
    Unplugged,
    /// The drive's counters could not be read any more just before a sustained write, which needs them.
    NoCounters,
    /// Something else filled the place.
    Full,
    /// The place became read-only.
    ReadOnly,
    /// The drive could not read.
    ReadError,
    /// The drive could not write.
    WriteError,
    /// Podokes was closed during the test. No run says this of itself: it is what the record of one
    /// says that has no end.
    Closed,
}

/// What a run wrote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    /// The bytes that were reported.
    pub bytes: u64,
    /// Whether a job did not say how much it wrote, so that there are more.
    pub is_incomplete: bool,
}

/// Whether a run kept to its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitKept {
    /// Whether it did to the bytes.
    pub bytes: Kept,
    /// How long after its time the last request ended, if it did.
    pub late: Option<Duration>,
}
