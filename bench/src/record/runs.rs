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
    io,
    path::{Path, PathBuf},
};

use super::{
    Entry, LoadError, Loaded,
    clearing::{Clearing, ClearingError},
    read,
};
use crate::{
    crash::{Point, pass},
    file::RunId,
    runner::RUNS,
};

/// Why the records cannot be listed.
#[derive(Debug, thiserror::Error)]
pub enum ListError {
    /// Which of them are cleared cannot be told.
    #[error(transparent)]
    Clearing(#[from] ClearingError),
    /// Their directory cannot be read.
    #[error("the records cannot be read: {0}")]
    Io(#[from] io::Error),
}

/// The records as every reader gets them: by the ID of their run, and without those that were cleared or
/// deleted, also while that goes on. It takes no lock and changes nothing.
///
/// After a record was read two looks decide whether it is given, in this order: whether a "Clear History"
/// that goes on lists it, and whether its directory is still there. One that goes on shows in the first look.
/// One that began and ended while the record was read has removed the directory, which the second finds, since
/// `clearing.json` goes last and an ID is never used again.
#[derive(Clone, Debug)]
pub struct Runs {
    data: PathBuf,
}

impl Runs {
    /// Those in the application's data directory `data`.
    #[must_use]
    pub fn new(data: &Path) -> Self {
        Self {
            data: data.to_path_buf(),
        }
    }

    fn directory(&self) -> PathBuf {
        self.data.join(RUNS)
    }

    /// Reads the record of the run `id`. A journal counts up to its first line that is not whole or not
    /// understood.
    ///
    /// # Errors
    ///
    /// There is none, or not any more; a newer Podokes wrote it; it cannot be read; or it cannot be told
    /// whether it was cleared.
    pub fn load(&self, id: &RunId) -> Result<Loaded, LoadError> {
        let directory = self.directory().join(id.as_str());
        let loaded = read::load_from(&directory);
        pass(Point::RecordRead);
        let clearing = Clearing::read(&self.data)?;
        pass(Point::ClearingLookedAt);
        if is_given(clearing.as_ref(), id, &directory) {
            loaded
        } else {
            Err(LoadError::NotFound)
        }
    }

    /// Every record, the newest first, and after them those that cannot be read. What has not the name of a
    /// run is no record.
    ///
    /// # Errors
    ///
    /// The directory cannot be read, or it cannot be told what was cleared. A directory that does not exist
    /// has no records.
    pub fn list(&self) -> Result<Vec<Entry>, ListError> {
        let directory = self.directory();
        let mut entries = read::list_all(&directory)?;
        pass(Point::RecordRead);
        let clearing = Clearing::read(&self.data)?;
        pass(Point::ClearingLookedAt);
        entries.retain(|entry| {
            is_given(
                clearing.as_ref(),
                &entry.id,
                &directory.join(entry.id.as_str()),
            )
        });
        Ok(entries)
    }
}

/// The two looks. A directory of which it cannot be told whether it is there has an error of its own.
fn is_given(clearing: Option<&Clearing>, id: &RunId, directory: &Path) -> bool {
    clearing.is_none_or(|clearing| !clearing.runs.contains(id))
        && !matches!(directory.try_exists(), Ok(false))
}
