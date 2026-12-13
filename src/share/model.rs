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

//! The model of a drive as it is shared (docs/architecture.md, "What is shared"). It is a text of the drive, which can
//! be programmed, so it is only given for the kinds of drives that have one, and only when it was compared with every
//! private name that is known: those of the record and those of the computer. When one of them is found in it, or could
//! not be looked for, the drive is only "Drive".

use std::path::Path;

use bench::record::{DriveInfo, PlaceInfo, known_identity_key};
use machine::{
    Reading, Root,
    drives::{self, Behind, Drive, IdentityKey, Layer, NotOneDrive, Transport},
    identity::Identity,
    inventory::{Inventory, Words},
    places::{PlaceIdentity, names_in},
};

/// The most characters of a model that are given.
const LONGEST: usize = 64;
/// How much of a model is searched for a serial number, of which every part is tried.
const SEARCHED: usize = 2 * LONGEST;
/// From how many letters and digits on a name is found inside of a longer word too.
const UNBOUNDED: usize = 8;
/// The folders of the application's own storage, which Podokes and its sandbox name.
const OWN_FOLDERS: [&str; 8] = [
    ".var",
    "app",
    "com.leinardi.Podokes",
    "com.leinardi.Podokes.Devel",
    "data",
    ".local",
    "share",
    "podokes",
];

/// Why the model of a drive is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeftOut {
    /// A private name was found in it.
    Private,
    /// Something that it has to be compared with could not be read.
    Unsure,
    /// The drive is of a kind whose model is not known to be one.
    Kind,
}

/// What a place without one known drive is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stand {
    Folder,
    Zfs,
    Network,
    Image,
    Several,
    Virtual,
    Unknown,
}

/// The model of the drive of a result, or what stands for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Model {
    /// As the drive reports it.
    Known(String),
    /// The drive reports none.
    Nameless,
    LeftOut(LeftOut),
    /// There is not one drive that is known.
    None(Stand),
}

/// The private names of this computer, with what keeps them from being complete.
pub(crate) struct Computer {
    names: Vec<String>,
    inventory: Inventory,
    /// None when they could not be read.
    drives: Option<Vec<Drive>>,
    /// The key of the hashes in the records. None when there is none, or when it could not be read.
    key: Option<IdentityKey>,
}

impl Computer {
    /// Reads the computer `root`, and the key in the application's directory `data`. It reads files, so it is called off
    /// the main thread.
    pub(crate) fn read(root: &Root, data: &Path) -> Self {
        let identity = Identity::read(root);
        let homes = identity.homes().flat_map(names_in);
        let names = identity.host().into_iter().chain(identity.logins());
        let names = names.chain(homes).map(str::to_owned).collect();
        let inventory = Inventory::gather(root, &identity);
        if !inventory.missing().is_empty() {
            tracing::info!(
                "The models of drives are not shared, since these cannot be read: {:?}",
                inventory.missing()
            );
        }
        Self {
            names,
            inventory,
            drives: match drives::read(root) {
                Reading::Value(drives) => Some(drives),
                Reading::NoValue(_) => None,
            },
            key: known_identity_key(data).unwrap_or_else(|error| {
                tracing::warn!("The key of the drives cannot be read: {error}");
                None
            }),
        }
    }

    /// Whether `model`, that of `drive`, was compared with everything: the names of the computer, the identifiers of its
    /// drives, and the serial number of the drive itself.
    fn is_complete_for(&self, drive: &DriveInfo) -> bool {
        let Some(drives) = &self.drives else {
            return false;
        };
        let knows_serial = if drive.id.serial_hash.is_some() {
            // A hash of several parts tells nothing about one of them. Their drive does, if it is there: then its
            // serial numbers are among the identifiers.
            self.key.as_ref().is_some_and(|key| {
                let is_one = drive.is_hash_of_one_serial || drive.transport != Transport::Usb;
                is_one || drives.iter().any(|found| found.id(key) == drive.id)
            })
        } else {
            // The record does not say whether the drive has one. The drive itself does, if it is there.
            let is_it = |found: &&Drive| {
                found.model.value() == drive.id.model.as_ref()
                    && found.size == drive.size
                    && found.transport == drive.transport
            };
            let mut there = drives.iter().filter(is_it).peekable();
            there.peek().is_some() && there.all(|found| found.serial.is_none())
        };
        knows_serial && self.inventory.missing().is_empty()
    }

    /// Whether one of the names of the computer or of the identifiers of its drives is in `model`.
    fn is_in(&self, model: &str) -> bool {
        self.names.iter().any(|name| holds_name(model, name))
            || self.inventory.found_in(model.as_bytes(), Words::Users)
    }
}

