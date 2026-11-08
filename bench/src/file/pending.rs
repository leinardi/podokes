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
    path::{Component, Path, PathBuf},
};

use machine::places::PlaceIdentity;
use serde::{Deserialize, Serialize};

use super::{Location, RunId};
use crate::{
    files::{CappedReadError, make_directory, read_capped, replace},
    lock::ActiveRun,
};

/// The name of the list in the state directory.
const FILE: &str = "pending.json";
/// The version of its format.
const FORMAT: u32 = 1;
/// The most that is read of it. An entry has a few hundred bytes.
const CAP: u64 = 1 << 20;

/// A folder on the list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Entry {
    /// The run that made it, or was about to.
    pub(super) run: RunId,
    /// The place it is in.
    pub(super) identity: PlaceIdentity,
    /// The folder of the filesystem that was mounted: a subvolume of Btrfs.
    pub(super) mount_root: String,
    /// The directory it is in, below the mount point. Empty for the mount point itself.
    pub(super) directory: PathBuf,
    /// How far it is.
    pub(super) state: State,
}

/// How far the folder of an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum State {
    /// It is about to be made.
    Reserved,
    /// This run made it.
    Owned {
        /// Its inode, where the filesystem keeps the number.
        inode: Option<u64>,
    },
    /// It is being removed.
    Removing {
        /// Its inode, where the filesystem keeps the number.
        inode: Option<u64>,
    },
}

impl Entry {
    /// The entry of a folder that `run` is about to make in `location`; `None` when its directory
    /// is not on its mount.
    pub(super) fn reserved(run: RunId, location: &Location) -> Option<Self> {
        Some(Self {
            run,
            identity: location.identity.clone(),
            mount_root: location.mount_root.clone(),
            directory: location.below_mount()?.to_path_buf(),
            state: State::Reserved,
        })
    }

    /// Whether `location` is on the filesystem of the entry, as it was mounted then.
    pub(super) fn is_on(&self, location: &Location) -> bool {
        self.identity == location.identity && self.mount_root == location.mount_root
    }

    fn is_valid(&self) -> bool {
        self.directory
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
    }
}

#[derive(Deserialize)]
struct Format {
    format: u32,
}

#[derive(Serialize, Deserialize)]
struct List {
    format: u32,
    folders: Vec<Entry>,
}

/// The list of the folders that are still to remove, `pending.json`. Every change is on the disk
/// before the call returns. Only the active run changes it.
#[derive(Debug)]
pub struct Pending<'run> {
    path: PathBuf,
    entries: Vec<Entry>,
    /// Proof that no other run changes the list.
    _run: &'run ActiveRun,
}

impl<'run> Pending<'run> {
    /// The list in the directory `state`, which is made if needed. A list that cannot be understood
    /// is kept under another name, and a new one is started.
    ///
    /// # Errors
    ///
    /// The directory cannot be made, or the list cannot be read or put aside.
    pub fn open(state: &Path, run: &'run ActiveRun) -> io::Result<Self> {
        make_directory(state)?;
        let path = state.join(FILE);
        let entries = match read_capped(&path, CAP) {
            Ok(bytes) => parse(&bytes),
            Err(CappedReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                Ok(Vec::new())
            }
            Err(CappedReadError::Io(error)) => return Err(error),
            Err(error @ CappedReadError::TooLarge(_)) => Err(error.to_string()),
        };
        let entries = match entries {
            Ok(entries) => entries,
            Err(problem) => {
                let aside = put_aside(&path)?;
                tracing::warn!(
                    "The list of test folders is not understood ({problem}). It is kept as {}",
                    aside.file_name().unwrap_or_default().display()
                );
                Vec::new()
            }
        };
        Ok(Self {
            path,
            entries,
            _run: run,
        })
    }

    /// Whether the list in the directory `state` may have a folder to remove. It takes no lock and changes
    /// nothing: whoever wants to remove one opens the list.
    #[must_use]
    pub fn may_have_folders(state: &Path) -> bool {
        match read_capped(&state.join(FILE), CAP) {
            Ok(bytes) => parse(&bytes).map_or(true, |entries| !entries.is_empty()),
            Err(CappedReadError::Io(error)) => error.kind() != io::ErrorKind::NotFound,
            Err(CappedReadError::TooLarge(_)) => true,
        }
    }

    /// Whether nothing is left to remove.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Adds an entry.
    pub(super) fn add(&mut self, entry: Entry) -> io::Result<()> {
        let mut entries = self.entries.clone();
        entries.push(entry);
        self.store(entries)
    }

    /// Changes the state of the entry of `run`.
    pub(super) fn set(&mut self, run: &RunId, state: State) -> io::Result<()> {
        let mut entries = self.entries.clone();
        entries
            .iter_mut()
            .find(|entry| entry.run == *run)
            .ok_or_else(|| io::Error::other("the folder is not on the list"))?
            .state = state;
        self.store(entries)
    }

    /// Drops the entry of `run`.
    pub(super) fn remove(&mut self, run: &RunId) -> io::Result<()> {
        let mut entries = self.entries.clone();
        entries.retain(|entry| entry.run != *run);
        self.store(entries)
    }

    fn store(&mut self, entries: Vec<Entry>) -> io::Result<()> {
        let list = List {
            format: FORMAT,
            folders: entries,
        };
        replace(&self.path, &serde_json::to_vec_pretty(&list)?)?;
        self.entries = list.folders;
        Ok(())
    }
}

fn parse(bytes: &[u8]) -> Result<Vec<Entry>, String> {
    let Format { format } = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    if format != FORMAT {
        return Err(format!("its format is {format}, not {FORMAT}"));
    }
    let list: List = serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
    if !list.folders.iter().all(Entry::is_valid) {
        return Err("a folder is outside its place".to_owned());
    }
    Ok(list.folders)
}

/// Gives the file `path` a free name beside it.
fn put_aside(path: &Path) -> io::Result<PathBuf> {
    for number in 1..=u32::MAX {
        let aside = path.with_extension(format!("unreadable-{number}.json"));
        if !aside.try_exists()? {
            fs::rename(path, &aside)?;
            return Ok(aside);
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}
