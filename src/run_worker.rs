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

//! The thread that runs a test for the window. It reads the place again, so that the test runs on what is
//! mounted there now, and tells the main thread how it ended through a channel.

use std::{io, path::Path, thread};

use bench::{
    runner::{self, Environment, Finished, Request, StartError, Stop},
    test::Test,
    time::SystemClock,
};
use machine::{
    Reading, Root, Snapshot,
    places::{Place, read_folder},
};

use crate::{
    config,
    paths::{self, Paths},
};

/// How a test ended, or why it did not begin.
pub(crate) type Ended = Result<Box<Finished>, StartError>;

/// Where a test runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    /// The path of the place.
    pub(crate) path: String,
    /// Whether it is the folder that the user picked, which is none of the places of the system.
    pub(crate) is_folder: bool,
}

/// Starts `test` at `site` on a thread of its own, and gives what stops it and the channel of its end.
///
/// # Errors
///
/// The thread cannot be started.
pub(crate) fn start(
    paths: Paths,
    test: Test,
    site: Site,
) -> io::Result<(Stop, async_channel::Receiver<Ended>)> {
    let stop = Stop::new();
    let (ended, receiver) = async_channel::bounded(1);
    let asked = stop.clone();
    thread::Builder::new()
        .name("run".to_owned())
        .spawn(move || {
            let result = run(&Root::live("/"), &paths, test, &site, &asked);
            // Nobody listens any more when the application has ended.
            let _ = ended.send_blocking(result.map(Box::new));
        })?;
    Ok((stop, receiver))
}

fn run(
    root: &Root,
    paths: &Paths,
    test: Test,
    site: &Site,
    stop: &Stop,
) -> Result<Finished, StartError> {
    let snapshot = Snapshot::read(root, &paths.own_storage.to_string_lossy());
    let places = snapshot.places.value().map_or(&[][..], Vec::as_slice);
    let folder = if site.is_folder {
        read_folder(root, &site.path)
    } else {
        Reading::NoValue(machine::Reason::NotListed)
    };
    let place = find(places, folder.value(), site).ok_or(StartError::PlaceUnknown)?;
    runner::run(
        &Environment {
            clock: &SystemClock::new(),
            root,
            fio: &paths::fio(),
            writer: &runner::fill,
            data: &paths.data,
            state: &paths.state,
            version: config::VERSION,
        },
        &Request {
            test,
            place,
            places,
            drives: snapshot.drives.value().map_or(&[], Vec::as_slice),
        },
        stop,
        &mut |_| {},
    )
}

/// The place of `site` among `places`, or `folder`.
fn find<'places>(
    places: &'places [Place],
    folder: Option<&'places Place>,
    site: &Site,
) -> Option<&'places Place> {
    if site.is_folder {
        folder
    } else {
        places
            .iter()
            .find(|place| Path::new(&place.path) == Path::new(&site.path))
    }
}

#[cfg(test)]
mod tests;
