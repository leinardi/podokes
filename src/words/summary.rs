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

//! The end of a run as text, for a terminal: how it ended, its values, what is to be said of them and
//! what it wrote.

use bench::{
    analysis::Summary,
    event::{End, How, Leftover},
    limit::Kept,
    runner::Finished,
    schedule::Folder,
    state::{Direction, FullSpeeds, Results, RunState, ValueId, ValueResult},
    test::{Kind, Shape, Test},
    verify::Trust,
};
use gettextrs::gettext;
use machine::drives::Behind;

use super::{
    format::{self, NOTHING},
    run as words, sustained,
};
use crate::{
    i18n::{gettext_f, ngettext_f},
    write_result::{WriteFacts, remarks as remarks_on_write},
};

/// The widths of the columns of a table: what was measured, and each direction.
const COLUMNS: [usize; 2] = [30, 22];

/// Everything that is said once `finished` is over.
pub(crate) fn lines(finished: &Finished, is_flatpak: bool) -> Vec<String> {
    let test = finished.info.test;
    let results = finished.state.results();
    let Some(end) = &finished.state.end else {
        return Vec::new();
    };
    let mut lines = vec![String::new(), words::title(test.kind, &end.how)];
    if let How::Failed(failure) = &end.how {
        lines.push(words::failure(failure, is_flatpak));
    }
    lines.extend(measured(test, &finished.state, &results, end));
    lines.extend(remarks(
        test.kind,
        &finished.info.place.behind,
        &results.values,
    ));
    lines.push(String::new());
    lines.extend(accounts(test, end));
    if finished.state.leftover == Some(Leftover::Folder) {
        lines.push(gettext(
            "The temporary folder could not be removed. Podokes removes it at its next start, or when the drive is back.",
        ));
    }
    match &finished.record {
        Some(_) => lines.push(gettext_f(
            "Recorded as {id}.",
            &[("id", finished.info.id.as_str())],
        )),
        None if finished.state.has_values() => {
            lines.push(gettext("The results could not be recorded."));
        }
        None => {}
    }
    lines
}

/// The values: a table, or the sentence and the mean of a sustained write.
fn measured(test: Test, state: &RunState, results: &Results, end: &End) -> Vec<String> {
    let mut lines = Vec::new();
    match test.kind {
        Kind::Quick(_) | Kind::BlockSizes => lines.extend(table(test.kind, &results.values)),
        Kind::SustainedWrite(_) => {
            if let Some(write) = &results.sustained {
                let finding = results.finding(&end.how, false);
                lines.extend(
                    finding.map(|finding| sustained::sentence(finding, &WriteFacts::of(state))),
                );
                lines.extend(
                    remarks_on_write(state, finding)
                        .into_iter()
                        .map(|note| note.text),
                );
                if write.swings() {
                    lines.push(gettext("The speed went up and down during the test."));
                }
            }
            if let Some(value) = results.values.first() {
                lines.push(gettext_f(
                    "Average {speed} MB/s.",
                    &[("speed", &format::speed(value.summary.median))],
                ));
            }
        }
    }
    if test.kind == Kind::BlockSizes {
        lines.extend(results.full_speeds(&end.how, false).map(full_speeds));
    }
    lines
}

fn table(kind: Kind, values: &[ValueResult]) -> Vec<String> {
    let Some(most) = values.iter().map(|value| value.summary.repeats).max() else {
        return Vec::new();
    };
    let mut lines = vec![
        String::new(),
        ngettext_f(
            "MB/s, of {count} measurement",
            "Median of {count} measurements in MB/s (range)",
            u64::try_from(most).unwrap_or(u64::MAX),
            &[("count", &most.to_string())],
        ),
        row("", &gettext("Reading"), &gettext("Writing")),
    ];
    let mut shapes: Vec<Shape> = Vec::new();
    for value in values {
        if !shapes.contains(&value.id.shape) {
            shapes.push(value.id.shape);
        }
    }
    for shape in shapes {
        let of = |folder, direction| {
            let id = ValueId {
                folder,
                shape,
                direction,
            };
            values.iter().find(|value| value.id == id)
        };
        let reading = of(Folder::Drive, Direction::Reading);
        let writing = of(Folder::Drive, Direction::Writing);
        if let Some(value) = reading.or(writing) {
            lines.push(row(
                &words::subject(kind, value.id),
                &cell(reading),
                &cell(writing),
            ));
        }
        if let Some(value) = of(Folder::NormalFiles, Direction::Writing) {
            let name = format!("  {}", gettext("Normal files on Btrfs"));
            lines.push(row(&name, "", &cell(Some(value))));
        }
    }
    lines.extend(fewer(kind, values, most));
    lines
}

