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

//! The record of a run: what it holds, what a crash leaves of it, and what is read back.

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
    event::{End, EventKind, Failure, How, Leftover, LimitKept, Measurement, RunEvent, Written},
    file::RunId,
    fio::{Engine, Report},
    limit::{Kept, RunLimit},
    lock::ActiveRun,
    record::{
        ChangeError, Changes, DriveInfo, FORMAT, LoadError, PlaceInfo, Recorder, RunInfo, Runs,
        Status, Timing, Versions, load_from, prune,
    },
    schedule::{Action, FioVersion, Folder, Job, Step, Work},
    state::{Phase, RunState},
    test::{Kind, MIB, Quick, SustainedWrite, Test, Workload},
    verify::{Check, Counted, Trust, Unverified},
};
use machine::{
    Fakes, Root, Space,
    counters::Counters,
    drives::{self, IdentityKey},
    identity::Identity,
    inventory::{Inventory, Words},
    places,
    test_util::Tree,
};
use tempfile::TempDir;

const SECOND: Duration = Duration::from_secs(1);
const NVME: &str = "/sys/devices/pci0000:00/0000:00:01.1/0000:01:00.0/nvme/nvme0/nvme0n1";
const SERIAL: &str = "S7KGNX0W123456";
const WWID: &str = "eui.0025384541a1b2c3";

/// A computer with one drive, which has serial numbers, and a filesystem on it.
fn tree() -> Tree {
    let tree = Tree::new();
    let below = NVME.trim_start_matches("/sys/");
    tree.file(&format!("{NVME}/dev"), "259:0\n")
        .link("/sys/class/block/nvme0n1", &format!("../../{below}"))
        .link("/sys/dev/block/259:0", &format!("../../{below}"))
        .link("/sys/block/nvme0n1", &format!("../{below}"))
        .file(&format!("{NVME}/size"), "2048\n")
        .file(&format!("{NVME}/removable"), "0\n")
        .file(&format!("{NVME}/queue/rotational"), "0\n")
        .file(&format!("{NVME}/wwid"), format!("{WWID}\n"))
        .dir(&format!("{NVME}/slaves"))
        .dir(&format!("{NVME}/holders"))
        .link(&format!("{NVME}/device"), "../../nvme0")
        .file(
            &format!("{NVME}/../model"),
            "Samsung SSD 990 PRO 1TB                 \n",
        )
        .file(&format!("{NVME}/../serial"), format!("{SERIAL}      \n"));
    tree
}

fn root(tree: &Tree) -> Root {
    let space = Space {
        total: 1 << 40,
        free: 1 << 39,
        available: 1 << 38,
        read_only: false,
    };
    let line = "40 1 259:0 / /mnt/disk rw - ext4 /dev/nvme0n1 rw\n";
    let fakes = Fakes::new()
        .fresh("/proc/self/mountinfo", [Ok(line)])
        .mount_ids("/mnt/disk", [Ok(40)])
        .space("/mnt/disk", [Ok(space)])
        .writable("/mnt/disk", [Ok(true)]);
    Root::live_with(tree.path(), fakes)
}

fn info(test: Kind, started_unix_ms: u64) -> RunInfo {
    let tree = tree();
    let root = root(&tree);
    let places = places::read(&root, "/none");
    let place = places
        .value()
        .and_then(|places| places.iter().find(|place| place.path == "/mnt/disk"))
        .unwrap();
    let drives = drives::read(&root);
    let drive = &drives.value().unwrap()[0];
    let key = IdentityKey::new([7; 32]);
    let test = Test {
        kind: test,
        limit: RunLimit::new(4096 * MIB, 30 * SECOND),
    };
    RunInfo::new(
        RunId::random().unwrap(),
        started_unix_ms,
        test,
        PlaceInfo::new(place, place.mount.value().unwrap()),
        Some(DriveInfo::new(drive, Some(&key))),
        Versions {
            podokes: "0.0.0".to_owned(),
            fio: Some(FioVersion {
                major: 3,
                minor: 43,
            }),
            kernel: Some("7.0.0".to_owned()),
        },
    )
}

