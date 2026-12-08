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

//! The harness of development builds: parts of `bench` run from the command line, before GTK starts
//! (docs/architecture.md, "Testing"). Its words are for developers and not translated.

use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
    thread,
};

use bench::{
    analysis::{Load, Power, WATCHED, warnings},
    event::How,
    file::{
        CreateError, Layout, Location, Outcome, ParseRunIdError, Pending, Progress, RunFolder,
        RunId, WriteError, recover, write,
    },
    fio::{Engine, JobError, Report, StartError, VersionError},
    lock::{AcquireError, ActiveRun},
    record::{Runs, Status},
    runner::{self, Environment, Request, Stop},
    schedule::{DriveCounters, Folder, Job, PlaceFacts, Refusal, Schedule, Work},
    speed::Speed,
    test::{Access, FileSize, FileSizeSetting, Kind, Quick, Test},
    time::{Clock as _, SystemClock},
};
use gtk::{gio, glib, prelude::*};
use machine::{
    Root, counters,
    drives::{self, Behind},
    load,
    places::{self, Place},
    power,
};

use crate::{
    cli::options::{self, Options},
    config,
    paths::{self, Paths},
    words::format::printable,
};

const USAGE: &str = "Usage:
  podokes harness test-file --place PATH --size N(MiB|GiB) [--keep]
      Write one test file in a new folder in the place PATH, and remove it unless --keep is given.
  podokes harness jobs --place PATH [--engine io_uring|libaio]
      Run each job of the quick test once, on files of 64 MiB in a new folder in the place PATH, and
      remove it. Without --engine, libaio is used only where the system refuses io_uring.
  podokes harness run TEST [--place PATH] [OPTIONS]
      Run a test with the options of podokes run and print every event as it is.
  podokes harness replay RUN
      Read the record of a run and print, as JSON, what it gives.
  podokes harness warnings --place PATH
      Look at the computer and the drive of the place PATH for 5 s, and print what is read and what a
      test there would warn of before its start.
  podokes harness clean
      Remove the folders that earlier runs left.";

/// The exit status for arguments that are not understood.
const USAGE_ERROR: u8 = 2;

#[derive(Debug, PartialEq, Eq)]
enum Command {
    TestFile {
        place: String,
        size: u64,
        keep: bool,
    },
    Jobs {
        place: String,
        engine: Option<Engine>,
    },
    Run(Options),
    Warnings(String),
    Replay(String),
    Clean,
}

