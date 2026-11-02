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

use std::{fmt::Write as _, os::unix::ffi::OsStrExt as _, path::Path};

use super::arguments::{Engine, options};
use crate::schedule::{Folder, Job};

/// The paths of the test files of a run, which its commands name by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TestFiles<'a> {
    /// The one whose results are the drive's.
    pub drive: &'a Path,
    /// On Btrfs, the one like the user's own files. The other needs the attribute against
    /// copy-on-write then.
    pub normal: Option<&'a Path>,
}

/// The text of Copy Commands: `jobs` as they ran with `engine`, for a shell.
///
/// The files of a run are gone after it and fio does not make new ones, so the text starts with their
/// paths, for the user to change. It checks them as the runner does, and runs in a subshell, so that
/// it ends nothing but itself when it is pasted into a terminal.
#[must_use]
pub fn snippet(jobs: &[Job], engine: Engine, files: TestFiles<'_>) -> String {
    let used = |folder| jobs.iter().filter(move |job| job.folder == folder);
    let mut text = String::new();
    let mut names = Vec::new();
    for (folder, name, path) in [
        (Folder::Drive, "TESTFILE", Some(files.drive)),
        (Folder::NormalFiles, "TESTFILE_NORMAL", files.normal),
    ] {
        let Some(path) = path else { continue };
        let Some(bytes) = used(folder).map(|job| job.file_bytes).max() else {
            continue;
        };
        line(
            &mut text,
            format_args!("# A file of at least {bytes} bytes, which has to exist."),
        );
        line(&mut text, format_args!("# ITS CONTENTS ARE OVERWRITTEN."));
        if folder == Folder::Drive && files.normal.is_some() {
            line(
                &mut text,
                format_args!("# On Btrfs, make it empty, run chattr +C on it, then fill it."),
            );
        }
        line(&mut text, format_args!("{name}={}", quoted(path)));
        names.push((folder, name, bytes));
    }
    line(&mut text, format_args!("("));
    line(
        &mut text,
        format_args!("refuse() {{ echo \"$1: $2\" >&2; exit 1; }}"),
    );
    for (_, name, bytes) in &names {
        let refuse = |what| format!("refuse \"${name}\" '{what}'");
        line(
            &mut text,
            format_args!("[ ! -L \"${name}\" ] || {}", refuse("is a link")),
        );
        line(
            &mut text,
            format_args!("[ -f \"${name}\" ] || {}", refuse("is not a file")),
        );
        line(
            &mut text,
            format_args!(
                "[ \"$(stat -c %s -- \"${name}\")\" -ge {bytes} ] || {}",
                refuse("is too small")
            ),
        );
    }
    // fio takes a colon for the start of another file name.
    line(
        &mut text,
        format_args!("escaped() {{ printf '%s' \"$1\" | sed 's/:/\\\\:/g'; }}"),
    );
    for job in jobs {
        let Some((_, name, _)) = names.iter().find(|(folder, ..)| *folder == job.folder) else {
            continue;
        };
        let options = options(job, engine).join(" ");
        line(
            &mut text,
            format_args!("fio --name=podokes \"--filename=$(escaped \"${name}\")\" {options}"),
        );
    }
    line(&mut text, format_args!(")"));
    text
}

fn line(text: &mut String, line: std::fmt::Arguments<'_>) {
    // A String takes everything.
    let _ = writeln!(text, "{line}");
}

/// `path` for a shell, in single quotes. What is not UTF-8 in it is replaced: the user has to set the
/// path anyway.
fn quoted(path: &Path) -> String {
    let path = String::from_utf8_lossy(path.as_os_str().as_bytes());
    format!("'{}'", path.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests;
