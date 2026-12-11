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

//
// From engine/src/record.rs and engine/src/record/ of Cautes at f5f54ab, reduced to one thread and
// adapted.

//! The run record (docs/architecture.md, "The run record"): one directory per run, written while the
//! run goes on so that a crash leaves evidence, and read back for the history.
//!
//! A [`Recorder`] belongs to the runner: it takes every event, keeps the run's state and writes the
//! files. [`Runs`] reads the records back by replaying their journals. [`Changes`] is the one way to change
//! what is kept as a history: the notes and baselines beside the records ([`Marks`]), and which records there
//! are.

mod change;
mod clearing;
mod deletion;
mod info;
mod key;
mod marks;
mod read;
mod runs;
mod write;

pub use self::{
    change::{ChangeError, Changes, Retention},
    clearing::ClearingError,
    deletion::Deleted,
    info::{DriveInfo, PORTAL, PlaceInfo, RunInfo, Versions, folder_of},
    key::{identity_key, known_identity_key},
    marks::{LONGEST_NOTE, MarkedKind, MarkedPlace, Marks, MarksError, clean as clean_note},
    read::{Entry, LoadError, Loaded, Status, load_from, prune},
    runs::{ListError, Runs, Scanned, Stamp},
    write::{Recorder, Timing},
};

/// The version of every file of a record. Format 2 has the gaps, the request to stop and the end of a
/// sustained write.
pub const FORMAT: u32 = 2;
/// The first version, which has none of them.
const FORMAT_1: u32 = 1;

/// What ran and on what, written once at the start.
const RUN: &str = "run.json";
/// What happened, one [`crate::event::RunEvent`] per line.
const JOURNAL: &str = "journal.jsonl";
/// The speed of the drive, four times a second.
const TRACE: &str = "trace.csv";
/// How the run ended and what the history shows, written once at the end.
const RESULT: &str = "result.json";
/// Held by the live run, so that nobody takes its record for one that has died.
const LIVE: &str = "live.lock";

/// The columns of [`TRACE`]: milliseconds into the run, the number of the step, and the speed.
const TRACE_HEADER: &str = "ms,step,bytes_per_second\n";

#[cfg(test)]
mod tests;

/// `result.json`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct ResultFile {
    format: u32,
    end: crate::event::End,
    results: crate::state::Results,
}
