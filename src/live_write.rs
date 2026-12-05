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

//! A sustained write while it runs (ui.md, "Sustained write while running"): its limits as the runner tells them,
//! what the drive has written, and the card with the speed over time, which can have thousands of seconds and is made
//! once a second at most.

use std::{rc::Rc, time::Duration};

use bench::{
    analysis::{Course, JUDGED_FROM, is_uneven},
    event::{EventKind, RunEvent},
    schedule::{Action, Job, Schedule, Work, free_space_for},
    speed::Speed,
    state::RunState,
    test::{Amount, Kind, SustainedWrite, Test},
};

use crate::{
    graph::{
        Graph,
        over_time::{Progress, Ten, stretches, written},
    },
    note::{Glyph, Note, Tint},
    words::{format, graph as words, live, start},
};

/// How often the card is made at most.
const EVERY: Duration = Duration::from_secs(1);
/// How late the end of a second can be read. Those that are not late come sooner after one that is.
const LATE: Duration = Duration::from_millis(250);

/// The card with the speed over time, and the notes below the graph.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WriteCurve {
    pub(crate) caption: String,
    pub(crate) graph: Graph,
    pub(crate) notes: Vec<Note>,
    /// The speed every 10 seconds, once the write has ended.
    pub(crate) tens: Vec<Ten>,
}

/// What ends the write, if the speed does not drop before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    pub(crate) time: Duration,
    pub(crate) bytes: u64,
}

impl Limits {
    /// Those of `job`, if it writes.
    pub(crate) const fn of(job: &Job) -> Option<Self> {
        match job.work {
            Work::Write { amount, at_most } => Some(Self {
                time: at_most,
                bytes: amount,
            }),
            Work::Read { .. } => None,
        }
    }
}

/// The amount that the sustained write `test` was asked for, in whole blocks; none for a share of the drive, which
/// takes the free space into account.
pub(crate) const fn asked(test: Test) -> Option<u64> {
    match test.kind {
        Kind::SustainedWrite(write) => match write.amount() {
            Amount::Bytes(bytes) => Some(bytes - bytes % SustainedWrite::SHAPE.block_size),
            Amount::ShareOfCapacity(_) => None,
        },
        Kind::Quick(_) | Kind::BlockSizes => None,
    }
}

/// The write.
#[derive(Clone, Debug)]
pub(crate) struct LiveWrite {
    place: String,
    /// The amount that was asked for, in whole blocks; none for a share of the drive.
    asked: Option<u64>,
    /// How fast the drive may be.
    expected: Speed,
    limits: Limits,
    /// When fio was started, in the time of the test.
    since: Option<Duration>,
    /// When the card is made next, unless that is due sooner by [`LATE`].
    next: Duration,
    /// What the drive had written when the card was made, if that is known, and when its speed had fallen.
    written: Option<u64>,
    fell_after: Option<u64>,
    curve: Rc<WriteCurve>,
}

impl LiveWrite {
    /// That of `schedule` in `place`, before it begins; none for another test.
    pub(crate) fn new(schedule: &Schedule, place: &str, expected: Speed) -> Option<Self> {
        let limit = schedule.sustained_limit()?;
        let limits = Limits {
            time: limit.time,
            bytes: limit.bytes,
        };
        let mut write = Self {
            place: place.to_owned(),
            asked: asked(schedule.test()),
            expected,
            limits,
            since: None,
            next: Duration::ZERO,
            written: None,
            fell_after: None,
            curve: Rc::new(WriteCurve {
                caption: words::up_to_the_limit(),
                graph: Graph::over_time(&[], None, Progress::Ended { sentence: "" }),
                notes: Vec::new(),
                tens: Vec::new(),
            }),
        };
        write.draw(&RunState::default());
        Some(write)
    }