/// The values with fewer repeats than the `most` the heading says: a stop in the middle of a round
/// leaves them.
pub(crate) fn fewer(kind: Kind, values: &[ValueResult], most: usize) -> Vec<String> {
    (1..most)
        .rev()
        .filter_map(|count| {
            let names = words::names(kind, values, |value| value.summary.repeats == count)?;
            Some(gettext_f(
                "Only {count} of {most} measurements: {values}.",
                &[
                    ("count", &count.to_string()),
                    ("most", &most.to_string()),
                    ("values", &names),
                ],
            ))
        })
        .collect()
}

/// The median of `value` with its range.
pub(crate) fn cell(value: Option<&ValueResult>) -> String {
    let Some(value) = value else {
        return NOTHING.to_owned();
    };
    let Summary {
        median,
        lowest,
        highest,
        repeats,
    } = value.summary;
    if value.trust == Trust::NotFromDrive {
        return gettext("not from drive");
    }
    let median = format::speed(median);
    if repeats < 2 {
        return median;
    }
    let (lowest, highest) = (format::speed(lowest), format::speed(highest));
    format!("{median} ({lowest}–{highest})")
}

fn row(name: &str, reading: &str, writing: &str) -> String {
    let [names, cells] = COLUMNS;
    format!("{name:<names$}{reading:>cells$}{writing:>cells$}")
}

pub(crate) fn full_speeds(found: FullSpeeds) -> String {
    gettext_f(
        "Full speed from {reading} (reading) and {writing} (writing).",
        &[
            ("reading", &format::binary_size(found.reading.from)),
            ("writing", &format::binary_size(found.writing.from)),
        ],
    )
}

/// Whether the values can be trusted, and what else there is to know of them.
fn remarks(kind: Kind, behind: &Behind, values: &[ValueResult]) -> Vec<String> {
    let mut lines = Vec::new();
    if values.is_empty() {
        return lines;
    }
    lines.push(String::new());
    let named = |is_meant: fn(&ValueResult) -> bool| words::names(kind, values, is_meant);
    let joined = |(lead, text): (String, String)| format!("{lead} {text}");
    if let Some(why) = words::why_not_verified(behind) {
        lines.push(joined(words::not_verified(&why)));
    } else if values.iter().all(|value| value.trust == Trust::Verified) {
        lines.push(gettext("Verified with the drive’s own counters."));
    } else if let Some(names) = named(|value| matches!(value.trust, Trust::NotVerified(_))) {
        lines.push(words::without_counters(&names));
    }
    if let Some(names) = named(|value| value.trust == Trust::NotFromDrive) {
        lines.push(gettext_f(
            "Not from the drive: {values}. The drive’s counters show that most of this data came from memory.",
            &[("values", &names)],
        ));
    }
    if let Some(names) = named(|value| value.limited_by_processor) {
        lines.push(joined(words::limited_by_processor(&names)));
    }
    if let Some(names) = named(|value| value.varied_a_lot) {
        lines.push(gettext_f(
            "Varied a lot: {values}. The repeats were far apart, which is normal for some drives.",
            &[("values", &names)],
        ));
    }
    if let Some(names) = named(|value| value.other_activity) {
        lines.push(joined(words::other_activity(&names)));
    }
    lines
}

/// What the run wrote, and whether its limit was kept.
pub(crate) fn written(test: Test, end: &End) -> Vec<String> {
    let written = format::amount(end.written.bytes);
    let time = format::duration(end.after);
    let named = [("amount", written.as_str()), ("time", time.as_str())];
    let mut lines = vec![if end.written.is_incomplete {
        gettext_f(
            "Written: at least {amount} in {time}. Not every job said how much it wrote.",
            &named,
        )
    } else {
        gettext_f("Written: {amount} in {time}.", &named)
    }];
    if let Some((limit, kept)) = test.limit.zip(end.limit) {
        let limits = format!(
            "{}, {}",
            format::amount(limit.bytes()),
            format::duration(limit.time())
        );
        let limits = [("limit", limits.as_str())];
        lines.push(match kept.bytes {
            Kept::Yes => gettext_f("That is within the limit ({limit}).", &limits),
            Kept::No => gettext_f("That is more than the limit ({limit}).", &limits),
            Kept::Inconclusive => gettext_f(
                "Whether that is within the limit ({limit}) cannot be told.",
                &limits,
            ),
        });
        if let Some(late) = kept.late {
            lines.push(gettext_f(
                "The last work ended {seconds} s after the time of the limit, at which Podokes asked it to stop.",
                &[("seconds", &format!("{:.2}", late.as_secs_f64()))],
            ));
        }
    }
    lines
}

