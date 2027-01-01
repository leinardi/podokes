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

//! What is said of the result of a test: its table, the figures and the notes of its answer (ui.md, "The results
//! table" and "The answer when the test ends").

use bench::{
    analysis::Summary,
    event::Failure,
    state::{Direction, FullSpeeds},
    test::{Access, Shape, Workload},
};
use gettextrs::gettext;

use super::{
    format::{binary_size, speed},
    place::line,
    run,
};
use crate::{
    i18n::{gettext_f, ngettext_f},
    results_table::{Mark, NormalFiles},
    subject::Subject,
};

fn plural(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

pub(crate) fn direction(direction: Direction) -> String {
    match direction {
        Direction::Reading => gettext("Reading"),
        Direction::Writing => gettext("Writing"),
    }
}

/// The unit of a speed that stands beside it.
pub(crate) fn unit() -> String {
    gettext("MB/s")
}

/// The head of the column of writing on Btrfs.
pub(crate) fn writing_twice() -> String {
    // Translators: the first value is that of the drive, the one below it that of normal files.
    gettext("Writing · drive / normal files")
}

/// The name of `workload` in the table.
pub(crate) fn workload(workload: Workload) -> String {
    match workload {
        Workload::LargeMany => gettext("Large files, many requests at once"),
        Workload::LargeOne => gettext("Large files, one request at a time"),
        Workload::SmallMany => gettext("Small pieces, many requests at once"),
        Workload::SmallOne => gettext("Small pieces, one request at a time"),
    }
}

/// What `workload` is like.
pub(crate) fn meaning(workload: Workload) -> String {
    match workload {
        Workload::LargeMany => gettext("Copying big files at full speed."),
        Workload::LargeOne => gettext("Playing or loading one big file."),
        Workload::SmallMany => gettext("Heavy parallel work."),
        Workload::SmallOne => gettext("Starting programs, everyday responsiveness."),
    }
}

/// What the figures of `workload` tell.
pub(crate) fn about_figures(workload: Workload) -> String {
    match workload {
        Workload::LargeMany => gettext(
            "Large files, many requests at once: copying big files at full speed. Drives are usually sold with this figure. All four ways are in the table.",
        ),
        Workload::LargeOne => {
            gettext("Large files, one request at a time: playing or loading one big file.")
        }
        Workload::SmallMany => gettext("Small pieces, many requests at once: heavy parallel work."),
        Workload::SmallOne => gettext(
            "Small pieces, one request at a time: starting programs, everyday responsiveness.",
        ),
    }
}

/// `shape` in the terms of those who know them.
pub(crate) fn technical(shape: Shape) -> String {
    let named = [
        ("size", binary_size(shape.block_size)),
        ("depth", shape.depth.to_string()),
    ];
    let named = named
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    match shape.access {
        Access::Sequential => gettext_f("Sequential · {size} · queue depth {depth}", &named),
        Access::Random => gettext_f("Random · {size} · queue depth {depth}", &named),
    }
}

pub(crate) fn reading_only() -> String {
    gettext("Reading only")
}

pub(crate) fn not_part() -> String {
    gettext("Not part of this test")
}

pub(crate) fn waiting() -> String {
    gettext("Waiting")
}

pub(crate) fn not_measured() -> String {
    gettext("Not measured")
}

pub(crate) fn repeat_now(number: usize, rounds: usize) -> String {
    gettext_f(
        "Repeat {number} of {count}, now",
        &[
            ("number", &number.to_string()),
            ("count", &rounds.to_string()),
        ],
    )
}

/// The label of a value that has fewer repeats than the test wanted.
pub(crate) fn fewer(repeats: usize, rounds: usize) -> String {
    ngettext_f(
        "{repeats} of {count} repeat",
        "{repeats} of {count} repeats",
        plural(rounds),
        &[
            ("repeats", &repeats.to_string()),
            ("count", &rounds.to_string()),
        ],
    )
}

/// [`fewer`] where there is little room, as in "1 of 3".
pub(crate) fn fewer_short(repeats: usize, rounds: usize) -> String {
    gettext_f(
        // Translators: how many repeats a value has, and how many it is to have.
        "{repeats} of {count}",
        &[
            ("repeats", &repeats.to_string()),
            ("count", &rounds.to_string()),
        ],
    )
}

pub(crate) fn repeats(count: usize) -> String {
    ngettext_f(
        "{count} repeat",
        "{count} repeats",
        plural(count),
        &[("count", &count.to_string())],
    )
}

/// The lowest and the highest repeat.
pub(crate) fn range(summary: Summary) -> String {
    format!("{}–{}", speed(summary.lowest), speed(summary.highest))
}

pub(crate) fn mark(mark: Mark) -> String {
    match mark {
        Mark::NotFromDrive => gettext("Not from the drive"),
        Mark::NotVerified => gettext("Not verified"),
        Mark::Processor => gettext("Limited by the processor"),
        Mark::Varied => gettext("Varied a lot"),
        Mark::OtherActivity => gettext("Other programs used the drive"),
    }
}

/// [`mark`] within the sentence of a value.
pub(crate) fn mark_in_sentence(mark: Mark) -> String {
    match mark {
        Mark::NotFromDrive => gettext("not from the drive, not compared"),
        Mark::NotVerified => gettext("not verified"),
        Mark::Processor => gettext("limited by the processor"),
        Mark::Varied => gettext("varied a lot"),
        Mark::OtherActivity => gettext("other programs used the drive"),
    }
}

/// A value as one sentence, for who does not see the table.
pub(crate) fn sentence(of: Direction, parts: &[String]) -> String {
    gettext_f(
        // Translators: {direction} is "Reading" or "Writing", {value} what there is to say of its value.
        "{direction}: {value}.",
        &[("direction", &direction(of)), ("value", &parts.join(", "))],
    )
}

/// The value of the blocks of `size` as one sentence.
pub(crate) fn sentence_of_blocks(size: u64, of: Direction, parts: &[String]) -> String {
    let size = binary_size(size);
    let value = parts.join(", ");
    let named = [("size", size.as_str()), ("value", &value)];
    match of {
        // Translators: {value} is what there is to say of the value of these blocks.
        Direction::Reading => gettext_f("{size} blocks, reading: {value}.", &named),
        // Translators: {value} is what there is to say of the value of these blocks.
        Direction::Writing => gettext_f("{size} blocks, writing: {value}.", &named),
    }
}

pub(crate) fn measuring_now(speed: &str) -> String {
    gettext_f("{speed} MB/s, measuring now", &[("speed", speed)])
}

fn normal_files_in_sentence(normal: &NormalFiles) -> String {
    match normal.said_doubt() {
        None => gettext_f("normal files {speed} MB/s", &[("speed", &normal.speed)]),
        Some(doubt) => gettext_f(
            // Translators: {doubt} is for example "not verified".
            "normal files {speed} MB/s ({doubt})",
            &[
                ("speed", &normal.speed),
                ("doubt", &mark_in_sentence(doubt)),
            ],
        ),
    }
}

/// What can be seen of a value besides its speed: its direction and its marks.
pub(crate) fn tooltip(direction: &str, marks: &[Mark]) -> String {
    let mut parts = vec![direction.to_owned()];
    parts.extend(marks.iter().copied().map(mark));
    line(&parts)
}

/// The parts of the [`sentence`] of a value.
pub(crate) fn value(
    summary: Summary,
    normal_files: Option<&NormalFiles>,
    marks: &[Mark],
) -> Vec<String> {
    let count = summary.repeats;
    let mut parts = vec![ngettext_f(
        "{speed} MB/s, median of {count} repeat",
        "{speed} MB/s, median of {count} repeats",
        plural(count),
        &[
            ("speed", &speed(summary.median)),
            ("count", &count.to_string()),
        ],
    )];
    if count > 1 {
        parts.push(gettext_f(
            "from {lowest} to {highest}",
            &[
                ("lowest", &speed(summary.lowest)),
                ("highest", &speed(summary.highest)),
            ],
        ));
    }
    // What takes the value away is said first, and what leaves it open last.
    let said = |are: fn(&Mark) -> bool| marks.iter().copied().filter(are).map(mark_in_sentence);
    parts.extend(said(|mark| *mark == Mark::NotFromDrive));
    parts.extend(normal_files.map(normal_files_in_sentence));
    parts.extend(said(|mark| {
        !matches!(mark, Mark::NotFromDrive | Mark::NotVerified)
    }));
    parts.extend(said(|mark| *mark == Mark::NotVerified));
    parts
}

pub(crate) fn operations() -> String {
    gettext("Operations per second")
}

pub(crate) fn latency() -> String {
    gettext("Mean latency")
}

pub(crate) fn latency_99() -> String {
    gettext("99 % of requests below")
}

pub(crate) fn processor() -> String {
    gettext("Processor use")
}

pub(crate) fn full_core() -> String {
    gettext("One core at 100 %")
}

pub(crate) fn percent(share: f64) -> String {
    gettext_f("{share} %", &[("share", &format!("{share:.0}"))])
}

pub(crate) fn source() -> String {
    gettext("Source")
}

/// The label of the button that opens a row, before and after.
pub(crate) fn show_details(name: &str, technical: &str) -> String {
    gettext_f(
        "{name}, {technical}. Show details",
        &[("name", name), ("technical", technical)],
    )
}

pub(crate) fn hide_details(name: &str, technical: &str) -> String {
    gettext_f(
        "{name}, {technical}. Hide details",
        &[("name", name), ("technical", technical)],
    )
}

pub(crate) fn details_of(name: &str) -> String {
    gettext_f("Details of {name}", &[("name", name)])
}

pub(crate) fn copy_commands(count: usize) -> String {
    if count == 1 {
        gettext("Copy Command")
    } else {
        gettext("Copy Commands")
    }
}

pub(crate) fn commands_copied(count: usize) -> String {
    if count == 1 {
        gettext("Command copied")
    } else {
        gettext("Reading and writing commands copied")
    }
}

pub(crate) fn on_folder(folder: &str) -> String {
    gettext_f("fio, on {folder}", &[("folder", folder)])
}

pub(crate) fn on_the_folder() -> String {
    gettext("fio, on the test folder")
}

pub(crate) fn note_from_memory(values: &str, count: usize) -> (String, String) {
    (
        gettext("Not from the drive:"),
        ngettext_f(
            "{values}. The drive’s counters show that most of this data came from memory, so this value is struck through and never compared.",
            "{values}. The drive’s counters show that most of this data came from memory, so these values are struck through and never compared.",
            plural(count),
            &[("values", values)],
        ),
    )
}

pub(crate) fn note_varied(values: &str, count: usize) -> (String, String) {
    (
        gettext("Varied a lot:"),
        ngettext_f(
            "{values}. The repeats were far apart, which is normal for some drives. Only very large differences can be seen in this value.",
            "{values}. The repeats were far apart, which is normal for some drives. Only very large differences can be seen in these values.",
            plural(count),
            &[("values", values)],
        ),
    )
}

pub(crate) fn note_btrfs() -> (String, String) {
    (
        "Btrfs:".to_owned(),
        gettext(
            "writing is measured twice. The first value is what the drive can do; “normal files” is what ordinary files get on this filesystem, which writes them in a way that costs speed.",
        ),
    )
}

/// The same for block sizes, which are written in one folder only.
pub(crate) fn note_btrfs_folder() -> (String, String) {
    (
        "Btrfs:".to_owned(),
        gettext(
            "measured in a folder without copy-on-write, so the values are what the drive can do. Ordinary files are written in a way that costs speed on this filesystem.",
        ),
    )
}

pub(crate) fn note_smaller_file(size: u64) -> (String, String) {
    (
        gettext_f("Test file of {size}:", &[("size", &binary_size(size))]),
        gettext(
            "smaller than usual, because this drive writes slowly. Only results with the same file size are compared.",
        ),
    )
}

pub(crate) fn note_indirect() -> (String, String) {
    (
        gettext("Reached indirectly:"),
        gettext(
            "this folder goes through a system service that slows small transfers down by more than half. The result is labelled and never compared with direct results.",
        ),
    )
}

pub(crate) fn note_reading_only() -> (String, String) {
    (
        gettext("Reading only:"),
        gettext("writing was not measured. Every round still wrote a test file to read back."),
    )
}

/// While the test runs.
pub(crate) fn note_verified() -> (String, String) {
    (
        gettext("Verified:"),
        gettext("the drive’s own counters confirm that every value so far came from the drive."),
    )
}

/// Once it has ended.
pub(crate) fn verified(count: usize) -> (String, String) {
    let text = if count == 2 {
        gettext("The drive’s own counters confirm that both values came from the drive.")
    } else {
        ngettext_f(
            "The drive’s own counters confirm that the value came from the drive.",
            "The drive’s own counters confirm that all {count} values came from the drive.",
            plural(count),
            &[("count", &count.to_string())],
        )
    };
    (gettext("Verified."), text)
}

pub(crate) fn from_memory(count: usize) -> (String, String) {
    (
        ngettext_f(
            "{count} value did not come from the drive.",
            "{count} values did not come from the drive.",
            plural(count),
            &[("count", &count.to_string())],
        ),
        ngettext_f(
            "It is struck through and never compared. The table says which.",
            "They are struck through and never compared. The table says which.",
            plural(count),
            &[],
        ),
    )
}

/// That `count` values came from memory, and that the `confirmed` other ones did not, where that is known. It is what
/// the grid says, which names no value.
pub(crate) fn mostly_from_memory(count: usize, confirmed: Option<usize>) -> (String, String) {
    let (lead, _) = from_memory(count);
    let mut text = vec![ngettext_f(
        "It came mostly from memory, so it says nothing about the drive’s speed.",
        "They came mostly from memory, so they say nothing about its speed.",
        plural(count),
        &[],
    )];
    text.extend(confirmed.map(|others| {
        ngettext_f(
            "The drive’s own counters confirm the other value.",
            "The drive’s own counters confirm the other {count}.",
            plural(others),
            &[("count", &others.to_string())],
        )
    }));
    (lead, text.join(" "))
}

/// Why block sizes with `count` values from memory name no full speed.
pub(crate) fn no_full_speed(count: usize) -> String {
    ngettext_f(
        "No full speed is named, because it would rest on it.",
        "No full speed is named, because it would rest on them.",
        plural(count),
        &[],
    )
}

/// From which block size on the drive is at its full speed.
pub(crate) fn full_speeds(found: FullSpeeds) -> String {
    let (reading, writing) = (
        binary_size(found.reading.from),
        binary_size(found.writing.from),
    );
    if reading == writing {
        gettext_f(
            "Reading and writing reach full speed from {size} blocks.",
            &[("size", &reading)],
        )
    } else {
        gettext_f(
            "Reading reaches full speed from {reading} blocks, writing from {writing}.",
            &[("reading", &reading), ("writing", &writing)],
        )
    }
}

/// The label of the highest speed of all block sizes.
pub(crate) fn at_most(direction: Direction) -> String {
    match direction {
        Direction::Reading => gettext("Reading, at most"),
        Direction::Writing => gettext("Writing, at most"),
    }
}

pub(crate) fn full_speed_from(size: u64) -> String {
    gettext_f("Full speed from {size}", &[("size", &binary_size(size))])
}

pub(crate) fn about_full_speed() -> String {
    gettext(
        "“Full speed” is the smallest block size that reaches 90 % of the highest speed. Programs that use larger blocks don’t get faster on this drive.",
    )
}

/// What the bold values of the table are.
pub(crate) fn note_bold() -> (String, String) {
    (
        gettext("In bold:"),
        gettext("where reading and writing reach full speed."),
    )
}

/// The remark of such a value, within its sentence.
pub(crate) fn is_full_speed() -> String {
    gettext("full speed reached")
}

pub(crate) fn fewer_repeats(rounds: usize) -> (String, String) {
    (
        gettext("Fewer repeats:"),
        ngettext_f(
            "not compared, and can’t be a baseline, because a comparison needs the {count} repeat of every value.",
            "not compared, and can’t be a baseline, because a comparison needs all {count} repeats.",
            plural(rounds),
            &[("count", &rounds.to_string())],
        ),
    )
}

/// The note of a folder behind a service of the system, once the test has ended.
pub(crate) fn indirect() -> (String, String) {
    (
        gettext("Reached indirectly."),
        gettext(
            "Small transfers are much slower this way; this result is never compared with direct ones.",
        ),
    )
}

/// The lead of what was written, and of the limit that was set for it.
pub(crate) fn limit() -> String {
    gettext("Limit:")
}

/// The line below a figure: its range, and how many repeats it has.
pub(crate) fn figure_range(summary: Summary) -> String {
    ngettext_f(
        "From {lowest} to {highest} in {count} repeat",
        "From {lowest} to {highest} in {count} repeats",
        plural(summary.repeats),
        &[
            ("lowest", &speed(summary.lowest)),
            ("highest", &speed(summary.highest)),
            ("count", &summary.repeats.to_string()),
        ],
    )
}

/// A remark after the line below a figure.
pub(crate) fn with_remark(line: &str, remark: Mark) -> String {
    gettext_f(
        // Translators: {line} is for example "From 3,290 to 3,360 in 5 repeats".
        "{line}, {remark}",
        &[("line", line), ("remark", &mark_in_sentence(remark))],
    )
}

/// A large figure as one sentence, for who hears it: what it is of, its number, and what stands below it.
pub(crate) fn figure_sentence(label: &str, number: &str, below: &[String]) -> String {
    let figure = gettext_f(
        // Translators: said of a large number, for example "Reading: 3,325 MB/s".
        "{label}: {number}",
        &[("label", label), ("number", number)],
    );
    let mut said = vec![figure];
    said.extend(below.iter().filter(|line| !line.is_empty()).cloned());
    format!("{}.", said.join(". "))
}

/// `speed` with its unit.
pub(crate) fn with_unit(speed: &str) -> String {
    gettext_f("{speed} MB/s", &[("speed", speed)])
}

pub(crate) fn normal_files(speed: &str) -> String {
    gettext_f("Normal files {speed} MB/s", &[("speed", speed)])
}

pub(crate) fn normal_files_on_btrfs(speed: &str) -> String {
    gettext_f("Normal files on Btrfs: {speed} MB/s", &[("speed", speed)])
}

pub(crate) fn could_not_start() -> String {
    gettext("The Test Could Not Start")
}

/// When what follows the test in the application has ended without its end.
pub(crate) fn broken_off() -> String {
    gettext(
        "Podokes made a mistake and lost the test, so it ended. If its temporary file is still there, it is removed when Podokes starts again.",
    )
}

pub(crate) fn test_file(size: u64) -> String {
    gettext_f("{size} test file", &[("size", &binary_size(size))])
}

/// Why the test in `subject` ended with `failure`, and what can be done.
pub(crate) fn failure(failure: &Failure, subject: &Subject, is_flatpak: bool) -> String {
    match failure {
        Failure::Unplugged => gettext_f(
            "{model} disappeared during the test, so it ended. Plug it in again to start a new test. Its temporary file is removed when it is back.",
            &[("model", &subject.model)],
        ),
        Failure::Full => gettext_f(
            "Something else filled {place} while the test was writing. Free some space and run the test again.",
            &[("place", &subject.place)],
        ),
        Failure::ReadOnly => gettext_f(
            "The system switched {place} to read-only during the test, so it could not go on. The system can do this after an error on the drive; Podokes can’t tell why.",
            &[("place", &subject.place)],
        ),
        Failure::ReadError => gettext(
            "The drive could not read back part of its test file. Drives report errors rarely, so take it seriously: if this drive holds files you need, copy them elsewhere. Podokes measures speed and can’t tell the cause.",
        ),
        Failure::WriteError => gettext(
            "The drive could not write part of its test file. Drives report errors rarely, so take it seriously: if this drive holds files you need, copy them elsewhere. Podokes measures speed and can’t tell the cause.",
        ),
        Failure::FioMissing
        | Failure::FioFailed(_)
        | Failure::NoEngine
        | Failure::Folder(_)
        | Failure::NoCounters
        | Failure::Closed => run::failure(failure, is_flatpak),
    }
}

/// How often the values of the grid were measured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Repeats {
    Once,
    /// Each as often as the test has rounds.
    All(usize),
    /// Some less often than that.
    Finished,
}

