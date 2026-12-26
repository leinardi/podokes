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

//! The jobs with a real fio, on the disk of the build directory: `meson test` of the Devel Flatpak
//! runs them with the bundled one (src/meson.build). By hand:
//! `PODOKES_FIO=/usr/bin/fio cargo test -p bench --test real_fio -- --ignored`.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a helper has no #[test], and its failure is the test's"
)]

use std::{
    env,
    fs::{self, File},
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
    process::{Command, Output},
    time::Duration,
};

use bench::{
    event::{How, Leftover},
    file::{Layout, Progress, write},
    fio::{Engine, Fio, JobError, Report, Target, TestFiles, arguments, snippet},
    lock::ActiveRun,
    record::load_from,
    runner::{self, Environment, Request, StartError, Stop},
    schedule::{
        DriveCounters, FioVersion, Folder, Job, OLDEST_FIO, PlaceFacts, Refusal, Schedule, Work,
    },
    test::{
        Amount, Directions, FileSize, FileSizeSetting, Kind, MIB, Quick, Rounds, SustainedWrite,
        Test, Workload, Workloads,
    },
    time::SystemClock,
    verify::Trust,
};
use machine::{
    Root,
    drives::{Behind, NotOneDrive},
    places,
};
use tempfile::TempDir;

/// Shorter than in a test: that fio takes the job is what counts here.
const TIME: Duration = Duration::from_millis(200);

struct Bed {
    dir: TempDir,
    run: ActiveRun,
    fio: Fio,
    engine: Engine,
}

impl Bed {
    fn new() -> Self {
        // Not the temporary directory of the system, which may be in memory.
        let dir = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
        let run = ActiveRun::acquire(&dir.path().join("data")).unwrap();
        let fio = Fio {
            program: env::var_os("PODOKES_FIO")
                .expect("PODOKES_FIO names the fio to use")
                .into(),
            guard: env!("CARGO_BIN_EXE_podokes-fio-guard").into(),
        };
        let mut bed = Self {
            dir,
            run,
            fio,
            engine: Engine::IoUring,
        };
        // The rule of the runner: libaio only where the system refuses io_uring.
        let (_, file) = bed.file("probe", MIB);
        match bed.job(&short(Workload::LargeOne, MIB), &file) {
            Ok(_) => {}
            Err(JobError::EngineRefused) => bed.engine = Engine::Libaio,
            Err(error) => panic!("{error}"),
        }
        bed
    }

    fn file(&self, name: &str, size: u64) -> (PathBuf, File) {
        let path = self.dir.path().join(name);
        let file = File::create_new(&path).unwrap();
        let written = write(&file, &Progress::new(size), Layout::default()).unwrap();
        assert!(written.is_complete);
        (path, file)
    }

    fn job(&self, job: &Job, file: &File) -> Result<Report, JobError> {
        self.fio
            .start(job, self.engine, file, &self.run)
            .unwrap()
            .wait()
            .unwrap()
            .report(job, self.engine)
    }
}

/// A random or sequential write of all of a file of `size`.
fn short(workload: Workload, size: u64) -> Job {
    Job {
        folder: Folder::Drive,
        shape: workload.shape(),
        file_bytes: size,
        work: Work::Write {
            amount: size,
            at_most: Duration::from_secs(5),
        },
    }
}

/// `job` with less time and less to write.
fn shortened(job: Job) -> Job {
    let work = match job.work {
        Work::Read { warm_up, .. } => Work::Read {
            warm_up: warm_up.min(TIME),
            time: TIME,
        },
        Work::Write { amount, .. } => Work::Write {
            amount: amount.min(32 * MIB),
            at_most: TIME,
        },
    };
    Job { work, ..job }
}

fn hash(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap()
}

