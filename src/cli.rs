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

//
// From src/cli/mod.rs of Cautes at f5f54ab, adapted.

//! The command line (docs/architecture.md, "The command line"): the commands taken before the harness
//! and GTK, in every build. What they print as text is translated; what they print as JSON is not.

mod history;
pub(crate) mod options;
mod places;
mod printer;
mod report;
mod run;
#[cfg(test)]
mod tests;

use std::{
    ffi::OsString,
    io::{self, Write as _},
};

#[cfg(test)]
pub(crate) use self::{
    history::printed,
    options::Options,
    run::{last_line_of_json, start_on},
};
use crate::{config, words::cli as words};

/// The exit statuses, those of Cautes.
mod status {
    /// Done: every step of the test ran.
    pub(super) const SUCCESS: u8 = 0;
    /// Something went wrong.
    pub(super) const ERROR: u8 = 1;
    /// The test failed.
    pub(super) const FAILED: u8 = 2;
    /// The test was stopped, or reached the limit of `--limit` before its last step.
    pub(super) const ENDED_EARLY: u8 = 3;
    /// The test was refused: another one runs, or it cannot run in that place.
    pub(super) const REFUSED: u8 = 4;
    /// The results were not recorded.
    pub(super) const NOT_SAVED: u8 = 5;
    /// The command line is wrong (`EX_USAGE`).
    pub(super) const USAGE: u8 = 64;
}

/// A command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    /// `podokes run`.
    Run,
    /// `podokes places`.
    Places,
    /// `podokes history`.
    History,
    /// `podokes export`.
    Export,
    /// `podokes report`.
    Report,
    /// `podokes help`.
    Help,
}

impl Command {
    /// Every command, in the order the help lists them.
    const ALL: [Self; 6] = [
        Self::Run,
        Self::Places,
        Self::History,
        Self::Export,
        Self::Report,
        Self::Help,
    ];

    /// Its name on the command line.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Places => "places",
            Self::History => "history",
            Self::Export => "export",
            Self::Report => "report",
            Self::Help => "help",
        }
    }

    fn of(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.name() == name)
    }

    fn help(self) -> String {
        match self {
            Self::Run => words::help_of_run(config::APP_ID),
            Self::Places => words::help_of_places(config::APP_ID),
            Self::History => words::help_of_history(config::APP_ID),
            Self::Export => words::help_of_export(config::APP_ID),
            Self::Report => words::help_of_report(config::APP_ID),
            Self::Help => words::help(),
        }
    }
}

/// What a command that runs no test says.
#[derive(Debug, PartialEq, Eq)]
struct Told {
    /// What goes to standard output, as it is.
    text: String,
    /// What goes to standard error, a line for each.
    said: Vec<String>,
    status: u8,
}

impl Told {
    /// That something went wrong, and `message`, which says what.
    fn error(message: String) -> Self {
        Self {
            text: String::new(),
            said: vec![message],
            status: status::ERROR,
        }
    }
}

/// Runs the command that `arguments` start with and gives the exit status; `None` when they start with
/// none, and the application goes on.
pub(crate) fn run(arguments: impl IntoIterator<Item = OsString>) -> Option<u8> {
    let mut arguments = arguments.into_iter();
    let command = Command::of(arguments.next()?.to_str()?)?;
    // The name of a file can be any bytes.
    let given: Vec<OsString> = arguments.collect();
    let arguments: Vec<String> = given
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let asks_help = arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h");
    Some(match (command, arguments.as_slice()) {
        (Command::Help, []) => print(&command.help()),
        (Command::Help, [name]) => match Command::of(name) {
            Some(of) => print(&of.help()),
            None if asks_help => print(&command.help()),
            None => usage_error(command, &words::unknown(name)),
        },
        (Command::Help, [_, extra, ..]) => usage_error(command, &words::unknown(extra)),
        (command, _) if asks_help => print(&command.help()),
        (Command::Run, arguments) => run::run(arguments),
        (Command::Places, arguments) => places::run(arguments),
        (Command::History, arguments) => history::run(command, history::parse_history(arguments)),
        (Command::Export, arguments) => history::run(command, history::parse_export(arguments)),
        (Command::Report, _) => report::run(&given),
    })
}

fn print(text: &str) -> u8 {
    if write_out(&format!("{text}\n")) {
        status::SUCCESS
    } else {
        status::ERROR
    }
}

/// Writes `text` to standard output, and gives whether that took all of it.
fn write_out(text: &str) -> bool {
    let mut stdout = io::stdout().lock();
    let written = stdout.write_all(text.as_bytes());
    written.and_then(|()| stdout.flush()).is_ok()
}

/// Says what `command` has `told`, and gives its exit status.
fn tell(command: Command, told: &Told) -> u8 {
    let has_written = write_out(&told.text);
    for message in &told.said {
        complain(command, message);
    }
    if has_written {
        told.status
    } else {
        status::ERROR
    }
}

fn complain(command: Command, message: &str) {
    // Standard error that does not take it has nowhere else to go.
    let _ = writeln!(io::stderr(), "podokes {}: {message}", command.name());
}

fn usage_error(command: Command, message: &str) -> u8 {
    complain(
        command,
        &format!("{message}\n{}", words::try_help(command.name())),
    );
    status::USAGE
}
