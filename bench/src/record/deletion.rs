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
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    str::FromStr,
};

use serde::{Deserialize, Serialize};

use crate::{
    crash::{Point, survive},
    file::{ParseRunIdError, RunId},
    files::{CappedReadError, read_capped, replace},
    lock::Lock,
};

const PREFIX: &str = ".deleted-";
/// The runs that go: with it the deletion is made, and whoever finds it goes on with the removal.
const IDS: &str = "ids";
/// The same list while the records are still moved in, or are moved back: whoever finds it brings them back. So
/// an error never makes a deletion of what the user wanted to keep, and an undo begins with a rename, which
/// needs no space on the drive.
const UNDONE: &str = "undone";
/// What an interrupted write of [`UNDONE`] leaves.
const UNDONE_TEMPORARY: &str = ".undone.tmp";
/// Held as long as the deletion can be undone.
const UNDO: &str = "undo.lock";
const FORMAT: u32 = 1;
/// The largest list that is read.
const MAX: u64 = 16 << 20;

/// The name of a folder of deleted records, which is in the directory of the records and no record itself:
/// 128 random bits. It is read from a file, so nothing else is accepted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(super) struct FolderName(RunId);

impl FolderName {
    fn random() -> io::Result<Self> {
        Ok(Self(RunId::random()?))
    }
}

impl From<FolderName> for String {
    fn from(name: FolderName) -> Self {
        format!("{PREFIX}{}", name.0)
    }
}

impl TryFrom<String> for FolderName {
    type Error = ParseRunIdError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl FromStr for FolderName {
    type Err = ParseRunIdError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let id = text.strip_prefix(PREFIX).ok_or(ParseRunIdError)?;
        Ok(Self(id.parse()?))
    }
}

/// The list in either file.
#[derive(Serialize, Deserialize)]
struct Ids {
    format: u32,
    runs: Vec<RunId>,
}

/// Records that were deleted and can still come back. As long as it lives no other Podokes finishes the
/// deletion.
#[derive(Debug)]
pub struct Deleted {
    folder: Folder,
    ids: Vec<RunId>,
    _undo: Lock,
}

impl Deleted {
    /// The runs whose records they are.
    #[must_use]
    pub fn ids(&self) -> &[RunId] {
        &self.ids
    }

    pub(super) const fn folder(&self) -> &Folder {
        &self.folder
    }
}

/// What is in a folder that a deletion left.
#[derive(Debug)]
pub(super) enum Left {
    /// No record: the deletion had not begun, or was over.
    Nothing,
    /// The deletion of these goes on.
    Going(Vec<RunId>),
    /// These come back.
    ComingBack(Vec<RunId>),
}

/// A folder of deleted records in the directory `runs`. Whoever changes one holds the lock of the history.
#[derive(Clone, Debug)]
pub(super) struct Folder {
    runs: PathBuf,
    path: PathBuf,
}

impl Folder {
    pub(super) fn new(runs: &Path, name: &FolderName) -> Self {
        Self {
            runs: runs.to_path_buf(),
            path: runs.join(String::from(name.clone())),
        }
    }

    pub(super) fn exists(&self) -> io::Result<bool> {
        self.path.try_exists()
    }

    /// Moves the records of `ids` from `runs` into a folder of their own. After an error they are back, or
    /// come back with the next start.
    pub(super) fn take(runs: &Path, ids: Vec<RunId>) -> io::Result<Deleted> {
        let folder = Self::new(runs, &FolderName::random()?);
        fs::create_dir(&folder.path)?;
        survive(Point::DeletionMade)?;
        let undo = folder
            .lock()?
            .ok_or_else(|| io::Error::other("the folder of a new deletion is locked"))?;
        if let Err(error) = folder.move_out(&ids) {
            if let Err(error) = folder.bring_back(&ids) {
                tracing::warn!("Records that were not deleted come back later: {error}");
            }
            return Err(error);
        }
        Ok(Deleted {
            folder,
            ids,
            _undo: undo,
        })
    }

