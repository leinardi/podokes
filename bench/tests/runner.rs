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

//! The runner with a fio that follows a script (`testdata/fake-fio.sh`), the real guard and a clock
//! that runs faster than the real one: every way a run ends, a stop in every kind of step, and the
//! limit of a run. Those of a sustained write are in `runner/sustained.rs`.

#![expect(
    clippy::unwrap_used,
    reason = "a helper has no #[test], and its failure is the test's"
)]

#[path = "runner/sustained.rs"]
mod sustained;

use std::{
    fs::{self, File},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use bench::{
    analysis::Course,
    event::{EventKind, Failure, How, Leftover, RunEvent},
    file::{Location, Pending, Progress, RunFolder, RunId, WriteError, Written},
    fio::{Engine, Fio},
    limit::{Kept, RunLimit},
    lock::{AcquireError, ActiveRun},
    record::load_from,
    runner::{Environment, Finished, Request, StartError, Stop, Writer, run},
    schedule::{Action, FioVersion, Folder, OLDEST_FIO, Refusal, Work},
    test::{
        Access, Amount, Directions, FileSize, FileSizeSetting, Kind, MIB, Quick, Rounds,
        SustainedWrite, Test,
    },
    time::Clock,
    verify::{Trust, Unverified},
};
use machine::{
    Fakes, Reading, Root, Space,
    drives::{Behind, NotOneDrive},
    places::{self, MountedAt, Place, PlaceIdentity},
    test_util::Tree,
};
use tempfile::TempDir;

const SECOND: Duration = Duration::from_secs(1);
/// Every job moves 300 MiB in 3 s, and the drive counts it.
const WORK: &str = "work 314572800 3000";
/// The same, but only once it is asked to end.
const UNTIL_STOPPED: &str = "trap 'work 314572800 3000; exit 128' TERM; : >$here/ready; hang";
/// It cannot be asked to end.
const STUBBORN: &str = "trap '' TERM; : >$here/ready; hang";

/// Tells the event at which a run is asked to stop.
type IsTime<'time> = &'time dyn Fn(&EventKind) -> bool;
/// What a test does whenever the clock moves.
type Hook<'hook> = Box<dyn Fn(Duration) + Send + Sync + 'hook>;

/// A clock on which time passes only while somebody waits, much faster than the real one.
struct FakeClock<'hook> {
    now: Mutex<Duration>,
    /// Time stands until this file is there.
    held_until: Option<PathBuf>,
    hook: Hook<'hook>,
}

impl<'hook> FakeClock<'hook> {
    fn new() -> Self {
        Self::with(|_| ())
    }

    fn with(hook: impl Fn(Duration) + Send + Sync + 'hook) -> Self {
        Self {
            now: Mutex::new(100 * SECOND),
            held_until: None,
            hook: Box::new(hook),
        }
    }
}

impl Clock for FakeClock<'_> {
    fn now(&self) -> Duration {
        *self.now.lock().unwrap()
    }

    fn unix_ms(&self) -> u64 {
        1_800_000_000_000
    }

    fn wait(&self, time: Duration) {
        if self.held_until.as_ref().is_some_and(|path| !path.exists()) {
            thread::sleep(Duration::from_millis(1));
            return;
        }
        let now = {
            let mut now = self.now.lock().unwrap();
            *now += time;
            *now
        };
        (self.hook)(now);
        // Long enough for the other processes to get on.
        thread::sleep(Duration::from_millis(1));
    }
}

/// A computer with a drive, a place on it, a fio that follows a script, and the directories of the
/// application.
struct Bed {
    dir: TempDir,
    tree: Tree,
    root: Root,
    place: Place,
    /// The application's own storage.
    storage: Place,
    fio: Fio,
}

const STAT: &str = "/sys/block/sda/stat";
const MOUNTS: &str = "/proc/self/mountinfo";
/// The UUID of the filesystem of the places.
const UUID: &str = "uuid-1";
/// Its device.
const DEVICE: &str = "8:1";

/// What the kernel says of the mount `id` of `device` that holds `dir`.
fn mount_table(id: u64, device: &str, root: &str, dir: &Path) -> String {
    format!(
        "{id} 0 {device} {root} {} rw - ext4 /dev/sda1 rw\n",
        dir.display()
    )
}

/// What udev says of a filesystem.
fn udev(uuid: &str) -> String {
    format!("E:ID_FS_UUID={uuid}\n")
}

