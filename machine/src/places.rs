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

//! The places a test can run in: the application's own storage and the mounted filesystems.
//!
//! In the Flatpak the mounts are those below the folders the application may read. In a native build
//! they are every filesystem on a block device, every ZFS dataset and every network share, but for the
//! kernel's own, the images of packages, the boot partitions and what is mounted twice
//! (docs/architecture.md, "Which mounts are places").
//!
//! What is said of a place is of one mount. The mount table is read before and after a place is
//! probed, and the place is kept only when its mount is the same in both, the probed path is on that
//! mount, and both say the same about being read-only. A second attempt follows for the others.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    block::{self, DeviceNumber},
    drives::{self, Behind},
    mountinfo::{self, Mount},
    reading::{Reading, Reason},
    root::{Failure, Root, Space},
    udev,
};

/// The folders below which the Flatpak sees the mounts of the computer.
const PERMITTED: [&str; 3] = ["/media", "/run/media", "/mnt"];
/// The folders whose mounts belong to the start of the computer.
const BOOT: [&str; 2] = ["/boot", "/efi"];
/// The filesystems of images: always read-only, and not a place of a user.
const IMAGES: [&str; 2] = ["squashfs", "erofs"];
/// How often a place is looked at before it is said to change.
const ATTEMPTS: usize = 2;

/// A folder a test can run in, or could.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    /// The folder: a mount point, or the application's own storage.
    pub path: String,
    /// Whether it is the application's own storage.
    pub is_own_storage: bool,
    /// The filesystem mounted there, or why nothing can be said of it.
    pub mount: Reading<MountedAt>,
}

/// What is mounted at a place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MountedAt {
    /// What the place is known by.
    pub identity: PlaceIdentity,
    /// Where its data is.
    pub kind: Kind,
    /// The type of the filesystem, as the kernel names it.
    pub file_system: String,
    /// What is mounted: a device, a dataset or a share.
    pub source: String,
    /// The folder of the filesystem that is mounted, `/` for all of it.
    pub root: String,
    /// The mount point.
    pub mount_point: String,
    /// The kernel's number of the mount, which `statx` gives for every file on it. It is of this mount
    /// only, so it is in no snapshot.
    #[serde(skip)]
    pub mount_id: u64,
    /// The number of the device, anonymous for Btrfs, ZFS and shares.
    pub device: DeviceNumber,
    /// The options of the mount.
    pub options: Vec<String>,
    /// The options of the filesystem that say how it stores data.
    pub file_system_options: Vec<String>,
    /// The drive it is on, if it is one.
    pub behind: Behind,
    /// The label of the volume, if udev knows one.
    pub label: Option<String>,
    /// The size and what is free.
    pub space: Reading<Space>,
    /// Why no test can run there; `None` when one can, as far as this crate can tell: whether what
    /// is free is enough depends on the test.
    pub obstacle: Option<Obstacle>,
}

/// What tells the mount of a place from every other one that can be at the same path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MountKey {
    /// What the place is known by.
    pub identity: PlaceIdentity,
    /// The number of the device.
    pub device: DeviceNumber,
    /// The folder of the filesystem that is mounted: the subvolumes of one Btrfs filesystem share the
    /// identity.
    pub root: String,
    /// The kernel's number of the mount, which another one has when the same filesystem is mounted again.
    pub mount_id: u64,
}

impl MountedAt {
    /// What tells this mount from another one at the same path.
    #[must_use]
    pub fn key(&self) -> MountKey {
        MountKey {
            identity: self.identity.clone(),
            device: self.device,
            root: self.root.clone(),
            mount_id: self.mount_id,
        }
    }
}

/// What a place is known by, also after it was unplugged. The subvolumes of one Btrfs filesystem share
/// it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaceIdentity {
    /// The UUID of its filesystem.
    FileSystem(String),
    /// What is mounted and where, for a filesystem udev knows no UUID of.
    Mount {
        /// What is mounted.
        source: String,
        /// Where.
        mount_point: String,
    },
}

/// The names in `path`, a folder, a device, a share or a dataset, that a person or a computer may have given: every part
/// of it but the folders that every system has. The server of a share is one of them, whole.
#[must_use]
pub fn names_in(path: &str) -> Vec<&str> {
    let server = mountinfo::server(path);
    path.split('/')
        .chain(server)
        .filter(|name| !name.is_empty() && !mountinfo::is_system_folder(name))
        .collect()
}

