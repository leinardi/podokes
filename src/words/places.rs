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

//! What is said of the places: the sidebar, and the pages of a place that has nothing to test.

use gettextrs::gettext;

use super::format::{capacity, capacity_at_least, printable};
use crate::{
    i18n::{gettext_f, ngettext_f},
    place_entry::{Blocked, PlaceEntry, Reach, Section, Storage},
};

/// A page that explains why there is nothing to test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StatusText {
    /// The name of its icon.
    pub(crate) icon: &'static str,
    /// The title.
    pub(crate) title: String,
    /// The text, which is no markup.
    pub(crate) description: String,
}

/// The name of the application's own storage, which is in the user's home.
pub(crate) fn home() -> String {
    // Translators: the place where Podokes keeps its own files, on the drive of the home folder.
    gettext("Home")
}

/// The name of the filesystem at `/` when it has no label.
pub(crate) fn system() -> String {
    // Translators: the drive the operating system is on.
    gettext("System")
}

/// The title of a section of the sidebar.
pub(crate) fn section(section: Section) -> String {
    match section {
        Section::ThisComputer => gettext("This Computer"),
        Section::PluggedIn => gettext("Plugged In"),
        Section::OtherStorage => gettext("Other Storage"),
    }
}

/// What stands for the model of a drive: the model itself, or what the storage is.
pub(crate) fn model(storage: &Storage) -> String {
    match storage {
        Storage::Drive(drive) => model_of_drive(drive.model.value().map(String::as_str)),
        Storage::Zfs => gettext("ZFS pool"),
        Storage::Network => gettext("Network share"),
        Storage::Image => gettext("Disk image"),
        Storage::Several => gettext("Several drives"),
        Storage::Virtual => gettext("Virtual drive"),
        Storage::Unknown => gettext("Unknown drive"),
    }
}

/// The model a drive says, or what stands for it.
pub(crate) fn model_of_drive(model: Option<&str>) -> String {
    model.map_or_else(|| gettext("Drive without a name"), printable)
}

/// The model of a drive with its size, if it is known.
fn model_and_size(storage: &Storage) -> String {
    let model = model(storage);
    let size = storage.drive().and_then(|drive| drive.size.value());
    match size {
        Some(size) => gettext_f(
            "{model}, {size}",
            &[("model", &model), ("size", &capacity(*size))],
        ),
        None => model,
    }
}

fn blocked(why: Blocked) -> String {
    match why {
        Blocked::Full { .. } => gettext("Full"),
        Blocked::ReadOnly => gettext("Read-only"),
        Blocked::NotOpened => gettext("Not opened"),
        Blocked::NoAccess => gettext("No access"),
        Blocked::Unreadable => gettext("Unknown"),
    }
}

/// The second line of an entry.
pub(crate) fn subtitle(entry: &PlaceEntry) -> String {
    match (entry.blocked, entry.folder) {
        (Some(why), _) => blocked(why),
        (None, Some(Reach::Indirect)) => gettext("Folder, reached indirectly"),
        (None, Some(Reach::Direct) | None) => model(&entry.storage),
    }
}

/// The tooltip of an entry.
pub(crate) fn tooltip(entry: &PlaceEntry) -> String {
    let drive = model_and_size(&entry.storage);
    match (entry.blocked, entry.folder) {
        (Some(why), _) => gettext_f(
            // Translators: why a drive cannot be tested, and its model and size.
            "{reason}: {drive}",
            &[("reason", &blocked(why)), ("drive", &drive)],
        ),
        (None, Some(_)) => folder(&entry.storage),
        (None, None) => drive,
    }
}

/// What stands for the model of a folder that was picked.
pub(crate) fn folder(storage: &Storage) -> String {
    if storage.drive().is_some() {
        gettext_f("Folder on {model}", &[("model", &model(storage))])
    } else {
        gettext("Folder")
    }
}

/// How many results the history has.
pub(crate) fn results(count: usize) -> String {
    ngettext_f(
        "{count} result",
        "{count} results",
        u64::try_from(count).unwrap_or(u64::MAX),
        &[("count", &count.to_string())],
    )
}

