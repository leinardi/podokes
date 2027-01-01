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
    analysis::{RunReason, Tally, ValueReason},
    state::Direction,
    test::{Kind, Workload},
};
use gettextrs::gettext;

use super::{format::binary_size, history::kind_in_sentence, place::line};
use crate::{
    graph::overlaid::Cut,
    i18n::{gettext_f, ngettext_f},
};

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

/// The same where the day is left out.
pub(crate) fn against_the_baseline() -> String {
    gettext("Compared with the baseline:")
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

/// The title of the dialog that compares tests of `kind`, or nothing.
pub(crate) fn title(kind: Option<Kind>) -> String {
    match kind {
        Some(Kind::Quick(_)) => gettext("Compare Quick Tests"),
        Some(Kind::BlockSizes) => gettext("Compare Block Sizes"),
        Some(Kind::SustainedWrite(_)) => gettext("Compare Sustained Writes"),
        None => gettext("Compare"),
    }
}

/// What the dialog says when fewer than two of its results are left.
pub(crate) fn nothing() -> (String, String) {
    (
        gettext("Nothing to Compare"),
        gettext(
            "A comparison needs two or more results of the same kind of test. One of these was deleted. Select results in History and choose Compare.",
        ),
    )
}

/// The head of the column with the ways of working.
pub(crate) fn workload_column() -> String {
    gettext("Workload")
}

/// The tag of the result that the others are compared with.
pub(crate) fn reference() -> String {
    gettext("Reference")
}

/// The label of a result that is a baseline, in the list of references.
pub(crate) fn with_baseline(label: &str) -> String {
    gettext_f("{label} (baseline)", &[("label", label)])
}

/// What a note on a result begins with.
pub(crate) fn lead(label: &str) -> String {
    // Translators: {label} is the day of a test and its note; what comes of the comparison follows.
    gettext_f("{label}:", &[("label", label)])
}

/// Why one value cannot be compared.
pub(crate) fn value_reason(reason: ValueReason) -> String {
    match reason {
        ValueReason::NotMeasured => gettext("One of the two was not measured."),
        ValueReason::NotFromDrive => gettext("One value is not from the drive."),
        ValueReason::FewerRepeats(count) => ngettext_f(
            "One value has fewer than {count} repeat.",
            "One value has fewer than {count} repeats.",
            u64::from(count),
            &[("count", &count.to_string())],
        ),
        ValueReason::OtherWay => gettext("The two were not measured in the same way."),
    }
}

/// The verdict of a value that is higher by `percent`.
pub(crate) fn faster(percent: &str) -> String {
    gettext_f("Faster, +{percent} %", &[("percent", percent)])
}

/// That of one that is lower by `percent`.
pub(crate) fn slower(percent: &str) -> String {
    gettext_f("Slower, −{percent} %", &[("percent", percent)])
}

pub(crate) fn same() -> String {
    gettext("No meaningful difference")
}

pub(crate) fn unlike() -> String {
    gettext("Not comparable")
}

/// [`unlike`] with why, where it stands for a whole result.
pub(crate) fn unlike_because(reason: &str) -> String {
    // Translators: {reason} is a sentence of its own.
    gettext_f("Not comparable: {reason}", &[("reason", reason)])
}

/// Why [`same`] is said of values that are `percent` apart.
pub(crate) fn within_variation(percent: &str) -> String {
    gettext_f(
        "A difference of {percent} %, within the normal variation",
        &[("percent", percent)],
    )
}

/// What is below the table. `has_normal_files` is whether a result has values of normal files on Btrfs too.
pub(crate) fn caption(has_normal_files: bool) -> String {
    let text = gettext(
        "“Faster” and “Slower” mean a difference above 5 % where the repeats of the two values do not overlap. Smaller differences are the normal variation of a drive. A value is compared only with one measured the same way: same test file size, same number of repeats, all of them finished, and from the drive.",
    );
    if has_normal_files {
        let more = gettext("The values of normal files on Btrfs are not compared.");
        format!("{text} {more}")
    } else {
        text
    }
}

fn workload_in_sentence(workload: Workload) -> String {
    match workload {
        Workload::LargeMany => gettext("large files, many requests at once"),
        Workload::LargeOne => gettext("large files, one request at a time"),
        Workload::SmallMany => gettext("small pieces, many requests at once"),
        Workload::SmallOne => gettext("small pieces, one request at a time"),
    }
}

/// The value of one result as a sentence, for who does not see the table: `value` is what there is to say of it.
pub(crate) fn sentence(
    label: &str,
    workload: Workload,
    direction: Direction,
    value: &str,
) -> String {
    let workload = workload_in_sentence(workload);
    let named = [("label", label), ("workload", &workload), ("value", value)];
    match direction {
        // Translators: {label} is the day of a test and its note, {workload} for example "large files, many requests
        // at once", and {value} for example "512 MB/s".
        Direction::Reading => gettext_f("{label}, {workload}, reading: {value}.", &named),
        // Translators: {label} is the day of a test and its note, {workload} for example "large files, many requests
        // at once", and {value} for example "512 MB/s".
        Direction::Writing => gettext_f("{label}, {workload}, writing: {value}.", &named),
    }
}

/// The label of the reference, in a [`sentence`].
pub(crate) fn reference_named(label: &str) -> String {
    gettext_f("Reference, {label}", &[("label", label)])
}

pub(crate) fn not_measured_in_sentence() -> String {
    gettext("not measured")
}

pub(crate) fn not_from_drive_in_sentence() -> String {
    gettext("not from the drive")
}

pub(crate) fn faster_in_sentence(percent: &str) -> String {
    gettext_f(
        "Faster than the reference by {percent} percent.",
        &[("percent", percent)],
    )
}

pub(crate) fn slower_in_sentence(percent: &str) -> String {
    gettext_f(
        "Slower than the reference by {percent} percent.",
        &[("percent", percent)],
    )
}

pub(crate) fn same_in_sentence() -> String {
    gettext("No meaningful difference from the reference.")
}

/// What stands above the curves of `count` runs.
pub(crate) fn overlaid(count: usize) -> String {
    ngettext_f(
        "{count} run, overlaid. Curves are compared by eye: Podokes doesn’t call one faster.",
        "{count} runs, overlaid. Curves are compared by eye: Podokes doesn’t call one faster.",
        plural(count),
        &[("count", &count.to_string())],
    )
}

/// What a line on a run says of its mean speed. `is_verified` is whether the counters of the drive show it.
pub(crate) fn average(speed: &str, is_verified: bool) -> String {
    let named = [("speed", speed)];
    if is_verified {
        gettext_f("Average {speed} MB/s.", &named)
    } else {
        gettext_f("Average {speed} MB/s, not verified.", &named)
    }
}

/// That part of the record of a run cannot be read any more, in the line on it.
pub(crate) fn is_damaged() -> String {
    gettext("This result is damaged.")
}

/// Why a run is not among the curves, after its label.
pub(crate) fn not_drawn(reason: RunReason) -> String {
    gettext_f(
        // Translators: it follows a colon. The reason is a sentence of its own.
        "not drawn. {reason}",
        &[("reason", &run_reason(reason))],
    )
}

/// Why the curve of a run ends before the run did, after its label.
pub(crate) fn curve_ends(cut: Cut) -> String {
    match cut {
        Cut::GoesOn => gettext(
            "the counters could not be read for a while, so where its curve goes on is not known.",
        ),
        Cut::AtTheEnd => {
            gettext("the counters could not be read at its end, so its curve ends before it.")
        }
    }
}

/// How a run ended whose result does not say it, in the line on it.
pub(crate) fn was_stopped() -> String {
    gettext("The run was stopped.")
}

pub(crate) fn ended_at_its_limit() -> String {
    gettext("The run ended at its limit.")
}

/// The heads of the first column of the list below the curves.
pub(crate) fn block_size_column() -> String {
    gettext("Block size")
}

/// The amounts of the curves are what the drive counted, for every program (ui.md, rule 42).
pub(crate) fn written_column() -> String {
    gettext("The drive wrote")
}

/// What is below the list of block sizes, whose values are medians of `repeats`. `has_dash` is whether one is missing.
pub(crate) fn caption_of_block_sizes(
    repeats: usize,
    direction: Direction,
    has_dash: bool,
) -> String {
    let named = [("count", &*repeats.to_string())];
    let text = match direction {
        Direction::Reading => ngettext_f(
            "Each line is the median of {count} repeat at each block size, reading. The table has the exact values.",
            "Each line is the median of {count} repeats at each block size, reading. The table has the exact values.",
            plural(repeats),
            &named,
        ),
        Direction::Writing => ngettext_f(
            "Each line is the median of {count} repeat at each block size, writing. The table has the exact values.",
            "Each line is the median of {count} repeats at each block size, writing. The table has the exact values.",
            plural(repeats),
            &named,
        ),
    };
    if has_dash {
        let dash = gettext(
            "A dash means that the size was not measured, or that its value is not from the drive.",
        );
        format!("{text} {dash}")
    } else {
        text
    }
}

/// What is below the list of sustained writes, which has a row for each `step` that was written.
pub(crate) fn caption_of_writes(step: &str) -> String {
    gettext_f(
        "Drawn and listed against what the drive wrote, so that a cache that fills up shows at the same place for every run. Each value is the median speed over the last {step}; a dash means that run had already ended, or that its course is not known there.",
        &[("step", step)],
    )
}

/// A value of the list as a sentence, for who does not see it.
pub(crate) fn listed_sentence(label: &str, row: &str, value: &str) -> String {
    gettext_f(
        // Translators: {label} is the day of a test and its note, {row} a block size or an amount, and {value} for
        // example "512 MB/s".
        "{label}, {row}: {value}.",
        &[("label", label), ("row", row), ("value", value)],
    )
}

/// The label of a result among several: its `parts` in their order.
pub(crate) fn label(parts: &[String]) -> String {
    line(parts)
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
