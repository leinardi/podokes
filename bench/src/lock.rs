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
    _held: File,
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
        let held = open(&data.join(ACTIVE_RUN))?;
        if !try_exclusive(&held, &data.join(ACTIVE_RUN))? {
            return Err(AcquireError::AlreadyRunning);
        }
        let fio = data.join(FIO);
        let probe = open(&fio)?;
        if !try_exclusive(&probe, &fio)? {
            return Err(AcquireError::PreviousEnding);
        }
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

fn open(path: &Path) -> Result<File, AcquireError> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|source| AcquireError::Io {
            path: path.to_path_buf(),
            source,
        })
}

/// Takes an exclusive lock without waiting; whether it was taken.
fn try_exclusive(file: &File, path: &Path) -> Result<bool, AcquireError> {
    match rustix::fs::flock(file, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(true),
        Err(Errno::WOULDBLOCK) => Ok(false),
        Err(error) => Err(AcquireError::Io {
            path: path.to_path_buf(),
            source: error.into(),
        }),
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
    fn a_fio_that_is_still_ending_refuses_a_run() {
        let data = tempfile::tempdir().unwrap();
        let run = ActiveRun::acquire(data.path()).unwrap();
        let lease = File::open(run.fio_lock()).unwrap();
        rustix::fs::flock(&lease, FlockOperation::LockShared).unwrap();
        drop(run);
        assert!(matches!(
            ActiveRun::acquire(data.path()),
            Err(AcquireError::PreviousEnding)
        ));
        drop(lease);
        ActiveRun::acquire(data.path()).unwrap();
    }
}