#[test]
#[ignore = "needs PODOKES_FIO: meson test of the Devel Flatpak sets it"]
fn fio_takes_every_job_of_the_three_tests() {
    let mut bed = Bed::new();
    let version = bed.fio.version().unwrap();
    assert!(version >= OLDEST_FIO, "{version}");
    let place = PlaceFacts {
        file_system: "ext4".to_owned(),
        total_bytes: 1 << 40,
        free_bytes: 1 << 40,
        drive_bytes: None,
        obstacle: None,
        counters: DriveCounters::Readable,
    };
    let quick = Quick {
        file_size: FileSizeSetting::Fixed(FileSize::Mib64),
        ..Quick::default()
    };
    let sustained = SustainedWrite::new(Duration::from_mins(1), Amount::Bytes(64 * MIB)).unwrap();
    // libaio works everywhere, so it is always tried; io_uring where the system allows it.
    let mut engines = vec![bed.engine];
    if bed.engine != Engine::Libaio {
        engines.push(Engine::Libaio);
    }
    let kinds = [
        Kind::Quick(quick),
        Kind::BlockSizes,
        Kind::SustainedWrite(sustained),
    ];
    for (engine, kind) in engines
        .into_iter()
        .flat_map(|engine| kinds.map(|kind| (engine, kind)))
    {
        bed.engine = engine;
        let test = Test { kind, limit: None };
        let jobs = Schedule::new(test, &place, Some(version)).unwrap().jobs(1);
        assert_ne!(jobs.len(), 0);
        let (path, file) = bed.file("file", 64 * MIB);
        let inode = fs::metadata(&path).unwrap().ino();
        for job in jobs {
            let job = shortened(Job {
                file_bytes: 64 * MIB,
                ..job
            });
            let report = bed
                .job(&job, &file)
                .unwrap_or_else(|error| panic!("{job:?}: {error}"));
            assert!(report.bytes > 0, "{job:?}");
            assert_eq!(
                report.fio.parse::<FioVersion>().unwrap(),
                version,
                "{job:?}"
            );
        }
        let after = fs::metadata(&path).unwrap();
        assert_eq!((after.ino(), after.len()), (inode, 64 * MIB));
        fs::remove_file(path).unwrap();
    }
}

#[test]
#[ignore = "needs PODOKES_FIO: meson test of the Devel Flatpak sets it"]
fn a_whole_run_ends_and_replays() {
    let Bed { dir, run, fio, .. } = Bed::new();
    drop(run);
    let storage = dir.path().join("storage");
    let root = Root::live("/");
    let places = places::read(&root, storage.to_str().unwrap());
    let places = places.value().unwrap();
    let place = places.iter().find(|place| place.is_own_storage).unwrap();
    fs::create_dir(&storage).unwrap();
    // Some runners of GitHub have their disk on two drives. No counters say what such a place wrote,
    // so it gets no sustained write.
    let is_on_several = matches!(
        place.mount.value().map(|mount| &mount.behind),
        Some(Behind::NotOneDrive(NotOneDrive::Several(_)))
    );
    let quick = Quick {
        file_size: FileSizeSetting::Fixed(FileSize::Mib64),
        rounds: Rounds::new(1).unwrap(),
        directions: Directions::ReadingAndWriting,
        workloads: Workloads::One(Workload::SmallOne),
    };
    let sustained = SustainedWrite::new(Duration::from_mins(1), Amount::Bytes(64 * MIB)).unwrap();
    for (kind, values, most) in [
        (Kind::Quick(quick), 2, 96 * MIB),
        (Kind::SustainedWrite(sustained), 1, 64 * MIB),
    ] {
        let is_sustained = matches!(kind, Kind::SustainedWrite(_));
        let finished = runner::run(
            &Environment {
                clock: &SystemClock::new(),
                root: &root,
                fio: &fio,
                writer: &runner::fill,
                data: &dir.path().join("data"),
                state: &dir.path().join("state"),
                version: "0.0.0",
            },
            &Request {
                test: Test { kind, limit: None },
                place,
                places,
                drives: &[],
            },
            &Stop::new(),
            &mut |_| (),
        );
        if is_sustained && is_on_several {
            assert!(
                matches!(finished, Err(StartError::Refused(Refusal::NoCounters))),
                "{finished:?}"
            );
            assert_eq!(fs::read_dir(&storage).unwrap().count(), 0);
            continue;
        }
        let finished = finished.unwrap_or_else(|error| panic!("{error:?} in {:?}", place.mount));
        let end = finished.state.end.as_ref().unwrap();
        assert_eq!(end.how, How::Finished);
        // On Btrfs both are done twice.
        assert!(end.written.bytes <= 2 * most, "{:?}", end.written);
        assert!(!end.written.is_incomplete);
        assert!(finished.state.values.len() >= values);
        for value in &finished.state.values {
            assert_ne!(value.trust(), Some(Trust::NotFromDrive), "{:?}", value.id);
        }
        assert_eq!(finished.state.leftover, Some(Leftover::None));
        assert_eq!(fs::read_dir(&storage).unwrap().count(), 0);
        let loaded = load_from(finished.record.as_ref().unwrap()).unwrap();
        assert_eq!(loaded.results, finished.state.results());
        assert!(!loaded.is_damaged);
    }
}

