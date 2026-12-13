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

use std::time::Duration;

use bench::test::{
    Amount, Directions, FileSize, FileSizeSetting, Kind, Quick, Rounds, SustainedWrite, Test,
    Workloads,
};
use gtk::{gio, prelude::*};

pub(crate) const FILE_SIZE: &str = "test-file-size";
pub(crate) const REPEATS: &str = "repeats";
pub(crate) const READING_ONLY: &str = "reading-only";
pub(crate) const SUSTAINED_MINUTES: &str = "sustained-minutes";
pub(crate) const SUSTAINED_SHARE: &str = "sustained-share";
/// The style of the image of a result: "window" until one was chosen.
pub(crate) const IMAGE_STYLE: &str = "image-style";
/// The keys of the tests.
pub(crate) const TEST_KEYS: [&str; 5] = [
    FILE_SIZE,
    REPEATS,
    READING_ONLY,
    SUSTAINED_MINUTES,
    SUSTAINED_SHARE,
];

/// The sizes of the test file that can be chosen, in the order of the list, with their names in the
/// settings.
pub(crate) const FILE_SIZES: [(&str, FileSizeSetting); 5] = [
    ("automatic", FileSizeSetting::Automatic),
    ("64-mib", FileSizeSetting::Fixed(FileSize::Mib64)),
    ("256-mib", FileSizeSetting::Fixed(FileSize::Mib256)),
    ("1-gib", FileSizeSetting::Fixed(FileSize::Gib1)),
    ("4-gib", FileSizeSetting::Fixed(FileSize::Gib4)),
];

/// How the tests are run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TestSettings {
    pub(crate) file_size: FileSizeSetting,
    pub(crate) repeats: Rounds,
    pub(crate) directions: Directions,
    /// How long a sustained write writes.
    pub(crate) sustained_minutes: u8,
    /// How much of the drive it writes at most, in percent.
    pub(crate) sustained_share: u8,
}

impl Default for TestSettings {
    fn default() -> Self {
        Self {
            file_size: FileSizeSetting::default(),
            repeats: Rounds::default(),
            directions: Directions::default(),
            sustained_minutes: 2,
            sustained_share: 10,
        }
    }
}

impl TestSettings {
    pub(crate) fn read(settings: &gio::Settings) -> Self {
        let name = settings.string(FILE_SIZE);
        let usual = Self::default();
        let number = |key, usual| u8::try_from(settings.int(key)).unwrap_or(usual);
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
            sustained_minutes: number(SUSTAINED_MINUTES, usual.sustained_minutes),
            sustained_share: number(SUSTAINED_SHARE, usual.sustained_share),
        }
    }

    /// The sustained write.
    pub(crate) fn sustained_write(self) -> SustainedWrite {
        let time = Duration::from_secs(u64::from(self.sustained_minutes) * 60);
        let amount = Amount::ShareOfCapacity(self.sustained_share);
        // The schema has the same bounds.
        SustainedWrite::new(time, amount).unwrap_or_default()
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
