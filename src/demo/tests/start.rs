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

//! The row and the dialog of a sustained write, on the computers of the demo: its limits, what lowers them, and
//! where there is none.

use std::{fs, path::Path};

use bench::{
    analysis::Warning,
    lock::ActiveRun,
    record::{RunInfo, identity_key},
    schedule::{DriveCounters, Refusal},
    test::{Amount, SustainedWrite},
};
use machine::{
    Reading,
    synthetic::{Machine, Volume},
};

use super::{page::Computers, *};
use crate::{
    demo::NOW_MS,
    demo::seed::{info_of, record},
    history,
    note::{Glyph, Tint},
    place_view::{Ground, PlaceView},
    settings::TestSettings,
    start_view::{LimitRows, Setup, StartView},
    test_machine::{partition, sata, volume},
    words::run,
    write_limit::{Offer, WriteLimit},
};

const GB: u64 = 1_000_000_000;

fn desktop() -> Computers {
    Computers::new(Computer::Desktop, History::Seeded)
}

const fn limit(minutes: u64, bytes: u64) -> WriteLimit {
    WriteLimit { minutes, bytes }
}

fn dialog(ground: Ground<'_>, asked: Option<WriteLimit>) -> Option<StartView> {
    StartView::of(ground, Setup::SustainedWrite(asked))
}

/// The entry of `place` with `free` bytes free.
fn with_free(entry: &PlaceEntry, free: u64) -> PlaceEntry {
    let mut entry = entry.clone();
    let mount = entry.place.as_mut().map(|place| &mut place.mount);
    let Some(Reading::Value(mount)) = mount else {
        panic!("nothing is known of the place");
    };
    let Reading::Value(space) = &mut mount.space else {
        panic!("its space is not known");
    };
    space.available = free;
    entry
}

/// The usual amount is a tenth of the drive, unless that is more than the free space allows.
#[test]
fn the_row_has_the_limits_or_why_there_are_none() {
    let desktop = desktop();
    for (place, minutes, amount) in [
        (PlaceId::Home, 2, "103 GB"),
        (PlaceId::SataSsd, 2, "200 GB"),
        (PlaceId::Stick, 2, "1.6 GB"),
    ] {
        let row = desktop.page(place).sustained_write;
        let limits = format!("Writes for {minutes} min, up to {amount}.");
        assert!(row.subtitle.ends_with(&limits), "{}", row.subtitle);
        assert!(row.can_start);
    }
    // Nothing counts there what the drive writes.
    for place in [PlaceId::FPool, PlaceId::FShare, PlaceId::Folder] {
        let row = desktop.page(place).sustained_write;
        assert_eq!(row.subtitle, run::refusal(&Refusal::NoCounters, true));
        assert!(!row.can_start);
        assert_eq!(dialog(desktop.ground(place), None), None);
    }
    let ground = desktop.ground(PlaceId::Home);
    let busy = Ground {
        running: Some("KINGSTON"),
        ..ground
    };
    assert!(!PlaceView::of(busy).sustained_write.can_start);
    assert!(dialog(busy, None).is_some_and(|dialog| !dialog.can_start));
}

/// A drive that is known, but whose counters cannot be read; FAT; and a place where less than 0.1 GB can be written.
#[test]
fn a_place_that_takes_no_sustained_write_says_why() {
    let offer = |change: fn(&mut Machine), file_system: &'static str, free: u64| {
        let mut machine = Machine::new();
        machine.disk(&sata("Internal", 500 * GB));
        change(&mut machine);
        machine.mount(&Volume {
            file_system,
            free,
            ..volume("/mnt/1", partition(0))
        });
        let root = machine.root();
        let entries = entries(&root, &Snapshot::read(&root, OWN_STORAGE), None);
        let entry = entries
            .iter()
            .find(|entry| entry.place.as_ref().is_some_and(|it| it.path == "/mnt/1"));
        let entry = entry.expect("the place");
        (
            entry.counters,
            entry.blocked.is_none(),
            Offer::of(entry, TestSettings::default()),
        )
    };
    let as_it_is = |_: &mut Machine| {};
    let (counters, _, found) = offer(as_it_is, "ext4", 100 * GB);
    assert_eq!(counters, DriveCounters::Readable);
    assert_eq!(found.expect("an offer").usual, limit(2, 50 * GB));

    // The rest of the place can be tested, with values that are not verified.
    let not_counted = |machine: &mut Machine| machine.no_counters(0);
    let (counters, is_testable, found) = offer(not_counted, "ext4", 100 * GB);
    assert_eq!((counters, is_testable), (DriveCounters::Unreadable, true));
    assert_eq!(found, Err(Refusal::NoCounters));

    let (_, is_testable, found) = offer(as_it_is, "vfat", 100 * GB);
    assert!(is_testable);
    assert_eq!(found, Err(Refusal::FileFilledWithZeros));

    let least = 111_111_112;
    let (.., found) = offer(as_it_is, "ext4", least);
    assert_eq!(found.expect("an offer").usual, limit(2, GB / 10));
    let (.., found) = offer(as_it_is, "ext4", least - 1);
    assert_eq!(
        found,
        Err(Refusal::NotEnoughSpace {
            free: least - 1,
            needed: least
        })
    );
}

