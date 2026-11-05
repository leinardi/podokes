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

/// Follows one counter during a step.
#[derive(Debug)]
pub(super) struct Watch {
    last: Point,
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
    /// The speed since the last time it was told, in bytes per second.
    pub(super) live: Option<u64>,
    /// The bytes of each second that has ended since the last look.
    pub(super) seconds: Vec<u64>,
}

impl Watch {
    /// Follows the live speed.
    pub(super) const fn live(first: Point) -> Self {
        Self {
            last: first,
            seconds: None,
        }
    }

    /// Follows the live speed and counts the seconds.
    pub(super) fn with_seconds(first: Point) -> Self {
        Self {
            last: first,
            seconds: Some(Seconds::default()),
        }
    }

    /// Whether there is something to tell `now`, so that the counter has to be read.
    pub(super) fn is_due(&self, now: Duration) -> bool {
        let second = self.seconds.as_ref().and_then(|seconds| seconds.since);
        now.saturating_sub(self.last.at) >= LIVE
            || second.is_some_and(|since| now.saturating_sub(since.at) >= SECOND)
    }

    /// Takes what the counter has now.
    pub(super) fn see(&mut self, now: Point) -> Seen {
        let seconds = self
            .seconds
            .as_mut()
            .map_or_else(Vec::new, |seconds| seconds.see(self.last, now));
        let elapsed = now.at.saturating_sub(self.last.at);
        if elapsed < LIVE {
            return Seen {
                live: None,
                seconds,
            };
        }
        let moved = now.bytes.checked_sub(self.last.bytes);
        self.last = now;
        Seen {
            live: moved.and_then(|bytes| per_second(bytes, elapsed)),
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

    const fn point(milliseconds: u64, bytes: u64) -> Point {
        Point {
            at: Duration::from_millis(milliseconds),
            bytes,
        }
    }

    #[test]
    fn the_live_speed_is_told_four_times_a_second() {
        let mut watch = Watch::live(point(0, 1000));
        assert!(!watch.is_due(Duration::from_millis(249)));
        assert_eq!(watch.see(point(100, 1050)), Seen::default());
        assert!(watch.is_due(Duration::from_millis(250)));
        assert_eq!(watch.see(point(250, 1100)).live, Some(400));
        assert!(!watch.is_due(Duration::from_millis(499)));
        // A counter that went back says nothing, and the next one is from there.
        assert_eq!(watch.see(point(500, 0)).live, None);
        assert_eq!(watch.see(point(1000, 100)).live, Some(200));
    }

    #[test]
    fn the_seconds_start_with_the_first_bytes_and_lose_none() {
        let no_seconds: [u64; 0] = [];
        let mut watch = Watch::with_seconds(point(0, 0));
        assert_eq!(watch.see(point(250, 0)).seconds, no_seconds);
        assert_eq!(watch.see(point(500, 0)).seconds, no_seconds);
        // The bytes came after 500 ms.
        assert_eq!(watch.see(point(750, 25)).seconds, no_seconds);
        assert_eq!(watch.see(point(1490, 90)).seconds, no_seconds);
        assert!(watch.is_due(Duration::from_millis(1500)));
        assert_eq!(watch.see(point(1510, 100)).seconds, [100]);
        // Late by a little: the next second does not move.
        assert!(watch.is_due(Duration::from_millis(2500)));
        assert_eq!(watch.see(point(2500, 180)).seconds, [80]);
        // Held up for three seconds.
        assert_eq!(watch.see(point(5700, 190)).seconds, [4, 3, 3]);
        assert_eq!(watch.see(point(6500, 191)).seconds, [1]);
    }
}
