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
    fs::File,
    io::{self, Write as _},
    os::fd::{AsFd, OwnedFd},
    path::PathBuf,
};

use rustix::{
    fs::{AtFlags, CWD, IFlags, Mode, OFlags, StatxFlags},
    io::Errno,
};

use super::{
    Location, MARKER, NO_COW, Outcome, Pending, RunId, TEST_FILE,
    pending::{Entry, State},
    removal,
};
use crate::{
    crash::{Point, survive},
    schedule::Folder,
};

const DIRECTORY: OFlags = OFlags::DIRECTORY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// Why the folder of a run could not be made.
#[derive(Debug, thiserror::Error)]
pub enum CreateError {
    /// What is mounted at the place is not what was there when it was looked at.
    #[error("the place changed")]
    PlaceChanged,
    /// A folder of that name is there, and is not ours.
    #[error("a folder with the name of the new one is there already")]
    Exists,
    /// The system refused.
    #[error("cannot make the folder of the test: {0}")]
    Io(#[from] io::Error),
}

/// The folder of the run is not where it was made: removed, or its place was unplugged or replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the folder of the test is gone")]
pub struct Gone;

/// The folder of a run, made by this run and on the list of folders to remove. Dropping it leaves both
/// as they are, for the next start; [`RunFolder::remove`] removes them.
#[derive(Debug)]
pub struct RunFolder {
    run: RunId,
    location: Location,
    above: OwnedFd,
    folder: OwnedFd,
    /// The subfolder without copy-on-write, on Btrfs.
    no_cow: Option<OwnedFd>,
}

/// What an open file or folder is, for the time it stays open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Node {
    pub(super) mount_id: u64,
    pub(super) inode: u64,
}

impl Node {
    pub(super) fn of(file: impl AsFd) -> io::Result<Self> {
        let wanted = StatxFlags::INO | StatxFlags::MNT_ID;
        let found = rustix::fs::statx(file, "", AtFlags::EMPTY_PATH, wanted)?;
        if !StatxFlags::from_bits_retain(found.stx_mask).contains(wanted) {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "the kernel does not tell the mount of a file",
            ));
        }
        Ok(Self {
            mount_id: found.stx_mnt_id,
            inode: found.stx_ino,
        })
    }
}

/// Opens the directory of `location`, if it is still on the mount the location was read from.
pub(super) fn open_above(location: &Location) -> Result<OwnedFd, CreateError> {
    let above = rustix::fs::openat(CWD, &location.directory, DIRECTORY, Mode::empty())
        .map_err(io::Error::from)?;
    if Node::of(&above)?.mount_id != location.mount_id {
        return Err(CreateError::PlaceChanged);
    }
    Ok(above)
}

/// Opens the folder `name` in `above`, which has to be a folder and no link.
pub(super) fn open_folder(above: impl AsFd, name: &str) -> rustix::io::Result<OwnedFd> {
    rustix::fs::openat(above, name, DIRECTORY, Mode::empty())
}

