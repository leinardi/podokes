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

//! A test from its start until it is no longer shown, as the window knows it: what `bench` makes of the events
//! so far, the speeds of the measurement that goes on, and how long the whole takes, which is corrected as the
//! test shows how fast the drive is.

use std::time::Duration;

use bench::{
    estimate::{Speeds, estimate},
    event::{EventKind, RunEvent},
    file::RunId,
    schedule::{Action, Schedule, ScheduledSize, Step, Work},
    speed::Speed,
    state::{Phase, RunState},
    test::{FileSize, Test},
};

use crate::{
    expected::{Expected, middle},
    history::PastRun,
    live_write::LiveWrite,
    pacer::INTERVAL,
    place_entry::PlaceEntry,
    place_view::schedule,
    results_table::Measured,
    subject::Subject,
};

/// How many speeds of a measurement are drawn: those of 20 s.
pub(crate) const DRAWN: usize = 80;

/// How a test is over that has not told its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WithoutEnd {
    /// It did not begin, and why.
    NotBegun(String),
    /// What did it has ended in the middle.
    BrokenOff,
}

/// The test.
#[derive(Clone, Debug)]
pub(crate) struct LiveRun {
    pub(crate) subject: Subject,
    schedule: Schedule,
    speeds: Speeds,
    /// How fast the drive may be at most, as far as was known before.
    fastest: Speed,
    /// How long it takes from the start to the end.
    length: Duration,
    /// Whether nothing was measured on the drive that says how long it takes.
    is_guess: bool,
    state: RunState,
    /// The time of the test.
    now: Duration,
    /// When it was started, in milliseconds since 1970.
    pub(crate) started_ms: u64,
    /// Why it has no end of its own, once that is so.
    without_end: Option<WithoutEnd>,
    /// What its record is called, once it has ended and has one.
    record: Option<RunId>,
    /// How fast the drive was since what runs began.
    speeds_now: Vec<u64>,
    is_stopping: bool,
    /// What only a sustained write has.
    write: Option<LiveWrite>,
}

impl LiveRun {
    /// `test` in `entry`, started at `started_ms`, before it begins. `past` are the tests that count there. None
    /// where it cannot run.
    pub(crate) fn new(
        entry: &PlaceEntry,
        test: Test,
        past: &[&PastRun],
        started_ms: u64,
    ) -> Option<Self> {
        let schedule = schedule(entry, test).ok()?;
        let expected = Expected::of(entry, past, &schedule)?;
        let subject = Subject::of(entry);
        Some(Self {
            write: LiveWrite::new(&schedule, &subject.place, expected.fastest()),
            subject,
            speeds: expected.speeds(),
            fastest: expected.fastest(),
            length: middle(expected.length(&schedule)),
            is_guess: matches!(expected, Expected::Between { .. }),
            schedule,
            state: RunState::default(),
            now: Duration::ZERO,
            started_ms,
            without_end: None,
            record: None,
            speeds_now: Vec::new(),
            is_stopping: false,
        })
    }

    /// Takes in what has happened.
    pub(crate) fn apply(&mut self, events: &[RunEvent]) {
        let mut has_news = false;
        for event in events {
            let round = self.round();
            self.now = event.at;
            self.state.apply(event);
            has_news |= self.write.as_mut().is_some_and(|write| write.see(event));
            match &event.kind {
                EventKind::Step { number, step } => {
                    self.speeds_now.clear();
                    if step.round > round {
                        self.correct(*number, event.at);
                    }
                }
                EventKind::Live(speed) => self.speeds_now.extend(speed),
                // The drive may have no counters, so this is what the writer of the file has seen.
                EventKind::Settling(speed) => {
                    if let Some(speed) = Speed::new(*speed) {
                        self.speeds.set_writing(speed);
                    }
                }
                EventKind::SizeSettled(size) => self.settle(*size),
                EventKind::FileWritten { .. } => {
                    if let Some(speed) = self.state.writing {
                        self.speeds.set_writing(speed);
                    }
                    if self.round() == 1
                        && let Some(step) = self.state.step
                    {
                        self.is_guess = false;
                        self.correct(step.number + 1, event.at);
                    }
                }
                EventKind::Measured(measurement) => {
                    if let (Work::Write { .. }, Some(speed)) = (
                        measurement.job.work,
                        Speed::new(measurement.report.bytes_per_second),
                    ) {
                        let took = measurement
                            .counted
                            .as_ref()
                            .ok()
                            .map(|counted| counted.elapsed);
                        self.speeds.saw(&measurement.job, speed, took);
                    }
                }
                EventKind::Stopping => self.is_stopping = true,
                EventKind::Second(_)
                | EventKind::Unseen { .. }
                | EventKind::StopAsked(_)
                | EventKind::WriteEnded(_)
                | EventKind::CleaningUp
                | EventKind::CleanedUp(_)
                | EventKind::Ended(_) => {}
            }
        }
        if let Some(write) = self.write.as_mut().filter(|_| has_news) {
            write.draw(&self.state);
        }
    }

