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

//! The worker with a machine that is made up and changes. What asks it for another look in the application is
//! a monitor of GIO; here it is the test.

use std::{
    fs,
    sync::{Arc, Mutex, PoisonError},
};

use bench::{
    file::{RunFolder, RunId},
    schedule::Folder,
};
use tempfile::TempDir;

use super::*;
use crate::test_machine::{computer, plug_in};

/// Short, so that the tests are.
const TIMING: Timing = Timing {
    quiet: Duration::from_millis(20),
    settle: Duration::from_millis(40),
};

struct Bed {
    dir: TempDir,
    root: Arc<Mutex<Root>>,
}

impl Bed {
    fn new() -> Self {
        let dir = TempDir::new().expect("a temporary directory");
        let root = Arc::new(Mutex::new(computer(&dir.path().join("data")).root()));
        Self { dir, root }
    }

    fn paths(&self) -> Paths {
        Paths {
            data: self.dir.path().join("data"),
            state: self.dir.path().join("state"),
        }
    }

    fn start(&self) -> (PlacesWorker, async_channel::Receiver<Seen>) {
        let root = Arc::clone(&self.root);
        let machine = Box::new(move || root.lock().unwrap_or_else(PoisonError::into_inner).clone());
        PlacesWorker::start(machine, self.paths(), TIMING).expect("a thread")
    }

    /// Changes the machine: with or without a stick.
    fn change(&self, has_stick: bool) {
        let mut machine = computer(&self.paths().data);
        if has_stick {
            plug_in(&mut machine, true);
        }
        *self.root.lock().unwrap_or_else(PoisonError::into_inner) = machine.root();
    }
}

fn names(seen: &Seen) -> Vec<&str> {
    seen.entries
        .iter()
        .map(|entry| entry.name.as_str())
        .collect()
}

#[test]
fn a_drive_comes_and_goes_when_the_monitor_says_that_something_changed() {
    let bed = Bed::new();
    let (worker, seen) = bed.start();
    let alone = ["Home", "ST2000DM008-2FR102"];
    assert_eq!(names(&seen.recv_blocking().expect("the first look")), alone);

    bed.change(true);
    // One drive makes several changes.
    for _ in 0..3 {
        worker.look();
    }
    let with_stick = seen.recv_blocking().expect("a look with the stick");
    assert_eq!(
        names(&with_stick),
        ["Home", "ST2000DM008-2FR102", "KINGSTON"]
    );
    bed.change(false);
    worker.look();
    assert_eq!(names(&seen.recv_blocking().expect("a look without")), alone);

    // A look that sees nothing new is not told, and the thread ends with whoever asks.
    worker.look();
    drop(worker);
    assert!(seen.recv_blocking().is_err());
}

#[test]
fn what_the_kernel_forgets_a_moment_later_is_seen_without_a_change() {
    let bed = Bed::new();
    bed.change(true);
    let (worker, seen) = bed.start();
    assert_eq!(
        seen.recv_blocking().expect("the first look").entries.len(),
        3
    );
    bed.change(false);
    assert_eq!(
        seen.recv_blocking().expect("the second look").entries.len(),
        2
    );
    drop(worker);
}

/// Leaves the folder of a test in `place`, as a crash does.
fn abandon(paths: &Paths, location: Location) -> PathBuf {
    let run = ActiveRun::acquire(&paths.data).expect("no other run");
    let mut pending = Pending::open(&paths.state, &run).expect("the list");
    let id: RunId = "00112233445566778899aabbccddeeff".parse().expect("an ID");
    let folder = RunFolder::create(&mut pending, location, id).expect("a folder");
    fs::write(folder.file_path(Folder::Drive), [0; 4096]).expect("a test file");
    folder.path()
}

#[test]
fn a_test_file_that_was_left_is_removed_once_no_test_runs() {
    let bed = Bed::new();
    let paths = bed.paths();
    fs::create_dir(&paths.data).expect("the application's own storage");
    // The folder is really there, so its mount has to be the real one.
    let place = Root::live("/");
    let place = places::read_folder(&place, &paths.data.to_string_lossy());
    let mut place = place.value().expect("the temporary directory").clone();
    place.is_own_storage = true;
    let path = abandon(&paths, Location::of(&place).expect("its mount"));

    let running = ActiveRun::acquire(&paths.data).expect("no other run");
    let root = Root::live("/");
    let (worker, seen) = PlacesWorker::start(Box::new(move || root.clone()), paths.clone(), TIMING)
        .expect("a thread");
    let first = seen.recv_blocking().expect("the first look");
    assert_eq!(first.removed, []);
    assert!(path.exists(), "it may be of the test that runs");
    drop(running);
    worker.look();
    let removed = loop {
        let seen = seen.recv_blocking().expect("another look");
        if !seen.removed.is_empty() {
            break seen.removed;
        }
    };
    assert_eq!(
        removed,
        [Removed {
            bytes: 4096,
            place: "Home".to_owned()
        }]
    );
    assert!(!path.exists());
}

#[test]
fn a_removed_test_file_is_told_with_the_name_of_its_folder() {
    let folder = Path::new("/srv/Videos/Holidays 2026");
    assert_eq!(name_of(folder, &[]), "Holidays 2026");
}

/// The user waits for an answer, so there is one also when the folder is the same or cannot be read.
#[test]
fn a_pick_is_always_answered() {
    let bed = Bed::new();
    let (worker, seen) = bed.start();
    let first = seen.recv_blocking().expect("the first look");
    assert_eq!(first.pick, None);
    let folder = bed.paths().data;
    for (picked, pick, is_listed) in [
        (PathBuf::from("/nowhere"), Pick::Unreadable, false),
        (folder.clone(), Pick::Read, true),
        (folder, Pick::Read, true),
        // The earlier one is kept.
        (PathBuf::from("/nowhere"), Pick::Unreadable, true),
    ] {
        worker.pick(picked);
        let answer = seen.recv_blocking().expect("an answer");
        assert_eq!(answer.pick, Some(pick));
        assert_eq!(
            answer.entries.iter().any(|entry| entry.folder.is_some()),
            is_listed
        );
    }
    drop(worker);
    assert!(seen.recv_blocking().is_err(), "each is answered once");
}
