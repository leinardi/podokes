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
    os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink},
    path::Path,
};

use rustix::fs::CWD;
use tempfile::TempDir;

use super::*;
use crate::{
    crash::{
        Point,
        tests::{dying_at, failing_at},
    },
    lock::ActiveRun,
    schedule::Folder,
    test::MIB,
};

/// A place in a temporary directory, with the application's own directories beside it.
struct Bed {
    dir: TempDir,
    run: ActiveRun,
}

impl Bed {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("place")).unwrap();
        let run = ActiveRun::acquire(&dir.path().join("data")).unwrap();
        Self { dir, run }
    }

    fn place(&self) -> PathBuf {
        self.dir.path().join("place")
    }

    fn location(&self) -> Location {
        let mount_id = folder::Node::of(fs::File::open(self.place()).unwrap())
            .unwrap()
            .mount_id;
        Location {
            directory: self.place(),
            mount_point: self.place(),
            mount_id,
            mount_root: "/".to_owned(),
            identity: PlaceIdentity::FileSystem("uuid-1".to_owned()),
            file_system: "ext4".to_owned(),
        }
    }

    /// The same place on a filesystem that numbers its inodes anew at every mount.
    fn exfat(&self) -> Location {
        Location {
            file_system: "exfat".to_owned(),
            ..self.location()
        }
    }

    fn state(&self) -> PathBuf {
        self.dir.path().join("state")
    }

    /// The list as a new start of the application reads it.
    fn pending(&self) -> Pending<'_> {
        Pending::open(&self.state(), &self.run).unwrap()
    }

    /// Makes a folder with a test file and leaves it, as a crash during a run does.
    fn abandon(&self, location: Location) -> PathBuf {
        let folder = RunFolder::create(&mut self.pending(), location, id()).unwrap();
        fs::write(folder.file_path(Folder::Drive), "data").unwrap();
        folder.path()
    }

    /// What the next start does.
    fn recover(&self, locations: &[Location]) -> Vec<Outcome> {
        recover(&mut self.pending(), locations, None)
            .into_iter()
            .map(|recovered| recovered.outcome)
            .collect()
    }

    fn is_empty(&self) -> bool {
        fs::read_dir(self.place()).unwrap().next().is_none()
    }
}