fn step(number: usize, action: Action) -> EventKind {
    EventKind::Step {
        number,
        step: Step { round: 1, action },
    }
}

const fn counters(bytes: u64) -> Counters {
    Counters {
        read_bytes: bytes,
        written_bytes: bytes / 3,
        busy_milliseconds: 1234,
    }
}

/// A job with the real answer of fio about it.
fn measured(counted: Result<Counted, Unverified>, speed: u64) -> (Job, EventKind) {
    let job = Job {
        folder: Folder::Drive,
        shape: Workload::SmallMany.shape(),
        file_bytes: 64 * MIB,
        work: Work::Write {
            amount: Workload::SmallMany.write_amount(),
            at_most: 5 * SECOND,
        },
    };
    let answer = include_str!("testdata/answers/fio-3.43-write.out");
    let report = Report {
        bytes_per_second: speed,
        ..Report::parse(answer.as_bytes(), &job, Engine::Libaio).unwrap()
    };
    let check = Check::of(&job, &report, counted);
    let measurement = Measurement {
        round: 1,
        job,
        engine: Engine::Libaio,
        report,
        counted,
        check,
    };
    (job, EventKind::Measured(Box::new(measurement)))
}

fn ended(how: How) -> EventKind {
    EventKind::Ended(End {
        how,
        after: Duration::new(9, 123_456_789),
        written: Written {
            bytes: 320 * MIB,
            is_incomplete: false,
        },
        limit: Some(LimitKept {
            bytes: Kept::Yes,
            late: Some(Duration::from_millis(7)),
        }),
        on_drive: Some(counters(400 * MIB)),
    })
}

/// A run with two repeats, one of which cannot be verified, and a few seconds of a sustained write.
fn events(how: How) -> Vec<RunEvent> {
    let counted = Counted {
        moved: counters(500 * MIB),
        elapsed: Duration::new(1, 987_654_321),
    };
    let (job, first) = measured(Ok(counted), 283_999_999);
    let (_, second) = measured(Err(Unverified::NoCounters), 271_234_567);
    let write = Action::WriteFile {
        folder: Folder::Drive,
        bytes: 64 * MIB,
    };
    [
        step(0, write),
        EventKind::Live(Some(1_500_000_000)),
        EventKind::SizeSettled(bench::test::FileSize::Mib64),
        EventKind::FileWritten {
            folder: Folder::Drive,
            bytes: 64 * MIB,
            time: Duration::from_nanos(43_210_987),
        },
        step(1, Action::Run(job)),
        EventKind::Live(Some(280_000_000)),
        EventKind::Live(Some(281_000_000)),
        first,
        step(2, Action::Run(job)),
        EventKind::Second(270_000_001),
        EventKind::Second(270_000_002),
        second,
        EventKind::Stopping,
        EventKind::CleaningUp,
        EventKind::CleanedUp(Leftover::None),
        ended(how),
    ]
    .into_iter()
    .enumerate()
    .map(|(at, kind)| RunEvent {
        at: Duration::from_nanos(333_333_333) * u32::try_from(at).unwrap(),
        kind,
    })
    .collect()
}

/// Records `events` in `runs`: the state the run had, and its record.
fn record(runs: &Path, info: &RunInfo, events: &[RunEvent]) -> (RunState, PathBuf) {
    let mut recorder = Recorder::create(runs, info, Timing::Always).unwrap();
    for event in events {
        recorder.record(event).unwrap();
    }
    let (state, kept) = recorder.finish();
    (state, kept.unwrap().unwrap())
}

fn runs() -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let runs = dir.path().join("podokes/runs");
    (dir, runs)
}