/// What was written, by the run and by the drive's count.
fn accounts(test: Test, end: &End) -> Vec<String> {
    let mut lines = written(test, end);
    if let Some(counted) = end.on_drive {
        lines.push(gettext_f(
            "The drive counted {written} written and {read} read meanwhile, for all programs.",
            &[
                ("written", &format::amount(counted.written_bytes)),
                ("read", &format::amount(counted.read_bytes)),
            ],
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use bench::{
        event::{LimitKept, Written},
        limit::RunLimit,
        test::{MIB, Quick},
        verify::Unverified,
    };
    use machine::drives::NotOneDrive;

    use super::*;

    fn result(shape: Shape, direction: Direction, speeds: &[u64]) -> ValueResult {
        ValueResult {
            id: ValueId {
                folder: Folder::Drive,
                shape,
                direction,
            },
            summary: Summary::of(speeds).unwrap(),
            trust: Trust::Verified,
            varied_a_lot: false,
            other_activity: false,
            limited_by_processor: false,
        }
    }

    #[test]
    fn a_value_with_fewer_repeats_than_the_heading_says_is_named() {
        let kind = Kind::Quick(Quick::default());
        let (many, one) = (Shape::sequential(MIB, 8), Shape::sequential(MIB, 1));
        let full = [500_000_000, 510_000_000, 520_000_000];
        let mut values = vec![
            result(many, Direction::Reading, &full),
            result(one, Direction::Reading, &full[..2]),
            result(many, Direction::Writing, &full[..1]),
        ];
        let lines = table(kind, &values);
        assert_eq!(lines[1], "Median of 3 measurements in MB/s (range)");
        assert_eq!(
            lines[lines.len() - 2..],
            [
                "Only 2 of 3 measurements: Large files, one at a time, reading.",
                "Only 1 of 3 measurements: Large files, many at once, writing.",
            ]
        );
        for value in &mut values {
            value.summary = Summary::of(&full).unwrap();
        }
        let lines = table(kind, &values);
        assert!(!lines.iter().any(|line| line.contains("Only")), "{lines:?}");
    }

    #[test]
    fn the_account_says_whether_the_limit_was_kept() {
        let second = Duration::from_secs(1);
        let test = Test {
            kind: Kind::Quick(Quick::default()),
            limit: RunLimit::new(4096 * MIB, 30 * second),
        };
        let end = |is_incomplete, limit| End {
            how: How::LimitReached,
            after: 30 * second,
            written: Written {
                bytes: 3_600_000_000,
                is_incomplete,
            },
            limit,
            on_drive: None,
        };
        let kept = |bytes, late| Some(LimitKept { bytes, late });
        assert_eq!(
            accounts(test, &end(false, kept(Kept::Yes, None))),
            [
                "Written: 3.6 GB in 30 s.",
                "That is within the limit (4.3 GB, 30 s)."
            ]
        );
        assert_eq!(
            accounts(test, &end(false, kept(Kept::No, None)))[1],
            "That is more than the limit (4.3 GB, 30 s)."
        );
        let late = Some(Duration::from_millis(150));
        assert_eq!(
            accounts(test, &end(true, kept(Kept::Inconclusive, late))),
            [
                "Written: at least 3.6 GB in 30 s. Not every job said how much it wrote.",
                "Whether that is within the limit (4.3 GB, 30 s) cannot be told.",
                "The last work ended 0.15 s after the time of the limit, at which Podokes asked it to stop.",
            ]
        );
    }

    #[test]
    fn a_place_without_one_drive_is_not_verified_and_says_why() {
        let mut value = result(
            Shape::sequential(MIB, 8),
            Direction::Reading,
            &[500_000_000],
        );
        value.trust = Trust::NotVerified(Unverified::NoDrive);
        for (behind, reason) in [
            (NotOneDrive::Network, "its files are on another computer"),
            (NotOneDrive::Loop, "it is in a file that acts as a drive"),
            (NotOneDrive::Zfs, "it is in a ZFS pool"),
            (
                NotOneDrive::Several(vec!["sda".to_owned(), "sdb".to_owned()]),
                "it is on several drives (sda, sdb)",
            ),
            (NotOneDrive::Virtual, "it is not on a real drive"),
        ] {
            let said = remarks(
                Kind::Quick(Quick::default()),
                &Behind::NotOneDrive(behind),
                std::slice::from_ref(&value),
            );
            let [blank, said] = said.as_slice() else {
                panic!("{said:?}");
            };
            assert_eq!(blank, "");
            assert!(
                said.starts_with(&format!("Not verified: {reason}")),
                "{said}"
            );
        }
    }
}
