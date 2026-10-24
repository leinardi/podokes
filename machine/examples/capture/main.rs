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
// From machine/examples/capture/main.rs of Cautes at f5f54ab, adapted.

//! Captures this machine, without private values.
//!
//! - `capture <out-dir>` writes the redacted recording of what the readers read and its snapshot, and
//!   publishes them as `<out-dir>` only once they hold no private value and replay to that snapshot.
//! - `capture --snapshot` prints the snapshot as JSON, after the same checks.
//!
//! Options of both:
//!
//! - `--own-storage PATH`: where the application keeps its data; the default is where Podokes would.
//! - `--login NAME`: a further login name to leave out, with its home directory. That of the user who
//!   runs the tool, also through `sudo`, is known.
//! - `--private-list FILE`: further private values to look for, one on each line.
//!
//! Any failure exits with 1 and leaves nothing behind. It needs no GTK, so a static build (`make
//! machine-capture`) runs on any x86-64 Linux.

mod publish;

use std::{
    env, fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use machine::{Snapshot, capture::Source};

const USAGE: &str = "usage: capture (<out-dir> | --snapshot) [--own-storage PATH] \
                     [--login NAME] [--private-list FILE]";

/// What to do with the capture.
enum Output {
    Directory(String),
    Snapshot,
}

struct Arguments {
    output: Output,
    own_storage: Option<String>,
    login: Option<String>,
    private_list: Option<String>,
}

fn main() -> ExitCode {
    match run(env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // Nothing more can be reported if standard error is gone.
            let _ = writeln!(io::stderr().lock(), "capture: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: impl Iterator<Item = String>) -> Result<(), String> {
    let arguments = parse(arguments)?;
    let own_storage = arguments
        .own_storage
        .or_else(default_storage)
        .ok_or("neither XDG_DATA_HOME nor HOME is set: give --own-storage")?;
    let mut source = Source::new("/", own_storage);
    let logins = ["USER", "LOGNAME", "SUDO_USER", "DOAS_USER"].map(|name| env::var(name).ok());
    for login in logins.into_iter().chain([arguments.login]).flatten() {
        source = source.with_login(&login);
    }
    if let Ok(home) = env::var("HOME") {
        source = source.with_home(&home);
    }
    // The administrator's name is nobody's: a drive mounted by a user would still give theirs.
    if source.identity().logins().next().is_none() {
        return Err("the login name is unknown, so it could not be left out: give --login".into());
    }
    if let Some(path) = arguments.private_list {
        let list = fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
        source = source.with_private_list(list);
    }
    match arguments.output {
        Output::Directory(directory) => {
            publish::capture(&source, Path::new(&directory), Snapshot::read)
                .map_err(|error| error.to_string())
        }
        Output::Snapshot => {
            let snapshot =
                publish::snapshot(&source, Snapshot::read).map_err(|error| error.to_string())?;
            io::stdout()
                .lock()
                .write_all(snapshot.as_bytes())
                .map_err(|error| error.to_string())
        }
    }
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut output = None;
    let mut own_storage = None;
    let mut login = None;
    let mut private_list = None;
    while let Some(argument) = arguments.next() {
        let slot = match argument.as_str() {
            "--own-storage" => &mut own_storage,
            "--login" => &mut login,
            "--private-list" => &mut private_list,
            "--snapshot" if output.is_none() => {
                output = Some(Output::Snapshot);
                continue;
            }
            directory if output.is_none() && !directory.starts_with('-') => {
                output = Some(Output::Directory(argument));
                continue;
            }
            _ => return Err(USAGE.to_owned()),
        };
        *slot = Some(arguments.next().ok_or(USAGE)?);
    }
    Ok(Arguments {
        output: output.ok_or(USAGE)?,
        own_storage,
        login,
        private_list,
    })
}

/// Where Podokes keeps its data.
fn default_storage() -> Option<String> {
    let data = env::var("XDG_DATA_HOME")
        .ok()
        .filter(|data| data.starts_with('/'))
        .or_else(|| Some(format!("{}/.local/share", env::var("HOME").ok()?)))?;
    Some(format!("{data}/podokes"))
}
