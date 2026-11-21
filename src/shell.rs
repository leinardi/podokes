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

//! What the window shows, without GTK: the places as they come and go, which one is selected, and what is
//! told of a drive that was plugged in (ui.md, "Plugging and unplugging drives").

use std::{collections::BTreeSet, path::PathBuf};

use crate::{
    place_entry::{DriveKey, PlaceEntry, PlaceKey, Section, Target},
    words::places as words,
};

/// What a reading of the machine gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    /// The places, section by section.
    pub(crate) entries: Vec<PlaceEntry>,
    /// Every drive that is plugged in, with a place or without.
    pub(crate) drives: BTreeSet<DriveKey>,
    /// The test files that were removed because an interrupted test had left them.
    pub(crate) removed: Vec<Removed>,
    /// Whether the application runs in the Flatpak, which sees only the drives below some folders.
    pub(crate) is_flatpak: bool,
    /// Whether a drive that is plugged in now would appear only after a restart of the application.
    pub(crate) needs_restart: bool,
    /// A folder below which the desktop mounts drives, for the file manager.
    pub(crate) mounts: Option<PathBuf>,
    /// What became of a folder that the user picked, told once.
    pub(crate) pick: Option<Pick>,
}

/// The answer to a pick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// The folder is the entry of the folder now.
    Read,
    /// It cannot be read, and an earlier one is kept.
    Unreadable,
}

/// A test file that an interrupted test had left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Removed {
    /// Its size.
    pub(crate) bytes: u64,
    /// The name of its place.
    pub(crate) place: String,
}

/// What the content pane shows.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Content {
    /// Nothing yet: the drives are being read.
    #[default]
    Loading,
    /// The page of a place.
    Place(PlaceKey),
    /// The place that was selected is gone.
    Unplugged(Gone),
    /// No place can be tested.
    NoneTestable,
    /// The test that runs, or that has ended and is still shown.
    Test,
    /// The history.
    History,
}

/// A place that is gone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Gone {
    key: PlaceKey,
    /// Its name.
    pub(crate) name: String,
    /// The model of its drive.
    pub(crate) model: String,
}

/// What keeps the window from showing another page by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Busy {
    /// A test runs, or its worker has not returned yet.
    pub(crate) test: bool,
    /// A dialog is open.
    pub(crate) dialog: bool,
}

impl Busy {
    const fn is_busy(self) -> bool {
        self.test || self.dialog
    }
}

/// Something that happened and is told in a toast.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Notice {
    /// A drive was plugged in.
    Connected {
        /// The name of its first place.
        name: String,
        /// The model.
        model: String,
        /// The place to offer, when it was not selected.
        show: Option<PlaceKey>,
    },
    /// A test file was removed.
    Removed(Removed),
    /// The folder that was picked cannot be read.
    FolderUnreadable,
}

/// The state of the window.
#[derive(Debug, Default)]
pub(crate) struct Shell {
    seen: Seen,
    content: Content,
    /// The place that was shown last, to come back to from the history.
    last: Option<PlaceKey>,
    /// The drives that were plugged in since the start and of which no place was seen yet.
    plugged_in: BTreeSet<DriveKey>,
    /// The place of the test that runs, or that has ended and is still shown, as it was at the start.
    tested: Option<PlaceEntry>,
}

impl Shell {
    /// What the content pane shows.
    pub(crate) const fn content(&self) -> &Content {
        &self.content
    }

    /// What was read last.
    pub(crate) const fn seen(&self) -> &Seen {
        &self.seen
    }

    /// The entry of `key`.
    pub(crate) fn entry(&self, key: &PlaceKey) -> Option<&PlaceEntry> {
        self.seen.entries.iter().find(|entry| entry.key == *key)
    }

    /// The entries of `section`.
    pub(crate) fn section(&self, section: Section) -> impl Iterator<Item = &PlaceEntry> {
        self.seen
            .entries
            .iter()
            .filter(move |entry| entry.section == section)
    }