fn id() -> RunId {
    "00112233445566778899aabbccddeeff".parse().unwrap()
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|item| item.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_clean_end_leaves_nothing() {
    let bed = Bed::new();
    let mut pending = bed.pending();
    let folder = RunFolder::create(&mut pending, bed.location(), id()).unwrap();
    assert_eq!(
        folder.path(),
        bed.place()
            .join(".podokes-00112233445566778899aabbccddeeff")
    );
    assert_eq!(names(&folder.path()), [MARKER]);
    let mode = fs::metadata(folder.path()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
    assert_eq!(folder.check(), Ok(()));
    let file = folder.new_file(Folder::Drive).unwrap();
    let progress = Progress::new(4 * MIB);
    let written = write(&file, &progress, Layout::default()).unwrap();
    assert_eq!(
        written,
        Written {
            bytes: 4 * MIB,
            is_complete: true
        }
    );
    assert_eq!(
        fs::metadata(folder.file_path(Folder::Drive)).unwrap().len(),
        4 * MIB
    );
    assert_eq!(folder.remove(&mut pending).unwrap(), Outcome::Removed);
    assert!(pending.is_empty());
    assert!(bed.pending().is_empty());
    assert!(bed.is_empty());
}

#[test]
fn a_round_starts_with_a_new_file() {
    let bed = Bed::new();
    let folder = RunFolder::create(&mut bed.pending(), bed.location(), id()).unwrap();
    drop(folder.new_file(Folder::Drive).unwrap());
    // Never the file of the last round.
    folder.new_file(Folder::Drive).unwrap_err();
    folder.remove_files().unwrap();
    folder.new_file(Folder::Drive).unwrap();
}

#[test]
fn a_crash_while_the_folder_is_made_leaves_at_most_an_empty_folder() {
    // The point, how often it is passed before, what the next start does, what is left.
    let unmarked = Outcome::Dropped(Left::Unmarked);
    let absent = Outcome::Dropped(Left::NoFolder);
    for (point, passes, outcome, leaves_folder) in [
        // The first change of the list is the reservation, the second the inode.
        (Point::TemporaryWritten, 0, None, false),
        (Point::Renamed, 0, Some(absent), false),
        (Point::Reserved, 0, Some(absent), false),
        (Point::FolderMade, 0, Some(unmarked), true),
        (Point::MarkerMade, 0, Some(unmarked), true),
        (Point::Marked, 0, Some(Outcome::Removed), false),
        (Point::TemporaryWritten, 1, Some(Outcome::Removed), false),
        (Point::Renamed, 1, Some(Outcome::Removed), false),
    ] {
        for location in [Bed::location, Bed::exfat] {
            let bed = Bed::new();
            let location = location(&bed);
            let (result, died) = dying_at(point, passes, || {
                RunFolder::create(&mut bed.pending(), location.clone(), id()).map(drop)
            });
            assert!(died, "{point:?}");
            result.unwrap_err();
            assert_eq!(
                bed.recover(std::slice::from_ref(&location)),
                Vec::from_iter(outcome),
                "{point:?} {passes}"
            );
            assert!(bed.pending().is_empty(), "{point:?} {passes}");
            assert_eq!(bed.is_empty(), !leaves_folder, "{point:?} {passes}");
        }
    }
}

#[test]
fn a_failure_while_the_folder_is_made_leaves_nothing() {
    for point in [
        Point::FolderMade,
        Point::MarkerMade,
        Point::Marked,
        Point::Owned,
    ] {
        for location in [Bed::location, Bed::exfat] {
            let bed = Bed::new();
            let location = location(&bed);
            failing_at(point, || {
                RunFolder::create(&mut bed.pending(), location, id()).map(drop)
            })
            .unwrap_err();
            assert!(bed.is_empty(), "{point:?}");
            assert!(bed.pending().is_empty(), "{point:?}");
        }
    }
}

#[test]
fn a_crash_after_such_a_failure_is_cleaned_up_by_the_next_start() {
    for point in [
        Point::RemovalNoted,
        Point::FilesRemoved,
        Point::MarkerRemoved,
        Point::FolderRemoved,
        Point::RemovalSynced,
    ] {
        for location in [Bed::location, Bed::exfat] {
            let bed = Bed::new();
            let location = location(&bed);
            let (result, died) = dying_at(point, 0, || {
                failing_at(Point::Owned, || {
                    RunFolder::create(&mut bed.pending(), location.clone(), id()).map(drop)
                })
            });
            assert!(died, "{point:?}");
            result.unwrap_err();
            assert!(!bed.pending().is_empty(), "{point:?}");
            bed.recover(&[location]);
            assert!(bed.is_empty(), "{point:?}");
            assert!(bed.pending().is_empty(), "{point:?}");
        }
    }
}

#[test]
fn a_removal_that_was_interrupted_is_finished_by_the_next_start() {
    let gone = Outcome::Dropped(Left::NoFolder);
    for (point, passes, outcome) in [
        // The first change of the list says that it is being removed, the second drops the entry.
        (Point::TemporaryWritten, 0, Some(Outcome::Removed)),
        (Point::Renamed, 0, Some(Outcome::Removed)),
        (Point::RemovalNoted, 0, Some(Outcome::Removed)),
        (Point::FilesRemoved, 0, Some(Outcome::Removed)),
        (Point::MarkerRemoved, 0, Some(Outcome::Removed)),
        (Point::FolderRemoved, 0, Some(gone)),
        (Point::RemovalSynced, 0, Some(gone)),
        (Point::TemporaryWritten, 1, Some(gone)),
        (Point::Renamed, 1, None),
    ] {
        for location in [Bed::location, Bed::exfat] {
            let bed = Bed::new();
            let location = location(&bed);
            let mut pending = bed.pending();
            let folder = RunFolder::create(&mut pending, location.clone(), id()).unwrap();
            fs::write(folder.file_path(Folder::Drive), "data").unwrap();
            let (result, died) = dying_at(point, passes, || folder.remove(&mut pending));
            assert!(died, "{point:?}");
            result.unwrap_err();
            assert_eq!(
                bed.recover(std::slice::from_ref(&location)),
                Vec::from_iter(outcome),
                "{point:?} {passes}"
            );
            assert!(bed.pending().is_empty(), "{point:?} {passes}");
            assert!(bed.is_empty(), "{point:?} {passes}");
        }
    }
}

#[test]
fn a_removed_folder_is_synced_before_its_entry_is_dropped() {
    let bed = Bed::new();
    let mut pending = bed.pending();
    let folder = RunFolder::create(&mut pending, bed.location(), id()).unwrap();
    let (_, died) = dying_at(Point::FolderRemoved, 0, || folder.remove(&mut pending));
    assert!(died);
    assert!(bed.is_empty());
    // Dying after the sync of the next start shows that it comes before the entry goes.
    let (outcomes, died) = dying_at(Point::RemovalSynced, 0, || bed.recover(&[bed.location()]));
    assert!(died);
    assert_eq!(outcomes, [Outcome::Kept(Kept::Failed)]);
    assert!(!bed.pending().is_empty());
    assert_eq!(
        bed.recover(&[bed.location()]),
        [Outcome::Dropped(Left::NoFolder)]
    );
}

#[test]
fn a_crash_during_a_run_is_cleaned_up_by_the_next_start() {
    let bed = Bed::new();
    for location in [bed.location(), bed.exfat()] {
        let path = bed.abandon(location.clone());
        let file_bytes = fs::metadata(path.join(TEST_FILE)).unwrap().len();
        assert_ne!(file_bytes, 0);
        assert!(Pending::may_have_folders(&bed.state()));
        let mut pending = bed.pending();
        assert_eq!(
            recover(&mut pending, &[location], None),
            [Recovered {
                run: id(),
                path: Some(path),
                file_bytes,
                outcome: Outcome::Removed
            }]
        );
        assert!(bed.is_empty());
        assert!(!Pending::may_have_folders(&bed.state()));
    }
}

#[test]
fn a_folder_that_exists_is_not_ours() {
    let bed = Bed::new();
    let theirs = bed.place().join(id().folder_name());
    fs::create_dir(&theirs).unwrap();
    fs::write(theirs.join(TEST_FILE), "theirs").unwrap();
    assert!(matches!(
        RunFolder::create(&mut bed.pending(), bed.location(), id()),
        Err(CreateError::Exists)
    ));
    assert!(bed.pending().is_empty());
    assert_eq!(names(&theirs), [TEST_FILE]);
    // Nor when the application died before it could say so.
    let (_, died) = dying_at(Point::TemporaryWritten, 1, || {
        RunFolder::create(&mut bed.pending(), bed.location(), id()).map(drop)
    });
    assert!(died);
    assert_eq!(
        bed.recover(&[bed.location()]),
        [Outcome::Dropped(Left::Unmarked)]
    );
    assert_eq!(names(&theirs), [TEST_FILE]);
}

#[test]
fn a_folder_that_was_replaced_is_left_alone() {
    let bed = Bed::new();
    let replace = |location: &Location, marker: Option<&str>| {
        let path = bed.abandon(location.clone());
        fs::rename(&path, bed.dir.path().join("moved")).unwrap();
        fs::create_dir(&path).unwrap();
        if let Some(marker) = marker {
            fs::write(path.join(MARKER), marker).unwrap();
        }
        fs::write(path.join(TEST_FILE), "theirs").unwrap();
        path
    };
    let other = "ffeeddccbbaa99887766554433221100";
    let not_ours = [Outcome::Dropped(Left::NotOurs)];
    for (location, marker) in [
        (bed.location(), None),
        (bed.location(), Some(other)),
        // The right marker does not make up for another inode.
        (bed.location(), Some(id().as_str())),
        (bed.exfat(), None),
        (bed.exfat(), Some(other)),
        (bed.exfat(), Some(&id().as_str()[1..])),
        (bed.exfat(), Some(&format!("{}0", id()))),
    ] {
        let path = replace(&location, marker);
        assert_eq!(bed.recover(&[location]), not_ours, "{marker:?}");
        assert!(bed.pending().is_empty());
        assert_eq!(fs::read_to_string(path.join(TEST_FILE)).unwrap(), "theirs");
        fs::remove_dir_all(&path).unwrap();
        fs::remove_dir_all(bed.dir.path().join("moved")).unwrap();
    }
}

#[test]
fn a_replaced_folder_is_left_alone_in_the_middle_of_a_removal() {
    for location in [Bed::location, Bed::exfat] {
        let bed = Bed::new();
        let location = location(&bed);
        let mut pending = bed.pending();
        let folder = RunFolder::create(&mut pending, location.clone(), id()).unwrap();
        let path = folder.path();
        let (_, died) = dying_at(Point::MarkerRemoved, 0, || folder.remove(&mut pending));
        assert!(died);
        fs::rename(&path, bed.dir.path().join("moved")).unwrap();
        fs::create_dir(&path).unwrap();
        fs::write(path.join(TEST_FILE), "theirs").unwrap();
        assert_eq!(bed.recover(&[location]), [Outcome::Dropped(Left::NotOurs)]);
        assert_eq!(names(&path), [TEST_FILE]);
    }
}

#[test]
fn a_link_in_place_of_the_folder_is_not_followed() {
    let bed = Bed::new();
    let path = bed.abandon(bed.location());
    let moved = bed.dir.path().join("moved");
    fs::rename(&path, &moved).unwrap();
    symlink(&moved, &path).unwrap();
    assert_eq!(
        bed.recover(&[bed.location()]),
        [Outcome::Dropped(Left::NotOurs)]
    );
    assert_eq!(names(&moved), [MARKER, TEST_FILE]);
    assert!(path.is_symlink());
}

#[test]
fn links_in_the_folder_are_removed_and_not_followed() {
    let bed = Bed::new();
    let theirs = bed.dir.path().join("theirs");
    fs::create_dir(&theirs).unwrap();
    fs::write(theirs.join(TEST_FILE), "theirs").unwrap();
    let path = bed.abandon(bed.location());
    fs::remove_file(path.join(TEST_FILE)).unwrap();
    symlink(theirs.join(TEST_FILE), path.join(TEST_FILE)).unwrap();
    assert_eq!(bed.recover(&[bed.location()]), [Outcome::Removed]);
    // A link in place of the subfolder is something else, and stays.
    let path = bed.abandon(bed.location());
    symlink(&theirs, path.join(NO_COW)).unwrap();
    assert_eq!(
        bed.recover(&[bed.location()]),
        [Outcome::Kept(Kept::HoldsOthers)]
    );
    assert_eq!(names(&path), [MARKER, NO_COW]);
    assert_eq!(names(&theirs), [TEST_FILE]);
}

#[test]
fn what_is_not_ours_in_the_folder_stays() {
    for location in [Bed::location, Bed::exfat] {
        let bed = Bed::new();
        let location = location(&bed);
        let path = bed.abandon(location.clone());
        fs::write(path.join("notes.txt"), "theirs").unwrap();
        let kept = [Outcome::Kept(Kept::HoldsOthers)];
        assert_eq!(bed.recover(std::slice::from_ref(&location)), kept);
        assert_eq!(names(&path), [MARKER, "notes.txt"]);
        // It is tried again, and done once the other file is gone.
        assert_eq!(bed.recover(std::slice::from_ref(&location)), kept);
        fs::remove_file(path.join("notes.txt")).unwrap();
        assert_eq!(bed.recover(&[location]), [Outcome::Removed]);
        assert!(bed.is_empty());
    }
}

#[test]
fn the_subfolder_goes_with_its_file() {
    // Its attribute needs Btrfs; its removal does not.
    let bed = Bed::new();
    let path = bed.abandon(bed.location());
    fs::create_dir(path.join(NO_COW)).unwrap();
    fs::write(path.join(NO_COW).join(TEST_FILE), "data").unwrap();
    assert_eq!(bed.recover(&[bed.location()]), [Outcome::Removed]);
    assert!(bed.is_empty());
}

#[test]
fn a_place_that_is_away_keeps_its_entry_until_the_same_one_is_back() {
    let bed = Bed::new();
    let path = bed.abandon(bed.location());
    let away = [Outcome::Kept(Kept::NotMounted)];
    assert_eq!(bed.recover(&[]), away);
    // Another filesystem at the same path, and another subvolume of the same one.
    let another = Location {
        identity: PlaceIdentity::FileSystem("uuid-2".to_owned()),
        ..bed.location()
    };
    let subvolume = Location {
        mount_root: "/@home".to_owned(),
        ..bed.location()
    };
    assert_eq!(bed.recover(&[another, subvolume]), away);
    assert!(path.join(TEST_FILE).exists());
    // Back, and mounted somewhere else.
    let back = bed.dir.path().join("elsewhere");
    fs::rename(bed.place(), &back).unwrap();
    let location = Location {
        directory: back.clone(),
        mount_point: back.clone(),
        mount_id: folder::Node::of(fs::File::open(&back).unwrap())
            .unwrap()
            .mount_id,
        ..Location {
            directory: PathBuf::new(),
            mount_point: PathBuf::new(),
            mount_id: 0,
            mount_root: "/".to_owned(),
            identity: PlaceIdentity::FileSystem("uuid-1".to_owned()),
            file_system: "ext4".to_owned(),
        }
    };
    assert_eq!(bed.recover(&[location]), [Outcome::Removed]);
    assert_eq!(names(&back), [""; 0]);
}

#[test]
fn a_mount_that_changed_since_it_was_read_is_not_touched() {
    let bed = Bed::new();
    let path = bed.abandon(bed.location());
    let stale = Location {
        mount_id: bed.location().mount_id + 1,
        ..bed.location()
    };
    assert_eq!(
        bed.recover(std::slice::from_ref(&stale)),
        [Outcome::Kept(Kept::NotMounted)]
    );
    assert!(path.join(TEST_FILE).exists());
    let other: RunId = "ffeeddccbbaa99887766554433221100".parse().unwrap();
    assert!(matches!(
        RunFolder::create(&mut bed.pending(), stale, other),
        Err(CreateError::PlaceChanged)
    ));
}

#[test]
fn a_device_name_does_not_prove_that_the_folder_is_gone() {
    let bed = Bed::new();
    for (source, outcome) in [
        ("/dev/sdb1", Outcome::Kept(Kept::PlaceUncertain)),
        ("nas:/share", Outcome::Dropped(Left::NoFolder)),
    ] {
        let location = Location {
            identity: PlaceIdentity::Mount {
                source: source.to_owned(),
                mount_point: "/mnt/x".to_owned(),
            },
            ..bed.location()
        };
        let path = bed.abandon(location.clone());
        fs::rename(&path, bed.dir.path().join("away")).unwrap();
        assert_eq!(bed.recover(std::slice::from_ref(&location)), [outcome]);
        fs::rename(bed.dir.path().join("away"), &path).unwrap();
        bed.recover(&[location]);
        fs::remove_dir_all(&path).ok();
    }
}

#[test]
fn the_folder_of_the_live_run_is_left_alone() {
    let bed = Bed::new();
    let path = bed.abandon(bed.location());
    let recovered = recover(&mut bed.pending(), &[bed.location()], Some(&id()));
    assert_eq!(recovered, []);
    assert!(path.join(TEST_FILE).exists());
}

#[test]
fn a_folder_that_moved_fails_the_check_before_a_job() {
    let bed = Bed::new();
    let folder = RunFolder::create(&mut bed.pending(), bed.location(), id()).unwrap();
    fs::rename(folder.path(), bed.place().join("moved")).unwrap();
    assert_eq!(folder.check(), Err(Gone));
    fs::create_dir(folder.path()).unwrap();
    assert_eq!(folder.check(), Err(Gone));
}

#[test]
fn a_list_that_is_not_understood_is_kept_and_not_used() {
    let entry = r#"{"run":"00112233445566778899aabbccddeeff","identity":{"file_system":"u"},"mount_root":"/","directory":"DIR","state":"reserved"}"#;
    let list = |directory: &str| {
        format!(
            r#"{{"format":1,"folders":[{}]}}"#,
            entry.replace("DIR", directory)
        )
    };
    let bed = Bed::new();
    let state = bed.dir.path().join("state");
    fs::create_dir(&state).unwrap();
    let file = state.join("pending.json");
    fs::write(&file, list("a/b")).unwrap();
    assert!(!bed.pending().is_empty());
    let bad = [
        "{".to_owned(),
        "[]".to_owned(),
        r#"{"format":2,"folders":"another thing"}"#.to_owned(),
        list("../a"),
        list("/etc"),
        list("a").replace("0011", "/../"),
        " ".repeat((1 << 20) + 1),
    ];
    for (number, text) in (1..).zip(&bad) {
        fs::write(&file, text).unwrap();
        assert!(bed.pending().is_empty());
        assert!(!file.exists());
        let aside = state.join(format!("pending.unreadable-{number}.json"));
        assert_eq!(&fs::read_to_string(aside).unwrap(), text);
    }
}

#[test]
fn a_folder_that_cannot_be_made_leaves_no_entry() {
    let bed = Bed::new();
    fs::set_permissions(bed.place(), fs::Permissions::from_mode(0o500)).unwrap();
    if fs::write(bed.place().join("probe"), "").is_ok() {
        // This user may write anywhere (a container's root): nothing to see here.
        return;
    }
    assert!(matches!(
        RunFolder::create(&mut bed.pending(), bed.location(), id()),
        Err(CreateError::Io(_))
    ));
    assert!(bed.pending().is_empty());
    fs::set_permissions(bed.place(), fs::Permissions::from_mode(0o700)).unwrap();
}

#[test]
fn an_inode_is_the_one_the_system_shows() {
    let bed = Bed::new();
    let opened = rustix::fs::openat(
        CWD,
        bed.place(),
        rustix::fs::OFlags::DIRECTORY,
        rustix::fs::Mode::empty(),
    )
    .unwrap();
    let node = folder::Node::of(opened).unwrap();
    assert_eq!(node.inode, fs::metadata(bed.place()).unwrap().ino());
}
