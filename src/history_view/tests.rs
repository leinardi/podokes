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

/// After the last of the records, and what the demo shows.
const NOW_MS: u64 = 1_798_000_000_000;

fn paths(directory: &Path) -> Paths {
    Paths {
        data: directory.join("data"),
        state: directory.join("state"),
        own_storage: directory.join("data"),
    }
}

/// The page with every test listed.
fn whole(paths: &Paths) -> HistoryView {
    let shown = view(paths).expect("a history");
    let filter = Filter {
        whole: shown
            .choices
            .into_iter()
            .map(|(of_what, _)| of_what)
            .collect(),
        ..Filter::default()
    };
    let history = History::first(paths, NOW_MS);
    HistoryView::of(&history, &[], &filter, None).expect("a history")
}

fn view(paths: &Paths) -> Option<HistoryView> {
    HistoryView::of(
        &History::first(paths, NOW_MS),
        &[],
        &Filter::default(),
        None,
    )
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
    let view = whole(&paths);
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
        assert!(group.description.ends_with(" · no baseline yet"));
        assert_eq!(group.show_all, None);
        assert!(
            group
                .rows
                .iter()
                .all(|row| !row.subtitle.contains(" · on "))
        );
    }
    // Before "Show All" the newest ones are listed.
    let short = super::HistoryView::of(
        &History::first(&paths, NOW_MS),
        &[],
        &Filter::default(),
        None,
    );
    let short = short.expect("a history");
    for (group, all) in short.groups.iter().zip(&view.groups) {
        let count = all.rows.len();
        assert_eq!(group.rows, all.rows[..count.min(LISTED)]);
        let button = (count > LISTED).then(|| format!("Show All {count} Results"));
        assert_eq!(group.show_all, button);
    }
}

/// The history of the demo: the drives have several places, notes and baselines.
fn seeded() -> (tempfile::TempDir, Paths) {
    let directory = tempfile::tempdir().expect("a directory");
    let paths = paths(directory.path());
    crate::demo::seed_desktop(&paths);
    (directory, paths)
}

