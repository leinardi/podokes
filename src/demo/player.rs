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

//! Plays the events of a run as time goes by, and ends it early when it is stopped or fails.

use std::time::Duration;

use bench::{
    event::{EndedBy, EventKind, Failure, How, Leftover, Measurement, RunEvent, StopFor, WriteEnd},
    schedule::Action,
    speed::Speed,
    state::{Phase, RunState},
    verify::{Check, Counted},
};
use machine::counters::Counters;

use super::script::close;

/// How long a stop takes: what runs ends, then the folder is removed.
const STOPPING: Duration = Duration::from_millis(4_500);
const REMOVING: Duration = Duration::from_millis(1_500);
/// How long the folder takes to be removed after a failure.
const REMOVING_AFTER_FAILURE: Duration = Duration::from_millis(500);

/// A run of the demo that is played.
#[derive(Clone, Debug)]
pub(crate) struct Player {
    /// What has not happened yet, the next event last.
    ahead: Vec<RunEvent>,
    /// What has happened.
    past: Vec<RunEvent>,
    /// How many of these the application was told.
    told: usize,
    state: RunState,
    now: Duration,
    total: Duration,
}

impl Player {
    /// The run of `events`, at its start.
    pub(super) fn new(mut events: Vec<RunEvent>) -> Self {
        let total = events.last().map_or(Duration::ZERO, |event| event.at);
        events.reverse();
        Self {
            ahead: events,
            past: Vec::new(),
            told: 0,
            state: RunState::default(),
            now: Duration::ZERO,
            total,
        }
    }

    /// The run as it is now.
    #[cfg(test)]
    pub(super) const fn state(&self) -> &RunState {
        &self.state
    }

    /// The time of the run.
    #[cfg(test)]
    pub(super) const fn now(&self) -> Duration {
        self.now
    }

    /// Whether it has ended.
    pub(crate) const fn is_over(&self) -> bool {
        self.state.end.is_some()
    }

    /// Lets `time` go by.
    pub(crate) fn advance(&mut self, time: Duration) {
        self.now += time;
        while let Some(event) = self.ahead.pop_if(|event| event.at <= self.now) {
            self.state.apply(&event);
            self.past.push(event);
        }
    }

    /// Goes to `percent` of the time of the run.
    pub(super) fn go_to(&mut self, percent: u32) {
        let at = self.total * percent / 100;
        self.advance(at.saturating_sub(self.now));
    }

    /// Goes to half a second into the first step from `percent` of the time on that `is_it` takes: its
    /// round, and what it does.
    pub(super) fn go_to_step(&mut self, percent: u32, is_it: impl Fn(u8, Action) -> bool) {
        let from = self.total * percent / 100;
        let at = self.ahead.iter().rev().find_map(|event| match event.kind {
            EventKind::Step { step, .. } if event.at >= from && is_it(step.round, step.action) => {
                Some(event.at)
            }
            EventKind::Step { .. }
            | EventKind::Live(_)
            | EventKind::Second(_)
            | EventKind::Unseen { .. }
            | EventKind::StopAsked(_)
            | EventKind::WriteEnded(_)
            | EventKind::FileWritten { .. }
            | EventKind::Settling(_)
            | EventKind::SizeSettled(_)
            | EventKind::Measured(_)
            | EventKind::Stopping
            | EventKind::CleaningUp
            | EventKind::CleanedUp(_)
            | EventKind::Ended(_) => None,
        });
        if let Some(at) = at {
            self.advance((at + Duration::from_millis(500)).saturating_sub(self.now));
        }
    }

    /// Goes on to the next moment at which the speed is told, or that it is not known.
    pub(super) fn go_to_live(&mut self) {
        let is_told = |event: &RunEvent| matches!(event.kind, EventKind::Live(_));
        while self.goes_on() && !self.past.last().is_some_and(is_told) {
            let Some(at) = self.ahead.last().map(|event| event.at) else {
                return;
            };
            self.advance(at.saturating_sub(self.now));
        }
    }

    /// Goes to the end.
    pub(super) fn finish(&mut self) {
        while let Some(at) = self.ahead.first().map(|event| event.at) {
            self.advance(at.saturating_sub(self.now));
        }
    }

    /// Stops the run, as the user does. One that is stopping already goes on doing so.
    pub(crate) fn stop(&mut self) {
        if !self.goes_on() {
            return;
        }
        let mut first = vec![RunEvent {
            at: self.now,
            kind: EventKind::Stopping,
        }];
        first.extend(self.cut_write(EndedBy::User, self.now + STOPPING));
        self.end(first, STOPPING, REMOVING, How::Stopped, Leftover::None);
    }

