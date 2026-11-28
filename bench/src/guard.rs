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
//
// From engine/src/process/guard.rs of Cautes at f5f54ab, reduced to one program and two signals.

//! `podokes-fio-guard`: the process between Podokes and one fio, which sees to it that fio does not
//! outlive the application (docs/architecture.md, "Starting and ending fio").
//!
//! `podokes-fio-guard --owner <pid> --lease <file> -- <program> [<argument>...]`
//!
//! In this order it asks for SIGHUP when the thread that started it ends, catches SIGTERM and SIGHUP,
//! takes its shared lease, checks that its parent is still the owner, and only then starts the
//! program, in a process group of its own and with its own standard input, output and errors: the
//! input is the test file. On either signal it sends the program SIGTERM, and SIGKILL after 5 s, or after 2 s when its owner is gone. It
//! reaps the program, gives back the lease, and says how it went in one last line on the standard
//! error output, with the last signal it sent itself.

use std::{
    ffi::OsString,
    fmt,
    io::{self, Read as _, Write as _},
    os::{
        fd::{AsFd as _, OwnedFd},
        unix::{
            net::UnixStream,
            process::{CommandExt as _, ExitStatusExt as _},
        },
    },
    path::{Path, PathBuf},
    process::{Child, Command, ExitCode, ExitStatus},
    time::Duration,
};

use nix::sys::signal::{SigSet, SigmaskHow, Signal as Blocked, pthread_sigmask};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::{FlockOperation, Mode, OFlags},
    io::Errno,
    process::{Pid, PidfdFlags, Signal, getppid, kill_process_group, pidfd_open},
};
use signal_hook::{
    consts::signal::{SIGHUP, SIGTERM},
    low_level::pipe,
};

use crate::time::{Clock, SystemClock};

/// The name of the program, as it is installed.
pub const PROGRAM: &str = "podokes-fio-guard";

/// How long the program has to end after SIGTERM, before SIGKILL. fio has to finish the requests it
/// has handed over, and give its answer: 8 MiB took 1.65 s on a FAT stick that writes 6 MB/s (M2,
/// task 8), so 2 s would cut the answer off on a stick half as fast.
pub const GRACE: Duration = Duration::from_secs(5);
/// How long the program has to end after SIGTERM when the owner is gone, before SIGKILL: nobody reads
/// its answer then, and it must not outlive the application by more.
pub const ORPHAN_GRACE: Duration = Duration::from_secs(2);

/// The exit status for a command line that is not understood.
const USAGE_ERROR: u8 = 2;

/// How the program of a guard ended, or why it never started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It exited with this status, and the guard had sent it this.
    Exited(i32, Sent),
    /// This signal ended it, and the guard had sent it this.
    Killed(i32, Sent),
    /// It could not be started: the error number of the system.
    NotStarted(i32),
    /// The lease could not be taken: the error number of the system.
    NoLease(i32),
    /// A stop came before it was started, or the owner was gone.
    Stopped,
}

/// The last signal a guard sent to its program. Whoever else may have sent one is not known to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    /// None.
    Nothing,
    /// SIGTERM.
    Term,
    /// SIGKILL, after SIGTERM.
    Kill,
}

impl Sent {
    const ALL: [Self; 3] = [Self::Nothing, Self::Term, Self::Kill];

    const fn name(self) -> &'static str {
        match self {
            Self::Nothing => "nothing",
            Self::Term => "SIGTERM",
            Self::Kill => "SIGKILL",
        }
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{PROGRAM}: ")?;
        match self {
            Self::Exited(status, sent) => write!(formatter, "exited {status} {}", sent.name()),
            Self::Killed(signal, sent) => write!(formatter, "killed {signal} {}", sent.name()),
            Self::NotStarted(error) => write!(formatter, "not-started {error}"),
            Self::NoLease(error) => write!(formatter, "no-lease {error}"),
            Self::Stopped => formatter.write_str("stopped 0"),
        }
    }
}

