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

//! The thread that reads the machine for the window. It alone has the [`Root`], and with it every file of
//! `/sys` and `/proc`; the main thread asks for another look and gets what was seen through a channel. It
//! also removes the test files that interrupted tests have left, at the start and when a place comes back.

use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

use bench::{
    file::{Location, Outcome, Pending, recover},
    lock::{AcquireError, ActiveRun},
};
use machine::{
    Reading, Root, Snapshot,
    places::{self, Place},
};

use crate::{
    paths::Paths,
    place_entry::{DriveKey, PlaceEntry, entries, last_component},
    shell::{Pick, Removed, Seen},
};

/// Where the desktop mounts the drives that are plugged in, by distribution.
const MOUNTS: [&str; 2] = ["/run/media", "/media"];
/// How many changes in a row are waited out before a look: one drive makes several.
const MOST_WAITS: usize = 5;

/// Gives the machine to look at: always this one, or one that is made up and changes.
pub(crate) type Machine = Box<dyn Fn() -> Root + Send>;

/// What is asked of the worker.
#[derive(Debug)]
enum Ask {
    /// Something may have changed.
    Look,
    /// The user picked a folder.
    Folder(PathBuf),
}

/// How long the worker waits.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timing {
    /// For the changes of one drive to be over, before a look.
    pub(crate) quiet: Duration,
    /// Before a second look: the kernel may forget a drive a moment after its mount.
    pub(crate) settle: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            quiet: Duration::from_millis(250),
            settle: Duration::from_millis(1_500),
        }
    }
}

/// Asks the worker for another look. Asking never blocks. The worker ends when the last one is dropped.
#[derive(Clone, Debug)]
pub(crate) struct PlacesWorker {
    asks: mpsc::Sender<Ask>,
}

impl PlacesWorker {
    /// Starts the worker for the machine at `root`.
    ///
    /// # Errors
    ///
    /// Those of [`PlacesWorker::start`].
    pub(crate) fn live(
        root: Root,
        paths: Paths,
    ) -> io::Result<(Self, async_channel::Receiver<Seen>)> {
        Self::start(Box::new(move || root.clone()), paths, Timing::default())
    }

    /// Starts the worker for the machine that `machine` gives at each look, with the directories of
    /// `paths`. It looks once at once, and gives in the channel what it sees when that is something else than before.
    ///
    /// # Errors
    ///
    /// The thread cannot be started.
    pub(crate) fn start(
        machine: Machine,
        paths: Paths,
        timing: Timing,
    ) -> io::Result<(Self, async_channel::Receiver<Seen>)> {
        let (asks, asked) = mpsc::channel();
        let (seen, receiver) = async_channel::unbounded();
        thread::Builder::new()
            .name("places".to_owned())
            .spawn(move || {
                let mut eyes = Eyes {
                    root: machine(),
                    machine,
                    paths,
                    folder: None,
                    picked: None,
                    last: None,
                };
                eyes.follow(&asked, &seen, timing);
            })?;
        Ok((Self { asks }, receiver))
    }

    /// Something of the mounts or the drives has changed.
    pub(crate) fn look(&self) {
        self.ask(Ask::Look);
    }

    /// The user picked `folder`, which replaces one that was picked before.
    pub(crate) fn pick(&self, folder: PathBuf) {
        self.ask(Ask::Folder(folder));
    }

    fn ask(&self, ask: Ask) {
        if self.asks.send(ask).is_err() {
            tracing::error!("The places are no longer read: their thread has ended");
        }
    }
}

/// What the worker keeps between two looks.
struct Eyes {
    machine: Machine,
    /// The machine at this look.
    root: Root,
    paths: Paths,
    folder: Option<PathBuf>,
    /// The folder that was picked since the last look.
    picked: Option<PathBuf>,
    last: Option<Seen>,
}

