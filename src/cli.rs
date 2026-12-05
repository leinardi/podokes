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

pub(crate) mod options;
mod printer;
mod run;

use std::{
    ffi::OsString,
    io::{self, Write as _},
};

#[cfg(test)]
pub(crate) use self::{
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
    /// `podokes help`.
    Help,
}

impl Command {
    /// Every command, in the order the help lists them.
    const ALL: [Self; 2] = [Self::Run, Self::Help];

    /// Its name on the command line.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Run => "run",
            Self::Help => "help",
        }
    }

    fn of(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|command| command.name() == name)
    }
}

/// Runs the command that `arguments` start with and gives the exit status; `None` when they start with
/// none, and the application goes on.
pub(crate) fn run(arguments: impl IntoIterator<Item = OsString>) -> Option<u8> {
    let mut arguments = arguments
        .into_iter()
        .map(|argument| argument.to_string_lossy().into_owned());
    let command = Command::of(&arguments.next()?)?;
    let arguments: Vec<String> = arguments.collect();
    let asks_help = arguments
        .iter()
        .any(|argument| argument == "--help" || argument == "-h");
    Some(match (command, arguments.as_slice()) {
        (Command::Run, _) if asks_help => print(&words::help_of_run(config::APP_ID)),
        (Command::Run, arguments) => run::run(arguments),
        (Command::Help, []) => print(&words::help()),
        (Command::Help, [name]) => match Command::of(name) {
            Some(Command::Run) => print(&words::help_of_run(config::APP_ID)),
            Some(Command::Help) => print(&words::help()),
            None if asks_help => print(&words::help()),
            None => usage_error(Command::Help, &words::unknown(name)),
        },
        (Command::Help, [_, extra, ..]) => usage_error(Command::Help, &words::unknown(extra)),
    })
}

fn print(text: &str) -> u8 {
    let mut stdout = io::stdout().lock();
    match writeln!(stdout, "{text}").and_then(|()| stdout.flush()) {
        Ok(()) => status::SUCCESS,
        Err(_) => status::ERROR,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_command_is_taken() {
        let run = |arguments: &[&str]| run(arguments.iter().map(OsString::from));
        assert_eq!(run(&[]), None);
        assert_eq!(run(&["--gapplication-service"]), None);
        assert_eq!(run(&["harness", "clean"]), None);
        assert_eq!(run(&["help"]), Some(status::SUCCESS));
        assert_eq!(run(&["help", "run"]), Some(status::SUCCESS));
        assert_eq!(run(&["run", "quick", "--help"]), Some(status::SUCCESS));
        assert_eq!(run(&["help", "other"]), Some(status::USAGE));
        assert_eq!(run(&["run", "other"]), Some(status::USAGE));
    }
}
