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
// From engine/src/lock.rs of Cautes at f5f54ab, adapted.

//! One run at a time, in the application and the command line together: two lock files in the data
//! directory. The run holds `active-run.lock` exclusively as long as it lives; every guard holds
//! `fio.lock` shared from before it starts fio until it has reaped it. A start takes both without
//! waiting and gives back the second: while the fio of a run whose owner was killed is still ending,
//! the start is refused.
//!
//! A third one, `history.lock`, keeps a test and a change of the history apart: the run holds it as long as
//! it lives, and whoever writes takes it from before the first byte until the last is on the disk. A start
//! waits a moment for a writer, and a writer for a run that only looks what others have left.

use std::{
    fs::{File, OpenOptions},
    io,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use rustix::{fs::FlockOperation, io::Errno};

use crate::files::make_directory;

/// The lock the active run holds.
const ACTIVE_RUN: &str = "active-run.lock";
/// The lock the guards hold shared.
const FIO: &str = "fio.lock";
/// The lock of the active run and of whoever changes the history.
const HISTORY: &str = "history.lock";
/// How long a start waits for a writer, and a writer for whoever has the lock.
pub(crate) const PATIENCE: Duration = Duration::from_secs(5);
/// How long either waits before it tries again.
const PAUSE: Duration = Duration::from_millis(20);

/// Why the locks could not be taken.
#[derive(Debug, thiserror::Error)]
pub enum AcquireError {
    /// Another run is active.
    #[error("a test is already running")]
    AlreadyRunning,
    /// The fio of an earlier run is still ending.
    #[error("the previous test is still ending")]
    PreviousEnding,
    /// A change of the history is still being written.
    #[error("Podokes is still saving")]
    Saving,
    /// The directory or a lock file could not be made, opened or locked.
    #[error("cannot lock {path}: {source}")]
    Io {
        /// The file or directory.
        path: PathBuf,
        /// The error.
        source: io::Error,
    },
}

/// The right to be the one active run, held until dropped. Whoever has it knows that no other run
/// lives, so the list of test folders and what is left of dead runs are theirs to change.
#[derive(Debug)]
pub struct ActiveRun {
    _held: Lock,
    _history: Lock,
    fio: PathBuf,
}

impl ActiveRun {
    /// Takes the locks in the directory `data`, which is made if needed. It waits 5 s for whoever writes
    /// into the history.
    ///
    /// # Errors
    ///
    /// Another run is active or still ending, the history is still being written, or the locks cannot be made
    /// or opened.
    pub fn acquire(data: &Path) -> Result<Self, AcquireError> {
        Self::acquire_within(data, PATIENCE)
    }

    pub(crate) fn acquire_within(data: &Path, patience: Duration) -> Result<Self, AcquireError> {
        make_directory(data).map_err(|source| AcquireError::Io {
            path: data.to_path_buf(),
            source,
        })?;
        let held =
            Lock::try_exclusive(&data.join(ACTIVE_RUN))?.ok_or(AcquireError::AlreadyRunning)?;
        let history = data.join(HISTORY);
        let history =
            wait(patience, || Lock::try_exclusive(&history))?.ok_or(AcquireError::Saving)?;
        let fio = data.join(FIO);
        let probe = Lock::try_exclusive(&fio)?.ok_or(AcquireError::PreviousEnding)?;
        // Given back here, before any guard of this run takes it shared.
        drop(probe);
        Ok(Self {
            _held: held,
            _history: history,
            fio,
        })
    }

    /// The lock file of the guards.
    #[must_use]
    pub fn fio_lock(&self) -> &Path {
        &self.fio
    }
}

/// Why the history cannot be changed now.
#[derive(Debug, thiserror::Error)]
pub enum HistoryLockError {
    /// A test runs or its fio is still ending, or somebody else changes the history.
    #[error("a test runs, or another Podokes is still saving")]
    Busy,
    /// The directory or a lock file could not be made, opened or locked.
    #[error("cannot lock {path}: {source}")]
    Io {
        /// The file or directory.
        path: PathBuf,
        /// The error.
        source: io::Error,
    },
}

impl From<AcquireError> for HistoryLockError {
    fn from(error: AcquireError) -> Self {
        match error {
            AcquireError::Io { path, source } => Self::Io { path, source },
            AcquireError::AlreadyRunning | AcquireError::PreviousEnding | AcquireError::Saving => {
                Self::Busy
            }
        }
    }
}

/// The right to write into the history, or for the user while no test may be disturbed, held until dropped. No
/// test runs meanwhile, and none starts.
#[derive(Debug)]
pub struct HistoryLock {
    _held: Lock,
}

impl HistoryLock {
    /// Takes the lock in the directory `data`, which is made if needed. It waits up to 5 s, so never on the
    /// thread of a window.
    ///
    /// # Errors
    ///
    /// A test runs all the time, its fio is still ending, or another one writes; or the lock cannot be made or
    /// opened.
    pub fn acquire(data: &Path) -> Result<Self, HistoryLockError> {
        Self::acquire_within(data, PATIENCE)
    }

    pub(crate) fn acquire_within(
        data: &Path,
        patience: Duration,
    ) -> Result<Self, HistoryLockError> {
        make_directory(data).map_err(|source| HistoryLockError::Io {
            path: data.to_path_buf(),
            source,
        })?;
        let (history, fio) = (data.join(HISTORY), data.join(FIO));
        let held = wait(patience, || {
            let Some(held) = Lock::try_exclusive(&history)? else {
                return Ok(None);
            };
            // The fio of a run whose owner was killed is a test too. Only looked at: nobody else takes it
            // while the lock of the history is held.
            Ok::<_, AcquireError>(Lock::try_exclusive(&fio)?.map(|_probe| held))
        })?;
        Ok(Self {
            _held: held.ok_or(HistoryLockError::Busy)?,
        })
    }
}

/// What `attempt` gives, which is made until it gives something or `patience` is over.
fn wait<T, E>(
    patience: Duration,
    mut attempt: impl FnMut() -> Result<Option<T>, E>,
) -> Result<Option<T>, E> {
    let mut waited = Duration::ZERO;
    loop {
        if let Some(given) = attempt()? {
            return Ok(Some(given));
        }
        if waited >= patience {
            return Ok(None);
        }
        thread::sleep(PAUSE);
        waited += PAUSE;
    }
}

/// A lock file that is locked. Dropping it unlocks it, and does not leave that to closing it: a
/// process that another thread is starting has a copy of every descriptor until it runs its program,
/// and the lock would last as long.
#[derive(Debug)]
pub(crate) struct Lock(File);

impl Lock {
    /// Makes the file at `path` if needed and locks it, after whoever only looks at the lock.
    pub(crate) fn exclusive(path: &Path) -> io::Result<Self> {
        let file = File::create(path)?;
        rustix::fs::flock(&file, FlockOperation::LockExclusive)?;
        Ok(Self(file))
    }

    /// Whether somebody holds the lock at `path`. Those who ask do not disturb each other.
    pub(crate) fn is_held(path: &Path) -> io::Result<bool> {
        let file = File::open(path)?;
        match rustix::fs::flock(&file, FlockOperation::NonBlockingLockShared) {
            Ok(()) => {
                drop(Self(file));
                Ok(false)
            }
            Err(Errno::WOULDBLOCK) => Ok(true),
            Err(error) => Err(error.into()),
        }
    }

    /// Locks the file at `path`, which is made if needed, without waiting; `None` when it is taken.
    pub(crate) fn try_exclusive(path: &Path) -> Result<Option<Self>, AcquireError> {
        Self::try_exclusive_io(path).map_err(|source| AcquireError::Io {
            path: path.to_path_buf(),
            source,
        })
    }

    /// The same, with the error alone.
    pub(crate) fn try_exclusive_io(path: &Path) -> io::Result<Option<Self>> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        match rustix::fs::flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(Some(Self(file))),
            Err(Errno::WOULDBLOCK) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // It cannot fail on a lock that is held; closing the file is still there.
        let _ = rustix::fs::flock(&self.0, FlockOperation::Unlock);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_run_is_refused_until_the_first_ends() {
        let data = tempfile::tempdir().unwrap();
        let first = ActiveRun::acquire(&data.path().join("podokes")).unwrap();
        assert!(matches!(
            ActiveRun::acquire(&data.path().join("podokes")),
            Err(AcquireError::AlreadyRunning)
        ));
        drop(first);
        ActiveRun::acquire(&data.path().join("podokes")).unwrap();
    }

    #[test]
    fn a_test_and_a_writer_wait_for_each_other_and_give_up() {
        let data = tempfile::tempdir().unwrap();
        let data = data.path();
        let writer = HistoryLock::acquire(data).unwrap();
        assert!(matches!(
            ActiveRun::acquire_within(data, PAUSE),
            Err(AcquireError::Saving)
        ));
        assert!(matches!(
            HistoryLock::acquire_within(data, PAUSE),
            Err(HistoryLockError::Busy)
        ));
        // One that ends in time is waited for.
        let run = thread::scope(|scope| {
            let run = scope.spawn(|| ActiveRun::acquire(data));
            thread::sleep(PAUSE * 3);
            drop(writer);
            run.join().unwrap().unwrap()
        });
        assert!(matches!(
            HistoryLock::acquire_within(data, PAUSE),
            Err(HistoryLockError::Busy)
        ));
        let writer = thread::scope(|scope| {
            let writer = scope.spawn(|| HistoryLock::acquire(data));
            thread::sleep(PAUSE * 3);
            drop(run);
            writer.join().unwrap()
        });
        writer.unwrap();
    }

    #[test]
    fn a_copy_in_a_process_that_is_starting_does_not_keep_the_lock() {
        let data = tempfile::tempdir().unwrap();
        let path = data.path().join("a.lock");
        let lock = Lock::try_exclusive(&path).unwrap().unwrap();
        let _copy = lock.0.try_clone().unwrap();
        assert!(Lock::try_exclusive(&path).unwrap().is_none());
        drop(lock);
        assert!(Lock::try_exclusive(&path).unwrap().is_some());
    }

    #[test]
    fn a_fio_that_is_still_ending_refuses_a_run() {
        let data = tempfile::tempdir().unwrap();
        let run = ActiveRun::acquire(data.path()).unwrap();
        let lease = Lock(File::open(run.fio_lock()).unwrap());
        rustix::fs::flock(&lease.0, FlockOperation::LockShared).unwrap();
        drop(run);
        assert!(matches!(
            ActiveRun::acquire(data.path()),
            Err(AcquireError::PreviousEnding)
        ));
        drop(lease);
        ActiveRun::acquire(data.path()).unwrap();
    }
}
