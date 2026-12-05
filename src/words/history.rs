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

//! What is said of the history and of a test of the past (ui.md, "History view" and "Result dialog").

use gettextrs::gettext;

use crate::i18n::{gettext_f, ngettext_f};

fn plural(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

pub(crate) fn title() -> String {
    gettext("History")
}

/// The page without a result: its title, and what will be there.
pub(crate) fn empty() -> (String, String) {
    (
        gettext("No Results Yet"),
        gettext(
            "Every test is kept here with everything it measured, so you can look it up later.",
        ),
    )
}

pub(crate) fn newest_first(count: usize) -> String {
    ngettext_f(
        "{count} result, newest first",
        "{count} results, newest first",
        plural(count),
        &[("count", &count.to_string())],
    )
}

pub(crate) fn show_all(count: usize) -> String {
    ngettext_f(
        "Show All {count} Result",
        "Show All {count} Results",
        plural(count),
        &[("count", &count.to_string())],
    )
}

pub(crate) fn unreadable() -> String {
    gettext("Results That Cannot Be Read")
}

/// How many records a newer Podokes wrote, and what to do.
pub(crate) fn newer(count: usize) -> (String, String) {
    (
        ngettext_f(
            "{count} result of a newer version",
            "{count} results of a newer version",
            plural(count),
            &[("count", &count.to_string())],
        ),
        gettext("Update Podokes to see them again."),
    )
}

/// How many records are damaged beyond reading, and what becomes of them.
pub(crate) fn damaged(count: usize) -> (String, String) {
    (
        ngettext_f(
            "{count} damaged result",
            "{count} damaged results",
            plural(count),
            &[("count", &count.to_string())],
        ),
        gettext("Podokes leaves their files as they are."),
    )
}

/// The title of the dialog of a test.
pub(crate) fn result_title(test: &str, day: &str) -> String {
    // Translators: the name of a test, and the day it was made.
    gettext_f("{test}, {day}", &[("test", test), ("day", day)])
}

/// What the note of a damaged record says of the result of its test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DamagedResult<'a> {
    /// What it wrote at its end.
    Written(&'a str),
    /// Block sizes that finished: the damage is why no full speed is named.
    NoFullSpeed,
    /// A sustained write that did not fail: the damage is why nothing is said of a slowdown.
    NoSlowdown,
    /// Block sizes that broke off, or a sustained write that failed, which say nothing of it anyway.
    BrokeOff,
}

/// The note of a test whose record is damaged. The names are those of its values that did not come from the drive, and
/// of those that nothing was verified of.
pub(crate) fn damaged_result(
    result: DamagedResult<'_>,
    from_memory: Option<&str>,
    not_verified: Option<&str>,
) -> (String, String) {
    let mut sentences = vec![match result {
        DamagedResult::Written(result) => gettext_f(
            "part of what this test measured cannot be read any more, and is missing here. At its end it had this result: {result}.",
            &[("result", result)],
        ),
        DamagedResult::NoFullSpeed => gettext(
            "part of what this test measured cannot be read any more, or does not agree with what it wrote at its end. So no full speed is named.",
        ),
        DamagedResult::NoSlowdown => gettext(
            "part of what this test measured cannot be read any more, or does not agree with what it wrote at its end. So whether the speed fell is not said.",
        ),
        DamagedResult::BrokeOff => gettext(
            "part of what this test measured cannot be read any more, or does not agree with what it wrote at its end.",
        ),
    }];
    sentences.extend(from_memory.map(|values| {
        gettext_f(
            "These values did not come from the drive: {values}.",
            &[("values", values)],
        )
    }));
    sentences.extend(not_verified.map(|values| {
        gettext_f(
            "These values were not verified: {values}.",
            &[("values", values)],
        )
    }));
    (gettext("Damaged:"), sentences.join(" "))
}

/// The toast of a record that is gone, or damaged since the history was read.
pub(crate) fn cannot_open() -> String {
    gettext("This result can no longer be read")
}
