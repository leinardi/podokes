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

use std::{fs::File, io, sync::mpsc, thread};

use gtk::gio;

use bench::{
    event::RunEvent,
    file::{Progress, WriteError, Written},
    fio::Fio,
    runner::{self, Environment, Finished, Request, StartError, Stop},
    test::Test,
    time::SystemClock,
};
use machine::{
    Reading, Reason, Root, Snapshot,
    places::{Place, read_folder},
};

use crate::{
    config,
    pacer::Pace,
    paths::{self, Paths},
    place_entry::Target,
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
    /// It has returned too, without a beginning: it was asked to stop while it waited for the settings.
    CalledOff,
}

/// Asks a test to stop, also while it waits for the settings.
#[derive(Debug)]
pub(crate) struct Stopper {
    stop: Stop,
    wakes: mpsc::Sender<()>,
}

impl Stopper {
    /// Asks for it. It never waits.
    pub(crate) fn ask(&self) {
        self.stop.ask();
        // Once the test has begun nobody listens there any more.
        let _ = self.wakes.send(());
    }
}

/// What a test runs on and with: this computer and its fio, but in a test.
#[derive(Clone, Debug)]
pub(crate) struct Bench {
    pub(crate) root: Root,
    pub(crate) fio: Fio,
    /// Writes a test file.
    pub(crate) writer: fn(&File, &Progress) -> Result<Written, WriteError>,
    /// Waits until the settings that were applied are no longer on their way. It cannot be interrupted, so it has a
    /// thread of its own: [`drain`].
    pub(crate) drain: fn(),
}

/// Lets the `drain` of a [`Bench`] run on a thread of its own, which then calls `tell`.
///
/// # Errors
///
/// A thread cannot be started.
pub(crate) fn drain(drain: fn(), tell: impl FnOnce() + Send + 'static) -> io::Result<()> {
    let wait = move || {
        drain();
        tell();
    };
    thread::Builder::new()
        .name("settings".to_owned())
        .spawn(wait)?;
    Ok(())
}

impl Bench {
    pub(crate) fn live() -> Self {
        Self {
            root: Root::live("/"),
            fio: paths::fio(),
            writer: runner::fill,
            drain: gio::Settings::sync,
        }
    }
}

/// Starts `test` at `target` on a thread of its own, and gives what stops it and the channel of what it tells.
///
/// # Errors
///
/// A thread cannot be started.
pub(crate) fn start(
    bench: Bench,
    paths: Paths,
    test: Test,
    target: Target,
) -> io::Result<(Stopper, async_channel::Receiver<Told>)> {
    let stop = Stop::new();
    let (wakes, woken) = mpsc::channel();
    let (told, receiver) = async_channel::unbounded();
    // The channel has no bound, so sending never waits. Nobody listens any more when the application has
    // ended.
    let events = told.clone();
    let pace = Pace::start(SystemClock::new(), move |batch| {
        let _ = events.send_blocking(Told::Events(batch));
    })?;
    let asked = stop.clone();
    let written = wakes.clone();
    thread::Builder::new()
        .name("run".to_owned())
        .spawn(move || {
            // What was chosen just before the start can still be on its way to the drive that is measured.
            let is_called_off = wait_for_settings(bench.drain, written, &woken, &asked);
            let result = match is_called_off {
                Ok(true) => None,
                Ok(false) => Some(run(&bench, &paths, test, &target, &asked, &pace)),
                Err(error) => Some(Err(StartError::Files(error))),
            };
            pace.finish();
            let _ = told.send_blocking(
                result.map_or(Told::CalledOff, |result| Told::Ended(result.map(Box::new))),
            );
        })?;
    Ok((Stopper { stop, wakes }, receiver))
}

/// Waits until `drain` has returned, which it says with `written`, or the test is asked to `stop`, whichever is first:
/// both wake it through `woken`. Gives whether the test is called off. A drain that returns later finds nobody.
fn wait_for_settings(
    drain: fn(),
    written: mpsc::Sender<()>,
    woken: &mpsc::Receiver<()>,
    stop: &Stop,
) -> io::Result<bool> {
    self::drain(drain, move || {
        let _ = written.send(());
    })?;
    let _ = woken.recv();
    Ok(stop.is_asked())
}

fn run(
    bench: &Bench,
    paths: &Paths,
    test: Test,
    target: &Target,
    stop: &Stop,
    window: &Pace,
) -> Result<Finished, StartError> {
    let root = &bench.root;
    let snapshot = Snapshot::read(root, &paths.own_storage.to_string_lossy());
    let places = snapshot.places.value().map_or(&[][..], Vec::as_slice);
    let place = &find(root, &snapshot, target)?;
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

/// The place of `target` as it is now, if what is mounted there is what the user was shown.
fn find(root: &Root, snapshot: &Snapshot, target: &Target) -> Result<Place, StartError> {
    let place = if target.is_folder() {
        match read_folder(root, target.path()) {
            Reading::Value(place) => place,
            // It is gone, or something else is mounted there with every look.
            Reading::NoValue(Reason::NoSuchFile | Reason::ChangedWhileRead) => {
                return Err(StartError::PlaceChanged);
            }
            Reading::NoValue(_) => return Err(StartError::PlaceUnknown),
        }
    } else {
        let places = snapshot.places.value().ok_or(StartError::PlaceUnknown)?;
        places
            .iter()
            .find(|place| {
                if target.is_own_storage() {
                    place.is_own_storage
                } else {
                    place.path == target.path()
                }
            })
            .ok_or(StartError::PlaceChanged)?
            .clone()
    };
    let mount = place.mount.value().ok_or(StartError::PlaceUnknown)?;
    if target.is_mounted(mount) {
        Ok(place)
    } else {
        Err(StartError::PlaceChanged)
    }
}

#[cfg(test)]
mod tests;
