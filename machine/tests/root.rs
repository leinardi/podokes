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

//! The operations of a root, live on a directory of files.

use std::{fs, os::unix::fs::PermissionsExt as _};

use machine::{Bound, Failure, Fakes, Root, recording::Recorder, test_util::Tree};

#[test]
fn links_stay_inside_the_root() {
    let tree = Tree::new();
    tree.file("/sys/devices/disk/size", "8\n")
        .link("/sys/block/sda", "../devices/disk")
        .link("/sys/block/absolute", "/sys/devices/disk")
        .link("/sys/block/outside", "../../../../../sys/devices/disk")
        .link("/sys/loop", "/sys/loop");
    let root = Root::live(tree.path());
    for path in ["sda", "absolute", "outside"] {
        let size = root.read_text(&format!("/sys/block/{path}/size"), Bound::ATTRIBUTE);
        assert_eq!(size.as_deref(), Ok("8\n"), "{path}");
    }
    assert_eq!(
        root.real_path("/sys/block/sda/../disk").as_deref(),
        Ok("/sys/devices/disk")
    );
    assert_eq!(
        root.read_text("/sys/loop", Bound::ATTRIBUTE),
        Err(Failure::Unreadable { errno: Some(40) })
    );
}

#[test]
fn failures_are_told_apart() {
    let tree = Tree::new();
    tree.file("/sys/text", "x".repeat(20))
        .file("/sys/bytes", [0xFF, 0xFE]);
    tree.file("/sys/secret", "x");
    fs::set_permissions(
        tree.path().join("sys/secret"),
        fs::Permissions::from_mode(0o000),
    )
    .expect("the mode is set");
    let fakes = Fakes::new().failure("/sys/empty", Failure::NoValueNow);
    let root = Root::live_with(tree.path(), fakes);
    let bound = Bound::bytes(8);
    assert_eq!(root.read_text("/sys/none", bound), Err(Failure::Absent));
    assert_eq!(
        root.read_text("/sys/text", bound),
        Err(Failure::TooLarge { bound })
    );
    assert_eq!(root.read_text("/sys/bytes", bound), Err(Failure::NotText));
    assert_eq!(
        root.read_text("/sys/empty", bound),
        Err(Failure::NoValueNow)
    );
    // The administrator reads every file.
    if fs::read(tree.path().join("sys/secret")).is_err() {
        assert_eq!(root.read_text("/sys/secret", bound), Err(Failure::Denied));
    }
}

#[test]
fn the_probes_ask_the_system() {
    let tree = Tree::new();
    tree.dir("/media/disk").file("/proc/self/x", "");
    let root = Root::live(tree.path());
    let space = root
        .statvfs("/media/disk")
        .expect("a directory is on a filesystem");
    assert!(
        space.total >= space.free && space.free >= space.available,
        "{space:?}"
    );
    assert!(!space.read_only);
    assert_eq!(root.writable("/media/disk"), Ok(true));
    assert_eq!(root.statvfs("/media/none"), Err(Failure::Absent));
    assert_eq!(root.writable("/media/none"), Err(Failure::Absent));
    assert_eq!(root.mount_id_of("/media/none"), Err(Failure::Absent));

    // The mount ID is the one of the mount table, for the root of this machine.
    let system = Root::live("/");
    let id = system.mount_id_of("/").expect("Linux 5.8 or later");
    let table = system
        .read_fresh("/proc/self/mountinfo", Bound::MOUNTINFO)
        .expect("a mount table");
    let table = String::from_utf8_lossy(&table).into_owned();
    let found = table.lines().any(|line| {
        let fields: Vec<&str> = line.split(' ').collect();
        fields.first() == Some(&id.to_string().as_str()) && fields.get(4) == Some(&"/")
    });
    assert!(found, "the mount {id} is not at / in the mount table");
}

#[test]
fn a_directory_without_write_permission_is_not_writable() {
    let tree = Tree::new();
    tree.dir("/media/disk");
    let directory = tree.path().join("media/disk");
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o555)).expect("the mode is set");
    // The administrator writes anywhere.
    if fs::write(directory.join("probe"), "").is_err() {
        assert_eq!(Root::live(tree.path()).writable("/media/disk"), Ok(false));
    }
}

#[test]
fn only_fresh_reads_see_a_change_while_recording() {
    let tree = Tree::new();
    tree.file("/proc/self/table", "one")
        .file("/sys/size", "one");
    let recorder = Recorder::new(tree.path());
    let root = recorder.root();
    let read = |path| root.read_text(path, Bound::ATTRIBUTE).expect("a file");
    let fresh = |path| root.read_fresh(path, Bound::ATTRIBUTE).expect("a file");
    assert_eq!(
        (read("/sys/size"), fresh("/proc/self/table")),
        ("one".into(), b"one".into())
    );
    tree.file("/proc/self/table", "two")
        .file("/sys/size", "two");
    assert_eq!(
        (read("/sys/size"), fresh("/proc/self/table")),
        ("one".into(), b"two".into())
    );
}