impl Eyes {
    /// Looks at the start and after every ask, until nobody can ask or listens.
    fn follow(
        &mut self,
        asked: &mpsc::Receiver<Ask>,
        seen: &async_channel::Sender<Seen>,
        timing: Timing,
    ) {
        loop {
            if !self.tell(seen) {
                return;
            }
            let ask = match asked.recv_timeout(timing.settle) {
                Ok(ask) => ask,
                Err(RecvTimeoutError::Timeout) => {
                    if !self.tell(seen) {
                        return;
                    }
                    match asked.recv() {
                        Ok(ask) => ask,
                        Err(mpsc::RecvError) => return,
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            self.take(ask);
            for _ in 0..MOST_WAITS {
                match asked.recv_timeout(timing.quiet) {
                    Ok(ask) => self.take(ask),
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        }
    }

    fn take(&mut self, ask: Ask) {
        match ask {
            Ask::Look => {}
            Ask::Folder(folder) => self.picked = Some(folder),
        }
    }

    /// Looks, and sends what is new. Gives whether somebody still listens.
    fn tell(&mut self, seen: &async_channel::Sender<Seen>) -> bool {
        self.root = (self.machine)();
        let pick = self.picked.take().map(|folder| {
            if self.read_folder(&folder).is_some() {
                self.folder = Some(folder);
                Pick::Read
            } else {
                Pick::Unreadable
            }
        });
        let now = Seen {
            pick,
            ..self.look()
        };
        if self.last.as_ref() == Some(&now) {
            return !seen.is_closed();
        }
        // What was removed is told once, and a pick is answered once, also when nothing else is new.
        self.last = Some(Seen {
            removed: Vec::new(),
            pick: None,
            ..now.clone()
        });
        // The channel has no bound, so this never waits.
        seen.send_blocking(now).is_ok()
    }

    fn look(&self) -> Seen {
        let own_storage = self.paths.own_storage.to_string_lossy();
        let mut snapshot = Snapshot::read(&self.root, &own_storage);
        if let Reading::NoValue(reason) = &snapshot.places {
            tracing::warn!("The places cannot be read: {reason}");
        }
        let read_folder = || self.read_folder(self.folder.as_deref()?);
        let mut folder = read_folder();
        let mut found = entries(&self.root, &snapshot, folder.as_ref());
        let removed = self.remove_leftovers(&snapshot, folder.as_ref(), &found);
        if !removed.is_empty() {
            // There is more free space now.
            snapshot = Snapshot::read(&self.root, &own_storage);
            folder = read_folder();
            found = entries(&self.root, &snapshot, folder.as_ref());
        }
        Seen {
            entries: found,
            drives: snapshot
                .drives
                .value()
                .into_iter()
                .flatten()
                .map(DriveKey::of)
                .collect(),
            removed,
            is_flatpak: self.root.is_flatpak(),
            needs_restart: self.needs_restart(),
            mounts: MOUNTS
                .iter()
                .find(|folder| self.root.exists(folder))
                .map(PathBuf::from),
            pick: None,
        }
    }

    fn read_folder(&self, folder: &Path) -> Option<Place> {
        match places::read_folder(&self.root, &folder.to_string_lossy()) {
            Reading::Value(place) => Some(place),
            Reading::NoValue(reason) => {
                tracing::warn!("The folder that was picked cannot be read: {reason}");
                None
            }
        }
    }

    /// Whether the sandbox was started before the folder existed in which the desktop will mount the next
    /// drive: a folder made later stays invisible. A desktop that mounts below `/media` has a folder there.
    fn needs_restart(&self) -> bool {
        let [run_media, media] = MOUNTS;
        self.root.is_flatpak()
            && !self.root.exists(run_media)
            && self
                .root
                .read_dir(media)
                .map_or(true, |names| names.is_empty())
    }

    /// Removes what interrupted tests have left in the places. A test that runs keeps its own, and what
    /// others have left is then for later.
    fn remove_leftovers(
        &self,
        snapshot: &Snapshot,
        folder: Option<&Place>,
        entries: &[PlaceEntry],
    ) -> Vec<Removed> {
        if !Pending::may_have_folders(&self.paths.state) {
            return Vec::new();
        }
        let run = match ActiveRun::acquire(&self.paths.data) {
            Ok(run) => run,
            Err(
                AcquireError::AlreadyRunning | AcquireError::PreviousEnding | AcquireError::Saving,
            ) => return Vec::new(),
            Err(error @ AcquireError::Io { .. }) => {
                tracing::warn!("What earlier tests left is not removed: {error}");
                return Vec::new();
            }
        };
        let mut pending = match Pending::open(&self.paths.state, &run) {
            Ok(pending) => pending,
            Err(error) => {
                tracing::warn!("The list of test folders cannot be read: {error}");
                return Vec::new();
            }
        };
        let locations: Vec<Location> = snapshot
            .places
            .value()
            .into_iter()
            .flatten()
            .chain(folder)
            .filter_map(Location::of)
            .collect();
        recover(&mut pending, &locations, None)
            .into_iter()
            // A folder without a test file is nothing the user would miss.
            .filter(|left| left.outcome == Outcome::Removed && left.file_bytes > 0)
            .filter_map(|left| {
                Some(Removed {
                    bytes: left.file_bytes,
                    place: name_of(left.path.as_deref()?.parent()?, entries),
                })
            })
            .collect()
    }
}

/// The name of the place at `path`, or of the folder: one that was picked in an earlier session is no entry.
fn name_of(path: &Path, entries: &[PlaceEntry]) -> String {
    entries
        .iter()
        .find(|entry| {
            entry
                .place
                .as_ref()
                .is_some_and(|place| Path::new(&place.path) == path)
        })
        .map_or_else(
            || last_component(&path.to_string_lossy()),
            |entry| entry.name.clone(),
        )
}

#[cfg(test)]
mod tests;
