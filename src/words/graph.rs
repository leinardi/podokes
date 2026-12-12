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

use bench::{schedule::BLOCK_SIZE_ROUNDS, state::Direction};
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

/// The caption of the speed over time while the test runs.
pub(crate) fn up_to_the_limit() -> String {
    gettext("The dashed box is what is left up to the limit")
}

/// The speed over time, for who does not see it: the first sentence, and those that can follow.
pub(crate) fn over_time_summary(time: &str) -> String {
    gettext_f(
        "Speed over time of the sustained write, {time}.",
        &[("time", time)],
    )
}

pub(crate) fn the_drive_wrote_amount(amount: &str) -> String {
    gettext_f("The drive wrote {amount}.", &[("amount", amount)])
}

pub(crate) fn the_speed_fell_after(amount: &str) -> String {
    gettext_f(
        "The speed fell after about {amount}.",
        &[("amount", amount)],
    )
}

pub(crate) fn seconds_are_listed() -> String {
    gettext("The speed every 10 seconds is listed below the graph.")
}

pub(crate) fn time() -> String {
    gettext("Time")
}

/// The end of the time that a write may take.
pub(crate) fn limit() -> String {
    gettext("Limit")
}

pub(crate) fn speed() -> String {
    gettext("Speed")
}

/// The name of an amount: the count of the drive, for every program.
pub(crate) fn the_drive_wrote() -> String {
    gettext("The drive wrote")
}

/// The label at a drop.
pub(crate) fn fell_after(amount: &str) -> String {
    gettext_f("Fell after about {amount}", &[("amount", amount)])
}

/// The level before a drop, where it does not stand on the left of it.
pub(crate) fn before(speed: &str) -> String {
    gettext_f("Before: {speed}", &[("speed", speed)])
}

pub(crate) fn and_a_half_minutes(minutes: u64) -> String {
    // Translators: a time on the axis of a graph, such as "1½ min".
    gettext_f("{minutes}½ min", &[("minutes", &minutes.to_string())])
}

/// The curves of `count` runs over each other, for who does not see them.
pub(crate) fn overlaid_block_sizes(count: usize, direction: Direction) -> String {
    let number = u64::try_from(count).unwrap_or(u64::MAX);
    let named = [("count", count.to_string())];
    let named = named
        .each_ref()
        .map(|(name, count)| (*name, count.as_str()));
    match direction {
        Direction::Reading => ngettext_f(
            "Block-size curve of {count} run, reading.",
            "Block-size curves of {count} runs, reading.",
            number,
            &named,
        ),
        Direction::Writing => ngettext_f(
            "Block-size curve of {count} run, writing.",
            "Block-size curves of {count} runs, writing.",
            number,
            &named,
        ),
    }
}

pub(crate) fn overlaid_writes(count: usize) -> String {
    ngettext_f(
        "Speed against what the drive wrote, for {count} sustained write.",
        "Speed against what the drive wrote, for {count} sustained writes.",
        u64::try_from(count).unwrap_or(u64::MAX),
        &[("count", &count.to_string())],
    )
}

/// The axis of an amount: the count of the drive, for every program.
pub(crate) fn the_drive_wrote_in(is_in_gb: bool) -> String {
    if is_in_gb {
        gettext("The drive wrote, GB")
    } else {
        gettext("The drive wrote, MB")
    }
}
