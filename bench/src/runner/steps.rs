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

//! The steps of a run: what is started, watched and judged, and what ends it early.

use std::{fs::File, io, thread, time::Duration};

use machine::{counters::Counters, drives::Behind};
use rustix::io::Errno;

use super::{Environment, Log, Stop, counters, drive_name, is_gone, of_the_place, watch::Watch};
use crate::{
    analysis::Course,
    event::{EndedBy, EventKind, Failure, How, LimitKept, Measurement, StopFor, WriteEnd, Written},
    file::{Progress, RunFolder, reserve},
    fio::{Engine, JobError, Report, StartError},
    guard::Outcome,
    limit::{Budget, LimitReached},
    lock::ActiveRun,
    schedule::{Action, Folder, Job, Schedule, ScheduledSize, Step, Work},
    speed::Speed,
    state::Direction,
    verify::{Check, Counted, Unverified},
};

/// How often the runner looks at what runs.
const TICK: Duration = Duration::from_millis(25);
/// How long the first test file is written before its speed settles the size, unless it is complete
/// earlier: long enough to pass what a slow stick first takes into its memory. Provisional.
const SETTLE_AFTER: Duration = Duration::from_secs(3);
/// How much longer than it was told a job may take before it is given up. A slow drive still has to
/// finish what waits at the end, up to 128 MiB in the block-size test. Provisional.
const OVERTIME: Duration = Duration::from_mins(1);
/// The least a job that was cut short has to have measured to count.
const LEAST_MEASURED: Duration = Duration::from_secs(1);
/// How long after an error the kernel may take to say that the drive is gone.
const GONE_WITHIN: Duration = Duration::from_secs(2);
/// How often that is looked at.
const GONE_LOOK: Duration = Duration::from_millis(100);
/// The words for a signal that neither the runner nor the guard sent.
const SOMETHING_ELSE: &str = "something else stopped fio";

/// What the steps left.
pub(super) struct Done {
    /// How they ended.
    pub(super) how: How,
    /// What was written, by the own count.
    pub(super) written: Written,
    /// Whether the limit was kept, if there is one and its time had started.
    pub(super) limit: Option<LimitKept>,
    /// What the drive had counted before the first write.
    pub(super) counted_before: Option<Counters>,
}

/// The run while its steps go on.
pub(super) struct Steps<'run, 'log> {
    environment: &'run Environment<'run>,
    active: &'run ActiveRun,
    folder: &'run RunFolder,
    behind: &'run Behind,
    schedule: Schedule,
    stop: &'run Stop,
    log: &'run mut Log<'log>,
    /// The test files of this round.
    files: Vec<(Folder, File)>,
    engine: Engine,
    /// Whether the first step has started.
    has_begun: bool,
    /// What is left of the limit, from then on.
    budget: Option<Budget>,
    counted_before: Option<Counters>,
    written: Written,
    /// When the last request of the run ended.
    work_ended: Duration,
    /// Whether the request to stop was told.
    is_stopping: bool,
}

/// Why something was asked to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cause {
    /// The user stopped the run.
    Stop,
    /// The time of the limit is over.
    Limit,
    /// A sustained write showed its drop: there is nothing more to learn.
    Drop,
    /// fio does not end by itself.
    Overtime,
}

impl Cause {
    /// How the run ends with it. After a drop it goes on.
    fn how(self) -> Result<(), How> {
        match self {
            Self::Stop => Err(How::Stopped),
            Self::Limit => Err(How::LimitReached),
            Self::Drop => Ok(()),
            Self::Overtime => Err(fio_failed(&"fio did not end in its time")),
        }
    }

    /// What a sustained write is asked to end for with it.
    const fn what_for(self) -> StopFor {
        match self {
            Self::Stop => StopFor::User,
            Self::Limit => StopFor::RunLimit,
            Self::Drop => StopFor::Drop,
            Self::Overtime => StopFor::Overtime,
        }
    }
}

/// A job that has ended.
struct Ran {
    result: Result<Report, JobError>,
    /// Whether fio ended because it was asked to, whoever asked.
    was_stopped: bool,
    /// Whether it was the guard that ended it.
    was_stopped_by_guard: bool,
    /// Why the runner asked it to.
    cause: Option<Cause>,
    /// How long it took, by the clock of the runner.
    took: Duration,
    counted: Result<Counted, Unverified>,
}

