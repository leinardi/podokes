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
// From machine/examples/capture/publish.rs of Cautes at f5f54ab, adapted.

//! A capture, published only once it is known to be clean.
//!
//! The recording and its snapshot are written into a staging directory beside the output, loaded back
//! and checked ([`machine::capture::Capture::check`]). Only then is the staging renamed to the output;
//! on any failure it is removed.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

use machine::{
    Root,
    capture::{Capture, CheckError, Source},
    recording::{self, LoadRecordingError, Recording},
};
use serde::Serialize;

/// The snapshot of a recording, beside its manifest.
pub const SNAPSHOT: &str = "snapshot.json";

/// Why nothing was published.
#[derive(Debug)]
pub enum CaptureError {
    /// The output directory exists already.
    Exists(PathBuf),
    /// A staging directory of an earlier capture is still there.
    StagingExists(PathBuf),
    /// The output has no parent directory or no name.
    InvalidOutput(PathBuf),
    /// Writing or renaming failed.
    Io {
        /// What was written.
        path: PathBuf,
        /// Why.
        source: io::Error,
    },
    /// The staging could not be loaded back.
    Load(LoadRecordingError),
    /// The capture did not pass its checks.
    Check(CheckError),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Exists(path) => write!(formatter, "{} exists already", path.display()),
            Self::StagingExists(path) => write!(
                formatter,
                "the staging directory {} of an earlier capture exists; remove it",
                path.display()
            ),
            Self::InvalidOutput(path) => write!(formatter, "invalid output {}", path.display()),
            Self::Io { path, source } => write!(formatter, "{}: {source}", path.display()),
            Self::Load(source) => write!(formatter, "cannot load the staging back: {source}"),
            Self::Check(source) => write!(formatter, "{source}"),
        }
    }
}

/// Removes the staging directory when dropped, unless it was published.
struct Staging {
    path: PathBuf,
    published: bool,
}

impl Drop for Staging {
    fn drop(&mut self) {
        if !self.published {
            // Best effort: the error that ended the capture is the one reported.
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> CaptureError + '_ {
    |source| CaptureError::Io {
        path: path.to_owned(),
        source,
    }
}

/// Captures `source` with `read`, and publishes the recording and its snapshot as `out_dir`, which
/// must not exist.
///
/// # Errors
///
/// A [`CaptureError`]; then neither `out_dir` nor its staging directory exists.
pub fn capture<S: Serialize>(
    source: &Source,
    out_dir: &Path,
    read: impl Fn(&Root, &str) -> S,
) -> Result<Capture, CaptureError> {
    if fs::symlink_metadata(out_dir).is_ok() {
        return Err(CaptureError::Exists(out_dir.to_owned()));
    }
    let (Some(parent), Some(name)) = (out_dir.parent(), out_dir.file_name()) else {
        return Err(CaptureError::InvalidOutput(out_dir.to_owned()));
    };
    let staging_path = parent.join(format!(".{}.staging", name.to_string_lossy()));
    if fs::symlink_metadata(&staging_path).is_ok() {
        return Err(CaptureError::StagingExists(staging_path));
    }
    let capture = source.record(&read).map_err(CaptureError::Check)?;

    fs::create_dir(&staging_path).map_err(io_error(&staging_path))?;
    let mut staging = Staging {
        path: staging_path,
        published: false,
    };
    write_recording(&capture.recording, &staging.path).map_err(io_error(&staging.path))?;
    let snapshot_path = staging.path.join(SNAPSHOT);
    fs::write(&snapshot_path, &capture.snapshot).map_err(io_error(&snapshot_path))?;

    let loaded = Recording::load(&staging.path).map_err(CaptureError::Load)?;
    capture.check(loaded, read).map_err(CaptureError::Check)?;
    fs::rename(&staging.path, out_dir).map_err(io_error(out_dir))?;
    staging.published = true;
    Ok(capture)
}

/// The capture of `source` for its snapshot, redacted and checked as a published one is.
///
/// # Errors
///
/// The check that failed; nothing of the snapshot is given then.
pub fn snapshot<S: Serialize>(
    source: &Source,
    read: impl Fn(&Root, &str) -> S,
) -> Result<Capture, CheckError> {
    let capture = source.record(&read)?;
    capture.check(capture.recording.clone(), read)?;
    Ok(capture)
}

/// Writes `recording` into the existing directory `dir`: the manifest and every file read.
///
/// # Errors
///
/// The first I/O error; a path the manifest could not hold gives `InvalidData`.
pub fn write_recording(recording: &Recording, dir: &Path) -> io::Result<()> {
    fs::write(dir.join(recording::MANIFEST), recording.manifest_json())?;
    for file in recording.files() {
        let place = file
            .location(dir)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "invalid path"))?;
        if let Some(parent) = place.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(place, file.contents)?;
    }
    Ok(())
}
