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

//! The harness of development builds: parts of `bench` run from the command line, before GTK starts
//! (docs/architecture.md, "Testing"). Its words are for developers and not translated.

use std::{
    ffi::OsString,
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use bench::{
    file::{
        CreateError, Layout, Location, Outcome, Pending, Progress, RunFolder, RunId, WriteError,
        recover, write,
    },
    lock::{AcquireError, ActiveRun},
    schedule::Folder,
    speed::Speed,
    test::{GIB, MIB},
    time::{Clock as _, SystemClock},
};
use gtk::glib;
use machine::{
    Root,
    places::{self, Place},
};

use crate::paths;

const USAGE: &str = "Usage:
  podokes harness test-file --place PATH --size N(MiB|GiB) [--keep]
      Write one test file in a new folder in the place PATH, and remove it unless --keep is given.
  podokes harness clean
      Remove the folders that earlier runs left.";

/// The exit status for arguments that are not understood.
const USAGE_ERROR: u8 = 2;

#[derive(Debug, PartialEq, Eq)]
enum Command {
    TestFile {
        place: String,
        size: u64,
        keep: bool,
    },
    Clean,
}

#[derive(Debug, thiserror::Error)]
enum HarnessError {
    #[error("the places cannot be read: {0:?}")]
    NoPlaces(machine::Reason),
    #[error("{0} is not a place that can be tested. The places are:\n  {1}")]
    NoSuchPlace(String, String),
    #[error("{0} bytes would leave less than 10 % of the free space")]
    NoSpace(u64),
    #[error(transparent)]
    Lock(#[from] AcquireError),
    #[error(transparent)]
    Folder(#[from] CreateError),
    #[error(transparent)]
    Write(#[from] WriteError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// Runs the harness if `arguments`, those after the program's name, ask for it.
pub(crate) fn run(arguments: impl IntoIterator<Item = OsString>) -> Option<glib::ExitCode> {
    let mut arguments = arguments.into_iter();
    if arguments.next()? != "harness" {
        return None;
    }
    let Some(command) = parse(arguments) else {
        let _ = writeln!(io::stderr(), "{USAGE}");
        return Some(glib::ExitCode::from(USAGE_ERROR));
    };
    let done = match command {
        Command::TestFile { place, size, keep } => test_file(&place, size, keep),
        Command::Clean => clean(),
    };
    Some(match done {
        Ok(()) => glib::ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr(), "podokes: {error}");
            glib::ExitCode::FAILURE
        }
    })
}

fn parse(arguments: impl Iterator<Item = OsString>) -> Option<Command> {
    let mut arguments = arguments.map(|argument| argument.into_string().ok());
    let command = arguments.next()??;
    if command == "clean" {
        return arguments.next().is_none().then_some(Command::Clean);
    }
    if command != "test-file" {
        return None;
    }
    let (mut place, mut size, mut keep) = (None, None, false);
    while let Some(argument) = arguments.next() {
        match argument?.as_str() {
            "--place" => place = Some(arguments.next()??),
            "--size" => size = Some(parse_size(&arguments.next()??)?),
            "--keep" => keep = true,
            _ => return None,
        }
    }
    Some(Command::TestFile {
        place: place?,
        size: size?,
        keep,
    })
}

/// A size in whole MiB or GiB, at least one.
fn parse_size(text: &str) -> Option<u64> {
    let (number, unit) = [("MiB", MIB), ("GiB", GIB)]
        .into_iter()
        .find_map(|(name, unit)| Some((text.strip_suffix(name)?, unit)))?;
    number
        .parse::<u64>()
        .ok()?
        .checked_mul(unit)
        .filter(|size| *size > 0)
}

fn read_places() -> Result<Vec<Place>, HarnessError> {
    let storage = paths::data();
    let places = places::read(&Root::live("/"), &storage.to_string_lossy());
    match places {
        machine::Reading::Value(places) => Ok(places),
        machine::Reading::NoValue(reason) => Err(HarnessError::NoPlaces(reason)),
    }
}

fn test_file(wanted: &str, size: u64, keep: bool) -> Result<(), HarnessError> {
    let run = ActiveRun::acquire(&paths::data())?;
    let places = read_places()?;
    let canonical = fs::canonicalize(wanted).unwrap_or_else(|_| PathBuf::from(wanted));
    let found = places
        .iter()
        .find(|place| Path::new(&place.path) == canonical)
        .and_then(|place| Some((place.mount.value()?, Location::of(place)?)))
        .filter(|(mount, _)| mount.obstacle.is_none());
    let Some((mount, location)) = found else {
        let paths: Vec<&str> = places.iter().map(|place| place.path.as_str()).collect();
        return Err(HarnessError::NoSuchPlace(
            wanted.to_owned(),
            paths.join("\n  "),
        ));
    };
    let available = mount.space.value().map_or(0, |space| space.available);
    if size > available / 10 * 9 {
        return Err(HarnessError::NoSpace(size));
    }

    let mut pending = Pending::open(&paths::state(), &run)?;
    let folder = RunFolder::create(&mut pending, location, RunId::random()?)?;
    let path = folder.file_path(Folder::Drive);
    let written = write_file(&folder, size);
    if keep && written.is_ok() {
        writeln!(io::stdout(), "Kept {}", path.display())?;
        return Ok(());
    }
    let removed = folder.remove(&mut pending);
    // What went wrong first is what is told.
    written?;
    let outcome = removed?;
    writeln!(io::stdout(), "{outcome:?} {}", path.display())?;
    if outcome == Outcome::Removed {
        Ok(())
    } else {
        Err(io::Error::other("the folder of the test is left").into())
    }
}

fn write_file(folder: &RunFolder, size: u64) -> Result<(), HarnessError> {
    let clock = SystemClock::new();
    let file = folder.new_file(Folder::Drive)?;
    let start = clock.now();
    let written = write(&file, &Progress::new(size), Layout::default())?;
    let time = clock.now().saturating_sub(start);
    let speed = Speed::of(written.bytes, time).map_or(0, Speed::bytes_per_second);
    writeln!(
        io::stdout(),
        "Wrote {} bytes in {:.3} s, {} MB/s",
        written.bytes,
        time.as_secs_f64(),
        speed / 1_000_000
    )?;
    Ok(())
}

fn clean() -> Result<(), HarnessError> {
    let run = ActiveRun::acquire(&paths::data())?;
    let locations: Vec<Location> = read_places()?.iter().filter_map(Location::of).collect();
    let mut pending = Pending::open(&paths::state(), &run)?;
    let recovered = recover(&mut pending, &locations, None);
    for item in &recovered {
        let path = item
            .path
            .as_ref()
            .map_or_else(|| item.run.to_string(), |path| path.display().to_string());
        writeln!(io::stdout(), "{:?} {path}", item.outcome)?;
    }
    if recovered
        .iter()
        .any(|item| matches!(item.outcome, Outcome::Kept(_)))
    {
        return Err(io::Error::other("some folders are still on the list").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &str) -> Option<Command> {
        parse(arguments.split_whitespace().map(OsString::from))
    }

    #[test]
    fn the_harness_takes_its_own_arguments_only() {
        assert!(run(["run", "quick"].map(OsString::from)).is_none());
        assert!(run([]).is_none());
        assert_eq!(parsed("clean"), Some(Command::Clean));
        assert_eq!(
            parsed("test-file --size 2GiB --place /mnt/x --keep"),
            Some(Command::TestFile {
                place: "/mnt/x".to_owned(),
                size: 2 * GIB,
                keep: true
            })
        );
        for bad in [
            "",
            "clean all",
            "test-file",
            "test-file --place /mnt/x",
            "test-file --place /mnt/x --size",
            "test-file --place /mnt/x --size 0MiB",
            "test-file --place /mnt/x --size 5",
            "test-file --place /mnt/x --size 99999999999999GiB",
            "test-file --place /mnt/x --size 1GiB --force",
        ] {
            assert_eq!(parsed(bad), None, "{bad}");
        }
    }
}