impl Ran {
    /// Whether fio moved bytes and says that it took no time, so that there is no speed. That explains a
    /// verified value of 0 that was seen once, for a read on a busy laptop (M3, task 9).
    fn is_untimed(&self) -> bool {
        !self.was_stopped
            && self
                .result
                .as_ref()
                .is_ok_and(|report| report.bytes > 0 && report.time.is_zero())
    }

    /// Whether fio measured long enough before it was cut short.
    fn is_long_enough(&self) -> bool {
        self.result
            .as_ref()
            .is_ok_and(|report| report.latency.is_some() && report.time >= LEAST_MEASURED)
    }

    /// What ended `job`, a sustained write on a drive that has no error, and how the run goes on. It
    /// follows from what fio and its guard say: that the runner asked for something is not enough,
    /// since fio may have been done by itself in that moment, or ended by something else.
    fn ending(&self, job: &Job) -> (EndedBy, Result<(), How>) {
        if self.was_stopped_by_guard {
            return match self.cause {
                Some(cause @ Cause::Drop) => (EndedBy::Drop, cause.how()),
                Some(cause @ Cause::Limit) => (EndedBy::RunLimit, cause.how()),
                Some(cause @ Cause::Stop) => (EndedBy::User, cause.how()),
                Some(cause @ Cause::Overtime) => (EndedBy::Unknown, cause.how()),
                None => (EndedBy::Unknown, Err(fio_failed(&SOMETHING_ELSE))),
            };
        }
        match &self.result {
            Ok(_) if self.was_stopped => (EndedBy::Unknown, Err(fio_failed(&SOMETHING_ELSE))),
            Ok(report) => (
                EndedBy::limit_of(job, report).unwrap_or(EndedBy::Unknown),
                Ok(()),
            ),
            Err(error) => (EndedBy::Unknown, Err(job_failed(error))),
        }
    }
}

impl<'run, 'log> Steps<'run, 'log> {
    pub(super) fn new(
        environment: &'run Environment<'run>,
        active: &'run ActiveRun,
        folder: &'run RunFolder,
        behind: &'run Behind,
        schedule: Schedule,
        stop: &'run Stop,
        log: &'run mut Log<'log>,
    ) -> Self {
        Self {
            environment,
            active,
            folder,
            behind,
            schedule,
            stop,
            log,
            files: Vec::new(),
            engine: Engine::IoUring,
            has_begun: false,
            budget: None,
            counted_before: None,
            written: Written::default(),
            work_ended: Duration::ZERO,
            is_stopping: false,
        }
    }

    /// Does every step, or as many as can be.
    pub(super) fn run(mut self) -> Done {
        let how = self.every_step().err().unwrap_or(How::Finished);
        Done {
            how,
            written: self.written,
            limit: self.budget.as_ref().map(|budget| LimitKept {
                bytes: budget.kept(),
                late: budget.lateness(self.work_ended),
            }),
            counted_before: self.counted_before,
        }
    }

    /// Fails with the end of the run when it comes before the last step.
    fn every_step(&mut self) -> Result<(), How> {
        let mut round = 0;
        let mut number = 0;
        // By number, because settling the size changes the steps, though not how many there are.
        while let Some(step) = self.schedule.steps().get(number).copied() {
            self.heed_stop()?;
            if step.round != round {
                self.files.clear();
                self.folder
                    .remove_files()
                    .map_err(|error| self.folder_failed(&error))?;
                round = step.round;
            }
            match step.action {
                Action::WriteFile { folder, bytes } => {
                    self.write_file(number, step, folder, bytes)?;
                }
                Action::ReserveFile { folder, bytes } => {
                    self.reserve_file(number, step, folder, bytes)?;
                }
                Action::Run(job) => self.run_job(number, step, job)?,
            }
            number += 1;
        }
        Ok(())
    }

    fn now(&self) -> Duration {
        self.environment.clock.now()
    }

    /// The time at which a step starts. The first one starts the limit.
    fn begin(&mut self) -> Duration {
        let now = self.now();
        if !self.has_begun {
            self.has_begun = true;
            self.counted_before = self.counters();
            self.budget = self
                .schedule
                .test()
                .limit
                .map(|limit| Budget::start(limit, now));
        }
        now
    }

    fn counters(&self) -> Option<Counters> {
        counters(self.environment.root, self.behind)
    }

    /// Ends the run between two steps when it was asked to stop.
    fn heed_stop(&mut self) -> Result<(), How> {
        if self.stop.is_asked() {
            self.tell_stopping();
            return Err(How::Stopped);
        }
        Ok(())
    }

