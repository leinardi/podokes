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

//! What is said of a test while it runs, and when it has ended (ui.md, "The run view while a quick test runs"
//! and "Notification"). What stands within a sentence is a text of its own (rule 5).

use std::time::Duration;

use bench::{
    event::Failure,
    schedule::Folder,
    state::Direction,
    test::{Kind, Test, Workload, Workloads},
};
use gettextrs::gettext;

use super::{
    format::{amount, binary_size, duration, half_minutes, speed},
    graph, run,
    start::most,
};
use crate::i18n::{gettext_f, ngettext_f};

/// The name of `test`.
pub(crate) fn name(test: Test) -> String {
    match test.kind {
        Kind::Quick(quick) => match quick.workloads {
            Workloads::All => run::test(test.kind),
            Workloads::One(_) => gettext("Quick Test, One Workload"),
        },
        Kind::BlockSizes | Kind::SustainedWrite(_) => run::test(test.kind),
    }
}

pub(crate) fn preparing() -> String {
    gettext("Preparing")
}

pub(crate) fn measuring() -> String {
    gettext("Measuring")
}

pub(crate) fn writing_file() -> String {
    gettext("Writing test file")
}

pub(crate) fn finishing() -> String {
    gettext("Finishing")
}

pub(crate) fn stopping() -> String {
    gettext("Stopping")
}

/// The button that stops the test, before and after it was pressed.
pub(crate) fn stop() -> String {
    gettext("Stop")
}

pub(crate) fn is_stopping() -> String {
    gettext("Stopping…")
}

/// How much a test does: its rounds, and the size of its test files once that is known.
pub(crate) fn extent(rounds: u8, size: Option<u64>) -> String {
    let rounds = ngettext_f(
        "{count} round",
        "{count} rounds",
        u64::from(rounds),
        &[("count", &rounds.to_string())],
    );
    match size {
        Some(size) => gettext_f(
            // Translators: {rounds} is "5 rounds", {size} is "1 GiB".
            "{rounds}, {size} test file",
            &[("rounds", &rounds), ("size", &binary_size(size))],
        ),
        None => rounds,
    }
}

pub(crate) fn preparing_sentence() -> String {
    gettext("Preparing the test.")
}

pub(crate) fn finishing_sentence() -> String {
    gettext("Removing the test file.")
}

pub(crate) fn stopping_sentence() -> String {
    gettext("Stopping. The values measured so far are kept.")
}

/// The limits of a sustained write in the line of its place.
pub(crate) fn write_limits(time: Duration, bytes: u64) -> String {
    gettext_f(
        // Translators: {time} is "2 min", {amount} is "103 GB".
        "for {time}, up to {amount}",
        &[("time", &duration(time)), ("amount", &most(bytes))],
    )
}

/// What ends a sustained write that runs, beside its progress.
pub(crate) fn stops_after(time: Duration, bytes: u64) -> String {
    gettext_f(
        // Translators: {time} is "2 min", {amount} is "103 GB".
        "Stops after {time}, or at {amount}",
        &[("time", &duration(time)), ("amount", &most(bytes))],
    )
}

/// A sustained write that runs: how much the drive has `written` and after how much its speed fell, as far as they are
/// known.
pub(crate) fn write_sentence(written: Option<u64>, fell_after: Option<u64>) -> String {
    let mut sentences = vec![written.map_or_else(
        || gettext("Writing one long stream."),
        |bytes| {
            gettext_f(
                "Writing one long stream. The drive has written {amount} so far.",
                &[("amount", &amount(bytes))],
            )
        },
    )];
    sentences.extend(fell_after.map(|bytes| graph::the_speed_fell_after(&amount(bytes))));
    sentences.join(" ")
}

pub(crate) fn stopping_write_sentence() -> String {
    gettext("Stopping. What was written so far is kept.")
}

/// That the free space has lowered the amount of a sustained write.
pub(crate) fn at_most(bytes: u64) -> String {
    gettext_f(
        "At most {amount}, to keep 10 % of the free space",
        &[("amount", &most(bytes))],
    )
}

/// The words that the note on such an amount starts with.
pub(crate) fn limited_by_space() -> String {
    gettext("Limited by the free space:")
}

/// The note on a curve that swings, with the words it starts with.
pub(crate) fn uneven() -> (String, String) {
    (
        gettext("An uneven curve:"),
        gettext("the speed swings a lot from one second to the next."),
    )
}

