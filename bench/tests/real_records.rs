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

//! The records of real runs of M2, task 8, without their private values (`testdata/records`): each
//! loads, replays to the results it wrote, and shows what was measured on that drive. They are also
//! the evidence of the thresholds in docs/internal/research/README.md.

#![expect(
    clippy::unwrap_used,
    reason = "a helper has no #[test], and its failure is the test's"
)]

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use bench::{
    analysis::Course,
    estimate::Speeds,
    event::{EndedBy, Failure, How},
    record::{Loaded, RunInfo, Status, load_from},
    schedule::{DriveCounters, FioVersion, PlaceFacts, Schedule},
    speed::Speed,
    state::{Coverage, Direction, ValueResult},
    test::{Access, Kind},
    verify::Trust,
};
use machine::Reading;
use serde_json::Value;

fn records() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/testdata/records")
}

fn names() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(records())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// The record `name`, loaded from a folder that has the name of its run, as the history keeps it.
fn loaded(name: &str) -> Loaded {
    loaded_with(name, |_| ())
}

/// The same, once `change` has changed the copy in that folder.
fn loaded_with(name: &str, change: impl Fn(&Path)) -> Loaded {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/testdata/records")
        .join(name);
    let run: serde_json::Value =
        serde_json::from_slice(&fs::read(source.join("run.json")).unwrap()).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let directory = dir.path().join(run["id"].as_str().unwrap());
    fs::create_dir(&directory).unwrap();
    for file in fs::read_dir(&source).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), directory.join(file.file_name())).unwrap();
    }
    change(&directory);
    let loaded = load_from(&directory).unwrap();
    assert_eq!(loaded.status, Status::Ended, "{name}");
    assert!(!loaded.is_damaged, "{name}");
    assert_eq!(loaded.results, loaded.state.results(), "{name}");
    loaded
}

fn how(loaded: &Loaded) -> How {
    loaded.state.end.as_ref().unwrap().how.clone()
}

fn all(values: &[ValueResult], is_meant: impl Fn(&ValueResult) -> bool) -> bool {
    !values.is_empty() && values.iter().all(is_meant)
}

#[test]
fn quiet_quick_tests_are_verified_and_unremarkable() {
    for name in ["sata-quiet", "stick-quick", "hdd-quick"] {
        let loaded = loaded(name);
        assert_eq!(how(&loaded), How::Finished, "{name}");
        let values = &loaded.results.values;
        assert_eq!(values.len(), 8, "{name}");
        assert!(
            all(values, |value| value.trust == Trust::Verified),
            "{name}"
        );
        assert!(
            all(values, |value| !value.other_activity && !value.varied_a_lot),
            "{name}"
        );
    }
}

#[test]
fn another_program_writing_50_mb_s_marks_every_value() {
    let loaded = loaded("sata-busy-50mbs");
    assert!(all(&loaded.results.values, |value| value.other_activity));
}

#[test]
fn on_a_hard_disk_5_mb_s_of_other_writes_mark_only_small_pieces() {
    // The gap the research decisions record: the sequential values are about 5 % lower, unmarked.
    let loaded = loaded("hdd-busy-5mbs");
    for value in &loaded.results.values {
        assert_eq!(
            value.other_activity,
            value.id.shape.access == Access::Random,
            "{value:?}"
        );
    }
}

#[test]
fn the_sustained_writes_of_a_stick_and_a_hard_disk_neither_drop_nor_swing() {
    for name in ["stick-sustained", "hdd-sustained"] {
        let loaded = loaded(name);
        assert_eq!(how(&loaded), How::Finished, "{name}");
        let sustained = loaded.results.sustained.unwrap();
        assert_eq!(sustained.course, Some(Course::NoDrop), "{name}");
        // They have format 1, which does not say whether the counters were followed all the time.
        assert_eq!(loaded.state.coverage, Coverage::NotRecorded, "{name}");
        assert_eq!(sustained.end.unwrap().by, EndedBy::Time, "{name}");
        assert!(!sustained.is_uneven, "{name}");
        assert_eq!(sustained.seconds, 120, "{name}");
    }
}

