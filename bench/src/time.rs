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
// From machine/src/time.rs of Cautes at f5f54ab, reduced to what is used.

//! The clock a run is measured with. Reading the time directly is banned in the workspace
//! (`clippy.toml`): [`SystemClock`] is the one place of this crate that does.

use std::time::{Duration, Instant};

/// A monotonic clock.
pub trait Clock: Send + Sync {
    /// The time since the clock's origin.
    fn now(&self) -> Duration;
}

/// The system's monotonic clock, from the moment it is created.
#[derive(Clone, Copy, Debug)]
pub struct SystemClock {
    origin: Instant,
}

impl SystemClock {
    /// A clock whose origin is now.
    #[must_use]
    pub fn new() -> Self {
        Self {
            origin: Self::instant(),
        }
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the one place that reads the system's clock: everything else is given a Clock"
    )]
    fn instant() -> Instant {
        Instant::now()
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        Self::instant().saturating_duration_since(self.origin)
    }
}
