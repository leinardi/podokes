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

//! What the counters of the drive say while a step runs: the live speed, and the seconds of a
//! sustained write with the gaps between them.

use std::{mem, time::Duration};

use crate::event::EventKind;

/// How often the live speed is told.
const LIVE: Duration = Duration::from_millis(250);
const SECOND: Duration = Duration::from_secs(1);
/// How late the end of a second may be read. Later, what was counted is not that of the second.
const LATE: Duration = Duration::from_millis(250);

/// What a counter had at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Point {
    /// When it was read.
    at: Duration,
    /// The bytes it had.
    bytes: u64,
}

/// Follows one counter during a step, or the time alone where there is none.
#[derive(Debug)]
pub(super) struct Watch {
    /// When the live speed was told the last time.
    told: Duration,
    /// What the counter had then, or the last time it could be read.
    last: Option<Point>,
    seconds: Option<Seconds>,
}

/// The whole seconds of a write, from when its first bytes reached the drive.
#[derive(Debug)]
struct Seconds {
    /// The last reading: at first, the one just before the job.
    last: Point,
    /// Where the last whole second or gap ended, or just before the first bytes. Until then the job
    /// has no seconds: fio takes a moment to start, which is no part of the curve.
    since: Option<Point>,
    /// Where the job starts.
    start: Point,
    /// The gap that is open, or that ended with no whole second since: another one goes on from it.
    gap: Option<Gap>,
}

/// A time in which the counter could not be followed.
#[derive(Debug)]
struct Gap {
    /// What the counter had where it starts; `None` once it went back.
    from: Option<u64>,
    /// Until when it was told.
    told: Duration,
    /// Whether it goes on.
    is_open: bool,
}

/// What a look at the counter tells.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Seen {
    /// Whether it is time to tell the live speed.
    pub(super) is_due: bool,
    /// The speed since the last time it was told, in bytes per second. None if the counter does not
    /// say.
    pub(super) live: Option<u64>,
    /// The second that has ended since the last look, or what is to be told of a gap.
    pub(super) seconds: Vec<EventKind>,
}

impl Watch {
    /// Follows the live speed from `at` on, when the counter has `bytes`, if there is one.
    pub(super) fn live(at: Duration, bytes: Option<u64>) -> Self {
        Self {
            told: at,
            last: bytes.map(|bytes| Point { at, bytes }),
            seconds: None,
        }
    }

    /// Follows the live speed and counts the seconds of a job that starts `at`, when the counter has
    /// `bytes`.
    pub(super) fn with_seconds(at: Duration, bytes: u64) -> Self {
        let start = Point { at, bytes };
        Self {
            seconds: Some(Seconds {
                last: start,
                since: None,
                start,
                gap: None,
            }),
            ..Self::live(at, Some(bytes))
        }
    }

    /// Whether there is something to tell `now`, so that the counter has to be read.
    pub(super) fn is_due(&self, now: Duration) -> bool {
        let second = self.seconds.as_ref().and_then(Seconds::told);
        now.saturating_sub(self.told) >= LIVE
            || second.is_some_and(|told| now.saturating_sub(told) >= SECOND)
    }

    /// Takes the `bytes` that the counter has at `at`, if it can be read.
    pub(super) fn see(&mut self, at: Duration, bytes: Option<u64>) -> Seen {
        let seconds = self
            .seconds
            .as_mut()
            .map_or_default(|seconds| seconds.see(at, bytes));
        if at.saturating_sub(self.told) < LIVE {
            return Seen {
                seconds,
                ..Seen::default()
            };
        }
        self.told = at;
        let now = bytes.map(|bytes| Point { at, bytes });
        let live = self.last.zip(now).and_then(|(last, now)| {
            let moved = now.bytes.checked_sub(last.bytes)?;
            per_second(moved, now.at.saturating_sub(last.at))
        });
        self.last = now.or(self.last);
        Seen {
            is_due: true,
            live,
            seconds,
        }
    }

    /// What there is to tell of a gap that is open at `at`, so that it is known to have begun before
    /// what comes next.
    pub(super) fn tell_gap(&mut self, at: Duration) -> Option<EventKind> {
        self.seconds.as_mut()?.tell_gap(at)
    }

    /// Takes the last reading of a job that ended `at`: what there is to tell of its seconds.
    pub(super) fn end(&mut self, at: Duration, bytes: Option<u64>) -> Vec<EventKind> {
        let mut told = self.see(at, bytes).seconds;
        told.extend(self.tell_gap(at));
        told
    }
}

impl Seconds {
    /// Until when the time was told, once there is something to tell.
    fn told(&self) -> Option<Duration> {
        let open = self.gap.as_ref().filter(|gap| gap.is_open);
        open.map(|gap| gap.told)
            .or_else(|| self.since.map(|since| since.at))
    }

