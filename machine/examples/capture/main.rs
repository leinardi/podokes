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
//! - `capture --compare HOST SANDBOX --mapping FILE` compares two snapshots of this machine, one taken
//!   on it and one inside the Flatpak (`scripts/compare-machine.sh`), and prints what differs.
//!
//! Options:
//!
//! - `--mapping FILE`: the placeholders of an earlier snapshot, as JSON, `{}` for none. A
//!   capture continues them and writes them back. The file holds the private values themselves.
//! - `--required FILE`, for `--compare`: the places both snapshots must have, as a JSON list of
//!   objects with `mount_point` and either `uuid` or `file_system` and `source`, unredacted.
//! - `--own-storage PATH`: where the application keeps its data; the default is where Podokes would.
//! - `--login NAME`: a further login name to leave out, with its home directory. That of the user who
//!   runs the tool, also through `sudo`, is known.
//! - `--private-list FILE`: further private values to look for, one on each line.
//!
//! It exits with 0, for `--compare` when the snapshots are equal; with 1 when they differ and with 3 when
//! they have no place to compare. Any failure exits with 2 and leaves nothing behind. It needs no GTK, so a static build (`make
//! machine-capture`) runs on any x86-64 Linux.

mod publish;

use std::{
    env, fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};

use machine::{
    Snapshot,
    capture::{self, Source},
    compare::{self, Outcome, RequiredPlace},
    redact::{Mapping, Redactor},
};
use serde::de::DeserializeOwned;

const USAGE: &str = "usage: capture (<out-dir> | --snapshot | --compare HOST SANDBOX) \
                     [--mapping FILE] [--required FILE] [--own-storage PATH] [--login NAME] \
                     [--private-list FILE]";

/// The exit status when the snapshots differ.
const DIFFERENT: u8 = 1;
/// The exit status of any failure.
const FAILED: u8 = 2;
/// The exit status when there was nothing to compare.
const INCONCLUSIVE: u8 = 3;

/// What to do with the capture.
enum Output {
    Directory(String),
    Snapshot,
    Compare { host: String, sandbox: String },
}

struct Arguments {
    output: Output,
    own_storage: Option<String>,
    login: Option<String>,
    private_list: Option<String>,
    mapping: Option<String>,
    required: Option<String>,
}

fn main() -> ExitCode {
    match run(env::args().skip(1)) {
        Ok(status) => status,
        Err(message) => {
            // Nothing more can be reported if standard error is gone.
            let _ = writeln!(io::stderr().lock(), "capture: {message}");
            ExitCode::from(FAILED)
        }
    }
}

fn run(arguments: impl Iterator<Item = String>) -> Result<ExitCode, String> {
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
        source = source.with_private_list(read_text(&path)?);
    }
    let mapping: Mapping = match &arguments.mapping {
        Some(path) => read_json(path)?,
        None => Mapping::default(),
    };
    match arguments.output {
        Output::Directory(directory) => {
            let source = source.with_mapping(mapping);
            let capture = publish::capture(&source, Path::new(&directory), Snapshot::read)
                .map_err(|error| error.to_string())?;
            write_mapping(arguments.mapping.as_deref(), &capture.mapping)?;
        }
        Output::Snapshot => {
            let source = source.with_mapping(mapping);
            let capture =
                publish::snapshot(&source, Snapshot::read).map_err(|error| error.to_string())?;
            write_mapping(arguments.mapping.as_deref(), &capture.mapping)?;
            print(&capture.snapshot)?;
        }
        Output::Compare { host, sandbox } => {
            if arguments.mapping.is_none() {
                return Err("--compare needs the --mapping of the snapshots".to_owned());
            }
            let required: Vec<RequiredPlace> = match &arguments.required {
                Some(path) => read_json(path)?,
                None => Vec::new(),
            };
            let mut redactor = Redactor::new(source.identity(), mapping);
            redactor.learn_mapped();
            let required: Vec<RequiredPlace> = required
                .into_iter()
                .map(|place| place.redacted(&mut redactor))
                .collect();
            let comparison = compare::compare(&read_text(&host)?, &read_text(&sandbox)?, &required)
                .map_err(|error| error.to_string())?;
            print(&capture::to_json(&comparison).map_err(|error| error.to_string())?)?;
            return Ok(match comparison.outcome {
                Outcome::Equal => ExitCode::SUCCESS,
                Outcome::Different => ExitCode::from(DIFFERENT),
                Outcome::Inconclusive => ExitCode::from(INCONCLUSIVE),
            });
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Writes the mapping back into the file `path`, which is there and keeps its permissions.
fn write_mapping(path: Option<&str>, mapping: &Mapping) -> Result<(), String> {
    let Some(path) = path else {
        return Ok(());
    };
    let mapping = capture::to_json(mapping).map_err(|error| error.to_string())?;
    fs::write(path, mapping).map_err(|error| format!("{path}: {error}"))
}

fn print(text: &str) -> Result<(), String> {
    io::stdout()
        .lock()
        .write_all(text.as_bytes())
        .map_err(|error| error.to_string())
}

fn read_text(path: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))
}

/// The value in the JSON file `path`. An error says where it is and not what is there, which can be
/// private.
fn read_json<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    serde_json::from_str(&read_text(path)?).map_err(|error| {
        format!(
            "{path}: not of the expected form, line {} column {}",
            error.line(),
            error.column()
        )
    })
}

fn parse(mut arguments: impl Iterator<Item = String>) -> Result<Arguments, String> {
    let mut output = None;
    let mut own_storage = None;
    let mut login = None;
    let mut private_list = None;
    let mut mapping = None;
    let mut required = None;
    while let Some(argument) = arguments.next() {
        let slot = match argument.as_str() {
            "--own-storage" => &mut own_storage,
            "--login" => &mut login,
            "--private-list" => &mut private_list,
            "--mapping" => &mut mapping,
            "--required" => &mut required,
            "--snapshot" if output.is_none() => {
                output = Some(Output::Snapshot);
                continue;
            }
            "--compare" if output.is_none() => {
                output = Some(Output::Compare {
                    host: arguments.next().ok_or(USAGE)?,
                    sandbox: arguments.next().ok_or(USAGE)?,
                });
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
        mapping,
        required,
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
