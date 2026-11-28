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

use std::{
    ffi::OsString,
    fs::File,
    io::{self, Read},
    os::unix::process::{CommandExt as _, ExitStatusExt as _},
    path::{Path, PathBuf},
    process::{self, Child, Command, Stdio},
    thread::{self, JoinHandle},
    time::Duration,
};

use rustix::process::{Pid, Signal, kill_process};

use super::{
    answer::{AnswerError, CAP, Report, before_answer},
    arguments::{Engine, Target, arguments},
    version::ParseFioVersionError,
};
use crate::{
    guard::{Outcome, Sent},
    lock::ActiveRun,
    schedule::{FioVersion, Job},
    time::{Clock as _, SystemClock},
};

/// Where fio finds the test file: its standard input is open on it.
const FILE: Target<'static> = Target::Descriptor(0);

/// How long the pipes may stay open after the guard failed: fio, if it is gone too, closed them.
const ORPHAN_WAIT: Duration = Duration::from_millis(500);
/// How often they are looked at meanwhile.
const ORPHAN_LOOK: Duration = Duration::from_millis(10);

/// The status fio exits with after SIGTERM, with a complete answer.
const STOPPED: i32 = 128;
/// The signal that ends a program which does not heed SIGTERM.
const KILLED: i32 = Signal::KILL.as_raw();

/// The programs that run a job.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fio {
    /// fio: a path, or a name to look for in `PATH`.
    pub program: PathBuf,
    /// The guard, [`crate::guard`].
    pub guard: PathBuf,
}

/// Why the version of fio is not known.
#[derive(Debug, thiserror::Error)]
pub enum VersionError {
    /// There is no fio.
    #[error("fio was not found")]
    Missing,
    /// It does not start.
    #[error("fio does not start: {0}")]
    Io(io::Error),
    /// It prints something else.
    #[error(transparent)]
    Parse(#[from] ParseFioVersionError),
}

/// Why a job was not started.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    /// The test file is no regular file.
    #[error("the test file is not a regular file")]
    NotAFile,
    /// The test file ends before the part the job uses. fio would replace it.
    #[error("the test file has {size} bytes and the job uses {needed}")]
    TooSmall {
        /// The size of the file.
        size: u64,
        /// What the job uses.
        needed: u64,
    },
    /// The system refused.
    #[error("cannot start the job: {0}")]
    Io(#[from] io::Error),
}

/// Why a job that was started gave no result.
#[derive(Debug, thiserror::Error)]
pub enum JobError {
    /// The system does not have the engine or does not let this process use it.
    #[error("the system refuses the engine")]
    EngineRefused,
    /// The drive or the filesystem reported an error.
    #[error("the job ended with error {error}")]
    Failed {
        /// The error number.
        error: i32,
        /// What it had read or written until then.
        bytes: u64,
    },
    /// fio could not run the job, by its own words.
    #[error("fio refused the job: {0}")]
    Refused(String),
    /// fio was killed or crashed.
    #[error("fio was ended by signal {0}")]
    Killed(i32),
    /// The guard did not start fio or did not say how it ended.
    #[error("the guard failed: {0:?}")]
    Guard(Option<Outcome>),
    /// fio's answer is not usable.
    #[error(transparent)]
    Answer(#[from] AnswerError),
}

impl Fio {
    /// The version of fio.
    ///
    /// # Errors
    ///
    /// fio is missing, does not start or prints something else.
    pub fn version(&self) -> Result<FioVersion, VersionError> {
        let output = Command::new(&self.program)
            .arg("--version")
            .stdin(Stdio::null())
            .output()
            .map_err(|error| {
                if error.kind() == io::ErrorKind::NotFound {
                    VersionError::Missing
                } else {
                    VersionError::Io(error)
                }
            })?;
        Ok(String::from_utf8_lossy(&output.stdout).parse()?)
    }

