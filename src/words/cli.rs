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

//! What the commands print besides the words of a run: the help, and what is wrong with the options.

use bench::{file::RunId, test::SustainedWriteError};
use gettextrs::gettext;
use machine::places::Place;

use super::{format::printable, report};
use crate::i18n::gettext_f;

/// The width of the first column of a help.
const OPTIONS: usize = 26;

/// `podokes help`.
pub(crate) fn help() -> String {
    let lines = [
        format!("{} podokes [COMMAND] [OPTIONS]", gettext("Usage:")),
        String::new(),
        gettext("Without a command, Podokes opens its window."),
        String::new(),
        gettext("Commands:"),
        line("run", &gettext("Run a test in the terminal")),
        line(
            "places",
            &gettext("List the places, and which tests can run there"),
        ),
        line(
            "history",
            &gettext("List the results, or print one as text"),
        ),
        line("export", &gettext("Print a result as JSON or CSV")),
        line("report", &gettext("Save a support report")),
        line("help", &gettext("Show this help, or that of a command")),
    ];
    lines.join("\n")
}

/// `podokes help run`, for the application `id`.
pub(crate) fn help_of_run(id: &str) -> String {
    let lines = [
        format!("{} podokes run TEST [OPTIONS]", gettext("Usage:")),
        String::new(),
        gettext(
            "Runs a test as the window does and records it in the history. Ctrl+C stops it and keeps what was measured.",
        ),
        String::new(),
        gettext("Tests:"),
        line(
            "quick",
            &gettext("Large files and small pieces, read and written"),
        ),
        line("block-sizes", &gettext("The speed at 13 block sizes")),
        line(
            "sustained-write",
            &gettext("One long write, to see whether the drive slows down"),
        ),
        String::new(),
        gettext("Options of every test:"),
        line(
            "--place PATH",
            &gettext(
                "Where to test: the folder a drive is mounted at (default: Podokes’s own storage)",
            ),
        ),
        line(
            "--limit SIZE,TIME",
            &gettext("The most the whole test writes and the longest it takes, as 4GiB,30s"),
        ),
        line("--json", &gettext("Print lines of JSON instead of text")),
        String::new(),
        gettext("Options of quick:"),
        line(
            "--file-size SIZE",
            &gettext("automatic, 64MiB, 256MiB, 1GiB or 4GiB"),
        ),
        line("--rounds N", &gettext("How often to measure: 1 to 9")),
        line("--reading-only", &gettext("Do not measure writing")),
        line(
            "--workload NAME",
            &gettext("Only large-many, large-one, small-many or small-one"),
        ),
        String::new(),
        gettext("Options of sustained-write:"),
        line(
            "--time TIME",
            &gettext("The longest it writes: 1m to 4h (default: 2m)"),
        ),
        line(
            "--amount SIZE",
            &gettext("The most it writes: a size as 50GiB, or a share of the capacity as 10%"),
        ),
        String::new(),
        with_flatpak(id, "run TEST [OPTIONS]"),
    ];
    lines.join("\n")
}

/// `podokes help places`, for the application `id`.
pub(crate) fn help_of_places(id: &str) -> String {
    let lines = [
        format!("{} podokes places [--json]", gettext("Usage:")),
        String::new(),
        gettext(
            "Lists the places with their drives, and for each test whether it can run there with the usual settings, or why not.",
        ),
        String::new(),
        gettext("Options:"),
        line("--json", &gettext("Print JSON instead of text")),
        String::new(),
        with_flatpak(id, "places [--json]"),
    ];
    lines.join("\n")
}

/// `podokes help history`, for the application `id`.
pub(crate) fn help_of_history(id: &str) -> String {
    let lines = [
        format!("{} podokes history [--json]", gettext("Usage:")),
        "       podokes history ID [--note]".to_owned(),
        String::new(),
        gettext(
            "Lists the results, the newest first, with their notes; or prints one of them as the text for forums.",
        ),
        model_is_shared(),
        String::new(),
        gettext("Options:"),
        line("--json", &gettext("Print the list as JSON")),
        line("--note", &note_is_shared()),
        String::new(),
        id_can_be_short(),
        String::new(),
        with_flatpak(id, "history [ID]"),
    ];
    lines.join("\n")
}

