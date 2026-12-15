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

//! A capture is published only when it is clean and replays.

#[path = "common/mod.rs"]
mod common;
#[path = "../examples/capture/publish.rs"]
mod publish;

use std::{
    fs,
    path::{Path, PathBuf},
};

use common::{DRIVE, machine_fakes, machine_tree, read_all};
use machine::{
    Bound, Root, Snapshot,
    capture::{CheckError, Source, to_json},
    identity::Identity,
    inventory::{Inventory, Words},
    recording::Recording,
    test_util::Tree,
    validate::FindingKind,
};
use publish::CaptureError;

const OWN_STORAGE: &str = "/home/alexandra/.local/share/podokes";

/// Every private value of the synthetic machine.
const PRIVATE: [&str; 9] = [
    "S7KGNX0W123456",
    "eui.0025385b21404321",
    "0a1b2c3d-1111-4222-8333-444455556666",
    "0a1b2c3d111142228333444455556666",
    "1A2B-3C4D",
    "ffffaaaa-1111-4222-8333-444455557777",
    "alexandra",
    "tuxedo-tower",
    "fileserver",
];

fn source(tree: &Tree) -> Source {
    Source::new(tree.path(), OWN_STORAGE).with_fakes(machine_fakes())
}

/// Every file below `directory`, with its path from there.
fn files_below(directory: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut pending = vec![directory.to_owned()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(&next).unwrap_or_else(|error| panic!("a directory: {error}")) {
            let path = entry
                .unwrap_or_else(|error| panic!("an entry: {error}"))
                .path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let name = path
                    .strip_prefix(directory)
                    .unwrap_or_else(|error| panic!("below it: {error}"))
                    .to_owned();
                files.push((
                    name,
                    fs::read(path).unwrap_or_else(|error| panic!("a file: {error}")),
                ));
            }
        }
    }
    files
}

#[test]
fn a_published_capture_replays_and_holds_nothing_private() {
    let tree = machine_tree();
    let output = tempfile::tempdir().expect("a temporary directory");
    let directory = output.path().join("capture");
    publish::capture(&source(&tree), &directory, read_all).expect("a clean capture");

    let recording = Recording::load(&directory).expect("a recording");
    let own_storage = recording.own_storage().to_owned();
    assert_eq!(own_storage, "/home/USER/.local/share/podokes");
    let replayed = to_json(&read_all(&recording.into_root(), &own_storage)).expect("JSON");
    let snapshot = fs::read_to_string(directory.join(publish::SNAPSHOT)).expect("the snapshot");
    assert_eq!(replayed, snapshot);

    let files = files_below(&directory);
    assert!(files.len() > 8, "{files:?}");
    for (name, contents) in &files {
        let text = format!("{} {}", name.display(), String::from_utf8_lossy(contents));
        for value in PRIVATE {
            assert!(
                !text.to_lowercase().contains(&value.to_lowercase()),
                "{} holds {value}",
                name.display()
            );
        }
    }
    // What a test needs is still there: the relations, the labels and the types.
    assert!(
        snapshot.contains("/run/media/USER/REDACTED-UUID-"),
        "{snapshot}"
    );
    assert!(snapshot.contains("E:ID_FS_LABEL=Holiday"), "{snapshot}");
    let udev = files
        .iter()
        .find(|(name, _)| name.ends_with("run/udev/data/b8:1"))
        .map(|(_, contents)| String::from_utf8_lossy(contents).into_owned());
    assert!(
        udev.is_some_and(|udev| udev.contains("ebd0a0a2-b9e5-4433-87c0-68b6b72699c7")),
        "the type of the partition"
    );
}

/// That neither way of publishing `tree` with `read` gives anything, and why.
fn refused(tree: &Tree, read: impl Fn(&Root, &str) -> String + Copy) -> Vec<FindingKind> {
    let source = Source::new(tree.path(), OWN_STORAGE);
    let output =
        tempfile::tempdir().unwrap_or_else(|error| panic!("a temporary directory: {error}"));
    let captured = publish::capture(&source, &output.path().join("capture"), read);
    assert!(
        files_below(output.path()).is_empty(),
        "something was published"
    );
    let Err(CaptureError::Check(CheckError::Findings(findings))) = captured else {
        panic!("the capture gave {captured:?}");
    };
    let printed = publish::snapshot(&source, read);
    assert!(
        matches!(printed, Err(CheckError::Findings(_))),
        "{printed:?}"
    );
    for finding in &findings {
        let text = format!("{finding} {finding:?}");
        assert!(!text.contains("A1B2") && !text.contains("S7KG"), "{text}");
    }
    findings.into_iter().map(|finding| finding.kind).collect()
}

