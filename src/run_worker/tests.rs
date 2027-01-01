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

use std::{
    fs,
    path::Path,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::Duration,
};

use bench::{
    schedule::Refusal,
    test::{Kind, Quick},
};
use machine::synthetic::{Machine, Volume};

use super::*;
use crate::{
    place_entry::{PlaceEntry, PlaceKey, entries},
    test_machine::{STICK, partition, sata, volume},
};

fn quick() -> Test {
    Test {
        kind: Kind::Quick(Quick::default()),
        limit: None,
    }
}

fn paths(root: &Path) -> Paths {
    Paths {
        data: root.join("data"),
        state: root.join("state"),
        own_storage: root.join("data"),
    }
}

/// How a test at `target` ends that does not begin.
fn end(bench: &Bench, paths: &Paths, target: &Target) -> StartError {
    let (_stop, told) = start(bench.clone(), paths.clone(), quick(), target.clone()).unwrap();
    match told.recv_blocking().unwrap() {
        Told::Ended(ended) => ended.expect_err("it began"),
        Told::Events(events) => panic!("it began: {events:?}"),
        Told::CalledOff => panic!("nobody stopped it"),
    }
}

/// The entries of the computer of `root`, with the folder at `folder` picked.
fn seen(root: &Root, paths: &Paths, folder: &str) -> Vec<PlaceEntry> {
    let folder = read_folder(root, folder);
    let snapshot = Snapshot::read(root, &paths.own_storage.to_string_lossy());
    entries(root, &snapshot, folder.value())
}

fn target(seen: &[PlaceEntry], is_wanted: impl Fn(&PlaceKey) -> bool) -> Target {
    let entry = seen.iter().find(|entry| is_wanted(&entry.key));
    entry.unwrap().target().unwrap()
}

/// Nothing is written: neither place takes a test.
#[test]
fn a_test_that_cannot_begin_says_why() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths(directory.path());
    let bench = Bench::live();
    let folder = |path: &str| {
        target(&seen(&bench.root, &paths, path), |key| {
            *key == PlaceKey::Folder
        })
    };

    let gone = directory.path().join("gone");
    fs::create_dir(&gone).unwrap();
    let target = folder(gone.to_str().unwrap());
    fs::remove_dir(&gone).unwrap();
    assert!(matches!(
        end(&bench, &paths, &target),
        StartError::PlaceChanged
    ));
    assert!(!paths.data.exists() && !paths.state.exists());
    // The kernel's own filesystem, where nobody can make a file.
    assert!(matches!(
        end(&bench, &paths, &folder("/proc")),
        StartError::Refused(
            Refusal::NoAccess
                | Refusal::ReadOnly
                | Refusal::FioMissing
                | Refusal::NotEnoughSpace { .. }
        )
    ));
}

const PROJECTS: &str = "/run/media/alex/KINGSTON/Projects";

/// A computer whose filesystems have the UUIDs `home` and `stick`, with a folder on the stick.
fn computer(paths: &Paths, home: &str, stick: &str) -> Bench {
    let mut machine = Machine::new();
    for model in ["Internal", "DataTraveler 2.0"] {
        machine.disk(&sata(model, 500_000_000_000));
    }
    for (point, disk, uuid) in [("/", 0, home), (STICK, 1, stick)] {
        machine.mount(&Volume {
            uuid: Some(uuid.to_owned()),
            ..volume(point, partition(disk))
        });
    }
    machine.folder_on(PROJECTS, STICK);
    machine.folder_on(&paths.own_storage.to_string_lossy(), "/");
    Bench {
        root: machine.root(),
        fio: Fio {
            program: "/nowhere/fio".into(),
            guard: "/nowhere/guard".into(),
        },
        ..Bench::live()
    }
}

/// The window still shows what was there before: another filesystem at the same path is not tested, and gets no
/// file of the application either.
#[test]
fn another_filesystem_at_the_place_is_not_tested() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths(directory.path());
    let before = computer(&paths, "uuid-home", "uuid-stick");
    let seen = seen(&before.root, &paths, PROJECTS);
    let home = target(&seen, |key| *key == PlaceKey::OwnStorage);
    let folder = target(&seen, |key| *key == PlaceKey::Folder);
    let stick = target(
        &seen,
        |key| matches!(key, PlaceKey::Mount { point, .. } if point == STICK),
    );
    let other_stick = computer(&paths, "uuid-home", "uuid-other");
    let other_home = computer(&paths, "uuid-other", "uuid-stick");
    for (now, target) in [
        (&other_stick, &stick),
        (&other_stick, &folder),
        (&other_home, &home),
    ] {
        let error = end(now, &paths, target);
        assert!(
            matches!(error, StartError::PlaceChanged),
            "{target:?}: {error}"
        );
        assert!(!paths.data.exists() && !paths.state.exists());
    }
    // The control: each is tested where nothing about it has changed.
    for (now, target) in [
        (&other_home, &stick),
        (&other_home, &folder),
        (&other_stick, &home),
    ] {
        let error = end(now, &paths, target);
        assert!(
            matches!(error, StartError::Refused(Refusal::FioMissing)),
            "{target:?}: {error}"
        );
    }
}

/// Whether the drains of the test below return.
static IS_LET_GO: AtomicBool = AtomicBool::new(false);
static RETURNED: AtomicUsize = AtomicUsize::new(0);

fn held() {
    while !IS_LET_GO.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(1));
    }
    RETURNED.fetch_add(1, Ordering::SeqCst);
}

/// The place takes no test, so a worker that went on would say so.
#[test]
fn a_test_waits_for_the_settings_or_for_a_stop() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths(directory.path());
    let bench = Bench {
        drain: held,
        ..computer(&paths, "uuid-home", "uuid-stick")
    };
    let seen = seen(&bench.root, &paths, PROJECTS);
    let home = target(&seen, |key| *key == PlaceKey::OwnStorage);
    let begin = || start(bench.clone(), paths.clone(), quick(), home.clone()).unwrap();

    let (stop, called_off) = begin();
    stop.ask();
    assert!(matches!(called_off.recv_blocking(), Ok(Told::CalledOff)));
    assert_eq!(RETURNED.load(Ordering::SeqCst), 0, "it is still held");
    called_off.recv_blocking().unwrap_err();

    let (_stop, waiting) = begin();
    thread::sleep(Duration::from_millis(50));
    assert!(waiting.is_empty(), "nothing begins");
    assert!(!paths.data.exists() && !paths.state.exists());
    IS_LET_GO.store(true, Ordering::SeqCst);
    assert!(matches!(
        waiting.recv_blocking(),
        Ok(Told::Ended(Err(StartError::Refused(Refusal::FioMissing))))
    ));
}
