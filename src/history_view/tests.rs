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

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::*;
use crate::{paths::Paths, test_records::copy_into};

/// An hour after the last of the records.
const NOW_MS: u64 = 1_798_000_000_000;

fn paths(directory: &Path) -> Paths {
    Paths {
        data: directory.join("data"),
        state: directory.join("state"),
        own_storage: directory.join("data"),
    }
}

fn view(paths: &Paths) -> Option<HistoryView> {
    HistoryView::of(&History::read(paths), &[], NOW_MS)
}

/// Changes the description of the record at `record`.
fn describe(record: &Path, change: impl FnOnce(&mut Value)) {
    let file = record.join("run.json");
    let text = fs::read(&file).expect("its description");
    let mut info = serde_json::from_slice(&text).expect("a description");
    change(&mut info);
    fs::write(&file, info.to_string()).expect("it is written");
}

#[test]
fn every_record_is_listed_once_with_what_it_showed() {
    let directory = tempfile::tempdir().expect("a directory");
    let paths = paths(directory.path());
    assert_eq!(view(&paths), None);
    let records = copy_into(&paths.runs());
    let view = view(&paths).expect("a history");
    assert_eq!(view.count, "19 results, newest first");
    assert_eq!(view.unreadable, None);
    let rows: Vec<&PastRow> = view.groups.iter().flat_map(|group| &group.rows).collect();
    let listed: BTreeSet<&str> = rows.iter().map(|row| row.id.as_str()).collect();
    let there: BTreeSet<&str> = records
        .values()
        .filter_map(|copy| copy.file_name()?.to_str())
        .collect();
    assert_eq!((rows.len(), listed), (19, there));
    // Without serial numbers the drives are told by their places.
    let titles: BTreeSet<&str> = view.groups.iter().map(|group| &*group.title).collect();
    assert_eq!(titles.len(), view.groups.len(), "{titles:?}");
    assert!(titles.iter().any(|title| title.ends_with(" · Flash Drive")));
    let failed: Vec<&&PastRow> = rows.iter().filter(|row| !row.tags.is_empty()).collect();
    assert_eq!(failed.len(), 1);
    assert_eq!(failed[0].tags, [Tag::Failed]);
    assert_eq!(failed[0].subtitle, "Drive Was Unplugged");
    for group in &view.groups {
        assert_eq!(group.show_all.is_some(), group.rows.len() > LISTED);
        assert!(
            group
                .rows
                .iter()
                .all(|row| !row.subtitle.contains(" · on "))
        );
    }
}

#[test]
fn records_that_cannot_be_read_are_counted() {
    let directory = tempfile::tempdir().expect("a directory");
    let paths = paths(directory.path());
    let records: Vec<PathBuf> = copy_into(&paths.runs()).into_values().collect();
    describe(&records[0], |info| info["format"] = json!(9));
    describe(&records[1], |info| info["format"] = json!(9));
    fs::write(records[2].join("run.json"), "{").expect("it is damaged");
    // A test that has not described itself is none that is lost.
    fs::remove_file(records[3].join("run.json")).expect("it is gone");
    let shown = view(&paths).expect("a history");
    assert_eq!(shown.count, "15 results, newest first");
    let unreadable = shown.unreadable.expect("what cannot be read");
    let titles: Vec<&str> = unreadable.rows.iter().map(|(title, _)| &**title).collect();
    assert_eq!(titles, ["2 results of a newer version", "1 damaged result"]);

    // They are told also when there is nothing else.
    for record in &records[3..] {
        fs::remove_dir_all(record).expect("it is gone");
    }
    let alone = view(&paths).expect("a history");
    assert!(alone.groups.is_empty() && alone.unreadable.is_some());
}

#[test]
fn drives_of_one_model_are_told_apart() {
    let directory = tempfile::tempdir().expect("a directory");
    let paths = paths(directory.path());
    let records = copy_into(&paths.runs());
    let titles = || -> BTreeSet<String> {
        let groups = view(&paths).expect("a history").groups;
        groups.into_iter().map(|group| group.title).collect()
    };
    // Three tests, on two drives of one model.
    let names = ["sata-quiet", "sata-busy-10mbs", "sata-busy-50mbs"];
    for (name, record) in &records {
        if !names.contains(&name.as_str()) {
            fs::remove_dir_all(record).expect("it is gone");
        }
    }
    let put = |sizes: [u64; 3], labels: [&str; 3]| {
        let serials = ["a", "a", "b"];
        for (number, name) in names.iter().enumerate() {
            describe(&records[*name], |info| {
                info["drive"]["id"]["serial_hash"] = json!(serials[number]);
                info["drive"]["size"]["value"] = json!(sizes[number]);
                info["place"]["label"] = json!(labels[number]);
                info["place"]["identity"]["file_system"] = json!(labels[number]);
            });
        }
    };
    let model = "SanDisk SDSSDH32000G";
    let (tera, half) = (1_000_000_000_000, 500_000_000_000);
    put([tera, tera, half], ["One", "One", "Two"]);
    let by_size = [format!("{model} · 1 TB"), format!("{model} · 500 GB")];
    assert_eq!(titles(), by_size.into());
    put([tera; 3], ["One", "One", "Two"]);
    let by_place = ["One", "Two"].map(|place| format!("{model} · 1 TB · {place}"));
    assert_eq!(titles(), by_place.into());

    // Tests of one drive in two places say where each was.
    put([tera; 3], ["One", "Other", "Two"]);
    let groups = view(&paths).expect("a history").groups;
    let two = groups.iter().find(|group| group.rows.len() == 2);
    let rows = &two.expect("the drive with two tests").rows;
    assert!(rows.iter().any(|row| row.subtitle.ends_with(" · on One")));
    assert!(rows.iter().any(|row| row.subtitle.ends_with(" · on Other")));
}
