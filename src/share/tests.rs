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

use std::{collections::BTreeMap, path::Path};

use bench::{
    lock::ActiveRun,
    record::{Runs, identity_key},
    schedule::Folder,
    state::Direction,
};
use machine::{
    drives::{Behind, Layer},
    places::PlaceIdentity,
    synthetic::{Connection, Disk, Machine, On, Volume},
};
use tempfile::TempDir;

use super::{card::Card, csv::csv, json::json, text::text, *};
use crate::{note::Glyph, test_machine::volume, test_records::copy_into};

/// The private names, all of them made up.
pub(crate) const HOST: &str = "kelpforest";
pub(crate) const USER: &str = "casimira";
pub(crate) const LABEL: &str = "Harborlight";
pub(crate) const SERVER: &str = "driftwood.example.org";
pub(crate) const SHARE: &str = "ledger-2019";
pub(crate) const SERIAL: &str = "QX7PLANTED42Z";
pub(crate) const UUID: &str = "5b1f0c3a-77aa-4d0e-9b3c-0123456789ab";
/// The drive of the computer.
pub(crate) const DRIVE: &str = "Acme Fast 1TB";

/// A computer whose user, name and drive are known.
pub(crate) fn machine(model: &'static str) -> Machine {
    let mut machine = Machine::new();
    machine.file("/proc/sys/kernel/hostname", format!("{HOST}\n"));
    machine.file("/proc/self/status", "Uid:\t1000\t1000\t1000\t1000\n");
    machine.file(
        "/etc/passwd",
        format!("{USER}:x:1000:1000::/home/{USER}:/bin/sh\n"),
    );
    machine.disk(&Disk {
        model,
        serial: SERIAL,
        bytes: 1_000_000_000_000,
        connection: Connection::Usb {
            speed: 5_000,
            port: 5_000,
        },
        partitions: 1,
        from_windows: false,
    });
    machine.mount(&Volume {
        label: Some("Data"),
        ..volume(
            "/",
            On::Partition {
                disk: 0,
                number: 1,
                is_encrypted: false,
            },
        )
    });
    machine
}

/// A data directory with the key of the drives.
pub(crate) fn data() -> TempDir {
    let data = tempfile::tempdir().expect("a directory");
    let lock = ActiveRun::acquire(data.path()).expect("no other run");
    identity_key(data.path(), &lock).expect("a key");
    data
}

/// The hash that the records in `data` have of the serial number of the drive.
pub(crate) fn hash(data: &Path) -> Option<String> {
    let key = bench::record::known_identity_key(data).expect("it can be read");
    key.expect("a key").hash(SERIAL)
}

/// The records of real tests, by their names.
pub(crate) fn records() -> BTreeMap<String, Loaded> {
    let data = tempfile::tempdir().expect("a directory");
    let runs = data.path().join("runs");
    let copies = copy_into(&runs);
    copies
        .into_iter()
        .map(|(name, copy)| {
            let id = copy.file_name().and_then(|id| id.to_str()).expect("an ID");
            let id = id.parse().expect("an ID");
            let loaded = Runs::new(data.path()).load(&id).expect("a record");
            (name, loaded)
        })
        .collect()
}

fn record(name: &str) -> Loaded {
    records().remove(name).expect("the record")
}

fn shared(loaded: &Loaded) -> Shared {
    let data = data();
    let computer = Computer::read(&machine(DRIVE).root(), data.path());
    Shared::of(loaded, &computer).expect("something to share")
}

/// Everything that goes out of `shared`.
fn outputs(shared: &Shared, note: Option<&str>) -> [String; 4] {
    [
        Card::of(shared, note).texts().join("\n"),
        text(shared, note),
        json(shared, note),
        csv(shared, note),
    ]
}

