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

use bench::{record::ChangeError, test::Kind};
use gettextrs::gettext;

use super::place::day;
use crate::{
    history::MarksTrouble,
    history_worker::is_busy,
    i18n::{gettext_f, ngettext_f},
};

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
            "Every test is kept here with everything it measured, so you can look it up later, add a note, compare it or share it.",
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

/// How many results the search and the filter have left.
pub(crate) fn found(shown: usize, count: usize) -> String {
    ngettext_f(
        "{shown} of {count} result",
        "{shown} of {count} results",
        plural(count),
        &[("shown", &shown.to_string()), ("count", &count.to_string())],
    )
}

/// The choice of the filter that leaves nothing out.
pub(crate) fn all_drives() -> String {
    gettext("All Drives")
}

pub(crate) fn kind_in_sentence(kind: Kind) -> String {
    match kind {
        // Translators: the kind of a test, inside of a sentence.
        Kind::Quick(_) => gettext("quick test"),
        // Translators: the kind of a test, inside of a sentence.
        Kind::BlockSizes => gettext("block sizes"),
        // Translators: the kind of a test, inside of a sentence.
        Kind::SustainedWrite(_) => gettext("sustained write"),
    }
}

/// A baseline among those of its drive, with its place where the drive has more than one.
pub(crate) fn baseline(kind: Kind, started_ms: u64, place: Option<&str>) -> String {
    let kind = kind_in_sentence(kind);
    let day = day(started_ms);
    match place {
        Some(place) => gettext_f(
            // Translators: a test that others are compared with, for example "quick test of 2 Nov 2025 in Home".
            "{kind} of {day} in {place}",
            &[("kind", &kind), ("day", &day), ("place", place)],
        ),
        None => gettext_f(
            // Translators: a test that others are compared with, for example "quick test of 2 Nov 2025".
            "{kind} of {day}",
            &[("kind", &kind), ("day", &day)],
        ),
    }
}

/// The baselines of a drive, after the number of its results.
pub(crate) fn baselines(baselines: &[String]) -> String {
    if baselines.is_empty() {
        return gettext("no baseline yet");
    }
    gettext_f(
        "baselines: {baselines}",
        &[("baselines", &baselines.join(", "))],
    )
}

/// The note of a history whose notes and baselines cannot be read.
pub(crate) fn no_marks(trouble: &MarksTrouble) -> (String, String) {
    let why = match trouble {
        MarksTrouble::Damaged => gettext("the file is damaged."),
        MarksTrouble::TooLarge => gettext("the file is too large."),
        MarksTrouble::NotReadable(error) => gettext_f(
            // Translators: the error is what the system says.
            "the file is not readable ({error}).",
            &[("error", error)],
        ),
        MarksTrouble::Newer => gettext("the file is of a newer version of Podokes."),
    };
    (gettext("Notes and baselines cannot be read:"), why)
}

/// The note of a history that was not cleared to its end.
pub(crate) fn not_cleared(why: &str) -> (String, String) {
    (
        gettext("The history could not be cleared completely:"),
        gettext_f(
            // Translators: the error is what the system says.
            "{error}. Nothing else of it can be changed until that is done.",
            &[("error", why)],
        ),
    )
}

/// The title while results are selected.
pub(crate) fn selected(count: usize) -> String {
    if count == 0 {
        return gettext("Select Results");
    }
    ngettext_f(
        "{count} Result Selected",
        "{count} Results Selected",
        plural(count),
        &[("count", &count.to_string())],
    )
}

pub(crate) fn compare_selected() -> String {
    gettext("Compare the selected results")
}

/// Why more curves than `most` are not compared.
pub(crate) fn too_many_to_compare(most: usize) -> String {
    ngettext_f(
        "Up to {count} result of this kind can be compared",
        "Up to {count} results of this kind can be compared",
        u64::try_from(most).unwrap_or(u64::MAX),
        &[("count", &most.to_string())],
    )
}

pub(crate) fn select_to_compare() -> String {
    gettext("Select two or more results of the same kind")
}

pub(crate) fn delete_selected() -> String {
    gettext("Delete the Selected Results")
}

/// Why something that would change the history cannot be done now.
pub(crate) fn not_while_testing() -> String {
    gettext("Not while a test runs")
}

pub(crate) fn not_until_cleared() -> String {
    gettext("Not until the history is cleared completely")
}

pub(crate) fn not_without_marks() -> String {
    gettext("Not while the notes and baselines cannot be read")
}

/// The question about a note that could not be written: its heading, and why.
pub(crate) fn note_not_saved(error: &ChangeError) -> (String, String) {
    let why = if is_busy(error) {
        gettext("A test is running, and nothing is written while it does.")
    } else if matches!(error, ChangeError::NotFound) {
        was_deleted_elsewhere()
    } else {
        gettext_f(
            // Translators: the error is in English.
            "The history could not be changed: {error}.",
            &[("error", &error.to_string())],
        )
    };
    (gettext("The Note Is Not Saved"), why)
}

pub(crate) fn keep_editing() -> String {
    gettext("Keep Editing")
}

pub(crate) fn try_again() -> String {
    gettext("Try Again")
}

pub(crate) fn discard() -> String {
    gettext("Discard")
}

/// The title of the field of the note.
pub(crate) fn note() -> String {
    gettext("Note")
}

/// The same while the dialog waits for it to be written.
pub(crate) fn saving() -> String {
    gettext("Saving…")
}

/// The toast of an open result that was deleted elsewhere.
pub(crate) fn was_deleted() -> String {
    gettext("This result was deleted")
}

fn was_deleted_elsewhere() -> String {
    gettext("This result was deleted.")
}

/// The toast of a deletion.
pub(crate) fn deleted(count: usize) -> String {
    if count == 1 {
        return gettext("Result deleted");
    }
    ngettext_f(
        "{count} result deleted",
        "{count} results deleted",
        plural(count),
        &[("count", &count.to_string())],
    )
}

/// The toast of a deletion that was refused or has failed.
pub(crate) fn not_deleted(count: usize) -> String {
    ngettext_f(
        "The result could not be deleted",
        "The results could not be deleted",
        plural(count),
        &[],
    )
}

/// The toast of any other change that was refused or has failed.
pub(crate) fn not_changed() -> String {
    gettext("The history could not be changed")
}

/// The toast of an undo that has nothing to bring back.
pub(crate) fn was_cleared() -> String {
    gettext("The history was cleared")
}

pub(crate) fn undo() -> String {
    gettext("Undo")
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
