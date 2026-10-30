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

//! A speed, and the time an amount takes at it.

use std::{num::NonZeroU64, time::Duration};

/// A speed in bytes per second, never zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Speed(NonZeroU64);

impl Speed {
    /// `bytes_per_second`, unless it is zero.
    #[must_use]
    pub fn new(bytes_per_second: u64) -> Option<Self> {
        NonZeroU64::new(bytes_per_second).map(Self)
    }

    /// The speed that moves `bytes` in `time`; `None` when nothing was moved, in no time, or less
    /// than a byte per second.
    #[must_use]
    pub fn of(bytes: u64, time: Duration) -> Option<Self> {
        let per_second = (u128::from(bytes) * 1_000_000_000).checked_div(time.as_nanos())?;
        Self::new(u64::try_from(per_second).unwrap_or(u64::MAX))
    }

    /// The bytes per second.
    #[must_use]
    pub const fn bytes_per_second(self) -> u64 {
        self.0.get()
    }

    /// How much is moved in `time`.
    #[must_use]
    pub fn bytes_in(self, time: Duration) -> u64 {
        let bytes = u128::from(self.0.get()).saturating_mul(time.as_nanos()) / 1_000_000_000;
        u64::try_from(bytes).unwrap_or(u64::MAX)
    }

    /// How long `bytes` take.
    #[must_use]
    pub fn time_for(self, bytes: u64) -> Duration {
        let nanos = (u128::from(bytes) * 1_000_000_000).div_ceil(u128::from(self.0.get()));
        Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speed_is_an_amount_over_a_time() {
        let speed = Speed::of(300, Duration::from_secs(2)).expect("a speed");
        assert_eq!(speed.bytes_per_second(), 150);
        assert_eq!(speed.time_for(300), Duration::from_secs(2));
        assert_eq!(speed.bytes_in(Duration::from_secs(2)), 300);
    }

    #[test]
    fn there_is_no_speed_without_an_amount_or_a_time() {
        assert_eq!(Speed::new(0), None);
        assert_eq!(Speed::of(0, Duration::from_secs(1)), None);
        assert_eq!(Speed::of(1, Duration::ZERO), None);
    }

    #[test]
    fn the_extremes_do_not_overflow() {
        let slowest = Speed::new(1).expect("not zero");
        assert_eq!(slowest.time_for(u64::MAX), Duration::from_nanos(u64::MAX));
        let fastest = Speed::of(u64::MAX, Duration::from_nanos(1)).expect("a speed");
        assert_eq!(fastest.bytes_per_second(), u64::MAX);
        assert_eq!(fastest.bytes_in(Duration::MAX), u64::MAX);
    }
}