/// A record with private names wherever one can be.
fn planted(name: &str, data: &Path) -> Loaded {
    let mut loaded = record(name);
    let info = &mut loaded.info;
    info.versions.kernel = Some(format!("7.0.0-{HOST}"));
    info.place.label = Some(LABEL.to_owned());
    info.place.path = format!("/run/media/{USER}/{LABEL}");
    info.place.folder = Some(format!("/{SHARE}"));
    info.place.identity = PlaceIdentity::Mount {
        source: format!("//{SERVER}/{SHARE}"),
        mount_point: format!("/run/media/{USER}/{LABEL}"),
    };
    if let Behind::Drive { layers, .. } = &mut info.place.behind {
        layers.push(Layer::Encrypted(format!("luks-{UUID}")));
    }
    if let Some(drive) = &mut info.drive {
        drive.id.model = Some(DRIVE.to_owned());
        drive.id.serial_hash = hash(data);
        drive.is_hash_of_one_serial = true;
    }
    let end = loaded.state.end.as_mut().expect("an end");
    end.how = How::Failed(Failure::Folder(format!(
        "/run/media/{USER}/{LABEL} on {HOST} is gone"
    )));
    loaded
}

/// `words` as they are and cut in half, in lower case.
fn pieces(words: &[&str]) -> Vec<String> {
    let halves = |word: &&str| {
        let (first, second) = word.split_at(word.len() / 2);
        [*word, first, second].map(str::to_lowercase)
    };
    words.iter().flat_map(halves).collect()
}

#[test]
fn no_private_name_of_a_record_goes_out() {
    for name in ["stick-quick", "hdd-blocks", "stick-sustained"] {
        let data = data();
        let loaded = planted(name, data.path());
        let hash = hash(data.path()).expect("a hash");
        let id = loaded.info.id.as_str().to_owned();
        let words = pieces(&[HOST, USER, LABEL, SERVER, SHARE, UUID, &hash, &id]);
        // The control: the record itself has every one of them.
        let info = serde_json::to_string(&loaded.info).expect("its description");
        let all = format!("{info} {:?}", loaded.state.end).to_lowercase();
        for word in &words {
            assert!(all.contains(word), "{name}: the record has no {word}");
        }
        let computer = Computer::read(&machine(DRIVE).root(), data.path());
        let shared = Shared::of(&loaded, &computer).expect("something to share");
        assert_eq!(shared.model, Model::Known(DRIVE.to_owned()));
        for output in outputs(&shared, None) {
            let output = output.to_lowercase();
            for word in &words {
                assert!(!output.contains(word), "{name}: {word} is in {output}");
            }
        }
    }
}

/// No record of a real test gives away what identifies it.
#[test]
fn no_record_gives_away_its_place_or_its_id() {
    let mut count = 0;
    for (name, loaded) in records() {
        let shared = shared(&loaded);
        let info = &loaded.info;
        let hash = info
            .drive
            .as_ref()
            .and_then(|drive| drive.id.serial_hash.clone());
        let mut words = vec![info.id.as_str().to_owned(), info.place.path.clone()];
        words.extend(hash);
        words.extend(info.versions.kernel.clone());
        match &info.place.identity {
            PlaceIdentity::FileSystem(uuid) => words.push(uuid.clone()),
            PlaceIdentity::Mount { mount_point, .. } => words.push(mount_point.clone()),
        }
        for output in outputs(&shared, None) {
            for word in words.iter().filter(|word| word.len() > 1) {
                assert!(!output.contains(word.as_str()), "{name}: {word}");
            }
            let fio = shared.fio.expect("a version").to_string();
            assert!(
                output.contains(&fio),
                "{name}: fio is not named in {output}"
            );
            count += 1;
        }
    }
    assert_eq!(count, 4 * 19);
}

#[test]
fn the_note_goes_out_when_it_is_asked_for() {
    let note = format!("From {USER}, \"new\" cable");
    let shared = shared(&record("stick-quick"));
    for output in outputs(&shared, None) {
        assert!(!output.contains(USER));
    }
    let [card, text, json, csv] = outputs(&shared, Some(&note));
    assert!(card.contains(&format!("“{note}”")) && text.contains(&note));
    let json: serde_json::Value = serde_json::from_str(&json).expect("JSON");
    assert_eq!(json["note"], note.as_str());
    let rows = parse(&csv);
    assert_eq!(rows[0].last().map(String::as_str), Some("note"));
    assert!(rows[1..].iter().all(|row| row.last() == Some(&note)));
}