impl Bed {
    fn new(script: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        for name in ["place", "fio", "storage"] {
            fs::create_dir(dir.path().join(name)).unwrap();
        }
        let tree = Tree::new();
        tree.file(STAT, "0 0 0 0 0 0 0 0 0 0 0\n")
            .file("/proc/sys/kernel/osrelease", "7.0.0\n")
            .file(
                MOUNTS,
                mount_table(live_mount(dir.path()), DEVICE, "/", dir.path()),
            )
            .file(&format!("/run/udev/data/b{DEVICE}"), udev(UUID));
        for name in ["place", "storage"] {
            tree.dir(dir.path().join(name).to_str().unwrap());
        }
        let beside = dir.path().join("fio");
        symlink(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/testdata/fake-fio.sh"),
            beside.join("fio"),
        )
        .unwrap();
        symlink(
            tree.path().join(STAT.trim_start_matches('/')),
            beside.join("stat"),
        )
        .unwrap();
        fs::write(beside.join("version"), "fio-3.43\n").unwrap();
        fs::write(beside.join("script"), script).unwrap();
        Self {
            root: Root::live(tree.path()),
            tree,
            place: place(&dir.path().join("place")),
            storage: Place {
                is_own_storage: true,
                ..place(&dir.path().join("storage"))
            },
            fio: Fio {
                program: beside.join("fio"),
                guard: env!("CARGO_BIN_EXE_podokes-fio-guard").into(),
            },
            dir,
        }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    fn mount(&mut self) -> &mut MountedAt {
        mount_of(&mut self.place)
    }

    /// The jobs fio was started for, each with its arguments.
    fn calls(&self) -> Vec<String> {
        let calls = fs::read_to_string(self.path("fio/calls")).unwrap_or_default();
        calls.lines().map(str::to_owned).collect()
    }

    /// Whether nothing of a run is left in the place, nor on the list of folders to remove.
    fn is_clean(&self) -> bool {
        let list = fs::read_to_string(self.path("state/pending.json")).unwrap();
        fs::read_dir(self.path("place")).unwrap().next().is_none() && !list.contains("identity")
    }

    fn records(&self) -> usize {
        fs::read_dir(self.path("data/runs")).map_or(0, Iterator::count)
    }

    fn run_with(
        &self,
        test: Test,
        clock: &dyn Clock,
        writer: &Writer<'_>,
        stop: &Stop,
        tell: &mut dyn FnMut(&RunEvent),
    ) -> Result<Finished, StartError> {
        run(
            &Environment {
                clock,
                root: &self.root,
                fio: &self.fio,
                writer,
                data: &self.path("data"),
                state: &self.path("state"),
                version: "0.0.0",
            },
            &Request {
                test,
                place: &self.place,
                places: &[self.place.clone(), self.storage.clone()],
                drives: &[],
            },
            stop,
            tell,
        )
    }

    /// Runs `test` with everything as it is without a reason for something else.
    fn run(&self, test: Test) -> Finished {
        self.run_with(
            test,
            &FakeClock::new(),
            &whole_file,
            &Stop::new(),
            &mut |_| (),
        )
        .unwrap()
    }

    /// Runs `test` and asks for a stop at the first event for which `is_time` says so, but not before
    /// a script that makes the file `ready` has done so. Gives the events too.
    fn stop_at(
        &self,
        test: Test,
        writer: &Writer<'_>,
        is_time: impl Fn(&EventKind) -> bool,
    ) -> (Finished, Vec<EventKind>) {
        let stop = Stop::new();
        let script = fs::read_to_string(self.path("fio/script")).unwrap();
        let has_to_be_ready = script.contains("ready");
        let mut is_wanted = false;
        let mut events = Vec::new();
        let finished = self
            .run_with(test, &FakeClock::new(), writer, &stop, &mut |event| {
                is_wanted |= is_time(&event.kind);
                if is_wanted && (!has_to_be_ready || self.path("fio/ready").exists()) {
                    stop.ask();
                }
                events.push(event.kind.clone());
            })
            .unwrap();
        (finished, events)
    }
}

fn mount_of(place: &mut Place) -> &mut MountedAt {
    match &mut place.mount {
        Reading::Value(mount) => mount,
        Reading::NoValue(reason) => panic!("{reason:?}"),
    }
}

/// The kernel's number of the mount that `path` is really on.
fn live_mount(path: &Path) -> u64 {
    Root::live("/").mount_id_of(path.to_str().unwrap()).unwrap()
}

/// A place at `path`, on the drive `sda`.
fn place(path: &Path) -> Place {
    let mount_id = live_mount(path);
    let path = path.to_str().unwrap();
    Place {
        path: path.to_owned(),
        is_own_storage: false,
        mount: Reading::Value(MountedAt {
            identity: PlaceIdentity::FileSystem(UUID.to_owned()),
            kind: places::Kind::Local,
            file_system: "ext4".to_owned(),
            source: "/dev/sda1".to_owned(),
            root: "/".to_owned(),
            mount_point: path.to_owned(),
            mount_id,
            device: DEVICE.parse().unwrap(),
            options: Vec::new(),
            file_system_options: Vec::new(),
            behind: Behind::Drive {
                name: "sda".to_owned(),
                layers: Vec::new(),
            },
            label: None,
            space: Reading::Value(Space {
                total: 1 << 40,
                free: 1 << 40,
                available: 1 << 40,
                read_only: false,
            }),
            obstacle: None,
        }),
    }
}

/// Makes the file as long as it has to be: what is in it does not matter here.
#[expect(
    clippy::unnecessary_wraps,
    reason = "it stands for a writer that can fail"
)]
fn whole_file(file: &File, progress: &Progress) -> Result<Written, WriteError> {
    file.set_len(progress.size()).unwrap();
    progress.add(progress.size());
    Ok(Written {
        bytes: progress.written(),
        is_complete: true,
    })
}

/// Writes nothing more once it is told to stop, and never ends before.
#[expect(
    clippy::unnecessary_wraps,
    reason = "it stands for a writer that can fail"
)]
fn endless_file(_: &File, progress: &Progress) -> Result<Written, WriteError> {
    progress.add(MIB);
    while !progress.is_stopped() {
        thread::sleep(Duration::from_millis(1));
    }
    Ok(Written {
        bytes: progress.written(),
        is_complete: false,
    })
}

fn quick(rounds: u8) -> Test {
    Test {
        kind: Kind::Quick(Quick {
            file_size: FileSizeSetting::Fixed(FileSize::Mib64),
            rounds: Rounds::new(rounds).unwrap(),
            ..Quick::default()
        }),
        limit: None,
    }
}

fn limited(test: Test, bytes: u64, time: Duration) -> Test {
    Test {
        limit: RunLimit::new(bytes, time),
        ..test
    }
}

fn sustained() -> Test {
    let write = SustainedWrite::new(120 * SECOND, Amount::Bytes(MIB)).unwrap();
    Test {
        kind: Kind::SustainedWrite(write),
        limit: None,
    }
}

fn is_job(kind: &EventKind) -> bool {
    matches!(kind, EventKind::Step { step, .. } if matches!(step.action, Action::Run(_)))
}

fn how(finished: &Finished) -> How {
    finished.state.end.as_ref().unwrap().how.clone()
}

/// How many repeats the run has measured, of all values.
fn repeats(finished: &Finished) -> usize {
    let values = finished.state.values.iter();
    values.map(|value| value.repeats.len()).sum()
}