/// The runner of format 1 shared out what was counted after an outage: it told all its seconds at once.
#[test]
fn seconds_that_came_at_once_in_an_old_record_have_no_course() {
    let with = |shared: usize| {
        loaded_with("stick-sustained", |directory| {
            let path = directory.join("journal.jsonl");
            let journal = fs::read_to_string(&path).unwrap();
            let mut at = Value::Null;
            let mut seconds = 0;
            let mut changed = String::new();
            for line in journal.lines() {
                let mut event: Value = serde_json::from_str(line).unwrap();
                if event["kind"].get("second").is_some() {
                    seconds += 1;
                    if seconds == 50 {
                        at = event["at"].clone();
                    } else if (50..50 + shared).contains(&seconds) {
                        event["at"] = at.clone();
                    }
                }
                changed.push_str(&event.to_string());
                changed.push('\n');
            }
            fs::write(path, changed).unwrap();
        })
    };
    // The control: the journal is written again as it was.
    let whole = with(1);
    assert_eq!(whole.state.coverage, Coverage::NotRecorded);
    assert_eq!(
        whole.results.sustained.unwrap().course,
        Some(Course::NoDrop)
    );
    let outage = with(5);
    assert_eq!(outage.state.coverage, Coverage::WithGap);
    let sustained = outage.results.sustained.unwrap();
    assert_eq!((sustained.course, sustained.seconds), (None, 120));
}

/// In a place without counters a sustained write of format 1 ran all the same, and nothing followed it.
#[test]
fn an_old_record_without_a_second_has_no_course() {
    let loaded = loaded_with("stick-sustained", |directory| {
        let path = directory.join("journal.jsonl");
        let journal = fs::read_to_string(&path).unwrap();
        let without: Vec<&str> = journal
            .split_inclusive('\n')
            .filter(|line| !line.contains("\"second\""))
            .collect();
        assert_eq!(journal.lines().count(), without.len() + 120);
        fs::write(path, without.concat()).unwrap();
        let path = directory.join("result.json");
        let mut result: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        result["results"]["sustained"] = Value::Null;
        fs::write(path, result.to_string()).unwrap();
    });
    assert_eq!(how(&loaded), How::Finished);
    assert_eq!(loaded.state.coverage, Coverage::NotFollowed);
    assert_eq!(loaded.results.values.len(), 1);
    let sustained = loaded.results.sustained.unwrap();
    assert_eq!((sustained.course, sustained.seconds), (None, 0));
    assert_eq!(sustained.end.unwrap().by, EndedBy::Time);
}

#[test]
fn an_unplugged_stick_ends_the_run_and_keeps_the_values_before() {
    let loaded = loaded("stick-unplugged");
    assert_eq!(how(&loaded), How::Failed(Failure::Unplugged));
    let values = &loaded.results.values;
    assert_eq!(values.len(), 5);
    assert!(all(values, |value| value.trust == Trust::Verified));
    assert!(
        values
            .iter()
            .any(|value| value.id.direction == Direction::Writing)
    );
    assert!(loaded.state.end.unwrap().on_drive.is_none());
}

#[test]
fn every_record_loads_and_replays() {
    let names = names();
    assert_eq!(names.len(), 19);
    for name in names {
        loaded(&name);
    }
}

/// What a record of the repository must not hold, found in `text`: a UUID or the volume serial of
/// FAT, a path of a home or of a mount, the hash of a serial number.
fn private(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let hex = |range: std::ops::Range<usize>| {
        bytes
            .get(range)
            .is_some_and(|part| part.iter().all(u8::is_ascii_hexdigit))
    };
    let mut found = Vec::new();
    for start in 0..bytes.len() {
        let dash = |at: usize| bytes.get(start + at) == Some(&b'-');
        let is_uuid = hex(start..start + 8)
            && dash(8)
            && hex(start + 9..start + 13)
            && dash(13)
            && hex(start + 14..start + 18);
        let is_serial = (start == 0 || !bytes[start - 1].is_ascii_alphanumeric())
            && hex(start..start + 4)
            && dash(4)
            && hex(start + 5..start + 9)
            && bytes
                .get(start + 9)
                .is_none_or(|after| !after.is_ascii_alphanumeric());
        if is_uuid || is_serial {
            found.push(text[start..start + 9].to_owned());
        }
    }
    for path in ["/home/", "/run/media/", "/.var/app/", "\"serial_hash\": \""] {
        if text.contains(path) {
            found.push(path.to_owned());
        }
    }
    found
}

