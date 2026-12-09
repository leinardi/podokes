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

use std::{fs, io, path::Path, time::Duration};

use serde::Deserialize;

use super::{
    FORMAT, FORMAT_1, JOURNAL, LIVE, RESULT, RUN, ResultFile, RunInfo, clearing::ClearingError,
    deletion::remove_directory,
};
use crate::{
    event::{End, EndedBy, EventKind, Failure, How, RunEvent, WriteEnd, Written},
    file::RunId,
    files::{CappedReadError, read_capped},
    lock::{ActiveRun, Lock},
    state::{Coverage, Results, RunState},
    test::Kind,
};

/// The largest `run.json` or `result.json` that is read.
const MAX_JSON: u64 = 1 << 20;
/// The largest journal that is read. A block-size test writes 78 results of about 2 kB.
const MAX_JOURNAL: u64 = 64 << 20;
/// Two seconds that a runner of format 1 told in less than this were made up from one reading, after
/// a time without any.
const APART: Duration = Duration::from_millis(500);

/// Why a record cannot be read. It is left as it is.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    /// A newer Podokes wrote it.
    #[error("the record has format {0}, which is newer than {FORMAT}")]
    Newer(u32),
    /// A file of it cannot be read.
    #[error(transparent)]
    Read(#[from] CappedReadError),
    /// A file of it holds something else.
    #[error("the record is not understood: {0}")]
    NotUnderstood(#[from] serde_json::Error),
    /// It is the record of another run than its name says.
    #[error("the record has the name of another run")]
    AnotherRun,
    /// There is none, or not any more.
    #[error("there is no such record")]
    NotFound,
    /// Whether it was cleared cannot be told.
    #[error(transparent)]
    Clearing(#[from] ClearingError),
}

/// Whether the run of a record goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// It goes on, in this process or another one.
    Live,
    /// It ended.
    Ended,
    /// It died with the application.
    Died,
}

/// A record that was read back.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    /// What ran and on what.
    pub info: RunInfo,
    /// Whether it goes on.
    pub status: Status,
    /// The state its journal gives. A run that died has failed, with [`Failure::Closed`].
    pub state: RunState,
    /// What the history shows: what the run wrote at its end, or for one that wrote nothing what its
    /// journal gives.
    pub results: Results,
    /// Whether what the run wrote at its end is not understood, or its journal gives other results or
    /// another end: it is damaged, and the values of `state` may not be all there. One that wrote
    /// nothing, because it died before, is not.
    pub is_damaged: bool,
}

/// Only the version of a file, which is read before the rest.
#[derive(Deserialize)]
struct Format {
    format: u32,
}

fn parse<'text, T: Deserialize<'text>>(text: &'text [u8]) -> Result<T, LoadError> {
    let Format { format } = serde_json::from_slice(text)?;
    if format > FORMAT {
        return Err(LoadError::Newer(format));
    }
    Ok(serde_json::from_slice(text)?)
}

