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
    ffi::CStr,
    fs::{self, File},
    io::{self, Read as _},
    os::{
        fd::{AsFd, OwnedFd},
        unix::fs::MetadataExt as _,
    },
    path::{Path, PathBuf},
};

use machine::places::PlaceIdentity;
use rustix::{
    fs::{AtFlags, Dir, Mode, OFlags},
    io::Errno,
};

use super::{
    CreateError, Location, MARKER, NO_COW, Pending, RunId, TEST_FILE,
    folder::{Node, open_above, open_folder, sync},
    pending::{Entry, State},
};
use crate::crash::{Point, survive};

/// What became of a folder on the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It is removed.
    Removed,
    /// Nothing was removed, and it is off the list.
    Dropped(Left),
    /// It stays on the list for the next attempt.
    Kept(Kept),
}

/// Why a folder is off the list without having been removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// There is no such folder.
    NoFolder,
    /// The folder has no complete marker, so nothing says that a run made it.
    Unmarked,
    /// Something else has its name now.
    NotOurs,
}

/// Why a folder stays on the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// Its place is not mounted.
    NotMounted,
    /// There is no such folder, but the place is known by the name of its device only, and another
    /// drive may have that name now.
    PlaceUncertain,
    /// The test files are gone, and something that is not ours is in the folder.
    HoldsOthers,
    /// The system refused.
    Failed,
}

/// A folder of the list that was looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recovered {
    /// The run that made it.
    pub run: RunId,
    /// Where it is or was, if its place is mounted.
    pub path: Option<PathBuf>,
    /// The size of its largest test file before it was looked at, 0 without one.
    pub file_bytes: u64,
    /// What became of it.
    pub outcome: Outcome,
}

/// Removes what dead runs left in `locations`, the places as they are mounted now. The folder of
/// `live`, the active run, is left alone; there is no other, since `pending` belongs to the active
/// one.
pub fn recover(
    pending: &mut Pending<'_>,
    locations: &[Location],
    live: Option<&RunId>,
) -> Vec<Recovered> {
    let runs: Vec<RunId> = pending
        .entries()
        .iter()
        .map(|entry| entry.run.clone())
        .filter(|run| Some(run) != live)
        .collect();
    runs.into_iter()
        .map(|run| {
            let path = pending
                .entries()
                .iter()
                .find(|entry| entry.run == run)
                .and_then(|entry| directories(entry, locations).into_iter().next())
                .map(|location| location.directory.join(run.folder_name()));
            let file_bytes = path.as_deref().map_or(0, test_file_bytes);
            let outcome = recover_one(pending, locations, &run);
            Recovered {
                run,
                path,
                file_bytes,
                outcome,
            }
        })
        .collect()
}

/// The size of the largest test file in the folder of a run at `path`. It is only told, nothing
/// decides on it.
fn test_file_bytes(path: &Path) -> u64 {
    [path.join(TEST_FILE), path.join(NO_COW).join(TEST_FILE)]
        .iter()
        .filter_map(|file| fs::symlink_metadata(file).ok())
        .filter(fs::Metadata::is_file)
        // On FAT the space of a file is reserved without its length.
        .map(|file| match file.len() {
            0 => file.blocks().saturating_mul(512),
            length => length,
        })
        .max()
        .unwrap_or(0)
}

/// Goes on with the folder of `run` where the list says it is.
pub(super) fn recover_one(
    pending: &mut Pending<'_>,
    locations: &[Location],
    run: &RunId,
) -> Outcome {
    let Some(entry) = pending
        .entries()
        .iter()
        .find(|entry| entry.run == *run)
        .cloned()
    else {
        return Outcome::Dropped(Left::NoFolder);
    };
    let outcome = try_recover(pending, locations, &entry);
    let name = entry.run.folder_name();
    match &outcome {
        Ok(Outcome::Removed) => tracing::info!("Removed {name}, which an earlier test left"),
        Ok(Outcome::Dropped(Left::NoFolder)) => tracing::debug!("{name} does not exist"),
        Ok(Outcome::Dropped(why)) => tracing::warn!("{name} is left as it is: {why:?}"),
        Ok(Outcome::Kept(why)) => tracing::info!("{name} stays on the list: {why:?}"),
        Err(error) => tracing::warn!("{name} cannot be removed now: {error}"),
    }
    outcome.unwrap_or(Outcome::Kept(Kept::Failed))
}