#[test]
fn the_dialog_has_the_limits_and_what_comes_of_them() {
    let desktop = desktop();
    let ground = desktop.ground(PlaceId::Home);
    let usual = dialog(ground, None).expect("the dialog");
    assert_eq!(usual.title, "Sustained Write");
    assert_eq!(
        usual.limits,
        Some(LimitRows {
            asked: limit(2, 103 * GB),
            most: 103 * GB,
            is_in_tenths: false,
        })
    );
    assert_eq!(usual.button, "Write for 2 min, up to 103 GB");
    assert_eq!(usual.test.kind, Kind::SustainedWrite(written(2, 103 * GB)));
    let notes: Vec<&str> = usual.notes.iter().map(|note| note.text.as_str()).collect();
    assert_eq!(
        notes,
        [
            "The amount is capped at 10 % of the drive’s capacity and never leaves less than 10 % of the free space: 103 GB here."
        ]
    );

    // What is asked for is what the button and the test have, and a warning is said first.
    let asked = dialog(
        Ground {
            warnings: &[Warning::OnBattery],
            ..ground
        },
        Some(limit(15, 2_300_000_000)),
    )
    .expect("the dialog");
    assert_eq!(asked.button, "Write for 15 min, up to 2.3 GB");
    assert_eq!(
        asked.test.kind,
        Kind::SustainedWrite(written(15, 2_300_000_000))
    );
    assert!(asked.limits.is_some_and(|rows| rows.is_in_tenths));
    let glyphs: Vec<Glyph> = asked.notes.iter().map(|note| note.glyph).collect();
    assert_eq!(glyphs, [Glyph::Warning, Glyph::Info]);
}

fn written(minutes: u64, bytes: u64) -> SustainedWrite {
    SustainedWrite::new(Duration::from_secs(minutes * 60), Amount::Bytes(bytes)).expect("a test")
}

/// The amount that is typed stays, and the test writes what is allowed now.
#[test]
fn a_place_that_fills_up_lowers_the_amount_and_says_so() {
    let desktop = desktop();
    let ground = desktop.ground(PlaceId::Home);
    let asked = Some(limit(2, 100 * GB));
    let before = dialog(ground, asked).expect("the dialog");
    assert_eq!(before.notes.len(), 1);

    let entry = with_free(ground.entry, 50 * GB);
    let now = Ground {
        entry: &entry,
        ..ground
    };
    let after = dialog(now, asked).expect("the dialog");
    let rows = after.limits.expect("the rows");
    assert_eq!((rows.asked, rows.most), (limit(2, 100 * GB), 45 * GB));
    assert_eq!(after.button, "Write for 2 min, up to 45 GB");
    assert_eq!(after.test.kind, Kind::SustainedWrite(written(2, 45 * GB)));
    assert_eq!(
        after.notes[1].text,
        "Home has 50 GB free, so the test writes at most 45 GB, keeping 10 % of it free."
    );
    // Nothing is said of it once so much is not asked for.
    let less = dialog(now, Some(limit(2, 45 * GB))).expect("the dialog");
    assert_eq!(less.notes.len(), 1);
    assert_eq!(less.test, after.test);
    // Too full, there is no dialog any more.
    let entry = with_free(ground.entry, GB / 10);
    assert_eq!(
        dialog(
            Ground {
                entry: &entry,
                ..ground
            },
            asked
        ),
        None
    );
}

