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

use std::{fs, path::Path};

use bench::record::load;

use super::*;
use crate::{answer::EndGlyph, results_table::Cell, test_records::copy_into};

const NOW_MS: u64 = 1_798_000_000_000;

fn view(record: &Path) -> ResultView {
    let loaded = load(record).expect("a record");
    ResultView::of(loaded, NOW_MS, true).expect("it has ended")
}

/// How many repeats the table counts in all, and how many values it has.
fn values(view: &ResultView) -> usize {
    let has_value = |cell: &&Cell| cell.speed.is_some();
    view.table
        .iter()
        .flat_map(|table| &table.rows)
        .map(|row| {
            [&row.reading, &row.writing]
                .iter()
                .filter(|cell| has_value(cell))
                .count()
        })
        .sum()
}

#[test]
fn a_result_has_its_day_its_kind_and_what_it_showed() {
    let directory = tempfile::tempdir().expect("a directory");
    let records = copy_into(directory.path());
    let quick = view(&records["stick-quick"]);
    assert_eq!(quick.title, "Quick Test, 21 Dec 2026");
    assert_eq!(quick.answer.title, "Quick Test Finished");
    assert!(
        quick
            .answer
            .caption
            .starts_with("Quick test · SD_ext4 · Flash Drive · 21 Dec 2026, "),
        "{}",
        quick.answer.caption
    );
    assert_eq!(values(&quick), 8);
    let blocks = view(&records["hdd-blocks"]);
    assert!(
        blocks.title.starts_with("Block Sizes, "),
        "{}",
        blocks.title
    );
    assert!(blocks.table.is_some_and(|table| table.rows.len() > 4));
    let sustained = view(&records["hdd-sustained"]);
    assert!(sustained.table.is_none() && sustained.answer.body.is_some());
}

/// The speeds of the end stand in the note with what is to be doubted of them, whatever is left of the measurements.
#[test]
fn the_end_of_a_damaged_record_does_not_claim_more_than_was_measured() {
    let directory = tempfile::tempdir().expect("a directory");
    let record = &copy_into(directory.path())["sata-quiet"];
    let journal = record.join("journal.jsonl");
    let whole = fs::read_to_string(&journal).expect("its journal");
    let lines: Vec<&str> = whole.split_inclusive('\n').collect();
    let note = |cut: usize| {
        fs::write(&journal, lines[..cut].concat()).expect("a cut");
        let notes = view(record).answer.notes;
        assert_eq!(notes[0].lead.as_deref(), Some("Damaged:"));
        let is_verified = notes.iter().any(|note| note.glyph == Glyph::Check);
        (notes[0].text.clone(), is_verified)
    };
    let half = lines.len() / 2;
    let (text, is_verified) = note(half);
    assert!(is_verified, "what is left is, and so was the rest");
    assert!(!text.contains("These values"), "{text}");

    let result = record.join("result.json");
    let text = fs::read(&result).expect("its end");
    let mut end: serde_json::Value = serde_json::from_slice(&text).expect("an end");
    end["results"]["values"][0]["trust"] = "not_from_drive".into();
    end["results"]["values"][1]["trust"] = serde_json::json!({ "not_verified": "no_counters" });
    fs::write(&result, end.to_string()).expect("another end");
    for cut in [half, 0] {
        let (text, is_verified) = note(cut);
        assert!(!is_verified, "{cut}");
        assert!(
            text.contains("These values did not come from the drive: ")
                && text.contains("These values were not verified: "),
            "{text}"
        );
    }
}

/// The application can end at any moment, and a disk can lose what was written last: whatever is left of a record is
/// shown, and never more than that.
#[test]
fn a_record_cut_at_any_line_opens() {
    let directory = tempfile::tempdir().expect("a directory");
    for (name, record) in copy_into(directory.path()) {
        let journal = record.join("journal.jsonl");
        let whole = fs::read_to_string(&journal).expect("its journal");
        let lines: Vec<&str> = whole.split_inclusive('\n').collect();
        let full = view(&record);
        let cuts = 0..=lines.len();

        // With its end, which was written apart, it says that something is missing.
        let result = fs::read(record.join("result.json")).expect("its end");
        for cut in cuts.clone() {
            fs::write(&journal, lines[..cut].concat()).expect("a cut");
            let shown = view(&record);
            assert_eq!(shown.answer.title, full.answer.title, "{name}, {cut}");
            assert!(values(&shown) <= values(&full), "{name}, {cut}");
            let is_told = shown
                .answer
                .notes
                .iter()
                .any(|note| note.lead.as_deref() == Some("Damaged:"));
            // The course of a sustained write is not told from a part of it.
            let is_same = shown.answer.body == full.answer.body;
            assert!(
                is_same || is_told && (shown.answer.body.is_none() || name == "stick-unplugged"),
                "{name}, {cut}"
            );
            assert!(is_told || shown.table == full.table, "{name}, {cut}");
        }

        // Without it the test died, but for the last line, which is its end.
        fs::remove_file(record.join("result.json")).expect("its end is gone");
        let mut before = 0;
        for cut in cuts {
            // Half a line more is no line.
            let half = lines.get(cut).map_or("", |line| &line[..line.len() / 2]);
            fs::write(&journal, lines[..cut].concat() + half).expect("a cut");
            let shown = view(&record);
            let has_end = cut == lines.len();
            assert_eq!(
                shown.answer.title == "Podokes Was Closed",
                !has_end,
                "{name}, {cut}"
            );
            assert_eq!(
                shown.answer.glyph == EndGlyph::Failed,
                !has_end || name == "stick-unplugged"
            );
            let now = values(&shown);
            assert!(now >= before, "{name}, {cut}");
            before = now;
        }
        assert_eq!(before, values(&full), "{name}");
        fs::write(record.join("result.json"), result).expect("its end is back");
        assert_eq!(view(&record), full, "{name}");
    }
}