    /// Whether there is one place only, so that nothing can be chosen (ui.md, rule 10).
    pub(crate) fn has_one_place(&self) -> bool {
        matches!(self.seen.entries.as_slice(), [only] if only.folder.is_none())
    }

    /// Forgets everything, as before the first reading.
    pub(crate) fn forget(&mut self) {
        *self = Self::default();
    }

    /// Shows the page of `key`. Gives whether there is such a place.
    pub(crate) fn select(&mut self, key: &PlaceKey) -> bool {
        let is_there = self.entry(key).is_some();
        if is_there {
            self.show_place(key.clone());
        }
        is_there
    }

    /// Shows the history.
    pub(crate) fn show_history(&mut self) {
        if self.content != Content::Loading {
            self.content = Content::History;
        }
    }

    /// Goes back from the history to the place that was shown before it.
    pub(crate) fn leave_history(&mut self) {
        if self.content == Content::History {
            match self.last.clone() {
                Some(key) if self.entry(&key).is_some() => self.show_place(key),
                // Its drive may be gone.
                Some(key) if self.tested.as_ref().is_some_and(|test| test.key == key) => {
                    self.content = Content::Test;
                }
                _ => self.show_start(),
            }
        }
    }

    /// The place of the test that runs, or that has ended and is still shown.
    pub(crate) const fn tested(&self) -> Option<&PlaceEntry> {
        self.tested.as_ref()
    }

    /// Where that place is now, if it is still there: a drive can be gone, and another folder picked.
    pub(crate) fn tested_now(&self) -> Option<&PlaceEntry> {
        let spot = self.tested.as_ref()?.spot();
        self.seen.entries.iter().find(|entry| entry.spot() == spot)
    }

    /// That place, if a test can run there again: with the same files, also when its drive was plugged in again.
    pub(crate) fn tested_again(&self) -> Option<&PlaceEntry> {
        let tested = self.tested.as_ref()?;
        self.tested_now()
            .filter(|entry| entry.can_be_tested() && entry.has_files_of(tested))
    }

    /// The place of `target`, while it is there with the same mount and can be tested.
    pub(crate) fn target_now(&self, target: &Target) -> Option<&PlaceEntry> {
        self.seen
            .entries
            .iter()
            .find(|entry| entry.can_be_tested() && entry.target().as_ref() == Some(target))
    }

    /// A test starts in `entry`: it is shown instead of the page of that place.
    pub(crate) fn start_test(&mut self, entry: PlaceEntry) {
        self.tested = Some(entry);
        self.show_test();
    }

    /// Shows the test, if there is one.
    pub(crate) fn show_test(&mut self) {
        if let Some(test) = &self.tested {
            self.last = Some(test.key.clone());
            self.content = Content::Test;
        }
    }

    /// The test is not to be shown any more: its place is, or what became of it.
    pub(crate) fn end_test(&mut self) {
        let place = self.tested_now().map(|entry| entry.key.clone());
        let Some(test) = self.tested.take() else {
            return;
        };
        if self.content != Content::Test {
            return;
        }
        match place {
            Some(key) => self.show_place(key),
            None => self.show_remains(&test),
        }
    }

    /// Shows the page of the place `key`, or its test.
    fn show_place(&mut self, key: PlaceKey) {
        self.last = Some(key.clone());
        self.content = if self.tested_now().is_some_and(|entry| entry.key == key) {
            Content::Test
        } else {
            Content::Place(key)
        };
    }

    /// Shows the page of the start: the first place of this computer that can be tested, else the first
    /// one anywhere.
    fn show_start(&mut self) {
        // The entries are section by section, so the first one is of this computer if any is.
        let first = self.seen.entries.iter().find(|entry| entry.can_be_tested());
        match first.map(|entry| entry.key.clone()) {
            Some(key) => self.show_place(key),
            None => self.content = Content::NoneTestable,
        }
    }

