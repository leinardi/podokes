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

//! The places as the window lists them: the name, the section, the storage behind each, and why one
//! cannot be tested (ui.md, "Sidebar of places"). Made of what `machine` read, without GTK.

use bench::{
    schedule::{DriveCounters, OLDEST_FIO, PlaceFacts, Refusal, Schedule},
    test::{Kind, Quick, Test},
};
use machine::{
    Root, Snapshot,
    drives::{Behind, Drive, NotOneDrive, Use},
    places::{MountKey, MountedAt, Obstacle, Place, PlaceIdentity},
};

use crate::words::{format::printable, places as words};

/// The filesystem through which the sandbox reaches a folder that the user picked.
pub(crate) const PORTAL: &str = "fuse.portal";

/// What an entry is known by from one reading of the machine to the next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PlaceKey {
    /// The application's own storage.
    OwnStorage,
    /// A mount. A clone of a drive has the filesystem of the drive, and one filesystem can be mounted
    /// twice, so the filesystem alone does not tell one.
    Mount {
        /// Its filesystem.
        identity: PlaceIdentity,
        /// Where it is mounted.
        point: String,
    },
    /// A mount of which nothing is known but where it is.
    Path(String),
    /// A drive of which no filesystem is mounted.
    Drive(DriveKey),
    /// The folder that the user picked: there is one at most.
    Folder,
}

/// A place that something happened in. The key of a folder that was picked is that of every other one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Spot {
    key: PlaceKey,
    path: Option<String>,
}

impl Spot {
    /// Whether `entry` is where this is, whatever is mounted there now.
    pub(crate) fn is_at(&self, entry: &PlaceEntry) -> bool {
        self.path.is_some()
            && self.path == entry.spot().path
            && (self.key == PlaceKey::Folder) == (entry.key == PlaceKey::Folder)
    }
}

/// Where a test is to run: a place, and what is mounted there. It is made of the entry that the user was shown
/// and never of a later one, so that a test starts nowhere else.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    key: PlaceKey,
    path: String,
    mount: MountKey,
}

impl Target {
    /// The path of the place.
    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    /// Whether it is the folder that the user picked, which is none of the places of the system.
    pub(crate) fn is_folder(&self) -> bool {
        self.key == PlaceKey::Folder
    }

    /// Whether it is the application's own storage, whose folder may not be there yet.
    pub(crate) fn is_own_storage(&self) -> bool {
        self.key == PlaceKey::OwnStorage
    }

    /// Whether `mount` is the one that was there.
    pub(crate) fn is_mounted(&self, mount: &MountedAt) -> bool {
        mount.key() == self.mount
    }
}

/// What a drive is known by while it is plugged in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DriveKey {
    name: String,
    model: Option<String>,
    size: Option<u64>,
}

impl DriveKey {
    pub(crate) fn of(drive: &Drive) -> Self {
        Self {
            name: drive.name.clone(),
            model: drive.model.value().cloned(),
            size: drive.size.value().copied(),
        }
    }
}

/// The titled sections of the sidebar, in their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Section {
    /// Places on the drives inside the computer.
    ThisComputer,
    /// Places on USB drives.
    PluggedIn,
    /// Storage whose drives cannot be seen, and the folder that was picked.
    OtherStorage,
}

impl Section {
    pub(crate) const ALL: [Self; 3] = [Self::ThisComputer, Self::PluggedIn, Self::OtherStorage];
}

/// What a place is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Storage {
    /// One drive.
    Drive(Box<Drive>),
    /// A ZFS pool.
    Zfs,
    /// Another computer.
    Network,
    /// A file that acts as a drive.
    Image,
    /// Several drives.
    Several,
    /// Something the kernel makes up.
    Virtual,
    /// A drive that cannot be told.
    Unknown,
}

impl Storage {
    fn behind(mount: &MountedAt, drives: &[Drive]) -> Self {
        match &mount.behind {
            Behind::Drive { name, .. } => drives
                .iter()
                .find(|drive| drive.name == *name)
                .map_or(Self::Unknown, |drive| Self::Drive(Box::new(drive.clone()))),
            Behind::NotOneDrive(kind) => Self::without_drive(kind),
            Behind::Unknown(_) => Self::Unknown,
        }
    }

    pub(crate) const fn without_drive(kind: &NotOneDrive) -> Self {
        match kind {
            NotOneDrive::Network => Self::Network,
            NotOneDrive::Zfs => Self::Zfs,
            NotOneDrive::Loop => Self::Image,
            NotOneDrive::Several(_) => Self::Several,
            NotOneDrive::Virtual => Self::Virtual,
        }
    }

