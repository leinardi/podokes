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
// From engine/src/files.rs of Cautes at f5f54ab, adapted.

//! The two operations on the application's own small files: a read with a size cap, and a write by
//! atomic replace (docs/architecture.md, "Persistence").

use std::{
    ffi::OsString,
    fs::{self, DirBuilder, File},
    io::{self, Read as _, Write as _},
    os::unix::fs::DirBuilderExt as _,
    path::Path,
};

use crate::crash::{Point, survive};

/// Why a capped read gave nothing.
#[derive(Debug, thiserror::Error)]
pub enum CappedReadError {
    /// The file could not be read.
    #[error("cannot read the file: {0}")]
    Io(#[from] io::Error),
    /// The file is larger than the cap.
    #[error("the file is larger than {0} bytes")]
    TooLarge(u64),
}

/// Makes the directory `path` and those above it that are missing, for this user only, and syncs the
/// directories they are made in: what is durable in a directory is lost with a directory that is not.
///
/// # Errors
///
/// The I/O error of any step.
pub fn make_directory(path: &Path) -> io::Result<()> {
    let mut missing = Vec::new();
    for directory in path.ancestors() {
        if directory.as_os_str().is_empty() || directory.try_exists()? {
            break;
        }
        missing.push(directory);
    }
    DirBuilder::new().recursive(true).mode(0o700).create(path)?;
    for made in missing {
        let above = made
            .parent()
            .filter(|above| !above.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        File::open(above)?.sync_all()?;
    }
    Ok(())
}

/// The contents of `path`, at most `cap` bytes.
///
/// # Errors
///
/// The file cannot be opened or read, or has more than `cap` bytes.
pub fn read_capped(path: &Path, cap: u64) -> Result<Vec<u8>, CappedReadError> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(cap.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > cap {
        return Err(CappedReadError::TooLarge(cap));
    }
    Ok(bytes)
}

/// Writes `contents` to `path` by atomic replace: a temporary file beside it, synced, renamed over
/// `path`, and the directory synced. Whatever interrupts it, `path` has the old contents or the new
/// ones. One writer at a time: the temporary file has a fixed name, so that an interrupted write
/// leaves at most one, which the next write takes.
///
/// # Errors
///
/// The I/O error of any step. Before the rename `path` is unchanged; when only the sync of the
/// directory fails, `path` already has the new contents, which a power cut can still lose.
pub fn replace(path: &Path, contents: &[u8]) -> io::Result<()> {
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let mut temporary = OsString::from(".");
    temporary.push(
        path.file_name()
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?,
    );
    temporary.push(".tmp");
    let temporary = directory.join(temporary);
    let mut file = File::create(&temporary)?;
    file.write_all(contents)?;
    file.sync_all()?;
    survive(Point::TemporaryWritten)?;
    fs::rename(&temporary, path)?;
    survive(Point::Renamed)?;
    File::open(directory)?.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crash::tests::dying_at;

    #[test]
    fn a_directory_is_made_with_those_above_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a/b/c");
        make_directory(&path).unwrap();
        assert!(path.is_dir());
        make_directory(&path).unwrap();
        fs::write(dir.path().join("f"), "").unwrap();
        make_directory(&dir.path().join("f/g")).unwrap_err();
    }

    #[test]
    fn a_file_at_the_cap_is_read_and_one_above_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        fs::write(&path, [b'a'; 8]).unwrap();
        assert_eq!(read_capped(&path, 8).unwrap().len(), 8);
        assert!(matches!(
            read_capped(&path, 7),
            Err(CappedReadError::TooLarge(7))
        ));
    }

    #[test]
    fn an_interrupted_replace_leaves_the_old_contents_or_the_new() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.json");
        replace(&path, b"one").unwrap();
        for (point, expected) in [(Point::TemporaryWritten, "one"), (Point::Renamed, "two")] {
            let (result, _) = dying_at(point, 0, || replace(&path, b"two"));
            result.unwrap_err();
            assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        }
        replace(&path, b"three").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "three");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