/// A spreadsheet runs what begins like a formula.
#[test]
fn a_note_is_no_formula() {
    let shared = shared(&record("stick-quick"));
    for note in ["=1+1", "+1", "-1", "@SUM(A1)", "\tx", " =1+1"] {
        let rows = parse(&csv(&shared, Some(note)));
        assert_eq!(rows[1].last(), Some(&format!("'{note}")));
    }
    let rows = parse(&csv(&shared, Some("a = b")));
    assert_eq!(rows[1].last().map(String::as_str), Some("a = b"));
}

#[test]
fn only_a_version_that_the_build_makes_is_named() {
    for (written, given) in [
        ("1.2.3", Some("1.2.3")),
        ("1.2.3-devel", Some("1.2.3-devel")),
        ("1.2.3-0a1b2c3", Some("1.2.3-devel")),
        ("1.2.3+kelpforest", None),
        ("1.2.3-kelpforest", None),
        ("1.2.3-QX7PLANTED42Z", None),
        ("1.2.3-", None),
        ("1.2", None),
        ("1.2.3.4", None),
        ("1.2.30042777", None),
        ("", None),
    ] {
        assert_eq!(own_version(written).as_deref(), given, "{written}");
    }
    // The digits of a serial number behind the dash can look like a commit, and do not come out either.
    let mut loaded = record("stick-quick");
    loaded.info.versions.podokes = "1.2.3-00427a7b".to_owned();
    let shared = shared(&loaded);
    for output in outputs(&shared, None) {
        assert!(output.contains("1.2.3-devel") && !output.contains("00427a7b"));
    }
}

#[test]
fn a_filesystem_that_is_not_known_is_not_named() {
    let mut loaded = record("stick-quick");
    loaded.info.place.file_system = format!("fuse.{USER}fs");
    let shared = shared(&loaded);
    assert_eq!(shared.file_system, None);
    for output in outputs(&shared, None) {
        assert!(
            !output.contains(USER) && output.contains("other"),
            "{output}"
        );
    }
}

#[test]
fn a_record_without_the_version_of_fio_says_so() {
    let mut loaded = record("stick-quick");
    loaded.info.versions.fio = None;
    let [card, text, json, csv] = outputs(&shared(&loaded), None);
    let said = "Measured with fio, version not recorded";
    assert!(card.contains(said) && text.ends_with(&format!("{said}.")));
    let json: serde_json::Value = serde_json::from_str(&json).expect("JSON");
    assert_eq!(json["fio"], serde_json::Value::Null);
    assert_eq!(parse(&csv)[1][2], "");
}

/// The rows of `csv`, read as RFC 4180 says.
fn parse(csv: &str) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new()]];
    let mut is_quoted = false;
    let mut characters = csv.chars().peekable();
    while let Some(character) = characters.next() {
        let row = rows.last_mut().expect("a row");
        match character {
            '"' if is_quoted && characters.peek() == Some(&'"') => {
                characters.next();
                row.last_mut().expect("a cell").push('"');
            }
            '"' => is_quoted = !is_quoted,
            ',' if !is_quoted => row.push(String::new()),
            '\r' if !is_quoted => {
                assert_eq!(characters.next(), Some('\n'));
                rows.push(vec![String::new()]);
            }
            other => row.last_mut().expect("a cell").push(other),
        }
    }
    assert_eq!(rows.pop(), Some(vec![String::new()]), "it ends with a line");
    rows
}