    /// The drive, if it is one.
    pub(crate) fn drive(&self) -> Option<&Drive> {
        match self {
            Self::Drive(drive) => Some(drive),
            Self::Zfs
            | Self::Network
            | Self::Image
            | Self::Several
            | Self::Virtual
            | Self::Unknown => None,
        }
    }

    fn section(&self) -> Section {
        match self.drive() {
            Some(drive) if drive.is_usb() => Section::PluggedIn,
            Some(_) => Section::ThisComputer,
            None => Section::OtherStorage,
        }
    }

    /// The icon: it tells a drive inside the computer from one that is plugged in, and never what kind
    /// of drive it is.
    const fn icon(&self) -> &'static str {
        match self {
            Self::Drive(drive) if drive.is_usb() => "drive-removable-media-symbolic",
            Self::Zfs | Self::Several => "drive-multidisk-symbolic",
            Self::Network => "folder-remote-symbolic",
            Self::Drive(_) | Self::Image | Self::Virtual | Self::Unknown => {
                "drive-harddisk-symbolic"
            }
        }
    }
}

/// Why a place cannot be tested.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Blocked {
    /// Less is free than a quick test needs.
    Full {
        /// What is free, in bytes.
        free: u64,
        /// What has to be free, in bytes.
        needed: u64,
    },
    /// It is open for reading only.
    ReadOnly,
    /// No filesystem of the drive is seen.
    NotOpened,
    /// This user cannot write there.
    NoAccess,
    /// What is mounted there cannot be told.
    Unreadable,
}

/// How a folder that was picked is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// As any other folder.
    Direct,
    /// Through a service of the system, which slows small transfers down.
    Indirect,
}

/// An entry of the sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaceEntry {
    /// What it is known by.
    pub(crate) key: PlaceKey,
    /// The name, as it can be shown.
    pub(crate) name: String,
    /// The section it is in.
    pub(crate) section: Section,
    /// What it is on.
    pub(crate) storage: Storage,
    /// The place; `None` for a drive that is not opened.
    pub(crate) place: Option<Place>,
    /// Why it cannot be tested, if it cannot.
    pub(crate) blocked: Option<Blocked>,
    /// How it is reached, for a folder that was picked.
    pub(crate) folder: Option<Reach>,
    /// Whether the counters of its drive could be read, which was tried.
    pub(crate) counters: DriveCounters,
}

impl PlaceEntry {
    fn of(root: &Root, place: &Place, drives: &[Drive]) -> Self {
        let counters = DriveCounters::try_read(root, place);
        let mount = place.mount.value();
        let storage = mount.map_or(Storage::Unknown, |mount| Storage::behind(mount, drives));
        let key = if place.is_own_storage {
            PlaceKey::OwnStorage
        } else {
            mount.map_or_else(
                || PlaceKey::Path(place.path.clone()),
                |mount| PlaceKey::Mount {
                    identity: mount.identity.clone(),
                    point: mount.mount_point.clone(),
                },
            )
        };
        Self {
            name: name(place),
            section: if place.is_own_storage {
                Section::ThisComputer
            } else {
                storage.section()
            },
            blocked: blocked(place, drives, counters),
            counters,
            place: Some(place.clone()),
            folder: None,
            storage,
            key,
        }
    }

    /// The entry of the folder `place`, which the user picked.
    fn folder(root: &Root, place: &Place, drives: &[Drive]) -> Self {
        let is_indirect = place
            .mount
            .value()
            .is_some_and(|mount| mount.file_system == PORTAL);
        Self {
            key: PlaceKey::Folder,
            name: last_component(&place.path),
            section: Section::OtherStorage,
            folder: Some(if is_indirect {
                Reach::Indirect
            } else {
                Reach::Direct
            }),
            ..Self::of(root, place, drives)
        }
    }

    /// The entry of `drive`, of which no filesystem is seen.
    fn not_opened(drive: &Drive) -> Self {
        let storage = Storage::Drive(Box::new(drive.clone()));
        Self {
            key: PlaceKey::Drive(DriveKey::of(drive)),
            name: words::model(&storage),
            section: storage.section(),
            place: None,
            blocked: Some(Blocked::NotOpened),
            folder: None,
            counters: DriveCounters::Unreadable,
            storage,
        }
    }

    /// Where it is.
    pub(crate) fn spot(&self) -> Spot {
        Spot {
            key: self.key.clone(),
            path: self.place.as_ref().map(|place| place.path.clone()),
        }
    }

    /// It as the target of a test; `None` when nothing is known of what is mounted there.
    pub(crate) fn target(&self) -> Option<Target> {
        let place = self.place.as_ref()?;
        Some(Target {
            key: self.key.clone(),
            path: place.path.clone(),
            mount: place.mount.value()?.key(),
        })
    }