/// Reads the record in `directory`, whether or not it still belongs to the history. It is for the records of
/// the tests: everything else reads them by their ID, through [`super::Runs`].
///
/// # Errors
///
/// A newer Podokes wrote it, or its description cannot be read.
pub fn load_from(directory: &Path) -> Result<Loaded, LoadError> {
    // Looked at first: a run that ends meanwhile then is live here, and never one that died.
    let is_live = is_live(directory);
    let info: RunInfo = parse(&read_capped(&directory.join(RUN), MAX_JSON)?)?;
    if directory
        .file_name()
        .is_none_or(|name| name != info.id.as_str())
    {
        return Err(LoadError::AnotherRun);
    }
    let mut is_damaged = false;
    let result = match read_capped(&directory.join(RESULT), MAX_JSON) {
        Ok(text) => match parse::<ResultFile>(&text) {
            Ok(result) => Some(result),
            Err(LoadError::Newer(format)) => return Err(LoadError::Newer(format)),
            Err(error) => {
                tracing::warn!("The result of the run {} is not used: {error}", info.id);
                is_damaged = true;
                None
            }
        },
        Err(CappedReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let journal = match read_capped(&directory.join(JOURNAL), MAX_JOURNAL) {
        Ok(journal) => journal,
        Err(CappedReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error.into()),
    };
    let Replay {
        mut state,
        last,
        has_shared_seconds,
    } = replay(&journal);
    is_damaged |= result
        .as_ref()
        .is_some_and(|result| state.end.as_ref() != Some(&result.end));
    let status = if is_live {
        Status::Live
    } else if state.end.is_some() || result.is_some() {
        Status::Ended
    } else {
        Status::Died
    };
    let (end, results) = result.map_or((None, None), |result| {
        (Some(result.end), Some(result.results))
    });
    let end = match status {
        Status::Live => None,
        Status::Ended => end,
        Status::Died => Some(End {
            how: How::Failed(Failure::Closed),
            after: last,
            written: Written {
                bytes: state.written,
                is_incomplete: true,
            },
            limit: None,
            on_drive: None,
        }),
    };
    if let Some(end) = end {
        state.apply(&RunEvent {
            at: end.after,
            kind: EventKind::Ended(end),
        });
    }
    let is_format_1 = info.format <= FORMAT_1;
    let replayed = if is_format_1 {
        state.results_of_format_1()
    } else {
        state.results()
    };
    is_damaged |= results.as_ref().is_some_and(|results| *results != replayed);
    if is_damaged {
        tracing::warn!("The record of the run {} is damaged", info.id);
    }
    if is_format_1 && matches!(info.test.kind, Kind::SustainedWrite(_)) {
        complete_format_1(&mut state, has_shared_seconds);
    }
    Ok(Loaded {
        results: match results {
            Some(results) if is_damaged => results,
            Some(_) | None => state.results(),
        },
        info,
        status,
        state,
        is_damaged,
    })
}

/// What a journal gives.
struct Replay {
    state: RunState,
    /// The time of its last event.
    last: Duration,
    /// Whether some of the seconds of a sustained write came at once.
    has_shared_seconds: bool,
}

/// Replays `journal` up to its first line that is not whole or not understood.
fn replay(journal: &[u8]) -> Replay {
    let mut replay = Replay {
        state: RunState::default(),
        last: Duration::ZERO,
        has_shared_seconds: false,
    };
    let mut second: Option<Duration> = None;
    for line in journal.split_inclusive(|byte| *byte == b'\n') {
        // A line is whole with its end only: a number that was cut is another number.
        let Some(line) = line.strip_suffix(b"\n") else {
            break;
        };
        let Ok(event) = serde_json::from_slice::<RunEvent>(line) else {
            break;
        };
        if let EventKind::Second(_) = event.kind {
            let is_soon = |before| event.at.saturating_sub(before) < APART;
            replay.has_shared_seconds |= second.is_some_and(is_soon);
            second = Some(event.at);
        }
        replay.last = event.at;
        replay.state.apply(&event);
    }
    replay
}

/// Adds what can still be told of a sustained write whose record has format 1: it says neither whether
/// the counters were followed all the time nor what ended the write.
fn complete_format_1(state: &mut RunState, has_shared_seconds: bool) {
    state.coverage = if state.seconds.is_empty() {
        Coverage::NotFollowed
    } else if has_shared_seconds {
        Coverage::WithGap
    } else {
        Coverage::NotRecorded
    };
    let measured = state.values.first().and_then(|value| value.repeats.first());
    state.write_end = measured.map(|measured| WriteEnd {
        by: EndedBy::limit_of(&measured.job, &measured.report).unwrap_or(EndedBy::Unknown),
        after: measured
            .counted
            .map_or(measured.report.time, |counted| counted.elapsed),
    });
}

/// Whether a live run holds the record in `directory`.
pub(super) fn is_live(directory: &Path) -> bool {
    let lock = directory.join(LIVE);
    // Only what is there is locked: looking at a record makes no file in it.
    Lock::is_held(&lock).unwrap_or_else(|error| {
        if error.kind() != io::ErrorKind::NotFound {
            tracing::warn!("Whether a run goes on cannot be told, so it is taken to: {error}");
        }
        error.kind() != io::ErrorKind::NotFound
    })
}

/// A record in the directory of records.
#[derive(Debug)]
pub struct Entry {
    /// The run.
    pub id: RunId,
    /// Its record.
    pub loaded: Result<Loaded, LoadError>,
}

/// The runs that have a record in the directory `runs`, whether or not they are being cleared.
pub(super) fn find(runs: &Path) -> io::Result<Vec<RunId>> {
    let entries = match fs::read_dir(runs) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for entry in entries {
        let name = entry?.file_name();
        found.extend(name.to_str().and_then(|name| name.parse::<RunId>().ok()));
    }
    Ok(found)
}

/// The records in the directory `runs`, the newest first, and after them those that cannot be read, whether
/// or not they are being cleared.
pub(super) fn list_all(runs: &Path) -> io::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = find(runs)?
        .into_iter()
        .map(|id| Entry {
            loaded: load_from(&runs.join(id.as_str())),
            id,
        })
        .collect();
    sort(&mut entries);
    Ok(entries)
}

/// Puts the newest of `entries` first, and those that cannot be read last.
pub(super) fn sort(entries: &mut [Entry]) {
    entries.sort_by_key(|entry| {
        let started = entry
            .loaded
            .as_ref()
            .ok()
            .map(|loaded| loaded.info.started_unix_ms);
        std::cmp::Reverse(started)
    });
}

/// Removes the records of runs that measured nothing: those that died before, and those that did not
/// get to remove their own. `_run` is the proof that no
/// run is making its record now.
///
/// # Errors
///
/// The directory cannot be read, or a record not be removed.
pub fn prune(runs: &Path, _run: &ActiveRun) -> io::Result<()> {
    for entry in list_all(runs)? {
        let is_empty = match &entry.loaded {
            Ok(loaded) => {
                loaded.status != Status::Live
                    && !loaded.state.has_values()
                    && loaded.results == Results::default()
            }
            // The run died before its description was written.
            Err(LoadError::Read(CappedReadError::Io(error))) => {
                error.kind() == io::ErrorKind::NotFound
            }
            Err(_) => false,
        };
        let directory = runs.join(entry.id.as_str());
        if is_empty && !is_live(&directory) {
            remove_directory(&directory)?;
        }
    }
    Ok(())
}