    fn see(&mut self, at: Duration, bytes: Option<u64>) -> Vec<EventKind> {
        let Some(bytes) = bytes else {
            return self.miss(at);
        };
        let now = Point { at, bytes };
        let last = mem::replace(&mut self.last, now);
        if bytes < last.bytes {
            self.open().from = None;
        }
        if self.gap.as_ref().is_some_and(|gap| gap.is_open) {
            return vec![self.close(now)];
        }
        if self.since.is_none() && bytes > last.bytes {
            self.since = Some(last);
        }
        let Some(since) = self.since else {
            return Vec::new();
        };
        let time = at.saturating_sub(since.at);
        if time < SECOND {
            return Vec::new();
        }
        if time > SECOND + LATE {
            self.open();
            return vec![self.close(now)];
        }
        self.gap = None;
        // What was read late belongs to the next second, which does not move.
        self.since = Some(Point {
            at: since.at + SECOND,
            bytes,
        });
        vec![EventKind::Second(bytes.saturating_sub(since.bytes))]
    }

    /// The counter could not be read at `at`: gives each second for which that goes on.
    fn miss(&mut self, at: Duration) -> Vec<EventKind> {
        let gap = self.open();
        let mut seconds = Vec::new();
        while at.saturating_sub(gap.told) >= SECOND {
            gap.told += SECOND;
            seconds.push(EventKind::Unseen {
                time: SECOND,
                bytes: None,
            });
        }
        seconds
    }

    /// The gap that is open, from the end of the last second on.
    fn open(&mut self) -> &mut Gap {
        let from = self.since.unwrap_or(self.start);
        let gap = self.gap.get_or_insert(Gap {
            from: Some(from.bytes),
            told: from.at,
            is_open: true,
        });
        gap.is_open = true;
        gap
    }

    /// Ends the gap with the reading `now`, from which the seconds start anew.
    fn close(&mut self, now: Point) -> EventKind {
        self.since = Some(now);
        let gap = self.open();
        gap.is_open = false;
        EventKind::Unseen {
            time: now.at.saturating_sub(mem::replace(&mut gap.told, now.at)),
            bytes: gap.from.and_then(|from| now.bytes.checked_sub(from)),
        }
    }

    fn tell_gap(&mut self, at: Duration) -> Option<EventKind> {
        let gap = self.gap.as_mut().filter(|gap| gap.is_open)?;
        let time = at.saturating_sub(mem::replace(&mut gap.told, at));
        (!time.is_zero()).then_some(EventKind::Unseen { time, bytes: None })
    }
}