fn in_round(round: u8, rounds: u8) -> [(&'static str, String); 2] {
    [("round", round.to_string()), ("rounds", rounds.to_string())]
}

pub(crate) fn writing_sentence(round: u8, rounds: u8, size: u64) -> String {
    let [(round, first), (rounds, last)] = &in_round(round, rounds);
    gettext_f(
        "Round {round} of {rounds}: writing a new {size} test file.",
        &[(round, first), (rounds, last), ("size", &binary_size(size))],
    )
}

/// The short name of `workload` within a sentence.
fn workload(workload: Workload) -> String {
    match workload {
        Workload::LargeMany => gettext("large files, many at once"),
        Workload::LargeOne => gettext("large files, one at a time"),
        Workload::SmallMany => gettext("small pieces, many at once"),
        Workload::SmallOne => gettext("small pieces, one at a time"),
    }
}

pub(crate) fn measuring_sentence(
    (round, rounds): (u8, u8),
    of: Workload,
    direction: Direction,
    folder: Folder,
) -> String {
    let [(round, first), (rounds, last)] = &in_round(round, rounds);
    let of = workload(of);
    let named = [(*round, first.as_str()), (*rounds, last), ("workload", &of)];
    match (direction, folder) {
        (Direction::Reading, _) => {
            gettext_f("Round {round} of {rounds}: {workload}, reading.", &named)
        }
        (Direction::Writing, Folder::Drive) => {
            gettext_f("Round {round} of {rounds}: {workload}, writing.", &named)
        }
        (Direction::Writing, Folder::NormalFiles) => gettext_f(
            "Round {round} of {rounds}: {workload}, writing, normal files.",
            &named,
        ),
    }
}

/// What is measured now of the blocks of `size`.
pub(crate) fn measuring_blocks_sentence(
    (round, rounds): (u8, u8),
    size: u64,
    direction: Direction,
) -> String {
    let [(round, first), (rounds, last)] = &in_round(round, rounds);
    let size = binary_size(size);
    let named = [(*round, first.as_str()), (*rounds, last), ("size", &size)];
    match direction {
        Direction::Reading => {
            gettext_f("Round {round} of {rounds}: {size} blocks, reading.", &named)
        }
        Direction::Writing => {
            gettext_f("Round {round} of {rounds}: {size} blocks, writing.", &named)
        }
    }
}

/// How far a test is that takes `length`.
pub(crate) fn elapsed(now: Duration, length: Duration) -> String {
    // As exact as an estimate can be.
    let tens = (length.max(now).as_secs() + 5) / 10;
    gettext_f(
        "{elapsed} of about {length}",
        &[
            ("elapsed", &duration(now)),
            ("length", &duration(Duration::from_secs(tens.max(1) * 10))),
        ],
    )
}

/// "2" or "2½" minutes.
fn minutes(time: Duration) -> String {
    let halves = half_minutes(time).max(2);
    if halves.is_multiple_of(2) {
        (halves / 2).to_string()
    } else {
        format!("{}½", halves / 2)
    }
}

pub(crate) fn left(time: Duration, is_guess: bool) -> String {
    if time < Duration::from_mins(1) {
        return if is_guess {
            gettext("Estimate: Less than a minute left")
        } else {
            gettext("Less than a minute left")
        };
    }
    let minutes = minutes(time);
    let named = [("minutes", minutes.as_str())];
    if is_guess {
        gettext_f("Estimate: About {minutes} min left", &named)
    } else {
        gettext_f("About {minutes} min left", &named)
    }
}

/// What the speed beside it is of.
pub(crate) fn now(direction: Direction) -> String {
    match direction {
        Direction::Reading => gettext("Now, reading"),
        Direction::Writing => gettext("Now, writing"),
    }
}

/// What the speed beside it is of, when that is one of several block sizes.
pub(crate) fn now_of_blocks(direction: Direction, size: u64) -> String {
    let size = binary_size(size);
    let named = [("size", size.as_str())];
    match direction {
        Direction::Reading => gettext_f("Now, reading {size}", &named),
        Direction::Writing => gettext_f("Now, writing {size}", &named),
    }
}

pub(crate) fn now_writing_file() -> String {
    gettext("Writing the test file, now")
}

pub(crate) fn highest(of: u64) -> String {
    gettext_f(
        "This measurement · highest {speed} MB/s",
        &[("speed", &speed(of))],
    )
}

/// The note on a drive that gets a small test file.
pub(crate) fn slow_drive(size: u64, length: Duration) -> String {
    gettext_f(
        "This drive writes slowly, so Podokes uses a {size} test file. The test then takes about {minutes} min.",
        &[("size", &binary_size(size)), ("minutes", &minutes(length))],
    )
}

pub(crate) fn stopped(round: u8, rounds: usize) -> String {
    gettext_f(
        "Stopped in Round {round} of {rounds}",
        &[
            ("round", &round.to_string()),
            ("rounds", &rounds.to_string()),
        ],
    )
}

pub(crate) fn failed(failure: &Failure) -> String {
    match failure {
        Failure::Unplugged => gettext("The Drive Was Unplugged"),
        Failure::Full => gettext("The Drive Became Full"),
        Failure::ReadOnly => gettext("The Drive Became Read-Only"),
        Failure::ReadError => gettext("The Drive Reported a Read Error"),
        Failure::WriteError => gettext("The Drive Reported a Write Error"),
        Failure::Closed => gettext("Podokes Was Closed"),
        Failure::FioMissing
        | Failure::FioFailed(_)
        | Failure::NoEngine
        | Failure::Folder(_)
        | Failure::NoCounters => could_not_go_on(),
    }
}

pub(crate) fn could_not_go_on() -> String {
    gettext("The Test Could Not Go On")
}

/// The notification of a test that has broken off.
pub(crate) fn broken_off_body(subject: &str) -> String {
    about(subject, &gettext("the test could not go on"))
}

/// [`failed`] within a sentence.
fn failed_in_sentence(failure: &Failure) -> String {
    match failure {
        Failure::Unplugged => gettext("the drive was unplugged"),
        Failure::Full => gettext("the drive became full"),
        Failure::ReadOnly => gettext("the drive became read-only"),
        Failure::ReadError => gettext("the drive reported a read error"),
        Failure::WriteError => gettext("the drive reported a write error"),
        Failure::Closed => gettext("Podokes was closed"),
        Failure::FioMissing
        | Failure::FioFailed(_)
        | Failure::NoEngine
        | Failure::Folder(_)
        | Failure::NoCounters => gettext("the test could not go on"),
    }
}

/// What a stop keeps.
pub(crate) fn stopped_body(has_values: bool) -> String {
    if has_values {
        gettext(
            "The values of finished repeats are kept and say how many they have. They are never compared.",
        )
    } else {
        gettext("Nothing was measured yet, so this test is not kept.")
    }
}

/// The test file after a failure.
pub(crate) fn file_removed() -> String {
    gettext("The temporary file was removed.")
}

pub(crate) fn file_left() -> String {
    gettext("The temporary file is still on the drive. Podokes removes it as soon as it can.")
}

/// The workload that `speeds` are of, within a sentence.
fn result_of(test: Test) -> String {
    match test.kind {
        Kind::Quick(quick) => match quick.workloads {
            Workloads::All => gettext("large files"),
            Workloads::One(Workload::LargeMany) => gettext("large files (many at once)"),
            Workloads::One(Workload::LargeOne) => gettext("large files (one at a time)"),
            Workloads::One(Workload::SmallMany) => gettext("small pieces (many at once)"),
            Workloads::One(Workload::SmallOne) => gettext("small pieces (one at a time)"),
        },
        Kind::BlockSizes | Kind::SustainedWrite(_) => run::test(test.kind),
    }
}

/// The medians of a test, in bytes per second, as one clause; none without a value.
pub(crate) fn speeds(test: Test, reading: Option<u64>, writing: Option<u64>) -> Option<String> {
    let subject = result_of(test);
    let (reading, writing) = (reading.map(speed), writing.map(speed));
    let clause = match (&reading, &writing) {
        (Some(reading), Some(writing)) => gettext_f(
            // Translators: {what} is "large files" or "small pieces (one at a time)".
            "{what} read at {reading} MB/s, written at {writing} MB/s",
            &[
                ("what", &subject),
                ("reading", reading),
                ("writing", writing),
            ],
        ),
        (Some(reading), None) => gettext_f(
            // Translators: {what} is "large files" or "small pieces (one at a time)".
            "{what} read at {reading} MB/s",
            &[("what", &subject), ("reading", reading)],
        ),
        (None, Some(writing)) => gettext_f(
            // Translators: {what} is "large files" or "small pieces (one at a time)".
            "{what} written at {writing} MB/s",
            &[("what", &subject), ("writing", writing)],
        ),
        (None, None) => return None,
    };
    Some(clause)
}

/// What there is to doubt in the values of a result.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Doubt {
    NotVerified,
    NotFromDrive,
}