/// The directory of `entry` in each of `locations` that is on its filesystem.
fn directories(entry: &Entry, locations: &[Location]) -> Vec<Location> {
    let mut found: Vec<Location> = Vec::new();
    for location in locations.iter().filter(|location| entry.is_on(location)) {
        let directory = location.mount_point.join(&entry.directory);
        if found.iter().all(|other| other.directory != directory) {
            found.push(Location {
                directory,
                ..location.clone()
            });
        }
    }
    found
}

fn try_recover(
    pending: &mut Pending<'_>,
    locations: &[Location],
    entry: &Entry,
) -> io::Result<Outcome> {
    let name = entry.run.folder_name();
    // The directory above, if no mount of the filesystem has the folder.
    let mut above_nothing = None;
    for location in directories(entry, locations) {
        let above = match open_above(&location) {
            Ok(above) => above,
            // Another mount than the one that was read: as good as not mounted.
            Err(CreateError::PlaceChanged | CreateError::Exists) => continue,
            Err(CreateError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                // The mount went away, or the directory in it.
                continue;
            }
            Err(CreateError::Io(error)) => return Err(error),
        };
        match open_folder(&above, &name) {
            Ok(folder) => return recover_folder(pending, entry, &location, &above, &folder),
            Err(Errno::NOENT) => above_nothing = Some(above),
            Err(Errno::LOOP | Errno::NOTDIR) => return drop_entry(pending, entry, Left::NotOurs),
            Err(error) => return Err(error.into()),
        }
    }
    let Some(above) = above_nothing else {
        return Ok(Outcome::Kept(Kept::NotMounted));
    };
    match entry.state {
        // No data was written.
        State::Reserved => {}
        State::Owned { .. } | State::Removing { .. } => {
            if !is_certain(&entry.identity) {
                return Ok(Outcome::Kept(Kept::PlaceUncertain));
            }
            // The folder may be gone for this system and not yet for the drive.
            sync(&above)?;
            survive(Point::RemovalSynced)?;
        }
    }
    drop_entry(pending, entry, Left::NoFolder)
}

/// Whether another filesystem cannot have the same identity: a UUID, the source of a share or the name
/// of a dataset, but not the name of a device.
fn is_certain(identity: &PlaceIdentity) -> bool {
    match identity {
        PlaceIdentity::FileSystem(_) => true,
        PlaceIdentity::Mount { source, .. } => !source.starts_with("/dev/"),
    }
}

fn drop_entry(pending: &mut Pending<'_>, entry: &Entry, why: Left) -> io::Result<Outcome> {
    pending.remove(&entry.run)?;
    Ok(Outcome::Dropped(why))
}

/// Checks that `folder` is the one of `entry`, by the state of the entry, and removes it.
fn recover_folder(
    pending: &mut Pending<'_>,
    entry: &Entry,
    location: &Location,
    above: &OwnedFd,
    folder: &OwnedFd,
) -> io::Result<Outcome> {
    let node = Node::of(folder)?;
    if node.mount_id != location.mount_id {
        return drop_entry(pending, entry, Left::NotOurs);
    }
    let inode = match entry.state {
        State::Reserved => {
            match marked_by(folder)? {
                Marker::Run(run) if run == entry.run => {}
                Marker::Run(_) => return drop_entry(pending, entry, Left::NotOurs),
                Marker::None | Marker::Incomplete => {
                    return drop_entry(pending, entry, Left::Unmarked);
                }
            }
            let inode = location.has_lasting_inodes().then_some(node.inode);
            pending.set(&entry.run, State::Owned { inode })?;
            inode
        }
        State::Owned { inode } => {
            let is_ours = inode.is_none_or(|inode| inode == node.inode)
                && marked_by(folder)? == Marker::Run(entry.run.clone());
            if !is_ours {
                return drop_entry(pending, entry, Left::NotOurs);
            }
            inode
        }
        State::Removing { inode } => {
            let is_ours = match inode {
                Some(inode) => inode == node.inode,
                // Without a lasting inode it is the marker that tells, and once that is gone the
                // folder is empty: then nothing but an empty folder of this name can be removed.
                None => {
                    marked_by(folder)? == Marker::Run(entry.run.clone())
                        || is_empty_but_for(folder, &[])?
                }
            };
            if !is_ours {
                return drop_entry(pending, entry, Left::NotOurs);
            }
            inode
        }
    };
    remove(pending, above, folder, &entry.run, inode)
}