#[test]
fn a_test_runs_to_its_end_and_is_recorded() {
    let bed = Bed::new(WORK);
    let mut events = Vec::new();
    let finished = bed
        .run_with(
            quick(2),
            &FakeClock::new(),
            &whole_file,
            &Stop::new(),
            &mut |event| {
                // What a job gave is on the disk before anybody hears of it.
                if let EventKind::Measured(_) = event.kind {
                    let run = fs::read_dir(bed.path("data/runs")).unwrap().next();
                    let journal = run.unwrap().unwrap().path().join("journal.jsonl");
                    let journal = fs::read_to_string(journal).unwrap();
                    let last: RunEvent =
                        serde_json::from_str(journal.lines().last().unwrap()).unwrap();
                    assert_eq!(last, *event);
                }
                events.push(event.kind.clone());
            },
        )
        .unwrap();
    assert_eq!(how(&finished), How::Finished);
    // Four workloads, read and written, in each of two rounds.
    assert_eq!(finished.state.values.len(), 8);
    for value in &finished.state.values {
        assert_eq!(value.repeats.len(), 2);
        assert_eq!(value.trust(), Some(Trust::Verified), "{:?}", value.id);
        assert_eq!(value.repeats[0].engine, Engine::IoUring);
    }
    let end = finished.state.end.clone().unwrap();
    let written = (2 * 64 + 8 * 300) * MIB;
    assert_eq!(end.written.bytes, written);
    assert!(!end.written.is_incomplete);
    assert_eq!(end.limit, None);
    // The jobs only: the fake writer moves nothing.
    assert_eq!(end.on_drive.unwrap().written_bytes, 8 * 300 * MIB);

    let tail: Vec<&EventKind> = events.iter().rev().take(3).rev().collect();
    assert!(
        matches!(
            tail[..],
            [
                EventKind::CleaningUp,
                EventKind::CleanedUp(Leftover::None),
                EventKind::Ended(_)
            ]
        ),
        "{tail:?}"
    );
    assert_eq!(bed.calls().len(), 16);
    assert!(bed.is_clean());

    let loaded = load_from(finished.record.as_ref().unwrap()).unwrap();
    assert!(!loaded.is_damaged);
    assert_eq!(loaded.info, finished.info);
    assert_eq!(loaded.state.values, finished.state.values);
    assert_eq!(loaded.state.end, finished.state.end);
    assert_eq!(loaded.info.versions.kernel.as_deref(), Some("7.0.0"));
    assert_eq!(loaded.info.started_unix_ms, 1_800_000_000_000);
}

#[test]
fn the_record_waits_during_a_step_unless_it_is_on_another_drive() {
    let drive = |name: &str| Behind::Drive {
        name: name.to_owned(),
        layers: Vec::new(),
    };
    for (storage, waits) in [
        (drive("sda"), true),
        (drive("sdb"), false),
        // It may be the same one.
        (Behind::NotOneDrive(NotOneDrive::Virtual), true),
    ] {
        let mut bed = Bed::new(UNTIL_STOPPED);
        mount_of(&mut bed.storage).behind = storage;
        let mut looks = 0;
        let is_live = |kind: &EventKind| matches!(kind, EventKind::Live(_));
        let stop = Stop::new();
        bed.run_with(
            quick(1),
            &FakeClock::new(),
            &whole_file,
            &stop,
            &mut |event| {
                if is_live(&event.kind) {
                    let run = fs::read_dir(bed.path("data/runs")).unwrap().next();
                    let journal = run.unwrap().unwrap().path().join("journal.jsonl");
                    let journal = fs::read_to_string(journal).unwrap();
                    assert_eq!(!journal.contains("\"run\":{"), waits);
                    looks += 1;
                    stop.ask();
                }
            },
        )
        .unwrap();
        assert_ne!(looks, 0);
    }
}

#[test]
fn every_failure_of_fio_or_the_drive_ends_the_run_with_its_reason() {
    let fio = |text: &str| Failure::FioFailed(text.to_owned());
    for (script, failure) in [
        ("answer 0 0 5; exit 1", Failure::ReadError),
        ("answer 0 0 28; exit 1", Failure::Full),
        ("answer 0 0 30; exit 1", Failure::ReadOnly),
        (
            "rm \"$here/stat\"; answer 0 0 5; exit 1",
            Failure::ReadError,
        ),
        (
            "rm \"$(readlink -f \"$here/stat\")\"; answer 0 0 5; exit 1",
            Failure::Unplugged,
        ),
        // The filesystem of a drive that is gone becomes read-only, and the error comes first.
        (
            "(sleep 0.02; rm \"$(readlink -f \"$here/stat\")\") & answer 0 0 30; exit 1",
            Failure::Unplugged,
        ),
        ("refuse 1", Failure::NoEngine),
        ("refuse 38", Failure::NoEngine),
        (
            "ulimit -c 0; kill -SEGV $$",
            fio("fio was ended by signal 11"),
        ),
        (
            "echo 'fio: bad option' >&2; exit 1",
            fio("fio refused the job: fio: bad option"),
        ),
        ("hang", fio("fio did not end in its time")),
        (STUBBORN, fio("fio did not end in its time")),
        (
            "answer 4096 1000; exit 128",
            fio("something else stopped fio"),
        ),
        (
            "kill -KILL $PPID",
            fio("the guard of fio ended before fio did"),
        ),
    ] {
        let bed = Bed::new(script);
        let finished = bed.run(quick(1));
        assert_eq!(how(&finished), How::Failed(failure), "{script}");
        assert_eq!(finished.state.leftover, Some(Leftover::None), "{script}");
        assert!(bed.is_clean(), "{script}");
        // It measured nothing, so it is not kept.
        assert_eq!((finished.record, bed.records()), (None, 0), "{script}");
    }
}

#[test]
fn an_answer_that_is_cut_short_is_no_result() {
    let bed = Bed::new("answer 4096 1000 | head -c 100");
    let finished = bed.run(quick(1));
    let How::Failed(Failure::FioFailed(why)) = how(&finished) else {
        panic!("{:?}", how(&finished));
    };
    assert!(
        why.starts_with("the answer of fio is not understood"),
        "{why}"
    );
    assert!(finished.state.end.unwrap().written.is_incomplete);
}

#[test]
fn an_error_while_writing_keeps_the_values_before_it() {
    let script = format!("[[ $side == write ]] && {{ answer 4096 10 5; exit 1; }}; {WORK}");
    let bed = Bed::new(&script);
    let finished = bed.run(quick(1));
    assert_eq!(how(&finished), How::Failed(Failure::WriteError));
    assert_eq!(repeats(&finished), 4);
    // fio said how much it wrote before the error.
    let written = finished.state.end.as_ref().unwrap().written;
    assert_eq!(
        (written.bytes, written.is_incomplete),
        (64 * MIB + 4096, false)
    );
    assert!(finished.record.is_some());
    assert!(bed.is_clean());
}

