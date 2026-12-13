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

//! What a lookup of private values says it could not read, so that nobody takes what it gives for all there is.

use std::collections::BTreeSet;

use machine::{
    Failure, Fakes, Root,
    identity::{Identity, Missing},
    inventory::Inventory,
};

use machine::test_util::Tree;

/// A computer with a user and an NVMe drive.
fn machine_tree() -> Tree {
    let tree = Tree::new();
    tree.file("/proc/sys/kernel/hostname", "tower\n")
        .file("/proc/self/status", "Uid:\t1000\t1000\t1000\t1000\n")
        .file(
            "/etc/passwd",
            "root:x:0:0:root:/root:/bin/sh\nada:x:1000:1000::/home/ada:/bin/sh\n",
        )
        .file("/sys/devices/pci0000:00/nvme/nvme0/serial", "MADE-UP-1\n")
        .link(
            "/sys/class/nvme/nvme0",
            "../../devices/pci0000:00/nvme/nvme0",
        )
        .dir("/sys/block");
    tree
}

fn missing(fakes: Fakes) -> (BTreeSet<Missing>, BTreeSet<Missing>) {
    let tree = machine_tree();
    let root = Root::live_with(tree.path(), fakes);
    let identity = Identity::read(&root);
    let inventory = Inventory::gather(&root, &identity);
    (identity.missing().clone(), inventory.missing().clone())
}

#[test]
fn nothing_is_missing_where_everything_can_be_read() {
    assert_eq!(missing(Fakes::new()), (BTreeSet::new(), BTreeSet::new()));
}

#[test]
fn each_part_of_the_identity_is_missing_for_itself() {
    for (path, expected) in [
        ("/proc/sys/kernel/hostname", Missing::ComputerName),
        ("/proc/self/status", Missing::UserId),
        ("/etc/passwd", Missing::Account),
    ] {
        for failure in [Failure::Denied, Failure::Absent] {
            let (identity, inventory) = missing(Fakes::new().failure(path, failure));
            assert_eq!(identity, BTreeSet::from([expected.clone()]), "{path}");
            assert!(inventory.is_superset(&identity), "{path}");
        }
    }
}

/// A file that is there and gives nothing is missing; one that does not exist, or has no value, is not.
#[test]
fn a_serial_number_that_cannot_be_read_is_missing() {
    let tree = machine_tree();
    let real = Root::live(tree.path())
        .real_path("/sys/class/nvme/nvme0/serial")
        .expect("the drive has one");
    for (failure, is_missing) in [
        (Failure::Denied, true),
        (Failure::Unreadable { errno: Some(5) }, true),
        (Failure::NotText, true),
        (Failure::Absent, false),
        (Failure::NoValueNow, false),
        // "No such device or address": a drive that has none.
        (Failure::Unreadable { errno: Some(6) }, false),
    ] {
        let (identity, inventory) = missing(Fakes::new().failure(&real, failure));
        assert!(identity.is_empty());
        assert_eq!(
            !inventory.is_empty(),
            is_missing,
            "{failure:?}: {inventory:?}"
        );
    }
}

/// A name that names no computer is known, and an empty one is not.
#[test]
fn a_default_name_is_not_missing() {
    for (name, is_missing) in [("localhost\n", false), ("(none)\n", false), ("\n", true)] {
        let tree = machine_tree();
        tree.file("/proc/sys/kernel/hostname", name);
        let identity = Identity::read(&Root::live(tree.path()));
        assert_eq!(identity.host(), None);
        assert_eq!(!identity.missing().is_empty(), is_missing, "{name:?}");
    }
}