    /// Starts `job` on `file`, under the guard. `file` is what is used, whatever became of its name:
    /// it has to be a regular file that covers the part the job uses, so that fio has no reason to
    /// make one.
    ///
    /// The thread that calls this has to live as long as the job: its end ends the job.
    ///
    /// # Errors
    ///
    /// The file does not do, or the guard does not start.
    pub fn start(
        &self,
        job: &Job,
        engine: Engine,
        file: &File,
        run: &ActiveRun,
    ) -> Result<Guarded, StartError> {
        let found = file.metadata()?;
        if !found.is_file() {
            return Err(StartError::NotAFile);
        }
        if found.len() < job.file_bytes {
            return Err(StartError::TooSmall {
                size: found.len(),
                needed: job.file_bytes,
            });
        }
        Ok(Guarded::start(
            &self.guard,
            run.fio_lock(),
            &self.program,
            &arguments(job, engine, FILE),
            file,
        )?)
    }
}

/// A program that runs under the guard. Dropping it leaves it running: [`Guarded::stop`] ends it, and
/// so does the end of the thread that started it.
#[derive(Debug)]
pub struct Guarded {
    guard: Child,
    answer: JoinHandle<Captured>,
    messages: JoinHandle<Captured>,
}

/// What a pipe gave, up to [`CAP`] and one byte more.
type Captured = Vec<u8>;

/// How a program under the guard ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// What the guard says of it; `None` when it says nothing.
    pub outcome: Option<Outcome>,
    /// Its standard output.
    pub answer: Vec<u8>,
    /// Its standard error output, without the line of the guard.
    pub messages: String,
}

impl Guarded {
    /// Starts `program` under `guard`, with `file` as its standard input and `lease` held until it is
    /// reaped.
    ///
    /// # Errors
    ///
    /// The guard does not start.
    pub fn start(
        guard: &Path,
        lease: &Path,
        program: &Path,
        arguments: &[OsString],
        file: &File,
    ) -> io::Result<Self> {
        let mut guard = Command::new(guard)
            .arg("--owner")
            .arg(process::id().to_string())
            .arg("--lease")
            .arg(lease)
            .arg("--")
            .arg(program)
            .args(arguments)
            .stdin(file.try_clone()?)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Ctrl+C in a terminal is for the application, which then asks for a stop.
            .process_group(0)
            .spawn()?;
        let captured = capture(guard.stdout.take())
            .and_then(|answer| Ok((answer, capture(guard.stderr.take())?)));
        match captured {
            Ok((answer, messages)) => Ok(Self {
                guard,
                answer,
                messages,
            }),
            Err(error) => {
                // Without its pipes nothing can be learnt from it.
                let _ = kill_process(Pid::from_child(&guard), Signal::TERM);
                guard.wait()?;
                Err(error)
            }
        }
    }

    /// Asks the guard to end the program: SIGTERM, then SIGKILL after 5 s. It does not wait.
    ///
    /// # Errors
    ///
    /// The system refused.
    pub fn stop(&mut self) -> io::Result<()> {
        // The guard is reaped by `try_wait` and `wait` only, so its number is still its own.
        if self.guard.try_wait()?.is_none() {
            kill_process(Pid::from_child(&self.guard), Signal::TERM)?;
        }
        Ok(())
    }

    /// Whether the program has ended and is reaped.
    ///
    /// # Errors
    ///
    /// The system refused.
    pub fn has_ended(&mut self) -> io::Result<bool> {
        Ok(self.guard.try_wait()?.is_some())
    }

