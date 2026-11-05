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

//! The test files: the folder of a run, the list of the folders still to remove, their removal, and
//! the writer (docs/architecture.md, "The test file").

mod folder;
mod pending;
mod removal;
mod run_id;
mod writer;

pub use self::{
    folder::{CreateError, Gone, RunFolder},
    pending::Pending,
    removal::{Kept, Left, Outcome, Recovered, recover},
    run_id::{ParseRunIdError, RunId},
    writer::{Layout, Progress, WriteError, Written, reserve, write},
};

use std::path::{Path, PathBuf};

use machine::places::{Place, PlaceIdentity};

/// The name of the test file, in the folder of the run and in its subfolder.
const TEST_FILE: &str = "podokes-test.tmp";
/// The file that says which run made a folder.
const MARKER: &str = ".podokes-run";
/// The subfolder without copy-on-write, on Btrfs.
const NO_COW: &str = "nocow";

/// Where the folder of a run goes: a place, as it is mounted now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Location {
    /// The directory the folder is made in.
    pub directory: PathBuf,
    /// Where the filesystem of that directory is mounted.
    pub mount_point: PathBuf,
    /// The kernel's number of that mount.
    pub mount_id: u64,
    /// The folder of the filesystem that is mounted there.
    pub mount_root: String,
    /// What the place is known by.
    pub identity: PlaceIdentity,
    /// The type of its filesystem.
    pub file_system: String,
}

impl Location {
    /// The location of `place`; `None` when nothing is known of its mount.
    #[must_use]
    pub fn of(place: &Place) -> Option<Self> {
        let mount = place.mount.value()?;
        Some(Self {
            directory: PathBuf::from(&place.path),
            mount_point: PathBuf::from(&mount.mount_point),
            mount_id: mount.mount_id,
            mount_root: mount.root.clone(),
            identity: mount.identity.clone(),
            file_system: mount.file_system.clone(),
        })
    }

    /// The directory below the mount point.
    fn below_mount(&self) -> Option<&Path> {
        self.directory.strip_prefix(&self.mount_point).ok()
    }

    /// Whether a folder keeps its inode number when the filesystem is mounted again. FAT and exFAT
    /// number their inodes anew each time, and of the filesystems not named here it is not known.
    fn has_lasting_inodes(&self) -> bool {
        matches!(
            self.file_system.as_str(),
            "bcachefs"
                | "btrfs"
                | "ext2"
                | "ext3"
                | "ext4"
                | "f2fs"
                | "nfs"
                | "nfs4"
                | "ntfs3"
                | "xfs"
                | "zfs"
        )
    }
}

#[cfg(test)]
mod tests;
