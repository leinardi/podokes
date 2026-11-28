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

//! The runner: does what a schedule says on the thread that calls it, and tells what happens.
//!
//! [`run`] owns a test from its lock to its record. The thread that calls it has to live until it
//! returns: the kernel ends fio when the thread that started its guard ends. Somebody else asks it to
//! end early through a [`Stop`].

mod steps;
mod watch;

use std::{
    fs::File,
    io,
    os::fd::AsFd,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use machine::{
    Bound, Reading, Reason, Root,
    drives::{Behind, Drive},
    places::{self, Place},
};
use rustix::io::Errno;
use signal_hook::consts::{SIGINT, SIGTERM};

use self::steps::Steps;
use crate::{
    event::{End, EventKind, Failure, How, Leftover, RunEvent},
    file::{
        CreateError, Layout, Location, Outcome, Pending, Progress, RunFolder, RunId, WriteError,
        Written, recover, write,
    },
    fio::{Fio, VersionError},
    lock::{AcquireError, ActiveRun},
    record::{DriveInfo, PlaceInfo, Recorder, RunInfo, Timing, Versions, identity_key, prune},
    schedule::{DriveCounters, PlaceFacts, Refusal, Schedule, drive_behind},
    state::RunState,
    terminal::TerminalKeys,
    test::Test,
    time::Clock,
};

/// The directory of the records, in that of the application's data.
pub const RUNS: &str = "runs";
/// Where the kernel tells its version.
const KERNEL: &str = "/proc/sys/kernel/osrelease";

/// What writes a test file: [`fill`], but in a test.
pub type Writer<'env> = dyn Fn(&File, &Progress) -> Result<Written, WriteError> + Sync + 'env;

/// Writes a test file with [`write()`].
///
/// # Errors
///
/// Those of [`write()`].
pub fn fill(file: &File, progress: &Progress) -> Result<Written, WriteError> {
    write(file, progress, Layout::default())
}

/// What a run needs from around it.
#[derive(Clone, Copy)]
pub struct Environment<'env> {
    /// The time.
    pub clock: &'env dyn Clock,
    /// The computer, for the counters of the drive.
    pub root: &'env Root,
    /// fio and its guard.
    pub fio: &'env Fio,
    /// What writes the test files.
    pub writer: &'env Writer<'env>,
    /// The directory of the application's data: the locks and the records.
    pub data: &'env Path,
    /// The directory of its state: the list of the folders to remove.
    pub state: &'env Path,
    /// The version of the application.
    pub version: &'env str,
}

/// What to run and where.
#[derive(Clone, Copy, Debug)]
pub struct Request<'env> {
    /// The test.
    pub test: Test,
    /// The place it runs in.
    pub place: &'env Place,
    /// Every place, as they are mounted now: folders of dead runs are removed from all of them.
    pub places: &'env [Place],
    /// The drives of the computer.
    pub drives: &'env [Drive],
}

