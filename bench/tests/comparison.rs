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

//! Whether two runs may be compared: each reason beside a pair that differs in nothing else, and the rounds of
//! spike 4 (`testdata/runs/rounds.json`).

#![expect(
    clippy::unwrap_used,
    reason = "a helper has no #[test], and its failure is the test's"
)]

use std::{collections::BTreeMap, fs, path::Path};

use bench::{
    analysis::{
        Comparable, ComparedValue, RunReason, Summary, Tally, ValueReason, Verdict, compare,
    },
    event::{Failure, How},
    fio::Engine,
    record::{Loaded, PORTAL, load_from},
    schedule::{Folder, Work},
    state::{Direction, Value},
    test::{Directions, FileSize, FileSizeSetting, Kind, Quick, Rounds, Workload, Workloads},
    verify::{Trust, Unverified},
};

/// The real record `name`.
fn loaded(name: &str) -> Loaded {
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
    load_from(&directory).unwrap()
}

/// The quiet test of the SATA SSD, which has three rounds, with two of them once more.
fn quiet() -> Loaded {
    let mut run = loaded("sata-quiet");
    quick(&mut run).rounds = Rounds::default();
    for value in &mut run.state.values {
        value.repeats.extend_from_within(..2);
    }
    run
}

/// What comes of the quiet test of the SATA SSD and of itself, once `change` has changed it. The two are looked at
/// both ways round, and a reason is the same.
fn changed(change: impl FnOnce(&mut Loaded)) -> Result<Vec<ComparedValue>, RunReason> {
    let reference = quiet();
    let mut other = reference.clone();
    change(&mut other);
    let (reference, other) = (Comparable::of(&reference), Comparable::of(&other));
    let (there, back) = (reference.compare(&other), other.compare(&reference));
    match (&there, &back) {
        (Ok(there), Ok(back)) => {
            let reasons = |values: &[ComparedValue]| {
                let reason = |value: &ComparedValue| (value.id, value.outcome.err());
                values.iter().map(reason).collect::<Vec<_>>()
            };
            assert_eq!(reasons(there), reasons(back));
        }
        (Err(RunReason::FileSizes(own, others)), Err(back)) => {
            assert_eq!(*back, RunReason::FileSizes(*others, *own));
        }
        (Err(there), Err(back)) => assert_eq!(there, back),
        (Ok(_), Err(_)) | (Err(_), Ok(_)) => panic!("{there:?} and {back:?}"),
    }
    there
}

type Change = fn(&mut Loaded);

fn quick(loaded: &mut Loaded) -> &mut Quick {
    match &mut loaded.info.test.kind {
        Kind::Quick(quick) => quick,
        Kind::BlockSizes | Kind::SustainedWrite(_) => panic!("no quick test"),
    }
}

fn end(loaded: &mut Loaded, how: How) {
    loaded.state.end.as_mut().unwrap().how = how;
}

fn go_through(loaded: &mut Loaded, folder: &str) {
    PORTAL.clone_into(&mut loaded.info.place.file_system);
    folder.clone_into(&mut loaded.info.place.path);
}

#[test]
fn a_run_and_itself_do_not_differ() {
    let values = changed(|_| {}).expect("they can be compared");
    let shapes: Vec<_> = values.iter().map(|value| value.id.shape).collect();
    let of_table: Vec<_> = Workload::ALL
        .into_iter()
        .flat_map(|workload| [workload.shape(); 2])
        .collect();
    assert_eq!(shapes, of_table);
    let same = Tally {
        same: 8,
        ..Tally::default()
    };
    assert_eq!((Tally::of(&values), same.all()), (same, 8));
}