    /// The size of the test files is final.
    fn settle(&mut self, size: FileSize) {
        self.schedule = self.schedule.clone().with_size(size);
        if let Some(step) = self.state.step {
            self.correct(step.number, step.since);
        }
    }

    /// Corrects the length, when the step `number` begins at `from`.
    fn correct(&mut self, number: usize, from: Duration) {
        let left = self.schedule.steps().get(number..).unwrap_or_default();
        self.length = from + self.length_of(left);
    }

    fn length_of(&self, steps: &[Step]) -> Duration {
        let estimate = estimate(steps, &self.speeds, None, Duration::ZERO);
        middle((estimate.shortest, estimate.longest))
    }

    /// The user asked it to stop, which its events tell a moment later.
    pub(crate) const fn ask_to_stop(&mut self) {
        self.is_stopping = true;
    }

    /// It has ended, and has the record `id`.
    pub(crate) fn recorded(&mut self, id: RunId) {
        self.record = Some(id);
    }

    /// What its record is called, once it has ended and has one.
    pub(crate) const fn record(&self) -> Option<&RunId> {
        self.record.as_ref()
    }

    pub(crate) const fn test(&self) -> Test {
        self.schedule.test()
    }

    /// What its events say.
    pub(crate) const fn state(&self) -> &RunState {
        &self.state
    }

    /// What only a sustained write has.
    pub(crate) const fn write(&self) -> Option<&LiveWrite> {
        self.write.as_ref()
    }

    pub(crate) const fn now(&self) -> Duration {
        self.now
    }

    /// How long it takes from the start to the end, as far as is known.
    pub(crate) const fn length(&self) -> Duration {
        self.length
    }

    /// Whether that is known from the connection of the drive at best.
    pub(crate) const fn is_guess(&self) -> bool {
        self.is_guess
    }

    /// How fast the drive may be at most, as far as was known before the test.
    pub(crate) const fn fastest(&self) -> Speed {
        self.fastest
    }

    /// The round it is in, from 1.
    pub(crate) fn round(&self) -> u8 {
        self.state.round.max(1)
    }

    /// The worker has returned without an end, because of `why`: the test did not begin, or it broke off.
    pub(crate) fn give_up(&mut self, why: String) {
        self.without_end = Some(if self.state.step.is_some() {
            WithoutEnd::BrokenOff
        } else {
            WithoutEnd::NotBegun(why)
        });
    }

    /// Why it has no end of its own, once that is so.
    pub(crate) const fn without_end(&self) -> Option<&WithoutEnd> {
        self.without_end.as_ref()
    }

    /// What it has measured.
    pub(crate) const fn measured(&self) -> Measured<'_> {
        Measured {
            subject: &self.subject,
            test: self.test(),
            state: &self.state,
            is_running: self.can_stop(),
            is_damaged: false,
        }
    }

    /// Whether it was asked to stop.
    pub(crate) const fn is_stopping(&self) -> bool {
        self.is_stopping
    }

    /// Whether it can still be stopped.
    pub(crate) const fn can_stop(&self) -> bool {
        !self.is_stopping
            && self.without_end.is_none()
            && matches!(self.state.phase, Phase::Starting | Phase::Working)
    }

    /// The size of the test files, as a new one is begun with, and whether it is final.
    pub(crate) const fn file_size(&self) -> Option<ScheduledSize> {
        self.schedule.file_size()
    }

    /// Whether the first test file is being written.
    pub(crate) const fn is_first_file(&self) -> bool {
        matches!(self.state.phase, Phase::Working)
            && matches!(&self.state.step, Some(step)
                if step.step.round == 1 && matches!(step.step.action, Action::WriteFile { .. }))
            && self.state.writing.is_none()
    }

    /// How fast the drive was since what runs began, the last one last.
    pub(crate) fn speeds_now(&self) -> &[u64] {
        &self.speeds_now
    }

    /// How many speeds what runs gives until it ends.
    pub(crate) fn speeds_expected(&self) -> usize {
        let Some(step) = self.state.step else {
            return 0;
        };
        let time = match step.step.action {
            // By what it does now: at the first file nothing better is known.
            Action::WriteFile { bytes, .. } => mean(&self.speeds_now)
                .map_or(Duration::ZERO, |speed| speed.time_for(self.bytes(bytes))),
            Action::ReserveFile { .. } | Action::Run(_) => self.length_of(&[step.step]),
        };
        usize::try_from(time.as_millis().div_ceil(INTERVAL.as_millis())).unwrap_or(usize::MAX)
    }

    /// The bytes of a test file that was begun with `begun`.
    fn bytes(&self, begun: u64) -> u64 {
        match self.file_size() {
            Some(ScheduledSize::Settled(size)) => size.bytes().min(begun),
            Some(ScheduledSize::Provisional(_)) | None => begun,
        }
    }
}

fn mean(speeds: &[u64]) -> Option<Speed> {
    let count = u64::try_from(speeds.len())
        .ok()
        .filter(|count| *count > 0)?;
    Speed::new(speeds.iter().sum::<u64>() / count)
}
