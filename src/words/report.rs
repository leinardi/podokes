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

//! The sentences of "Save Support Report" (ui.md, "Support report"). The report itself is in English.

use bench::event::Failure;
use gettextrs::gettext;
use machine::capture::CheckError;

use crate::{
    history::{Ending, PastRun},
    i18n::{gettext_f, ngettext_f},
    report::ReportError,
    words::{place::day, run::test},
};

fn number(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// What the report has of so many `places` on so many `drives`.
pub(crate) fn drives(places: usize, drives: usize) -> String {
    let counted = |singular, plural, count: usize| {
        ngettext_f(
            singular,
            plural,
            number(count),
            &[("count", &count.to_string())],
        )
    };
    gettext_f(
        // Translators: "11 places on 10 drives: …"; the two counts are translated by themselves.
        "{places} on {drives}: model, connection, filesystem and free space",
        &[
            (
                "places",
                &counted("{count} place", "{count} places", places),
            ),
            (
                "drives",
                &counted("{count} drive", "{count} drives", drives),
            ),
        ],
    )
}

/// Why a test failed, in the middle of a sentence.
fn failure(failure: &Failure) -> String {
    match failure {
        Failure::Unplugged => gettext("the drive was unplugged"),
        Failure::Full => gettext("the drive became full"),
        Failure::ReadOnly => gettext("the drive became read-only"),
        Failure::ReadError => gettext("the drive reported a read error"),
        Failure::WriteError => gettext("the drive reported a write error"),
        Failure::Closed => gettext("Podokes was closed"),
        Failure::FioMissing
        | Failure::FioFailed(_)
        | Failure::NoEngine
        | Failure::Folder(_)
        | Failure::NoCounters => gettext("the test could not go on"),
    }
}

/// What the report has of the `last` test.
pub(crate) fn last_test(last: Option<&PastRun>) -> String {
    let Some(last) = last else {
        return gettext("No test yet");
    };
    let (kind, day) = (test(last.test.kind), day(last.started_ms));
    match &last.ending {
        Ending::Failed(why) => gettext_f(
            // Translators: "Quick Test of 14 Mar 2026, failed: the drive was unplugged: …".
            "{test} of {day}, failed: {why}: settings, values and how it ended",
            &[("test", &kind), ("day", &day), ("why", &failure(why))],
        ),
        Ending::Finished | Ending::Stopped | Ending::AtLimit => gettext_f(
            // Translators: "Quick Test of 14 Mar 2026: settings, values and how it ended".
            "{test} of {day}: settings, values and how it ended",
            &[("test", &kind), ("day", &day)],
        ),
    }
}

/// What the report has of the last results, which are `count`.
pub(crate) fn last_results(count: usize) -> String {
    if count == 0 {
        return gettext("No results yet");
    }
    ngettext_f(
        "{count} most recent: kind, date, drive, settings and values, without its note",
        "{count} most recent: kind, date, drive, settings and values, without notes",
        number(count),
        &[("count", &count.to_string())],
    )
}

/// What the report leaves out.
pub(crate) fn left_out() -> String {
    gettext(
        "Left out: serial numbers, the computer’s name, your user name, folder paths and your notes.",
    )
}

/// The title of the file chooser.
pub(crate) fn title() -> String {
    gettext("Save Support Report")
}

/// The toast when there is no report because of `error`.
pub(crate) fn refused(error: &ReportError) -> String {
    match error {
        ReportError::Recording(CheckError::Findings(_)) | ReportError::PrivateValue(_) => {
            still_private()
        }
        ReportError::NamesUnknown => names_unknown(),
        ReportError::Recording(
            CheckError::Changed | CheckError::NotWritten | CheckError::Replay | CheckError::Json(_),
        )
        | ReportError::TooLarge(_)
        | ReportError::Archive(_) => not_made(),
    }
}

/// The toast when something private was found in a file of the report.
fn still_private() -> String {
    gettext("The report is not saved: it still had something private in it.")
}

/// The toast when it is not known what has to be left out.
fn names_unknown() -> String {
    gettext("The report is not saved: the names that have to be left out could not be read.")
}

/// Below "Show the Report", until its summary is there.
pub(crate) fn reading() -> String {
    gettext("Reading the drives…")
}

/// The toast when the report could not be made for any other reason, which stands below "Show the Report" too.
pub(crate) fn not_made() -> String {
    gettext("The report could not be made")
}

/// What is said beside a test that could not start.
pub(crate) fn helps() -> String {
    gettext("A support report helps the developer find out why.")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only what is private is called so.
    #[test]
    fn a_refusal_says_its_own_reason() {
        for error in [
            ReportError::Recording(CheckError::Findings(Vec::new())),
            ReportError::PrivateValue("log.txt".to_owned()),
        ] {
            assert_eq!(refused(&error), still_private(), "{error}");
        }
        for error in [
            ReportError::Recording(CheckError::Changed),
            ReportError::Recording(CheckError::NotWritten),
            ReportError::Recording(CheckError::Replay),
            ReportError::TooLarge(1),
        ] {
            assert_eq!(refused(&error), not_made(), "{error}");
        }
        assert_eq!(refused(&ReportError::NamesUnknown), names_unknown());
    }

    #[test]
    fn each_count_has_its_own_plural() {
        assert_eq!(
            drives(11, 1),
            "11 places on 1 drive: model, connection, filesystem and free space"
        );
        assert_eq!(
            drives(1, 2),
            "1 place on 2 drives: model, connection, filesystem and free space"
        );
        assert_eq!(last_test(None), "No test yet");
        assert_eq!(last_results(0), "No results yet");
    }
}