#[test]
fn a_search_looks_at_everything_that_is_said_and_the_filter_at_one_drive() {
    let (_directory, paths) = seeded();
    let history = History::first(&paths, NOW_MS);
    let look = |text: &str, of_what: Option<&OfWhat>| {
        let filter = Filter {
            text: text.to_owned(),
            of_what: of_what.cloned(),
            whole: Vec::new(),
        };
        HistoryView::of(&history, &[], &filter, None).expect("a history")
    };
    let counts = |text: &str| {
        let view = look(text, None);
        let rows: usize = view.groups.iter().map(|group| group.rows.len()).sum();
        (view.count, rows)
    };
    for (text, found) in [
        // A note, a drive, a place and a kind, in any case; and what stands beside each other.
        ("old CABLE", 2),
        ("datatraveler", 3),
        ("steam", 2),
        ("  block sizes ", 2),
        ("home quick test", 2),
        ("2 nov 2025", 2),
        ("firmware 2019", 0),
    ] {
        assert_eq!(
            counts(text),
            (format!("{found} of 17 results"), found),
            "{text}"
        );
    }
    assert!(look("firmware 2019", None).has_no_match());

    // One of today is found by its date too, which its row does not say.
    let day = "2 nov 2025";
    let one = history.runs().iter().find(|past| past.has(day));
    let that_day = History::first(&paths, one.expect("one of that day").run.started_ms);
    let found = |text: &str| {
        that_day
            .runs()
            .iter()
            .filter(|past| past.has(text))
            .map(|past| past.run.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!((found(day).len(), found("today")), (2, found(day)));

    let all = look("", None);
    let nvme = all
        .choices
        .iter()
        .find(|(_, title)| title == "Samsung SSD 990 PRO 4TB");
    let (nvme, _) = nvme.expect("the drive of three places");
    assert!(all.choices.len() > 4);
    let one = look("", Some(nvme));
    assert_eq!((one.groups.len(), &*one.count), (1, "6 of 17 results"));
    // More than five, of which a search shows all and the filter does not.
    assert!(one.groups[0].show_all.is_some() && one.groups[0].rows.len() == LISTED);
    assert_eq!(one.choices, all.choices);
    let both = look("new drive", Some(nvme));
    assert_eq!(
        (both.groups[0].rows.len(), &*both.count),
        (2, "2 of 17 results")
    );
    // The baselines are those of the drive, also when the search hides them.
    let baselines =
        "baselines: quick test of 2 Nov 2025 in Home, block sizes of 2 Nov 2025 in Home";
    assert_eq!(
        one.groups[0].description,
        format!("6 results · {baselines}")
    );
    let steam = look("steam", Some(nvme));
    assert_eq!(
        steam.groups[0].description,
        format!("2 results · {baselines}")
    );
    let noted = &both.groups[0].rows[0];
    assert!(noted.subtitle.ends_with(" · on Home · “New drive”"));
    assert_eq!(noted.tags, [Tag::Baseline]);

    // The drive that was chosen has no test any more.
    let gone = OfWhat::Place {
        identity: machine::places::PlaceIdentity::FileSystem("gone".to_owned()),
        is_own_storage: false,
        folder: None,
    };
    assert_eq!(look("", Some(&gone)), all);
}

#[test]
fn a_record_that_has_not_changed_is_not_read_again() {
    let (_directory, paths) = seeded();
    let first = History::first(&paths, NOW_MS);
    let ids: Vec<RunId> = first
        .runs()
        .iter()
        .map(|past| past.run.id.clone())
        .collect();
    describe(&paths.runs().join(ids[1].as_str()), |info| {
        info["place"]["label"] = json!("Another name");
    });
    fs::remove_dir_all(paths.runs().join(ids[2].as_str())).expect("it is gone");
    let changes = bench::record::Changes::begin(&paths.data).expect("the right to change it");
    changes.set_note(&ids[0], "new").expect("a note");
    let second = History::read(&paths, &first, NOW_MS);
    let is_kept = |id: &RunId| {
        let (old, new) = (first.get(id), second.get(id));
        old.zip(new)
            .map(|(old, new)| std::sync::Arc::ptr_eq(&old.run, &new.run))
    };
    let kept: Vec<Option<bool>> = ids.iter().map(is_kept).collect();
    assert_eq!(kept[..3], [Some(true), Some(false), None]);
    assert!(kept[3..].iter().all(|kept| *kept == Some(true)));
    // What is said beside the record is that of now.
    let note = |history: &History, id| history.get(id).and_then(|past| past.note.clone());
    assert_ne!(note(&first, &ids[0]).as_deref(), Some("new"));
    assert_eq!(note(&second, &ids[0]).as_deref(), Some("new"));
    assert_eq!(
        second.get(&ids[1]).map(|past| &*past.place),
        Some("Another name")
    );
}

#[test]
fn what_cannot_be_read_beside_the_results_is_said_above_them() {
    let (_directory, paths) = seeded();
    let file = paths.data.join("history.json");
    let lead = "Notes and baselines cannot be read:";
    for (text, why) in [
        ("{", "the file is damaged."),
        (
            "{\"format\": 2}",
            "the file is of a newer version of Podokes.",
        ),
    ] {
        fs::write(&file, text).expect("the file");
        let shown = view(&paths).expect("a history");
        assert_eq!(shown.count, "17 results, newest first");
        let [note] = shown.notes.as_slice() else {
            panic!("{:?}", shown.notes);
        };
        assert_eq!((note.lead.as_deref(), &*note.text), (Some(lead), why));
        for group in &shown.groups {
            assert!(
                !group.description.contains("baseline"),
                "{}",
                group.description
            );
            assert!(
                group
                    .rows
                    .iter()
                    .all(|row| !row.tags.contains(&Tag::Baseline))
            );
        }
    }
    fs::remove_file(&file).expect("it is gone");
    assert_eq!(view(&paths).expect("a history").notes, []);

    // Nobody knows what was cleared, so nothing is shown but that.
    fs::write(paths.data.join("clearing.json"), "{").expect("the file");
    let shown = view(&paths).expect("a page");
    assert!(shown.groups.is_empty() && !shown.has_results && !shown.has_no_match());
    let lead = shown.notes[0].lead.as_deref();
    assert_eq!(lead, Some("The history could not be cleared completely:"));
}

#[test]
fn a_selection_says_what_can_be_done_with_it() {
    let (_directory, paths) = seeded();
    let history = History::first(&paths, NOW_MS);
    let of_kind = |kind: MarkedKind| -> Vec<RunId> {
        let runs = history.runs().iter().map(|past| &past.run);
        let its = runs.filter(|run| MarkedKind::from(run.test.kind) == kind);
        its.map(|run| run.id.clone()).take(2).collect()
    };
    let quick = of_kind(MarkedKind::Quick);
    let blocks = of_kind(MarkedKind::BlockSizes);
    let mixed = [&quick[..1], &blocks[..1]].concat();
    let select = "Select two or more results of the same kind";
    let compare = "Compare the selected results";
    for (selected, title, tooltip, is_mixed) in [
        (&[][..], "Select Results", select, false),
        (&quick[..1], "1 Result Selected", select, false),
        (&quick, "2 Results Selected", compare, false),
        (&mixed, "2 Results Selected", select, true),
    ] {
        let view = SelectionView::of(&history, selected, None);
        assert_eq!((&*view.title, &*view.compare_tooltip), (title, tooltip));
        assert_eq!(view.can_compare, tooltip == compare);
        assert_eq!(
            (view.is_mixed, view.can_delete),
            (is_mixed, !selected.is_empty())
        );
        assert_eq!(view.delete_tooltip, "Delete the Selected Results");
        for (obstacle, why) in [
            (Obstacle::Test, "Not while a test runs"),
            (
                Obstacle::Clearing,
                "Not until the history is cleared completely",
            ),
        ] {
            let view = SelectionView::of(&history, selected, Some(obstacle));
            assert_eq!((view.can_delete, &*view.delete_tooltip), (false, why));
        }
    }
}

#[test]
fn no_more_curves_can_be_compared_than_there_are_looks() {
    let directory = tempfile::tempdir().expect("a directory");
    let paths = paths(directory.path());
    crate::demo::seed_many(&paths);
    let history = History::first(&paths, NOW_MS);
    let blocks = history.runs().iter().map(|past| &past.run);
    let blocks = blocks.filter(|run| run.test.kind == Kind::BlockSizes);
    let blocks: Vec<RunId> = blocks.map(|run| run.id.clone()).take(5).collect();
    let of = |count: usize| SelectionView::of(&history, &blocks[..count], None);
    let four = of(4);
    assert_eq!(
        (four.can_compare, &*four.compare_tooltip),
        (true, "Compare the selected results")
    );
    let five = of(5);
    assert!(!five.can_compare && !five.is_mixed);
    assert_eq!(
        five.compare_tooltip,
        "Up to 4 results of this kind can be compared"
    );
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
    // The choices of the filter are told apart in the same way.
    let titles = || -> BTreeSet<String> {
        let view = view(&paths).expect("a history");
        let titles = view.groups.into_iter().map(|group| group.title);
        let titles: Vec<String> = titles.collect();
        let choices: Vec<String> = view.choices.into_iter().map(|(_, name)| name).collect();
        assert_eq!(choices, titles);
        titles.into_iter().collect()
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
