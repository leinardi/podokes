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

use bench::test::SustainedWriteError;
use gettextrs::gettext;
use machine::places::Place;

use super::format::printable;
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
        gettext("With Flatpak, the command is:"),
        format!("  flatpak run {id} run TEST [OPTIONS]"),
    ];
    lines.join("\n")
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

/// Lines that standard output was too slow for.
pub(crate) fn lines_dropped(count: u64) -> String {
    gettext_f(
        "Lines left out because the output was too slow: {count}",
        &[("count", &count.to_string())],
    )
}