/// A drive whose serial number, too short to have an identifier's shape, no reader opens: so the
/// redactor does not know it.
fn unread_serial() -> Tree {
    let tree = machine_tree();
    tree.file(&format!("{DRIVE}/../serial"), "A1B2\n");
    tree
}

#[test]
fn a_value_the_redactor_misses_in_a_file_is_refused() {
    let tree = unread_serial();
    tree.file("/sys/block/note", "drive A1B2\n");
    let kinds = refused(&tree, |root, _| {
        root.read_text("/sys/block/note", Bound::ATTRIBUTE)
            .unwrap_or_default()
    });
    assert!(kinds.contains(&FindingKind::PrivateValue), "{kinds:?}");
}

#[test]
fn a_value_the_redactor_misses_in_a_probed_path_is_refused() {
    let tree = unread_serial();
    tree.dir("/media/A1B2");
    let kinds = refused(&tree, |root, _| {
        format!("{:?}", root.statvfs("/media/A1B2").is_ok())
    });
    assert_eq!(kinds, [FindingKind::PrivateValue]);
}

#[test]
fn a_listed_value_and_an_identifiers_shape_are_refused() {
    let tree = machine_tree();
    tree.file("/sys/block/note", "Kitchen S9X1Y2Z3W4\n");
    let read = |root: &Root, _: &str| root.read_text("/sys/block/note", Bound::ATTRIBUTE).is_ok();
    let shapes = |source: Source| match publish::snapshot(&source, read) {
        Err(CheckError::Findings(findings)) => findings.len(),
        other => panic!("{other:?}"),
    };
    let source = || Source::new(tree.path(), OWN_STORAGE);
    assert_eq!(shapes(source()), 1);
    assert_eq!(shapes(source().with_private_list("# mine\nkitchen\n")), 2);
    assert_eq!(shapes(source().with_private_list("hen")), 1, "not a word");
}

#[test]
fn a_redaction_that_changes_a_value_is_refused() {
    let tree = machine_tree();
    let length = |root: &Root, _: &str| {
        root.read_text("/sys/class/nvme/nvme0/serial", Bound::ATTRIBUTE)
            .map(|serial| serial.len())
    };
    let captured = publish::snapshot(&Source::new(tree.path(), OWN_STORAGE), length);
    assert!(matches!(captured, Err(CheckError::Changed)), "{captured:?}");
}

#[test]
fn an_output_that_exists_is_left_alone() {
    let tree = machine_tree();
    let output = tempfile::tempdir().expect("a temporary directory");
    let captured = publish::capture(&source(&tree), output.path(), read_all);
    assert!(
        matches!(captured, Err(CaptureError::Exists(_))),
        "{captured:?}"
    );
}

#[test]
fn a_listed_value_of_any_length_is_refused() {
    let tree = machine_tree();
    tree.file("/sys/block/note", "for kim\n");
    let source = Source::new(tree.path(), OWN_STORAGE).with_private_list("kim");
    let read = |root: &Root, _: &str| root.read_text("/sys/block/note", Bound::ATTRIBUTE).is_ok();
    let printed = publish::snapshot(&source, read);
    assert!(
        matches!(printed, Err(CheckError::Findings(_))),
        "{printed:?}"
    );
}

#[test]
fn a_missed_serial_number_is_never_shown() {
    // The serial number no reader opens has the shape of one, so it is found twice.
    let tree = machine_tree();
    tree.dir("/media/S7KGNX0W123456")
        .file("/sys/block/note", "S7KGNX0W123456\n");
    let kinds = refused(&tree, |root, _| {
        let seen = root.statvfs("/media/S7KGNX0W123456").is_ok();
        format!(
            "{seen} {:?}",
            root.read_text("/sys/block/note", Bound::ATTRIBUTE).is_ok()
        )
    });
    assert!(kinds.contains(&FindingKind::PrivateValue), "{kinds:?}");
    let hidden = |kind: &FindingKind| matches!(kind, FindingKind::Shape { text: None, .. });
    assert!(kinds.iter().any(hidden), "{kinds:?}");
}

#[test]
fn a_serial_number_that_is_not_text_is_refused_or_gone() {
    let tree = machine_tree();
    tree.file(&format!("{DRIVE}/../serial"), b"A1B2C3\xff\n")
        .file("/sys/block/note", "A1B2C3\n");
    let serial = "/sys/class/nvme/nvme0/serial";
    let read = |root: &Root, _: &str| root.read_text(serial, Bound::ATTRIBUTE);
    let source = Source::new(tree.path(), OWN_STORAGE);
    let snapshot = publish::snapshot(&source, read)
        .expect("nothing of it is left")
        .snapshot;
    assert!(snapshot.contains("not_text"), "{snapshot}");
    refused(&tree, |root, _| {
        root.read_text("/sys/block/note", Bound::ATTRIBUTE)
            .unwrap_or_default()
    });
}