#[test]
fn a_fio_or_a_folder_that_is_gone_is_told() {
    // What moves is moved once, at the first event of its kind.
    let vanish = |bed: &Bed, is_time: IsTime<'_>, what: &dyn Fn() -> PathBuf| {
        let mut is_there = true;
        bed.run_with(
            quick(2),
            &FakeClock::new(),
            &whole_file,
            &Stop::new(),
            &mut |event| {
                if is_there && is_time(&event.kind) {
                    let path = what();
                    fs::rename(&path, path.with_extension("moved")).unwrap();
                    is_there = false;
                }
            },
        )
        .unwrap()
    };
    let bed = Bed::new(WORK);
    let finished = vanish(&bed, &|_| true, &|| bed.path("fio/fio"));
    assert_eq!(how(&finished), How::Failed(Failure::FioMissing));
    assert!(bed.is_clean());

    let bed = Bed::new(WORK);
    let finished = vanish(&bed, &is_job, &|| {
        let mut entries = fs::read_dir(bed.path("place")).unwrap();
        entries.next().unwrap().unwrap().path()
    });
    let gone = "the folder of the test is gone".to_owned();
    assert_eq!(how(&finished), How::Failed(Failure::Folder(gone)));
    // The round it had the file of was measured.
    assert_eq!(repeats(&finished), 8);
}

/// Leaves the folder of a run that died on the list, with a test file in it.
fn leave_a_dead_run(bed: &Bed) -> PathBuf {
    let active = ActiveRun::acquire(&bed.path("data")).unwrap();
    let mut pending = Pending::open(&bed.path("state"), &active).unwrap();
    let location = Location::of(&bed.place).unwrap();
    let folder = RunFolder::create(&mut pending, location, RunId::random().unwrap()).unwrap();
    folder.new_file(Folder::Drive).unwrap();
    folder.path()
}

#[test]
fn the_folder_of_a_dead_run_is_removed_before_the_space_is_looked_at() {
    let space = |available| Space {
        total: 1 << 40,
        free: available,
        available,
        read_only: false,
    };
    let mut bed = Bed::new(WORK);
    let dead = leave_a_dead_run(&bed);
    assert!(dead.exists());
    // The dead run had filled the place when somebody looked. Now it is nearly empty.
    bed.mount().space = Reading::Value(space(MIB));
    let fakes = Fakes::new().space(&bed.place.path, [Ok(space(1 << 39))]);
    bed.root = Root::live_with(bed.tree.path(), fakes);
    let finished = bed.run(quick(1));
    assert_eq!(how(&finished), How::Finished);
    assert_eq!(finished.info.place.free_bytes, Reading::Value(1 << 39));
    assert!(!dead.exists());
    assert!(bed.is_clean());
}

#[test]
fn a_folder_that_cannot_be_removed_is_told_and_stays_on_the_list() {
    let bed = Bed::new(WORK);
    let others = Mutex::new(None);
    let finished = bed
        .run_with(
            quick(1),
            &FakeClock::new(),
            &whole_file,
            &Stop::new(),
            &mut |event| {
                // Somebody puts a file of their own there.
                if event.kind == EventKind::CleaningUp {
                    let folder = fs::read_dir(bed.path("place")).unwrap().next();
                    let theirs = folder.unwrap().unwrap().path().join("theirs");
                    fs::write(&theirs, "keep").unwrap();
                    *others.lock().unwrap() = Some(theirs);
                }
            },
        )
        .unwrap();
    assert_eq!(how(&finished), How::Finished);
    assert_eq!(finished.state.leftover, Some(Leftover::Folder));
    let theirs = others.lock().unwrap().take().unwrap();
    assert_eq!(fs::read_to_string(&theirs).unwrap(), "keep");
    let list = fs::read_to_string(bed.path("state/pending.json")).unwrap();
    assert!(list.contains(finished.info.id.as_str()), "{list}");
    // Once it is empty, the next run removes it.
    fs::remove_file(theirs).unwrap();
    assert_eq!(how(&bed.run(quick(1))), How::Finished);
    assert!(bed.is_clean());
}

#[test]
fn a_drive_that_is_not_known_gives_values_that_are_not_verified() {
    // The first job goes on until the time was told three times, however fast the computer is.
    let mut bed = Bed::new(&format!(
        "until [[ -e $here/told ]]; do sleep 0.01; done; {WORK}"
    ));
    bed.mount().behind = Behind::NotOneDrive(NotOneDrive::Network);
    let told = bed.path("fio/told");
    let mut lives = 0;
    let mut events = Vec::new();
    let finished = bed
        .run_with(
            quick(1),
            &FakeClock::new(),
            &whole_file,
            &Stop::new(),
            &mut |event| {
                if matches!(event.kind, EventKind::Live(_)) {
                    lives += 1;
                    if lives == 3 {
                        fs::write(&told, "").unwrap();
                    }
                }
                events.push(event.clone());
            },
        )
        .unwrap();
    assert_eq!(how(&finished), How::Finished);
    // The time goes on during its jobs too, four times a second, and no speed is claimed.
    let live: Vec<&RunEvent> = events
        .iter()
        .filter(|event| matches!(event.kind, EventKind::Live(_)))
        .collect();
    assert!(live.iter().all(|event| event.kind == EventKind::Live(None)));
    let near = live
        .windows(2)
        .filter(|pair| pair[1].at.saturating_sub(pair[0].at) < SECOND / 4)
        .count();
    assert!(live.len() >= 3 && near == 0, "{live:?}");
    for value in &finished.state.values {
        assert_eq!(value.trust(), Some(Trust::NotVerified(Unverified::NoDrive)));
    }
    assert_eq!(finished.state.end.unwrap().on_drive, None);
}

#[test]
fn libaio_is_used_from_the_first_refusal_on() {
    let bed = Bed::new(&format!(
        "[[ $(option ioengine) == io_uring ]] && refuse 1; {WORK}"
    ));
    let finished = bed.run(quick(1));
    assert_eq!(how(&finished), How::Finished);
    assert_eq!(repeats(&finished), 8);
    let values = &finished.state.values;
    assert!(
        values
            .iter()
            .all(|value| value.repeats[0].engine == Engine::Libaio)
    );
    let calls = bed.calls();
    let tried = calls.iter().filter(|call| call.contains("io_uring"));
    assert_eq!((tried.count(), calls.len()), (1, 9));
}

