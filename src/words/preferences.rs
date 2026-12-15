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

//! The sentences of the preferences (ui.md, "Preferences dialog").

use bench::{
    schedule::{DriveCounters, OLDEST_FIO, PlaceFacts, Schedule},
    test::{FileSizeSetting, Workloads},
};
use gettextrs::gettext;

use super::format::{NOTHING, amount, binary_size};
use crate::{
    i18n::{gettext_f, ngettext_f},
    settings::{KeepResults, TestSettings},
};

/// The name of a size of the test file.
pub(crate) fn file_size(size: FileSizeSetting) -> String {
    match size {
        FileSizeSetting::Automatic => gettext("Automatic"),
        FileSizeSetting::Fixed(size) => binary_size(size.bytes()),
    }
}

/// What the choice of a size means.
pub(crate) fn about_file_size(size: FileSizeSetting) -> String {
    match size {
        FileSizeSetting::Automatic => {
            gettext("About 15 seconds of writing on each drive, from 64 MiB to 1 GiB")
        }
        FileSizeSetting::Fixed(_) => {
            gettext("The same size on every drive; results are compared only with the same size")
        }
    }
}

/// What a quick test writes at most, on a drive that is fast and has room.
pub(crate) fn written(settings: TestSettings) -> String {
    let roomy = PlaceFacts {
        file_system: "ext4".to_owned(),
        total_bytes: 1 << 50,
        free_bytes: 1 << 50,
        drive_bytes: None,
        obstacle: None,
        counters: DriveCounters::Unreadable,
    };
    let bytes = Schedule::new(
        settings.quick_test(Workloads::All),
        &roomy,
        Some(OLDEST_FIO),
    )
    .map_or_else(
        |_| NOTHING.to_owned(),
        |schedule| amount(schedule.writes_at_most()),
    );
    gettext_f(
        "Up to {amount} on a fast drive, shown before every start",
        &[("amount", &bytes)],
    )
}

/// The name of a choice of "Keep Results".
pub(crate) fn keep(period: KeepResults) -> String {
    match period {
        KeepResults::Forever => gettext("Forever"),
        KeepResults::Year => gettext("For a year"),
        KeepResults::ThreeMonths => gettext("For 3 months"),
    }
}

pub(crate) fn baselines_stay() -> String {
    gettext("Baselines are kept until you remove them")
}

/// Why no result is deleted for its age though that was chosen, and what helps.
pub(crate) fn not_certain() -> String {
    gettext(
        "Nothing is deleted: Podokes does not know every baseline. Choose the period again to start.",
    )
}

/// How many results the history has.
pub(crate) fn kept(count: usize) -> String {
    ngettext_f(
        "{count} result kept.",
        "{count} results kept.",
        u64::try_from(count).unwrap_or(u64::MAX),
        &[("count", &count.to_string())],
    )
}

/// The question before the history is cleared: its heading, and what goes. `has_marks` is whether the notes and the
/// baselines can be read.
pub(crate) fn clear(has_marks: bool) -> (String, String) {
    let mut body = gettext(
        "Every earlier result is deleted, with its notes and baselines, and what Undo could still bring back. This can’t be undone.",
    );
    if !has_marks {
        body.push(' ');
        body.push_str(&gettext("The file with them is replaced."));
    }
    (gettext("Clear the History?"), body)
}

pub(crate) fn cancel() -> String {
    gettext("Cancel")
}

pub(crate) fn clear_history() -> String {
    gettext("Clear History")
}

/// The toast after that.
pub(crate) fn cleared() -> String {
    gettext("History cleared")
}

#[cfg(test)]
mod tests {
    use bench::test::{Directions, FileSize, Rounds};

    use super::*;

    /// More repeats and larger files write more, and reading only writes less.
    #[test]
    fn what_is_written_follows_the_settings() {
        let usual = TestSettings::default();
        assert_eq!(
            written(usual),
            "Up to 12 GB on a fast drive, shown before every start"
        );
        for other in [
            TestSettings {
                repeats: Rounds::new(9).unwrap(),
                ..usual
            },
            TestSettings {
                directions: Directions::ReadingOnly,
                ..usual
            },
            TestSettings {
                file_size: FileSizeSetting::Fixed(FileSize::Gib4),
                ..usual
            },
        ] {
            assert_ne!(written(other), written(usual), "{other:?}");
        }
    }

    #[test]
    fn a_size_is_named_in_its_own_unit() {
        assert_eq!(file_size(FileSizeSetting::Automatic), "Automatic");
        assert_eq!(
            file_size(FileSizeSetting::Fixed(FileSize::Mib256)),
            "256 MiB"
        );
    }
}