#[test]
fn no_record_holds_a_private_value() {
    for name in names() {
        for file in fs::read_dir(records().join(&name)).unwrap() {
            let file = file.unwrap().path();
            let text = fs::read_to_string(&file).unwrap();
            assert_eq!(private(&text), Vec::<String>::new(), "{}", file.display());
        }
    }
    // The control: what the redaction removes is found.
    for planted in [
        r#""file_system": "2c5e9a1f-7b3d-4e8a-9f0c-1d2e3f4a5b6c""#,
        r#""file_system": "4A3B-9C1D""#,
        r#""path": "/run/media/someone/STICK""#,
        r#""path": "/home/someone/.var/app/com.leinardi.Podokes.Devel/data""#,
        r#""serial_hash": "3f1a""#,
    ] {
        assert!(!private(planted).is_empty(), "{planted}");
    }
    assert_eq!(
        private(r#""label": "SD-EXT4", "speed": 1234-5678"#).len(),
        1
    );
}

#[test]
fn block_sizes_on_a_stick_and_a_hard_disk_are_all_verified() {
    for name in ["stick-blocks", "hdd-blocks"] {
        let loaded = loaded(name);
        assert_eq!(how(&loaded), How::Finished, "{name}");
        let values = &loaded.results.values;
        assert_eq!(values.len(), 26, "{name}");
        assert!(
            all(values, |value| value.trust == Trust::Verified),
            "{name}"
        );
    }
}

#[test]
fn a_busy_processor_is_no_remark_but_costs_small_pieces() {
    let quiet = loaded("sata-quiet").results.values;
    let half = loaded("sata-processor-50").results.values;
    let full = loaded("sata-processor-100").results.values;
    for values in [&half, &full] {
        assert!(all(values, |value| value.trust == Trust::Verified));
        assert!(all(values, |value| !value.other_activity));
    }
    // At half the values stay within 5 %; fully busy, random writes at depth 32 lose a third.
    let median = |values: &[ValueResult], index: usize| values[index].summary.median;
    for index in 0..quiet.len() {
        let (quiet, half) = (median(&quiet, index), median(&half, index));
        assert!(half.abs_diff(quiet) * 20 < quiet, "{index}: {quiet} {half}");
    }
    let random_writes = quiet
        .iter()
        .position(|value| {
            value.id.shape.access == Access::Random
                && value.id.shape.depth == 32
                && value.id.direction == Direction::Writing
        })
        .unwrap();
    assert!(median(&full, random_writes) * 10 < median(&quiet, random_writes) * 7);
}

/// The estimate of the run in the record `name` at its start, once the speed of its first test file
/// is known, and the time it took.
fn estimate(name: &str) -> (Duration, Duration, Duration) {
    let directory = records().join(name);
    let info: RunInfo =
        serde_json::from_slice(&fs::read(directory.join("run.json")).unwrap()).unwrap();
    let journal = fs::read_to_string(directory.join("journal.jsonl")).unwrap();
    let events: Vec<Value> = journal
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let time = |value: &Value| {
        Duration::new(
            value["secs"].as_u64().unwrap(),
            u32::try_from(value["nanos"].as_u64().unwrap()).unwrap(),
        )
    };
    let file = events
        .iter()
        .find_map(|event| event["kind"].get("file_written"))
        .unwrap();
    let speed = Speed::of(file["bytes"].as_u64().unwrap(), time(&file["time"])).unwrap();
    let took = events
        .iter()
        .find_map(|event| event["kind"].get("ended"))
        .map(|end| time(&end["after"]))
        .unwrap();
    let bytes = |reading: &Reading<u64>| reading.value().copied().unwrap_or(0);
    let facts = PlaceFacts {
        file_system: info.place.file_system.clone(),
        total_bytes: bytes(&info.place.total_bytes),
        free_bytes: bytes(&info.place.free_bytes),
        drive_bytes: info
            .drive
            .as_ref()
            .and_then(|drive| drive.size.value().copied()),
        obstacle: None,
        counters: DriveCounters::Readable,
    };
    let version = FioVersion {
        major: 3,
        minor: 43,
    };
    let estimate = Schedule::new(info.test, &facts, Some(version))
        .unwrap()
        .settle(speed)
        .estimate(&Speeds::new(speed));
    (estimate.shortest, estimate.longest, took)
}

#[test]
fn the_estimates_bracket_the_real_runs() {
    let second = Duration::from_secs(1);
    let mut inside = 0;
    let mut runs = 0;
    for name in names() {
        let loaded = loaded(&name);
        if how(&loaded) != How::Finished || matches!(loaded.info.test.kind, Kind::SustainedWrite(_))
        {
            continue;
        }
        runs += 1;
        let (shortest, longest, took) = estimate(&name);
        // Another program, or 64 MiB files on a hard disk, can take a little longer than the
        // longest; a slow first file makes the shortest too long.
        assert!(
            took <= longest + 4 * second,
            "{name}: {took:?} > {longest:?}"
        );
        assert!(
            took + 12 * second >= shortest,
            "{name}: {took:?} < {shortest:?}"
        );
        if (shortest..=longest).contains(&took) {
            inside += 1;
        }
    }
    assert_eq!((inside, runs), (11, 16));
}