#[test]
fn a_read_that_took_no_time_is_measured_again() {
    // The second job is, the first time.
    let bed = Bed::new(&format!(
        "[[ $(wc -l <\"$here/calls\") -eq 2 ]] && {{ count read 4096; answer 4096 0; exit; }}; {WORK}"
    ));
    let finished = bed.run(quick(1));
    assert_eq!(how(&finished), How::Finished);
    assert_eq!((repeats(&finished), bed.calls().len()), (8, 9));
    assert!(
        finished
            .state
            .values
            .iter()
            .flat_map(|value| &value.repeats)
            .all(|repeat| repeat.report.bytes_per_second > 0)
    );

    // Not for ever, and not for a write, which would write more than was said.
    let untimed = How::Failed(Failure::FioFailed(
        "fio did not say how long a job took".to_owned(),
    ));
    for (script, calls) in [
        ("answer 4096 0".to_owned(), 2),
        (
            format!("[[ $side == write ]] && {{ answer 4096 0; exit; }}; {WORK}"),
            5,
        ),
    ] {
        let bed = Bed::new(&script);
        let finished = bed.run(quick(1));
        assert_eq!(how(&finished), untimed, "{script}");
        assert_eq!(bed.calls().len(), calls, "{script}");
        assert!(bed.is_clean(), "{script}");
    }
}

#[test]
fn a_stop_ends_every_kind_of_step() {
    let is_file = |kind: &EventKind| {
        matches!(
            kind,
            EventKind::Step { step, .. }
                if matches!(step.action, Action::WriteFile { .. } | Action::ReserveFile { .. })
        )
    };
    let is_write = |kind: &EventKind| {
        matches!(
            kind,
            EventKind::Step { step, .. }
                if matches!(step.action, Action::Run(job) if matches!(job.work, Work::Write { .. }))
        )
    };
    let writing_hangs = format!("[[ $side == read ]] && {{ {WORK}; exit; }}; {UNTIL_STOPPED}");
    let stubborn_write = format!("[[ $side == read ]] && {{ {WORK}; exit; }}; {STUBBORN}");
    let is_measured = |kind: &EventKind| matches!(kind, EventKind::Measured(_));
    let cases: [(&str, &str, Test, &Writer<'_>, IsTime<'_>, usize, usize); 7] = [
        (
            "writing a file",
            WORK,
            quick(1),
            &endless_file,
            &is_file,
            0,
            0,
        ),
        (
            "reserving a file",
            WORK,
            sustained(),
            &whole_file,
            &is_file,
            0,
            0,
        ),
        (
            "a read",
            UNTIL_STOPPED,
            quick(1),
            &whole_file,
            &is_job,
            0,
            1,
        ),
        (
            "a write",
            &writing_hangs,
            quick(1),
            &whole_file,
            &is_write,
            4,
            5,
        ),
        (
            "a deaf write",
            &stubborn_write,
            quick(1),
            &whole_file,
            &is_write,
            4,
            5,
        ),
        (
            "between two jobs",
            WORK,
            quick(1),
            &whole_file,
            &is_measured,
            1,
            1,
        ),
        // What it showed until then is its result.
        (
            "a sustained write",
            UNTIL_STOPPED,
            sustained(),
            &whole_file,
            &is_job,
            1,
            1,
        ),
    ];
    for (name, script, test, writer, is_time, values, calls) in cases {
        let bed = Bed::new(script);
        let (finished, events) = bed.stop_at(test, writer, is_time);
        assert_eq!(how(&finished), How::Stopped, "{name}");
        let told = events.iter().filter(|kind| **kind == EventKind::Stopping);
        assert_eq!(told.count(), 1, "{name}");
        assert_eq!(repeats(&finished), values, "{name}");
        assert_eq!(bed.calls().len(), calls, "{name}");
        assert_eq!(finished.record.is_some(), values > 0, "{name}");
        assert!(bed.is_clean(), "{name}");
        // Only the one that had to be killed did not say what it wrote.
        let is_incomplete = finished.state.end.unwrap().written.is_incomplete;
        assert_eq!(is_incomplete, name == "a deaf write", "{name}");
    }
}

#[test]
fn a_job_that_was_done_before_the_stop_reached_it_counts() {
    // It ends as if nobody had asked.
    let bed = Bed::new(&format!("trap '{WORK}; exit 0' TERM; : >$here/ready; hang"));
    let (finished, _) = bed.stop_at(quick(1), &whole_file, is_job);
    assert_eq!(how(&finished), How::Stopped);
    assert_eq!(repeats(&finished), 1);
}

#[test]
fn preparing_can_use_up_the_time_of_the_limit() {
    let clock = FakeClock::new();
    let start = clock.now();
    // Half a second before the limit.
    let late_file = |file: &File, progress: &Progress| {
        while clock.now() < start + Duration::from_millis(9500) {
            thread::yield_now();
        }
        whole_file(file, progress)
    };
    let of_ten_seconds = limited(quick(1), 1 << 30, 10 * SECOND);
    let check = |finished: &Finished, bed: &Bed, written| {
        assert_eq!(how(finished), How::LimitReached);
        assert_eq!(bed.calls(), [""; 0]);
        let end = finished.state.end.as_ref().unwrap();
        assert_eq!(end.written.bytes, written);
        assert_eq!(end.limit.unwrap().bytes, Kept::Yes);
        assert!(bed.is_clean());
    };
    let bed = Bed::new(WORK);
    let finished = bed
        .run_with(
            of_ten_seconds,
            &clock,
            &late_file,
            &Stop::new(),
            &mut |_| (),
        )
        .unwrap();
    check(&finished, &bed, 64 * MIB);
    let bed = Bed::new(WORK);
    let finished = bed
        .run_with(
            of_ten_seconds,
            &FakeClock::new(),
            &endless_file,
            &Stop::new(),
            &mut |_| (),
        )
        .unwrap();
    check(&finished, &bed, MIB);
}