pub(crate) fn doubt(doubt: Doubt) -> String {
    match doubt {
        Doubt::NotVerified => gettext("Not verified."),
        Doubt::NotFromDrive => gettext("Not from the drive."),
    }
}

/// A place in a notification.
pub(crate) fn subject(place: &str, drive: Option<&str>) -> String {
    match drive {
        Some(drive) => gettext_f(
            // Translators: the name of a place and the model of the drive it is on.
            "{place} on {drive}",
            &[("place", place), ("drive", drive)],
        ),
        None => place.to_owned(),
    }
}

/// The body of a notification: what it is about, and what there is to say of it.
pub(crate) fn about(subject: &str, what: &str) -> String {
    gettext_f(
        // Translators: {subject} is the place of a test, {what} a clause about its end.
        "{subject}: {what}.",
        &[("subject", subject), ("what", what)],
    )
}

/// What block sizes found, within a sentence, or that they found nothing.
pub(crate) fn full_speed_found(size: Option<u64>) -> String {
    size.map_or_else(
        || gettext("finished, but the full speed is not known"),
        |size| {
            gettext_f(
                "reading reaches full speed from {size} blocks",
                &[("size", &binary_size(size))],
            )
        },
    )
}

pub(crate) fn stopped_early() -> String {
    gettext("stopped early")
}

pub(crate) fn stopped_early_too() -> String {
    gettext("Stopped early.")
}

pub(crate) fn failed_body(subject: &str, failure: &Failure) -> String {
    about(subject, &failed_in_sentence(failure))
}

pub(crate) fn not_started_body(subject: &str) -> String {
    about(subject, &gettext("the test could not start"))
}

/// The banner on the other pages.
pub(crate) fn running_on(test: Test, place: &str) -> String {
    gettext_f(
        "{test} running on {place}",
        &[("test", &name(test)), ("place", place)],
    )
}

/// The label of the glyph of the place in the sidebar.
pub(crate) fn testing() -> String {
    gettext("Testing")
}
