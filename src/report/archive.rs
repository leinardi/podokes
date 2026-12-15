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

// From src/report/archive.rs of Cautes at 474500f, adapted.

//! The archive of the support report: a `.tar.gz` that is made in memory, with every file below one folder.

use std::io;

use flate2::{Compression, write::GzEncoder};

/// `files`, each a path and its contents, as a `.tar.gz` in which they are in the folder `top`. Each is a file that
/// everybody can read, of the time `seconds` since 1970.
///
/// # Errors
///
/// A path that the format cannot hold.
pub(super) fn tar_gz(top: &str, files: &[(String, Vec<u8>)], seconds: u64) -> io::Result<Vec<u8>> {
    let mut builder = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::default()));
    for (path, contents) in files {
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Regular);
        header.set_size(u64::try_from(contents.len()).unwrap_or(u64::MAX));
        header.set_mode(0o644);
        header.set_mtime(seconds);
        builder.append_data(&mut header, format!("{top}/{path}"), contents.as_slice())?;
    }
    builder.into_inner()?.finish()
}

/// The files of the archive `bytes` with their paths, in their order.
#[cfg(test)]
pub(crate) fn unpack(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    use std::io::Read as _;

    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    let entries = archive.entries().expect("an archive");
    let files = entries.map(|entry| {
        let mut entry = entry.expect("a file");
        let path = entry.path().expect("its path");
        let path = path.to_string_lossy().into_owned();
        let mut contents = Vec::new();
        entry.read_to_end(&mut contents).expect("its contents");
        (path, contents)
    });
    files.collect()
}
