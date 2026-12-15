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

// From src/report.rs of Cautes at 474500f, adapted.

//! The support report (docs/architecture.md, "The support report"): an archive that helps to find out why Podokes
//! misbehaves. It is made off the main thread, of structured data alone, and it is given only when every file of it was
//! searched for what identifies the computer and its user.
//!
//! - `README.txt`: the [`summary`], what each file is, and the rules.
//! - `recording/`: what Podokes reads of the machine, by [`machine::capture`], which replaces what is private and checks
//!   that nothing of it is left.
//! - `log.txt`: the diagnostics of [`crate::log`], which has no free text.
//! - `results/result-<n>.json`: the last [`RUNS`] results as they are [shared](crate::share), without notes.

mod archive;
mod summary;
#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, fmt::Write as _, io, path::Path, sync::Arc};

use bench::{file::RunId, fio::VersionError, schedule::FioVersion};
use machine::{
    Root, Snapshot,
    capture::{CheckError, Source},
    recording::{self, Recording},
};

use crate::{
    config, demo, history,
    log::{self, NoReport, Ring},
    paths::Paths,
    place_entry::{PlaceEntry, entries},
    run_worker::Bench,
    share::{
        self, Shared,
        json::json,
        model::{Computer, User},
    },
    words::place::iso_day,
};

/// How many results a report has: the last ones.
pub(crate) const RUNS: usize = 5;
/// The largest archive that is given: GitHub takes files of up to 25 MB.
const MAX_SIZE: usize = 20 << 20;
/// The folder of the recording in the archive, and its snapshot there.
const RECORDING: &str = "recording";
const SNAPSHOT: &str = "recording/snapshot.json";

/// What a report is made of.
#[derive(Debug)]
pub(crate) struct Request {
    /// The computer.
    pub(crate) root: Root,
    /// The computer as it is recorded. None for the one of the demo, which is no folder.
    pub(crate) source: Option<Source>,
    pub(crate) user: User,
    pub(crate) paths: Paths,
    /// The version of Podokes.
    pub(crate) version: &'static str,
    pub(crate) fio: Result<FioVersion, VersionError>,
    /// The last results, the newest first.
    pub(crate) results: Vec<RunId>,
    /// When it is made, in milliseconds since 1970.
    pub(crate) now_ms: u64,
    pub(crate) ring: Arc<Ring>,
}

impl Request {
    /// That of this computer, with the fio of `bench`. It reads files and starts fio.
    pub(crate) fn live(bench: &Bench, paths: Paths, results: Vec<RunId>, now_ms: u64) -> Self {
        let user = User::live();
        let mut source =
            Source::new("/", paths.own_storage.to_string_lossy()).without_place_names();
        if let Some(login) = &user.login {
            source = source.with_login(login);
        }
        if let Some(home) = &user.home {
            source = source.with_home(home);
        }
        Self {
            root: bench.root.clone(),
            source: Some(source),
            user,
            paths,
            version: config::VERSION,
            fio: bench.fio.version(),
            results,
            now_ms,
            ring: log::ring(),
        }
    }

    /// That of the computer of the demo, `root`.
    pub(crate) fn of_demo(root: Root, paths: Paths, results: Vec<RunId>, now_ms: u64) -> Self {
        Self {
            root,
            source: None,
            user: User::default(),
            paths,
            version: demo::VERSION,
            fio: Ok(demo::FIO),
            results,
            now_ms,
            ring: log::ring(),
        }
    }
}

/// A report that can be saved.
#[derive(Debug)]
pub(crate) struct Report {
    /// The name that its file gets: `podokes-report-<date>.tar.gz`.
    pub(crate) name: String,
    pub(crate) bytes: Vec<u8>,
}