/// Where the data of a place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// On a block device of this computer.
    Local,
    /// On another computer.
    Network,
    /// In a ZFS pool.
    Zfs,
    /// In a file that is mounted as a drive.
    Loop,
}

/// Why no test can run in a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Obstacle {
    /// The mount or its filesystem is read-only.
    ReadOnly,
    /// This user cannot write there.
    NoAccess,
}

/// The places of the machine: the application's own storage, the directory `own_storage`, then the
/// mounts in the order of the kernel. No value when the mount table cannot be read.
#[must_use]
pub fn read(root: &Root, own_storage: &str) -> Reading<Vec<Place>> {
    let own_storage = root
        .real_path(own_storage)
        .unwrap_or_else(|_| own_storage.to_owned());
    let mut table = match mountinfo::read(root) {
        Ok(table) => table,
        Err(failure) => return Reading::NoValue(failure.into()),
    };
    // Every path in its order, then what was found of it.
    let mut paths: Vec<String> = Vec::new();
    let mut found: BTreeMap<String, Reading<MountedAt>> = BTreeMap::new();
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            table = match mountinfo::read(root) {
                Ok(table) => table,
                // What the first attempt found stands.
                Err(_) => break,
            };
        }
        let candidates = candidates(&table, &own_storage, root.is_flatpak());
        // The first attempt looks at every place, the next at what was left.
        let open: Vec<(String, Mount)> = if attempt == 0 {
            paths = candidates.iter().map(|(path, _)| path.clone()).collect();
            candidates
        } else {
            let open: Vec<(String, Mount)> = candidates
                .into_iter()
                .filter(|(path, _)| {
                    found.get(path) == Some(&Reading::NoValue(Reason::ChangedWhileRead))
                })
                .collect();
            // What is no longer mounted is no place.
            found.retain(|path, mount| {
                *mount != Reading::NoValue(Reason::ChangedWhileRead)
                    || open.iter().any(|(candidate, _)| candidate == path)
            });
            open
        };
        if open.is_empty() {
            break;
        }
        let probes: Vec<(String, Mount, Probe)> = open
            .into_iter()
            .map(|(path, mount)| {
                let probe = if path == own_storage {
                    Probe::take(root, closest_existing(root, &path), &mount)
                } else {
                    Probe::take(root, &path, &mount)
                };
                (path, mount, probe)
            })
            .collect();
        let after = mountinfo::read(root);
        for (path, mount, probe) in probes {
            let reading = if let Err(failure) = after {
                Reading::NoValue(failure.into())
            } else if after.as_ref().is_ok_and(|after| after.contains(&mount))
                && probe.is_of(&mount)
            {
                Reading::Value(probe.describe(mount))
            } else if let Err(failure @ Failure::Unreadable { .. }) = probe.mount_id {
                // The kernel does not tell the mount: another look would not either.
                Reading::NoValue(failure.into())
            } else {
                Reading::NoValue(Reason::ChangedWhileRead)
            };
            found.insert(path, reading);
        }
    }
    Reading::Value(
        paths
            .into_iter()
            .filter_map(|path| {
                let mount = found.remove(&path)?;
                Some(Place {
                    is_own_storage: path == own_storage,
                    path,
                    mount,
                })
            })
            .collect(),
    )
}

/// The folder `path`, which the user picked, with what is mounted there, as if it were a place. No value
/// when it is not there or its mount cannot be told.
#[must_use]
pub fn read_folder(root: &Root, path: &str) -> Reading<Place> {
    let path = match root.real_path(path) {
        Ok(path) => path,
        Err(failure) => return Reading::NoValue(failure.into()),
    };
    let mut failure = Reason::ChangedWhileRead;
    for _ in 0..ATTEMPTS {
        let table = match mountinfo::read(root) {
            Ok(table) => table,
            Err(failure) => return Reading::NoValue(failure.into()),
        };
        let Some(mount) = holder(&visible(&table), &path) else {
            return Reading::NoValue(Reason::from(Failure::Absent));
        };
        let probe = Probe::take(root, &path, mount);
        if let Err(refused @ Failure::Unreadable { .. }) = probe.mount_id {
            failure = refused.into();
            continue;
        }
        let is_there = mountinfo::read(root).is_ok_and(|after| after.contains(mount));
        if is_there && probe.is_of(mount) {
            return Reading::Value(Place {
                mount: Reading::Value(probe.describe(mount.clone())),
                is_own_storage: false,
                path,
            });
        }
    }
    Reading::NoValue(failure)
}

