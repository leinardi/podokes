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

//! The guard, as the installed program: what it starts does not outlive its owner.

#![expect(
    clippy::unwrap_used,
    reason = "a helper has no #[test], and its failure is the test's"
)]

use std::{
    ffi::OsString,
    fs::{self, File},
    io::{BufRead as _, BufReader, Write as _},
    os::unix::process::CommandExt as _,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

use bench::{
    fio::{Engine, Fio, Guarded, StartError},
    guard::{GRACE, ORPHAN_GRACE, Outcome, Sent},
    lock::{AcquireError, ActiveRun, HistoryLock, HistoryLockError},
    schedule::{Folder, Job, Work},
    test::{MIB, Workload},
    time::{Clock as _, SystemClock},
};
use tempfile::TempDir;

const GUARD: &str = env!("CARGO_BIN_EXE_podokes-fio-guard");

/// A program that says its number and runs until it is killed: SIGTERM does not end it.
const STUBBORN: &str = "trap '' TERM; echo $$; while :; do sleep 0.05; done";
/// One that ends at once when it is asked to.
const OBEDIENT: &str = "trap 'exit 128' TERM; echo $$; while :; do sleep 0.05; done";

fn shell(script: &str) -> [OsString; 2] {
    ["-c".into(), script.into()]
}

fn start(run: &ActiveRun, file: &File, script: &str) -> Guarded {
    Guarded::start(
        Path::new(GUARD),
        run.fio_lock(),
        Path::new("/bin/sh"),
        &shell(script),
        file,
    )
    .unwrap()
}

/// A directory with a run and a file.
fn bed() -> (TempDir, ActiveRun, File) {
    let dir = tempfile::tempdir().unwrap();
    let run = ActiveRun::acquire(&dir.path().join("data")).unwrap();
    let path = dir.path().join("file");
    fs::write(&path, "the test file").unwrap();
    let file = File::open(path).unwrap();
    (dir, run, file)
}

fn is_there(pid: &str) -> bool {
    Path::new("/proc").join(pid).exists()
}

#[test]
fn the_program_reads_the_file_and_its_end_is_told() {
    let (dir, run, file) = bed();
    // Another file takes the name: the program still has the one that was opened.
    fs::remove_file(dir.path().join("file")).unwrap();
    fs::write(dir.path().join("file"), "another").unwrap();
    let ended = start(&run, &file, "cat /proc/self/fd/0; echo words >&2; exit 3")
        .wait()
        .unwrap();
    assert_eq!(ended.outcome, Some(Outcome::Exited(3, Sent::Nothing)));
    assert_eq!(ended.answer, b"the test file");
    assert_eq!(ended.messages, "words");
    let ended = start(&run, &file, "kill -KILL $$").wait().unwrap();
    assert_eq!(ended.outcome, Some(Outcome::Killed(9, Sent::Nothing)));
}

#[test]
fn a_program_that_does_not_exist_is_told() {
    let (_dir, run, file) = bed();
    let nothing = Path::new("/nonexistent/fio");
    let ended = Guarded::start(Path::new(GUARD), run.fio_lock(), nothing, &[], &file)
        .unwrap()
        .wait()
        .unwrap();
    assert_eq!(ended.outcome, Some(Outcome::NotStarted(2)));
}

#[test]
fn a_stop_asks_first_and_kills_after_the_grace() {
    let clock = SystemClock::new();
    for (script, outcome, is_patient) in [
        (OBEDIENT, Outcome::Exited(128, Sent::Term), false),
        (STUBBORN, Outcome::Killed(9, Sent::Kill), true),
    ] {
        let (_dir, run, file) = bed();
        let mut guarded = start(&run, &file, script);
        // Long enough for the shell to set its trap.
        thread::sleep(Duration::from_millis(300));
        assert!(!guarded.has_ended().unwrap());
        let asked = clock.now();
        guarded.stop().unwrap();
        let ended = guarded.wait().unwrap();
        let took = clock.now().saturating_sub(asked);
        assert_eq!(ended.outcome, Some(outcome));
        assert_eq!(took >= GRACE, is_patient, "{took:?}");
        assert!(took < GRACE + Duration::from_secs(1), "{took:?}");
        let pid = String::from_utf8(ended.answer).unwrap();
        assert!(!is_there(pid.trim()));
    }
}

#[test]
fn an_answer_without_end_is_cut_and_does_not_block() {
    let (_dir, run, file) = bed();
    let ended = start(&run, &file, "head -c 5000000 /dev/zero")
        .wait()
        .unwrap();
    assert_eq!(ended.outcome, Some(Outcome::Exited(0, Sent::Nothing)));
    assert_eq!(ended.answer.len(), (1 << 20) + 1);
}

/// The owner is a shell that starts the guard as Podokes does and is then killed.
#[test]
fn a_killed_owner_takes_the_program_with_it() {
    let clock = SystemClock::new();
    let (dir, run, _file) = bed();
    let data = dir.path().join("data");
    let lease = run.fio_lock().to_owned();
    let mut owner = Command::new("/bin/sh")
        .arg("-c")
        .arg(r#""$0" --owner $$ --lease "$1" -- /bin/sh -c "$2" & wait"#)
        .arg(GUARD)
        .arg(&lease)
        .arg(STUBBORN)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    let mut pid = String::new();
    BufReader::new(owner.stdout.take().unwrap())
        .read_line(&mut pid)
        .unwrap();
    let pid = pid.trim();
    assert!(is_there(pid));
    drop(run);
    assert!(matches!(
        ActiveRun::acquire(&data),
        Err(AcquireError::PreviousEnding)
    ));
    // Nor is anything written into the history while it goes on.
    assert!(matches!(
        HistoryLock::acquire(&data),
        Err(HistoryLockError::Busy)
    ));
    assert!(is_there(pid));
    // SIGKILL.
    let killed = clock.now();
    owner.kill().unwrap();
    owner.wait().unwrap();
    // As long as the lease is held, a new run is refused. Once it is free, the program is gone, and
    // reaped too: a zombie would still have its entry.
    loop {
        match ActiveRun::acquire(&data) {
            Ok(_) => break,
            Err(AcquireError::PreviousEnding) => thread::sleep(Duration::from_millis(5)),
            Err(error) => panic!("{error}"),
        }
        let since = clock.now().saturating_sub(killed);
        assert!(since < Duration::from_secs(3), "still there");
    }
    assert!(!is_there(pid));
    // The program ignores SIGTERM, so it had the grace of a program whose owner is gone.
    assert!(clock.now().saturating_sub(killed) >= ORPHAN_GRACE);
}

#[test]
fn a_guard_of_another_owner_starts_nothing() {
    let (_dir, run, _file) = bed();
    let output = Command::new(GUARD)
        .args(["--owner", "1", "--lease"])
        .arg(run.fio_lock())
        .args(["--", "/bin/echo", "started"])
        .output()
        .unwrap();
    assert_eq!(output.stdout, b"");
    let line = String::from_utf8(output.stderr).unwrap();
    assert_eq!(Outcome::parse(line.trim_end()), Some(Outcome::Stopped));
}

#[test]
fn a_file_that_does_not_cover_the_job_is_refused_and_unchanged() {
    let (dir, run, file) = bed();
    let fio = Fio {
        program: "/nonexistent/fio".into(),
        guard: "/nonexistent/guard".into(),
    };
    let job = Job {
        folder: Folder::Drive,
        shape: Workload::LargeOne.shape(),
        file_bytes: MIB,
        work: Work::Write {
            amount: MIB,
            at_most: Duration::from_secs(1),
        },
    };
    assert!(matches!(
        fio.start(&job, Engine::IoUring, &file, &run),
        Err(StartError::TooSmall {
            size: 13,
            needed: MIB
        })
    ));
    let folder = File::open(dir.path()).unwrap();
    assert!(matches!(
        fio.start(&job, Engine::IoUring, &folder, &run),
        Err(StartError::NotAFile)
    ));
    let path = dir.path().join("file");
    assert_eq!(fs::read_to_string(&path).unwrap(), "the test file");
    // One that does gets as far as the guard.
    let mut large = File::create(dir.path().join("large")).unwrap();
    large.write_all(&vec![0; 1 << 20]).unwrap();
    assert!(matches!(
        fio.start(&job, Engine::IoUring, &large, &run),
        Err(StartError::Io(_))
    ));
}
