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

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use super::deletion::FolderName;
use crate::{
    file::RunId,
    files::{CappedReadError, read_capped, replace},
};

/// The file in the application's data directory.
const FILE: &str = "clearing.json";
const FORMAT: u32 = 1;
/// The largest one that is read: a run is 40 bytes in it.
const MAX: u64 = 16 << 20;

/// Why it cannot be told which records "Clear History" has cleared. Until that is known none is given.
#[derive(Debug, thiserror::Error)]
pub enum ClearingError {
    /// The file cannot be read.
    #[error("the list of the results that are being cleared cannot be read: {0}")]
    Read(#[from] CappedReadError),
    /// The file holds something else.
    #[error("the list of the results that are being cleared is not understood: {0}")]
    NotUnderstood(#[from] serde_json::Error),
    /// A newer Podokes wrote it.
    #[error("the list of the results that are being cleared has the newer format {0}")]
    Newer(u32),
}

/// `clearing.json`: that a "Clear History" goes on, and what it removes. From when it is there the runs
/// it lists are gone for every reader, and it is the last thing that is removed.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Clearing {
    format: u32,
    /// The records, those that cannot be read too.
    pub(super) runs: BTreeSet<RunId>,
    /// The folders of deleted records.
    pub(super) deletions: Vec<FolderName>,
}

/// Only the version of the file, which is read before the rest.
#[derive(Deserialize)]
struct Format {
    format: u32,
}

impl Clearing {
    pub(super) const fn new(runs: BTreeSet<RunId>, deletions: Vec<FolderName>) -> Self {
        Self {
            format: FORMAT,
            runs,
            deletions,
        }
    }

    /// The one that goes on in the directory `data`, if one does.
    pub(super) fn read(data: &Path) -> Result<Option<Self>, ClearingError> {
        let text = match read_capped(&path(data), MAX) {
            Ok(text) => text,
            Err(CappedReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
        };
        let Format { format } = serde_json::from_slice(&text)?;
        if format > FORMAT {
            return Err(ClearingError::Newer(format));
        }
        Ok(Some(serde_json::from_slice(&text)?))
    }

    /// Whether there is one, whatever is in it.
    pub(super) fn exists(data: &Path) -> io::Result<bool> {
        path(data).try_exists()
    }

    /// Begins it: with this the history is cleared.
    pub(super) fn write(&self, data: &Path) -> io::Result<()> {
        replace(&path(data), &serde_json::to_vec_pretty(self)?)
    }

    /// Ends it. The directory is not synced yet.
    pub(super) fn remove(data: &Path) -> io::Result<()> {
        fs::remove_file(path(data))
    }
}

fn path(data: &Path) -> PathBuf {
    data.join(FILE)
}
