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

//! What is said of the result of a sustained write (ui.md, "Sustained-write result"): in the window, in the history,
//! in the notification and on the command line.

use std::time::Duration;

use bench::{
    analysis::{Course, Drop},
    event::EndedBy,
    state::Finding,
};
use gettextrs::gettext;

use super::{
    format::{NOTHING, amount, duration, speed},
    graph::with_unit,
    start::most,
};
use crate::{
    graph::over_time::Ten,
    i18n::{gettext_f, ngettext_f},
    live_write::Limits,
    write_result::WriteFacts,
};

/// What was found, in a sentence. It says nothing of what comes after the test.
pub(crate) fn sentence(finding: Finding, facts: &WriteFacts) -> String {
    let is_stopped = finding.ended_by == EndedBy::User;
    let found = match finding.course {
        Course::Dropped(drop) => dropped(drop),
        Course::TooShort => gettext("The test was too short to see a slowdown."),
        Course::NoDrop | Course::TooLate if is_stopped => gettext("No slowdown until then."),
        Course::NoDrop | Course::TooLate => no_slowdown(finding.ended_by, facts),
    };
    if is_stopped {
        format!("{} {found}", stopped(facts))
    } else {
        found
    }
}

/// [`sentence`] where another one gives it its end, or where it stands alone.
pub(crate) fn clause(finding: Finding, facts: &WriteFacts) -> String {
    sentence(finding, facts).trim_end_matches('.').to_owned()
}

fn dropped(drop: Drop) -> String {
    gettext_f(
        "After about {amount} the speed fell from {before} to {after} MB/s.",
        &[
            ("amount", &amount(drop.written)),
            ("before", &speed(drop.level_before)),
            ("after", &speed(drop.speed_after)),
        ],
    )
}

fn stopped(facts: &WriteFacts) -> String {
    let time = duration(facts.time);
    match facts.written {
        Some(bytes) => gettext_f(
            "Stopped after {time} and {amount}.",
            &[("time", &time), ("amount", &amount(bytes))],
        ),
        None => gettext_f("Stopped after {time}.", &[("time", &time)]),
    }
}

fn no_slowdown(ended_by: EndedBy, facts: &WriteFacts) -> String {
    let written = facts.written.map(amount);
    let (within, detail) = match (ended_by, facts.limits) {
        (EndedBy::Time, Some(limits)) => (minutes(limits.time), written),
        (EndedBy::Amount, Some(limits)) => (most(limits.bytes), Some(duration(facts.time))),
        _ => (duration(facts.time), written),
    };
    match detail {
        Some(detail) => gettext_f(
            // Translators: {limit} is a time or an amount, such as "2 minutes", and {detail} the other of the two.
            "No slowdown within {limit} ({detail}).",
            &[("limit", &within), ("detail", &detail)],
        ),
        None => gettext_f(
            // Translators: {limit} is a time or an amount, such as "2 minutes".
            "No slowdown within {limit}.",
            &[("limit", &within)],
        ),
    }
}

/// A limit of the time within a sentence.
fn minutes(time: Duration) -> String {
    let seconds = time.as_secs();
    if seconds < 60 || !seconds.is_multiple_of(60) {
        return duration(time);
    }
    let minutes = seconds / 60;
    ngettext_f(
        "{count} minute",
        "{count} minutes",
        minutes,
        &[("count", &minutes.to_string())],
    )
}

/// What the figures are of: the `limits`, and which of the ends came first, if that is known.
pub(crate) fn about_figures(limits: Limits, ended_by: Option<EndedBy>) -> String {
    let time = minutes(limits.time);
    let amount = most(limits.bytes);
    let named = [("time", time.as_str()), ("amount", amount.as_str())];
    match ended_by {
        Some(EndedBy::Drop) => gettext_f(
            "The limit was {time}, up to {amount}; the slowdown was certain first.",
            &named,
        ),
        Some(EndedBy::Amount) => gettext_f(
            "The limit was {time}, up to {amount}; the amount came first.",
            &named,
        ),
        Some(EndedBy::Time) => gettext_f(
            "The limit was {time}, up to {amount}; the time came first.",
            &named,
        ),
        Some(
            EndedBy::AmountAndTime
            | EndedBy::RunLimit
            | EndedBy::User
            | EndedBy::Error
            | EndedBy::Unknown,
        )
        | None => gettext_f("The limit was {time}, up to {amount}.", &named),
    }
}

/// The label of the mean speed.
pub(crate) fn average() -> String {
    gettext("Average")
}