#[test]
fn json_has_what_the_record_has() {
    for (name, loaded) in records() {
        let shared = shared(&loaded);
        let json: serde_json::Value = serde_json::from_str(&json(&shared, None)).expect("JSON");
        let is = |found: &serde_json::Value, expected: serde_json::Value| {
            assert_eq!(*found, expected, "{name}");
        };
        let state = &loaded.state;
        is(&json["format"], 1.into());
        is(&json["test"], serde_json::json!(loaded.info.test));
        is(&json["is_damaged"], false.into());
        let values = json["values"].as_array().expect("values");
        assert_eq!(values.len(), state.values.len());
        for (value, measured) in values.iter().zip(&state.values) {
            is(&value["id"], serde_json::json!(measured.id));
            is(&value["summary"], serde_json::json!(measured.summary()));
            is(&value["trust"], serde_json::json!(measured.trust()));
            let repeats = value["repeats"].as_array().expect("repeats");
            assert_eq!(repeats.len(), measured.repeats.len());
            for (repeat, measured) in repeats.iter().zip(&measured.repeats) {
                is(&repeat["job"], serde_json::json!(measured.job));
                is(&repeat["check"], serde_json::json!(measured.check));
                is(&repeat["counted"], serde_json::json!(measured.counted.ok()));
                is(&repeat["engine"], serde_json::json!(measured.engine));
                is(&repeat["bytes"], measured.report.bytes.into());
                is(
                    &repeat["latency_99"],
                    serde_json::json!(measured.report.latency_99),
                );
            }
        }
        if name.contains("sustained") {
            is(
                &json["sustained"]["seconds"],
                serde_json::json!(state.seconds),
            );
            is(&json["sustained"]["gaps"], serde_json::json!(state.gaps));
            is(
                &json["sustained"]["end"],
                serde_json::json!(state.write_end),
            );
        } else {
            is(&json["sustained"], serde_json::Value::Null);
        }
        let end = state.end.as_ref().expect("an end");
        is(&json["end"]["on_drive"], serde_json::json!(end.on_drive));
        is(&json["end"]["written"], serde_json::json!(end.written));
    }
}

#[test]
fn csv_has_a_line_for_each_repeat_and_each_second() {
    for (name, loaded) in records() {
        let shared = shared(&loaded);
        let rows = parse(&csv(&shared, None));
        let (head, rows) = rows.split_first().expect("a head");
        let at = |column: &str| {
            let found = head.iter().position(|name| name == column);
            found.unwrap_or_else(|| panic!("{name} has no {column}"))
        };
        assert!(rows.iter().all(|row| row.len() == head.len()), "{name}");
        assert!(rows.iter().all(|row| row[at("fio_version")].contains('.')));
        let state = &loaded.state;
        let sum = |column: &str| -> u64 {
            let cells = rows.iter().map(|row| row[at(column)].parse::<u64>());
            cells.map(|cell| cell.expect("a number")).sum()
        };
        if name.contains("sustained") {
            assert_eq!(rows.len(), state.seconds.len() + state.gaps.len());
            assert_eq!(sum("bytes_per_second"), state.seconds.iter().sum::<u64>());
            let last = rows.last().expect("a second");
            assert_eq!(
                last[at("drive_wrote_bytes")],
                state.seconds.iter().sum::<u64>().to_string()
            );
        } else {
            let repeats = state.values.iter().flat_map(|value| &value.repeats);
            assert_eq!(rows.len(), repeats.clone().count(), "{name}");
            let bytes: u64 = repeats.map(|repeat| repeat.report.bytes).sum();
            assert_eq!(sum("measured_bytes"), bytes, "{name}");
        }
    }
}

/// After a gap whose bytes nobody knows, nobody knows how much was written either.
#[test]
fn the_seconds_of_csv_have_the_gaps() {
    let mut loaded = record("stick-sustained");
    let seconds = loaded.state.seconds.len();
    loaded.state.gaps = vec![
        Gap {
            after: 2,
            time: Duration::from_millis(2_500),
            bytes: Some(7),
        },
        Gap {
            after: 4,
            time: Duration::from_secs(3),
            bytes: None,
        },
    ];
    let first = loaded.state.seconds[..2].iter().sum::<u64>();
    let rows = parse(&csv(&shared(&loaded), None));
    assert_eq!(rows.len(), 1 + seconds + 2);
    let ends = |row: usize| rows[row][rows[row].len() - 6..].join(",");
    assert_eq!(
        ends(3),
        format!("2.000,4.500,,{},no,no", first + 7),
        "the first gap"
    );
    assert_eq!(ends(6), "6.500,9.500,,,no,no", "the second gap");
    assert!(ends(7).starts_with("9.500,10.500,") && ends(7).ends_with(",,yes,no"));
}