    fn tell_stopping(&mut self) {
        if !self.is_stopping {
            self.is_stopping = true;
            self.log.say(EventKind::Stopping);
        }
    }

    /// Why what runs has to end `now`, if it has to.
    fn cause(&mut self, now: Duration) -> Option<Cause> {
        if self.stop.is_asked() {
            self.tell_stopping();
            return Some(Cause::Stop);
        }
        self.budget
            .as_ref()
            .is_some_and(|budget| now >= budget.deadline())
            .then_some(Cause::Limit)
    }

    /// Waits for a moment, and not past the time of the limit.
    fn wait(&self) {
        let left = self
            .budget
            .as_ref()
            .map(|budget| budget.time_left(self.now()))
            .filter(|left| !left.is_zero());
        self.environment
            .clock
            .wait(left.map_or(TICK, |left| left.min(TICK)));
    }

    /// What the drive's counter for `direction` has, if the drive is known and has one.
    fn counted(&self, direction: Direction) -> Option<u64> {
        self.counters().map(|counters| moved(counters, direction))
    }

    /// Tells what the drive's counter for `direction` shows, when it is time. Without a counter it
    /// tells that alone, because the time of the run is that of its events. Gives whether a second of a
    /// sustained write or a part of a gap was told.
    fn follow(&mut self, watch: &mut Watch, direction: Direction) -> bool {
        let now = self.now();
        if !watch.is_due(now) {
            return false;
        }
        let seen = watch.see(now, self.counted(direction));
        let has_seconds = !seen.seconds.is_empty();
        for second in seen.seconds {
            self.log.say(second);
        }
        if seen.is_due {
            self.log.say(EventKind::Live(seen.live));
        }
        has_seconds
    }

    fn write_file(
        &mut self,
        number: usize,
        step: Step,
        folder: Folder,
        bytes: u64,
    ) -> Result<(), How> {
        let started = self.begin();
        if let Some(budget) = &self.budget {
            budget.allow_file(started, bytes).map_err(limit_reached)?;
        }
        let file = self.new_file(folder)?;
        self.log.say(EventKind::Step { number, step });
        let mut watch = Watch::live(started, self.counted(Direction::Writing));
        let progress = Progress::new(bytes);
        let writer = self.environment.writer;
        let mut cause = None;
        // On a thread of its own, so that a request that hangs does not hold up the clock.
        let written = thread::scope(|scope| {
            let writer = thread::Builder::new()
                .name("test-file-writer".to_owned())
                .spawn_scoped(scope, || writer(&file, &progress))?;
            while !writer.is_finished() {
                self.wait();
                self.follow(&mut watch, Direction::Writing);
                let now = self.now();
                if cause.is_none() {
                    cause = self.cause(now);
                    if cause.is_some() {
                        progress.stop();
                    } else if now.saturating_sub(started) >= SETTLE_AFTER {
                        self.settle(&progress, now.saturating_sub(started));
                    }
                }
            }
            writer
                .join()
                .map_err(|_| io::Error::other("the writer of the test file panicked"))
        });
        self.work_ended = self.now();
        let time = self.work_ended.saturating_sub(started);
        self.count_written(progress.written());
        let is_complete = match written {
            Ok(Ok(written)) => written.is_complete,
            // What the drive said while it was being stopped does not matter any more.
            Ok(Err(_)) if cause == Some(Cause::Stop) => false,
            Ok(Err(error)) => {
                return Err(self.drive_failed(&error.source, Direction::Writing));
            }
            Err(error) => return Err(self.drive_failed(&error, Direction::Writing)),
        };
        if !is_complete {
            cause.map_or(Ok(()), Cause::how)?;
            let error = io::Error::other("the test file is not complete");
            return Err(self.drive_failed(&error, Direction::Writing));
        }
        self.settle(&progress, time);
        self.log.say(EventKind::FileWritten {
            folder,
            bytes: progress.written(),
            time,
        });
        self.files.push((folder, file));
        Ok(())
    }

    /// Settles the size of the test files by what was written of the first in `time`, unless it is.
    fn settle(&mut self, progress: &Progress, time: Duration) {
        let Some(ScheduledSize::Provisional(_)) = self.schedule.file_size() else {
            return;
        };
        // Nothing yet: the next look decides.
        let Some(speed) = Speed::of(progress.written(), time) else {
            return;
        };
        self.schedule = self.schedule.clone().settle(speed);
        if let Some(size) = self.schedule.file_size().map(ScheduledSize::size) {
            progress.shrink_to(size.bytes());
            self.log.say(EventKind::Settling(speed.bytes_per_second()));
            self.log.say(EventKind::SizeSettled(size));
        }
    }