    /// Whether the same files are there as in `other`: the same folder of the same filesystem, which may have
    /// been mounted again. The subvolumes of one Btrfs filesystem are told by that folder.
    pub(crate) fn has_files_of(&self, other: &Self) -> bool {
        let files = |entry: &Self| {
            let mount = entry.place.as_ref()?.mount.value()?;
            Some((mount.identity.clone(), mount.root.clone()))
        };
        let files_here = files(self);
        files_here.is_some() && files_here == files(other)
    }

    /// Whether a quick test can run there.
    pub(crate) const fn can_be_tested(&self) -> bool {
        self.blocked.is_none()
    }

    /// The icon.
    pub(crate) const fn icon(&self) -> &'static str {
        if self.folder.is_some() {
            "folder-symbolic"
        } else {
            self.storage.icon()
        }
    }

    /// The drive it is on, if it is known.
    pub(crate) fn drive_key(&self) -> Option<DriveKey> {
        self.storage.drive().map(DriveKey::of)
    }
}

/// The entries of the machine at `root` as `snapshot` has it, with the `folder` that was picked: section by
/// section, and in each the places in the order of the system before the drives that are not opened. It reads
/// the counters of the drives, so it is not called on the main thread.
pub(crate) fn entries(root: &Root, snapshot: &Snapshot, folder: Option<&Place>) -> Vec<PlaceEntry> {
    let places = snapshot.places.value().map_or(&[][..], Vec::as_slice);
    let drives = snapshot.drives.value().map_or(&[][..], Vec::as_slice);
    let not_opened = drives
        .iter()
        // A drive another device is made of is in use, by a volume that is not seen.
        .filter(|drive| drive.in_use == Use::NotSeen)
        .map(PlaceEntry::not_opened);
    // The mount that holds the application's own storage is "Home" already: outside of a sandbox it is
    // listed itself too.
    let home = places
        .iter()
        .find(|place| place.is_own_storage)
        .and_then(|place| place.mount.value())
        .map(|mount| mount.mount_point.as_str());
    let mut entries: Vec<PlaceEntry> = places
        .iter()
        .filter(|place| place.is_own_storage || home != Some(place.path.as_str()))
        .map(|place| PlaceEntry::of(root, place, drives))
        .chain(not_opened)
        .chain(folder.map(|place| PlaceEntry::folder(root, place, drives)))
        .collect();
    entries.sort_by_key(|entry| entry.section);
    entries
}

fn name(place: &Place) -> String {
    let label = place.mount.value().and_then(|mount| mount.label.as_deref());
    name_of(place.is_own_storage, label, &place.path)
}

/// The name of a place, now or in the history: the label of its volume, else its folder at `path`.
pub(crate) fn name_of(is_own_storage: bool, label: Option<&str>, path: &str) -> String {
    if is_own_storage {
        return words::home();
    }
    match label.filter(|label| !label.trim().is_empty()) {
        Some(label) => printable(label),
        None if path == "/" => words::system(),
        None => last_component(path),
    }
}

/// The name of the folder at `path`.
pub(crate) fn last_component(path: &str) -> String {
    printable(
        path.rsplit('/')
            .find(|part| !part.is_empty())
            .unwrap_or("/"),
    )
}

/// Why no quick test with its usual settings can run in `place`.
fn blocked(place: &Place, drives: &[Drive], counters: DriveCounters) -> Option<Blocked> {
    let Some(facts) = PlaceFacts::of(place, drives, counters) else {
        return Some(Blocked::Unreadable);
    };
    if let Some(obstacle) = facts.obstacle {
        return Some(match obstacle {
            Obstacle::ReadOnly => Blocked::ReadOnly,
            Obstacle::NoAccess => Blocked::NoAccess,
        });
    }
    let test = Test {
        kind: Kind::Quick(Quick::default()),
        limit: None,
    };
    // Whether fio is there is no property of a place.
    match Schedule::new(test, &facts, Some(OLDEST_FIO)) {
        Err(Refusal::NotEnoughSpace { free, needed }) => Some(Blocked::Full { free, needed }),
        Ok(_)
        | Err(
            Refusal::ReadOnly
            | Refusal::NoAccess
            | Refusal::FioMissing
            | Refusal::FioTooOld(_)
            | Refusal::FileTooLarge { .. }
            | Refusal::FileFilledWithZeros
            | Refusal::NoCounters
            | Refusal::LimitTooSmall { .. },
        ) => None,
    }
}

#[cfg(test)]
mod tests;