    /// Takes in `event`, and gives whether the card is to be made for it.
    pub(crate) fn see(&mut self, event: &RunEvent) -> bool {
        match &event.kind {
            EventKind::Step { step, .. } => match step.action {
                Action::ReserveFile { bytes, .. } => {
                    self.limits.bytes = bytes;
                    true
                }
                Action::Run(job) => {
                    self.limits = Limits::of(&job).unwrap_or(self.limits);
                    self.since = Some(event.at);
                    self.next = event.at + EVERY;
                    true
                }
                Action::WriteFile { .. } => false,
            },
            EventKind::Second(_) | EventKind::Unseen { .. } => self.is_time(event.at),
            // Whatever has waited is shown at the end.
            EventKind::WriteEnded(_)
            | EventKind::Measured(_)
            | EventKind::CleaningUp
            | EventKind::Ended(_) => true,
            EventKind::Live(_)
            | EventKind::StopAsked(_)
            | EventKind::FileWritten { .. }
            | EventKind::Settling(_)
            | EventKind::SizeSettled(_)
            | EventKind::Stopping
            | EventKind::CleanedUp(_) => false,
        }
    }

    /// Whether the card is made for what came at `at`: once a second, also when some of the seconds are read late. What
    /// comes sooner waits for the next.
    fn is_time(&mut self, at: Duration) -> bool {
        if at + LATE < self.next {
            return false;
        }
        self.next = self.next.max(at.saturating_sub(LATE)) + EVERY;
        true
    }

    /// Makes the card, and what the header says of the same seconds.
    pub(crate) fn draw(&mut self, state: &RunState) {
        let stretches = stretches(&state.seconds, &state.gaps);
        self.written = written(&stretches).filter(|_| !stretches.is_empty());
        let course = state.course();
        let drop = match course {
            Some(Course::Dropped(drop)) => Some(drop),
            Some(Course::TooShort | Course::NoDrop | Course::TooLate) | None => None,
        };
        self.fell_after = drop.map(|drop| drop.written);
        let progress = Progress::Running {
            time: self.limits.time,
            bytes: self.limits.bytes,
            expected: Some(self.expected.bytes_per_second()),
        };
        let seconds = state.course_seconds();
        let is_uneven = course.is_some() && seconds.len() >= JUDGED_FROM && is_uneven(seconds);
        self.curve = Rc::new(WriteCurve {
            caption: words::up_to_the_limit(),
            graph: Graph::over_time(&stretches, drop, progress),
            notes: [is_uneven.then(uneven), self.limited()]
                .into_iter()
                .flatten()
                .collect(),
            tens: Vec::new(),
        });
    }

    pub(crate) fn curve(&self) -> Rc<WriteCurve> {
        Rc::clone(&self.curve)
    }

    pub(crate) const fn limits(&self) -> Limits {
        self.limits
    }

    /// What the drive has written for every program, and after how much its speed fell, as far as both are known.
    pub(crate) const fn written(&self) -> (Option<u64>, Option<u64>) {
        (self.written, self.fell_after)
    }

    /// How long it has written at `now`.
    pub(crate) fn elapsed(&self, now: Duration, state: &RunState) -> Duration {
        let running = || {
            self.since
                .map_or(Duration::ZERO, |since| now.saturating_sub(since))
        };
        state.write_end.map_or_else(running, |end| end.after)
    }

    /// Whether it writes less than was asked for, which only the free space can be the reason of.
    pub(crate) fn is_limited(&self) -> bool {
        self.asked.is_some_and(|asked| self.limits.bytes < asked)
    }

    fn limited(&self) -> Option<Note> {
        self.is_limited().then(|| {
            // The runner has read it, and wrote as much as leaves a tenth of it.
            let free = format::capacity(free_space_for(self.limits.bytes));
            Note::led(
                Glyph::Info,
                Tint::Neutral,
                live::limited_by_space(),
                start::less_space(&self.place, &free, self.limits.bytes),
            )
        })
    }
}

/// That the speed swings.
pub(crate) fn uneven() -> Note {
    let (lead, text) = live::uneven();
    Note::led(Glyph::Varied, Tint::Neutral, lead, text)
}