    /// Goes on as `other`, which is the same run in other conditions, unless it is ending already.
    pub(super) fn go_on_as(&mut self, mut other: Self) {
        if !self.goes_on() {
            return;
        }
        other.ahead.retain(|event| event.at > self.now);
        self.ahead = other.ahead;
    }

    /// Whether it can still be stopped or fail.
    pub(crate) const fn goes_on(&self) -> bool {
        matches!(self.state.phase, Phase::Starting | Phase::Working)
    }

    /// Ends the run with `failure`, unless it is ending already.
    pub(crate) fn fail(&mut self, failure: Failure) {
        if !self.goes_on() {
            return;
        }
        // Nothing can be removed from a drive that is gone or read-only.
        let leftover = match failure {
            Failure::Unplugged | Failure::ReadOnly => Leftover::Folder,
            Failure::FioMissing
            | Failure::FioFailed(_)
            | Failure::NoEngine
            | Failure::Folder(_)
            | Failure::Full
            | Failure::ReadError
            | Failure::WriteError
            | Failure::NoCounters
            | Failure::Closed => Leftover::None,
        };
        let how = How::Failed(failure);
        let first = self.cut_write(EndedBy::Error, self.now);
        self.end(first, Duration::ZERO, REMOVING_AFTER_FAILURE, how, leftover);
    }

    /// What is told of a sustained write that is ended before its time, `by` the user or an error, and over `at` a
    /// time; nothing for another test. Its value is that of the whole write, as far as it has come.
    fn cut_write(&self, by: EndedBy, at: Duration) -> Vec<RunEvent> {
        let is_end = |event: &RunEvent| matches!(event.kind, EventKind::WriteEnded(_));
        if self.state.job.is_none() || !self.ahead.iter().any(is_end) {
            return Vec::new();
        }
        let after = self
            .state
            .seconds
            .iter()
            .map(|_| Duration::from_secs(1))
            .sum();
        let ended = RunEvent {
            at,
            kind: EventKind::WriteEnded(WriteEnd { by, after }),
        };
        if by != EndedBy::User {
            return vec![ended];
        }
        let asked = RunEvent {
            at: self.now,
            kind: EventKind::StopAsked(StopFor::User),
        };
        let measured = self.cut_value(after).map(|value| RunEvent {
            at,
            kind: EventKind::Measured(Box::new(value)),
        });
        [asked, ended].into_iter().chain(measured).collect()
    }

    /// The value of the sustained write that is played if it ends `after` a time.
    fn cut_value(&self, after: Duration) -> Option<Measurement> {
        let mut value = self.ahead.iter().find_map(|event| {
            if let EventKind::Measured(value) = &event.kind {
                Some(value.as_ref().clone())
            } else {
                None
            }
        })?;
        let second = |event: &RunEvent| {
            if let EventKind::Second(bytes) = event.kind {
                bytes
            } else {
                0
            }
        };
        let so_far: u64 = self.state.seconds.iter().sum();
        let whole = so_far + self.ahead.iter().map(second).sum::<u64>();
        let part = |bytes: u64| {
            let part = u128::from(bytes) * u128::from(so_far) / u128::from(whole.max(1));
            u64::try_from(part).unwrap_or(u64::MAX)
        };
        let block = value.job.shape.block_size;
        value.report.bytes = part(value.report.bytes).next_multiple_of(block);
        value.report.time = after;
        value.report.bytes_per_second = Speed::of(value.report.bytes, after)?.bytes_per_second();
        value.counted = value.counted.map(|counted| Counted {
            moved: Counters {
                read_bytes: part(counted.moved.read_bytes),
                written_bytes: part(counted.moved.written_bytes),
                ..counted.moved
            },
            elapsed: after,
        });
        value.check = Check::of(&value.job, &value.report, value.counted);
        Some(value)
    }

    fn end(
        &mut self,
        first: Vec<RunEvent>,
        wait: Duration,
        time: Duration,
        how: How,
        leftover: Leftover,
    ) {
        let mut events = self.past.clone();
        events.extend(first);
        close(&mut events, self.now + wait, time, how, leftover);
        self.ahead = events.split_off(self.past.len());
        self.ahead.reverse();
        self.advance(Duration::ZERO);
    }

    /// What has happened since this was last asked for.
    pub(crate) fn news(&mut self) -> Vec<RunEvent> {
        let news = self.past.get(self.told..).unwrap_or_default().to_vec();
        self.told = self.past.len();
        news
    }

    /// Every event so far, for a record.
    pub(super) fn into_past(self) -> Vec<RunEvent> {
        self.past
    }
}