#[test]
fn a_tenth_of_the_drive_and_a_little_more_is_worth_a_word() {
    let desktop = desktop();
    let ground = desktop.ground(PlaceId::Stick);
    let drive = ground.entry.storage.drive().expect("its drive");
    let size = *drive.size.value().expect("its size");
    let offer = Offer::of(ground.entry, ground.settings).expect("an offer");
    let edge = size * 105 / 1_000;
    assert_eq!(offer.wears(edge), None);
    assert_eq!(offer.wears(edge + 1), Some(11));

    // In steps of the dialog.
    let below = edge / (GB / 10) * (GB / 10);
    let notes = |bytes| {
        let dialog = dialog(ground, Some(limit(2, bytes))).expect("the dialog");
        dialog.notes
    };
    assert!(notes(below).iter().all(|note| note.tint != Tint::Warning));
    let above = notes(below + GB / 10);
    let wear = above.last().expect("a note");
    assert_eq!((wear.glyph, wear.tint), (Glyph::Warning, Tint::Warning));
    assert!(
        wear.text
            .starts_with("That is up to 11 % of this drive’s size"),
        "{}",
        wear.text
    );
}

/// The limits are never more than what was asked for, but for the least there is.
#[test]
fn limits_are_rounded_down_to_what_the_rows_show() {
    for (bytes, rounded) in [
        (103_500_000_000, 103 * GB),
        (10 * GB, 10 * GB),
        (9_999_999_999, 9_900_000_000),
        (2_300_000_000, 2_300_000_000),
        (GB / 10, GB / 10),
        (1, GB / 10),
    ] {
        assert_eq!(limit(2, bytes).rounded(), limit(2, rounded), "{bytes}");
    }
    assert_eq!(limit(0, GB).rounded().minutes, 1);
    assert_eq!(limit(500, GB).rounded().minutes, 240);
}

/// A test of the past is asked for with its own limits, as far as they fit today.
#[test]
fn an_earlier_test_is_offered_with_what_fits_today() {
    let desktop = desktop();
    let entry = desktop.ground(PlaceId::Home).entry;
    let again = |entry: &PlaceEntry, write| {
        let offer = Offer::of(entry, TestSettings::default()).expect("an offer");
        offer.again(write)
    };
    let fixed = written(7, 60 * GB);
    assert_eq!(again(entry, fixed), limit(7, 60 * GB));
    let full = with_free(entry, 50 * GB);
    assert_eq!(again(&full, fixed), limit(7, 45 * GB));
    // As `podokes run` may have asked for it.
    let share = Amount::ShareOfCapacity(1);
    let of_the_drive = SustainedWrite::new(Duration::from_secs(90), share).expect("a test");
    assert_eq!(again(entry, of_the_drive), limit(1, 40 * GB));
}

/// The estimate is of the newest whole sustained write whose value came from the drive.
#[test]
fn the_caption_says_when_the_amount_is_probably_reached() {
    const NOT_KNOWN: &str = "Up to 2 min · writes up to 1.6 GB to a temporary file, which is removed afterwards. Your own files are not touched.";
    let caption = |computers: &Computers, asked| {
        let ground = computers.ground(PlaceId::Stick);
        dialog(ground, asked).expect("the dialog").caption
    };
    let new = Computers::new(Computer::Desktop, History::Empty);
    assert_eq!(caption(&new, None), NOT_KNOWN);
    let known = desktop();
    let small = caption(&known, Some(limit(2, 200_000_000)));
    assert!(small.starts_with("Probably about "), "{small}");
    // The amount takes longer than the time there is.
    let large = caption(&known, Some(limit(1, 5 * GB)));
    assert!(
        large.starts_with("Up to 1 min · writes up to 5 GB "),
        "{large}"
    );
}

