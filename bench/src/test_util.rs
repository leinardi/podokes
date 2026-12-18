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

//! What the tests of other crates need of this one: something that happens in the middle of a reading.

use crate::crash::{
    Point,
    happening::{happening_at, happens_next},
};

/// What `work` gives when `happens` comes in between right after it has read records for the time number `reading`,
/// from 1, and before it is decided whether they are given.
///
/// # Panics
///
/// `work` reads less often.
pub fn in_reading<T>(
    reading: usize,
    happens: impl FnOnce() + 'static,
    work: impl FnOnce() -> T,
) -> T {
    let later = reading.saturating_sub(1);
    happening_at(Point::RecordRead, move || after(later, happens), work)
}

/// Does what `happens` after so many more `readings`.
fn after(readings: usize, happens: impl FnOnce() + 'static) {
    if readings == 0 {
        happens();
    } else {
        let happens: Box<dyn FnOnce()> = Box::new(happens);
        happens_next(Point::RecordRead, move || after(readings - 1, happens));
    }
}
