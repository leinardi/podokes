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
// From src/run/reduce.rs of Cautes at f5f54ab, adapted.

//! Keeps the window from being told of a test more than four times a second, however much happens in it:
//! a thread of its own takes every event at once, so that the test never waits for the window, and hands
//! them on in batches, in their order and without a loss.

use std::{
    io,
    sync::mpsc::{self, RecvTimeoutError},
    thread::{self, JoinHandle},
    time::Duration,
};

use bench::{event::RunEvent, time::Clock};

/// How long it is at least from one batch to the next.
pub(crate) const INTERVAL: Duration = Duration::from_millis(250);

/// What waits for the next batch, and when that is due.
#[derive(Debug, Default)]
struct Pacer {
    waiting: Vec<RunEvent>,
    due: Duration,
}

impl Pacer {
    fn take(&mut self, event: RunEvent) {
        self.waiting.push(event);
    }

    /// How long until the next batch; none while nothing waits.
    fn wait(&self, now: Duration) -> Option<Duration> {
        (!self.waiting.is_empty()).then(|| self.due.saturating_sub(now))
    }

    /// The batch, if one is due.
    fn batch(&mut self, now: Duration) -> Option<Vec<RunEvent>> {
        if self.waiting.is_empty() || now < self.due {
            return None;
        }
        self.due = now + INTERVAL;
        Some(std::mem::take(&mut self.waiting))
    }
}

/// The thread, and where it gets the events from.
#[derive(Debug)]
pub(crate) struct Pace {
    events: mpsc::Sender<RunEvent>,
    thread: JoinHandle<()>,
}

impl Pace {
    /// Starts the thread, which gives each batch to `send`.
    ///
    /// # Errors
    ///
    /// The thread cannot be started.
    pub(crate) fn start(
        clock: impl Clock + 'static,
        send: impl Fn(Vec<RunEvent>) + Send + 'static,
    ) -> io::Result<Self> {
        let (events, received) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("run-events".to_owned())
            .spawn(move || follow(&clock, &received, &send))?;
        Ok(Self { events, thread })
    }

    /// Something happened in the test. This never waits.
    pub(crate) fn tell(&self, event: &RunEvent) {
        if self.events.send(event.clone()).is_err() {
            tracing::error!("The window is no longer told of the test: the thread has ended");
        }
    }

    /// Returns once the last batch is sent.
    pub(crate) fn finish(self) {
        drop(self.events);
        if self.thread.join().is_err() {
            tracing::error!("The thread that tells the window of the test panicked");
        }
    }
}

fn follow(clock: &impl Clock, received: &mpsc::Receiver<RunEvent>, send: &impl Fn(Vec<RunEvent>)) {
    let mut pacer = Pacer::default();
    loop {
        let event = match pacer.wait(clock.now()) {
            None => received.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some(wait) => received.recv_timeout(wait),
        };
        match event {
            Ok(event) => pacer.take(event),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if let Some(batch) = pacer.batch(clock.now()) {
            send(batch);
        }
    }
    // The last one keeps the distance too.
    while let Some(wait) = pacer.wait(clock.now()) {
        clock.wait(wait);
        if let Some(batch) = pacer.batch(clock.now()) {
            send(batch);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use bench::{event::EventKind, time::SystemClock};

    use super::*;

    /// The batches, with their times.
    type Batches = Vec<(Duration, Vec<RunEvent>)>;

    fn live(number: u64) -> RunEvent {
        RunEvent {
            at: Duration::from_millis(number),
            kind: EventKind::Live(Some(number)),
        }
    }

    /// Every event comes once and in its order, and no two batches are closer than a quarter of a second.
    #[test]
    fn there_are_four_batches_a_second_at_most() {
        // From one event in a while to a thousand a second.
        for step in [1, 7, 100, 249, 250, 251, 900] {
            let mut pacer = Pacer::default();
            let (mut times, mut told) = (Vec::new(), Vec::new());
            let mut look = |pacer: &mut Pacer, now| {
                if let Some(batch) = pacer.batch(now) {
                    times.push(now);
                    told.extend(batch);
                }
            };
            let events: Vec<RunEvent> = (0..10_000 / step).map(live).collect();
            for (number, event) in events.iter().enumerate() {
                pacer.take(event.clone());
                look(
                    &mut pacer,
                    Duration::from_millis(step * u64::try_from(number).unwrap()),
                );
            }
            // What is left comes when it is due.
            let end = Duration::from_secs(10);
            if let Some(wait) = pacer.wait(end) {
                assert!(wait <= INTERVAL);
                look(&mut pacer, end + wait);
            }
            assert_eq!(told, events, "every {step} ms");
            assert!(
                times.windows(2).all(|pair| pair[1] >= pair[0] + INTERVAL),
                "every {step} ms: {times:?}"
            );
            assert!(times.len() <= 41, "every {step} ms: {}", times.len());
            assert_eq!(pacer.wait(end), None);
        }
    }

    #[test]
    fn the_thread_keeps_the_distance_and_loses_nothing() {
        let clock = SystemClock::new();
        let batches: Arc<Mutex<Batches>> = Arc::default();
        let sent = Arc::clone(&batches);
        let pace = Pace::start(clock, move |batch| {
            sent.lock().unwrap().push((clock.now(), batch));
        })
        .unwrap();
        let events: Vec<RunEvent> = (0..600).map(live).collect();
        for event in &events {
            pace.tell(event);
            clock.wait(Duration::from_millis(1));
        }
        pace.finish();
        let elapsed = clock.now();
        let batches = batches.lock().unwrap();
        let told: Vec<RunEvent> = batches
            .iter()
            .flat_map(|(_, batch)| batch.clone())
            .collect();
        assert_eq!(told, events);
        let most = elapsed.as_millis() / INTERVAL.as_millis() + 1;
        assert!(
            batches.len() > 1 && batches.len() as u128 <= most,
            "{} in {elapsed:?}",
            batches.len()
        );
    }
}
