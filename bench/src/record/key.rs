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

use std::{io, path::Path};

use machine::drives::IdentityKey;
use rustix::rand::{GetRandomFlags, getrandom};

use crate::{
    files::{CappedReadError, make_directory, read_capped, replace},
    lock::ActiveRun,
};

/// The file of the key in the application's data directory.
const FILE: &str = "identity.key";
const BYTES: usize = 32;

/// The key of the hashes by which the history knows a drive, from the directory `data`. The first run
/// makes it, at random; `_run` is the proof that no other one makes another at the same time.
///
/// # Errors
///
/// The key cannot be read or made. A file with something else in it is left as it is.
pub fn identity_key(data: &Path, _run: &ActiveRun) -> io::Result<IdentityKey> {
    let path = data.join(FILE);
    match read_capped(&path, BYTES as u64) {
        Ok(bytes) => match <[u8; BYTES]>::try_from(bytes) {
            Ok(bytes) => Ok(IdentityKey::new(bytes)),
            Err(_) => Err(not_a_key()),
        },
        Err(CappedReadError::TooLarge(_)) => Err(not_a_key()),
        Err(CappedReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
            let mut bytes = [0; BYTES];
            if getrandom(&mut bytes, GetRandomFlags::empty())? != BYTES {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            make_directory(data)?;
            replace(&path, &bytes)?;
            Ok(IdentityKey::new(bytes))
        }
        Err(CappedReadError::Io(error)) => Err(error),
    }
}

/// The key that [`identity_key`] made in `data`, if a run made one. It is only read, so this asks for no
/// proof that no run goes on.
///
/// # Errors
///
/// The key cannot be read, or the file has something else in it.
pub fn known_identity_key(data: &Path) -> io::Result<Option<IdentityKey>> {
    match read_capped(&data.join(FILE), BYTES as u64) {
        Ok(bytes) => <[u8; BYTES]>::try_from(bytes)
            .map(|bytes| Some(IdentityKey::new(bytes)))
            .map_err(|_| not_a_key()),
        Err(CappedReadError::TooLarge(_)) => Err(not_a_key()),
        Err(CappedReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(CappedReadError::Io(error)) => Err(error),
    }
}

fn not_a_key() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the key of the drives' hashes is damaged",
    )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_key_is_made_once_and_never_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("podokes");
        assert!(known_identity_key(&data).unwrap().is_none());
        let run = ActiveRun::acquire(&data).unwrap();
        identity_key(&data, &run).unwrap();
        assert!(known_identity_key(&data).unwrap().is_some());
        let first = fs::read(data.join(FILE)).unwrap();
        assert_eq!(first.len(), BYTES);
        assert_ne!(first, [0; BYTES]);
        identity_key(&data, &run).unwrap();
        assert_eq!(fs::read(data.join(FILE)).unwrap(), first);
        for damaged in [vec![1; 31], vec![1; 33], Vec::new()] {
            fs::write(data.join(FILE), &damaged).unwrap();
            identity_key(&data, &run).unwrap_err();
            known_identity_key(&data).unwrap_err();
            assert_eq!(fs::read(data.join(FILE)).unwrap(), damaged);
        }
    }
}