/// `podokes help export`, for the application `id`.
pub(crate) fn help_of_export(id: &str) -> String {
    let lines = [
        format!("{} podokes export ID [--csv] [--note]", gettext("Usage:")),
        String::new(),
        gettext("Prints a result as the file that “Share Result” saves."),
        model_is_shared(),
        String::new(),
        gettext("Options:"),
        line("--csv", &gettext("Print CSV instead of JSON")),
        line("--note", &note_is_shared()),
        String::new(),
        id_can_be_short(),
        String::new(),
        with_flatpak(id, "export ID > result.json"),
    ];
    lines.join("\n")
}

/// `podokes help report`, for the application `id`.
pub(crate) fn help_of_report(id: &str) -> String {
    let lines = [
        format!("{} podokes report [-o FILE]", gettext("Usage:")),
        String::new(),
        gettext(
            "Saves a support report, which helps the developer when Podokes misbehaves. Podokes sends nothing by itself.",
        ),
        report::left_out(),
        String::new(),
        gettext("Options:"),
        line(
            "-o FILE",
            &gettext(
                "Where to save it; a file that is there is replaced (default: the current folder)",
            ),
        ),
        String::new(),
        gettext(
            "With Flatpak, FILE has to be below /media, /run/media or /mnt, or in the folder of Podokes’s data, which is the default there. The command says where the report is.",
        ),
        String::new(),
        with_flatpak(id, "report"),
    ];
    lines.join("\n")
}

/// How a command is given to the Flatpak `id`.
fn with_flatpak(id: &str, command: &str) -> String {
    format!(
        "{}\n  flatpak run {id} {command}",
        gettext("With Flatpak, the command is:")
    )
}

fn model_is_shared() -> String {
    gettext("The drive’s model is shared as the drive reports it.")
}

fn note_is_shared() -> String {
    gettext("Include the note. The note is shared as you wrote it.")
}

fn id_can_be_short() -> String {
    gettext(
        "ID is that of a result in the list. Its first 8 digits are enough, unless another result has them too.",
    )
}

fn line(name: &str, what: &str) -> String {
    format!("  {name:<OPTIONS$}{what}")
}

/// Where to find help.
pub(crate) fn try_help(command: &str) -> String {
    gettext_f(
        "Try “{command}” for more.",
        &[("command", &format!("podokes help {command}"))],
    )
}

/// An argument that means nothing.
pub(crate) fn unknown(argument: &str) -> String {
    gettext_f(
        "“{argument}” is not known.",
        &[("argument", &printable(argument))],
    )
}

/// No test was named.
pub(crate) fn test_missing() -> String {
    gettext("Name a test: quick, block-sizes or sustained-write.")
}

/// An option without its value.
pub(crate) fn value_missing(option: &str) -> String {
    gettext_f("{option} needs a value.", &[("option", &printable(option))])
}

/// An option with a value it does not take.
pub(crate) fn value_wrong(option: &str, value: &str) -> String {
    gettext_f(
        "{option} does not take “{value}”.",
        &[("option", &printable(option)), ("value", &printable(value))],
    )
}

/// An option of another test.
pub(crate) fn not_for(option: &str, test: &str) -> String {
    gettext_f(
        "{option} is not an option of {test}.",
        &[("option", &printable(option)), ("test", test)],
    )
}

/// The limits of a sustained write that cannot be.
pub(crate) fn sustained_write(error: SustainedWriteError) -> String {
    match error {
        SustainedWriteError::Time => gettext("The time has to be from 1 minute to 4 hours."),
        SustainedWriteError::Share => {
            gettext("The share of the capacity has to be from 1 to 90 percent.")
        }
        SustainedWriteError::Amount => gettext("The amount has to be at least 1 MiB."),
    }
}

