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

// From src/cli/report.rs of Cautes at 474500f, adapted.

//! `podokes report`: the support report of [`crate::report`], saved as a file. While a test runs nothing is read and
//! nothing is written, and as long as the report is made no test starts.

use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use bench::{
    file::RunId,
    lock::{HistoryLock, HistoryLockError},
    time::{Clock as _, SystemClock},
};

use super::{Command, Told, status};
use crate::{
    history::History,
    history_worker::write_file,
    paths::Paths,
    report::{self, RUNS, Report, Request},
    run_worker::Bench,
    words::{cli as words, format::printable, report as report_words, share},
};

/// How the name of a report ends.
const ENDING: &str = ".tar.gz";
/// The folders of the system that the sandbox shares, as in the manifest of the Flatpak.
const SHARED: [&str; 3] = ["/media", "/run/media", "/mnt"];

/// The file that `arguments` name, if they do. Its name can be any bytes.
///
/// # Errors
///
/// What is wrong with them, translated.
pub(super) fn parse(arguments: &[OsString]) -> Result<Option<PathBuf>, String> {
    let unknown = |argument: &OsString| words::unknown(&argument.to_string_lossy());
    match arguments {
        [] => Ok(None),
        [option, rest @ ..] if option == "-o" => match rest {
            [file] if !file.is_empty() => Ok(Some(PathBuf::from(file))),
            [] | [_] => Err(words::value_missing("-o")),
            [_, extra, ..] => Err(unknown(extra)),
        },
        [other, ..] => Err(unknown(other)),
    }
}

/// Runs `podokes report` with `arguments` and gives the exit status.
pub(super) fn run(arguments: &[OsString]) -> u8 {
    let file = match parse(arguments) {
        Ok(file) => file,
        Err(message) => return super::usage_error(Command::Report, &message),
    };
    let (bench, paths) = (Bench::live(), Paths::live());
    let is_flatpak = bench.root.is_flatpak();
    let destination = match file {
        Some(file) if is_flatpak && !outlives_the_sandbox(&file, &paths.data) => {
            let told = Told::error(words::only_in_the_sandbox(
                &shown(&file),
                &shown(&paths.data),
            ));
            return super::tell(Command::Report, &told);
        }
        Some(file) => Destination::File(file),
        // This one has the same path outside of the sandbox.
        None if is_flatpak => Destination::Folder(paths.data.clone()),
        None => Destination::Folder(PathBuf::new()),
    };
    let now_ms = SystemClock::new().unix_ms();
    let request = |results| Request::live(&bench, paths.clone(), results, now_ms);
    super::tell(
        Command::Report,
        &save(&paths, &destination, now_ms, request),
    )
}

/// Where the report goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Destination {
    /// Into this file, which is replaced if it is there.
    File(PathBuf),
    /// Into this folder, under its own name, which replaces nothing.
    Folder(PathBuf),
}

/// Whether `file` is still there when the sandbox has ended, and at the same path: in a folder that it shares, or in the
/// application's directory with `data`. Its `/tmp`, for one, is its own.
pub(super) fn outlives_the_sandbox(file: &Path, data: &Path) -> bool {
    let folder = file.parent().filter(|folder| *folder != Path::new(""));
    // Where a link or ".." leads is what counts. A folder that is not there takes no file.
    let Ok(folder) = fs::canonicalize(folder.unwrap_or(Path::new("."))) else {
        return false;
    };
    let data = fs::canonicalize(data).unwrap_or_else(|_| data.to_owned());
    SHARED.iter().any(|shared| folder.starts_with(shared)) || folder.starts_with(data)
}

/// `path`, as it can be shown.
fn shown(path: &Path) -> String {
    printable(&path.to_string_lossy())
}

/// Writes `report` to `destination`, and gives the file.
fn write(destination: &Destination, report: &Report) -> Result<PathBuf, (PathBuf, io::Error)> {
    let folder = match destination {
        Destination::File(file) => {
            return match write_file(file, &report.bytes) {
                Ok(()) => Ok(file.clone()),
                Err(error) => Err((file.clone(), error)),
            };
        }
        Destination::Folder(folder) => folder,
    };
    let stem = report.name.trim_end_matches(ENDING);
    let mut number = 1_u32;
    loop {
        let path = folder.join(if number == 1 {
            report.name.clone()
        } else {
            format!("{stem}-{number}{ENDING}")
        });
        // Another report of the same day stays.
        let written = File::create_new(&path).and_then(|mut file| {
            file.write_all(&report.bytes)
                .and_then(|()| file.sync_all())
                // Half a report is none.
                .inspect_err(|_| drop(fs::remove_file(&path)))
        });
        match written {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists && number < u32::MAX => {
                number += 1;
            }
            Err(error) => return Err((path, error)),
        }
    }
}

/// Makes the report of the `request` with the last results of `paths`, and saves it in `destination`.
pub(super) fn save(
    paths: &Paths,
    destination: &Destination,
    now_ms: u64,
    request: impl FnOnce(Vec<RunId>) -> Request,
) -> Told {
    let _lock = match HistoryLock::acquire(&paths.data) {
        Ok(lock) => lock,
        Err(HistoryLockError::Busy) => {
            return Told {
                status: status::REFUSED,
                ..Told::error(words::busy())
            };
        }
        Err(error @ HistoryLockError::Io { .. }) => {
            return Told::error(printable(&error.to_string()));
        }
    };
    let history = History::read(paths, &History::default(), now_ms);
    let results = history.runs().iter().take(RUNS);
    let results = results.map(|past| past.run.id.clone()).collect();
    let report = match report::build(&request(results)) {
        Ok(report) => report,
        Err(error) => {
            tracing::error!("There is no support report: {error}");
            return Told::error(report_words::refused(&error));
        }
    };
    match write(destination, &report) {
        Ok(path) => Told {
            text: format!("{}\n", share::saved(&shown(&path))),
            said: Vec::new(),
            status: status::SUCCESS,
        },
        Err((path, error)) => Told::error(words::not_written(&shown(&path), &error.to_string())),
    }
}
