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

use std::{
    fs::{File, OpenOptions},
    io,
    path::{Path, PathBuf},
};

use rustix::{fs::FlockOperation, io::Errno};

use crate::files::make_directory;

/// The lock the active run holds.
const ACTIVE_RUN: &str = "active-run.lock";
/// The lock the guards hold shared.
const FIO: &str = "fio.lock";

/// Why the locks could not be taken.
#[derive(Debug, thiserror::Error)]
pub enum AcquireError {
    /// Another run is active.
    #[error("a test is already running")]
    AlreadyRunning,
    /// The fio of an earlier run is still ending.
    #[error("the previous test is still ending")]
    PreviousEnding,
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
    fio: PathBuf,
}

impl ActiveRun {
    /// Takes the locks in the directory `data`, which is made if needed.
    ///
    /// # Errors
    ///
    /// Another run is active or still ending, or the locks cannot be made or opened.
    pub fn acquire(data: &Path) -> Result<Self, AcquireError> {
        make_directory(data).map_err(|source| AcquireError::Io {
            path: data.to_path_buf(),
            source,
        })?;
        let held =
            Lock::try_exclusive(&data.join(ACTIVE_RUN))?.ok_or(AcquireError::AlreadyRunning)?;
        let fio = data.join(FIO);
        let probe = Lock::try_exclusive(&fio)?.ok_or(AcquireError::PreviousEnding)?;
        // Given back here, before any guard of this run takes it shared.
        drop(probe);
        Ok(Self { _held: held, fio })
    }

    /// The lock file of the guards.
    #[must_use]
    pub fn fio_lock(&self) -> &Path {
        &self.fio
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
        let failed = |source| AcquireError::Io {
            path: path.to_path_buf(),
            source,
        };
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(failed)?;
        match rustix::fs::flock(&file, FlockOperation::NonBlockingLockExclusive) {
            Ok(()) => Ok(Some(Self(file))),
            Err(Errno::WOULDBLOCK) => Ok(None),
            Err(error) => Err(failed(error.into())),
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