#[test]
fn a_test_without_a_value_or_an_end_is_not_shared() {
    let data = data();
    let computer = Computer::read(&machine(DRIVE).root(), data.path());
    let mut without_values = record("stick-quick");
    without_values.state.values.clear();
    without_values.state.seconds.clear();
    let mut without_end = record("stick-quick");
    without_end.state.end = None;
    for loaded in [&without_values, &without_end] {
        assert!(Shared::of(loaded, &computer).is_none());
    }
    assert!(Shared::of(&record("stick-quick"), &computer).is_some());
}

#[test]
fn an_end_before_the_last_step_is_said() {
    let mut loaded = record("stick-quick");
    let mut with = |how: How, is_damaged| {
        loaded.state.end.as_mut().expect("an end").how = how;
        loaded.is_damaged = is_damaged;
        shared(&loaded)
    };
    let stopped = with(How::Stopped, false);
    let [card, text, json, csv] = outputs(&stopped, None);
    assert!(card.starts_with("Quick test, stopped"), "{card}");
    assert!(text.contains(" · Quick test (stopped) · "), "{text}");
    assert!(json.contains("\"stopped\"") && csv.contains(",stopped,"));

    let failed = with(How::Failed(Failure::Unplugged), true);
    let [card, text, json, csv] = outputs(&failed, None);
    assert!(card.starts_with("Quick test, failed, damaged"), "{card}");
    let title = crate::words::share::failure(&failed).expect("a title");
    assert!(card.contains(&title) && text.contains(&title));
    assert!(json.contains("\"unplugged\"") && csv.contains(",failed,unplugged,yes,"));
}

/// The least certain value decides what is said of all of them.
#[test]
fn the_evidence_is_that_of_the_least_certain_value() {
    let mut loaded = record("stick-quick");
    let mut with = |trust: Trust| {
        loaded.state.values[1].repeats[0].check.trust = trust;
        loaded.results = loaded.state.results();
        shared(&loaded).evidence
    };
    assert_eq!(with(Trust::Verified), Evidence::Verified);
    assert_eq!(with(Trust::NotFromDrive), Evidence::FromMemory);
    let not = |why| Trust::NotVerified(why);
    assert_eq!(with(not(Unverified::NoDrive)), Evidence::NoDrive);
    assert_eq!(with(not(Unverified::NoCounters)), Evidence::NoCounters);
    assert_eq!(Evidence::Verified.glyph(), Glyph::Check);

    // A write that broke off was never checked at its end.
    let mut write = record("stick-sustained");
    write.state.end.as_mut().expect("an end").how = How::Failed(Failure::WriteError);
    assert_eq!(shared(&write).evidence, Evidence::NotChecked);
}

/// The card and the text name the workloads as the grid does.
#[test]
fn the_short_labels_say_that_there_is_one_thread() {
    let labels = ["SEQ1M Q8T1", "SEQ1M Q1T1", "RND4K Q32T1", "RND4K Q1T1"];
    let shared = shared(&record("stick-quick"));
    let card::Body::Table { rows, .. } = Card::of(&shared, None).body else {
        panic!("a table");
    };
    let on_card: Vec<&str> = rows.iter().map(|row| row.code.as_str()).collect();
    assert_eq!(on_card, labels);
    let text = text(&shared, None);
    for label in labels {
        let line = format!("  {label}");
        assert!(text.lines().any(|in_text| in_text == line), "{text}");
    }
}

/// What is not the drive's is struck through on the card, and has no number in the text.
#[test]
fn a_value_from_memory_is_never_given_as_one_of_the_drive() {
    let mut loaded = record("stick-quick");
    for repeat in &mut loaded.state.values[0].repeats {
        repeat.check.trust = Trust::NotFromDrive;
    }
    let shared = shared(&loaded);
    let card::Body::Table { rows, .. } = Card::of(&shared, None).body else {
        panic!("a table");
    };
    let cells = rows.iter().flat_map(|row| [&row.reading, &row.writing]);
    let struck: Vec<_> = cells.filter(|cell| cell.is_struck).collect();
    assert_eq!(struck.len(), 1);
    assert_eq!(struck[0].below, "Not from the drive");
    let text = text(&shared, None);
    assert_eq!(text.matches("not from drive").count(), 1, "{text}");
    assert!(!text.contains(&struck[0].speed), "{text}");
}