#[test]
fn a_record_gives_the_state_the_run_had() {
    let (_dir, runs) = runs();
    for how in [
        How::Finished,
        How::Stopped,
        How::LimitReached,
        How::Failed(Failure::Unplugged),
        How::Failed(Failure::FioFailed("bad option".to_owned())),
    ] {
        let info = info(Kind::Quick(Quick::default()), 1);
        let (state, directory) = record(&runs, &info, &events(how.clone()));
        assert_eq!(state.phase, Phase::Over);
        assert_eq!(state.values.len(), 1);
        assert_eq!(state.values[0].repeats.len(), 2);
        assert_eq!(state.seconds.len(), 2);
        assert_eq!(state.written, 64 * MIB + 2 * 128 * MIB);
        let loaded = load_from(&directory).unwrap();
        assert_eq!(loaded.info, info);
        assert_eq!(loaded.status, Status::Ended);
        assert_eq!(loaded.state, state);
        assert_eq!(loaded.state.results(), state.results());
        assert_eq!(loaded.state.end.unwrap().how, how);
    }
    for kind in [
        Kind::BlockSizes,
        Kind::SustainedWrite(SustainedWrite::default()),
    ] {
        let info = info(kind, 1);
        let (_, directory) = record(&runs, &info, &events(How::Finished));
        assert_eq!(load_from(&directory).unwrap().info, info);
    }
}

#[test]
fn a_journal_cut_anywhere_is_a_failed_run_with_what_is_whole() {
    let (_dir, runs) = runs();
    let events = events(How::Finished);
    let (_, directory) = record(&runs, &info(Kind::BlockSizes, 1), &events);
    fs::remove_file(directory.join("result.json")).unwrap();
    let journal = fs::read(directory.join("journal.jsonl")).unwrap();
    let mut cuts: Vec<usize> = (0..journal.len()).step_by(37).collect();
    let ends = journal
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'\n')
        .flat_map(|(at, _)| [at, at + 1]);
    cuts.extend(ends);
    let written: Vec<&RunEvent> = events
        .iter()
        .filter(|event| !matches!(event.kind, EventKind::Live(_) | EventKind::Settling(_)))
        .collect();
    for cut in cuts {
        fs::write(directory.join("journal.jsonl"), &journal[..cut]).unwrap();
        let whole = journal[..cut].split(|byte| *byte == b'\n').count() - 1;
        let loaded = load_from(&directory).unwrap();
        let mut state = RunState::default();
        for event in &written[..whole] {
            state.apply(event);
        }
        if whole == written.len() {
            assert_eq!((loaded.status, loaded.state), (Status::Ended, state));
            continue;
        }
        assert_eq!(loaded.status, Status::Died, "cut at {cut}");
        let end = loaded.state.end.clone().unwrap();
        assert_eq!(end.how, How::Failed(Failure::Closed));
        let last = whole.checked_sub(1).map(|last| written[last].at);
        assert_eq!(end.after, last.unwrap_or_default());
        assert_eq!(end.written.bytes, state.written);
        assert_eq!(loaded.state.values, state.values);
        assert_eq!(loaded.state.seconds, state.seconds);
        assert_eq!(loaded.state.phase, Phase::Over);
    }
    // A line in the middle that is not understood ends it too.
    let mut damaged = journal.clone();
    let second = journal.iter().position(|byte| *byte == b'\n').unwrap() + 1;
    damaged[second] = b'x';
    fs::write(directory.join("journal.jsonl"), damaged).unwrap();
    assert_eq!(load_from(&directory).unwrap().status, Status::Died);
    fs::remove_file(directory.join("journal.jsonl")).unwrap();
    assert_eq!(load_from(&directory).unwrap().status, Status::Died);
}

#[test]
fn a_result_without_its_journal_still_has_the_end() {
    let (_dir, runs) = runs();
    let (state, directory) = record(&runs, &info(Kind::BlockSizes, 1), &events(How::Stopped));
    fs::write(directory.join("journal.jsonl"), "").unwrap();
    let loaded = load_from(&directory).unwrap();
    assert_eq!(loaded.results, state.results());
    assert!(loaded.is_damaged);
    assert_eq!(
        (loaded.status, loaded.state.end),
        (Status::Ended, state.end)
    );
}