fn per_second(bytes: u64, time: Duration) -> Option<u64> {
    let speed = (u128::from(bytes) * 1000).checked_div(time.as_millis())?;
    u64::try_from(speed).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    const fn unseen(milliseconds: u64, bytes: Option<u64>) -> EventKind {
        EventKind::Unseen {
            time: at(milliseconds),
            bytes,
        }
    }

    /// A write that has been followed for a second, with the first bytes right away.
    fn followed() -> Watch {
        let mut watch = Watch::with_seconds(at(0), 0);
        assert_eq!(watch.see(at(250), Some(25)).seconds, []);
        assert_eq!(
            watch.see(at(1000), Some(100)).seconds,
            [EventKind::Second(100)]
        );
        watch
    }

    #[test]
    fn the_live_speed_is_told_four_times_a_second() {
        let mut watch = Watch::live(at(0), Some(1000));
        assert!(!watch.is_due(at(249)));
        assert_eq!(watch.see(at(100), Some(1050)), Seen::default());
        assert!(watch.is_due(at(250)));
        assert_eq!(watch.see(at(250), Some(1100)).live, Some(400));
        assert!(!watch.is_due(at(499)));
        // A counter that went back says nothing, and the next one is from there.
        let back = watch.see(at(500), Some(0));
        assert_eq!((back.is_due, back.live), (true, None));
        assert_eq!(watch.see(at(1000), Some(100)).live, Some(200));
    }

    #[test]
    fn it_is_time_four_times_a_second_without_a_counter() {
        let mut watch = Watch::live(at(0), None);
        assert!(!watch.is_due(at(249)));
        assert_eq!(watch.see(at(249), None), Seen::default());
        for look in 1..=8 {
            assert!(watch.is_due(at(look * 250)));
            let seen = Seen {
                is_due: true,
                ..Seen::default()
            };
            assert_eq!(watch.see(at(look * 250), None), seen);
            assert!(!watch.is_due(at(look * 250 + 249)));
        }
        // One that could not be read for a while tells the mean of the time between.
        let mut watch = Watch::live(at(0), Some(0));
        assert_eq!(watch.see(at(250), None).live, None);
        assert_eq!(watch.see(at(500), Some(50)).live, Some(100));
    }

    #[test]
    fn the_seconds_start_with_the_first_bytes_and_lose_none() {
        let mut watch = Watch::with_seconds(at(0), 0);
        assert_eq!(watch.see(at(250), Some(0)).seconds, []);
        assert_eq!(watch.see(at(500), Some(0)).seconds, []);
        // The bytes came after 500 ms.
        assert_eq!(watch.see(at(750), Some(25)).seconds, []);
        assert_eq!(watch.see(at(1490), Some(90)).seconds, []);
        assert!(watch.is_due(at(1500)));
        assert_eq!(
            watch.see(at(1510), Some(100)).seconds,
            [EventKind::Second(100)]
        );
        // Late by a little: the next second does not move.
        assert!(watch.is_due(at(2500)));
        assert_eq!(
            watch.see(at(2500), Some(180)).seconds,
            [EventKind::Second(80)]
        );
    }

    #[test]
    fn a_second_that_is_read_too_late_is_a_gap() {
        let mut watch = followed();
        assert_eq!(
            watch.see(at(2200), Some(220)).seconds,
            [EventKind::Second(120)]
        );
        // The next one ends at 3 s.
        assert_eq!(
            watch.see(at(3250), Some(300)).seconds,
            [EventKind::Second(80)]
        );
        assert_eq!(
            watch.see(at(4251), Some(400)).seconds,
            [unseen(1251, Some(100))]
        );
        // The seconds start anew from there.
        assert_eq!(watch.see(at(5250), Some(490)).seconds, []);
        assert_eq!(
            watch.see(at(5251), Some(500)).seconds,
            [EventKind::Second(100)]
        );
        // Held up for three seconds: one gap, and nothing is shared out.
        assert_eq!(
            watch.see(at(8300), Some(800)).seconds,
            [unseen(3049, Some(300))]
        );
    }

    #[test]
    fn a_gap_is_told_while_it_goes_on() {
        let mut watch = followed();
        assert_eq!(watch.see(at(1250), Some(125)).seconds, []);
        assert_eq!(watch.see(at(1500), None).seconds, []);
        assert_eq!(watch.see(at(1750), None).seconds, []);
        assert!(watch.is_due(at(2000)));
        assert_eq!(watch.see(at(2000), None).seconds, [unseen(1000, None)]);
        assert!(!watch.is_due(at(2249)));
        assert_eq!(watch.see(at(3010), None).seconds, [unseen(1000, None)]);
        // All that was counted since the last whole second.
        assert_eq!(
            watch.see(at(3260), Some(326)).seconds,
            [unseen(260, Some(226))]
        );
        // Another one with no second between goes on from it.
        assert_eq!(watch.see(at(3500), None).seconds, []);
        assert_eq!(
            watch.see(at(3760), Some(376)).seconds,
            [unseen(500, Some(276))]
        );
        assert_eq!(
            watch.see(at(4760), Some(476)).seconds,
            [EventKind::Second(100)]
        );
        // After a second it is a new one.
        assert_eq!(watch.see(at(5000), None).seconds, []);
        assert_eq!(
            watch.see(at(5260), Some(526)).seconds,
            [unseen(500, Some(50))]
        );
    }

    #[test]
    fn a_counter_that_went_back_leaves_a_gap_of_unknown_bytes() {
        let mut watch = followed();
        assert_eq!(watch.see(at(1250), Some(10)).seconds, [unseen(250, None)]);
        // Still the same gap, so its bytes stay unknown.
        assert_eq!(watch.see(at(1500), None).seconds, []);
        assert_eq!(watch.see(at(1750), Some(60)).seconds, [unseen(500, None)]);
        assert_eq!(
            watch.see(at(2750), Some(160)).seconds,
            [EventKind::Second(100)]
        );
    }

    #[test]
    fn a_gap_before_the_first_bytes_counts_from_the_start_of_the_job() {
        let mut watch = Watch::with_seconds(at(0), 40);
        assert_eq!(watch.see(at(250), Some(40)).seconds, []);
        assert_eq!(watch.see(at(500), None).seconds, []);
        assert_eq!(watch.see(at(1000), None).seconds, [unseen(1000, None)]);
        assert_eq!(
            watch.see(at(1250), Some(90)).seconds,
            [unseen(250, Some(50))]
        );
    }

    #[test]
    fn a_gap_is_told_before_what_comes_next_and_at_the_end() {
        let mut watch = followed();
        assert_eq!(watch.tell_gap(at(1100)), None);
        assert_eq!(watch.see(at(1250), None).seconds, []);
        assert_eq!(watch.tell_gap(at(1250)), Some(unseen(250, None)));
        assert_eq!(watch.tell_gap(at(1250)), None);
        // The counters never came back.
        assert_eq!(
            watch.end(at(2400), None),
            [unseen(1000, None), unseen(150, None)]
        );
        // They did for the last reading.
        let mut watch = followed();
        assert_eq!(watch.see(at(1250), None).seconds, []);
        assert_eq!(watch.end(at(1400), Some(140)), [unseen(400, Some(40))]);
        // Without a gap, a second that is over is told and a part of one is not.
        let mut watch = followed();
        assert_eq!(watch.end(at(2010), Some(200)), [EventKind::Second(100)]);
        assert_eq!(watch.end(at(2500), Some(250)), []);
    }
}