impl Model {
    /// The model of `drive`, on which `place` is, or what stands for it.
    pub(super) fn of(place: &PlaceInfo, drive: Option<&DriveInfo>, computer: &Computer) -> Self {
        if place.is_indirect() {
            return Self::None(Stand::Folder);
        }
        let Some(drive) = drive else {
            return Self::None(match &place.behind {
                Behind::NotOneDrive(NotOneDrive::Zfs) => Stand::Zfs,
                Behind::NotOneDrive(NotOneDrive::Network) => Stand::Network,
                Behind::NotOneDrive(NotOneDrive::Loop) => Stand::Image,
                Behind::NotOneDrive(NotOneDrive::Several(_)) => Stand::Several,
                Behind::NotOneDrive(NotOneDrive::Virtual) => Stand::Virtual,
                Behind::Drive { .. } | Behind::Unknown(_) => Stand::Unknown,
            });
        };
        match drive.transport {
            Transport::Nvme | Transport::Sata | Transport::Usb | Transport::Mmc => {}
            Transport::Virtio | Transport::Other => return Self::LeftOut(LeftOut::Kind),
        }
        // The commands of drives have no other characters in a model. Only what is given is searched.
        let model: String = drive
            .id
            .model
            .iter()
            .flat_map(|model| model.chars())
            .filter(|character| matches!(character, ' '..='~'))
            .collect();
        let model = model.trim();
        if model.is_empty() {
            return Self::Nameless;
        }
        let is_private = names_of(place).iter().any(|name| holds_name(model, name))
            || computer.is_in(model)
            || drive.id.serial_hash.as_ref().is_some_and(|hash| {
                let key = computer.key.as_ref();
                key.is_some_and(|key| holds_serial(model, key, hash))
            });
        if is_private {
            Self::LeftOut(LeftOut::Private)
        } else if computer.is_complete_for(drive) {
            let shown: String = model.chars().take(LONGEST).collect();
            Self::Known(shown.trim_end().to_owned())
        } else {
            Self::LeftOut(LeftOut::Unsure)
        }
    }

    /// Why it is left out, if it is.
    pub(crate) const fn left_out(&self) -> Option<LeftOut> {
        match self {
            Self::LeftOut(why) => Some(*why),
            Self::Known(_) | Self::Nameless | Self::None(_) => None,
        }
    }
}

/// The names that the record of `place` has: its label, the folders of its path, what is mounted there, its UUID, and what
/// the devices between it and its drive are called.
fn names_of(place: &PlaceInfo) -> Vec<&str> {
    let mut paths: Vec<&str> = vec![&place.path];
    paths.extend(place.folder.as_deref());
    let mut names = Vec::new();
    match &place.identity {
        PlaceIdentity::FileSystem(uuid) => names.push(uuid.as_str()),
        PlaceIdentity::Mount {
            source,
            mount_point,
        } => paths.extend([source.as_str(), mount_point.as_str()]),
    }
    if let Behind::Drive { layers, .. } = &place.behind {
        names.extend(layers.iter().map(|layer| match layer {
            Layer::Partition(name)
            | Layer::Encrypted(name)
            | Layer::LogicalVolume(name)
            | Layer::Mapped(name) => name.as_str(),
        }));
    }
    let folders = paths.into_iter().flat_map(names_in);
    names.extend(folders.filter(|name| !place.is_own_storage || !OWN_FOLDERS.contains(name)));
    names.extend(place.label.as_deref());
    names
}

/// The runs of letters and digits in `text`, in lower case.
fn words_of(text: &str) -> Vec<String> {
    text.split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Whether `name` is in `model`, in any case and whatever stands between its words: as whole words, and a long one inside
/// of others too. Of a name with a domain the first part is looked for as well.
fn holds_name(model: &str, name: &str) -> bool {
    let words = words_of(model);
    let holds = |name: &str| {
        let wanted = words_of(name);
        if wanted.is_empty() {
            let name = name.trim();
            return !name.is_empty() && model.contains(name);
        }
        let together = wanted.concat();
        words.windows(wanted.len()).any(|found| found == wanted)
            || together.chars().count() >= UNBOUNDED && words.concat().contains(&together)
    };
    let first = name.split_once('.').map(|(first, _)| first);
    holds(name) || first.is_some_and(|first| !first.is_empty() && holds(first))
}

/// Whether a part of `model` has the `hash` that the record has of the serial number of its drive.
fn holds_serial(model: &str, key: &IdentityKey, hash: &str) -> bool {
    // It has ASCII characters only.
    let model = model.get(..SEARCHED).unwrap_or(model);
    let is_it = |text: &str| key.hash(text).as_deref() == Some(hash);
    [model.to_owned(), model.to_uppercase(), model.to_lowercase()]
        .iter()
        .any(|model| {
            let ends = |start: usize| start + 1..=model.len();
            (0..model.len())
                .any(|start| ends(start).any(|end| model.get(start..end).is_some_and(is_it)))
        })
}

#[cfg(test)]
mod tests;