/// Every kind of test, with the same events.
fn kinds() -> [Kind; 3] {
    [
        Kind::Quick(Quick::default()),
        Kind::BlockSizes,
        Kind::SustainedWrite(SustainedWrite::default()),
    ]
}

#[test]
fn a_result_that_is_missing_is_no_damage_and_one_that_is_not_right_is() {
    let (_dir, runs) = runs();
    for kind in kinds() {
        let loaded = |change: &dyn Fn(&Path)| {
            let (state, directory) = record(&runs, &info(kind, 1), &events(How::Finished));
            change(&directory.join("result.json"));
            let loaded = load_from(&directory).unwrap();
            assert_eq!(loaded.state, state, "{kind:?}");
            loaded
        };
        let with = |old: &'static str, new: &'static str| {
            move |path: &Path| {
                let text = fs::read_to_string(path).unwrap();
                assert!(text.contains(old), "{text}");
                fs::write(path, text.replacen(old, new, 1)).unwrap();
            }
        };
        assert!(!loaded(&|_| ()).is_damaged, "{kind:?}");
        // The application died just before it was written: the journal counts.
        let absent = loaded(&|path| fs::remove_file(path).unwrap());
        assert_eq!(
            (absent.is_damaged, absent.status),
            (false, Status::Ended),
            "{kind:?}"
        );
        assert_eq!(absent.results, absent.state.results(), "{kind:?}");
        let malformed = loaded(&|path| fs::write(path, "{\"format\": 2, ").unwrap());
        assert!(malformed.is_damaged, "{kind:?}");
        assert_eq!(malformed.results, malformed.state.results(), "{kind:?}");
        let other_results = loaded(&with("\"repeats\": 2", "\"repeats\": 3"));
        assert!(other_results.is_damaged, "{kind:?}");
        let other_end = loaded(&with("\"how\": \"finished\"", "\"how\": \"stopped\""));
        assert!(other_end.is_damaged, "{kind:?}");
        assert_eq!(other_end.results, other_end.state.results(), "{kind:?}");
    }
}

/// The second repeat cannot be verified. Without its line the first one would vouch for the value.
#[test]
fn a_damaged_journal_never_says_more_than_the_run_did() {
    let (_dir, runs) = runs();
    let (state, directory) = record(&runs, &info(Kind::BlockSizes, 1), &events(How::Finished));
    let whole = load_from(&directory).unwrap();
    assert!(!whole.is_damaged);
    assert_eq!(whole.results, state.results());
    let journal = fs::read_to_string(directory.join("journal.jsonl")).unwrap();
    let damaged = journal.replace("no_counters", "no\0counters");
    assert_ne!(damaged, journal);
    fs::write(directory.join("journal.jsonl"), damaged).unwrap();
    let loaded = load_from(&directory).unwrap();
    assert!(loaded.is_damaged);
    assert_eq!(loaded.results, state.results());
    let trust = loaded.results.values[0].trust;
    assert_eq!(trust, Trust::NotVerified(Unverified::NoCounters));
}

#[test]
fn numbers_no_run_can_have_do_not_overflow() {
    let mut state = RunState::default();
    for _ in 0..40 {
        state.apply(&RunEvent {
            at: SECOND,
            kind: EventKind::Second(u64::MAX),
        });
    }
    assert_eq!(state.results().sustained.unwrap().counted, u64::MAX);
}