#[test]
fn a_job_gets_the_bytes_and_the_time_that_are_left() {
    let script = "[[ $side == read ]] && work 4096000 1000 || work \"$(numfmt --from=iec \
        \"$(option io_size | tr m M)\")\" 1000";
    let bed = Bed::new(script);
    let test = limited(quick(1), (64 + 600) * MIB, 3600 * SECOND);
    let finished = bed.run(test);
    assert_eq!(how(&finished), How::LimitReached);
    let end = finished.state.end.clone().unwrap();
    assert_eq!(end.written.bytes, (64 + 600) * MIB);
    assert_eq!(end.limit.unwrap().bytes, Kept::Yes);
    assert_eq!(end.limit.unwrap().late, None);
    let amounts: Vec<String> = bed
        .calls()
        .iter()
        .filter_map(|call| option(call, "io_size"))
        .collect();
    assert_eq!(amounts, ["512m", "88m"]);

    // A read is cut by the time only: it stays the same workload, with its warm-up.
    let bed = Bed::new(UNTIL_STOPPED);
    let clock = FakeClock {
        held_until: Some(bed.path("fio/ready")),
        ..FakeClock::new()
    };
    let test = limited(quick(1), 1 << 30, Duration::from_millis(3500));
    let finished = bed
        .run_with(test, &clock, &whole_file, &Stop::new(), &mut |_| ())
        .unwrap();
    assert_eq!(how(&finished), How::LimitReached);
    let calls = bed.calls();
    assert_eq!(calls.len(), 1);
    let given = |name| option(&calls[0], name).unwrap();
    assert_eq!(given("bs"), "1m");
    assert_eq!(given("iodepth"), "8");
    assert_eq!(given("ramp_time"), "1");
    let milliseconds = given("runtime").trim_end_matches("ms").parse::<u64>();
    assert!((1000..=2500).contains(&milliseconds.unwrap()), "{calls:?}");
    // It was cut, and had measured for long enough.
    assert_eq!(repeats(&finished), 1);
}

/// The value of an option in the arguments of a job.
fn option(call: &str, name: &str) -> Option<String> {
    let start = format!("--{name}=");
    let found = call.split(' ').find_map(|word| word.strip_prefix(&start))?;
    Some(found.to_owned())
}

#[test]
fn a_job_that_does_not_tell_what_it_wrote_makes_the_count_inconclusive() {
    let bed = Bed::new(STUBBORN);
    let finished = bed.run(limited(quick(1), 1 << 30, 10 * SECOND));
    assert_eq!(how(&finished), How::LimitReached);
    let end = finished.state.end.unwrap();
    assert!(end.written.is_incomplete);
    let limit = end.limit.unwrap();
    assert_eq!(limit.bytes, Kept::Inconclusive);
    // The guard took its time to kill it.
    assert!(limit.late.unwrap() > Duration::ZERO);
}

#[test]
fn a_write_that_hangs_over_the_limit_is_asked_to_stop_at_it_and_is_late() {
    // One request of the file writer hangs from the start until 4 s after the limit.
    let is_released = AtomicBool::new(false);
    let requests = AtomicU64::new(0);
    let asked_at: Mutex<Option<Duration>> = Mutex::new(None);
    let clock = FakeClock::with(|now| {
        // A little after the limit the writer has been told, and gets the time to see it.
        while now >= 110 * SECOND + SECOND / 5 && asked_at.lock().unwrap().is_none() {
            thread::yield_now();
        }
        if now >= 114 * SECOND {
            is_released.store(true, Ordering::Release);
        }
    });
    let writer = |_: &File, progress: &Progress| {
        while !progress.is_stopped() || !is_released.load(Ordering::Acquire) {
            if progress.is_stopped() {
                asked_at.lock().unwrap().get_or_insert_with(|| clock.now());
            }
            thread::yield_now();
        }
        requests.fetch_add(1, Ordering::AcqRel);
        progress.add(MIB);
        Ok(Written {
            bytes: progress.written(),
            is_complete: false,
        })
    };
    let bed = Bed::new(WORK);
    let test = limited(quick(1), 1 << 30, 10 * SECOND);
    let finished = bed
        .run_with(test, &clock, &writer, &Stop::new(), &mut |_| ())
        .unwrap();
    assert_eq!(how(&finished), How::LimitReached);
    assert_eq!(requests.load(Ordering::Acquire), 1);
    let asked_at = asked_at.lock().unwrap().unwrap();
    assert!(asked_at >= 110 * SECOND, "{asked_at:?}");
    assert!(asked_at < 111 * SECOND, "{asked_at:?}");
    let end = finished.state.end.unwrap();
    assert_eq!(end.written.bytes, MIB);
    let late = end.limit.unwrap().late.unwrap();
    assert!(late >= 4 * SECOND, "{late:?}");
    assert_eq!(bed.calls(), [""; 0]);
}

#[test]
fn one_run_at_a_time() {
    let bed = Bed::new(WORK);
    let mut refused = 0;
    let finished = bed
        .run_with(
            quick(1),
            &FakeClock::new(),
            &whole_file,
            &Stop::new(),
            &mut |event| {
                if is_job(&event.kind) {
                    let second = bed.run_with(
                        quick(1),
                        &FakeClock::new(),
                        &whole_file,
                        &Stop::new(),
                        &mut |_| panic!("the second run started"),
                    );
                    assert!(matches!(
                        second,
                        Err(StartError::Locked(AcquireError::AlreadyRunning))
                    ));
                    refused += 1;
                }
            },
        )
        .unwrap();
    assert_eq!((how(&finished), refused), (How::Finished, 8));
    assert_eq!(bed.records(), 1);
}

#[test]
fn a_fio_whose_guard_was_killed_holds_up_the_next_run() {
    let script = "[[ -e $here/again ]] || { : >\"$here/again\"; kill -KILL $PPID; sleep 3; }; ";
    let bed = Bed::new(&format!("{script}{WORK}"));
    let finished = bed.run(quick(1));
    // It does not wait for that fio, and says why it ended.
    assert!(matches!(
        how(&finished),
        How::Failed(Failure::FioFailed(why)) if why.contains("guard")
    ));
    let next = || {
        bed.run_with(
            quick(1),
            &FakeClock::new(),
            &whole_file,
            &Stop::new(),
            &mut |_| (),
        )
    };
    assert!(matches!(
        next(),
        Err(StartError::Locked(AcquireError::PreviousEnding))
    ));
    thread::sleep(4 * SECOND);
    assert_eq!(how(&next().unwrap()), How::Finished);
}

