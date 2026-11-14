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

//! The settings of the tests, which the preferences change and the next test takes (ui.md, "Preferences
//! dialog").

use bench::test::{Directions, FileSize, FileSizeSetting, Kind, Quick, Rounds, Test, Workloads};
use gtk::{gio, prelude::*};

pub(crate) const FILE_SIZE: &str = "test-file-size";
pub(crate) const REPEATS: &str = "repeats";
pub(crate) const READING_ONLY: &str = "reading-only";
/// The keys of the tests.
pub(crate) const TEST_KEYS: [&str; 3] = [FILE_SIZE, REPEATS, READING_ONLY];

/// The sizes of the test file that can be chosen, in the order of the list, with their names in the
/// settings.
pub(crate) const FILE_SIZES: [(&str, FileSizeSetting); 5] = [
    ("automatic", FileSizeSetting::Automatic),
    ("64-mib", FileSizeSetting::Fixed(FileSize::Mib64)),
    ("256-mib", FileSizeSetting::Fixed(FileSize::Mib256)),
    ("1-gib", FileSizeSetting::Fixed(FileSize::Gib1)),
    ("4-gib", FileSizeSetting::Fixed(FileSize::Gib4)),
];

/// How a quick test is run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TestSettings {
    pub(crate) file_size: FileSizeSetting,
    pub(crate) repeats: Rounds,
    pub(crate) directions: Directions,
}

impl TestSettings {
    pub(crate) fn read(settings: &gio::Settings) -> Self {
        let name = settings.string(FILE_SIZE);
        Self {
            file_size: FILE_SIZES
                .into_iter()
                .find(|(found, _)| *found == name)
                .map_or_else(FileSizeSetting::default, |(_, size)| size),
            repeats: u8::try_from(settings.int(REPEATS))
                .ok()
                .and_then(Rounds::new)
                .unwrap_or_default(),
            directions: if settings.boolean(READING_ONLY) {
                Directions::ReadingOnly
            } else {
                Directions::ReadingAndWriting
            },
        }
    }

    /// The quick test of `workloads`.
    pub(crate) const fn quick_test(self, workloads: Workloads) -> Test {
        Test {
            kind: Kind::Quick(Quick {
                file_size: self.file_size,
                rounds: self.repeats,
                directions: self.directions,
                workloads,
            }),
            limit: None,
        }
    }
}