    fn move_out(&self, ids: &[RunId]) -> io::Result<()> {
        let list = Ids {
            format: FORMAT,
            runs: ids.to_vec(),
        };
        replace(&self.path.join(UNDONE), &serde_json::to_vec_pretty(&list)?)?;
        sync(&self.runs)?;
        survive(Point::DeletionListed)?;
        for id in ids {
            fs::rename(self.in_runs(id), self.inside(id))?;
            survive(Point::RecordTaken)?;
        }
        sync(&self.path)?;
        sync(&self.runs)?;
        fs::rename(self.path.join(UNDONE), self.path.join(IDS))?;
        // The deletion is made. After a power cut the old name may be back, and with it the records.
        if let Err(error) = survive(Point::DeletionDone).and_then(|()| sync(&self.path)) {
            tracing::warn!("A deletion may not outlast a power cut: {error}");
        }
        Ok(())
    }

    /// Undoes the deletion of `ids`, and removes the folder.
    pub(super) fn bring_back(&self, ids: &[RunId]) -> io::Result<()> {
        survive(Point::UndoBegun)?;
        match fs::rename(self.path.join(IDS), self.path.join(UNDONE)) {
            // An earlier attempt has done that.
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            result => result?,
        }
        sync(&self.path)?;
        survive(Point::UndoNoted)?;
        for id in ids {
            if self.inside(id).try_exists()? {
                fs::rename(self.inside(id), self.in_runs(id))?;
                survive(Point::RecordBack)?;
            }
        }
        sync(&self.runs)?;
        sync(&self.path)?;
        self.remove()
    }

    /// Removes the records that are in it. The folder stays.
    pub(super) fn empty(&self, ids: &[RunId]) -> io::Result<()> {
        for id in ids {
            remove_directory(&self.inside(id))?;
            survive(Point::RecordRemoved)?;
        }
        sync(&self.path)
    }

    /// Removes the folder, which has no record any more. The lists go first: without them nothing is left to do.
    pub(super) fn remove(&self) -> io::Result<()> {
        for name in [IDS, UNDONE, UNDONE_TEMPORARY, UNDO] {
            match fs::remove_file(self.path.join(name)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                Ok(()) | Err(_) => survive(Point::DeletionEmptied)?,
            }
        }
        fs::remove_dir(&self.path)?;
        survive(Point::DeletionRemoved)?;
        sync(&self.runs)
    }

    /// Removes the folder with everything in it.
    pub(super) fn clear(&self) -> io::Result<()> {
        remove_directory(&self.path)
    }

    /// Takes the right to undo or to finish it, unless a window has it.
    pub(super) fn lock(&self) -> io::Result<Option<Lock>> {
        Lock::try_exclusive_io(&self.path.join(UNDO))
    }

    /// What a deletion that nobody follows left here.
    pub(super) fn left(&self) -> io::Result<Left> {
        if let Some(ids) = self.list(UNDONE)? {
            return Ok(Left::ComingBack(ids));
        }
        Ok(self.list(IDS)?.map_or(Left::Nothing, Left::Going))
    }

    /// The list in the file `name`, if it is there.
    fn list(&self, name: &str) -> io::Result<Option<Vec<RunId>>> {
        let list = match read_capped(&self.path.join(name), MAX) {
            Ok(text) => serde_json::from_slice::<Ids>(&text)?,
            Err(CappedReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(CappedReadError::Io(error)) => return Err(error),
            Err(error @ CappedReadError::TooLarge(_)) => return Err(io::Error::other(error)),
        };
        if list.format > FORMAT {
            return Err(io::Error::other("a newer Podokes made it"));
        }
        Ok(Some(list.runs))
    }

    fn inside(&self, id: &RunId) -> PathBuf {
        self.path.join(id.as_str())
    }

    fn in_runs(&self, id: &RunId) -> PathBuf {
        self.runs.join(id.as_str())
    }
}

/// Removes `directory` with everything in it, if it is there.
pub(super) fn remove_directory(directory: &Path) -> io::Result<()> {
    match fs::remove_dir_all(directory) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Makes what was changed in `directory` durable, if it is there.
pub(super) fn sync(directory: &Path) -> io::Result<()> {
    match File::open(directory) {
        Ok(directory) => directory.sync_all(),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}