#[test]
fn a_newer_record_is_refused_and_left_as_it_is() {
    let (dir, runs) = runs();
    let own = format!("\"format\": {FORMAT}");
    let newer = format!("\"format\": {}", FORMAT + 1);
    for name in ["run.json", "result.json"] {
        let (_, directory) = record(&runs, &info(Kind::BlockSizes, 1), &events(How::Finished));
        let text = fs::read_to_string(directory.join(name)).unwrap();
        assert_eq!(text.matches(&own).count(), 1);
        // The rest of a newer file can be anything.
        let text = text.replace(&own, &newer).replace("\"how\"", "\"why\"");
        fs::write(directory.join(name), &text).unwrap();
        assert!(
            matches!(load_from(&directory), Err(LoadError::Newer(format)) if format == FORMAT + 1)
        );
        let run = ActiveRun::acquire(&dir.path().join("podokes")).unwrap();
        prune(&runs, &run).unwrap();
        assert_eq!(fs::read_to_string(directory.join(name)).unwrap(), text);
    }
}

#[test]
fn what_is_no_record_is_refused() {
    let (_dir, runs) = runs();
    let (_, directory) = record(&runs, &info(Kind::BlockSizes, 1), &events(How::Finished));
    let other = runs.join(RunId::random().unwrap().as_str());
    fs::rename(&directory, &other).unwrap();
    assert!(matches!(load_from(&other), Err(LoadError::AnotherRun)));
    fs::write(other.join("run.json"), "{\"format\": 1}").unwrap();
    assert!(matches!(
        load_from(&other),
        Err(LoadError::NotUnderstood(_))
    ));
    fs::write(other.join("run.json"), vec![b' '; (1 << 20) + 1]).unwrap();
    assert!(matches!(load_from(&other), Err(LoadError::Read(_))));
}

#[test]
fn a_live_run_is_told_from_one_that_died() {
    let (dir, runs) = runs();
    let info = info(Kind::BlockSizes, 1);
    let mut recorder = Recorder::create(&runs, &info, Timing::Always).unwrap();
    for event in &events(How::Finished)[..8] {
        recorder.record(event).unwrap();
    }
    let directory = runs.join(info.id.as_str());
    let loaded = load_from(&directory).unwrap();
    assert_eq!(loaded.status, Status::Live);
    assert_eq!(loaded.state.end, None);
    assert_eq!(loaded.state.values, recorder.state().values);
    let data = dir.path().join("podokes");
    let ids = [info.id.clone()];
    let changes = Changes::begin(&data).unwrap();
    assert!(matches!(changes.delete(&ids), Err(ChangeError::Live)));
    drop(changes);
    // As a crash leaves it.
    drop(recorder);
    let loaded = load_from(&directory).unwrap();
    assert_eq!(loaded.status, Status::Died);
    let run = ActiveRun::acquire(&dir.path().join("podokes")).unwrap();
    prune(&runs, &run).unwrap();
    assert!(directory.exists());
    drop(run);
    let changes = Changes::begin(&data).unwrap();
    let deleted = changes.delete(&ids).unwrap();
    assert!(!directory.exists());
    changes.finish(&deleted).unwrap();
    assert_eq!(fs::read_dir(&runs).unwrap().count(), 0);
}

#[test]
fn a_run_without_values_is_not_kept() {
    let (dir, runs) = runs();
    let end = RunEvent {
        at: SECOND,
        kind: ended(How::Failed(Failure::FioMissing)),
    };
    let mut recorder = Recorder::create(&runs, &info(Kind::BlockSizes, 1), Timing::Always).unwrap();
    recorder.record(&end).unwrap();
    let (state, kept) = recorder.finish();
    assert_eq!(state.end.unwrap().how, How::Failed(Failure::FioMissing));
    assert_eq!(kept.unwrap(), None);
    assert_eq!(fs::read_dir(&runs).unwrap().count(), 0);
    // One that ended and could not remove its record is removed at the next start.
    let mut recorder = Recorder::create(&runs, &info(Kind::BlockSizes, 1), Timing::Always).unwrap();
    recorder.record(&end).unwrap();
    drop(recorder);
    // One that died is removed too, also when it had not described itself yet.
    drop(Recorder::create(&runs, &info(Kind::BlockSizes, 1), Timing::Always).unwrap());
    fs::create_dir(runs.join(RunId::random().unwrap().as_str())).unwrap();
    fs::create_dir(runs.join("something else")).unwrap();
    let run = ActiveRun::acquire(&dir.path().join("podokes")).unwrap();
    prune(&runs, &run).unwrap();
    let left: Vec<_> = fs::read_dir(&runs)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["something else"]);
}

