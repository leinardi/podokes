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

//! What is said of two results against each other, and of baselines (ui.md, "Comparison dialog" and "Baselines").

use bench::{
    analysis::{RunReason, Tally},
    test::Kind,
};
use gettextrs::gettext;

use super::{format::binary_size, history::kind_in_sentence};
use crate::i18n::{gettext_f, ngettext_f};

fn plural(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// Why two results cannot be compared at all.
pub(crate) fn run_reason(reason: RunReason) -> String {
    match reason {
        RunReason::Kinds => gettext("They are different kinds of test."),
        RunReason::Damaged => gettext("One result is damaged."),
        RunReason::Stopped => gettext("One run was stopped."),
        RunReason::Failed => gettext("One run failed."),
        RunReason::AtLimit => gettext("One run ended at its limit."),
        RunReason::FileSizes(reference, other) => gettext_f(
            "Different test file sizes, {reference} and {other}.",
            &[
                ("reference", &binary_size(reference.bytes())),
                ("other", &binary_size(other.bytes())),
            ],
        ),
        RunReason::Repeats => gettext("Different numbers of repeats."),
        RunReason::ReadingOnly => gettext("One run measured reading only."),
        RunReason::OneIndirect => gettext("One run went through a folder reached indirectly."),
        RunReason::OtherIndirect => {
            gettext("The runs went through different folders reached indirectly.")
        }
    }
}

/// That two results cannot be compared, and why, after whose results they are.
pub(crate) fn not_comparable(reason: RunReason) -> String {
    gettext_f(
        // Translators: it follows a colon. The reason is a sentence of its own.
        "not comparable. {reason}",
        &[("reason", &run_reason(reason))],
    )
}

/// How many values are faster and slower, after whose they are.
pub(crate) fn summary(tally: Tally) -> String {
    let all = tally.all();
    if tally.same == all {
        return ngettext_f(
            // Translators: it follows a colon.
            "no meaningful difference in the {count} value.",
            "no meaningful difference in any of the {count} values.",
            plural(all),
            &[("count", &all.to_string())],
        );
    }
    let part = |count: usize, text: &str| {
        (count > 0).then(|| gettext_f(text, &[("count", &count.to_string())]))
    };
    let parts: Vec<String> = [
        // Translators: the number of values that are faster, for example "faster in 3".
        part(tally.faster, &gettext("faster in {count}")),
        // Translators: the number of values that are slower, for example "slower in 3".
        part(tally.slower, &gettext("slower in {count}")),
        part(tally.same, &gettext("no meaningful difference in {count}")),
        part(tally.not_comparable, &gettext("not comparable in {count}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    ngettext_f(
        // Translators: {parts} is for example "faster in 1, no meaningful difference in 7".
        "{parts} of {count} value.",
        "{parts} of {count} values.",
        plural(all),
        &[("parts", &parts.join(", ")), ("count", &all.to_string())],
    )
}

/// The lead of the summary of a result against the baseline of `day`.
pub(crate) fn against_baseline(day: &str) -> String {
    gettext_f("Compared with the baseline of {day}:", &[("day", day)])
}

/// The lead of what the baseline of `day` has shown.
pub(crate) fn baseline_of(day: &str) -> String {
    gettext_f("The baseline of {day}:", &[("day", day)])
}

/// The `result` of a baseline as a sentence.
pub(crate) fn baseline_result(result: &str) -> String {
    // Translators: {result} is what a test has found, for example "Full speed from 1 MiB reading, 1 MiB writing".
    gettext_f("{result}.", &[("result", result)])
}

/// The note of a result that could be the first baseline of its place.
pub(crate) fn no_baseline(kind: Kind) -> (String, String) {
    let what_for = match kind {
        Kind::Quick(_) => gettext(
            "mark a result as the baseline, and later quick tests here show how they differ from it.",
        ),
        Kind::BlockSizes | Kind::SustainedWrite(_) => gettext(
            "mark a result as the baseline, and later tests of this kind here show its result beside theirs.",
        ),
    };
    (gettext("No baseline for this place yet:"), what_for)
}

/// The note of a test that has no record.
pub(crate) fn not_saved() -> (String, String) {
    (
        gettext("This result was not saved:"),
        gettext("it is not in the history, and cannot be a baseline."),
    )
}

/// The toast of a new baseline.
pub(crate) fn marked(kind: Kind, place: &str) -> String {
    gettext_f(
        // Translators: {kind} is the kind of a test inside of a sentence, for example "quick test".
        "Marked as the {kind} baseline of {place}",
        &[("kind", &kind_in_sentence(kind)), ("place", place)],
    )
}

/// The toast of a baseline that is none any more.
pub(crate) fn unmarked() -> String {
    gettext("Baseline removed")
}

#[cfg(test)]
mod tests {
    use bench::test::FileSize;

    use super::*;

    #[test]
    fn a_summary_counts_what_there_is() {
        let tally = |faster, slower, same, not_comparable| Tally {
            faster,
            slower,
            same,
            not_comparable,
        };
        for (tally, text) in [
            (
                tally(0, 0, 8, 0),
                "no meaningful difference in any of the 8 values.",
            ),
            (
                tally(1, 1, 6, 0),
                "faster in 1, slower in 1, no meaningful difference in 6 of 8 values.",
            ),
            (tally(0, 0, 0, 8), "not comparable in 8 of 8 values."),
            (
                tally(3, 0, 0, 1),
                "faster in 3, not comparable in 1 of 4 values.",
            ),
        ] {
            assert_eq!(summary(tally), text);
        }
        assert_eq!(
            not_comparable(RunReason::FileSizes(FileSize::Mib256, FileSize::Gib1)),
            "not comparable. Different test file sizes, 256 MiB and 1 GiB."
        );
    }
}
