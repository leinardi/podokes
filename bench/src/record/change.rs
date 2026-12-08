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

//! Every change of the history but the records that a run writes itself
//! (docs/architecture.md, "Notes, baselines and deleting"). A change that is cut off at any point is
//! finished by [`Changes::recover`] or by the next change.

use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use super::{
    Marks, MarksError, PlaceInfo, Status,
    clearing::{Clearing, ClearingError},
    deletion::{Deleted, Folder, FolderName, Left, remove_directory, sync},
    marks::{MarkedKind, MarkedPlace},
    read,
};
use crate::{
    crash::{Point, survive},
    file::RunId,
    lock::{HistoryLock, HistoryLockError, PATIENCE},
    runner::RUNS,
    test::Kind,
};

/// Why the history was not changed.
#[derive(Debug, thiserror::Error)]
pub enum ChangeError {
    /// A test runs, or another Podokes changes it.
    #[error(transparent)]
    Locked(#[from] HistoryLockError),
    /// A "Clear History" goes on, and what it removes cannot be told.
    #[error(transparent)]
    Clearing(#[from] ClearingError),
    /// A "Clear History" was cut off and cannot be finished.
    #[error("the history could not be cleared completely: {0}")]
    Unfinished(io::Error),
    /// The notes and baselines cannot be read.
    #[error(transparent)]
    Marks(#[from] MarksError),
    /// There is no such result, or not any more.
    #[error("the result is not in the history")]
    NotFound,
    /// Its test goes on.
    #[error("the test goes on")]
    Live,
    /// The history was cleared, so nothing comes back.
    #[error("the history was cleared")]
    Cleared,
    /// A file cannot be read or written.
    #[error("cannot change the files of the history: {0}")]
    Io(#[from] io::Error),
}

/// What became of the results that are too old.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retention {
    /// So many were deleted.
    Deleted(usize),
    /// None was: which results are baselines is not certain.
    NotCertain,
}

/// The right to change the history of a data directory. No test runs while it lives, and nobody else changes
/// the history.
#[derive(Debug)]
pub struct Changes {
    data: PathBuf,
    _lock: HistoryLock,
}

impl Changes {
    /// Takes the right to change the history in the directory `data`, and first finishes a "Clear History"
    /// that was cut off. It waits 5 s for whoever has the right.
    ///
    /// # Errors
    ///
    /// Somebody else keeps it, or such a "Clear History" cannot be finished. Nothing was changed then.
    pub fn begin(data: &Path) -> Result<Self, ChangeError> {
        Self::begin_within(data, PATIENCE)
    }

    pub(crate) fn begin_within(data: &Path, patience: Duration) -> Result<Self, ChangeError> {
        let changes = Self::lock(data, patience)?;
        if let Some(clearing) = Clearing::read(data)? {
            changes
                .carry_out(&clearing)
                .map_err(ChangeError::Unfinished)?;
        }
        Ok(changes)
    }

    fn lock(data: &Path, patience: Duration) -> Result<Self, ChangeError> {
        Ok(Self {
            _lock: HistoryLock::acquire_within(data, patience)?,
            data: data.to_path_buf(),
        })
    }

    /// Whether something was cut off, or may still be undone by a window, in the directory `data`. It takes no lock.
    ///
    /// # Errors
    ///
    /// The directory cannot be read.
    pub fn has_leftovers(data: &Path) -> io::Result<bool> {
        Ok(Clearing::exists(data)? || !Found::read(&data.join(RUNS))?.deletions.is_empty())
    }

    fn runs(&self) -> PathBuf {
        self.data.join(RUNS)
    }

    fn has(&self, id: &RunId) -> io::Result<bool> {
        self.runs().join(id.as_str()).try_exists()
    }

    /// Gives the result `id` the note `text`, as [`super::clean_note`] makes it, or none when that is empty.
    ///
    /// # Errors
    ///
    /// There is no such result, or the notes cannot be read or written.
    pub fn set_note(&self, id: &RunId, text: &str) -> Result<(), ChangeError> {
        if !self.has(id)? {
            return Err(ChangeError::NotFound);
        }
        self.change_marks(|marks| marks.set_note(id, text))
    }

    /// Makes the result `id` the baseline of `place` for tests of its `kind`, in the place of an earlier one.
    ///
    /// # Errors
    ///
    /// Those of [`Self::set_note`].
    pub fn set_baseline(
        &self,
        id: &RunId,
        place: &PlaceInfo,
        kind: Kind,
    ) -> Result<(), ChangeError> {
        if !self.has(id)? {
            return Err(ChangeError::NotFound);
        }
        self.change_marks(|marks| {
            marks.set_baseline(MarkedPlace::from(place), MarkedKind::from(kind), id);
        })
    }

    /// The result `id` is no baseline any more.
    ///
    /// # Errors
    ///
    /// The baselines cannot be read or written.
    pub fn remove_baseline(&self, id: &RunId) -> Result<(), ChangeError> {
        self.change_marks(|marks| marks.remove_baseline(id))
    }

    /// The user knows which results are baselines, and lets the old ones be deleted.
    ///
    /// # Errors
    ///
    /// The baselines cannot be read or written.
    pub fn know_every_baseline(&self) -> Result<(), ChangeError> {
        self.change_marks(Marks::know_every_baseline)
    }

    fn change_marks(&self, change: impl FnOnce(&mut Marks)) -> Result<(), ChangeError> {
        let mut marks = match Marks::read(&self.data)? {
            Some(marks) => marks,
            // Beside older results the file may be one that was lost.
            None => Marks::new(self.is_empty()?),
        };
        change(&mut marks);
        marks.write(&self.data)?;
        Ok(())
    }

    /// Whether there is no record, and none that could come back.
    fn is_empty(&self) -> io::Result<bool> {
        let found = Found::read(&self.runs())?;
        Ok(found.records.is_empty() && found.deletions.is_empty())
    }

    /// Deletes the results `ids` so that they can come back, as long as what this gives lives. Those that are
    /// gone already are left out.
    ///
    /// # Errors
    ///
    /// None of them is there, or the test of one goes on. After any error none was deleted.
    pub fn delete(&self, ids: &[RunId]) -> Result<Deleted, ChangeError> {
        let runs = self.runs();
        let mut there = Vec::new();
        for id in ids {
            if self.has(id)? && !there.contains(id) {
                there.push(id.clone());
            }
        }
        if there.is_empty() {
            return Err(ChangeError::NotFound);
        }
        if there
            .iter()
            .any(|id| read::is_live(&runs.join(id.as_str())))
        {
            return Err(ChangeError::Live);
        }
        Ok(Folder::take(&runs, there)?)
    }

    /// Brings the results of `deleted` back as they were, with their notes and baselines. Another baseline that
    /// was marked meanwhile stays.
    ///
    /// # Errors
    ///
    /// The history was cleared, or a record cannot be moved. Nobody removes the records as long as `deleted` lives,
    /// and it can be tried again.
    pub fn undo(&self, deleted: &Deleted) -> Result<(), ChangeError> {
        if !deleted.folder().exists()? {
            return Err(ChangeError::Cleared);
        }
        Ok(deleted.folder().bring_back(deleted.ids())?)
    }

    /// Removes the results of `deleted` for good, with their notes and baselines.
    ///
    /// # Errors
    ///
    /// A record cannot be removed, or the notes and baselines not be read or written. The next start goes on
    /// with it.
    pub fn finish(&self, deleted: &Deleted) -> Result<(), ChangeError> {
        if !deleted.folder().exists()? {
            return Ok(());
        }
        self.remove(deleted.folder(), deleted.ids())
    }

    /// The marks go first: a record without its marks could still be brought back by nobody, and marks without
    /// their record name what nobody shows. When they cannot go, the folder stays with its list for the next time.
    fn remove(&self, folder: &Folder, ids: &[RunId]) -> Result<(), ChangeError> {
        let marks = self.forget_marks(ids);
        survive(Point::MarksForgotten)?;
        folder.empty(ids)?;
        marks?;
        Ok(folder.remove()?)
    }

    /// Forgets the marks of those of `ids` that have no record any more.
    fn forget_marks(&self, ids: &[RunId]) -> Result<(), ChangeError> {
        let Some(mut marks) = Marks::read(&self.data)? else {
            return Ok(());
        };
        let mut gone = Vec::new();
        for id in ids {
            if !self.has(id)? {
                gone.push(id);
            }
        }
        if marks.forget(&gone) {
            marks.write(&self.data)?;
        }
        Ok(())
    }

    /// Finishes the deletions, and the undoing of them, that were cut off. What a window can still undo is left
    /// alone.
    ///
    /// # Errors
    ///
    /// The first one that could not be finished. The others were still tried.
    pub fn recover(&self) -> Result<(), ChangeError> {
        let runs = self.runs();
        let mut first = Ok(());
        for name in Found::read(&runs)?.deletions {
            if let Err(error) = self.recover_one(&Folder::new(&runs, &name)) {
                tracing::warn!("A deletion that was cut off is not finished: {error}");
                first = first.and(Err(error));
            }
        }
        first
    }

    fn recover_one(&self, folder: &Folder) -> Result<(), ChangeError> {
        let Some(_undo) = folder.lock()? else {
            return Ok(());
        };
        match folder.left()? {
            Left::Nothing => Ok(folder.remove()?),
            Left::ComingBack(ids) => Ok(folder.bring_back(&ids)?),
            Left::Going(ids) => self.remove(folder, &ids),
        }
    }

    /// Deletes the results of tests that began before `unix_ms`, in milliseconds since 1970, for good: never a
    /// baseline, one whose test goes on, or a record that cannot be read. Without a file that knows every baseline
    /// it deletes nothing.
    ///
    /// # Errors
    ///
    /// The baselines cannot be read, or a record not be removed.
    pub fn delete_older(&self, unix_ms: u64) -> Result<Retention, ChangeError> {
        let marks = Marks::read(&self.data)?;
        let Some(marks) = marks.filter(Marks::knows_every_baseline) else {
            return Ok(Retention::NotCertain);
        };
        let old: Vec<RunId> = read::list_all(&self.runs())?
            .into_iter()
            .filter(|entry| {
                entry.loaded.as_ref().is_ok_and(|loaded| {
                    loaded.status != Status::Live
                        && !loaded.is_damaged
                        && loaded.info.started_unix_ms < unix_ms
                }) && !marks.is_baseline(&entry.id)
            })
            .map(|entry| entry.id)
            .collect();
        if old.is_empty() {
            return Ok(Retention::Deleted(0));
        }
        let deleted = self.delete(&old)?;
        self.finish(&deleted)?;
        Ok(Retention::Deleted(old.len()))
    }

    /// Deletes every result for good, with the notes, the baselines and what could still be undone, in any window.
    /// The history is cleared from the first step on, which lists everything: one that is cut off is finished
    /// by the next change.
    ///
    /// # Errors
    ///
    /// Somebody else changes the history or a test runs, and nothing was changed; or it could not be finished.
    pub fn clear(data: &Path) -> Result<(), ChangeError> {
        Self::clear_within(data, PATIENCE)
    }

    pub(crate) fn clear_within(data: &Path, patience: Duration) -> Result<(), ChangeError> {
        // One that was cut off is not finished first: this one lists what is left of it.
        let changes = Self::lock(data, patience)?;
        let found = Found::read(&changes.runs())?;
        let clearing = Clearing::new(found.records, found.deletions);
        clearing.write(data)?;
        survive(Point::ClearingNoted)?;
        changes
            .carry_out(&clearing)
            .map_err(ChangeError::Unfinished)
    }

    /// Does what `clearing` says. Each step may be done twice.
    fn carry_out(&self, clearing: &Clearing) -> io::Result<()> {
        let runs = self.runs();
        for id in &clearing.runs {
            remove_directory(&runs.join(id.as_str()))?;
            survive(Point::RecordCleared)?;
        }
        sync(&runs)?;
        Marks::new(true).write(&self.data)?;
        survive(Point::MarksCleared)?;
        for name in &clearing.deletions {
            Folder::new(&runs, name).clear()?;
            survive(Point::DeletionCleared)?;
        }
        sync(&runs)?;
        survive(Point::ClearingDone)?;
        Clearing::remove(&self.data)?;
        survive(Point::ClearingRemoved)?;
        sync(&self.data)
    }
}

/// What is in the directory of the records.
struct Found {
    records: BTreeSet<RunId>,
    deletions: Vec<FolderName>,
}

impl Found {
    fn read(runs: &Path) -> io::Result<Self> {
        let mut found = Self {
            records: BTreeSet::new(),
            deletions: Vec::new(),
        };
        let entries = match fs::read_dir(runs) {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(found),
            Err(error) => return Err(error),
        };
        for entry in entries {
            let name = entry?.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if let Ok(id) = name.parse::<RunId>() {
                found.records.insert(id);
            } else if let Ok(folder) = name.parse::<FolderName>() {
                found.deletions.push(folder);
            }
        }
        Ok(found)
    }
}