#[test]
fn a_record_on_the_drive_under_test_waits_for_the_end_of_a_step() {
    let (_dir, runs) = runs();
    let info = info(Kind::BlockSizes, 1);
    let directory = runs.join(info.id.as_str());
    let sizes = || {
        ["journal.jsonl", "trace.csv"].map(|name| fs::metadata(directory.join(name)).unwrap().len())
    };
    let mut recorder = Recorder::create(&runs, &info, Timing::BetweenSteps).unwrap();
    let mut before = sizes();
    for event in events(How::Finished) {
        // What is only of use at the moment leaves nothing behind.
        for kind in [EventKind::Live(None), EventKind::Settling(1_490_000_000)] {
            recorder.record(&RunEvent { at: event.at, kind }).unwrap();
        }
        assert_eq!(sizes(), before);
        recorder.record(&event).unwrap();
        let after = sizes();
        let ends_step = matches!(
            event.kind,
            EventKind::FileWritten { .. }
                | EventKind::Measured(_)
                | EventKind::CleaningUp
                | EventKind::CleanedUp(_)
                | EventKind::Ended(_)
        );
        assert_eq!(after != before, ends_step, "{event:?}");
        before = after;
    }
    let (state, kept) = recorder.finish();
    let directory = kept.unwrap().unwrap();
    assert_eq!(load_from(&directory).unwrap().state, state);
    let trace = fs::read_to_string(directory.join("trace.csv")).unwrap();
    assert_eq!(
        trace,
        "ms,step,bytes_per_second\n333,0,1500000000\n1666,1,280000000\n1999,1,281000000\n"
    );
    let journal = fs::read_to_string(directory.join("journal.jsonl")).unwrap();
    assert!(!journal.contains("live") && !journal.contains("settling"));
}

#[test]
fn the_newest_run_is_listed_first() {
    let (dir, runs) = runs();
    let history = Runs::new(&dir.path().join("podokes"));
    assert_eq!(history.list().unwrap().len(), 0);
    for started in [5, 9, 7] {
        record(
            &runs,
            &info(Kind::BlockSizes, started),
            &events(How::Finished),
        );
    }
    let unreadable = RunId::random().unwrap();
    fs::create_dir(runs.join(unreadable.as_str())).unwrap();
    fs::write(runs.join("notes.txt"), "").unwrap();
    let listed = history.list().unwrap();
    let started: Vec<Option<u64>> = listed
        .iter()
        .map(|entry| Some(entry.loaded.as_ref().ok()?.info.started_unix_ms))
        .collect();
    assert_eq!(started, [Some(9), Some(7), Some(5), None]);
    assert_eq!(listed[3].id, unreadable);
}

#[test]
fn no_file_of_a_record_has_a_serial_number() {
    let (_dir, runs) = runs();
    let info = info(Kind::Quick(Quick::default()), 1);
    assert!(info.drive.as_ref().unwrap().id.serial_hash.is_some());
    let (_, directory) = record(&runs, &info, &events(How::Finished));
    let tree = tree();
    let mut inventory = Inventory::gather(&root(&tree), &Identity::default());
    assert!(inventory.found_in(SERIAL.as_bytes(), Words::Users));
    assert!(inventory.found_in(WWID.as_bytes(), Words::Users));
    inventory.add_list("0025384541a1b2c3\n");
    let files: Vec<PathBuf> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(files.len(), 5);
    for file in files {
        let contents = fs::read(&file).unwrap();
        assert!(!inventory.found_in(&contents, Words::Users), "{file:?}");
    }
}
