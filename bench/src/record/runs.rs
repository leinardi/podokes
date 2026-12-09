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
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::{
    Entry, JOURNAL, LoadError, Loaded, RESULT, RUN,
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

/// When each file of a record that is read was last changed, and its size. A record that has ended does not
/// change, so one that has the same stamp needs not be read again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp([Option<(SystemTime, u64)>; 3]);

impl Stamp {
    fn of(directory: &Path) -> Self {
        Self([RUN, JOURNAL, RESULT].map(|file| {
            let metadata = fs::metadata(directory.join(file)).ok()?;
            Some((metadata.modified().ok()?, metadata.len()))
        }))
    }
}

/// A record that [`Runs::scan`] has found.
#[derive(Debug)]
pub struct Scanned {
    /// The run.
    pub id: RunId,
    /// What its files looked like before they were read.
    pub stamp: Stamp,
    /// Its record; `None` for one that is known.
    pub loaded: Option<Result<Loaded, LoadError>>,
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
        let mut entries = self.given(
            |id, directory| Entry {
                loaded: read::load_from(directory),
                id,
            },
            |entry| &entry.id,
        )?;
        read::sort(&mut entries);
        Ok(entries)
    }

    /// The same records in no order, of which those are not read again that `is_known` knows by their stamp. It is
    /// to know none whose run went on when it was read.
    ///
    /// # Errors
    ///
    /// Those of [`Self::list`].
    pub fn scan(
        &self,
        is_known: impl Fn(&RunId, &Stamp) -> bool,
    ) -> Result<Vec<Scanned>, ListError> {
        self.given(
            |id, directory| {
                // Before the reading, so that a change during it gives another stamp the next time.
                let stamp = Stamp::of(directory);
                Scanned {
                    loaded: (!is_known(&id, &stamp)).then(|| read::load_from(directory)),
                    id,
                    stamp,
                }
            },
            |scanned| &scanned.id,
        )
    }

    /// What `read` makes of each record that is given.
    fn given<T>(
        &self,
        read: impl Fn(RunId, &Path) -> T,
        id: impl Fn(&T) -> &RunId,
    ) -> Result<Vec<T>, ListError> {
        let directory = self.directory();
        let mut found: Vec<T> = read::find(&directory)?
            .into_iter()
            .map(|id| {
                let record = directory.join(id.as_str());
                read(id, &record)
            })
            .collect();
        pass(Point::RecordRead);
        let clearing = Clearing::read(&self.data)?;
        pass(Point::ClearingLookedAt);
        found.retain(|found| {
            let id = id(found);
            is_given(clearing.as_ref(), id, &directory.join(id.as_str()))
        });
        Ok(found)
    }
}

/// The two looks. A directory of which it cannot be told whether it is there has an error of its own.
fn is_given(clearing: Option<&Clearing>, id: &RunId, directory: &Path) -> bool {
    clearing.is_none_or(|clearing| !clearing.runs.contains(id))
        && !matches!(directory.try_exists(), Ok(false))
}
