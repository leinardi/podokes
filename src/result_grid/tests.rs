// Copyright 2027 Roberto Leinardi.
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
use std::{collections::BTreeMap, time::Duration};

use bench::{
    event::{Failure, How},
    limit::RunLimit,
    record::{Loaded, load_from},
    state::Value,
    test::{Quick, Rounds},
    verify::Unverified,
};

use super::*;
use crate::{
    answer::{Answer, Moment},
    beside::{Beside, not_saved},
    results_table::ResultsTable,
    subject::Subject,
    test_records::copy_into,
};

const UNKNOWN: Trust = Trust::NotVerified(Unverified::NoCounters);

/// The records of real drives.
fn records() -> BTreeMap<String, Loaded> {
    let directory = tempfile::tempdir().expect("a directory");
    copy_into(directory.path())
        .into_iter()
        .map(|(name, copy)| (name, load_from(&copy).expect("a whole record")))
        .collect()
}

fn record(name: &str) -> Loaded {
    records().remove(name).expect("the record")
}

/// A whole quick test of a stick: eight values of five repeats, all verified.
fn whole() -> Loaded {
    record("stick-quick")
}

/// What `make` makes of `loaded`, which is over.
fn with<T>(loaded: &Loaded, make: impl FnOnce(Measured<'_>) -> T) -> T {
    let subject = Subject::of_record(&loaded.info);
    make(Measured {
        subject: &subject,
        test: loaded.info.test,
        state: &loaded.state,
        is_running: false,
        is_damaged: loaded.is_damaged,
    })
}

fn grid(loaded: &Loaded) -> ResultGrid {
    with(loaded, |measured| {
        ResultGrid::of(measured, loaded.state.end.as_ref()).expect("a grid")
    })
}

fn answer(loaded: &Loaded) -> Answer {
    let moment = Moment {
        started_ms: 0,
        now_ms: 0,
        is_flatpak: true,
    };
    let end = loaded.state.end.as_ref().expect("its end");
    with(loaded, |measured| Answer::of(measured, end, moment))
}

/// What a note says, with the words it starts with.
fn said(note: &Note) -> String {
    let lead = note.lead.iter().map(String::as_str);
    let parts: Vec<&str> = lead.chain([note.text.as_str()]).collect();
    parts.join(" ")
}

fn notes(grid: &ResultGrid) -> Vec<String> {
    grid.notes().iter().map(said).collect()
}

/// The words below the number of `tile`.
fn below(tile: &Tile) -> Vec<&str> {
    let remarks = tile.remarks.iter();
    remarks.map(|remark| remark.text.as_str()).collect()
}

fn tiles(grid: &ResultGrid) -> impl Iterator<Item = &Tile> {
    grid.rows
        .iter()
        .flat_map(|row| [&row.reading, &row.writing])
}

fn set_trust(value: &mut Value, trust: Trust) {
    for repeat in &mut value.repeats {
        repeat.check.trust = trust;
    }
}

fn writes_of(loaded: &mut Loaded, folder: Folder) -> impl Iterator<Item = &mut Value> {
    let values = loaded.state.values.iter_mut();
    values
        .filter(move |value| value.id.folder == folder && value.id.direction == Direction::Writing)
}

/// The stick as if it had Btrfs: writing is measured twice, so there are twelve values.
fn on_btrfs() -> Loaded {
    let mut loaded = whole();
    loaded.info.place.file_system = "btrfs".to_owned();
    let normal: Vec<Value> = writes_of(&mut loaded, Folder::Drive)
        .map(|value| {
            let mut normal = value.clone();
            normal.id.folder = Folder::NormalFiles;
            normal
        })
        .collect();
    loaded.state.values.extend(normal);
    loaded
}

const ALL_OF_FIVE: &str = "The median of 5 repeats, not the best one. The bar has the same scale for every drive: each sixth of the tile is ten times the speed, so a little longer can be a lot faster.";
const CONFIRMED: &str = "The drive’s own counters confirm";

#[test]
fn the_bar_has_one_scale() {
    for (speed, percent) in [
        (0, 0.0),
        (22_000, 0.0),
        (100_000, 0.0),
        (19_000_000, 38.0),
        (70_000_000, 47.4),
        (669_000_000, 63.8),
        (3_325_000_000, 75.4),
        (14_722_000_000, 86.1),
        (100_000_000_000, 100.0),
        (250_000_000_000, 100.0),
        (u64::MAX, 100.0),
    ] {
        let filled = fill(speed) * 100.0;
        assert!((filled - percent).abs() < 0.05, "{speed}: {filled}");
    }
}

#[test]
fn a_row_has_its_short_label_and_what_it_means() {
    let grid = grid(&whole());
    assert_eq!(
        grid.heads,
        ["Median of 5 repeats", "Reading, MB/s", "Writing, MB/s"]
    );
    let codes: Vec<&str> = grid.rows.iter().map(|row| row.code.as_str()).collect();
    assert_eq!(
        codes,
        ["SEQ1M Q8T1", "SEQ1M Q1T1", "RND4K Q32T1", "RND4K Q1T1"]
    );
    let (first, last) = (&grid.rows[0], &grid.rows[3]);
    assert_eq!(first.name, "Large files, many requests at once");
    assert_eq!(
        first.tooltip,
        "Sequential · 1 MiB · queue depth 8 · 1 thread. Copying big files at full speed."
    );
    assert_eq!(
        first.sentence,
        "Large files, many requests at once. SEQ1M Q8T1: sequential, 1 MiB, queue depth 8, 1 thread."
    );
    assert_eq!(
        last.sentence,
        "Small pieces, one request at a time. RND4K Q1T1: random, 4 KiB, queue depth 1, 1 thread."
    );
    let notes = notes(&grid);
    assert_eq!(
        notes[0],
        "Verified. The drive’s own counters confirm that all 8 values came from the drive."
    );
    assert_eq!(notes[1], ALL_OF_FIVE);
}

/// Every record of a real drive says the same in both views.
#[test]
fn the_grid_says_what_the_table_says() {
    let mut quick = 0;
    for (name, loaded) in records() {
        let table = with(&loaded, ResultsTable::of);
        let grid = with(&loaded, |measured| {
            ResultGrid::of(measured, loaded.state.end.as_ref())
        });
        let Some(grid) = grid else {
            assert!(table.is_none(), "{name}");
            continue;
        };
        quick += 1;
        let table = table.expect("a table");
        assert_eq!(grid.rows.len(), table.rows.len());
        for (row, of_table) in grid.rows.iter().zip(&table.rows) {
            assert_eq!(row.name, of_table.name, "{name}");
            for (tile, cell) in [
                (&row.reading, &of_table.reading),
                (&row.writing, &of_table.writing),
            ] {
                assert_eq!(tile.number, cell.speed.as_deref().unwrap_or("—"), "{name}");
                assert_eq!(tile.sentence, cell.sentence, "{name}");
                assert_eq!(tile.is_struck, cell.is_struck, "{name}");
                let marks: Vec<Mark> = tile.remarks.iter().filter_map(|word| word.mark).collect();
                let (doubt, others): (Vec<Mark>, Vec<Mark>) = cell
                    .marks
                    .iter()
                    .partition(|mark| **mark == Mark::NotVerified);
                assert_eq!(marks, others, "{name}");
                assert_eq!(tile.is_not_verified, !doubt.is_empty(), "{name}");
                assert_eq!(tile.bar.is_some(), cell.speed.is_some() && !cell.is_struck);
            }
        }
        // Whatever the values are, the trust is that of the answer where nothing came from memory.
        let answer = answer(&loaded);
        if loaded
            .results
            .values
            .iter()
            .all(|value| value.trust == Trust::Verified)
        {
            assert_eq!(grid.notes()[0], answer.notes[0], "{name}");
        }
        assert_eq!(answer.grid, Some(grid), "{name}");
    }
    assert!(quick > 10, "{quick}");
}

/// The head, the line on how to read the grid and the tiles, for each way a test can end.
#[test]
fn every_end_says_how_often_was_measured() {
    let of_finished = |loaded: &Loaded| {
        let grid = grid(loaded);
        assert_eq!(grid.heads[0], "Median of the finished repeats");
        let reading = said(&grid.reading[0]);
        assert!(
            reading.starts_with("The median of the finished repeats, not the best one. The bar "),
            "{reading}"
        );
        grid
    };

    for how in [
        How::Stopped,
        How::LimitReached,
        How::Failed(Failure::ReadError),
    ] {
        let mut early = whole();
        early.state.end.as_mut().expect("an end").how = how.clone();
        // All was measured already when it ended.
        assert_eq!(grid(&early).heads[0], "Median of 5 repeats", "{how:?}");
        early.state.values[0].repeats.truncate(3);
        early.state.values.pop();
        let grid = of_finished(&early);
        let fewer: Vec<&Tile> = tiles(&grid)
            .filter(|tile| below(tile).contains(&"3 of 5 repeats"))
            .collect();
        assert_eq!(fewer.len(), 1, "{how:?}");
        assert!(fewer[0].bar.is_some());
        let missing: Vec<&Tile> = tiles(&grid).filter(|tile| tile.number == "—").collect();
        assert_eq!(missing.len(), 1, "{how:?}");
        assert_eq!(below(missing[0]), ["Not measured"]);
        assert_eq!(missing[0].bar, None);
        let notes = notes(&grid);
        assert!(notes[0].contains("all 7 values"), "{}", notes[0]);
        // The text under the title says it already.
        assert!(!notes.iter().any(|note| note.starts_with("Fewer repeats:")));
    }

    let unplugged = record("stick-unplugged");
    let missing = tiles(&of_finished(&unplugged))
        .filter(|tile| tile.number == "—")
        .count();
    assert_eq!(missing, 3);

    // What ended without saying so has a grid too.
    let mut broken = whole();
    broken.state.values.truncate(2);
    broken.state.end = None;
    let grid = grid(&broken);
    let moment = Moment {
        started_ms: 0,
        now_ms: 0,
        is_flatpak: true,
    };
    let broken_off =
        |loaded: &Loaded| with(loaded, |measured| Answer::broken_off(measured, moment)).grid;
    assert_eq!(broken_off(&broken), Some(grid.clone()));
    let mut empty = broken.clone();
    empty.state.values.clear();
    assert_eq!(broken_off(&empty), None);
    assert_eq!(
        notes(&grid)[0],
        "Verified. The drive’s own counters confirm that both values came from the drive."
    );

    let mut once = whole();
    once.info.test.kind = Kind::Quick(Quick {
        rounds: Rounds::new(1).expect("a round"),
        ..Quick::default()
    });
    for value in &mut once.state.values {
        value.repeats.truncate(1);
    }
    let grid = self::grid(&once);
    assert_eq!(grid.heads[0], "One measurement each");
    assert!(said(&grid.reading[0]).starts_with("Measured once. The bar "));
    assert!(tiles(&grid).all(|tile| !below(tile).iter().any(|line| line.contains("repeat"))));
}

#[test]
fn only_a_quick_test_with_a_value_has_a_grid() {
    for name in ["stick-blocks", "stick-sustained"] {
        assert_eq!(answer(&record(name)).grid, None, "{name}");
    }
    let mut empty = whole();
    empty.state.values.clear();
    assert_eq!(answer(&empty).grid, None);
}

/// A last job that the limit cut short can count as a whole repeat, and the test can even have finished with it.
#[test]
fn a_limit_is_always_told() {
    for how in [How::LimitReached, How::Finished] {
        let mut limited = whole();
        limited.info.test.limit = RunLimit::new(64 << 30, Duration::from_mins(15));
        limited.state.end.as_mut().expect("an end").how = how;
        let grid = grid(&limited);
        assert_eq!(grid.heads[0], "Median of 5 repeats");
        let is_limit = |note: &&Note| note.lead.as_deref() == Some("Limit:");
        let told = grid.notes().iter().find(is_limit).cloned();
        assert!(told.is_some());
        assert_eq!(told, answer(&limited).notes.iter().find(is_limit).cloned());
    }
    assert!(
        !notes(&grid(&whole()))
            .iter()
            .any(|note| note.starts_with("Limit:"))
    );
}

#[test]
fn values_from_memory_are_counted_and_the_others_are_confirmed_only_if_they_are() {
    let mut loaded = whole();
    set_trust(&mut loaded.state.values[0], Trust::NotFromDrive);
    let one = grid(&loaded);
    assert_eq!(
        notes(&one)[0],
        "1 value did not come from the drive. It came mostly from memory, so it says nothing about the drive’s speed. The drive’s own counters confirm the other 7."
    );
    let struck: Vec<&Tile> = tiles(&one).filter(|tile| tile.is_struck).collect();
    assert_eq!(struck.len(), 1);
    assert_eq!(
        (struck[0].bar, below(struck[0])[0]),
        (None, "Not from the drive")
    );

    set_trust(&mut loaded.state.values[1], Trust::NotFromDrive);
    let both = "2 values did not come from the drive. They came mostly from memory, so they say nothing about its speed.";
    assert_eq!(
        notes(&grid(&loaded))[0],
        format!("{both} {CONFIRMED} the other 6.")
    );

    // One that nobody could check takes the confirmation of the others away, and has the line of the answer.
    set_trust(&mut loaded.state.values[2], UNKNOWN);
    let some = grid(&loaded);
    assert_eq!(notes(&some)[0], both);
    let question = answer(&loaded)
        .notes
        .into_iter()
        .find(|note| note.glyph == Glyph::Question);
    assert_eq!(Some(&some.notes()[1]), question.as_ref());
    let doubtful: Vec<&Tile> = tiles(&some).filter(|tile| tile.is_not_verified).collect();
    assert_eq!(doubtful.len(), 1);
    assert!(doubtful[0].bar.is_some());
    assert!(!below(doubtful[0]).contains(&"Not verified"));

    // With none left there is nothing to confirm.
    for value in &mut loaded.state.values {
        set_trust(value, Trust::NotFromDrive);
    }
    let note = &notes(&grid(&loaded))[0];
    assert!(
        note.ends_with("so they say nothing about its speed."),
        "{note}"
    );

    loaded.state.values.truncate(2);
    set_trust(&mut loaded.state.values[1], Trust::Verified);
    let note = &notes(&grid(&loaded))[0];
    assert!(note.ends_with("confirm the other value."), "{note}");
}

#[test]
fn a_place_without_a_known_drive_says_why_nothing_is_verified() {
    let mut loaded = whole();
    for value in &mut loaded.state.values {
        set_trust(value, Trust::NotVerified(Unverified::NoDrive));
    }
    let subject = Subject {
        unverified: Some("its files are on another computer".to_owned()),
        ..Subject::of_record(&loaded.info)
    };
    let grid = ResultGrid::of(
        Measured {
            subject: &subject,
            test: loaded.info.test,
            state: &loaded.state,
            is_running: false,
            is_damaged: false,
        },
        loaded.state.end.as_ref(),
    )
    .expect("a grid");
    assert_eq!(
        notes(&grid)[0],
        "Not verified: its files are on another computer. The values may be right."
    );
    assert!(tiles(&grid).all(|tile| tile.is_not_verified && tile.bar.is_some()));
}

/// The value of ordinary files has a check of its own: each pair of what the counters say of the two.
#[test]
fn each_value_of_btrfs_has_its_own_doubt() {
    let verified = Trust::Verified;
    let memory = Trust::NotFromDrive;
    for (drive, normal, doubt) in [
        (verified, verified, None),
        (verified, UNKNOWN, Some(Mark::NotVerified)),
        (verified, memory, Some(Mark::NotFromDrive)),
        (UNKNOWN, verified, None),
        (UNKNOWN, UNKNOWN, None),
        (UNKNOWN, memory, Some(Mark::NotFromDrive)),
        (memory, verified, None),
        (memory, UNKNOWN, Some(Mark::NotVerified)),
        (memory, memory, None),
    ] {
        let case = format!("{drive:?} and {normal:?}");
        let mut loaded = on_btrfs();
        for (folder, trust) in [(Folder::Drive, drive), (Folder::NormalFiles, normal)] {
            writes_of(&mut loaded, folder).for_each(|value| set_trust(value, trust));
        }
        let grid = grid(&loaded);
        let table = with(&loaded, ResultsTable::of).expect("a table");
        for (row, of_table) in grid.rows.iter().zip(&table.rows) {
            assert_eq!(row.reading.second, None, "{case}");
            let tile = &row.writing;
            assert_eq!(tile.bar.is_some(), drive != memory, "{case}");
            assert_eq!(tile.is_struck, drive == memory, "{case}");
            assert_eq!(tile.is_not_verified, drive == UNKNOWN, "{case}");
            let second = tile.second.as_ref().expect("a second value");
            assert!(second.text.starts_with("Normal files "), "{}", second.text);
            assert_eq!(second.is_struck, normal == memory, "{case}");
            let marks: Vec<Mark> = second.remarks.iter().filter_map(|word| word.mark).collect();
            assert_eq!(marks, Vec::from_iter(doubt), "{case}");
            // The table shows the same, and its sentence says of each what it is.
            let of_table = of_table.writing.normal_files.as_ref().expect("a value");
            assert_eq!(of_table.doubt(), doubt, "{case}");
            assert_eq!(of_table.is_struck(), second.is_struck, "{case}");
            let (_, of_normal) = tile.sentence.split_once("normal files ").expect("both");
            assert_eq!(
                of_normal.contains("not from the drive"),
                normal == memory,
                "{case}: {of_normal}"
            );
        }

        // Twelve values: four of reading, which are verified, and two times four of writing.
        let count = |trust| {
            [drive, normal]
                .into_iter()
                .filter(|of| *of == trust)
                .count()
                * 4
        };
        let (from_memory, unknown) = (count(memory), count(UNKNOWN));
        let notes = notes(&grid);
        let expected = match (from_memory, unknown) {
            (0, 0) => format!("Verified. {CONFIRMED} that all 12 values came from the drive."),
            (0, _) => "Not verified, because the drive’s counters could not be read: ".to_owned(),
            (_, 0) => format!(
                "{from_memory} values did not come from the drive. They came mostly from memory, so they say nothing about its speed. {CONFIRMED} the other {}.",
                12 - from_memory
            ),
            (_, _) => format!(
                "{from_memory} values did not come from the drive. They came mostly from memory, so they say nothing about its speed."
            ),
        };
        if unknown > 0 && from_memory == 0 {
            assert!(notes[0].starts_with(&expected), "{case}: {}", notes[0]);
        } else {
            assert_eq!(notes[0], expected, "{case}");
        }
        assert_eq!(
            notes.iter().any(|note| note.starts_with("Not verified")),
            unknown > 0,
            "{case}"
        );
        assert_eq!(
            notes.last().map(String::as_str),
            Some(
                "The large number and the bar are what the drive can do. Below them is what normal files get on Btrfs."
            )
        );
    }
}

#[test]
fn fewer_repeats_of_normal_files_are_told_when_the_drive_has_more() {
    let mut loaded = on_btrfs();
    let cut = |loaded: &mut Loaded, folder, repeats| {
        writes_of(loaded, folder).for_each(|value| value.repeats.truncate(repeats));
    };
    cut(&mut loaded, Folder::NormalFiles, 3);
    let one = grid(&loaded);
    assert_eq!(one.heads[0], "Median of the finished repeats");
    for row in &one.rows {
        assert!(!below(&row.writing).contains(&"3 of 5 repeats"));
        let second = row.writing.second.as_ref().expect("a second value");
        assert_eq!(second.remarks.len(), 1);
        assert_eq!(second.remarks[0].text, "3 of 5 repeats");
    }
    cut(&mut loaded, Folder::Drive, 3);
    for row in &grid(&loaded).rows {
        assert!(below(&row.writing).contains(&"3 of 5 repeats"));
        let second = row.writing.second.as_ref().expect("a second value");
        assert_eq!(second.remarks, []);
    }
}

/// Lets the repeats of `value` be far apart.
fn vary(value: &mut Value) {
    for (repeat, speed) in value.repeats.iter_mut().zip([20, 10, 21, 11, 22]) {
        repeat.report.bytes_per_second = speed * 1_000_000;
    }
}

/// Takes what the stick itself gave cause for, so that only what a test adds is left.
fn without_remarks(mut loaded: Loaded) -> Loaded {
    for value in &mut loaded.state.values {
        let speed = value.repeats[0].report.bytes_per_second;
        for repeat in &mut value.repeats {
            repeat.report.bytes_per_second = speed;
            repeat.check.limited_by_processor = false;
            repeat.check.other_activity = false;
        }
    }
    loaded
}

/// Each kind of remark has one line, for a value of the drive and for one of ordinary files alone, and none for one
/// that came from memory.
#[test]
fn a_remark_has_one_line_below_the_grid() {
    type Change = fn(&mut Value);
    let remarks: [(Change, &str, &str); 3] = [
        (
            |value| value.repeats[0].check.limited_by_processor = true,
            "Limited by the processor",
            "Where the processor was the limit, the drive can probably do more.",
        ),
        (
            vary,
            "Varied a lot, 10.0–22.0",
            "Where the repeats varied a lot, only very large differences can be seen.",
        ),
        (
            |value| value.repeats[0].check.other_activity = true,
            "Other programs used the drive",
            "Values measured while other programs used the drive are probably too low.",
        ),
    ];
    let usual = notes(&grid(&without_remarks(on_btrfs()))).len();
    for (change, in_tile, line) in remarks {
        let mut of_drive = without_remarks(on_btrfs());
        writes_of(&mut of_drive, Folder::Drive).for_each(change);
        let shown = grid(&of_drive);
        let lines = notes(&shown);
        assert_eq!(
            lines.iter().filter(|note| *note == line).count(),
            1,
            "{line}"
        );
        assert_eq!(lines.len(), usual + 1, "{lines:?}");
        assert!(
            shown
                .rows
                .iter()
                .all(|row| below(&row.writing) == [in_tile])
        );

        let mut of_normal = without_remarks(on_btrfs());
        writes_of(&mut of_normal, Folder::NormalFiles).for_each(change);
        let shown = grid(&of_normal);
        assert!(notes(&shown).contains(&line.to_owned()), "{line}");
        assert!(tiles(&shown).all(|tile| below(tile).is_empty()));
        let table = with(&of_normal, ResultsTable::of).expect("a table");
        let normal = table.rows[0].writing.normal_files.as_ref();
        assert_eq!(normal.expect("a second value").marks.len(), 1);

        let mut from_memory = without_remarks(whole());
        change(&mut from_memory.state.values[0]);
        set_trust(&mut from_memory.state.values[0], Trust::NotFromDrive);
        let shown = grid(&from_memory);
        assert!(!notes(&shown).contains(&line.to_owned()), "{line}");
        let struck = tiles(&shown).find(|tile| tile.is_struck).expect("one");
        assert_eq!(below(struck), ["Not from the drive", in_tile]);
    }
}

#[test]
fn a_folder_reached_indirectly_says_what_that_means() {
    let loaded = whole();
    let subject = Subject {
        is_indirect: true,
        ..Subject::of_record(&loaded.info)
    };
    let measured = Measured {
        subject: &subject,
        test: loaded.info.test,
        state: &loaded.state,
        is_running: false,
        is_damaged: false,
    };
    let grid = ResultGrid::of(measured, loaded.state.end.as_ref()).expect("a grid");
    let note = &grid.notes()[2];
    assert_eq!((note.glyph, note.tint), (Glyph::Indirect, Tint::Warning));
    assert_eq!(
        note.text,
        "This folder is reached indirectly, which makes small pieces much slower than the drive is."
    );
}

/// What stands beside the values: the damage first and alone with its evidence, that nothing was saved after the
/// trust, and the baseline last, if something changed.
#[test]
fn what_stands_beside_the_values_has_its_place() {
    let damage = || {
        Note::led(
            Glyph::Warning,
            Tint::Warning,
            "Damaged:".to_owned(),
            "a part is missing.".to_owned(),
        )
    };
    let mut loaded = whole();
    let mut answer = answer(&loaded);
    answer.tell_not_saved();
    let of_answer = |answer: &Answer| answer.grid.as_ref().expect("a grid").notes();
    assert_eq!(of_answer(&answer)[1], not_saved());
    assert_eq!(answer.notes[1], not_saved());

    loaded.is_damaged = true;
    for has_memory in [false, true] {
        if has_memory {
            set_trust(&mut loaded.state.values[0], Trust::NotFromDrive);
        }
        let mut answer = self::answer(&loaded);
        answer.tell_damaged(damage());
        let notes = of_answer(&answer);
        assert_eq!((&notes[0], &answer.notes[0]), (&damage(), &damage()));
        assert!(
            !notes.iter().any(|note| said(note).contains(CONFIRMED)),
            "{notes:?}"
        );
        assert_eq!(
            notes.iter().any(|note| note.glyph == Glyph::Cross),
            has_memory
        );
    }

    let mut grid = grid(&whole());
    let count = grid.notes().len();
    let tally = |faster, slower, same, not_comparable| Tally {
        faster,
        slower,
        same,
        not_comparable,
    };
    for nothing_new in [None, Some(tally(0, 0, 8, 0)), Some(tally(0, 0, 0, 8))] {
        grid.compare(nothing_new);
        assert_eq!(grid.notes().len(), count, "{nothing_new:?}");
    }
    let beside = Beside {
        note: String::new(),
        is_complete: true,
        is_baseline: false,
        can_be_baseline: true,
        about_baseline: None,
        tally: Some(tally(0, 2, 6, 0)),
        offer: None,
        obstacle: None,
    };
    let mut answer = self::answer(&whole());
    answer.stand(&beside);
    let grid = answer.grid.expect("a grid");
    assert_eq!(
        notes(&grid).last().map(String::as_str),
        Some("Compared with the baseline: slower in 2, no meaningful difference in 6 of 8 values.")
    );
}