    /// Takes in what was read, and gives what there is to tell.
    pub(crate) fn update(&mut self, seen: Seen, busy: Busy) -> Vec<Notice> {
        let old = std::mem::replace(&mut self.seen, seen);
        let mut notices: Vec<Notice> = self
            .seen
            .removed
            .iter()
            .cloned()
            .map(Notice::Removed)
            .collect();
        if self.content == Content::Loading {
            self.show_start();
        } else {
            self.plugged_in
                .extend(self.seen.drives.difference(&old.drives).cloned());
            self.plugged_in
                .retain(|drive| self.seen.drives.contains(drive));
            self.follow_selection(&old.entries, busy);
            notices.extend(self.announce(&old.entries, busy));
        }
        match self.seen.pick {
            Some(Pick::Read) => {
                self.select(&PlaceKey::Folder);
            }
            Some(Pick::Unreadable) => notices.push(Notice::FolderUnreadable),
            None => {}
        }
        notices
    }

    /// Keeps the page of the selected place, or shows what became of it.
    fn follow_selection(&mut self, old: &[PlaceEntry], busy: Busy) {
        match &self.content {
            Content::Place(key) if self.entry(key).is_none() => {
                match old.iter().find(|entry| entry.key == *key) {
                    Some(gone) => self.show_remains(gone),
                    None => self.show_start(),
                }
            }
            Content::Unplugged(gone) if !busy.is_busy() && self.entry(&gone.key).is_some() => {
                let key = gone.key.clone();
                // It is back where the user left it, which needs no toast.
                if let Some(drive) = self.entry(&key).and_then(PlaceEntry::drive_key) {
                    self.plugged_in.remove(&drive);
                }
                self.show_place(key);
            }
            Content::NoneTestable => self.show_start(),
            Content::Loading
            | Content::Place(_)
            | Content::Unplugged(_)
            | Content::Test
            | Content::History => {}
        }
    }

    /// Shows what became of `gone`, a place that was there before.
    fn show_remains(&mut self, gone: &PlaceEntry) {
        // The drive may still be there: it was opened, or closed, since.
        let drive = gone.drive_key();
        let is_unplugged = drive
            .as_ref()
            .is_some_and(|drive| !self.seen.drives.contains(drive));
        if gone.key == PlaceKey::Folder && !is_unplugged {
            // The folder was removed or renamed, which is nothing about a drive.
            return self.show_start();
        }
        let same_drive = self
            .seen
            .entries
            .iter()
            .find(|entry| drive.is_some() && entry.drive_key() == drive);
        if let Some(entry) = same_drive {
            let key = entry.key.clone();
            self.show_place(key);
        } else {
            self.content = Content::Unplugged(Gone {
                key: gone.key.clone(),
                name: gone.name.clone(),
                model: words::model(&gone.storage),
            });
        }
    }

    /// The drives that were plugged in and have a place now: selected when a place is shown and nothing
    /// is in the way, else offered.
    fn announce(&mut self, old: &[PlaceEntry], busy: Busy) -> Vec<Notice> {
        let mut notices = Vec::new();
        for entry in &self.seen.entries {
            let is_new = entry.place.is_some() && old.iter().all(|old| old.key != entry.key);
            let is_plugged_in = is_new
                && entry
                    .drive_key()
                    .is_some_and(|drive| self.plugged_in.remove(&drive));
            if !is_plugged_in {
                continue;
            }
            let is_selected = match &self.content {
                Content::Place(_) => !busy.is_busy(),
                Content::Loading
                | Content::Unplugged(_)
                | Content::NoneTestable
                | Content::Test
                | Content::History => false,
            };
            if is_selected {
                self.last = Some(entry.key.clone());
                self.content = Content::Place(entry.key.clone());
            }
            notices.push(Notice::Connected {
                name: entry.name.clone(),
                model: words::model(&entry.storage),
                show: (!is_selected).then(|| entry.key.clone()),
            });
        }
        notices
    }
}

#[cfg(test)]
mod tests;
