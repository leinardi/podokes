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

//! The thread that watches what may disturb a test that has not started: what other programs do with the
//! drive and the processor, and what the computer runs on. It looks while the page of a place is shown and
//! no test runs, and tells the main thread what it saw through a channel.

use std::{
    io,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

use bench::{
    analysis::{Load, Power, WATCHED, Warning, warnings},
    time::{Clock, SystemClock},
};
use gtk::{gio, glib, prelude::*};
use machine::{Root, counters, load, power, power::PowerSource};

use crate::places_worker::Machine;

/// How long a command gives the desktop to say that it saves power.
const DESKTOP_ANSWERS: Duration = Duration::from_millis(200);
/// How long a command waits for that in all: a test is not held up by a desktop that hangs.
const DESKTOP_PATIENCE: Duration = Duration::from_secs(1);

/// What is watched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Watched {
    /// The kernel's name of the drive, if there is one.
    pub(crate) drive: Option<String>,
}

/// What was seen between two looks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Observed {
    watched: Watched,
    before: Load,
    after: Load,
    elapsed: Duration,
    source: Option<PowerSource>,
}

impl Observed {
    /// What to warn of, on a computer that saves power or not.
    pub(crate) fn warnings(&self, is_saving: bool) -> Vec<Warning> {
        let power = Power {
            source: self.source,
            is_saving,
        };
        warnings(self.before, self.after, self.elapsed, power)
    }

    /// Whether it was seen of `watched`.
    pub(crate) fn is_of(&self, watched: &Watched) -> bool {
        self.watched == *watched
    }
}

/// Whether the desktop saves power, for a command, which has no main loop; not when it does not say so
/// in time. The window hears it from the monitor itself.
pub(crate) fn is_saving_power() -> bool {
    let (told, is_saving) = mpsc::channel();
    // The portal is asked with a call that blocks. The thread ends with the process if it never answers.
    let asked = thread::Builder::new()
        .name("power-saver".to_owned())
        .spawn(move || {
            let context = glib::MainContext::new();
            let is_saving = context.with_thread_default(|| {
                context.block_on(async {
                    let monitor = gio::PowerProfileMonitor::get_default();
                    // Outside of a sandbox the monitor says no until the desktop has answered, and does
                    // not say when it has.
                    if !monitor.is_power_saver_enabled() {
                        glib::timeout_future(DESKTOP_ANSWERS).await;
                    }
                    monitor.is_power_saver_enabled()
                })
            });
            // Nobody listens any more when the answer comes too late.
            let _ = told.send(is_saving.unwrap_or(false));
        });
    asked.is_ok() && is_saving.recv_timeout(DESKTOP_PATIENCE).unwrap_or(false)
}

/// Tells the thread what to watch. The thread ends when the last one is dropped.
#[derive(Debug)]
pub(crate) struct ConditionsWorker {
    asks: mpsc::Sender<Option<Watched>>,
}

impl ConditionsWorker {
    /// Starts the thread for this computer.
    ///
    /// # Errors
    ///
    /// Those of [`ConditionsWorker::start`].
    pub(crate) fn live() -> io::Result<(Self, async_channel::Receiver<Observed>)> {
        let root = Root::live("/");
        Self::start(Box::new(move || root.clone()), WATCHED)
    }

    /// Starts the thread for the computer that `machine` gives at each look, with two looks `interval` apart.
    ///
    /// # Errors
    ///
    /// The thread cannot be started.
    pub(crate) fn start(
        machine: Machine,
        interval: Duration,
    ) -> io::Result<(Self, async_channel::Receiver<Observed>)> {
        let (asks, asked) = mpsc::channel();
        let (seen, receiver) = async_channel::unbounded();
        thread::Builder::new()
            .name("conditions".to_owned())
            .spawn(move || watch(&machine, &asked, &seen, interval))?;
        Ok((Self { asks }, receiver))
    }

    /// Watches `watched` from now on, or nothing.
    pub(crate) fn watch(&self, watched: Option<Watched>) {
        if self.asks.send(watched).is_err() {
            tracing::error!("The thread that watches the computer has ended");
        }
    }
}

fn watch(
    machine: &Machine,
    asked: &mpsc::Receiver<Option<Watched>>,
    seen: &async_channel::Sender<Observed>,
    interval: Duration,
) {
    let clock = SystemClock::new();
    let mut next = asked.recv();
    while let Ok(ask) = next {
        next = match ask {
            None => asked.recv(),
            Some(watched) => match follow(machine, asked, seen, interval, &clock, &watched) {
                Next::Asked(ask) => Ok(ask),
                Next::Nobody => return,
            },
        };
    }
}

/// What ends the watching of one drive.
enum Next {
    /// Something else, or nothing, is to be watched.
    Asked(Option<Watched>),
    /// Nobody listens any more.
    Nobody,
}

/// Looks at `watched` until something else is asked for.
fn follow(
    machine: &Machine,
    asked: &mpsc::Receiver<Option<Watched>>,
    seen: &async_channel::Sender<Observed>,
    interval: Duration,
    clock: &SystemClock,
    watched: &Watched,
) -> Next {
    let look = |root: &Root| Load {
        drive: watched
            .drive
            .as_deref()
            .and_then(|name| counters::read(root, name).value().copied()),
        processor: load::read(root).value().copied(),
    };
    let (mut before, mut since) = (look(&machine()), clock.now());
    loop {
        match asked.recv_timeout(interval) {
            Ok(ask) => return Next::Asked(ask),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Next::Nobody,
        }
        let root = machine();
        let (after, now) = (look(&root), clock.now());
        let observed = Observed {
            watched: watched.clone(),
            before,
            after,
            elapsed: now.saturating_sub(since),
            source: power::read(&root).value().copied(),
        };
        (before, since) = (after, now);
        if seen.send_blocking(observed).is_err() {
            return Next::Nobody;
        }
    }
}

#[cfg(test)]
mod tests;