/// The label of the amount that the test wrote.
pub(crate) fn written() -> String {
    gettext("Written")
}

/// The label of the time it took.
pub(crate) fn time() -> String {
    gettext("Time")
}

pub(crate) fn over_the_whole_run() -> String {
    gettext("Over the whole run")
}

/// The levels of a drop.
pub(crate) fn before_and_after(drop: Drop) -> String {
    gettext_f(
        "{before} before the drop, {after} after",
        &[
            ("before", &speed(drop.level_before)),
            ("after", &speed(drop.speed_after)),
        ],
    )
}

pub(crate) fn time_limit(limits: Limits) -> String {
    limit(&duration(limits.time))
}

pub(crate) fn amount_limit(limits: Limits) -> String {
    limit(&most(limits.bytes))
}

fn limit(limit: &str) -> String {
    // Translators: {limit} is a time or an amount.
    gettext_f("Limit {limit}", &[("limit", limit)])
}

/// That the value can be trusted.
pub(crate) fn verified() -> (String, String) {
    (
        gettext("Verified."),
        gettext("The drive’s own counters confirm that the data went to the drive."),
    )
}

/// What becomes of a value that did not come from the drive.
pub(crate) fn struck() -> String {
    gettext("It is struck through and never compared, and whether the speed fell is not known.")
}

/// The end of a test of which nothing is concluded, in a notification.
pub(crate) fn not_known() -> String {
    gettext("finished, but whether the speed fell is not known")
}

/// The same in the history.
pub(crate) fn not_known_in_history() -> String {
    gettext("Slowdown not known")
}

/// The caption of the graph, by whether the speed has dropped.
pub(crate) fn caption(has_dropped: bool) -> String {
    if has_dropped {
        gettext("Shaded after the drop")
    } else {
        gettext("The speed as measured, with its swings")
    }
}

/// What the list of the speeds has.
pub(crate) fn about_tens(count: usize) -> String {
    ngettext_f(
        "{count} value, the median of each 10 seconds",
        "{count} values, the median of each 10 seconds",
        u64::try_from(count).unwrap_or(u64::MAX),
        &[("count", &count.to_string())],
    )
}

/// A row of that list: until when it is and what the drive had written by then, and the speed.
pub(crate) fn ten(ten: &Ten) -> (String, String) {
    let time = duration(ten.until);
    let title = match ten.written {
        Some(bytes) => gettext_f(
            "{time} · the drive wrote {amount}",
            &[("time", &time), ("amount", &amount(bytes))],
        ),
        None => time,
    };
    let speed = ten.speed.map_or_else(|| NOTHING.to_owned(), with_unit);
    (title, speed)
}

/// What an uneven curve means for the sentence that names a drop.
pub(crate) fn levels() -> String {
    gettext("The sentence gives the level around which it moves.")
}

/// A fall that is no drop yet.
pub(crate) fn too_late() -> String {
    gettext("The speed fell in the last seconds, too briefly to tell.")
}

/// That there is a gap before the test was asked to end, and for how many `seconds`, if that is known.
pub(crate) fn gap(seconds: Option<u64>) -> String {
    seconds.map_or_else(
        || {
            gettext(
                "The drive’s counters could not be read all the time, so whether the speed fell is not known.",
            )
        },
        |seconds| {
            ngettext_f(
                "The drive’s counters could not be read for {count} second, so whether the speed fell is not known.",
                "The drive’s counters could not be read for {count} seconds, so whether the speed fell is not known.",
                seconds,
                &[("count", &seconds.to_string())],
            )
        },
    )
}

pub(crate) fn older_version() -> String {
    gettext(
        "This result is from an older version, which did not record whether the drive’s counters could be read all the time.",
    )
}

/// That fio has not said what it wrote. What the drive `counted` is of every program.
pub(crate) fn without_report(counted: Option<u64>) -> String {
    let others = gettext("Writes of other programs would be in the curve.");
    match counted {
        Some(bytes) => {
            let counted = gettext_f(
                "The drive counted {amount} in this time, from every program.",
                &[("amount", &amount(bytes))],
            );
            format!("{counted} {others}")
        }
        None => others,
    }
}

/// That the free space has lowered the amount of a test of the past.
pub(crate) fn less_space(place: &str, free: &str, limit: u64) -> String {
    gettext_f(
        "{place} had {free} free, so the test wrote at most {most}, keeping 10 % of it free.",
        &[("place", place), ("free", free), ("most", &most(limit))],
    )
}