    fn reserve_file(
        &mut self,
        number: usize,
        step: Step,
        folder: Folder,
        bytes: u64,
    ) -> Result<(), How> {
        self.begin();
        let file = self.new_file(folder)?;
        self.log.say(EventKind::Step { number, step });
        reserve(&file, bytes).map_err(|error| self.drive_failed(&error, Direction::Writing))?;
        self.files.push((folder, file));
        Ok(())
    }

    fn new_file(&self, folder: Folder) -> Result<File, How> {
        self.folder
            .check()
            .map_err(|gone| self.folder_failed(&io::Error::other(gone)))?;
        self.folder
            .new_file(folder)
            .map_err(|error| self.folder_failed(&error))
    }

    fn run_job(&mut self, number: usize, step: Step, planned: Job) -> Result<(), How> {
        let mut was_untimed = false;
        loop {
            let now = self.begin();
            let job = match &self.budget {
                Some(budget) => budget.allow_job(now, &planned).map_err(limit_reached)?,
                None => planned,
            };
            // Each attempt, because the limit can have left less for a second one.
            self.log.say(EventKind::Step {
                number,
                step: Step {
                    action: Action::Run(job),
                    ..step
                },
            });
            let ran = self.run_once(&job)?;
            self.count_job(&job, &ran.result);
            if self.engine == Engine::IoUring && matches!(ran.result, Err(JobError::EngineRefused))
            {
                tracing::info!("The system refuses io_uring: the jobs run with libaio");
                self.engine = Engine::Libaio;
                self.heed_stop()?;
                continue;
            }
            if ran.is_untimed() {
                // A read writes nothing, so it can be measured again whatever the limit.
                if was_untimed || matches!(job.work, Work::Write { .. }) {
                    if self.is_sustained() {
                        self.tell_write_ended(EndedBy::Unknown, ran.took);
                    }
                    // What ends the run anyway is no failure of fio.
                    ran.cause.map_or(Ok(()), Cause::how)?;
                    return Err(fio_failed(&"fio did not say how long a job took"));
                }
                tracing::warn!("fio did not say how long a job took: it is measured again");
                was_untimed = true;
                self.heed_stop()?;
                continue;
            }
            return if self.is_sustained() {
                self.judge_sustained(step.round, job, ran)
            } else {
                self.judge(step.round, job, ran)
            };
        }
    }

    /// Runs `job` until it ends, or until something ends it.
    fn run_once(&mut self, job: &Job) -> Result<Ran, How> {
        let direction = Direction::of(job.work);
        let Some((_, file)) = self.files.iter().find(|(folder, _)| *folder == job.folder) else {
            return Err(How::Failed(Failure::Folder(
                "a job has no test file".to_owned(),
            )));
        };
        let is_sustained = self.is_sustained();
        let before = self.counters();
        if is_sustained && before.is_none() {
            // Its speed over time would have no start.
            return Err(How::Failed(if self.is_unplugged() {
                Failure::Unplugged
            } else {
                Failure::NoCounters
            }));
        }
        let started = self.now();
        let mut guarded = self
            .environment
            .fio
            .start(job, self.engine, file, self.active)
            .map_err(|error| match error {
                StartError::NotAFile | StartError::TooSmall { .. } => {
                    How::Failed(Failure::Folder(error.to_string()))
                }
                StartError::Io(_) => fio_failed(&error),
            })?;
        let mut watch = match before.map(|counters| moved(counters, direction)) {
            Some(first) if is_sustained => Watch::with_seconds(started, first),
            first => Watch::live(started, first),
        };
        let too_late = started
            .saturating_add(longest(job))
            .saturating_add(OVERTIME);
        let mut cause = None;
        // An error here is the one `wait` gives below.
        while !guarded.has_ended().unwrap_or(true) {
            self.wait();
            let has_seconds = self.follow(&mut watch, direction);
            if cause.is_some() {
                continue;
            }
            let now = self.now();
            cause = self
                .cause(now)
                .or_else(|| (has_seconds && self.has_dropped()).then_some(Cause::Drop))
                .or_else(|| (now >= too_late).then_some(Cause::Overtime));
            let Some(cause) = cause else {
                continue;
            };
            if is_sustained {
                if let Some(gap) = watch.tell_gap(now) {
                    self.log.say(gap);
                }
                self.log.say(EventKind::StopAsked(cause.what_for()));
            }
            if let Err(error) = guarded.stop() {
                tracing::error!("The guard of fio cannot be asked to stop: {error}");
            }
        }
        let after = self.counters();
        self.work_ended = self.now();
        let last = after.map(|counters| moved(counters, direction));
        for second in watch.end(self.work_ended, last) {
            self.log.say(second);
        }
        let took = self.work_ended.saturating_sub(started);
        let ended = guarded.wait().map_err(|error| fio_failed(&error))?;
        Ok(Ran {
            result: ended.report(job, self.engine),
            was_stopped: ended.was_stopped(),
            was_stopped_by_guard: ended.was_stopped_by_guard(),
            cause,
            took,
            counted: Counted::between(self.behind, before, after, took),
        })
    }