/// The head of the first column of the grid.
pub(crate) fn grid_head(repeats: Repeats) -> String {
    match repeats {
        Repeats::Once => gettext("One measurement each"),
        Repeats::All(count) => ngettext_f(
            "Median of {count} repeat",
            "Median of {count} repeats",
            plural(count),
            &[("count", &count.to_string())],
        ),
        Repeats::Finished => gettext("Median of the finished repeats"),
    }
}

/// The head of a column of values in the grid, which have no unit of their own.
pub(crate) fn grid_column(direction: Direction) -> String {
    match direction {
        Direction::Reading => gettext("Reading, MB/s"),
        Direction::Writing => gettext("Writing, MB/s"),
    }
}

/// What a row of the grid is, for who knows the terms and for who does not.
pub(crate) fn grid_tooltip(workload: Workload) -> String {
    gettext_f(
        // Translators: {technical} is for example "Sequential · 1 MiB · queue depth 8", {meaning} a sentence.
        "{technical} · 1 thread. {meaning}",
        &[
            ("technical", &technical(workload.shape())),
            ("meaning", &meaning(workload)),
        ],
    )
}

/// The head of a row of the grid as one sentence; `code` is its short label.
pub(crate) fn grid_row(name: &str, code: &str, shape: Shape) -> String {
    let (size, depth) = (binary_size(shape.block_size), shape.depth.to_string());
    let named = [
        ("name", name),
        ("code", code),
        ("size", &size),
        ("depth", &depth),
    ];
    match shape.access {
        Access::Sequential => gettext_f(
            // Translators: {code} is a short label such as SEQ1M Q8T1, {size} a size such as 1 MiB.
            "{name}. {code}: sequential, {size}, queue depth {depth}, 1 thread.",
            &named,
        ),
        Access::Random => gettext_f(
            // Translators: {code} is a short label such as RND4K Q1T1, {size} a size such as 4 KiB.
            "{name}. {code}: random, {size}, queue depth {depth}, 1 thread.",
            &named,
        ),
    }
}

