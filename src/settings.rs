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
use gtk::{gio, glib, prelude::*};

pub(crate) const FILE_SIZE: &str = "test-file-size";
pub(crate) const REPEATS: &str = "repeats";
pub(crate) const READING_ONLY: &str = "reading-only";
pub(crate) const SUSTAINED_MINUTES: &str = "sustained-minutes";
pub(crate) const SUSTAINED_SHARE: &str = "sustained-share";
/// The style of the image of a result: "window" until one was chosen.
pub(crate) const IMAGE_STYLE: &str = "image-style";
/// How long the results of the history are kept.
pub(crate) const KEEP_RESULTS: &str = "keep-results";
/// How the result of a quick test is shown.
pub(crate) const QUICK_RESULT_VIEW: &str = "quick-result-view";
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

/// How long the results of the history are kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum KeepResults {
    #[default]
    Forever,
    Year,
    ThreeMonths,
}

impl KeepResults {
    /// The choices, in the order of the list.
    pub(crate) const ALL: [Self; 3] = [Self::Forever, Self::Year, Self::ThreeMonths];

    const fn name(self) -> &'static str {
        match self {
            Self::Forever => "forever",
            Self::Year => "year",
            Self::ThreeMonths => "three-months",
        }
    }

    pub(crate) fn read(settings: &gio::Settings) -> Self {
        let name = settings.string(KEEP_RESULTS);
        let found = Self::ALL.into_iter().find(|keep| keep.name() == name);
        found.unwrap_or_default()
    }

    /// Keeps the results like this from the next start on.
    ///
    /// # Errors
    ///
    /// The settings cannot be written.
    pub(crate) fn write(self, settings: &gio::Settings) -> Result<(), glib::BoolError> {
        choose(settings, KEEP_RESULTS, self.name())
    }

    /// Before when a test must have begun for its result to go, in milliseconds since 1970. None when all are kept.
    pub(crate) const fn older_than(self, now_ms: u64) -> Option<u64> {
        const DAY_MS: u64 = 24 * 60 * 60 * 1_000;
        let days = match self {
            Self::Forever => return None,
            Self::Year => 365,
            Self::ThreeMonths => 91,
        };
        Some(now_ms.saturating_sub(days * DAY_MS))
    }
}

/// The two views of a quick test that is over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum QuickView {
    #[default]
    Details,
    Grid,
}

impl QuickView {
    /// Its name in the settings, and that of its toggle.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Details => "details",
            Self::Grid => "grid",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Self> {
        let all = [Self::Details, Self::Grid];
        all.into_iter().find(|view| view.name() == name)
    }

    pub(crate) fn read(settings: &gio::Settings) -> Self {
        Self::named(&settings.string(QUICK_RESULT_VIEW)).unwrap_or_default()
    }

    /// Shows every quick test like this from now on.
    ///
    /// # Errors
    ///
    /// The settings cannot be written.
    pub(crate) fn write(self, settings: &gio::Settings) -> Result<(), glib::BoolError> {
        choose(settings, QUICK_RESULT_VIEW, self.name())
    }
}

/// Sets `key` to `value`, if it can be written: what is not applied yet is taken without a look at that, and one key that
/// is locked would take the choices beside it with it.
///
/// # Errors
///
/// The key cannot be written.
pub(crate) fn choose(
    settings: &gio::Settings,
    key: &str,
    value: &str,
) -> Result<(), glib::BoolError> {
    if !settings.is_writable(key) {
        return Err(glib::bool_error!("the key {key} is not writable"));
    }
    settings.set_string(key, value)
}

/// Gives the keys of the tests their usual values, but for those that are locked, as in [`choose`].
pub(crate) fn reset_tests(settings: &gio::Settings) {
    for key in TEST_KEYS {
        if settings.is_writable(key) {
            settings.reset(key);
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_result_goes_when_it_is_older_than_the_period() {
        let day = 86_400_000;
        let now = 1_000 * day;
        assert_eq!(KeepResults::Forever.older_than(now), None);
        assert_eq!(KeepResults::Year.older_than(now), Some(635 * day));
        assert_eq!(KeepResults::ThreeMonths.older_than(now), Some(909 * day));
        // A clock that was never set deletes nothing.
        assert_eq!(KeepResults::Year.older_than(day), Some(0));
    }
}