/// A test that was stopped in the middle of a round has fewer repeats of some values, and the card claims no more.
#[test]
fn the_card_claims_no_more_repeats_than_there_are() {
    let caption = |loaded: &Loaded| {
        let card::Body::Curve { caption, .. } = Card::of(&shared(loaded), None).body else {
            panic!("a curve");
        };
        caption
    };
    let keep = |loaded: &mut Loaded, from: usize, repeats: usize| {
        for value in &mut loaded.state.values[from..] {
            value.repeats.truncate(repeats);
        }
    };
    let mut blocks = record("hdd-blocks");
    let whole = caption(&blocks);
    assert!(
        whole.starts_with("Median of 3 repeats at 13 block sizes, "),
        "{whole}"
    );
    keep(&mut blocks, 4, 2);
    let uneven = caption(&blocks);
    assert!(
        uneven.starts_with("Median of 2 to 3 repeats at 13 block sizes, "),
        "{uneven}"
    );
    keep(&mut blocks, 0, 1);
    let once = caption(&blocks);
    assert!(
        once.starts_with("Speeds of 1 repeat at 13 block sizes, "),
        "{once}"
    );
    let size = blocks.state.values[0].id.shape.block_size;
    blocks
        .state
        .values
        .retain(|value| value.id.shape.block_size == size);
    let one_size = caption(&blocks);
    assert!(
        one_size.starts_with("Speeds of 1 repeat at 1 block size, "),
        "{one_size}"
    );

    // On Btrfs ordinary files are measured beside what the drive can do.
    let mut quick = record("stick-quick");
    let writing = |value: &&Value| value.id.direction == Direction::Writing;
    let mut normal = quick.state.values.iter().find(writing).cloned();
    let normal_value = normal.as_mut().expect("a value");
    normal_value.id.folder = Folder::NormalFiles;
    let shape = normal_value.id.shape;
    let below = |quick: &mut Loaded, normal: &Value, repeats: usize| {
        let mut normal = normal.clone();
        normal.repeats.truncate(repeats);
        let id = normal.id;
        quick.state.values.retain(|value| value.id != id);
        quick.state.values.push(normal);
        let card::Body::Table { rows, .. } = Card::of(&shared(quick), None).body else {
            panic!("a table");
        };
        let code = crate::words::share::code(shape);
        let row = rows.into_iter().find(|row| row.code == code);
        row.expect("the workload").writing.below
    };
    let all = below(&mut quick, normal_value, 5);
    assert!(
        all.starts_with("Normal files ") && !all.contains('('),
        "{all}"
    );
    let fewer = below(&mut quick, normal_value, 3);
    assert!(fewer.ends_with(" (3 of 5)"), "{fewer}");
}

/// The columns of the text are as wide as their longest cell and two spaces, and no line ends with a space.
#[test]
fn the_columns_of_the_text_are_even() {
    for (name, loaded) in records() {
        let text = text(&shared(&loaded), None);
        assert!(
            !text.lines().any(|line| line.ends_with(' ')),
            "{name}:\n{text}"
        );
        let head = text.lines().find(|line| line.ends_with("  Writing"));
        assert_eq!(head.is_none(), name.contains("sustained"), "{name}");
        let Some(head) = head else { continue };
        let width = head.chars().count();
        let rows = text.lines().skip_while(|line| *line != head).skip(1);
        for row in rows.take_while(|row| !row.is_empty() && !row.starts_with("Only ")) {
            let length = row.chars().count();
            assert!(length == width || row.starts_with("  "), "{name}: {row}");
        }
    }
}

#[test]
fn the_files_are_named_after_the_test_and_its_day() {
    let quick = shared(&record("stick-quick"));
    let day = crate::words::place::iso_day(quick.started_ms).expect("a day");
    assert_eq!(file_stem(&quick), format!("podokes-{day}-quick-test"));
    assert_eq!(day.len(), "2026-03-14".len());
    assert!(file_stem(&shared(&record("hdd-blocks"))).ends_with("-block-sizes"));
    assert!(file_stem(&shared(&record("hdd-sustained"))).ends_with("-sustained-write"));
}
