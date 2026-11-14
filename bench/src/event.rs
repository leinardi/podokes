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
    schedule::{Folder, Job, Step},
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
