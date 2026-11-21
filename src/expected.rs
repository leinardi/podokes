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

//! How long a test takes, by what is known of the speed of a place before it: from the newest finished test on
//! the drive, from its connection, or from nothing.

use std::time::Duration;

use bench::{estimate::Speeds, schedule::Schedule, speed::Speed, test::GIB};
use machine::links::Link;

use crate::{
    history::{PastRun, speeds},
    place_entry::PlaceEntry,
};

/// The fastest and the slowest drive that a test is estimated for when the connection does not say what
/// it carries (*provisional*): the slowest one writes the largest automatic file in the time it may take.
const FAST: u64 = 7_000_000_000;
const SLOW: u64 = GIB.div_ceil(15);

/// What is known of the speed of a place.
#[derive(Clone, Debug)]
pub(crate) enum Expected {
    /// How fast a test file was written, and everything.
    Measured(Speed, Speeds),
    /// The fastest and the slowest it may be.
    Between {
        fast: Speed,
        slow: Speed,
        /// Whether the connection gives the fastest.
        is_from_connection: bool,
    },
}

impl Expected {
    /// What `past`, the tests that count for `entry`, and its connection say for `schedule`.
    pub(crate) fn of(entry: &PlaceEntry, past: &[&PastRun], schedule: &Schedule) -> Option<Self> {
        if let Some((writing, speeds)) = speeds(past, schedule.test()) {
            return Some(Self::Measured(*writing, speeds.clone()));
        }
        let link = entry.storage.drive().and_then(|drive| drive.link.value());
        let link = link.and_then(carried);
        let fast = link.or(Speed::new(FAST))?;
        Some(Self::Between {
            fast,
            slow: fast.min(Speed::new(SLOW)?),
            is_from_connection: link.is_some(),
        })
    }

    /// The shortest and the longest that `schedule` may take.
    pub(crate) fn length(&self, schedule: &Schedule) -> (Duration, Duration) {
        match self {
            Self::Measured(writing, speeds) => {
                let estimate = schedule.clone().settle(*writing).estimate(speeds);
                (estimate.shortest, estimate.longest)
            }
            Self::Between { fast, slow, .. } => {
                let at =
                    |speed: Speed| schedule.clone().settle(speed).estimate(&Speeds::new(speed));
                (at(*fast).shortest, at(*slow).longest)
            }
        }
    }

    /// How fast the drive may be at most: as fast as it was seen, or as its connection.
    pub(crate) fn fastest(&self) -> Speed {
        match self {
            Self::Measured(_, speeds) => speeds.fastest(),
            Self::Between { fast, .. } => *fast,
        }
    }

    /// The speeds to begin with: those that were measured, or the slowest there may be.
    pub(crate) fn speeds(&self) -> Speeds {
        match self {
            Self::Measured(_, speeds) => speeds.clone(),
            Self::Between { slow, .. } => Speeds::new(*slow),
        }
    }
}

/// The most that `link` carries.
fn carried(link: &Link) -> Option<Speed> {
    Speed::new(u64::from(link.megabytes()?) * 1_000_000)
}

/// How fast a drive may be at most that is connected by `link`, in bytes per second.
pub(crate) fn fastest_by(link: Option<&Link>) -> u64 {
    link.and_then(carried).map_or(FAST, Speed::bytes_per_second)
}

/// The middle of both.
pub(crate) fn middle((shortest, longest): (Duration, Duration)) -> Duration {
    (shortest + longest) / 2
}