#[test]
fn a_reason_for_the_whole_run_is_the_first_that_holds() {
    // Each run has what those before it have too, so that the order shows.
    let steps: [(Change, RunReason); 10] = [
        (
            |run| go_through(run, "/run/user/1000/doc/1/one"),
            RunReason::OneIndirect,
        ),
        (
            |run| quick(run).directions = Directions::ReadingOnly,
            RunReason::ReadingOnly,
        ),
        (
            |run| quick(run).rounds = Rounds::new(3).unwrap(),
            RunReason::Repeats,
        ),
        (
            |run| {
                run.state.file_size = None;
                quick(run).file_size = FileSizeSetting::Fixed(FileSize::Mib256);
            },
            RunReason::FileSizes(FileSize::Gib1, FileSize::Mib256),
        ),
        (|run| end(run, How::LimitReached), RunReason::AtLimit),
        (
            |run| end(run, How::Failed(Failure::ReadError)),
            RunReason::Failed,
        ),
        (|run| run.state.end = None, RunReason::Failed),
        (
            |run| run.state.end = quiet().state.end,
            RunReason::FileSizes(FileSize::Gib1, FileSize::Mib256),
        ),
        (|run| run.is_damaged = true, RunReason::Damaged),
        (
            |run| run.info.test.kind = Kind::BlockSizes,
            RunReason::Kinds,
        ),
    ];
    for (number, (alone, reason)) in steps.iter().enumerate() {
        let together = changed(|run| {
            for (change, _) in &steps[..=number] {
                change(run);
            }
        });
        assert_eq!(together, Err(*reason), "{number}");
        // The one that takes a reason back has none of its own.
        if number != 7 {
            assert_eq!(changed(alone), Err(*reason), "{number} alone");
        }
    }
    assert_eq!(
        changed(|run| end(run, How::Stopped)),
        Err(RunReason::Stopped)
    );
}

#[test]
fn a_folder_reached_indirectly_is_compared_with_itself_only() {
    let through = |folder: &str| {
        let mut run = quiet();
        go_through(&mut run, folder);
        Comparable::of(&run)
    };
    let one = through("/run/user/1000/doc/1/one");
    assert_eq!(one.compare(&one).map(|values| values.len()), Ok(8));
    assert_eq!(
        one.compare(&through("/run/user/1000/doc/2/other")),
        Err(RunReason::OtherIndirect)
    );
}

/// The value of `loaded` that the tests change, writing small pieces.
fn value(loaded: &mut Loaded) -> &mut Value {
    let is_meant = |value: &&mut Value| {
        value.id.folder == Folder::Drive
            && value.id.direction == Direction::Writing
            && value.id.shape == Workload::SmallMany.shape()
    };
    loaded.state.values.iter_mut().find(is_meant).unwrap()
}

#[test]
fn a_reason_for_one_value_leaves_the_others() {
    let cases: [(Change, Option<ValueReason>); 9] = [
        (
            |run| {
                let id = value(run).id;
                run.state.values.retain(|value| value.id != id);
            },
            Some(ValueReason::NotMeasured),
        ),
        // One repeat from memory is enough.
        (
            |run| value(run).repeats[2].check.trust = Trust::NotFromDrive,
            Some(ValueReason::NotFromDrive),
        ),
        (
            |run| {
                value(run).repeats.pop();
            },
            Some(ValueReason::FewerRepeats(5)),
        ),
        (
            |run| {
                for repeat in &mut value(run).repeats {
                    repeat.engine = Engine::Libaio;
                }
            },
            Some(ValueReason::OtherWay),
        ),
        (
            |run| value(run).repeats[4].engine = Engine::Libaio,
            Some(ValueReason::OtherWay),
        ),
        (
            |run| {
                for repeat in &mut value(run).repeats {
                    if let Work::Write { amount, .. } = &mut repeat.job.work {
                        *amount /= 2;
                    }
                }
            },
            Some(ValueReason::OtherWay),
        ),
        (
            |run| {
                for repeat in &mut value(run).repeats {
                    repeat.job.file_bytes /= 2;
                }
            },
            Some(ValueReason::OtherWay),
        ),
        // What could not be verified can still be compared.
        (
            |run| {
                for repeat in &mut value(run).repeats {
                    repeat.check.trust = Trust::NotVerified(Unverified::NoCounters);
                }
            },
            None,
        ),
        // The settings say how the size came about, and not which one it was.
        (
            |run| {
                run.state.file_size = None;
                quick(run).file_size = FileSizeSetting::Fixed(FileSize::Gib1);
            },
            None,
        ),
    ];
    for (number, (change, reason)) in cases.into_iter().enumerate() {
        let values = changed(change).expect("they can be compared");
        assert_eq!(values.len(), 8, "{number}");
        let reasons: Vec<ValueReason> = values
            .iter()
            .filter_map(|value| value.outcome.err())
            .collect();
        assert_eq!(reasons, Vec::from_iter(reason), "{number}");
    }
}

