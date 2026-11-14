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

//! The thread of a test. It looks at the machine once more, so that the test runs on what is mounted there
//! now, tells the main thread through a channel what happens, at most four times a second, and at the end
//! how it ended.

use std::{fs::File, io, path::Path, thread};

use bench::{
    event::RunEvent,
    file::{Progress, WriteError, Written},
    fio::Fio,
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
    pacer::Pace,
    paths::{self, Paths},
};

/// How a test ended, or why it did not begin.
pub(crate) type Ended = Result<Box<Finished>, StartError>;

/// What the thread tells.
#[derive(Debug)]
pub(crate) enum Told {
    /// What has happened since it was last told, in its order.
    Events(Vec<RunEvent>),
    /// It has returned. Nothing comes after it.
    Ended(Ended),
}

/// What a test runs on and with: this computer and its fio, but in a test.
#[derive(Clone, Debug)]
pub(crate) struct Bench {
    pub(crate) root: Root,
    pub(crate) fio: Fio,
    /// Writes a test file.
    pub(crate) writer: fn(&File, &Progress) -> Result<Written, WriteError>,
}

impl Bench {
    pub(crate) fn live() -> Self {
        Self {
            root: Root::live("/"),
            fio: paths::fio(),
            writer: runner::fill,
        }
    }
}

/// Where a test runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    /// The path of the place.
    pub(crate) path: String,
    /// Whether it is the folder that the user picked, which is none of the places of the system.
    pub(crate) is_folder: bool,
}

/// Starts `test` at `site` on a thread of its own, and gives what stops it and the channel of what it tells.
///
/// # Errors
///
/// A thread cannot be started.
pub(crate) fn start(
    bench: Bench,
    paths: Paths,
    test: Test,
    site: Site,
) -> io::Result<(Stop, async_channel::Receiver<Told>)> {
    let stop = Stop::new();
    let (told, receiver) = async_channel::unbounded();
    // The channel has no bound, so sending never waits. Nobody listens any more when the application has
    // ended.
    let events = told.clone();
    let pace = Pace::start(SystemClock::new(), move |batch| {
        let _ = events.send_blocking(Told::Events(batch));
    })?;
    let asked = stop.clone();
    thread::Builder::new()
        .name("run".to_owned())
        .spawn(move || {
            let result = run(&bench, &paths, test, &site, &asked, &pace);
            pace.finish();
            let _ = told.send_blocking(Told::Ended(result.map(Box::new)));
        })?;
    Ok((stop, receiver))
}

fn run(
    bench: &Bench,
    paths: &Paths,
    test: Test,
    site: &Site,
    stop: &Stop,
    window: &Pace,
) -> Result<Finished, StartError> {
    let root = &bench.root;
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
            fio: &bench.fio,
            writer: &bench.writer,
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
        &mut |event| window.tell(event),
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