/// What the marker of a folder says.
#[derive(Debug, PartialEq, Eq)]
enum Marker {
    None,
    Incomplete,
    Run(RunId),
}

fn marked_by(folder: &OwnedFd) -> io::Result<Marker> {
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let marker = match rustix::fs::openat(folder, MARKER, flags, Mode::empty()) {
        Ok(marker) => File::from(marker),
        Err(Errno::NOENT) => return Ok(Marker::None),
        Err(Errno::LOOP) => return Ok(Marker::Incomplete),
        Err(error) => return Err(error.into()),
    };
    if !marker.metadata()?.is_file() {
        return Ok(Marker::Incomplete);
    }
    let mut text = Vec::new();
    // One byte more than an ID, so that a longer text is none.
    marker.take(33).read_to_end(&mut text)?;
    Ok(String::from_utf8(text)
        .ok()
        .and_then(|text| RunId::try_from(text).ok())
        .map_or(Marker::Incomplete, Marker::Run))
}

/// Removes `folder`, which is known to be the one of `run`: the test files, the marker, the folder,
/// and last its entry on the list. Interrupted anywhere, the next attempt goes on.
pub(super) fn remove(
    pending: &mut Pending<'_>,
    above: &OwnedFd,
    folder: &OwnedFd,
    run: &RunId,
    inode: Option<u64>,
) -> io::Result<Outcome> {
    pending.set(run, State::Removing { inode })?;
    survive(Point::RemovalNoted)?;
    match open_folder(folder, NO_COW) {
        Ok(no_cow) if Node::of(&no_cow)?.mount_id == Node::of(folder)?.mount_id => {
            unlink(&no_cow, TEST_FILE)?;
            match rustix::fs::unlinkat(folder, NO_COW, AtFlags::REMOVEDIR) {
                Ok(()) | Err(Errno::NOTEMPTY | Errno::EXIST) => {}
                Err(error) => return Err(error.into()),
            }
        }
        // None, or something of that name that is not ours, which the check below finds.
        Ok(_) | Err(Errno::NOENT | Errno::LOOP | Errno::NOTDIR) => {}
        Err(error) => return Err(error.into()),
    }
    unlink(folder, TEST_FILE)?;
    survive(Point::FilesRemoved)?;
    if !is_empty_but_for(folder, &[MARKER])? {
        return Ok(Outcome::Kept(Kept::HoldsOthers));
    }
    unlink(folder, MARKER)?;
    survive(Point::MarkerRemoved)?;
    match rustix::fs::unlinkat(above, run.folder_name(), AtFlags::REMOVEDIR) {
        Ok(()) | Err(Errno::NOENT) => {}
        Err(Errno::NOTEMPTY | Errno::EXIST) => return Ok(Outcome::Kept(Kept::HoldsOthers)),
        Err(error) => return Err(error.into()),
    }
    survive(Point::FolderRemoved)?;
    sync(above)?;
    survive(Point::RemovalSynced)?;
    pending.remove(run)?;
    Ok(Outcome::Removed)
}

/// Removes the file or link `name` in `folder`, if there is one. A folder of that name stays.
pub(super) fn unlink(folder: impl AsFd, name: &str) -> io::Result<()> {
    match rustix::fs::unlinkat(folder, name, AtFlags::empty()) {
        Ok(()) | Err(Errno::NOENT | Errno::ISDIR) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Whether `folder` holds nothing but `names`.
fn is_empty_but_for(folder: &OwnedFd, names: &[&str]) -> io::Result<bool> {
    let expected = |name: &CStr| {
        let name = name.to_bytes();
        name == b"." || name == b".." || names.iter().any(|known| known.as_bytes() == name)
    };
    for item in Dir::read_from(folder)? {
        if !expected(item?.file_name()) {
            return Ok(false);
        }
    }
    Ok(true)
}