#[test]
#[ignore = "needs PODOKES_FIO: meson test of the Devel Flatpak sets it"]
fn the_file_that_was_checked_gets_the_writes_whatever_its_name() {
    let bed = Bed::new();
    let (path, file) = bed.file("file", 4 * MIB);
    let moved = bed.dir.path().join("moved");
    let before = hash(&path);
    // Between the check and the start, another file gets the name.
    fs::rename(&path, &moved).unwrap();
    drop(bed.file("file", 4 * MIB));
    let (other, stat) = (hash(&path), fs::metadata(&path).unwrap());
    let report = bed.job(&short(Workload::LargeOne, 4 * MIB), &file).unwrap();
    assert_eq!(report.bytes, 4 * MIB);
    assert_ne!(hash(&moved), before);
    let after = fs::metadata(&path).unwrap();
    assert_eq!(hash(&path), other);
    assert_eq!(
        (after.ino(), after.len(), after.mtime_nsec()),
        (stat.ino(), stat.len(), stat.mtime_nsec())
    );
}

#[test]
#[ignore = "needs PODOKES_FIO: meson test of the Devel Flatpak sets it"]
fn a_stopped_job_ends_soon_and_has_an_answer() {
    let bed = Bed::new();
    let (_, file) = bed.file("file", 4 * MIB);
    let job = Job {
        folder: Folder::Drive,
        shape: Workload::SmallOne.shape(),
        file_bytes: 4 * MIB,
        work: Work::Read {
            warm_up: Duration::ZERO,
            time: Duration::from_mins(1),
        },
    };
    let mut guarded = bed.fio.start(&job, bed.engine, &file, &bed.run).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert!(!guarded.has_ended().unwrap());
    guarded.stop().unwrap();
    let ended = guarded.wait().unwrap();
    assert!(ended.was_stopped(), "{ended:?}");
    let report = ended.report(&job, bed.engine).unwrap();
    assert!(report.bytes > 0);
    assert!(report.time < Duration::from_secs(3), "{report:?}");
}

#[test]
#[ignore = "needs PODOKES_FIO: meson test of the Devel Flatpak sets it"]
fn fio_makes_no_file() {
    let bed = Bed::new();
    let path = bed.dir.path().join("missing");
    let job = short(Workload::LargeOne, MIB);
    let output = Command::new(&bed.fio.program)
        .args(arguments(&job, bed.engine, Target::Path(&path)))
        .current_dir(bed.dir.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!path.exists());
}

#[test]
#[ignore = "needs PODOKES_FIO: meson test of the Devel Flatpak sets it"]
fn the_copied_commands_run_after_the_run() {
    let bed = Bed::new();
    let bin = bed.dir.path().join("bin");
    fs::create_dir(&bin).unwrap();
    std::os::unix::fs::symlink(&bed.fio.program, bin.join("fio")).unwrap();
    let folder = bed.dir.path().join("a b:c");
    fs::create_dir(&folder).unwrap();
    // As the clean-up of the run leaves it.
    let path = folder.join("podokes-test.tmp");
    let jobs = [short(Workload::SmallMany, 4 * MIB)];
    let files = TestFiles {
        drive: &path,
        normal: None,
    };
    let text = snippet(&jobs, bed.engine, files);
    let shell = |text: &str| -> Output {
        let mut command = Command::new("sh");
        command
            .env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .arg("-c")
            .arg(text);
        if let Some(libraries) = env::var_os("LD_LIBRARY_PATH") {
            command.env("LD_LIBRARY_PATH", libraries);
        }
        command.output().unwrap()
    };
    // The path of the run is gone: refused, and nothing is made.
    assert!(!shell(&text).status.success());
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
    // Too small: refused, and the file is as it was.
    fs::write(&path, vec![7; 1 << 20]).unwrap();
    let inode = fs::metadata(&path).unwrap().ino();
    assert!(!shell(&text).status.success());
    assert_eq!(fs::metadata(&path).unwrap().ino(), inode);
    assert_eq!(hash(&path), vec![7; 1 << 20]);
    // Prepared: the job runs on it.
    fs::write(&path, vec![7; 4 << 20]).unwrap();
    let output = shell(&text);
    assert!(output.status.success(), "{output:?}");
    let report = Report::parse(&output.stdout, &jobs[0], bed.engine).unwrap();
    assert_eq!(report.bytes, 4 * MIB);
    assert_ne!(hash(&path), vec![7; 4 << 20]);
}