impl Outcome {
    /// The outcome a line of the guard gives.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let mut words = line.strip_prefix(PROGRAM)?.strip_prefix(": ")?.split(' ');
        let kind = words.next()?;
        let number = words.next()?.parse().ok()?;
        let sent = match words.next() {
            Some(word) => Some(Sent::ALL.into_iter().find(|sent| sent.name() == word)?),
            None => None,
        };
        if words.next().is_some() {
            return None;
        }
        match (kind, sent) {
            ("exited", Some(sent)) => Some(Self::Exited(number, sent)),
            ("killed", Some(sent)) => Some(Self::Killed(number, sent)),
            ("not-started", None) => Some(Self::NotStarted(number)),
            ("no-lease", None) => Some(Self::NoLease(number)),
            ("stopped", None) => Some(Self::Stopped),
            (_, _) => None,
        }
    }

    fn of(status: ExitStatus, sent: Sent) -> Self {
        status.signal().map_or_else(
            // On Linux a process that no signal ended has a status.
            || Self::Exited(status.code().unwrap_or(-1), sent),
            |signal| Self::Killed(signal, sent),
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
struct CommandLine {
    owner: Pid,
    lease: PathBuf,
    program: PathBuf,
    arguments: Vec<OsString>,
}

impl CommandLine {
    fn parse(arguments: impl IntoIterator<Item = OsString>) -> Option<Self> {
        let mut arguments = arguments.into_iter();
        let (mut owner, mut lease) = (None, None);
        loop {
            let option = arguments.next()?;
            if option == "--" {
                break;
            }
            let value = arguments.next()?;
            if option == "--owner" {
                owner = Pid::from_raw(value.to_str()?.parse().ok().filter(|pid| *pid > 0)?);
            } else if option == "--lease" {
                lease = Some(PathBuf::from(value));
            } else {
                return None;
            }
        }
        Some(Self {
            owner: owner?,
            lease: lease?,
            program: PathBuf::from(arguments.next()?),
            arguments: arguments.collect(),
        })
    }
}

/// The guard's `main`: `arguments` is the whole command line, program name first.
#[must_use = "the exit status says whether the guard did its work"]
pub fn main(arguments: impl IntoIterator<Item = OsString>) -> ExitCode {
    // Nobody may be left to read it.
    let say = |line: &dyn fmt::Display| {
        let _ = writeln!(io::stderr().lock(), "{line}");
    };
    let Some(arguments) = CommandLine::parse(arguments.into_iter().skip(1)) else {
        say(&"usage: podokes-fio-guard --owner <pid> --lease <file> -- <program> [<argument>...]");
        return ExitCode::from(USAGE_ERROR);
    };
    match run(&arguments, &SystemClock::new()) {
        Ok(outcome) => {
            say(&outcome);
            ExitCode::SUCCESS
        }
        Err(error) => {
            say(&error);
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &CommandLine, clock: &dyn Clock) -> io::Result<Outcome> {
    rustix::process::set_parent_process_death_signal(Some(Signal::HUP))?;
    let mut stops = Stops::catch()?;
    let lease = match take_lease(&arguments.lease) {
        Ok(lease) => lease,
        Err(error) => return Ok(Outcome::NoLease(error.raw_os_error())),
    };
    // An owner that ended before the first line above sent no signal.
    if getppid() != Some(arguments.owner) || stops.came()?.is_some() {
        return Ok(Outcome::Stopped);
    }
    let mut child = match Command::new(&arguments.program)
        .args(&arguments.arguments)
        .process_group(0)
        .spawn()
    {
        Ok(child) => child,
        Err(error) => return Ok(Outcome::NotStarted(error.raw_os_error().unwrap_or(0))),
    };
    let ended = supervise(&mut child, &mut stops, clock).or_else(|error| {
        // Whatever went wrong here, the program does not stay behind.
        child.kill()?;
        child.wait()?;
        Err(error)
    });
    // Only now, with the program reaped.
    drop(lease);
    ended.map(|(status, sent)| Outcome::of(status, sent))
}

/// Opens the lease without close-on-exec, so that the program holds it too should the guard itself be
/// killed, and takes it shared.
fn take_lease(path: &Path) -> rustix::io::Result<OwnedFd> {
    let lease = rustix::fs::open(path, OFlags::RDONLY | OFlags::NOCTTY, Mode::empty())?;
    rustix::fs::flock(&lease, FlockOperation::LockShared)?;
    Ok(lease)
}

/// Waits for the program to end, and ends it when a stop comes. Gives what was sent to it for that.
fn supervise(
    child: &mut Child,
    stops: &mut Stops,
    clock: &dyn Clock,
) -> io::Result<(ExitStatus, Sent)> {
    // Not reaped before this function returns, so the number stays that of the program and its group.
    let pid = Pid::from_child(child);
    let handle = pidfd_open(pid, PidfdFlags::empty())?;
    let mut kill_at = None;
    let mut sent = Sent::Nothing;
    loop {
        let timeout = kill_at.map(|at: Duration| at.saturating_sub(clock.now()));
        let timeout = timeout.map(Timespec::try_from).transpose();
        let timeout = timeout.map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
        let mut events = [
            PollFd::new(&handle, PollFlags::IN),
            PollFd::from_borrowed_fd(stops.term.as_fd(), PollFlags::IN),
            PollFd::from_borrowed_fd(stops.hangup.as_fd(), PollFlags::IN),
        ];
        match poll(&mut events, timeout.as_ref()) {
            Ok(_) | Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
        if let Some(status) = child.try_wait()? {
            return Ok((status, sent));
        }
        if let Some(grace) = stops.came()? {
            if kill_at.is_none() {
                kill_process_group(pid, Signal::TERM)?;
                sent = Sent::Term;
            }
            // The owner's end during a stop shortens what is left of it.
            let at = clock.now().saturating_add(grace);
            kill_at = Some(kill_at.map_or(at, |was| was.min(at)));
        }
        if kill_at.is_some_and(|at| clock.now() >= at) {
            kill_process_group(pid, Signal::KILL)?;
            // The end is all there is to wait for.
            return Ok((child.wait()?, Sent::Kill));
        }
    }
}

/// The signals that ask for a stop: SIGTERM from the runner, SIGHUP when the owner ends.
struct Stops {
    term: UnixStream,
    hangup: UnixStream,
}

impl Stops {
    fn catch() -> io::Result<Self> {
        let caught = |signal| -> io::Result<UnixStream> {
            let (caught, sender) = UnixStream::pair()?;
            caught.set_nonblocking(true)?;
            sender.set_nonblocking(true)?;
            pipe::register(signal, sender)?;
            Ok(caught)
        };
        let (term, hangup) = (caught(SIGTERM)?, caught(SIGHUP)?);
        // A process inherits what its parent blocked.
        let mut mask = SigSet::empty();
        mask.add(Blocked::SIGTERM);
        mask.add(Blocked::SIGHUP);
        pthread_sigmask(SigmaskHow::SIG_UNBLOCK, Some(&mask), None).map_err(io::Error::from)?;
        Ok(Self { term, hangup })
    }

    /// The time the program has to end, if a signal came since the last call: the shorter one when
    /// the owner is gone.
    fn came(&mut self) -> io::Result<Option<Duration>> {
        if has_come(&mut self.hangup)? {
            return Ok(Some(ORPHAN_GRACE));
        }
        Ok(has_come(&mut self.term)?.then_some(GRACE))
    }
}

/// Whether a signal was written to `caught` since the last call.
fn has_come(caught: &mut UnixStream) -> io::Result<bool> {
    let mut bytes = [0; 64];
    match caught.read(&mut bytes) {
        Ok(count) => Ok(count > 0),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(false),
        Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_outcome_reads_back() {
        for outcome in [
            Outcome::Exited(0, Sent::Nothing),
            Outcome::Exited(128, Sent::Term),
            Outcome::Killed(9, Sent::Kill),
            Outcome::NotStarted(2),
            Outcome::NoLease(13),
            Outcome::Stopped,
        ] {
            assert_eq!(Outcome::parse(&outcome.to_string()), Some(outcome));
        }
        for line in [
            "",
            "exited 0",
            "podokes-fio-guard: exited",
            "podokes-fio-guard: left 0",
            "podokes-fio-guard: exited 0",
            "podokes-fio-guard: exited 0 SIGHUP",
            "podokes-fio-guard: exited 0 nothing more",
            "podokes-fio-guard: not-started 2 nothing",
        ] {
            assert_eq!(Outcome::parse(line), None, "{line}");
        }
    }

    #[test]
    fn a_command_line_needs_its_owner_its_lease_and_a_program() {
        let parse = |line: &str| CommandLine::parse(line.split_whitespace().map(OsString::from));
        let parsed = parse("--owner 7 --lease /l -- fio --name=x -- y").unwrap();
        assert_eq!(parsed.owner.as_raw_nonzero().get(), 7);
        assert_eq!(parsed.program, Path::new("fio"));
        assert_eq!(parsed.arguments, ["--name=x", "--", "y"]);
        for line in [
            "",
            "--owner 7 -- fio",
            "--lease /l -- fio",
            "--owner 0 --lease /l -- fio",
            "--owner x --lease /l -- fio",
            "--owner 7 --lease /l --",
            "--owner 7 --lease /l fio",
            "--owner 7 --lease /l --grace 1 -- fio",
        ] {
            assert_eq!(parse(line), None, "{line}");
        }
    }
}
