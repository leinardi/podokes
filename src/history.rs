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

//! The records of the tests, read for the window. Every function here reads files, so it is called off the
//! main thread.

use bench::record::{self, Status};

use crate::paths::Paths;

/// How many tests have ended: those that were stopped, that failed or that died count too.
pub(crate) fn count(paths: &Paths) -> usize {
    match record::list(&paths.runs()) {
        Ok(entries) => entries
            .iter()
            .filter(|entry| {
                entry
                    .loaded
                    .as_ref()
                    .is_ok_and(|loaded| loaded.status != Status::Live)
            })
            .count(),
        Err(error) => {
            tracing::warn!("The history cannot be read: {error}");
            0
        }
    }
}