/// The page of `entry`, which cannot be tested because of `why`.
pub(crate) fn blocked_page(entry: &PlaceEntry, why: Blocked, is_flatpak: bool) -> StatusText {
    let place = [("place", entry.name.as_str())];
    match why {
        Blocked::Full { free, needed } => StatusText {
            icon: "drive-harddisk-symbolic",
            title: gettext("Not Enough Free Space"),
            description: gettext_f(
                "{place} has {free} free. The quick test needs room for its test file and a little more: free at least {needed} and come back.",
                &[
                    ("place", &entry.name),
                    ("free", &capacity(free)),
                    ("needed", &capacity_at_least(needed)),
                ],
            ),
        },
        Blocked::ReadOnly => StatusText {
            icon: "changes-prevent-symbolic",
            title: gettext("This Drive Is Read-Only"),
            description: gettext_f(
                "{place} is open for reading only, so Podokes can’t write its test file there.",
                &place,
            ),
        },
        Blocked::NotOpened => StatusText {
            icon: "drive-harddisk-symbolic",
            title: gettext("Open This Drive in Files First"),
            description: not_opened(&entry.storage, is_flatpak),
        },
        Blocked::NoAccess => StatusText {
            icon: "action-unavailable-symbolic",
            title: gettext("No Access"),
            description: gettext_f("Podokes isn’t allowed to write to {place}.", &place),
        },
        Blocked::Unreadable => StatusText {
            icon: "action-unavailable-symbolic",
            title: gettext("Unknown Drive"),
            description: gettext_f(
                "Podokes can’t tell what {place} is on, so it can’t test it.",
                &place,
            ),
        },
    }
}

fn not_opened(storage: &Storage, is_flatpak: bool) -> String {
    let mut sentences = vec![gettext(
        "Podokes tests a drive by writing a temporary file into it, so the drive has to be open, and Podokes can’t open drives itself.",
    )];
    if let Some(drive) = storage.drive()
        && let Some(size) = drive.size.value()
    {
        let count = u64::try_from(drive.partitions).unwrap_or(u64::MAX);
        let model = model(storage);
        let size = capacity(*size);
        let named = [
            ("size", size.as_str()),
            ("model", model.as_str()),
            ("count", &count.to_string()),
        ];
        sentences.push(match (count, drive.from_windows) {
            (0, _) => gettext_f(
                "This {size} drive ({model}) has no partitions: open it in Files, then come back.",
                &named,
            ),
            (_, true) => ngettext_f(
                "This {size} drive ({model}) has {count} partition from Windows: open it in Files, then come back.",
                "This {size} drive ({model}) has {count} partitions from Windows: open one of them in Files, then come back.",
                count,
                &named,
            ),
            (_, false) => ngettext_f(
                "This {size} drive ({model}) has {count} partition: open it in Files, then come back.",
                "This {size} drive ({model}) has {count} partitions: open one of them in Files, then come back.",
                count,
                &named,
            ),
        });
    }
    if is_flatpak {
        // The sandbox shows only what is mounted below three folders.
        sentences.push(gettext(
            "If it is open already, Podokes can’t see where: use “Another Folder…”.",
        ));
    }
    sentences.join(" ")
}

/// The page shown when no place can be tested.
pub(crate) fn none_testable() -> StatusText {
    StatusText {
        icon: "drive-harddisk-symbolic",
        title: gettext("No Drive Can Be Tested"),
        description: gettext(
            "Podokes measures a drive by writing a temporary file into it and reading it back. None of the drives here can take one now; each says why on the left.",
        ),
    }
}

/// The page shown when the selected drive was unplugged.
pub(crate) fn unplugged(place: &str, model: &str) -> StatusText {
    StatusText {
        icon: "drive-removable-media-symbolic",
        title: gettext("The Drive Was Unplugged"),
        description: gettext_f(
            "{place} ({model}) is no longer connected. Plug it in again to test it; its earlier results are kept in History.",
            &[("place", place), ("model", model)],
        ),
    }
}

/// The toast of a drive that was plugged in.
pub(crate) fn connected(place: &str, model: &str) -> String {
    gettext_f(
        "{place} ({model}) was connected",
        &[("place", place), ("model", model)],
    )
}

/// The toast of a test file that was removed.
pub(crate) fn removed(bytes: u64, place: &str) -> String {
    gettext_f(
        "Removed a {size} test file that an interrupted test left on {place}",
        &[("size", &super::format::file_size(bytes)), ("place", place)],
    )
}