    /// Waits for the end of the program. A guard that was itself killed says nothing, and the program
    /// may go on until its own end: that is not waited for.
    ///
    /// # Errors
    ///
    /// The system refused.
    pub fn wait(mut self) -> io::Result<Ended> {
        let joined = |thread: JoinHandle<Captured>| {
            thread
                .join()
                .map_err(|_| io::Error::other("a thread that reads from the job panicked"))
        };
        let status = self.guard.wait()?;
        // Only a guard that was killed can leave the program behind, which then keeps the pipes open.
        if !status.success() && !self.is_silent_soon() {
            return Ok(Ended {
                outcome: None,
                answer: Vec::new(),
                messages: String::new(),
            });
        }
        let answer = joined(self.answer)?;
        let messages = joined(self.messages)?;
        let messages = String::from_utf8_lossy(&messages);
        let outcome = messages
            .lines()
            .next_back()
            .and_then(Outcome::parse)
            // It catches SIGTERM before it starts the program, so one that this signal ended had not.
            .or_else(|| {
                (status.signal() == Some(Signal::TERM.as_raw())).then_some(Outcome::Stopped)
            });
        let messages: Vec<&str> = messages
            .lines()
            .filter(|line| Outcome::parse(line).is_none())
            .collect();
        Ok(Ended {
            outcome,
            answer,
            messages: messages.join("\n"),
        })
    }
}

impl Guarded {
    /// Whether both pipes are closed, or get closed in the time a program takes to end.
    fn is_silent_soon(&self) -> bool {
        let clock = SystemClock::new();
        loop {
            if self.answer.is_finished() && self.messages.is_finished() {
                return true;
            }
            if clock.now() >= ORPHAN_WAIT {
                return false;
            }
            clock.wait(ORPHAN_LOOK);
        }
    }
}

/// Reads `pipe` to its end on a thread of its own, so that the program never waits for a reader, and
/// keeps the start of it.
fn capture(pipe: Option<impl Read + Send + 'static>) -> io::Result<JoinHandle<Captured>> {
    let mut pipe = pipe.ok_or_else(|| io::Error::other("the job has no pipe"))?;
    thread::Builder::new()
        .name("fio-output".to_owned())
        .spawn(move || {
            let mut kept = Vec::new();
            // An error is the end as well: what is missing then shows in the answer.
            let read = pipe
                .by_ref()
                .take(CAP as u64 + 1)
                .read_to_end(&mut kept)
                .and_then(|_| io::copy(&mut pipe, &mut io::sink()));
            if let Err(error) = read {
                tracing::warn!("The output of the job cannot be read: {error}");
            }
            kept
        })
}

impl Ended {
    /// The result of `job`, which was started with `engine`. A job that was asked to stop has one too,
    /// of the time until then: [`Ended::was_stopped`] tells.
    ///
    /// # Errors
    ///
    /// The job did not run or failed, or fio's answer cannot be used.
    pub fn report(&self, job: &Job, engine: Engine) -> Result<Report, JobError> {
        let status = match self.outcome {
            Some(Outcome::Exited(status, _)) => status,
            Some(Outcome::Killed(signal, _)) => return Err(JobError::Killed(signal)),
            other @ (None
            | Some(Outcome::NotStarted(_) | Outcome::NoLease(_) | Outcome::Stopped)) => {
                return Err(JobError::Guard(other));
            }
        };
        if status != 0 && refuses_engine(before_answer(&self.answer)) {
            return Err(JobError::EngineRefused);
        }
        match (status, Report::parse(&self.answer, job, engine)) {
            (_, Ok(report)) if report.error != 0 => Err(JobError::Failed {
                error: report.error,
                bytes: report.bytes,
            }),
            (0 | STOPPED, Ok(report)) => Ok(report),
            (0 | STOPPED, Err(error)) => Err(error.into()),
            // fio ends with an error and has no job to tell of: it did not take what it was given.
            (_, _) => {
                let words = self.messages.lines().find(|line| !line.trim().is_empty());
                Err(JobError::Refused(words.unwrap_or_default().to_owned()))
            }
        }
    }

    /// Whether fio ended because it was asked to, whoever asked.
    #[must_use]
    pub const fn was_stopped(&self) -> bool {
        matches!(self.outcome, Some(Outcome::Exited(STOPPED, _)))
    }

    /// Whether it was the guard that ended fio, or kept it from starting: with a signal it says it sent,
    /// and not one that somebody else did.
    #[must_use]
    pub const fn was_stopped_by_guard(&self) -> bool {
        matches!(
            self.outcome,
            Some(
                Outcome::Exited(STOPPED, Sent::Term | Sent::Kill)
                    | Outcome::Killed(KILLED, Sent::Kill)
                    | Outcome::Stopped
            )
        )
    }
}

/// Whether fio says that the system has no such engine (ENOSYS) or does not let this process use it
/// (EPERM, from a sandbox), when it is set up. An error of a request is never that: another engine
/// would only hide it. fio says it on its standard output, before the answer.
fn refuses_engine(before_answer: &[u8]) -> bool {
    String::from_utf8_lossy(before_answer).lines().any(|line| {
        line.contains("func=io_queue_init")
            && (line.contains("err=1/file:") || line.contains("err=38/file:"))
    })
}

#[cfg(test)]
mod tests;
