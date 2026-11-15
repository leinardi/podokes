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

//! What is shown of the records of real drives.

use std::{collections::BTreeMap, fs, path::Path};

use bench::record::{Loaded, load};

use super::*;
use crate::{results_table::ResultsTable, subject::Subject};

/// The records, each loaded from a folder that has the name of its run, as the history keeps it.
fn records() -> BTreeMap<String, Loaded> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("bench/tests/testdata/records");
    let directory = tempfile::tempdir().expect("a directory");
    let mut records = BTreeMap::new();
    for record in fs::read_dir(source).expect("the records") {
        let record = record.expect("a record");
        let text = fs::read(record.path().join("run.json")).expect("its description");
        let info: serde_json::Value = serde_json::from_slice(&text).expect("a description");
        let copy = directory.path().join(info["id"].as_str().expect("an ID"));
        fs::create_dir(&copy).expect("a folder");
        for file in fs::read_dir(record.path()).expect("its files") {
            let file = file.expect("a file");
            fs::copy(file.path(), copy.join(file.file_name())).expect("a copy");
        }
        let name = record.file_name().into_string().expect("a name");
        records.insert(name, load(&copy).expect("a whole record"));
    }
    records
}

/// What is shown of `loaded` an hour after it started.
fn shown(loaded: &Loaded) -> (Answer, Option<ResultsTable>) {
    let subject = Subject::of_record(&loaded.info);
    let measured = Measured {
        subject: &subject,
        test: loaded.info.test,
        state: &loaded.state,
        is_running: false,
    };
    let moment = Moment {
        started_ms: loaded.info.started_unix_ms,
        now_ms: loaded.info.started_unix_ms + 3_600_000,
        is_flatpak: true,
    };
    let end = loaded.state.end.as_ref().expect("its end");
    (
        Answer::of(measured, end, moment),
        ResultsTable::of(measured),
    )
}

#[test]
fn every_record_is_shown_with_all_its_values() {
    let records = records();
    assert_eq!(records.len(), 19);
    for (name, loaded) in &records {
        let (answer, table) = shown(loaded);
        let values = &loaded.results.values;
        let speeds: Vec<String> = values
            .iter()
            .map(|value| speed(value.summary.median))
            .collect();
        let is_sustained = matches!(loaded.info.test.kind, Kind::SustainedWrite(_));
        assert_eq!(table.is_none(), is_sustained, "{name}");
        let mut in_table: Vec<String> = Vec::new();
        for row in table.iter().flat_map(|table| &table.rows) {
            for cell in [&row.reading, &row.writing] {
                in_table.extend(cell.speed.clone());
                assert_eq!(cell.speed.is_none(), cell.line == "Not measured", "{name}");
                assert!(!cell.is_now, "{name}");
            }
        }
        let mut expected = if is_sustained {
            Vec::new()
        } else {
            speeds.clone()
        };
        expected.sort();
        in_table.sort();
        assert_eq!(in_table, expected, "{name}");
        // The large figures are values too, and the line of trust speaks of every one.
        for figure in &answer.figures {
            assert!(speeds.contains(&figure.speed), "{name}");
        }
        assert_eq!(
            answer.figures.is_empty(),
            loaded.info.test.kind == Kind::BlockSizes,
            "{name}"
        );
        let all_verified = values.iter().all(|value| value.trust == Trust::Verified);
        assert_eq!(
            answer.notes[0].lead.as_deref() == Some("Verified."),
            all_verified,
            "{name}: {:?}",
            answer.notes[0]
        );
    }
}

#[test]
fn a_record_says_what_there_is_to_say_of_its_drive() {
    let records = records();
    let (answer, table) = shown(&records["stick-unplugged"]);
    assert_eq!(answer.title, "The Drive Was Unplugged");
    assert!(!answer.has_run_again);
    let body = answer.body.expect("a text");
    assert!(body.contains(" disappeared during the test, so it ended."));
    assert!(
        body.ends_with("The values measured before are below."),
        "{body}"
    );
    let missing = table
        .expect("a table")
        .rows
        .iter()
        .flat_map(|row| [row.reading.clone(), row.writing.clone()])
        .filter(|cell| cell.line == "Not measured")
        .count();
    assert_eq!(missing, 3);

    // The size of the test file is said when it is not the usual one, and explained when Podokes chose it.
    let note = |table: Option<ResultsTable>| {
        let notes = table.expect("a table").notes;
        notes
            .into_iter()
            .find_map(|note| note.lead.filter(|lead| lead.starts_with("Test file of ")))
    };
    let (answer, table) = shown(&records["stick-quick-64mib"]);
    assert!(answer.caption.ends_with(" · 64 MiB test file"));
    assert_eq!(note(table), None);
    let (answer, table) = shown(&records["stick-quick"]);
    assert!(!answer.caption.contains("test file"), "it is the usual one");
    assert_eq!(note(table), None);

    let (answer, _) = shown(&records["hdd-sustained"]);
    assert_eq!(answer.title, "Sustained Write Finished");
    assert!(answer.body.is_some_and(|body| body.contains("slowdown")));

    let remarks = |name: &str| -> Vec<String> {
        let (_, table) = shown(&records[name]);
        let notes = table.expect("a table").notes;
        notes.into_iter().filter_map(|note| note.lead).collect()
    };
    assert!(remarks("sata-busy-50mbs").contains(&"Other activity:".to_owned()));
}
