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

//! What the drives, the processor and the power supplies of hand-built machines say.

use std::time::Duration;

use machine::{
    Failure, Fakes, Reading, Reason, Root, Snapshot,
    counters::{self, Counters},
    load,
    power::{self, PowerSource},
    test_util::Tree,
};

const DISK: &str = "/sys/devices/pci0000:00/0000:00:01.3/ata6/host5/block/sda";
const SUPPLIES: &str = "/sys/class/power_supply";

/// The machine with one drive, its counters and those of the processor.
fn machine(disk: &str, processor: &str) -> Tree {
    let tree = Tree::new();
    tree.file(&format!("{DISK}/dev"), "8:0\n")
        .file(&format!("{DISK}/size"), "2048\n")
        .link("/sys/block/sda", &DISK.replacen("/sys", "..", 1))
        .dir(SUPPLIES);
    set(&tree, disk, processor);
    tree
}

fn set(tree: &Tree, disk: &str, processor: &str) {
    tree.file(&format!("{DISK}/stat"), format!("{disk}\n"))
        .file("/proc/stat", format!("{processor}\nintr 1 2 3\n"));
}

fn value<T: Copy + std::fmt::Debug>(reading: Reading<T>) -> T {
    match reading {
        Reading::Value(value) => value,
        Reading::NoValue(_) => panic!("no value: {reading:?}"),
    }
}

/// A share that is `expected` but for the last digits of the arithmetic.
fn assert_share(share: Option<f64>, expected: f64) {
    assert!(
        share.is_some_and(|share| (share - expected).abs() < 1e-9),
        "{share:?} is not {expected}"
    );
}

#[test]
fn two_snapshots_say_what_happened_between_them() {
    let tree = machine(
        " 10 0 100 5 20 0 200 5 0 1000 10 0 0 0 0 0 0",
        "cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 100 0 50 800 50 0 0 0 0 0",
    );
    let before = Snapshot::read(&Root::live(tree.path()), "/none");
    set(
        &tree,
        " 14 0 2148 5 28 0 4296 5 0 1500 10 0 0 0 0 0 0",
        "cpu  160 0 65 810 60 3 2 0 9 0",
    );
    let after = Snapshot::read(&Root::live(tree.path()), "/none");

    let drive = |snapshot: &Snapshot| value(snapshot.counters["sda"]);
    let done = drive(&after).since(drive(&before)).expect("it went on");
    assert_eq!(
        done,
        Counters {
            read_bytes: 1024 * 1024,
            written_bytes: 2 * 1024 * 1024,
            busy_milliseconds: 500,
        }
    );
    assert_share(done.busy_share(Duration::from_secs(2)), 0.25);
    assert_share(done.busy_share(Duration::from_millis(499)), 1.0);
    assert_eq!(done.busy_share(Duration::ZERO), None);
    assert_eq!(drive(&before).since(drive(&after)), None);

    // 80 ticks busy, 20 idle or waiting for a drive.
    assert_share(value(after.load).busy_since(value(before.load)), 0.8);
    assert_eq!(value(before.load).busy_since(value(after.load)), None);
    assert_eq!(value(after.load).busy_since(value(after.load)), None);
}

#[test]
fn several_drives_have_a_reading_each() {
    let tree = machine("1 0 8 0 1 0 16 0 0 7 0", "cpu 1 2 3 4 5 6 7 8");
    let readings = counters::read_each(&Root::live(tree.path()), ["sda", "sdb"]);
    assert_eq!(value(readings["sda"]).written_bytes, 16 * 512);
    assert_eq!(readings["sdb"], Reading::NoValue(Reason::NoSuchFile));
}

#[test]
fn a_missing_value_says_why() {
    let nothing = Root::live(Tree::new().path());
    assert_eq!(
        counters::read(&nothing, "sda"),
        Reading::NoValue(Reason::NoSuchFile)
    );
    assert_eq!(load::read(&nothing), Reading::NoValue(Reason::NoSuchFile));
    assert_eq!(power::read(&nothing), Reading::NoValue(Reason::NoSuchFile));

    let tree = machine("1 0 8 0", "cpu 1 2 3");
    let root = Root::live(tree.path());
    assert_eq!(
        counters::read(&root, "sda"),
        Reading::NoValue(Reason::Malformed)
    );
    assert_eq!(load::read(&root), Reading::NoValue(Reason::Malformed));
    tree.file("/proc/stat", "cpu0 1 2 3 4 5 6 7 8\n");
    assert_eq!(load::read(&root), Reading::NoValue(Reason::NotListed));

    // ENODATA.
    tree.file(&format!("{SUPPLIES}/BAT0/type"), "Battery\n");
    let fakes = Fakes::new()
        .failure(&format!("{DISK}/stat"), Failure::NoValueNow)
        .failure("/proc/stat", Failure::NoValueNow)
        .failure(&format!("{SUPPLIES}/BAT0/status"), Failure::NoValueNow);
    let root = Root::live_with(tree.path(), fakes);
    let none = Reason::NoValueNow;
    assert_eq!(counters::read(&root, "sda"), Reading::NoValue(none));
    assert_eq!(load::read(&root), Reading::NoValue(none));
    assert_eq!(power::read(&root), Reading::NoValue(none));
}

/// What a computer with `supplies` runs on: for each, its name and its attributes.
fn source(supplies: &[(&str, &[(&str, &str)])]) -> Reading<PowerSource> {
    let tree = Tree::new();
    tree.dir(SUPPLIES);
    for (name, attributes) in supplies {
        for (attribute, value) in *attributes {
            tree.file(
                &format!("{SUPPLIES}/{name}/{attribute}"),
                format!("{value}\n"),
            );
        }
    }
    power::read(&Root::live(tree.path()))
}

#[test]
fn a_computer_runs_on_mains_or_on_its_battery() {
    const DISCHARGING: (&str, &[(&str, &str)]) =
        ("BAT0", &[("type", "Battery"), ("status", "Discharging")]);
    const FULL: (&str, &[(&str, &str)]) = ("BAT0", &[("type", "Battery"), ("status", "Full")]);
    const UNPLUGGED: (&str, &[(&str, &str)]) = ("AC", &[("type", "Mains"), ("online", "0")]);
    let mains = Reading::Value(PowerSource::Mains);
    let battery = Reading::Value(PowerSource::Battery);

    assert_eq!(source(&[]), mains, "without a battery");
    assert_eq!(source(&[UNPLUGGED, DISCHARGING]), battery);
    assert_eq!(source(&[DISCHARGING]), battery, "without a mains supply");
    assert_eq!(source(&[FULL]), mains);
    // A battery can discharge a little while a weak charger is connected.
    let usb: (&str, &[(&str, &str)]) = ("ucsi", &[("type", "USB"), ("online", "1")]);
    assert_eq!(source(&[UNPLUGGED, DISCHARGING, usb]), mains);
    let chosen: (&str, &[(&str, &str)]) = ("ucsi", &[("type", "USB"), ("online", "2")]);
    assert_eq!(source(&[UNPLUGGED, DISCHARGING, chosen]), mains);
    // The battery of a mouse.
    let mouse: (&str, &[(&str, &str)]) = (
        "hidpp_battery_0",
        &[
            ("type", "Battery"),
            ("scope", "Device"),
            ("status", "Discharging"),
        ],
    );
    assert_eq!(source(&[mouse]), mains);

    let unknown: (&str, &[(&str, &str)]) = ("BAT0", &[("type", "Battery"), ("status", "Unknown")]);
    assert_eq!(
        source(&[UNPLUGGED, unknown]),
        Reading::NoValue(Reason::NoValueNow)
    );
}