/// Why there is no report.
#[derive(Debug, thiserror::Error)]
pub(crate) enum ReportError {
    /// The name of the computer or of its user is not known, so it could not be found in a file.
    #[error("the name of the computer or of its user is not known")]
    NamesUnknown,
    /// What was read of the machine has something private in it, or does not replay.
    #[error("the recording of the computer is not clean")]
    Recording(#[source] CheckError),
    /// A file has something private in it: this one.
    #[error("{0} has something private in it")]
    PrivateValue(String),
    /// So many bytes are too many.
    #[error("the report has {0} bytes")]
    TooLarge(usize),
    #[error("the archive cannot be made: {0}")]
    Archive(#[from] io::Error),
}

impl From<&ReportError> for NoReport {
    fn from(error: &ReportError) -> Self {
        match error {
            ReportError::NamesUnknown => Self::NamesUnknown,
            ReportError::Recording(_) => Self::Recording,
            ReportError::PrivateValue(_) => Self::PrivateValue,
            ReportError::TooLarge(_) => Self::TooLarge,
            ReportError::Archive(_) => Self::Files,
        }
    }
}

/// What is known for a report.
struct Known {
    computer: Computer,
    entries: Vec<PlaceEntry>,
    results: Vec<Shared>,
}

impl Known {
    fn read(request: &Request) -> Self {
        let (root, paths) = (&request.root, &request.paths);
        let computer = Computer::read_for(&request.user, root, &paths.data);
        let snapshot = Snapshot::read(root, &paths.own_storage.to_string_lossy());
        let results = request.results.iter().take(RUNS);
        let results = results.filter_map(|id| {
            let loaded = history::load(paths, id)?;
            Shared::of(&loaded, &computer)
        });
        Self {
            results: results.collect(),
            entries: entries(root, &snapshot, None),
            computer,
        }
    }
}

/// The files of the report, continuation lines indented.
const CONTENTS: &str = "- README.txt: this file.
- recording/: what Podokes reads of the computer to know its places and drives: files of
  /proc, /sys and /run/udev, listed in recording.json, and what it makes of them in
  snapshot.json.
- log.txt: what happened since Podokes was started: names of events, counts, times and
  kinds, never a path, a name or a message. A test that could not start is only there.
- results/: the last results, the newest first: settings, values and how each ended.
";

/// What the files have and have not, continuation lines indented.
const RULES: &str =
    "- The recording has no serial number, no UUID, and no name of the computer, its user, a
  place, a folder, a volume or a server: each is replaced by a placeholder, the same one
  wherever it was. The names of logical volumes stay.
- A result is written field by field, without its note, its place and its ID.
- The model of a drive is what the drive reports. It is \"Drive\" where a private name was
  found in it, or where not everything could be read that it is compared with. The
  recording keeps the model also where the only name in it is that of a volume.
";

/// The `README.txt` of a report of the files `names`.
fn readme(request: &Request, known: &Known, has_recording: bool) -> String {
    let mut text = format!(
        "Podokes support report\n\n{}\n",
        summary::text(request, known)
    );
    if let Some(made) = share::started(request.now_ms) {
        // Writing into a string cannot fail.
        let _ = writeln!(text, "Made: {made}\n");
    }
    let _ = write!(text, "The files:\n\n{CONTENTS}\nThe rules:\n\n{RULES}");
    let _ = writeln!(
        text,
        "- Every file was searched for the {} serial numbers, other identifiers and home folders that\n  are known of this computer. The names of the computer, its user, its servers, its\n  datasets and its packages can be ordinary words. They were looked for in the recording, and in\n  the other files in each text that Podokes did not write itself, such as the model of a drive.\n  The distribution keeps its own name.\n- Files that may have more of all these and could not be read: {}.",
        known.computer.identifiers(),
        known.computer.unread()
    );
    if !has_recording {
        text.push_str(
            "\nThis is the demo: its computer is made up, and there is no recording of it.\n",
        );
    }
    text
}

/// What Podokes reads of the machine, as the files of the archive. They are read back from there and checked.
fn record(source: &Source) -> Result<Vec<(String, Vec<u8>)>, CheckError> {
    let folder = Path::new(RECORDING);
    let capture = source.record(Snapshot::read)?;
    let manifest = capture.recording.manifest_json().into_bytes();
    let mut files = BTreeMap::new();
    for file in capture.recording.files() {
        let location = file.location(folder).ok_or(CheckError::NotWritten)?;
        files.insert(location, file.contents.to_vec());
    }
    let read_back = Recording::read_from(folder, &manifest, |path| {
        let contents = files.get(path).cloned();
        contents.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
    });
    let read_back = read_back.map_err(|_| CheckError::NotWritten)?;
    capture.check(read_back, Snapshot::read)?;
    let named = files
        .into_iter()
        .map(|(path, contents)| (path.to_string_lossy().into_owned(), contents));
    let mut all = vec![
        (format!("{RECORDING}/{}", recording::MANIFEST), manifest),
        (SNAPSHOT.to_owned(), capture.snapshot.into_bytes()),
    ];
    all.extend(named);
    Ok(all)
}

/// Says in the log where the recording is not clean, but not what was found there.
fn log_findings(error: &CheckError) {
    if let CheckError::Findings(findings) = error {
        for finding in findings {
            tracing::error!("{} has something private in it", finding.place);
        }
    } else {
        tracing::error!("{error}");
    }
}

/// Whether every one of `files` is without what identifies `computer`.
fn search(files: &[(String, Vec<u8>)], computer: &Computer) -> Result<(), ReportError> {
    for (path, contents) in files {
        if computer.is_identified_in(path.as_bytes()) {
            return Err(ReportError::PrivateValue("The name of a file".to_owned()));
        }
        if computer.is_identified_in(contents) {
            return Err(ReportError::PrivateValue(path.clone()));
        }
    }
    Ok(())
}

/// The summary of the report of `request`. It reads files, so it is not called on the main thread.
pub(crate) fn preview(request: &Request) -> String {
    summary::text(request, &Known::read(request))
}

/// Makes the report of `request`. It reads files, so it is not called on the main thread.
///
/// # Errors
///
/// Why there is none.
pub(crate) fn build(request: &Request) -> Result<Report, ReportError> {
    let known = Known::read(request);
    if !known.computer.knows_names() {
        return Err(ReportError::NamesUnknown);
    }
    let readme = readme(request, &known, request.source.is_some());
    let mut files = vec![
        ("README.txt".to_owned(), readme.into_bytes()),
        ("log.txt".to_owned(), request.ring.text().into_bytes()),
    ];
    for (index, shared) in known.results.iter().enumerate() {
        let name = format!("results/result-{}.json", index + 1);
        files.push((name, json(shared, None).into_bytes()));
    }
    if let Some(source) = &request.source {
        let recording = record(source).map_err(|error| {
            log_findings(&error);
            ReportError::Recording(error)
        })?;
        files.extend(recording);
    }
    search(&files, &known.computer)?;
    let name = match iso_day(request.now_ms) {
        Some(day) => format!("podokes-report-{day}"),
        None => "podokes-report".to_owned(),
    };
    let bytes = archive::tar_gz(&name, &files, request.now_ms / 1_000)?;
    if bytes.len() > MAX_SIZE {
        return Err(ReportError::TooLarge(bytes.len()));
    }
    Ok(Report {
        name: format!("{name}.tar.gz"),
        bytes,
    })
}