#[test]
fn the_speed_of_the_first_file_settles_the_size() {
    // 20 MB/s: 256 MiB are written in the time there is for a file, 1 GiB is not. The clock waits for
    // the writer, or a busy computer would make the drive slower.
    let is_writing = AtomicBool::new(true);
    let written_until = AtomicU64::new(0);
    let clock = FakeClock::with(|now| {
        while is_writing.load(Ordering::Acquire)
            && u128::from(written_until.load(Ordering::Acquire)) < now.as_millis()
        {
            thread::yield_now();
        }
    });
    let writer = |file: &File, progress: &Progress| {
        let start = clock.now();
        is_writing.store(true, Ordering::Release);
        while progress.written() < progress.size() {
            let now = clock.now();
            let time = u64::try_from(now.saturating_sub(start).as_millis()).unwrap();
            let until_now = (time * 20_000).min(progress.size());
            progress.add(until_now.saturating_sub(progress.written()));
            let now = u64::try_from(now.as_millis()).unwrap();
            written_until.store(now, Ordering::Release);
            thread::yield_now();
        }
        is_writing.store(false, Ordering::Release);
        file.set_len(progress.size()).unwrap();
        Ok(Written {
            bytes: progress.written(),
            is_complete: true,
        })
    };
    let test = Test {
        kind: Kind::Quick(Quick {
            rounds: Rounds::new(2).unwrap(),
            directions: Directions::ReadingOnly,
            ..Quick::default()
        }),
        limit: None,
    };
    let bed = Bed::new(WORK);
    let mut events = Vec::new();
    let finished = bed
        .run_with(test, &clock, &writer, &Stop::new(), &mut |event| {
            events.push(event.clone());
        })
        .unwrap();
    assert_eq!(how(&finished), How::Finished);
    assert_eq!(finished.state.file_size, Some(FileSize::Mib256));
    let settled: Vec<&RunEvent> = events
        .iter()
        .filter(|event| matches!(event.kind, EventKind::SizeSettled(_)))
        .collect();
    assert_eq!(settled.len(), 1);
    assert!(settled[0].at >= 3 * SECOND, "{:?}", settled[0].at);
    assert!(settled[0].at < 5 * SECOND, "{:?}", settled[0].at);
    // How fast it was is told just before, also where the drive has no counters.
    let settling = events.iter().find_map(|event| {
        if let EventKind::Settling(speed) = event.kind {
            Some((event.at, speed))
        } else {
            None
        }
    });
    let (at, speed) = settling.unwrap();
    assert!(
        at <= settled[0].at && speed.abs_diff(20_000_000) < 2_000_000,
        "{speed}"
    );
    let sizes: Vec<u64> = events
        .iter()
        .filter_map(|event| {
            if let EventKind::FileWritten { bytes, .. } = event.kind {
                Some(bytes)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(sizes, [256 * MIB; 2]);
    assert!(bed.calls().iter().all(|call| call.contains("--size=256m")));
}

/// Runs a sustained write on a drive that writes at 400 MB/s and, from `slow_after` on, at 100 MB/s.
fn sustained_on(script: &str, slow_after: u64, test: Test) -> (Finished, usize) {
    // The clock moves the counters, so the script leaves them alone.
    let bed = Bed::new(&script.replace("work", "answer"));
    let started = Mutex::new(None);
    let stat = bed.tree.path().join(STAT.trim_start_matches('/'));
    let clock = FakeClock::with(|now| {
        if let Some(started) = *started.lock().unwrap() {
            let time = u64::try_from(now.saturating_sub(started).as_millis()).unwrap();
            let fast = time.min(slow_after * 1000);
            let sectors = (fast * 400_000 + (time - fast) * 100_000) / 512;
            fs::write(&stat, format!("0 0 0 0 0 0 {sectors} 0 0 0 0\n")).unwrap();
        }
    });
    let mut live = 0;
    let finished = bed
        .run_with(test, &clock, &whole_file, &Stop::new(), &mut |event| {
            if is_job(&event.kind) {
                *started.lock().unwrap() = Some(clock.now());
            }
            if let EventKind::Live(_) = event.kind {
                live += 1;
            }
        })
        .unwrap();
    assert!(bed.is_clean());
    (finished, live)
}

#[test]
fn a_sustained_write_ends_with_its_drop() {
    let (finished, live) = sustained_on(UNTIL_STOPPED, 20, sustained());
    assert_eq!(how(&finished), How::Finished);
    let seconds = &finished.state.seconds;
    let is_near = |speed: u64, wanted: u64| speed.abs_diff(wanted) * 20 < wanted;
    assert!(
        seconds[..19]
            .iter()
            .all(|speed| is_near(*speed, 400_000_000)),
        "{seconds:?}"
    );
    let Some(Course::Dropped(drop)) = finished.state.results().sustained.unwrap().course else {
        panic!("{seconds:?}");
    };
    assert!(drop.after.abs_diff(20 * SECOND) <= SECOND, "{drop:?}");
    assert!(is_near(drop.speed_after, 100_000_000), "{drop:?}");
    // Held for 20 s and then stopped: not until its limit of 2 minutes.
    assert!((40..110).contains(&seconds.len()), "{seconds:?}");
    // Four times a second.
    assert!((3 * seconds.len()..=5 * seconds.len()).contains(&live));
    assert_eq!(repeats(&finished), 1);
    let shape = finished.state.values[0].id.shape;
    assert_eq!(shape.access, Access::Sequential);
}

#[test]
fn a_drop_counts_without_the_answer_of_fio() {
    // A slow drive can need longer for its last requests than the guard waits.
    let (finished, _) = sustained_on(STUBBORN, 20, sustained());
    assert_eq!(how(&finished), How::Finished);
    let results = finished.state.results();
    assert!(matches!(
        results.sustained.unwrap().course,
        Some(Course::Dropped(_))
    ));
    // The course is the drive's own count. What fio says is missing, and nothing takes its place.
    assert_eq!(results.values, []);
    assert!(finished.state.end.unwrap().written.is_incomplete);
    assert!(finished.record.is_some());
}

#[test]
fn a_sustained_write_that_reaches_the_limit_keeps_its_course() {
    let test = limited(sustained(), 1 << 35, 30 * SECOND);
    let (finished, _) = sustained_on(UNTIL_STOPPED, 1000, test);
    assert_eq!(how(&finished), How::LimitReached);
    let results = finished.state.results();
    assert_eq!(results.sustained.unwrap().course, Some(Course::NoDrop));
    assert_eq!(results.values.len(), 1);
    // Those of the time until fio has ended are there too.
    assert!(finished.state.seconds.len() >= 28);
}

#[test]
fn a_test_that_cannot_run_leaves_no_trace() {
    let start = |bed: &Bed, test| {
        let started = bed.run_with(
            test,
            &FakeClock::new(),
            &whole_file,
            &Stop::new(),
            &mut |_| panic!("the run started"),
        );
        assert_eq!(bed.records(), 0);
        assert_eq!(fs::read_dir(bed.path("place")).unwrap().count(), 0);
        started.unwrap_err()
    };
    let mut bed = Bed::new(WORK);
    bed.mount().file_system = "vfat".to_owned();
    assert!(matches!(
        start(&bed, sustained()),
        StartError::Refused(Refusal::FileFilledWithZeros)
    ));
    // The drive is listed, and its counters cannot be read.
    for change in [
        |stat: &Path| fs::remove_file(stat).unwrap(),
        |stat: &Path| fs::write(stat, "something else\n").unwrap(),
    ] {
        let bed = Bed::new(WORK);
        change(&bed.tree.path().join(STAT.trim_start_matches('/')));
        assert!(matches!(
            start(&bed, sustained()),
            StartError::Refused(Refusal::NoCounters)
        ));
        assert_eq!(bed.calls(), [""; 0]);
    }
    let mut bed = Bed::new(WORK);
    bed.place.mount = Reading::NoValue(machine::Reason::NoSuchFile);
    assert!(matches!(start(&bed, quick(1)), StartError::PlaceUnknown));
    let bed = Bed::new(WORK);
    fs::write(bed.path("fio/version"), "fio-3.40\n").unwrap();
    let old = FioVersion {
        minor: OLDEST_FIO.minor - 1,
        ..OLDEST_FIO
    };
    assert!(matches!(
        start(&bed, quick(1)),
        StartError::Refused(Refusal::FioTooOld(found)) if found == old
    ));
    fs::write(bed.path("fio/version"), "something else\n").unwrap();
    assert!(matches!(start(&bed, quick(1)), StartError::Fio(_)));
    fs::remove_file(bed.path("fio/fio")).unwrap();
    assert!(matches!(
        start(&bed, quick(1)),
        StartError::Refused(Refusal::FioMissing)
    ));
}

/// Every file below `directory`, with what is in it.
fn contents(directory: &Path) -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.push((path.clone(), String::new()));
            found.extend(contents(&path));
        } else {
            let text = fs::read_to_string(&path).unwrap();
            found.push((path, text));
        }
    }
    found.sort();
    found
}

