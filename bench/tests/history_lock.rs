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

//! A test and a change of the history in two processes. The second process is this program again, which does what
//! the environment says and waits.

#![expect(
    clippy::unwrap_used,
    reason = "a helper has no #[test], and its failure is the test's"
)]

use std::{
    env, fs,
    io::{self, BufRead as _, BufReader, Read as _, Write as _},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use bench::{
    file::RunId,
    lock::{AcquireError, ActiveRun, HistoryLock, HistoryLockError},
    record::{ChangeError, Changes, Marks, PlaceInfo, Recorder, RunInfo, Timing, Versions},
    runner::RUNS,
    test::{Kind, Test},
    time::{Clock as _, SystemClock},
};
use machine::{
    Reading, Reason,
    drives::Behind,
    places::{self, PlaceIdentity},
};

const ROLE: &str = "PODOKES_TEST_ROLE";
const DATA: &str = "PODOKES_TEST_DATA";
const NOTES: usize = 100;

/// Not a test of its own: what the other process does.
#[test]
fn the_other_process() {
    let Ok(role) = env::var(ROLE) else {
        return;
    };
    let data = env::var(DATA).unwrap();
    let data = Path::new(&data);
    let ready = || {
        // Past the capture of the test harness.
        let mut output = io::stderr();
        writeln!(output, "ready").unwrap();
        io::stdin().read_to_end(&mut Vec::new()).unwrap();
    };
    match role.as_str() {
        "test" => {
            let _run = ActiveRun::acquire(data).unwrap();
            ready();
        }
        "writer" => {
            let _writer = HistoryLock::acquire(data).unwrap();
            ready();
        }
        "notes" => {
            for id in ids(data).iter().skip(1).step_by(2) {
                take_turn(data).set_note(id, "the other").unwrap();
            }
        }
        other => panic!("no such role: {other}"),
    }
}

/// Starts the other process in the directory `data`.
fn other(role: &str, data: &Path) -> Child {
    Command::new(env::current_exe().unwrap())
        .args(["the_other_process", "--exact", "--nocapture"])
        .env(ROLE, role)
        .env(DATA, data)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Starts it and waits until it has what it takes.
fn ready(role: &str, data: &Path) -> Child {
    let mut child = other(role, data);
    let mut line = String::new();
    BufReader::new(child.stderr.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "ready\n");
    child
}

/// The other one takes the lock again as soon as it has given it back, so it can take longer than a window waits.
fn take_turn(data: &Path) -> Changes {
    loop {
        match Changes::begin(data) {
            Ok(changes) => return changes,
            Err(ChangeError::Locked(HistoryLockError::Busy)) => {}
            Err(error) => panic!("{error}"),
        }
    }
}

fn ids(data: &Path) -> Vec<RunId> {
    let mut ids: Vec<RunId> = fs::read_dir(data.join(RUNS))
        .unwrap()
        .map(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_str()
                .unwrap()
                .parse()
                .unwrap()
        })
        .collect();
    ids.sort();
    ids
}

fn add_record(data: &Path) {
    let info = RunInfo::new(
        RunId::random().unwrap(),
        1,
        Test {
            kind: Kind::BlockSizes,
            limit: None,
        },
        PlaceInfo {
            identity: PlaceIdentity::FileSystem("home".to_owned()),
            path: "/home".to_owned(),
            folder: None,
            is_own_storage: false,
            label: None,
            file_system: "ext4".to_owned(),
            kind: places::Kind::Local,
            total_bytes: Reading::NoValue(Reason::NoSuchFile),
            free_bytes: Reading::NoValue(Reason::NoSuchFile),
            behind: Behind::Unknown(Reason::NoSuchFile),
        },
        None,
        Versions {
            podokes: "0.0.0".to_owned(),
            fio: None,
            kernel: None,
        },
    );
    drop(Recorder::create(&data.join(RUNS), &info, Timing::Always).unwrap());
}

/// Each takes the lock for one note at a time.
#[test]
fn two_processes_lose_no_note_of_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    for _ in 0..2 * NOTES {
        add_record(data);
    }
    let mut child = other("notes", data);
    let ids = ids(data);
    for id in ids.iter().step_by(2) {
        take_turn(data).set_note(id, "this one").unwrap();
    }
    assert!(child.wait().unwrap().success());
    let marks = Marks::read(data).unwrap().unwrap();
    for (at, id) in ids.iter().enumerate() {
        let expected = if at % 2 == 0 { "this one" } else { "the other" };
        assert_eq!(marks.note(id), Some(expected));
    }
}

/// A test in another process keeps every change out, until it has ended or was killed.
#[test]
fn nothing_is_written_while_another_process_tests() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    add_record(data);
    let id = &ids(data)[0];
    for is_killed in [false, true] {
        let mut child = ready("test", data);
        let clock = SystemClock::new();
        let asked = clock.now();
        assert!(matches!(
            Changes::begin(data),
            Err(ChangeError::Locked(HistoryLockError::Busy))
        ));
        assert!(clock.now().saturating_sub(asked) >= Duration::from_secs(5));
        assert!(
            Marks::read(data)
                .unwrap()
                .is_none_or(|marks| is_killed && marks.note(id).is_some())
        );
        if is_killed {
            child.kill().unwrap();
        } else {
            drop(child.stdin.take());
        }
        child.wait().unwrap();
        Changes::begin(data)
            .unwrap()
            .set_note(id, "after it")
            .unwrap();
    }
}

/// A writer in another process keeps a test from starting, and one that hangs refuses it.
#[test]
fn a_test_does_not_start_while_another_process_writes() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path();
    let mut child = ready("writer", data);
    assert!(matches!(
        ActiveRun::acquire(data),
        Err(AcquireError::Saving)
    ));
    child.kill().unwrap();
    child.wait().unwrap();
    ActiveRun::acquire(data).unwrap();
}
