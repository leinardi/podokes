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

use super::{FORMAT, JOURNAL, LIVE, RESULT, RUN, ResultFile, RunInfo};
use crate::{
    event::{End, EventKind, Failure, How, RunEvent, Written},
    file::RunId,
    files::{CappedReadError, read_capped},
    lock::{ActiveRun, Lock},
    state::{Results, RunState},
};

/// The largest `run.json` or `result.json` that is read.
const MAX_JSON: u64 = 1 << 20;
/// The largest journal that is read. A block-size test writes 78 results of about 2 kB.
const MAX_JOURNAL: u64 = 64 << 20;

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
    /// Whether the journal gives something else than the run wrote at its end: it is damaged, and
    /// the values of `state` are not all there.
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

/// Reads the record in `directory`. A journal counts up to its first line that is not whole or not
/// understood.
///
/// # Errors
///
/// A newer Podokes wrote it, or its description cannot be read.
pub fn load(directory: &Path) -> Result<Loaded, LoadError> {
    // Looked at first: a run that ends meanwhile then is live here, and never one that died.
    let is_live = is_live(directory);
    let info: RunInfo = parse(&read_capped(&directory.join(RUN), MAX_JSON)?)?;
    if directory
        .file_name()
        .is_none_or(|name| name != info.id.as_str())
    {
        return Err(LoadError::AnotherRun);
    }
    let result = match read_capped(&directory.join(RESULT), MAX_JSON) {
        Ok(text) => match parse::<ResultFile>(&text) {
            Ok(result) => Some(result),
            Err(LoadError::Newer(format)) => return Err(LoadError::Newer(format)),
            Err(error) => {
                tracing::warn!("The result of the run {} is not used: {error}", info.id);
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
    let mut state = RunState::default();
    let mut last = Duration::ZERO;
    for line in journal.split_inclusive(|byte| *byte == b'\n') {
        // A line is whole with its end only: a number that was cut is another number.
        let Some(line) = line.strip_suffix(b"\n") else {
            break;
        };
        let Ok(event) = serde_json::from_slice::<RunEvent>(line) else {
            break;
        };
        last = event.at;
        state.apply(&event);
    }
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
    let replayed = state.results();
    let is_damaged = results.as_ref().is_some_and(|results| *results != replayed);
    if is_damaged {
        tracing::warn!("The journal of the run {} is damaged", info.id);
    }
    Ok(Loaded {
        info,
        status,
        state,
        results: results.unwrap_or(replayed),
        is_damaged,
    })
}

/// Whether a live run holds the record in `directory`.
fn is_live(directory: &Path) -> bool {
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

/// The records in the directory `runs`, the newest first, and after them those that cannot be read.
/// What has not the name of a run is no record.
///
/// # Errors
///
/// The directory cannot be read. One that does not exist has no records.
pub fn list(runs: &Path) -> io::Result<Vec<Entry>> {
    let found = match fs::read_dir(runs) {
        Ok(found) => found,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut entries = Vec::new();
    for entry in found {
        let entry = entry?;
        let Some(id) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<RunId>().ok())
        else {
            continue;
        };
        entries.push(Entry {
            id,
            loaded: load(&entry.path()),
        });
    }
    entries.sort_by_key(|entry| {
        let started = entry
            .loaded
            .as_ref()
            .ok()
            .map(|loaded| loaded.info.started_unix_ms);
        std::cmp::Reverse(started)
    });
    Ok(entries)
}

/// Why a record was not deleted.
#[derive(Debug, thiserror::Error)]
pub enum DeleteError {
    /// Its run goes on.
    #[error("the run goes on")]
    Live,
    /// The I/O error.
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Deletes the record of the run `id` in the directory `runs`, whatever is in it.
///
/// # Errors
///
/// The run goes on, or the record cannot be removed.
pub fn delete(runs: &Path, id: &RunId) -> Result<(), DeleteError> {
    let directory = runs.join(id.as_str());
    if is_live(&directory) {
        return Err(DeleteError::Live);
    }
    fs::remove_dir_all(directory)?;
    Ok(())
}

/// Removes the records of runs that measured nothing: those that died before, and those that did not
/// get to remove their own. `_run` is the proof that no
/// run is making its record now.
///
/// # Errors
///
/// The directory cannot be read, or a record not be removed.
pub fn prune(runs: &Path, _run: &ActiveRun) -> Result<(), DeleteError> {
    for entry in list(runs)? {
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
        if is_empty {
            delete(runs, &entry.id)?;
        }
    }
    Ok(())
}