/// Another filesystem is mounted at the place since it was read, and the application's own files are on it: those
/// of whoever used it before stay as they are.
#[test]
fn a_place_that_is_another_one_now_starts_nothing_and_changes_nothing() {
    /// What has changed since the place was read.
    #[derive(Clone, Copy, Debug)]
    enum Change {
        Nothing,
        FileSystem,
        Device,
        Subvolume,
        MountedAgain,
        Gone,
    }
    let started = |change: Change, is_own_storage: bool, has_folder: bool| {
        let mut bed = Bed::new(WORK);
        if is_own_storage {
            bed.place.is_own_storage = true;
        }
        let path = bed.place.path.clone();
        if !has_folder {
            fs::remove_dir(bed.tree.path().join(path.trim_start_matches('/'))).unwrap();
        }
        // Somebody's: a list of folders to remove, and a record without an end.
        fs::create_dir_all(bed.path("data/runs/20260101-theirs")).unwrap();
        fs::create_dir(bed.path("state")).unwrap();
        fs::write(bed.path("state/pending.json"), "theirs").unwrap();
        let dir = bed.dir.path();
        let id = live_mount(dir);
        match change {
            Change::Nothing => {}
            Change::FileSystem => {
                bed.tree
                    .file(&format!("/run/udev/data/b{DEVICE}"), udev("uuid-2"));
            }
            Change::Device => {
                bed.tree
                    .file(MOUNTS, mount_table(id, "8:2", "/", dir))
                    .file("/run/udev/data/b8:2", udev(UUID));
            }
            Change::Subvolume => {
                bed.tree
                    .file(MOUNTS, mount_table(id, DEVICE, "/@other", dir));
            }
            Change::MountedAgain => {
                bed.tree.file(MOUNTS, mount_table(id + 1, DEVICE, "/", dir));
                let fakes = Fakes::new().mount_ids(&path, [Ok(id + 1)]);
                bed.root = Root::live_with(bed.tree.path(), fakes);
            }
            Change::Gone => {
                fs::remove_dir(bed.tree.path().join(path.trim_start_matches('/'))).unwrap();
            }
        }
        let theirs = || [contents(&bed.path("data")), contents(&bed.path("state"))];
        let before = theirs();
        let started = bed.run_with(
            quick(1),
            &FakeClock::new(),
            &whole_file,
            &Stop::new(),
            &mut |_| (),
        );
        let is_untouched = theirs() == before;
        assert_eq!(fs::read_dir(bed.path("place")).unwrap().count(), 0);
        (started, is_untouched)
    };
    for change in [
        Change::FileSystem,
        Change::Device,
        Change::Subvolume,
        Change::MountedAgain,
        Change::Gone,
    ] {
        let (result, is_untouched) = started(change, false, true);
        assert!(
            matches!(result, Err(StartError::PlaceChanged)),
            "{change:?}: {result:?}"
        );
        assert!(is_untouched, "{change:?}");
    }
    // The application's own storage may not be there yet: the folder above it answers for it.
    for has_folder in [true, false] {
        let (result, is_untouched) = started(Change::FileSystem, true, has_folder);
        assert!(
            matches!(result, Err(StartError::PlaceChanged)),
            "{has_folder}: {result:?}"
        );
        assert!(is_untouched, "{has_folder}");
        // The control: on the same filesystem the run begins, and writes.
        let (result, is_untouched) = started(Change::Nothing, true, has_folder);
        assert_eq!(how(&result.unwrap()), How::Finished, "{has_folder}");
        assert!(!is_untouched, "{has_folder}");
    }
}