#[test]
fn what_neither_run_measured_is_left_out() {
    let mut one = quiet();
    quick(&mut one).workloads = Workloads::One(Workload::SmallMany);
    one.state
        .values
        .retain(|value| value.id.shape == Workload::SmallMany.shape());
    let whole = Comparable::of(&quiet());
    let one = Comparable::of(&one);
    assert_eq!(one.compare(&one).map(|values| values.len()), Ok(2));
    let tally = whole.compare(&one).map(|values| Tally::of(&values));
    let expected = Tally {
        same: 2,
        not_comparable: 6,
        ..Tally::default()
    };
    assert_eq!(tally, Ok(expected));

    let mut reading = quiet();
    quick(&mut reading).directions = Directions::ReadingOnly;
    reading
        .state
        .values
        .retain(|value| value.id.direction == Direction::Reading);
    let reading = Comparable::of(&reading);
    assert_eq!(reading.compare(&reading).map(|values| values.len()), Ok(4));
}

/// The other tests are laid over each other, and nothing is called faster.
#[test]
fn curves_have_no_verdict() {
    for name in ["stick-blocks", "stick-sustained"] {
        let run = Comparable::of(&loaded(name));
        assert_eq!(run.compare(&run), Ok(Vec::new()), "{name}");
    }
}

/// A quick test with the values that `rows` has for each of its own, at `percent` of them.
fn with_rounds(rows: &BTreeMap<String, Vec<u64>>, which: usize, percent: u64) -> Loaded {
    let mut run = quiet();
    for value in &mut run.state.values {
        let (order, size) = if value.id.shape.block_size > 4096 {
            ("seq", "1m")
        } else {
            ("rnd", "4k")
        };
        let what = match value.id.direction {
            Direction::Reading => "read",
            Direction::Writing => "write",
        };
        let row = &rows[&format!("{order}-{what}-{size}-q{}", value.id.shape.depth)];
        assert_eq!((row.len(), value.repeats.len()), (10, 5));
        for (repeat, speed) in value
            .repeats
            .iter_mut()
            .zip(row.iter().skip(which).step_by(2))
        {
            repeat.report.bytes_per_second = speed / 100 * percent;
        }
    }
    run
}

/// Every other round of ten is one test, and the rest another one.
#[test]
fn the_rounds_of_spike_4_get_the_verdicts_of_its_rule() {
    let rounds: BTreeMap<String, BTreeMap<String, Vec<u64>>> =
        serde_json::from_str(include_str!("testdata/runs/rounds.json")).unwrap();
    for (laptop, rows) in &rounds {
        let first = with_rounds(rows, 0, 100);
        for percent in [100, 90, 70, 130] {
            let second = with_rounds(rows, 1, percent);
            let compared = Comparable::of(&first).compare(&Comparable::of(&second));
            let compared = compared.expect("they can be compared");
            for value in &compared {
                let summary = |run: &Loaded| -> Summary {
                    let mut values = run.state.values.iter();
                    let its = values.find(|other| other.id == value.id).unwrap();
                    its.summary().unwrap()
                };
                let rule = compare(&summary(&first), &summary(&second));
                assert_eq!(value.outcome, Ok(rule), "{laptop} {percent}");
            }
            let tally = Tally::of(&compared);
            assert_eq!((tally.all(), tally.not_comparable), (8, 0));
            match percent {
                100 => assert_eq!(tally.same, 8, "{laptop}"),
                130 => assert!(
                    tally.faster >= 1 && tally.slower == 0,
                    "{laptop}: {tally:?}"
                ),
                _ => assert!(
                    tally.slower >= 1 && tally.faster == 0,
                    "{laptop}: {tally:?}"
                ),
            }
            let steady = compared[0].outcome.map(|comparison| comparison.verdict);
            let expected = match percent {
                100 => Verdict::NoMeaningfulDifference,
                130 => Verdict::Faster,
                _ => Verdict::Slower,
            };
            assert_eq!(steady, Ok(expected), "{laptop} {percent}");
        }
    }
}