/// A path that is no place.
pub(crate) fn no_such_place(path: &str, places: &[Place]) -> String {
    let places: Vec<String> = places.iter().map(|place| printable(&place.path)).collect();
    gettext_f(
        "“{path}” is not a place Podokes can test. The places are:",
        &[("path", &printable(path))],
    ) + "\n  "
        + &places.join("\n  ")
}

/// The places cannot be read.
pub(crate) fn no_places(reason: &str) -> String {
    gettext_f(
        "The places to test cannot be read: {reason}.",
        &[("reason", &printable(reason))],
    )
}

/// Which tests can run in a place, and for the others why not: a line for each, or one for all where they say the same.
pub(crate) fn tests(reasons: &[Option<String>; 3]) -> Vec<String> {
    let [first, others @ ..] = reasons;
    if others.iter().all(|other| other == first) {
        return vec![match first {
            None => gettext("Every test can run here."),
            Some(reason) => gettext_f("No test can run here: {reason}", &[("reason", reason)]),
        }];
    }
    [
        gettext("Quick Test"),
        gettext("Block Sizes"),
        gettext("Sustained Write"),
    ]
    .iter()
    .zip(reasons)
    .map(|(test, reason)| match reason {
        None => gettext_f("{test}: can run here.", &[("test", test)]),
        Some(reason) => gettext_f(
            // Translators: why a test cannot run in a place, for example "Sustained Write: A sustained write can’t be…".
            "{test}: {reason}",
            &[("test", test), ("reason", reason)],
        ),
    })
    .collect()
}

/// No result was named.
pub(crate) fn result_missing() -> String {
    gettext("Name a result by its ID, which “podokes history” lists.")
}

/// An argument that cannot be the ID of a result.
pub(crate) fn no_id(argument: &str) -> String {
    gettext_f(
        "“{argument}” is not the ID of a result: that has at least 8 digits, 0 to 9 and a to f.",
        &[("argument", &printable(argument))],
    )
}

/// No result has an ID that begins so.
pub(crate) fn no_such_result(digits: &str) -> String {
    gettext_f(
        "There is no result with the ID “{id}”.",
        &[("id", &printable(digits))],
    )
}

/// More than one result has an ID that begins so: these.
pub(crate) fn several_results(digits: &str, found: &[RunId]) -> String {
    let found: Vec<&str> = found.iter().map(RunId::as_str).collect();
    gettext_f(
        "More than one result has an ID that begins with “{id}”:",
        &[("id", &printable(digits))],
    ) + "\n  "
        + &found.join("\n  ")
}

/// The test of a result still runs.
pub(crate) fn still_runs() -> String {
    gettext("This test still runs. Try again when it has ended.")
}

/// A test that ended without a value.
pub(crate) fn nothing_measured() -> String {
    gettext("This test ended before it had measured anything, so there is nothing to share.")
}

/// A note was asked for, and there is none.
pub(crate) fn no_note() -> String {
    gettext("This result has no note.")
}

/// The records cannot be read.
pub(crate) fn no_history(reason: &str) -> String {
    gettext_f(
        "The history cannot be read: {reason}.",
        &[("reason", &printable(reason))],
    )
}

/// What must not disturb a test has to wait.
pub(crate) fn busy() -> String {
    gettext("Not while a test runs, or while Podokes is still saving. Try again when that is over.")
}

/// A file that would be gone with the sandbox. `data` is the folder of the application.
pub(crate) fn only_in_the_sandbox(file: &str, data: &str) -> String {
    gettext_f(
        "“{file}” is not saved: with Flatpak, a report can only be saved in a folder that is there, below /media, /run/media, /mnt or {data}.",
        &[("file", file), ("data", data)],
    )
}

/// A file that could not be written.
pub(crate) fn not_written(file: &str, reason: &str) -> String {
    gettext_f(
        "“{file}” could not be written: {reason}.",
        &[("file", file), ("reason", &printable(reason))],
    )
}

/// Lines that standard output was too slow for.
pub(crate) fn lines_dropped(count: u64) -> String {
    gettext_f(
        "Lines left out because the output was too slow: {count}",
        &[("count", &count.to_string())],
    )
}
