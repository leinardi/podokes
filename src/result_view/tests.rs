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

use bench::{record::load_from, runner::Finished};

use super::*;
use crate::{
    answer::EndGlyph,
    test_records::copy_into,
    words::{format::binary_size, summary::lines},
};

const NOW_MS: u64 = 1_798_000_000_000;

fn view(record: &Path) -> ResultView {
    let loaded = load_from(record).expect("a record");
    ResultView::of(loaded, NOW_MS, true).expect("it has ended")
}

/// How many values its table has.
fn values(view: &ResultView) -> usize {
    let rows = view.table.iter().flat_map(|table| &table.rows);
    let cells = rows.flat_map(|row| [&row.reading, &row.writing]);
    let blocks = view.block_sizes.iter().flat_map(|blocks| &blocks.rows);
    let of_blocks = blocks.flat_map(|row| [&row.reading, &row.writing]);
    cells.filter(|cell| cell.speed.is_some()).count()
        + of_blocks.filter(|cell| cell.has_value).count()
}

/// Whether a full speed is named anywhere: the sentence, the figures, the rings and the bold values come together or
/// not at all.
fn names_full_speeds(view: &ResultView) -> bool {
    let Some(blocks) = &view.block_sizes else {
        // Only a sustained write has one too, which is checked with it.
        assert!(view.answer.sentence.is_none() || view.write.is_some());
        return false;
    };
    let cells = blocks
        .rows
        .iter()
        .flat_map(|row| [&row.reading, &row.writing]);
    let bold = cells.filter(|cell| cell.is_full_speed).count();
    let is_explained = blocks
        .notes
        .iter()
        .any(|note| note.lead.as_deref() == Some("In bold:"));
    let is_named = view.answer.sentence.is_some();
    let count = 2 * usize::from(is_named);
    assert_eq!(
        (view.answer.figures.len(), blocks.graph.rings.len(), bold),
        (count, count, count)
    );
    assert_eq!(is_explained, is_named);
    assert_eq!(view.answer.about_figures.is_some(), is_named);
    is_named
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
    assert_eq!(values(&blocks), 26);
    assert!(blocks.table.is_none() && names_full_speeds(&blocks));
    let sustained = view(&records["hdd-sustained"]);
    assert!(sustained.table.is_none() && sustained.write.is_some());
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
        let answer = view(record).answer;
        let notes = answer.notes;
        assert_eq!(notes[0].lead.as_deref(), Some("Damaged:"));
        // The grid says it in the same words, and confirms nothing beside it.
        if let Some(grid) = answer.grid {
            let in_grid = grid.notes();
            assert_eq!(in_grid[0], notes[0]);
            let confirms = |note: &Note| note.text.contains("counters confirm");
            assert!(!in_grid.iter().any(confirms), "{in_grid:?}");
        }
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
            let is_same = shown.answer.body == full.answer.body;
            assert!(
                is_same || is_told && name == "stick-unplugged",
                "{name}, {cut}"
            );
            assert!(is_told || shown == full, "{name}, {cut}");
            let is_named = names_full_speeds(&shown);
            assert_eq!(
                is_named,
                !is_told && name.ends_with("-blocks"),
                "{name}, {cut}"
            );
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
            assert_eq!(
                names_full_speeds(&shown),
                has_end && name.ends_with("-blocks"),
                "{name}, {cut}"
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

/// Changes the JSON file `path`.
fn change(path: &Path, change: impl Fn(&mut serde_json::Value)) {
    let text = fs::read(path).expect("a file of the record");
    let mut json: serde_json::Value = serde_json::from_slice(&text).expect("JSON");
    change(&mut json);
    fs::write(path, json.to_string()).expect("the changed file");
}

/// The size that is at full speed by the medians of `result.json`, worked out here once more.
fn full_speed_of(end: &serde_json::Value, direction: &str) -> u64 {
    let values = end["results"]["values"].as_array().expect("the values");
    let mut medians: Vec<(u64, u64)> = values
        .iter()
        .filter(|value| value["id"]["direction"] == direction)
        .map(|value| {
            let size = value["id"]["shape"]["block_size"].as_u64();
            let median = value["summary"]["median"].as_u64();
            size.zip(median).expect("a value")
        })
        .collect();
    medians.sort_unstable();
    let highest = medians.iter().map(|(_, median)| *median).max();
    let highest = highest.expect("a value");
    let full = medians
        .iter()
        .find(|(_, median)| *median * 10 >= highest * 9);
    full.expect("the highest is one").0
}

/// What the row of the history says of `record`, which the page of a place has too.
fn row(record: &Path) -> String {
    main_result(&PastRun::of(load_from(record).expect("a record")).expect("it has ended"))
}

#[test]
fn block_sizes_of_real_drives_name_their_full_speeds() {
    let directory = tempfile::tempdir().expect("a directory");
    let records = copy_into(directory.path());
    for name in ["stick-blocks", "hdd-blocks"] {
        let record = &records[name];
        let text = fs::read(record.join("result.json")).expect("its end");
        let end: serde_json::Value = serde_json::from_slice(&text).expect("an end");
        let [reading, writing] =
            ["reading", "writing"].map(|direction| binary_size(full_speed_of(&end, direction)));
        let sentence = if reading == writing {
            format!("Reading and writing reach full speed from {reading} blocks.")
        } else {
            format!("Reading reaches full speed from {reading} blocks, writing from {writing}.")
        };
        let shown = view(record);
        assert_eq!(shown.answer.sentence, Some(sentence), "{name}");
        assert!(names_full_speeds(&shown));
        assert_eq!(
            row(record),
            format!("Full speed from {reading} reading, {writing} writing")
        );
        let blocks = shown.block_sizes.expect("its values");
        for row in &blocks.rows {
            assert_eq!(row.reading.is_full_speed, row.size == reading, "{name}");
            assert_eq!(row.writing.is_full_speed, row.size == writing, "{name}");
        }
    }
}

/// A record whose journal is whole and says something else than its end: all values are there, and none of them says
/// that they cannot be trusted.
#[test]
fn a_damaged_record_with_all_its_values_names_no_full_speed() {
    let directory = tempfile::tempdir().expect("a directory");
    let record = &copy_into(directory.path())["stick-blocks"];
    assert!(names_full_speeds(&view(record)), "the control");
    let whole = row(record);
    change(&record.join("result.json"), |end| {
        let before = full_speed_of(end, "reading");
        // The smallest blocks were the fastest, by its end.
        let value = &mut end["results"]["values"][0];
        assert_eq!(value["id"]["shape"]["block_size"], 4096);
        value["summary"]["median"] = 900_000_000_u64.into();
        value["summary"]["highest"] = 900_000_000_u64.into();
        assert_ne!(full_speed_of(end, "reading"), before);
    });
    let shown = view(record);
    assert_eq!(values(&shown), 26);
    assert!(!names_full_speeds(&shown));
    let note = &shown.answer.notes[0];
    assert_eq!(note.lead.as_deref(), Some("Damaged:"));
    assert!(
        note.text.ends_with("So no full speed is named."),
        "{}",
        note.text
    );
    assert!(whole.starts_with("Full speed from "));
    assert_eq!(row(record), "Full speed not known");

    // One that was stopped would name none with a whole record either, so the damage is not the reason.
    change(&record.join("result.json"), |end| {
        end["end"]["how"] = "stopped".into();
    });
    let journal = record.join("journal.jsonl");
    let text = fs::read_to_string(&journal).expect("its journal");
    let (before, last) = text.trim_end().rsplit_once('\n').expect("some lines");
    let mut last: serde_json::Value = serde_json::from_str(last).expect("its end");
    last["kind"]["ended"]["how"] = "stopped".into();
    fs::write(&journal, format!("{before}\n{last}\n")).expect("the changed journal");
    let shown = view(record);
    assert!(!names_full_speeds(&shown));
    let note = &shown.answer.notes[0];
    assert_eq!(note.lead.as_deref(), Some("Damaged:"));
    assert!(
        note.text.ends_with("what it wrote at its end."),
        "{}",
        note.text
    );
}

/// One finished test with a value from memory names no full speed in the window nor on the command line.
#[test]
fn a_value_from_memory_takes_the_full_speeds_away_everywhere() {
    let directory = tempfile::tempdir().expect("a directory");
    let record = &copy_into(directory.path())["stick-blocks"];
    let command_line = || {
        let loaded = load_from(record).expect("a record");
        assert!(!loaded.is_damaged);
        let finished = Finished {
            info: loaded.info,
            state: loaded.state,
            record: None,
        };
        let lines = lines(&finished, false);
        lines.iter().any(|line| line.contains("Full speed"))
    };
    assert!(command_line() && names_full_speeds(&view(record)));

    change(&record.join("result.json"), |end| {
        end["results"]["values"][0]["trust"] = "not_from_drive".into();
    });
    let journal = record.join("journal.jsonl");
    let text = fs::read_to_string(&journal).expect("its journal");
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let mut event: serde_json::Value = serde_json::from_str(line).expect("a line");
            if let Some(measured) = event.pointer_mut("/kind/measured")
                && measured["job"]["shape"]["block_size"] == 4096
                && measured["job"]["work"]["read"].is_object()
            {
                measured["check"]["trust"] = "not_from_drive".into();
                return event.to_string();
            }
            line.to_owned()
        })
        .collect();
    fs::write(&journal, lines.join("\n") + "\n").expect("the changed journal");
    assert!(!command_line());
    let shown = view(record);
    assert!(!names_full_speeds(&shown));
    assert_eq!(row(record), "Full speed not known");
    let note = &shown.answer.notes[0].text;
    assert!(
        note.ends_with("No full speed is named, because it would rest on it."),
        "{note}"
    );
}