/// What tells the mount that is at `place` now, which may be another one than when the place was read. No
/// value when the folder is gone or its mount cannot be told.
#[must_use]
pub fn mounted_now(root: &Root, place: &Place) -> Reading<MountKey> {
    let path = if place.is_own_storage {
        closest_existing(root, &place.path)
    } else {
        &place.path
    };
    match read_folder(root, path) {
        Reading::Value(now) => now.mount.map(|mount| mount.key()),
        Reading::NoValue(reason) => Reading::NoValue(reason),
    }
}

/// `path`, or the closest folder above it that exists: the application creates its storage only when it
/// needs it.
fn closest_existing<'path>(root: &Root, path: &'path str) -> &'path str {
    let mut path = path;
    while !path.is_empty() && !root.exists(path) {
        path = path.rsplit_once('/').map_or("", |(parent, _)| parent);
    }
    if path.is_empty() { "/" } else { path }
}

/// What a look at a path gives.
struct Probe {
    mount_id: Result<u64, Failure>,
    space: Result<Space, Failure>,
    writable: Result<bool, Failure>,
    /// The drive and what udev knows, looked up while the mount is known to be there.
    behind: Behind,
    udev: BTreeMap<String, String>,
}

impl Probe {
    fn take(root: &Root, path: &str, mount: &Mount) -> Self {
        let device = if mount.device.is_anonymous() {
            block::number_of(root, &mount.source).value().copied()
        } else {
            Some(mount.device)
        };
        Self {
            mount_id: root.mount_id_of(path),
            space: root.statvfs(path),
            writable: root.writable(path),
            behind: drives::behind(root, mount),
            udev: device
                .and_then(|device| udev::properties(root, device).ok())
                .unwrap_or_default(),
        }
    }

    /// Whether the probe is of `mount`. One that was refused says nothing of another mount: the
    /// folder is closed to this user.
    fn is_of(&self, mount: &Mount) -> bool {
        let same_mount = match self.mount_id {
            Ok(id) => id == mount.id,
            Err(failure) => failure == Failure::Denied,
        };
        same_mount
            && self
                .space
                .map_or(true, |space| space.read_only == mount.is_read_only())
    }

    fn describe(self, mount: Mount) -> MountedAt {
        let obstacle = if mount.is_read_only() {
            Some(Obstacle::ReadOnly)
        } else if self.writable == Ok(true) {
            None
        } else {
            Some(Obstacle::NoAccess)
        };
        let mut udev = self.udev;
        MountedAt {
            identity: udev.remove(udev::FS_UUID).map_or_else(
                || PlaceIdentity::Mount {
                    source: mount.source.clone(),
                    mount_point: mount.point.clone(),
                },
                PlaceIdentity::FileSystem,
            ),
            kind: kind(&mount),
            file_system: mount.fs_type,
            source: mount.source,
            root: mount.root,
            mount_point: mount.point,
            mount_id: mount.id,
            device: mount.device,
            options: mount.options,
            file_system_options: mount.super_options,
            behind: self.behind,
            label: udev.remove(udev::FS_LABEL),
            space: self.space.into(),
            obstacle,
        }
    }
}

/// Where the data of `mount` is.
fn kind(mount: &Mount) -> Kind {
    if mount.is_network {
        Kind::Network
    } else if mount.fs_type == "zfs" {
        Kind::Zfs
    } else if mount.device.is_loop() || mount.source.starts_with("/dev/loop") {
        Kind::Loop
    } else {
        Kind::Local
    }
}

/// The IDs of the mounts in `table` that are places, that of the application's own storage included.
pub(crate) fn listed(table: &[Mount], own_storage: &str, is_flatpak: bool) -> BTreeSet<u64> {
    candidates(table, own_storage, is_flatpak)
        .into_iter()
        .map(|(_, mount)| mount.id)
        .collect()
}

