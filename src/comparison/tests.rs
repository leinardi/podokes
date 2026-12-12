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

use std::collections::HashSet;

use bench::{test::SustainedWrite, verify::Unverified};

use super::*;
use crate::{
    demo::seed_desktop,
    history::{History, Past, load},
    paths::Paths,
};

/// What the demo shows.
pub(super) const NOW_MS: u64 = 1_797_769_200_000;

/// The records of the demo with what the history says of them, the oldest first.
pub(super) fn records() -> Vec<(Loaded, Past)> {
    let directory = tempfile::tempdir().expect("a directory");
    let data = directory.path().join("data");
    let paths = Paths {
        state: directory.path().join("state"),
        own_storage: data.clone(),
        data,
    };
    seed_desktop(&paths);
    let history = History::first(&paths, NOW_MS);
    let runs = history.runs().iter().rev();
    runs.map(|past| {
        let loaded = load(&paths, &past.run.id).expect("its record");
        (loaded, past.clone())
    })
    .collect()
}

pub(super) fn compared_of((loaded, past): (Loaded, Past)) -> Compared {
    Compared {
        note: past.note,
        is_baseline: past.is_baseline,
        ..Compared::of(loaded).expect("it has ended")
    }
}

/// The quick tests that `are_it` by their place and their note, the oldest first.
fn compared(are_it: impl Fn(&str, &str) -> bool) -> Vec<Compared> {
    let quick = records().into_iter().filter(|(_, past)| {
        matches!(past.run.test.kind, Kind::Quick(_))
            && are_it(&past.place, past.note.as_deref().unwrap_or_default())
    });
    quick.map(compared_of).collect()
}

fn table(runs: &[Compared], direction: Direction) -> ComparisonTable {
    let choice = Choice {
        reference: None,
        direction,
    };
    let view = ComparisonView::of(runs, &choice, NOW_MS);
    assert_eq!(view.title, "Compare Quick Tests");
    view.table.expect("a table")
}

fn verdicts(table: &ComparisonTable, column: usize) -> Vec<&str> {
    let said = table.rows.iter().map(|row| &row.cells[column].said);
    said.map(|said| said.as_ref().map_or("", |said| said.text.as_str()))
        .collect()
}

/// What a value says of `outcome`, written out: its glyph, its words, its tooltip, and the end of its sentence.
fn expected(
    outcome: Result<Result<Comparison, ValueReason>, RunReason>,
) -> (Glyph, String, Option<String>, String) {
    let comparison = match outcome {
        Ok(Ok(comparison)) => comparison,
        Ok(Err(reason)) => {
            let why = words::value_reason(reason);
            return unlike(why);
        }
        Err(reason) => return unlike(words::run_reason(reason)),
    };
    let percent = format!("{:.0}", comparison.change.abs());
    match comparison.verdict {
        Verdict::Faster => (
            Glyph::Up,
            format!("Faster, +{percent} %"),
            None,
            format!(". Faster than the reference by {percent} percent."),
        ),
        Verdict::Slower => (
            Glyph::Down,
            format!("Slower, −{percent} %"),
            None,
            format!(". Slower than the reference by {percent} percent."),
        ),
        Verdict::NoMeaningfulDifference => (
            Glyph::Equal,
            "No meaningful difference".to_owned(),
            Some(format!(
                "A difference of {percent} %, within the normal variation"
            )),
            ". No meaningful difference from the reference.".to_owned(),
        ),
    }
}

fn unlike(why: String) -> (Glyph, String, Option<String>, String) {
    let sentence = format!(". Not comparable: {why}");
    (
        Glyph::Cross,
        "Not comparable".to_owned(),
        Some(why),
        sentence,
    )
}

/// The parts of a pair's note, written out from the outcomes.
fn expected_note(values: &[ComparedValue]) -> String {
    let count = |glyph: Glyph| {
        let its = values
            .iter()
            .filter(|value| expected(Ok(value.outcome)).0 == glyph);
        its.count()
    };
    let same = count(Glyph::Equal);
    if same == values.len() {
        return format!("no meaningful difference in any of the {same} values.");
    }
    let parts: Vec<String> = [
        (Glyph::Up, "faster"),
        (Glyph::Down, "slower"),
        (Glyph::Equal, "no meaningful difference"),
        (Glyph::Cross, "not comparable"),
    ]
    .into_iter()
    .filter(|(glyph, _)| count(*glyph) > 0)
    .map(|(glyph, what)| format!("{what} in {}", count(glyph)))
    .collect();
    format!("{} of {} values.", parts.join(", "), values.len())
}