/// Asks a run to stop, from any thread. It ends what runs, keeps what it has measured and cleans up.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    /// Nobody has asked yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// One that SIGINT and SIGTERM ask for from now on, for a run started from a terminal. The guard of
    /// fio has a process group of its own, so a Ctrl+C reaches the application only.
    ///
    /// # Errors
    ///
    /// A handler could not be installed.
    pub fn on_signals() -> io::Result<Self> {
        let stop = Self::new();
        for signal in [SIGINT, SIGTERM] {
            signal_hook::flag::register(signal, Arc::clone(&stop.0))?;
        }
        Ok(stop)
    }

    /// Reads the keys of `terminal` while what this returns lives: Ctrl+C then asks as SIGINT does.
    /// `None` when it is no terminal, or one that another program uses.
    ///
    /// # Errors
    ///
    /// Those of [`TerminalKeys::start`].
    pub fn on_terminal_keys(&self, terminal: impl AsFd) -> io::Result<Option<TerminalKeys>> {
        TerminalKeys::start(terminal, Arc::clone(&self.0))
    }

    /// Asks for it. It never waits.
    pub fn ask(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Whether somebody has.
    #[must_use]
    pub fn is_asked(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Why a run did not begin. There is no trace of it.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// Another run is active or still ending.
    #[error(transparent)]
    Locked(#[from] AcquireError),
    /// The test cannot run in that place.
    #[error(transparent)]
    Refused(#[from] Refusal),
    /// Nothing is known of what is mounted at the place.
    #[error("nothing is known of the place")]
    PlaceUnknown,
    /// Something else is mounted there than when the place was read, or nothing any more.
    #[error("what is mounted at the place has changed")]
    PlaceChanged,
    /// fio is there and does not work.
    #[error(transparent)]
    Fio(VersionError),
    /// The application's own files cannot be read or written.
    #[error("cannot use the files of Podokes: {0}")]
    Files(#[from] io::Error),
}

/// A run that is over.
#[derive(Clone, Debug, PartialEq)]
pub struct Finished {
    /// What ran and on what.
    pub info: RunInfo,
    /// What came of it.
    pub state: RunState,
    /// The directory of its record; `None` when it measured nothing or the record could not be
    /// finished.
    pub record: Option<PathBuf>,
}

/// Runs a test to its end and gives what came of it. Every event goes to the record and then to
/// `tell`, which must not take long.
///
/// # Errors
///
/// Why it did not begin. Whatever goes wrong later is how the run ended.
pub fn run(
    environment: &Environment<'_>,
    request: &Request<'_>,
    stop: &Stop,
    tell: &mut dyn FnMut(&RunEvent),
) -> Result<Finished, StartError> {
    // Before anything is written: the application's own files may be on what is mounted there now.
    is_still_there(environment.root, request.place)?;
    let active = ActiveRun::acquire(environment.data)?;
    let location = Location::of(request.place).ok_or(StartError::PlaceUnknown)?;
    let runs = environment.data.join(RUNS);
    if let Err(error) = prune(&runs, &active) {
        tracing::warn!("Empty records are left: {error}");
    }
    let mut pending = Pending::open(environment.state, &active)?;
    let has_removed = remove_leftovers(&mut pending, request.places);
    let place = look_again(environment.root, request.place, has_removed);
    let mount = place.mount.value().ok_or(StartError::PlaceUnknown)?;

    let version = match environment.fio.version() {
        Ok(version) => Some(version),
        Err(VersionError::Missing) => None,
        Err(error) => return Err(StartError::Fio(error)),
    };
    let counters_now = DriveCounters::try_read(environment.root, &place);
    let facts =
        PlaceFacts::of(&place, request.drives, counters_now).ok_or(StartError::PlaceUnknown)?;
    let schedule = Schedule::new(request.test, &facts, version)?;

    let info = RunInfo::new(
        RunId::random()?,
        environment.clock.unix_ms(),
        request.test,
        PlaceInfo::new(&place, mount),
        drive_behind(mount, request.drives).map(|drive| {
            let key = identity_key(environment.data, &active).inspect_err(|error| {
                tracing::warn!("The drive is known by its model only: {error}");
            });
            DriveInfo::new(drive, key.ok().as_ref())
        }),
        Versions {
            podokes: environment.version.to_owned(),
            fio: version,
            kernel: environment
                .root
                .read_text(KERNEL, Bound::ATTRIBUTE)
                .ok()
                .map(|text| text.trim().to_owned()),
        },
    );
    let recorder = Recorder::create(&runs, &info, timing(request))?;
    let mut log = Log {
        clock: environment.clock,
        started: environment.clock.now(),
        recorder,
        tell,
        has_failed: false,
    };
    let end = match RunFolder::create(&mut pending, location, info.id.clone()) {
        Ok(folder) => {
            let steps = Steps::new(
                environment,
                &active,
                &folder,
                &mount.behind,
                schedule,
                stop,
                &mut log,
            );
            // It closes the test files, which are removed next.
            let done = steps.run();
            log.say(EventKind::CleaningUp);
            let leftover = remove(folder, &mut pending);
            log.say(EventKind::CleanedUp(leftover));
            End {
                how: done.how,
                after: log.now(),
                written: done.written,
                limit: done.limit,
                on_drive: done
                    .counted_before
                    .zip(counters(environment.root, &mount.behind))
                    .and_then(|(before, after)| after.since(before)),
            }
        }
        Err(error) => End {
            how: How::Failed(folder_failure(&error)),
            after: log.now(),
            written: crate::event::Written::default(),
            limit: None,
            on_drive: None,
        },
    };
    log.say(EventKind::Ended(end));
    let (state, record) = log.recorder.finish();
    Ok(Finished {
        info,
        state,
        record: record.unwrap_or_else(|error| {
            tracing::error!("The record of the run is not complete: {error}");
            None
        }),
    })
}

/// Whether what is mounted at `place` is what was mounted there when it was read.
fn is_still_there(root: &Root, place: &Place) -> Result<(), StartError> {
    let read = place.mount.value().ok_or(StartError::PlaceUnknown)?.key();
    match places::mounted_now(root, place) {
        Reading::Value(now) if now == read => Ok(()),
        Reading::Value(_) | Reading::NoValue(Reason::NoSuchFile | Reason::ChangedWhileRead) => {
            Err(StartError::PlaceChanged)
        }
        Reading::NoValue(reason) => {
            tracing::warn!("What is mounted at the place cannot be told: {reason}");
            Err(StartError::PlaceUnknown)
        }
    }
}

/// Removes the folders that dead runs left in `places`. Gives whether there was one.
fn remove_leftovers(pending: &mut Pending<'_>, places: &[Place]) -> bool {
    let locations: Vec<Location> = places.iter().filter_map(Location::of).collect();
    let recovered = recover(pending, &locations, None);
    for left in &recovered {
        tracing::info!(
            "The folder of the earlier run {}: {:?}",
            left.run,
            left.outcome
        );
    }
    recovered
        .iter()
        .any(|left| left.outcome == Outcome::Removed)
}

/// `place` with the space it has now, which a removed folder changes. What cannot be read again stays
/// as it was.
fn look_again(root: &Root, place: &Place, has_removed: bool) -> Place {
    let mut place = place.clone();
    if has_removed {
        // Btrfs counts the space of a removed file as free only once the filesystem is synced.
        let synced = File::open(&place.path).and_then(|place| Ok(rustix::fs::syncfs(place)?));
        if let Err(error) = synced {
            tracing::warn!("The place cannot be synced: {error}");
        }
    }
    if let (Reading::Value(mount), Ok(space)) = (&mut place.mount, root.statvfs(&place.path)) {
        mount.space = Reading::Value(space);
    }
    place
}

/// When the record may be written: during a step only if it is certainly on another drive.
fn timing(request: &Request<'_>) -> Timing {
    let name = |place: &Place| {
        let mount = place.mount.value()?;
        drive_name(&mount.behind).map(str::to_owned)
    };
    let own = request.places.iter().find(|place| place.is_own_storage);
    match (name(request.place), own.and_then(name)) {
        (Some(tested), Some(own)) if tested != own => Timing::Always,
        (_, _) => Timing::BetweenSteps,
    }
}

/// The kernel's name of the drive, if it is one.
fn drive_name(behind: &Behind) -> Option<&str> {
    match behind {
        Behind::Drive { name, .. } => Some(name),
        Behind::NotOneDrive(_) | Behind::Unknown(_) => None,
    }
}

/// What the drive has counted so far, if it is one and tells.
fn counters(root: &Root, behind: &Behind) -> Option<machine::counters::Counters> {
    let name = drive_name(behind)?;
    machine::counters::read(root, name).value().copied()
}

/// Whether the kernel does not know the drive any more. Counters that are there and cannot be read are
/// something else.
fn is_gone(root: &Root, behind: &Behind) -> bool {
    let no_such_device = Errno::NODEV.raw_os_error();
    drive_name(behind).is_some_and(|name| match machine::counters::read(root, name) {
        Reading::NoValue(Reason::NoSuchFile) => true,
        Reading::NoValue(Reason::Unreadable { errno }) => errno == Some(no_such_device),
        Reading::NoValue(_) | Reading::Value(_) => false,
    })
}

fn remove(folder: RunFolder, pending: &mut Pending<'_>) -> Leftover {
    // Its path would tell the names of the user and the drive.
    let run = folder.run().clone();
    match folder.remove(pending) {
        Ok(Outcome::Removed) => Leftover::None,
        Ok(Outcome::Dropped(why)) => {
            tracing::warn!("The folder of {run} is not removed: {why:?}");
            Leftover::None
        }
        Ok(Outcome::Kept(why)) => {
            tracing::warn!("The folder of {run} is removed later: {why:?}");
            Leftover::Folder
        }
        Err(error) => {
            tracing::warn!("The folder of {run} is removed later: {error}");
            Leftover::Folder
        }
    }
}

fn folder_failure(error: &CreateError) -> Failure {
    match error {
        CreateError::Io(cause) => of_the_place(cause),
        CreateError::PlaceChanged | CreateError::Exists => None,
    }
    .unwrap_or_else(|| Failure::Folder(error.to_string()))
}

/// What `error` says of the place whatever was tried there, if it does.
fn of_the_place(error: &io::Error) -> Option<Failure> {
    match Errno::from_io_error(error)? {
        Errno::NOSPC | Errno::DQUOT => Some(Failure::Full),
        Errno::ROFS => Some(Failure::ReadOnly),
        _ => None,
    }
}

/// Where the events of a run go.
struct Log<'run> {
    clock: &'run dyn Clock,
    started: Duration,
    recorder: Recorder,
    tell: &'run mut dyn FnMut(&RunEvent),
    /// Whether the record had an error, which is told once.
    has_failed: bool,
}

impl Log<'_> {
    /// The time into the run.
    fn now(&self) -> Duration {
        self.clock.now().saturating_sub(self.started)
    }

    /// Records an event and tells it. A record that cannot be written does not end the test.
    fn say(&mut self, kind: EventKind) {
        let event = RunEvent {
            at: self.now(),
            kind,
        };
        if let Err(error) = self.recorder.record(&event)
            && !self.has_failed
        {
            tracing::error!("The run cannot be recorded: {error}");
            self.has_failed = true;
        }
        (self.tell)(&event);
    }
}
