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

//! Where a test ran, as its page and its result say it.

use bench::record::{DriveInfo, PlaceInfo, RunInfo};
use machine::drives::Behind;

use crate::{
    note::{Glyph, Note},
    place_entry::{PORTAL, PlaceEntry, Reach, Storage, name_of},
    place_view::is_encrypted,
    words::{place, places, run},
};

/// What the record of a test has of `place` and its `drive`: the model, or what stands for it.
pub(crate) fn model_of(place: &PlaceInfo, drive: Option<&DriveInfo>) -> String {
    if place.file_system == PORTAL {
        return places::folder(&Storage::Unknown);
    }
    if let Some(drive) = drive {
        return places::model_of_drive(drive.id.model.as_deref());
    }
    places::model(&match &place.behind {
        Behind::NotOneDrive(kind) => Storage::without_drive(kind),
        Behind::Drive { .. } | Behind::Unknown(_) => Storage::Unknown,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Subject {
    /// The name of the place.
    pub(crate) place: String,
    /// The model of its drive, if it is on one that is known.
    pub(crate) drive: Option<String>,
    /// The model, or what stands for it.
    pub(crate) model: String,
    /// The path of the place, unless a service of the system stands before it, whose path tells nothing.
    pub(crate) path: Option<String>,
    pub(crate) is_btrfs: bool,
    /// Whether it is reached through that service.
    pub(crate) is_indirect: bool,
    /// Why nothing can be verified there.
    pub(crate) unverified: Option<String>,
    /// What is good to know of the drive beside the values.
    pub(crate) hints: Vec<Note>,
}

impl Subject {
    /// That of a test of the past, as its record has it.
    pub(crate) fn of_record(info: &RunInfo) -> Self {
        let is_indirect = info.place.file_system == PORTAL;
        let drive = info
            .drive
            .as_ref()
            .map(|drive| places::model_of_drive(drive.id.model.as_deref()));
        let of_drive = info
            .drive
            .as_ref()
            .and_then(|drive| drive.hint)
            .map(|hint| Note::plain(Glyph::Plug, place::hint(hint)));
        let of_encryption = is_encrypted(&info.place.behind)
            .then(|| Note::plain(Glyph::Lock, place::encryption_hint()));
        Self {
            place: name_of(
                info.place.is_own_storage,
                info.place.label.as_deref(),
                &info.place.path,
            ),
            model: model_of(&info.place, info.drive.as_ref()),
            drive,
            path: (!is_indirect).then(|| info.place.path.clone()),
            is_btrfs: info.place.file_system == "btrfs",
            is_indirect,
            unverified: run::why_not_verified(&info.place.behind),
            hints: of_drive.into_iter().chain(of_encryption).collect(),
        }
    }

    pub(crate) fn of(entry: &PlaceEntry) -> Self {
        let mount = entry.place.as_ref().and_then(|place| place.mount.value());
        let drive = entry.storage.drive();
        let is_indirect = entry.folder == Some(Reach::Indirect);
        let of_drive = drive
            .and_then(|drive| drive.hint)
            .map(|hint| Note::plain(Glyph::Plug, place::hint(hint)));
        let of_encryption = mount
            .filter(|mount| is_encrypted(&mount.behind))
            .map(|_| Note::plain(Glyph::Lock, place::encryption_hint()));
        Self {
            place: entry.name.clone(),
            drive: drive.map(|_| places::model(&entry.storage)),
            model: if entry.folder.is_some() {
                places::folder(&entry.storage)
            } else {
                places::model(&entry.storage)
            },
            path: entry
                .place
                .as_ref()
                .filter(|_| !is_indirect)
                .map(|place| place.path.clone()),
            is_btrfs: mount.is_some_and(|mount| mount.file_system == "btrfs"),
            is_indirect,
            unverified: mount.and_then(|mount| run::why_not_verified(&mount.behind)),
            hints: of_drive.into_iter().chain(of_encryption).collect(),
        }
    }
}