#[test]
fn every_seeded_pair_is_told_as_the_one_function_has_it() {
    let runs = compared(|_, _| true);
    assert_eq!(runs.len(), 12);
    let mut kinds = HashSet::new();
    for one in &runs {
        for other in runs.iter().filter(|other| other.run.id != one.run.id) {
            let mut pair = [one.clone(), other.clone()];
            pair.sort_by_key(|compared| compared.run.started_ms);
            let column = usize::from(pair[0].run.id == one.run.id);
            let outcomes = one.run.comparable.compare(&other.run.comparable);
            for direction in [Direction::Reading, Direction::Writing] {
                let choice = Choice {
                    reference: Some(one.run.id.clone()),
                    direction,
                };
                let table = ComparisonView::of(&pair, &choice, NOW_MS).table;
                let table = table.expect("a table");
                assert_eq!(table.reference, 1 - column);
                let notes: Vec<&str> = table.notes.iter().map(|note| &*note.text).collect();
                let note = match &outcomes {
                    Ok(values) => expected_note(values),
                    Err(reason) => format!("not comparable. {}", words::run_reason(*reason)),
                };
                assert_eq!(notes, [note]);
                for (workload, row) in Workload::ALL.into_iter().zip(&table.rows) {
                    let id = ValueId {
                        folder: Folder::Drive,
                        shape: workload.shape(),
                        direction,
                    };
                    let outcome = outcomes.as_ref().map_err(|reason| *reason).map(|values| {
                        let value = values.iter().find(|value| value.id == id);
                        value.expect("a value").outcome
                    });
                    let (glyph, text, tooltip, sentence) = expected(outcome);
                    let cell = &row.cells[column];
                    let said = cell.said.as_ref().expect("a verdict");
                    assert_eq!(
                        (said.glyph, &said.text, &said.tooltip),
                        (glyph, &text, &tooltip)
                    );
                    assert!(cell.sentence.ends_with(&sentence), "{}", cell.sentence);
                    assert_eq!(row.cells[1 - column].said, None);
                    kinds.insert(glyph);
                }
            }
        }
    }
    // The control: the pairs have every outcome.
    assert_eq!(
        kinds,
        HashSet::from([Glyph::Up, Glyph::Down, Glyph::Equal, Glyph::Cross])
    );
}

#[test]
fn the_verdicts_have_their_words_and_their_numbers() {
    let mut runs = compared(|place, _| place == "Passport");
    let shown = table(&runs, Direction::Writing);
    let same = "No meaningful difference";
    assert_eq!(
        verdicts(&shown, 2),
        ["Slower, −20 %", "Slower, −15 %", same, same]
    );
    assert_eq!(
        shown.rows[0].cells[2].sentence,
        "14 Apr 2026 · Front port, large files, many requests at once, writing: 88.8 MB/s. Slower than the reference by 20 percent."
    );
    assert_eq!(
        shown.notes[1].text,
        "slower in 2, no meaningful difference in 6 of 8 values."
    );
    // The other way round.
    runs[0].is_baseline = false;
    runs[2].is_baseline = true;
    let shown = table(&runs, Direction::Writing);
    assert_eq!(verdicts(&shown, 0)[0], "Faster, +25 %");
    assert!(
        shown.rows[0].cells[0]
            .sentence
            .ends_with("writing: 111 MB/s. Faster than the reference by 25 percent.")
    );
}

#[test]
fn a_value_that_cannot_be_compared_says_why() {
    let mut runs = compared(|place, _| place == "Home");
    // The reference lacks something, so the cell of the other one says it.
    for (reason, text) in [
        (ValueReason::NotMeasured, "One of the two was not measured."),
        (
            ValueReason::NotFromDrive,
            "One value is not from the drive.",
        ),
        (
            ValueReason::FewerRepeats(5),
            "One value has fewer than 5 repeats.",
        ),
        (
            ValueReason::OtherWay,
            "The two were not measured in the same way.",
        ),
    ] {
        let id = runs[1].run.results.values[0].id;
        let workload = Workload::ALL
            .into_iter()
            .find(|workload| workload.shape() == id.shape)
            .expect("its workload");
        let outcome = Some(Err(Unlike::Value(reason)));
        let cell = cell(&runs[1].run, "One", (workload, id), false, outcome);
        assert_eq!(cell.lines, [text]);
        assert_eq!(cell.said.expect("a verdict").tooltip.as_deref(), Some(text));
        assert!(
            cell.sentence
                .ends_with(&format!(" MB/s. Not comparable: {text}"))
        );
    }
    // Its own is said once.
    runs[1].run.results.values[0].trust = Trust::NotFromDrive;
    let id = runs[1].run.results.values[0].id;
    let outcome = Some(Err(Unlike::Value(ValueReason::NotFromDrive)));
    let own = cell(
        &runs[1].run,
        "One",
        (Workload::LargeMany, id),
        false,
        outcome,
    );
    assert_eq!(own.lines, ["Not from the drive"]);
    assert_eq!(
        own.sentence,
        "One, large files, many requests at once, reading: 3,292 MB/s, not from the drive. Not comparable: One value is not from the drive."
    );
}