/// What does not count for the estimate: another end than the usual one, a damaged record, a value from memory.
#[test]
fn only_a_whole_sustained_write_counts_for_the_estimate() {
    let directory = tempfile::tempdir().expect("a directory");
    let paths = Paths {
        data: directory.path().join("data"),
        state: directory.path().join("state"),
        own_storage: OWN_STORAGE.into(),
    };
    let entries = entries_of(&Hardware::new(Computer::Desktop));
    let entry = entries.iter().find(|entry| PlaceId::Stick.is(entry));
    let entry = entry.expect("the stick");
    let test = Test {
        kind: Kind::SustainedWrite(SustainedWrite::default()),
        limit: None,
    };
    let lock = ActiveRun::acquire(&paths.data).expect("the lock");
    let key = identity_key(&paths.data, &lock).expect("the key");
    // Whether there is one, and whether the record is damaged.
    let estimate = |number: usize, spoil: fn(&Path)| {
        let _ = fs::remove_dir_all(paths.runs());
        let mut run = run_of(PlaceId::Stick, test, Evidence::Counted).expect("a run");
        run.finish();
        let info = info_of(entry, &key, number, NOW_MS, test).expect("its record");
        record(&paths.runs(), &info, run).expect("it is written");
        spoil(&paths.runs().join(info.id.as_str()));
        let history = history::History::first(&paths, NOW_MS);
        let runs = history.of(entry).runs;
        let [run] = runs.as_slice() else {
            panic!("{} runs", runs.len());
        };
        (history::written_at(&runs).is_some(), run.is_damaged)
    };
    assert_eq!(estimate(1, |_| {}), (true, false));
    let stopped = |record: &Path| replace(record, "\"finished\"", "\"stopped\"");
    assert_eq!(estimate(2, stopped), (false, false));
    let damaged = |record: &Path| fs::write(record.join("result.json"), "{}").expect("the result");
    assert_eq!(estimate(3, damaged), (false, true));
    // What the end wrote may be missing: the journal gives it.
    let from_memory = |record: &Path| {
        replace(record, "\"verified\"", "\"not_from_drive\"");
        fs::remove_file(record.join("result.json")).expect("the result");
    };
    assert_eq!(estimate(4, from_memory), (false, false));
}

/// A copy of a file system is the same place on another drive.
#[test]
fn the_results_of_a_drive_are_its_own_ones() {
    let directory = tempfile::tempdir().expect("a directory");
    let paths = Paths {
        data: directory.path().join("data"),
        state: directory.path().join("state"),
        own_storage: OWN_STORAGE.into(),
    };
    let entries = entries_of(&Hardware::new(Computer::Desktop));
    let entry = entries.iter().find(|entry| PlaceId::SataSsd.is(entry));
    let entry = entry.expect("the SATA SSD");
    let test = usual_test();
    let lock = ActiveRun::acquire(&paths.data).expect("the lock");
    let key = identity_key(&paths.data, &lock).expect("the key");
    // The newer ones have the higher numbers. Gives what the test was of.
    let add = |number: usize, change: fn(&mut RunInfo)| {
        let mut run = run_of(PlaceId::SataSsd, test, Evidence::Counted).expect("a run");
        run.finish();
        let started = NOW_MS - 1_000_000 + number as u64 * 1_000;
        let mut info = info_of(entry, &key, number, started, test).expect("its record");
        change(&mut info);
        record(&paths.runs(), &info, run).expect("it is written");
        let history = history::History::first(&paths, NOW_MS);
        let of_what = history.runs()[0].of_what.clone();
        (of_what, history.of_what(entry))
    };
    let on_another = |info: &mut RunInfo| {
        let drive = info.drive.as_mut().expect("its drive");
        drive.id.serial_hash = Some("0".repeat(32));
    };
    // Nothing was tested on this drive yet, but in this place.
    let (another, shown) = add(1, on_another);
    assert_eq!(shown.as_ref(), Some(&another));
    let (own, shown) = add(2, |_| {});
    assert_ne!(own, another);
    assert_eq!(shown.as_ref(), Some(&own));
    for (number, change) in [
        (3, on_another as fn(&mut RunInfo)),
        (4, |info| info.drive = None),
    ] {
        let (newest, shown) = add(number, change);
        assert_ne!(newest, own);
        assert_eq!(shown.as_ref(), Some(&own));
    }
}

/// Changes `old` to `new` in all of `record`, so that it stays whole.
fn replace(record: &Path, old: &str, new: &str) {
    for name in ["journal.jsonl", "result.json"] {
        let file = record.join(name);
        let text = fs::read_to_string(&file).expect("the file");
        let other = text.replace(old, new);
        assert_ne!(text, other, "{name}");
        fs::write(file, other).expect("the file");
    }
}
