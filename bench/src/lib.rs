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

//! How Podokes measures: tests and their schedules, the test file, the fio jobs and the runner that
//! owns them, the verification against the drive's counters, the analysis, and the run records.
//!
//! A complete test runs from here without a window: the crate depends on neither GLib nor GTK
//! (docs/architecture.md, "The `bench` crate").

pub mod analysis;
mod crash;
pub mod estimate;
pub mod event;
pub mod file;
pub mod files;
pub mod fio;
pub mod guard;
pub mod limit;
pub mod lock;
pub mod record;
pub mod runner;
pub mod schedule;
mod share;
pub mod speed;
pub mod state;
pub mod terminal;
pub mod test;
#[cfg(feature = "test-util")]
pub mod test_util;
pub mod time;
pub mod verify;
