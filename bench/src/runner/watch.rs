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
//! sustained write.

use std::time::Duration;

/// How often the live speed is told.
const LIVE: Duration = Duration::from_millis(250);
const SECOND: Duration = Duration::from_secs(1);

/// What a counter had at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Point {
    /// When it was read.
    pub(super) at: Duration,
    /// The bytes it had.
    pub(super) bytes: u64,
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
#[derive(Debug, Default)]
struct Seconds {
    /// Where the last whole second ended.
    since: Option<Point>,
}

/// What a look at the counter tells.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Seen {
    /// Whether it is time to tell the live speed.
    pub(super) is_due: bool,
    /// The speed since the last time it was told, in bytes per second. None if the counter does not
    /// say.
    pub(super) live: Option<u64>,
    /// The bytes of each second that has ended since the last look.
    pub(super) seconds: Vec<u64>,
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

    /// Follows the live speed and counts the seconds.
    pub(super) fn with_seconds(at: Duration, bytes: Option<u64>) -> Self {
        Self {
            seconds: Some(Seconds::default()),
            ..Self::live(at, bytes)
        }
    }

    /// Whether there is something to tell `now`, so that the counter has to be read.
    pub(super) fn is_due(&self, now: Duration) -> bool {
        let second = self.seconds.as_ref().and_then(|seconds| seconds.since);
        now.saturating_sub(self.told) >= LIVE
            || second.is_some_and(|since| now.saturating_sub(since.at) >= SECOND)
    }

    /// Takes the `bytes` that the counter has at `at`, if it can be read.
    pub(super) fn see(&mut self, at: Duration, bytes: Option<u64>) -> Seen {
        let now = bytes.map(|bytes| Point { at, bytes });
        let seconds = match (&mut self.seconds, self.last, now) {
            (Some(seconds), Some(last), Some(now)) => seconds.see(last, now),
            _ => Vec::new(),
        };
        if at.saturating_sub(self.told) < LIVE {
            return Seen {
                seconds,
                ..Seen::default()
            };
        }
        self.told = at;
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
}

impl Seconds {
    fn see(&mut self, last: Point, now: Point) -> Vec<u64> {
        let Some(since) = self.since else {
            // fio takes a moment to start, which is no part of the curve.
            if now.bytes > last.bytes {
                self.since = Some(last);
            }
            return Vec::new();
        };
        let whole = now.at.saturating_sub(since.at).as_secs();
        if whole == 0 {
            return Vec::new();
        }
        // More than one has passed only when this process was held up: they share what was written.
        let written = now.bytes.saturating_sub(since.bytes);
        self.since = Some(Point {
            at: since.at + Duration::from_secs(whole),
            bytes: now.bytes,
        });
        (0..whole)
            .map(|second| written / whole + u64::from(second < written % whole))
            .collect()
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
        let mut watch = Watch::with_seconds(at(0), None);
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
        let no_seconds: [u64; 0] = [];
        let mut watch = Watch::with_seconds(at(0), Some(0));
        assert_eq!(watch.see(at(250), Some(0)).seconds, no_seconds);
        assert_eq!(watch.see(at(500), Some(0)).seconds, no_seconds);
        // The bytes came after 500 ms.
        assert_eq!(watch.see(at(750), Some(25)).seconds, no_seconds);
        assert_eq!(watch.see(at(1490), Some(90)).seconds, no_seconds);
        assert!(watch.is_due(at(1500)));
        assert_eq!(watch.see(at(1510), Some(100)).seconds, [100]);
        // Late by a little: the next second does not move.
        assert!(watch.is_due(at(2500)));
        assert_eq!(watch.see(at(2500), Some(180)).seconds, [80]);
        // Held up for three seconds.
        assert_eq!(watch.see(at(5700), Some(190)).seconds, [4, 3, 3]);
        assert_eq!(watch.see(at(6500), Some(191)).seconds, [1]);
    }
}
