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

//! The words before a test that is started from "More Tests" (ui.md, "Where the two tests start" and "Start
//! dialogs").

use std::time::Duration;

use gettextrs::gettext;

use super::{
    format::{amount, capacity_at_least, duration},
    place::{Length, length},
};
use crate::{i18n::gettext_f, write_limit::WriteLimit};

/// What the row "Block Sizes" says: with how long the test takes and what it writes at most, once that is known.
pub(crate) fn block_sizes_row(estimate: Option<(Length, u64)>) -> String {
    match estimate {
        Some((time, bytes)) => gettext_f(
            "At which block size the drive reaches its full speed. {time}, writes up to {amount}.",
            &[("time", &length(time)), ("amount", &amount(bytes))],
        ),
        None => gettext("At which block size the drive reaches its full speed."),
    }
}

/// What the test of block sizes answers.
pub(crate) fn block_sizes_text() -> String {
    gettext(
        "Measures reading and writing at 13 block sizes, from 4 KiB to 16 MiB, three times each, and shows from which size the speed stops growing. Useful for choosing settings in programs that let you pick a block size.",
    )
}

pub(crate) fn start_block_sizes() -> String {
    gettext("Start Block Sizes")
}

/// What the row "Sustained Write" says, with its usual limits.
pub(crate) fn sustained_row(limit: WriteLimit) -> String {
    gettext_f(
        "Whether the drive slows down when a lot is written, and when. Writes for {minutes} min, up to {amount}.",
        &[
            ("minutes", &limit.minutes.to_string()),
            ("amount", &most(limit.bytes)),
        ],
    )
}

/// What a sustained write answers.
pub(crate) fn sustained_text() -> String {
    gettext(
        "Writes one long stream and shows the speed over time. Many drives write fast into a cache and slow down when it is full; the answer says when, and by how much.",
    )
}

pub(crate) fn start_sustained(limit: WriteLimit) -> String {
    gettext_f(
        "Write for {minutes} min, up to {amount}",
        &[
            ("minutes", &limit.minutes.to_string()),
            ("amount", &most(limit.bytes)),
        ],
    )
}

/// The amount of a limit: a test writes no more than what it says.
pub(crate) fn most(bytes: u64) -> String {
    capacity_at_least(bytes)
}

/// How the usual amount, `usual`, comes about, and the `largest` there is, if that is another one.
pub(crate) fn cap(percent: u8, usual: u64, largest: u64) -> String {
    let (usual, largest) = (most(usual), most(largest));
    let cap = gettext_f(
        "The amount is capped at {percent} % of the drive’s capacity and never leaves less than 10 % of the free space: {amount} here.",
        &[("percent", &percent.to_string()), ("amount", &usual)],
    );
    if usual == largest {
        return cap;
    }
    let raise = gettext_f("You can raise it up to {most}.", &[("most", &largest)]);
    format!("{cap} {raise}")
}

/// That `place` has only so much `free`.
pub(crate) fn less_space(place: &str, free: &str, largest: u64) -> String {
    gettext_f(
        "{place} has {free} free, so the test writes at most {most}, keeping 10 % of it free.",
        &[("place", place), ("free", free), ("most", &most(largest))],
    )
}

/// That much of the drive is written.
pub(crate) fn wear(percent: u64) -> String {
    gettext_f(
        "That is up to {percent} % of this drive’s size, written in one go. Writing wears flash memory slightly; the file is removed afterwards.",
        &[("percent", &percent.to_string())],
    )
}

/// How long a sustained write takes and what it writes: the `time` that the amount takes, if it is known and less
/// than that of the limit.
pub(crate) fn sustained_caption(time: Option<Duration>, limit: WriteLimit) -> String {
    let amount = most(limit.bytes);
    match time {
        Some(time) => {
            let tens = (time.as_secs() + 5) / 10;
            gettext_f(
                "Probably about {time}, when the amount is reached · writes up to {amount} to a temporary file, which is removed afterwards. Your own files are not touched.",
                &[
                    ("time", &duration(Duration::from_secs(tens.max(1) * 10))),
                    ("amount", &amount),
                ],
            )
        }
        None => gettext_f(
            "Up to {minutes} min · writes up to {amount} to a temporary file, which is removed afterwards. Your own files are not touched.",
            &[("minutes", &limit.minutes.to_string()), ("amount", &amount)],
        ),
    }
}

/// How long the test takes and what it writes.
pub(crate) fn caption(time: Length, bytes: u64) -> String {
    gettext_f(
        "{time} · writes up to {amount} to a temporary file, removed afterwards.",
        &[("time", &length(time)), ("amount", &amount(bytes))],
    )
}

#[cfg(test)]
mod tests {
    use bench::schedule::{BLOCK_SIZE_ROUNDS, block_sizes};

    use super::*;
    use crate::words::format::binary_size;

    #[test]
    fn only_an_amount_that_can_be_raised_says_so() {
        const GB: u64 = 1_000_000_000;
        let raised = cap(10, 25 * GB, 83 * GB);
        assert!(
            raised.ends_with(": 25 GB here. You can raise it up to 83 GB."),
            "{raised}"
        );
        // The two read the same, although they are not.
        let same = cap(10, 35 * GB - 1, 35 * GB);
        assert!(same.ends_with(": 35 GB here."), "{same}");
    }

    /// The numbers of the sentence are those of the schedule.
    #[test]
    fn the_test_of_block_sizes_is_what_its_dialog_says() {
        let sizes = block_sizes();
        let text = block_sizes_text();
        let range = format!(
            "at {} block sizes, from {} to {}, three times each",
            sizes.len(),
            binary_size(sizes[0]),
            binary_size(sizes[sizes.len() - 1])
        );
        assert!(text.contains(&range), "{range}");
        assert_eq!(BLOCK_SIZE_ROUNDS, 3);
    }
}