/// That a value varied a lot, and how far.
pub(crate) fn varied_from(range: &str) -> String {
    // Translators: {range} is for example "1,180–2,360".
    gettext_f("Varied a lot, {range}", &[("range", range)])
}

/// How to read the grid.
pub(crate) fn reading_the_grid(repeats: Repeats) -> (String, String) {
    let lead = match repeats {
        Repeats::Once => gettext("Measured once."),
        Repeats::All(count) => ngettext_f(
            "The median of {count} repeat, not the best one.",
            "The median of {count} repeats, not the best one.",
            plural(count),
            &[("count", &count.to_string())],
        ),
        Repeats::Finished => gettext("The median of the finished repeats, not the best one."),
    };
    (
        lead,
        gettext(
            "The bar has the same scale for every drive: each sixth of the tile is ten times the speed, so a little longer can be a lot faster.",
        ),
    )
}

/// What a folder behind a service of the system means for the values of the grid.
pub(crate) fn grid_indirect() -> String {
    gettext(
        "This folder is reached indirectly, which makes small pieces much slower than the drive is.",
    )
}

pub(crate) fn grid_processor() -> String {
    gettext("Where the processor was the limit, the drive can probably do more.")
}

pub(crate) fn grid_varied() -> String {
    gettext("Where the repeats varied a lot, only very large differences can be seen.")
}

pub(crate) fn grid_activity() -> String {
    gettext("Values measured while other programs used the drive are probably too low.")
}

pub(crate) fn grid_btrfs() -> String {
    gettext(
        "The large number and the bar are what the drive can do. Below them is what normal files get on Btrfs.",
    )
}

/// After a failure, when something was measured before it.
pub(crate) fn values_below() -> String {
    gettext("The values measured before are below.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_figure_is_one_sentence() {
        let speed = with_unit("3,325");
        assert_eq!(speed, "3,325 MB/s");
        assert_eq!(
            figure_sentence("Reading", &speed, &[String::new()]),
            "Reading: 3,325 MB/s."
        );
        let below = [
            "From 3,285 to 3,365 in 5 repeats".to_owned(),
            normal_files_on_btrfs("3,100"),
            mark(Mark::NotVerified),
        ];
        assert_eq!(
            figure_sentence("Reading", &speed, &below),
            format!(
                "Reading: 3,325 MB/s. From 3,285 to 3,365 in 5 repeats. Normal files on Btrfs: 3,100 MB/s. {}.",
                mark(Mark::NotVerified)
            )
        );
    }
}