    fn is_sustained(&self) -> bool {
        self.schedule.sustained_limit().is_some()
    }

    fn has_dropped(&self) -> bool {
        matches!(self.log.recorder.state().course(), Some(Course::Dropped(_)))
    }

    fn tell_write_ended(&mut self, by: EndedBy, after: Duration) {
        self.log.say(EventKind::WriteEnded(WriteEnd { by, after }));
    }

    /// Tells what ended the sustained write `job` and its value, if it has one, and whether the run
    /// goes on.
    fn judge_sustained(&mut self, round: u8, job: Job, ran: Ran) -> Result<(), How> {
        let (by, how) = match self.error_of_drive(&ran.result) {
            Some(failure) => (EndedBy::Error, Err(failure)),
            None => ran.ending(&job),
        };
        self.tell_write_ended(by, ran.took);
        let is_value = match by {
            EndedBy::Drop | EndedBy::Amount | EndedBy::Time | EndedBy::AmountAndTime => true,
            // The course of one that was cut short is until then.
            EndedBy::RunLimit | EndedBy::User => ran.is_long_enough(),
            EndedBy::Error => false,
            EndedBy::Unknown => how.is_ok(),
        };
        if is_value && let Ok(report) = ran.result {
            self.tell_value(round, job, report, ran.counted);
        }
        how
    }

    /// How the run ends with an error of the drive in a sustained write, if there was one: fio has it,
    /// or the drive is gone, which is looked for before anything else is believed.
    fn error_of_drive(&self, result: &Result<Report, JobError>) -> Option<How> {
        let is_unplugged = match result {
            Err(JobError::Failed { error, .. }) => {
                let error = io::Error::from_raw_os_error(*error);
                return Some(self.drive_failed(&error, Direction::Writing));
            }
            Ok(_) => is_gone(self.environment.root, self.behind),
            // fio did not start.
            Err(JobError::EngineRefused | JobError::Guard(Some(_))) => false,
            Err(
                JobError::Refused(_)
                | JobError::Killed(_)
                | JobError::Guard(None)
                | JobError::Answer(_),
            ) => self.is_unplugged(),
        };
        is_unplugged.then_some(How::Failed(Failure::Unplugged))
    }

    fn tell_value(
        &mut self,
        round: u8,
        job: Job,
        report: Report,
        counted: Result<Counted, Unverified>,
    ) {
        let check = Check::of(&job, &report, counted);
        self.log.say(EventKind::Measured(Box::new(Measurement {
            round,
            job,
            engine: self.engine,
            report,
            counted,
            check,
        })));
    }

    /// Tells the value of `job` of another test, if it is one, and whether the run goes on.
    fn judge(&mut self, round: u8, job: Job, ran: Ran) -> Result<(), How> {
        let is_long_enough = ran.is_long_enough();
        let report = match (ran.result, ran.cause) {
            (Ok(report), _) => report,
            // It ended, though not with an answer.
            (Err(_), Some(cause @ Cause::Stop)) => return cause.how(),
            (Err(JobError::Failed { error, .. }), _) => {
                let error = io::Error::from_raw_os_error(error);
                return Err(self.drive_failed(&error, Direction::of(job.work)));
            }
            (Err(_), Some(cause)) => return cause.how(),
            (Err(error), None) => return Err(job_failed(&error)),
        };
        // A repeat that the user cut short is none.
        if !ran.was_stopped || (ran.cause == Some(Cause::Limit) && is_long_enough) {
            self.tell_value(round, job, report, ran.counted);
        }
        match ran.cause {
            // It was done before the time was over: the next step sees whether anything is left.
            Some(Cause::Limit) if !ran.was_stopped => Ok(()),
            Some(cause) => cause.how(),
            None if ran.was_stopped => Err(fio_failed(&SOMETHING_ELSE)),
            None => Ok(()),
        }
    }