#[test]
fn a_login_that_is_a_word_of_the_kernel_or_of_the_redaction_can_be_captured() {
    for login in ["user", "block"] {
        let tree = machine_tree();
        tree.file(
            "/etc/passwd",
            format!("{login}:x:1000:1000:A:/home/{login}:/bin/sh\n"),
        )
        .dir(&format!("/media/{login}"));
        let source = Source::new(tree.path(), format!("/home/{login}/.local/share/podokes"));
        let read = |root: &Root, own_storage: &str| {
            let home = own_storage.split('/').nth(2).unwrap_or_default().to_owned();
            let stat = root.read_text("/sys/block/nvme0n1/stat", Bound::ATTRIBUTE);
            let writable = root.writable(&format!("/media/{home}"));
            (own_storage.to_owned(), stat, writable)
        };
        let snapshot = publish::snapshot(&source, read)
            .unwrap_or_else(|error| panic!("{login}: {error}"))
            .snapshot;
        assert!(snapshot.contains("/home/USER/.local"), "{snapshot}");
        assert!(!snapshot.contains(&format!("/{login}/")), "{snapshot}");
    }
}

#[test]
fn a_share_is_checked_by_its_servers_name() {
    let tree = machine_tree();
    tree.file(
        "/proc/self/mountinfo",
        "41 22 0:50 / /mnt/attic rw - fuse.sshfs alexandra@attic: rw\n",
    )
    .dir("/mnt/attic");
    // The mount table is not read, so the redactor does not know the server.
    let kinds = refused(&tree, |root, _| {
        format!("{:?}", root.writable("/mnt/attic"))
    });
    assert_eq!(kinds, [FindingKind::PrivateValue]);
}

/// The support report names no folder and no volume, and the readers still find the same places on the same drives. A
/// label can be a word of the model of its drive, which stays.
#[test]
fn the_names_of_places_can_be_hidden() {
    let tree = machine_tree();
    let table = "\
22 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw,errors=remount-ro
40 22 8:1 / /run/media/alexandra/Secret\\040Films rw,nosuid shared:9 - vfat /dev/sda1 rw,uid=1000
41 22 8:2 /Harbor /media/Samsung rw - ext4 /dev/sdb1 rw
42 22 0:45 /@home /mnt/pool rw - btrfs /dev/sdc1 rw,subvol=/@home
";
    tree.file("/proc/self/mountinfo", table)
        .dir("/run/media/alexandra/Secret Films")
        .dir("/media/Samsung")
        .dir("/mnt/pool")
        .file(
            "/run/udev/data/b8:2",
            "E:ID_FS_LABEL=Samsung\nE:ID_FS_TYPE=ext4\n",
        )
        .file("/run/udev/data/b8:1", "E:ID_FS_LABEL=Secret_Films\n");
    let source = Source::new(tree.path(), OWN_STORAGE);
    let read = |root: &Root, own_storage: &str| {
        let model = root.read_text("/sys/class/nvme/nvme0/model", Bound::ATTRIBUTE);
        (Snapshot::read(root, own_storage), model)
    };
    let known = publish::snapshot(&source, read).expect("a clean capture");
    let all = |capture: &machine::capture::Capture| {
        let mut all = capture.recording.manifest_json() + &capture.snapshot;
        for file in capture.recording.files() {
            all.push_str(&String::from_utf8_lossy(file.contents));
        }
        all
    };
    for name in ["Secret\\040Films", "Secret_Films", "Harbor", "/mnt/pool"] {
        assert!(all(&known).contains(name), "{name} is there without it");
    }
    let hidden = publish::snapshot(&source.without_place_names(), read).expect("a clean capture");
    let all = all(&hidden);
    for name in [
        "Secret",
        "Films",
        "Harbor",
        "pool",
        "podokes",
        "/media/Samsung",
    ] {
        assert!(!all.contains(name), "{name} is in {all}");
    }
    assert!(all.contains("Samsung SSD 990 PRO 2TB") && all.contains("/@home"));
    let places = |capture: &machine::capture::Capture| {
        let snapshot: serde_json::Value =
            serde_json::from_str(&capture.snapshot).expect("a snapshot");
        snapshot[0]["places"]["value"]
            .as_array()
            .map_or(0, Vec::len)
    };
    assert_eq!(places(&hidden), places(&known));
    // The own storage, and the four mounts.
    assert_eq!(places(&hidden), 5);
}