#[test]
fn the_reference_is_a_baseline_and_else_the_oldest() {
    let mut runs = compared(|place, _| place == "Passport");
    assert_eq!(runs.len(), 3);
    let shown = table(&runs, Direction::Writing);
    assert_eq!(shown.reference, 0);
    assert_eq!(
        shown.references,
        [
            "20 Jan 2026 · Old cable (baseline)",
            "23 Feb 2026 · New cable",
            "14 Apr 2026 · Front port",
        ]
    );
    let lines: Vec<&str> = shown.columns.iter().map(|column| &*column.line).collect();
    assert_eq!(lines, ["Old cable", "New cable", "Front port"]);
    assert_eq!(
        shown.notes[0].lead.as_deref(),
        Some("23 Feb 2026 · New cable:")
    );
    runs[0].is_baseline = false;
    assert_eq!(table(&runs, Direction::Writing).reference, 0);
    runs[2].is_baseline = true;
    assert_eq!(table(&runs, Direction::Writing).reference, 2);
    // What the user chooses comes before that.
    let choice = Choice {
        reference: Some(runs[1].run.id.clone()),
        direction: Direction::Writing,
    };
    let view = ComparisonView::of(&runs, &choice, NOW_MS);
    assert_eq!(view.table.expect("a table").reference, 1);
}

#[test]
fn results_are_told_apart_by_their_time_and_their_drive() {
    let mut runs =
        compared(|place, note| place == "Home" || (place == "Passport" && note == "Old cable"));
    runs.truncate(3);
    let shown = table(&runs, Direction::Reading);
    assert!(shown.references[0].ends_with(" · New drive · Samsung SSD 990 PRO 4TB (baseline)"));
    assert!(
        shown.columns[1].line.contains(" · My Passport 0748"),
        "{shown:?}"
    );

    // Those of one drive do not name it, and those of one day have their time.
    let mut runs = compared(|place, _| place == "Home");
    assert!(!table(&runs, Direction::Reading).references[0].contains("Samsung"));
    runs[1].run.started_ms = runs[0].run.started_ms + 3_600_000;
    let shown = table(&runs, Direction::Reading);
    for column in &shown.columns {
        assert!(column.day.starts_with("2 Nov 2025, "), "{}", column.day);
    }
    assert_ne!(shown.references[0], shown.references[1]);

    // Two that would be the same have their places, in the head of the column too.
    runs[1].run.started_ms = runs[0].run.started_ms;
    runs[1].note = runs[0].note.clone();
    let steam = compared(|place, _| place == "Steam").remove(0);
    runs[1].run.place = steam.run.place;
    let shown = table(&runs, Direction::Reading);
    let lines: Vec<&str> = shown.columns.iter().map(|column| &*column.line).collect();
    assert_eq!(lines, ["New drive · Home", "New drive · Steam"]);
    assert!(shown.references[1].ends_with(" · New drive · Steam"));
}

#[test]
fn a_cell_says_what_is_wrong_with_its_own_value_and_with_the_other() {
    let pair = compared(|place, _| place == "Home");
    let shown = table(&pair, Direction::Reading);
    let cells = &shown.rows[0].cells;
    assert_eq!(
        cells[0].sentence,
        "Reference, 2 Nov 2025 · New drive, large files, many requests at once, reading: 3,358 MB/s."
    );
    assert_eq!(
        cells[1].sentence,
        "14 Mar 2026 · After the firmware update, large files, many requests at once, reading: 3,292 MB/s. No meaningful difference from the reference."
    );
    let tooltip = cells[1]
        .said
        .as_ref()
        .and_then(|said| said.tooltip.as_deref());
    assert_eq!(
        tooltip,
        Some("A difference of 2 %, within the normal variation")
    );
    assert!(cells.iter().all(|cell| cell.lines.is_empty()));

    let first = |runs: &[Compared]| table(runs, Direction::Reading).rows[0].cells.clone();
    let mut runs = pair.clone();
    runs[1].run.results.values[0].trust = Trust::NotVerified(Unverified::NoCounters);
    let cells = first(&runs);
    assert_eq!(cells[1].lines, ["Not verified"]);
    assert!(cells[1].sentence.contains("3,292 MB/s, not verified. "));

    // It is struck through, and the values of normal files change the caption alone.
    let mut runs = pair.clone();
    runs[1].run.results.values[0].trust = Trust::NotFromDrive;
    let cells = first(&runs);
    assert!(cells[1].is_struck && !cells[0].is_struck);
    assert_eq!(cells[1].lines, ["Not from the drive"]);
    let mut normal = runs[0].run.results.values[1];
    normal.id.folder = Folder::NormalFiles;
    runs[0].run.results.values.push(normal);
    let shown = table(&runs, Direction::Reading);
    assert!(
        shown
            .caption
            .ends_with("The values of normal files on Btrfs are not compared.")
    );
    assert_eq!(shown.rows.len(), 4);
}

#[test]
fn fewer_than_two_results_are_nothing_to_compare() {
    let runs = compared(|place, _| place == "Home");
    for count in [0, 1] {
        let view = ComparisonView::of(&runs[..count], &Choice::default(), NOW_MS);
        assert_eq!((view.title.as_str(), view.table), ("Compare", None));
    }
    let quick = runs[0].run.test.kind;
    assert!(can_compare(quick, 2) && !can_compare(quick, 1));
    assert!(can_compare(quick, 12));
    // There are looks for four curves.
    let write = Kind::SustainedWrite(SustainedWrite::default());
    for kind in [Kind::BlockSizes, write] {
        assert!(!can_compare(kind, 1) && can_compare(kind, 2));
        assert!(can_compare(kind, 4) && !can_compare(kind, 5));
    }
}