/// The folders that are places in the mount table `table`, each with its mount.
fn candidates(table: &[Mount], own_storage: &str, is_flatpak: bool) -> Vec<(String, Mount)> {
    let visible = visible(table);
    let mut places: Vec<(String, Mount)> = holder(&visible, own_storage)
        .map(|mount| (own_storage.to_owned(), mount.clone()))
        .into_iter()
        .collect();

    let mut listed = BTreeSet::new();
    for mount in &visible {
        let is_place = mount.point != own_storage
            && mount.stores_data()
            && if is_flatpak {
                is_below_permitted(&mount.point)
            } else {
                is_native_place(mount)
                    && !is_folder_of_a_place(mount, &visible)
                    && listed.insert((mount.device, &mount.source, &mount.root))
            };
        if is_place {
            places.push((mount.point.clone(), (*mount).clone()));
        }
    }
    places
}

/// The mounts of `table` that no other one hides.
fn visible(table: &[Mount]) -> Vec<&Mount> {
    let parents: BTreeMap<u64, u64> = table.iter().map(|mount| (mount.id, mount.parent)).collect();
    table
        .iter()
        .filter(|mount| !is_covered(mount, table, &parents))
        .collect()
}

/// The mount of `visible` that the folder `path` is on.
fn holder<'table>(visible: &[&'table Mount], path: &str) -> Option<&'table Mount> {
    visible
        .iter()
        .copied()
        .filter(|mount| is_at_or_below(path, &mount.point))
        .max_by_key(|mount| mount.point.len())
}

/// Whether another mount hides `mount`: one at its mount point or above it that it does not descend
/// from.
fn is_covered(mount: &Mount, table: &[Mount], parents: &BTreeMap<u64, u64>) -> bool {
    let mut ancestors = BTreeSet::from([mount.id]);
    let mut current = mount.id;
    while let Some(parent) = parents.get(&current) {
        if !ancestors.insert(*parent) {
            break;
        }
        current = *parent;
    }
    table
        .iter()
        .any(|other| !ancestors.contains(&other.id) && is_at_or_below(&mount.point, &other.point))
}

/// Whether `path` is below one of the folders the Flatpak sees the mounts of.
pub(crate) fn is_below_permitted(path: &str) -> bool {
    PERMITTED
        .iter()
        .any(|folder| path != *folder && is_at_or_below(path, folder))
}

/// Whether `mount` is a place outside the sandbox, as far as it tells alone.
fn is_native_place(mount: &Mount) -> bool {
    let is_boot = BOOT
        .iter()
        .any(|folder| is_at_or_below(&mount.point, folder));
    // An image a user mounted is below the folders for that; a package's is anywhere else.
    let is_package =
        kind(mount) == Kind::Loop && mount.is_read_only() && !is_below_permitted(&mount.point);
    !is_boot && !is_package && !IMAGES.contains(&mount.fs_type.as_str())
}

/// Whether `mount` is a folder, bound to another path, of a filesystem that is a place itself, and as
/// good a place: a system that keeps its root read-only binds the folders that are not.
fn is_folder_of_a_place(mount: &Mount, visible: &[&Mount]) -> bool {
    !is_whole(mount)
        && visible.iter().any(|other| {
            other.device == mount.device
                && other.source == mount.source
                && is_whole(other)
                && is_at_or_below(&mount.root, &other.root)
                && is_native_place(other)
                && (mount.is_read_only() || !other.is_read_only())
        })
}

/// Whether all of a filesystem, or of a Btrfs subvolume, is mounted, and not a folder of it.
fn is_whole(mount: &Mount) -> bool {
    let subvolume = mount
        .super_options
        .iter()
        .find_map(|option| option.strip_prefix("subvol="));
    mount.root == subvolume.unwrap_or("/")
}

/// Whether `path` is `folder` or inside it.
pub(crate) fn is_at_or_below(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder.trim_end_matches('/'))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_is_not_its_neighbour() {
        assert!(is_at_or_below("/mnt/a", "/mnt"));
        assert!(is_at_or_below("/mnt", "/mnt"));
        assert!(is_at_or_below("/mnt", "/"));
        assert!(!is_at_or_below("/mnt2", "/mnt"));
        assert!(!is_below_permitted("/mnt"));
        assert!(is_below_permitted("/run/media/a/b"));
    }
}