#[derive(Debug, thiserror::Error)]
enum HarnessError {
    #[error("the places cannot be read: {0:?}")]
    NoPlaces(machine::Reason),
    #[error("{0} is not a place that can be tested. The places are:\n  {1}")]
    NoSuchPlace(String, String),
    #[error("{0} bytes would leave less than 10 % of the free space")]
    NoSpace(u64),
    #[error(transparent)]
    Lock(#[from] AcquireError),
    #[error(transparent)]
    Folder(#[from] CreateError),
    #[error(transparent)]
    Write(#[from] WriteError),
    #[error(transparent)]
    Test(#[from] Refusal),
    #[error(transparent)]
    Version(#[from] VersionError),
    #[error(transparent)]
    Start(#[from] StartError),
    #[error(transparent)]
    Job(#[from] JobError),
    #[error(transparent)]
    Run(#[from] runner::StartError),
    #[error("the test ended with {0:?}")]
    Ended(How),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Runs the harness if `arguments`, those after the program's name, ask for it.
pub(crate) fn run(arguments: impl IntoIterator<Item = OsString>) -> Option<glib::ExitCode> {
    let mut arguments = arguments.into_iter();
    if arguments.next()? != "harness" {
        return None;
    }
    let Some(command) = parse(arguments) else {
        let _ = writeln!(io::stderr(), "{USAGE}");
        return Some(glib::ExitCode::from(USAGE_ERROR));
    };
    let done = match command {
        Command::TestFile { place, size, keep } => test_file(&place, size, keep),
        Command::Jobs { place, engine } => jobs(&place, engine),
        Command::Run(options) => run_test(&options),
        Command::Warnings(place) => warn_of(&place),
        Command::Replay(run) => replay(&run),
        Command::Clean => clean(),
    };
    Some(match done {
        Ok(()) => glib::ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr(), "podokes: {error}");
            glib::ExitCode::FAILURE
        }
    })
}

/// `path` as it can stand in a line.
fn shown(path: &Path) -> String {
    printable(&path.to_string_lossy())
}

fn parse(arguments: impl Iterator<Item = OsString>) -> Option<Command> {
    let mut arguments = arguments.map(|argument| argument.into_string().ok());
    let command = arguments.next()??;
    if command == "clean" {
        return arguments.next().is_none().then_some(Command::Clean);
    }
    match command.as_str() {
        "run" => {
            let arguments: Option<Vec<String>> = arguments.collect();
            return Options::parse(&arguments?).ok().map(Command::Run);
        }
        "replay" => {
            let run = arguments.next()??;
            return arguments.next().is_none().then_some(Command::Replay(run));
        }
        _ => {}
    }
    let (mut place, mut size, mut keep, mut engine) = (None, None, false, None);
    while let Some(argument) = arguments.next() {
        match (command.as_str(), argument?.as_str()) {
            (_, "--place") => place = Some(arguments.next()??),
            ("test-file", "--size") => size = Some(options::size(&arguments.next()??)?),
            ("test-file", "--keep") => keep = true,
            ("jobs", "--engine") => engine = Some(parse_engine(&arguments.next()??)?),
            _ => return None,
        }
    }
    match command.as_str() {
        "test-file" => Some(Command::TestFile {
            place: place?,
            size: size?,
            keep,
        }),
        "jobs" => Some(Command::Jobs {
            place: place?,
            engine,
        }),
        "warnings" => place.map(Command::Warnings),
        _ => None,
    }
}

fn parse_engine(text: &str) -> Option<Engine> {
    [Engine::IoUring, Engine::Libaio]
        .into_iter()
        .find(|engine| engine.name() == text)
}

fn read_places() -> Result<Vec<Place>, HarnessError> {
    let storage = Paths::live().data;
    let places = places::read(&Root::live("/"), &storage.to_string_lossy());
    match places {
        machine::Reading::Value(places) => Ok(places),
        machine::Reading::NoValue(reason) => Err(HarnessError::NoPlaces(reason)),
    }
}

/// The place at the path `wanted` among `places`, if a test can run there.
fn find_place<'places>(
    places: &'places [Place],
    wanted: &str,
) -> Result<&'places Place, HarnessError> {
    let canonical = fs::canonicalize(wanted).unwrap_or_else(|_| PathBuf::from(wanted));
    places
        .iter()
        .filter(|place| Path::new(&place.path) == canonical)
        .find(|place| {
            let mount = place.mount.value();
            mount.is_some_and(|mount| mount.obstacle.is_none())
        })
        .ok_or_else(|| {
            let paths: Vec<String> = places.iter().map(|place| printable(&place.path)).collect();
            HarnessError::NoSuchPlace(printable(wanted), paths.join("\n  "))
        })
}

/// What a test has to know of the place at `wanted`, and where its folder goes.
fn look_at(wanted: &str) -> Result<(PlaceFacts, Location), HarnessError> {
    let places = read_places()?;
    let place = find_place(&places, wanted)?;
    let counters = DriveCounters::try_read(&Root::live("/"), place);
    PlaceFacts::of(place, &[], counters)
        .zip(Location::of(place))
        .ok_or(HarnessError::Run(runner::StartError::PlaceUnknown))
}

fn test_file(wanted: &str, size: u64, keep: bool) -> Result<(), HarnessError> {
    let run = ActiveRun::acquire(&Paths::live().data)?;
    let (place, location) = look_at(wanted)?;
    if size > place.free_bytes / 10 * 9 {
        return Err(HarnessError::NoSpace(size));
    }

    let mut pending = Pending::open(&Paths::live().state, &run)?;
    let folder = RunFolder::create(&mut pending, location, RunId::random()?)?;
    let path = folder.file_path(Folder::Drive);
    let written = write_file(&folder, Folder::Drive, size).map(drop);
    if keep && written.is_ok() {
        writeln!(io::stdout(), "Kept {}", shown(&path))?;
        return Ok(());
    }
    finish(folder, &mut pending, written)
}

/// Removes the folder, whatever came of the `work` in it.
fn finish(
    folder: RunFolder,
    pending: &mut Pending<'_>,
    work: Result<(), HarnessError>,
) -> Result<(), HarnessError> {
    let path = folder.path();
    let removed = folder.remove(pending);
    // What went wrong first is what is told.
    work?;
    let outcome = removed?;
    writeln!(io::stdout(), "{outcome:?} {}", shown(&path))?;
    if outcome == Outcome::Removed {
        Ok(())
    } else {
        Err(io::Error::other("the folder of the test is left").into())
    }
}

fn write_file(folder: &RunFolder, of: Folder, size: u64) -> Result<File, HarnessError> {
    let clock = SystemClock::new();
    let file = folder.new_file(of)?;
    let start = clock.now();
    let written = write(&file, &Progress::new(size), Layout::default())?;
    let time = clock.now().saturating_sub(start);
    let speed = Speed::of(written.bytes, time).map_or(0, Speed::bytes_per_second);
    writeln!(
        io::stdout(),
        "Wrote {} bytes in {:.3} s, {} MB/s",
        written.bytes,
        time.as_secs_f64(),
        speed / 1_000_000
    )?;
    Ok(file)
}

fn jobs(wanted: &str, engine: Option<Engine>) -> Result<(), HarnessError> {
    let run = ActiveRun::acquire(&Paths::live().data)?;
    let (place, location) = look_at(wanted)?;
    let version = paths::fio().version()?;
    let quick = Quick {
        file_size: FileSizeSetting::Fixed(FileSize::Mib64),
        ..Quick::default()
    };
    let test = Test {
        kind: Kind::Quick(quick),
        limit: None,
    };
    let jobs = Schedule::new(test, &place, Some(version))?.jobs(1);

    let mut pending = Pending::open(&Paths::live().state, &run)?;
    let folder = RunFolder::create(&mut pending, location, RunId::random()?)?;
    let done = run_jobs(&folder, &jobs, engine, &run);
    finish(folder, &mut pending, done)
}

fn run_jobs(
    folder: &RunFolder,
    jobs: &[Job],
    engine: Option<Engine>,
    run: &ActiveRun,
) -> Result<(), HarnessError> {
    let fio = paths::fio();
    writeln!(io::stdout(), "Guard {}", fio.guard.display())?;
    let mut using = engine.unwrap_or(Engine::IoUring);
    for of in [Folder::Drive, Folder::NormalFiles] {
        let jobs: Vec<&Job> = jobs.iter().filter(|job| job.folder == of).collect();
        let Some(bytes) = jobs.iter().map(|job| job.file_bytes).max() else {
            continue;
        };
        let file = write_file(folder, of, bytes)?;
        for job in jobs {
            let run_with = |engine| -> Result<Report, HarnessError> {
                let ended = fio.start(job, engine, &file, run)?.wait()?;
                Ok(ended.report(job, engine)?)
            };
            let report = match run_with(using) {
                Err(HarnessError::Job(JobError::EngineRefused)) if engine.is_none() => {
                    using = Engine::Libaio;
                    run_with(using)?
                }
                report => report?,
            };
            tell(job, using, &report)?;
        }
    }
    Ok(())
}

fn tell(job: &Job, engine: Engine, report: &Report) -> io::Result<()> {
    let access = match job.shape.access {
        Access::Sequential => "sequential",
        Access::Random => "random",
    };
    let direction = match job.work {
        Work::Read { .. } => "read",
        Work::Write { .. } => "write",
    };
    writeln!(
        io::stdout(),
        "{} {:?} {access} {direction} {} KiB × {}: {} MB/s, {:.0} requests/s, {} µs",
        engine.name(),
        job.folder,
        job.shape.block_size / 1024,
        job.shape.depth,
        report.bytes_per_second / 1_000_000,
        report.requests_per_second,
        report.latency.unwrap_or_default().as_micros(),
    )
}

/// Runs a test as the application does and prints what happens.
fn run_test(options: &Options) -> Result<(), HarnessError> {
    let root = Root::live("/");
    let places = read_places()?;
    let drives = drives::read(&root);
    let clock = SystemClock::new();
    let storage = Paths::live().data;
    let place = options
        .place
        .as_deref()
        .map_or(storage.as_path(), Path::new);
    let environment = Environment {
        clock: &clock,
        root: &root,
        fio: &paths::fio(),
        writer: &runner::fill,
        data: &storage,
        state: &Paths::live().state,
        version: config::VERSION,
    };
    let request = Request {
        test: options.test,
        place: find_place(&places, &place.to_string_lossy())?,
        places: &places,
        drives: drives.value().map_or(&[], Vec::as_slice),
    };
    let finished = runner::run(&environment, &request, &Stop::new(), &mut |event| {
        // Nobody may be left to read it.
        let _ = writeln!(
            io::stdout(),
            "{:.3} {:?}",
            event.at.as_secs_f64(),
            event.kind
        );
    })?;
    writeln!(io::stdout(), "{:#?}", finished.state.results())?;
    if let Some(record) = &finished.record {
        writeln!(io::stdout(), "Recorded in {}", shown(record))?;
    }
    match finished.state.end.map(|end| end.how) {
        Some(How::Finished) | None => Ok(()),
        Some(how) => Err(HarnessError::Ended(how)),
    }
}

/// Prints what a test in the place at `wanted` would warn of now, and from which readings.
fn warn_of(wanted: &str) -> Result<(), HarnessError> {
    let root = Root::live("/");
    let places = read_places()?;
    let mount = find_place(&places, wanted)?.mount.value();
    let drive = mount.and_then(|mount| match &mount.behind {
        Behind::Drive { name, .. } => Some(name.as_str()),
        Behind::NotOneDrive(_) | Behind::Unknown(_) => None,
    });
    let look = || Load {
        drive: drive.and_then(|name| counters::read(&root, name).value().copied()),
        processor: load::read(&root).value().copied(),
    };
    let clock = SystemClock::new();
    let before = look();
    thread::sleep(WATCHED);
    let (after, elapsed) = (look(), clock.now());
    let power = Power {
        source: power::read(&root).value().copied(),
        is_saving: gio::PowerProfileMonitor::get_default().is_power_saver_enabled(),
    };
    writeln!(
        io::stdout(),
        "Drive {:?}\nProcessor busy {:?}\nPower {power:?}\nWarnings {:?}",
        before
            .drive
            .zip(after.drive)
            .and_then(|(before, after)| after.since(before)),
        before
            .processor
            .zip(after.processor)
            .and_then(|(before, after)| after.busy_since(before)),
        warnings(before, after, elapsed, power)
    )?;
    Ok(())
}

/// Prints what the record of the run `id` gives.
fn replay(id: &str) -> Result<(), HarnessError> {
    let id: RunId = id
        .parse()
        .map_err(|error: ParseRunIdError| io::Error::other(error.to_string()))?;
    let loaded = Runs::new(&Paths::live().data)
        .load(&id)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let told = serde_json::json!({
        "ended": loaded.status == Status::Ended,
        "damaged": loaded.is_damaged,
        "results": loaded.results,
        "replayed": loaded.state.results(),
        "end": loaded.state.end,
    });
    writeln!(io::stdout(), "{told}")?;
    Ok(())
}

/// Removes the folders that earlier runs left.
fn clean() -> Result<(), HarnessError> {
    let run = ActiveRun::acquire(&Paths::live().data)?;
    let locations: Vec<Location> = read_places()?.iter().filter_map(Location::of).collect();
    let mut pending = Pending::open(&Paths::live().state, &run)?;
    let recovered = recover(&mut pending, &locations, None);
    for item in &recovered {
        let path = item
            .path
            .as_ref()
            .map_or_else(|| item.run.to_string(), |path| shown(path));
        writeln!(io::stdout(), "{:?} {path}", item.outcome)?;
    }
    if recovered
        .iter()
        .any(|item| matches!(item.outcome, Outcome::Kept(_)))
    {
        return Err(io::Error::other("some folders are still on the list").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use bench::test::GIB;

    use super::*;

    fn parsed(arguments: &str) -> Option<Command> {
        parse(arguments.split_whitespace().map(OsString::from))
    }

    #[test]
    fn the_harness_takes_its_own_arguments_only() {
        assert!(run(["run", "quick"].map(OsString::from)).is_none());
        assert!(run([]).is_none());
        assert_eq!(parsed("clean"), Some(Command::Clean));
        assert_eq!(
            parsed("test-file --size 2GiB --place /mnt/x --keep"),
            Some(Command::TestFile {
                place: "/mnt/x".to_owned(),
                size: 2 * GIB,
                keep: true
            })
        );
        assert_eq!(
            parsed("jobs --place /mnt/x --engine libaio"),
            Some(Command::Jobs {
                place: "/mnt/x".to_owned(),
                engine: Some(Engine::Libaio),
            })
        );
        assert_eq!(
            parsed("run block-sizes --place /mnt/x"),
            Options::parse(&["block-sizes", "--place", "/mnt/x"].map(str::to_owned))
                .ok()
                .map(Command::Run)
        );
        assert_eq!(
            parsed("warnings --place /mnt/x"),
            Some(Command::Warnings("/mnt/x".to_owned()))
        );
        assert_eq!(parsed("replay 1f"), Some(Command::Replay("1f".to_owned())));
        for bad in [
            "",
            "run",
            "warnings",
            "warnings --place /mnt/x --size 1GiB",
            "replay",
            "replay a b",
            "run other --place /mnt/x",
            "run --place /mnt/x quick",
            "jobs",
            "jobs --place /mnt/x --engine psync",
            "jobs --place /mnt/x --size 1GiB",
            "other --place /mnt/x",
            "clean all",
            "test-file",
            "test-file --place /mnt/x",
            "test-file --place /mnt/x --size",
            "test-file --place /mnt/x --size 0MiB",
            "test-file --place /mnt/x --size 5",
            "test-file --place /mnt/x --size 99999999999999GiB",
            "test-file --place /mnt/x --size 1GiB --force",
        ] {
            assert_eq!(parsed(bad), None, "{bad}");
        }
    }
}