/// The check knows the places by itself: what the redactor was not told is found.
#[test]
fn a_place_that_was_missed_is_refused() {
    let tree = machine_tree();
    tree.dir("/mnt/attic")
        .file("/run/udev/data/b8:1", "E:ID_FS_LABEL=Holiday\n");
    let table = "41 22 8:2 / /mnt/attic rw - ext4 /dev/sdb1 rw\n";
    tree.file("/proc/self/mountinfo", table);
    // The mount table is not read, so the redactor does not know the place.
    let source = Source::new(tree.path(), OWN_STORAGE).without_place_names();
    let captured = publish::snapshot(&source, |root: &Root, _: &str| {
        root.writable("/mnt/attic").is_ok()
    });
    let Err(CheckError::Findings(findings)) = captured else {
        panic!("{captured:?}");
    };
    assert_eq!(findings[0].kind, FindingKind::PrivateValue);
    // And a label that is only in the snapshot.
    let captured = publish::snapshot(
        &source,
        |_: &Root, _: &str| serde_json::json!({ "label": "Holiday" }),
    );
    assert!(
        matches!(captured, Err(CheckError::Findings(_))),
        "{captured:?}"
    );
}

#[test]
fn an_installed_package_is_looked_for_by_its_name() {
    for folder in ["/snap", "/var/lib/snapd/snap"] {
        let tree = Tree::new();
        for name in ["firefox", "bin", "snapd"] {
            tree.dir(&format!("{folder}/{name}"));
        }
        tree.file(&format!("{folder}/README"), "");
        let inventory = Inventory::gather(&Root::live(tree.path()), &Identity::default());
        let is_found = |text: &str| inventory.found_in(text.as_bytes(), Words::Users);
        assert!(is_found("/var/snap/firefox/common"), "{folder}");
        for every in ["/run/snapd/ns", "/usr/bin", "README"] {
            assert!(!is_found(every), "{folder}: {every}");
        }
    }
}

#[test]
fn a_dataset_is_looked_for_by_its_name() {
    let inventory = |table: &str| {
        let tree = Tree::new();
        tree.file("/proc/self/mountinfo", table);
        Inventory::gather(&Root::live(tree.path()), &Identity::default())
    };
    let nested = inventory(
        "31 1 0:31 / /mnt/tank rw - zfs tank rw\n32 31 0:32 / /mnt/tank/wiki rw - zfs tank/wiki rw\n",
    );
    // The pool is not mounted, and the dataset at the top.
    let alone = inventory("31 1 0:31 / /wiki rw - zfs tank/my\\040apps/wiki rw\n");
    for (inventory, text) in [
        (&nested, "/mnt/tank/wiki"),
        (&nested, "ID_FS_LABEL=tank"),
        (&nested, "tank/wiki"),
        (&alone, "ID_FS_LABEL=tank"),
        (&alone, "tank/my apps"),
        (&alone, "\"/wiki\""),
    ] {
        assert!(inventory.found_in(text.as_bytes(), Words::Users), "{text}");
    }
    for text in ["/mnt/REDACTED-DATASET-1", "/mnt", "/home/USER"] {
        assert!(!nested.found_in(text.as_bytes(), Words::Users), "{text}");
    }
}

#[test]
fn a_computer_with_the_usual_layout_of_zfs_can_be_captured() {
    let tree = Tree::new();
    tree.file(
        "/proc/self/mountinfo",
        "31 1 0:31 / /tank rw - zfs tank rw\n32 31 0:32 / /tank/wiki rw - zfs tank/wiki rw\n",
    )
    .file("/run/udev/data/b8:1", "E:ID_FS_LABEL=tank\n")
    .dir("/tank/wiki");
    let output = tempfile::tempdir().expect("a temporary directory");
    let directory = output.path().join("capture");
    let source = Source::new(tree.path(), OWN_STORAGE);
    publish::capture(&source, &directory, |root, _| {
        let mounts = root
            .read_text("/proc/self/mountinfo", Bound::MOUNTINFO)
            .unwrap_or_default();
        let is_writable: Vec<String> = mounts
            .lines()
            .filter_map(|line| line.split(' ').nth(4))
            .map(|path| format!("{path} {:?}", root.writable(path)))
            .collect();
        let label = root.read_text("/run/udev/data/b8:1", Bound::MOUNTINFO);
        (mounts, is_writable, label.unwrap_or_default())
    })
    .expect("a clean capture");
    for (name, contents) in files_below(&directory) {
        let text = format!("{} {}", name.display(), String::from_utf8_lossy(&contents));
        assert!(!text.contains("tank") && !text.contains("wiki"), "{text}");
    }
}