    fn count_written(&mut self, bytes: u64) {
        self.written.bytes = self.written.bytes.saturating_add(bytes);
        if let Some(budget) = &mut self.budget {
            budget.count_request(bytes);
        }
    }

    /// Counts what `job` wrote, as far as its `result` tells.
    fn count_job(&mut self, job: &Job, result: &Result<Report, JobError>) {
        let moved = match result {
            Ok(report) => Some(report.bytes),
            Err(JobError::Failed { bytes, .. }) => Some(*bytes),
            // fio did not run, or did not get to a request.
            Err(
                JobError::EngineRefused
                | JobError::Guard(Some(
                    Outcome::NotStarted(_) | Outcome::NoLease(_) | Outcome::Stopped,
                )),
            ) => Some(0),
            Err(
                JobError::Refused(_)
                | JobError::Killed(_)
                | JobError::Guard(_)
                | JobError::Answer(_),
            ) => None,
        };
        let written = match job.work {
            Work::Read { .. } => moved.map(|_| 0),
            Work::Write { .. } => moved,
        };
        match written {
            Some(bytes) => self.written.bytes = self.written.bytes.saturating_add(bytes),
            None => self.written.is_incomplete = true,
        }
        if let Some(budget) = &mut self.budget {
            budget.count_job(job, written);
        }
    }

    /// How the run ends after an `error` of the folder or a file in it.
    fn folder_failed(&self, error: &io::Error) -> How {
        How::Failed(
            self.known_failure(error)
                .unwrap_or_else(|| Failure::Folder(error.to_string())),
        )
    }

    /// How the run ends after an `error` of reading or writing the test file.
    fn drive_failed(&self, error: &io::Error, direction: Direction) -> How {
        tracing::warn!("The test ends with an error of its file: {error}");
        How::Failed(self.known_failure(error).unwrap_or(match direction {
            Direction::Reading => Failure::ReadError,
            Direction::Writing => Failure::WriteError,
        }))
    }

    /// What is behind `error`, if it is not the file itself. A drive that was unplugged gives all
    /// kinds of errors, so that is looked at first, but for one that only a full place gives.
    fn known_failure(&self, error: &io::Error) -> Option<Failure> {
        let of_the_place = of_the_place(error);
        if of_the_place != Some(Failure::Full) && self.is_unplugged() {
            return Some(Failure::Unplugged);
        }
        of_the_place
    }

    /// Whether the kernel does not know the drive any more. The error of a request can come before it
    /// says so.
    fn is_unplugged(&self) -> bool {
        // A sustained write is not scheduled without counters, so they were there.
        let had_counters = self.counted_before.is_some() || self.is_sustained();
        if drive_name(self.behind).is_none() || !had_counters {
            return false;
        }
        let latest = self.now().saturating_add(GONE_WITHIN);
        loop {
            if is_gone(self.environment.root, self.behind) {
                return true;
            }
            if self.now() >= latest {
                return false;
            }
            self.environment.clock.wait(GONE_LOOK);
        }
    }
}

/// The longest `job` takes, by its own limits.
fn longest(job: &Job) -> Duration {
    match job.work {
        Work::Read { warm_up, time } => warm_up.saturating_add(time),
        Work::Write { at_most, .. } => at_most,
    }
}

const fn moved(counters: Counters, direction: Direction) -> u64 {
    match direction {
        Direction::Reading => counters.read_bytes,
        Direction::Writing => counters.written_bytes,
    }
}

fn limit_reached(_: LimitReached) -> How {
    How::LimitReached
}

fn fio_failed(why: &impl ToString) -> How {
    How::Failed(Failure::FioFailed(why.to_string()))
}

/// How the run ends when fio did not do a job, for a reason that is not the drive's.
fn job_failed(error: &JobError) -> How {
    let no_such_file = Errno::NOENT.raw_os_error();
    match error {
        JobError::EngineRefused => How::Failed(Failure::NoEngine),
        JobError::Guard(Some(Outcome::NotStarted(number))) if *number == no_such_file => {
            How::Failed(Failure::FioMissing)
        }
        JobError::Guard(None) => fio_failed(&"the guard of fio ended before fio did"),
        JobError::Guard(Some(_))
        | JobError::Failed { .. }
        | JobError::Refused(_)
        | JobError::Killed(_)
        | JobError::Answer(_) => fio_failed(error),
    }
}