/// Syncs a folder. Some filesystems, network ones above all, have no such thing.
pub(super) fn sync(folder: impl AsFd) -> io::Result<()> {
    match rustix::fs::fsync(folder) {
        Ok(()) | Err(Errno::INVAL | Errno::OPNOTSUPP) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

impl RunFolder {
    /// Makes the folder of `run` in `location`. It is on the list before it exists, and the list has
    /// its inode before this returns, so nothing is written to a folder that is not known as ours.
    ///
    /// # Errors
    ///
    /// The place changed, a folder of that name exists, or the system refused. Nothing of ours is
    /// left then, or it is on the list.
    pub fn create(
        pending: &mut Pending<'_>,
        location: Location,
        run: RunId,
    ) -> Result<Self, CreateError> {
        let above = open_above(&location)?;
        let name = run.folder_name();
        let entry = Entry::reserved(run.clone(), &location).ok_or(CreateError::PlaceChanged)?;
        pending.add(entry)?;
        survive(Point::Reserved)?;
        if let Err(error) = rustix::fs::mkdirat(&above, &name, Mode::RWXU) {
            // Not made by this run, whoever made it.
            pending.remove(&run)?;
            return Err(match error {
                Errno::EXIST => CreateError::Exists,
                error => CreateError::Io(error.into()),
            });
        }
        let folder = match open_folder(&above, &name) {
            Ok(folder) => folder,
            Err(error) => {
                rustix::fs::unlinkat(&above, &name, AtFlags::REMOVEDIR).map_err(io::Error::from)?;
                pending.remove(&run)?;
                return Err(CreateError::Io(error.into()));
            }
        };
        match Self::take(pending, &above, &folder, &location, &run) {
            Ok(no_cow) => Ok(Self {
                run,
                location,
                above,
                folder,
                no_cow,
            }),
            Err(error) => {
                // Known to be ours, marked or not, and removed like every folder that is: the list
                // says so first.
                let undone = lasting_inode(&location, &folder)
                    .and_then(|inode| removal::remove(pending, &above, &folder, &run, inode));
                if !matches!(undone, Ok(Outcome::Removed)) {
                    tracing::warn!("The folder of a test that could not start is left: {undone:?}");
                }
                Err(error.into())
            }
        }
    }

    /// Marks the folder this run has just made, and records it. Gives its subfolder without
    /// copy-on-write, if it needs one.
    fn take(
        pending: &mut Pending<'_>,
        above: &OwnedFd,
        folder: &OwnedFd,
        location: &Location,
        run: &RunId,
    ) -> io::Result<Option<OwnedFd>> {
        survive(Point::FolderMade)?;
        let mut marker = File::from(rustix::fs::openat(
            folder,
            MARKER,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )?);
        survive(Point::MarkerMade)?;
        marker.write_all(run.as_str().as_bytes())?;
        marker.sync_all()?;
        sync(folder)?;
        sync(above)?;
        survive(Point::Marked)?;
        let inode = lasting_inode(location, folder)?;
        pending.set(run, State::Owned { inode })?;
        survive(Point::Owned)?;
        if location.file_system == "btrfs" {
            without_copy_on_write(folder).map(Some)
        } else {
            Ok(None)
        }
    }

    /// The run.
    #[must_use]
    pub const fn run(&self) -> &RunId {
        &self.run
    }

    /// Where it is.
    #[must_use]
    pub fn path(&self) -> PathBuf {
        self.location.directory.join(self.run.folder_name())
    }

    /// The path of the test file in `folder`.
    #[must_use]
    pub fn file_path(&self, folder: Folder) -> PathBuf {
        match (folder, &self.no_cow) {
            (Folder::Drive, Some(_)) => self.path().join(NO_COW).join(TEST_FILE),
            (Folder::Drive, None) | (Folder::NormalFiles, _) => self.path().join(TEST_FILE),
        }
    }

    /// Makes a new, empty test file in `folder`, open for direct reading and writing.
    ///
    /// # Errors
    ///
    /// The system refused, also because the file of the last round is still there or the filesystem
    /// has no direct I/O.
    pub fn new_file(&self, folder: Folder) -> io::Result<File> {
        let file = rustix::fs::openat(
            self.folder(folder),
            TEST_FILE,
            OFlags::RDWR
                | OFlags::CREATE
                | OFlags::EXCL
                | OFlags::NOFOLLOW
                | OFlags::DIRECT
                | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )?;
        Ok(File::from(file))
    }

    /// Removes the test files, at the end of a round.
    ///
    /// # Errors
    ///
    /// The system refused.
    pub fn remove_files(&self) -> io::Result<()> {
        for folder in self.no_cow.iter().chain([&self.folder]) {
            removal::unlink(folder, TEST_FILE)?;
        }
        Ok(())
    }

    /// Checks that the folder is still where it was made, on the same mount.
    ///
    /// # Errors
    ///
    /// It is not.
    pub fn check(&self) -> Result<(), Gone> {
        let is_same = || -> Result<bool, CreateError> {
            let above = open_above(&self.location)?;
            let found = open_folder(&above, &self.run.folder_name()).map_err(io::Error::from)?;
            Ok(Node::of(&found)? == Node::of(&self.folder)?)
        };
        if matches!(is_same(), Ok(true)) {
            Ok(())
        } else {
            Err(Gone)
        }
    }

    /// Removes the folder with the test files, and its entry on the list. What cannot be removed now
    /// stays on the list, for the next start or until its place is back.
    ///
    /// # Errors
    ///
    /// The system refused.
    pub fn remove(self, pending: &mut Pending<'_>) -> io::Result<Outcome> {
        if self.check().is_err() {
            // Unplugged, or moved by somebody: what is on the list decides, once it is back.
            return Ok(removal::recover_one(
                pending,
                std::slice::from_ref(&self.location),
                &self.run,
            ));
        }
        let inode = lasting_inode(&self.location, &self.folder)?;
        removal::remove(pending, &self.above, &self.folder, &self.run, inode)
    }

    fn folder(&self, folder: Folder) -> &OwnedFd {
        match folder {
            Folder::Drive => self.no_cow.as_ref().unwrap_or(&self.folder),
            Folder::NormalFiles => &self.folder,
        }
    }
}

/// Makes the subfolder whose files are written in place. The attribute has to be there before a file
/// is: files take it from their folder when they are made.
fn without_copy_on_write(folder: &OwnedFd) -> io::Result<OwnedFd> {
    rustix::fs::mkdirat(folder, NO_COW, Mode::RWXU)?;
    let no_cow = open_folder(folder, NO_COW)?;
    let flags = rustix::fs::ioctl_getflags(&no_cow)?;
    rustix::fs::ioctl_setflags(&no_cow, flags | IFlags::NOCOW)?;
    if !rustix::fs::ioctl_getflags(&no_cow)?.contains(IFlags::NOCOW) {
        return Err(io::Error::other(
            "the filesystem did not take the attribute against copy-on-write",
        ));
    }
    Ok(no_cow)
}

/// The inode of `folder`, if its filesystem keeps the number.
fn lasting_inode(location: &Location, folder: &OwnedFd) -> io::Result<Option<u64>> {
    let inode = Node::of(folder)?.inode;
    Ok(location.has_lasting_inodes().then_some(inode))
}
