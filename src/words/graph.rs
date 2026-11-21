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

//! What a graph says (ui.md, "The Graph component").

use bench::schedule::BLOCK_SIZE_ROUNDS;
use gettextrs::gettext;

use super::format;
use crate::i18n::{gettext_f, ngettext_f};

/// The whole graph of block sizes, for who does not see it.
pub(crate) fn block_sizes_summary() -> String {
    gettext(
        "Reading and writing speed for 13 block sizes from 4 KiB to 16 MiB. The values are in the table below.",
    )
}

pub(crate) fn with_unit(bytes_per_second: u64) -> String {
    let speed = format::speed(bytes_per_second);
    gettext_f("{speed} MB/s", &[("speed", &speed)])
}

pub(crate) fn block_size() -> String {
    gettext("Block size")
}

/// The ring around the smallest size that reaches full speed.
pub(crate) fn full_speed_reached() -> String {
    gettext("Full speed reached")
}

/// What the line and the band around it are.
pub(crate) fn median_and_range() -> String {
    ngettext_f(
        "Median of {count} repeat; the band is their range",
        "Median of {count} repeats; the band is their range",
        u64::from(BLOCK_SIZE_ROUNDS),
        &[("count", &BLOCK_SIZE_ROUNDS.to_string())],
    )
}

/// The band around a line.
pub(crate) fn range_of_repeats() -> String {
    ngettext_f(
        "Range of {count} repeat",
        "Range of {count} repeats",
        u64::from(BLOCK_SIZE_ROUNDS),
        &[("count", &BLOCK_SIZE_ROUNDS.to_string())],
    )
}
