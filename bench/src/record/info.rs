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

use machine::{
    Reading,
    drives::{Behind, Drive, DriveId, IdentityKey, Transport},
    links::{Hint, Link},
    places::{Kind, MountedAt, Place, PlaceIdentity},
};
use serde::{Deserialize, Serialize};

use super::FORMAT;
use crate::{file::RunId, schedule::FioVersion, test::Test};

/// The filesystem of the folders that a service of the system shows: they are reached indirectly.
pub const PORTAL: &str = "fuse.portal";

/// `run.json`: what ran and on what.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunInfo {
    /// [`FORMAT`].
    pub format: u32,
    /// The run. Its record has this name.
    pub id: RunId,
    /// When it started, in milliseconds since 1970.
    pub started_unix_ms: u64,
    /// The test, with its settings.
    pub test: Test,
    /// Where it ran.
    pub place: PlaceInfo,
    /// The drive, if it is known.
    pub drive: Option<DriveInfo>,
    /// What it ran with.
    pub versions: Versions,
}

/// The place of a run.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceInfo {
    /// What it is known by.
    pub identity: PlaceIdentity,
    /// Its folder.
    pub path: String,
    /// That folder within its filesystem, `/` for all of it, wherever that is mounted. None when it is not known, as
    /// in the records from before it was kept.
    #[serde(default)]
    pub folder: Option<String>,
    /// Whether it is the application's own storage.
    pub is_own_storage: bool,
    /// The label of its volume.
    pub label: Option<String>,
    /// The type of its filesystem, as the kernel names it.
    pub file_system: String,
    /// Where its data is.
    pub kind: Kind,
    /// Its size, in bytes.
    pub total_bytes: Reading<u64>,
    /// What was free at the start, in bytes.
    pub free_bytes: Reading<u64>,
    /// What is behind it.
    pub behind: Behind,
}

/// The drive of a run. It has no serial number, and [`DriveId`] has a hash of it only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveInfo {
    /// What it is known by.
    pub id: DriveId,
    /// Whether the hash in it is that of one serial number alone. Not so for some drives in USB enclosures, and not
    /// known, which is the same, for a record from before this was kept.
    #[serde(default)]
    pub is_hash_of_one_serial: bool,
    /// Its size, in bytes.
    pub size: Reading<u64>,
    /// How it is connected.
    pub transport: Transport,
    /// Its link at the start.
    pub link: Reading<Link>,
    /// What of the link held it back, if anything did.
    pub hint: Option<Hint>,
}

/// The versions a run ran with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Versions {
    /// Podokes.
    pub podokes: String,
    /// fio.
    pub fio: Option<FioVersion>,
    /// The kernel.
    pub kernel: Option<String>,
}

impl RunInfo {
    /// The description of a run of the present [`FORMAT`].
    #[must_use]
    pub const fn new(
        id: RunId,
        started_unix_ms: u64,
        test: Test,
        place: PlaceInfo,
        drive: Option<DriveInfo>,
        versions: Versions,
    ) -> Self {
        Self {
            format: FORMAT,
            id,
            started_unix_ms,
            test,
            place,
            drive,
            versions,
        }
    }
}

/// The folder of the filesystem that `place` is, where `mount` is mounted: the subvolumes of one Btrfs filesystem and
/// the folders that are mounted elsewhere are told from each other by it. None when the path leads there in another way.
#[must_use]
pub fn folder_of(place: &Place, mount: &MountedAt) -> Option<String> {
    let below = place
        .path
        .strip_prefix(mount.mount_point.trim_end_matches('/'))?;
    if !below.is_empty() && !below.starts_with('/') {
        return None;
    }
    let folder = format!("{}{below}", mount.root.trim_end_matches('/'));
    let folder = folder.trim_end_matches('/');
    Some(if folder.is_empty() { "/" } else { folder }.to_owned())
}

impl PlaceInfo {
    /// Whether it is a folder that is reached through a service of the system.
    #[must_use]
    pub fn is_indirect(&self) -> bool {
        self.file_system == PORTAL
    }

    /// What a record keeps of `place`, where `mount` is mounted.
    #[must_use]
    pub fn new(place: &Place, mount: &MountedAt) -> Self {
        let space = |of: fn(&machine::Space) -> u64| match &mount.space {
            Reading::Value(space) => Reading::Value(of(space)),
            Reading::NoValue(reason) => Reading::NoValue(*reason),
        };
        Self {
            identity: mount.identity.clone(),
            path: place.path.clone(),
            folder: folder_of(place, mount),
            is_own_storage: place.is_own_storage,
            label: mount.label.clone(),
            file_system: mount.file_system.clone(),
            kind: mount.kind,
            total_bytes: space(|space| space.total),
            free_bytes: space(|space| space.available),
            behind: mount.behind.clone(),
        }
    }
}

impl DriveInfo {
    /// What a record keeps of `drive`. Without the key, which hashes the serial number, only its model
    /// tells it from others.
    #[must_use]
    pub fn new(drive: &Drive, key: Option<&IdentityKey>) -> Self {
        let id = key.map_or_else(
            || DriveId {
                model: drive.model.value().cloned(),
                serial_hash: None,
            },
            |key| drive.id(key),
        );
        Self {
            is_hash_of_one_serial: id.serial_hash.is_some() && drive.is_known_by_one_serial(),
            id,
            size: drive.size,
            transport: drive.transport,
            link: drive.link.clone(),
            hint: drive.hint,
        }
    }
}
