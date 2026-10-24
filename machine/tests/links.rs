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

//! The links of the drives of hand-built machines, and what of them holds a drive back.

use machine::{
    Reading, Reason, Root,
    drives::{self, Drive},
    links::{Hint, Link, PcieGeneration, PcieLink},
    test_util::Tree,
};

const SLOT: &str = "/sys/devices/pci0000:00/0000:00:01.1";
const HUB: &str = "/sys/devices/pci0000:00/0000:00:08.1/usb4";

/// Adds a disk at `directory`, and what makes it one.
fn add_disk(tree: &Tree, directory: &str) {
    let name = directory.rsplit('/').next().unwrap_or_default();
    tree.file(&format!("{directory}/dev"), "8:0\n")
        .file(&format!("{directory}/size"), "2048\n")
        .link(
            &format!("/sys/block/{name}"),
            &directory.replacen("/sys", "..", 1),
        );
}

/// Adds the link attributes of the function at `directory`: rate and lanes, now and at most.
fn add_end(tree: &Tree, directory: &str, current: (&str, u8), maximum: (&str, u8)) {
    for (which, (rate, lanes)) in [("current", current), ("max", maximum)] {
        tree.file(
            &format!("{directory}/{which}_link_speed"),
            format!("{rate} GT/s PCIe\n"),
        )
        .file(
            &format!("{directory}/{which}_link_width"),
            format!("{lanes}\n"),
        );
    }
}

/// The only drive of the machine.
fn only_drive(tree: &Tree) -> Drive {
    let drives = drives::read(&Root::live(tree.path()));
    match drives.value().map(Vec::as_slice) {
        Some([drive]) => drive.clone(),
        Some(_) | None => panic!("not one drive: {drives:?}"),
    }
}

/// The machine with an NVMe drive in a slot: what each can do at most, both running at 8 GT/s.
fn nvme(drive: (&str, u8), slot: (&str, u8)) -> Tree {
    let tree = Tree::new();
    let function = format!("{SLOT}/0000:01:00.0");
    add_disk(&tree, &format!("{function}/nvme/nvme0/nvme0n1"));
    add_end(&tree, &function, ("8.0", 4), drive);
    add_end(&tree, SLOT, ("8.0", 4), slot);
    tree
}

/// The machine with a USB drive: the rates of the link and of the hub.
fn usb(speed: &str, hub: &str) -> Tree {
    let tree = Tree::new();
    let device = format!("{HUB}/4-2");
    add_disk(
        &tree,
        &format!("{device}/4-2:1.0/host6/target6:0:0/6:0:0:0/block/sdb"),
    );
    tree.file(&format!("{device}/speed"), format!("{speed}\n"))
        .file(&format!("{device}/devnum"), "3\n")
        .file(&format!("{HUB}/speed"), format!("{hub}\n"))
        .file(&format!("{HUB}/devnum"), "1\n");
    tree
}

const fn link(generation: PcieGeneration, lanes: u8) -> PcieLink {
    PcieLink { generation, lanes }
}

#[test]
fn a_slot_that_does_less_than_the_drive_limits_it() {
    use PcieGeneration::{Gen3, Gen4, Gen5};

    let drive = only_drive(&nvme(("16.0", 4), ("8.0", 4)));
    assert_eq!(
        drive.hint,
        Some(Hint::SlotLimitsDrive {
            drive: link(Gen4, 4),
            slot: link(Gen3, 4),
            megabytes: 3_900,
        })
    );
    let Reading::Value(Link::Pcie { drive, bridges }) = drive.link else {
        panic!("no PCI Express link");
    };
    assert_eq!(drive.current, Reading::Value(link(Gen3, 4)));
    assert_eq!(drive.maximum, Reading::Value(link(Gen4, 4)));
    assert_eq!(bridges.len(), 1);
    assert_eq!(bridges[0].maximum, Reading::Value(link(Gen3, 4)));

    // Fewer lanes limit it too, also when each of them is faster.
    assert_eq!(
        only_drive(&nvme(("16.0", 4), ("32.0", 1))).hint,
        Some(Hint::SlotLimitsDrive {
            drive: link(Gen4, 4),
            slot: link(Gen5, 1),
            megabytes: 2_000,
        })
    );
}

#[test]
fn a_slot_that_does_as_much_gives_no_hint() {
    // The rate now is lower than both could do, as that of an idle drive is.
    assert_eq!(only_drive(&nvme(("16.0", 4), ("16.0", 4))).hint, None);
    assert_eq!(only_drive(&nvme(("16.0", 4), ("32.0", 16))).hint, None);
}

#[test]
fn every_bridge_is_read_and_the_slot_decides() {
    // A tunnel between the slot and the computer says 2.5 GT/s, whatever it does.
    let tree = Tree::new();
    let upper = "/sys/devices/pci0000:00/0000:00:0e.0/pci10000:e0/10000:e0:07.0";
    let slot = format!("{upper}/10000:e1:00.0");
    let function = format!("{slot}/10000:e2:00.0");
    add_disk(&tree, &format!("{function}/nvme/nvme0/nvme0n1"));
    add_end(&tree, &function, ("8.0", 4), ("8.0", 4));
    add_end(&tree, &slot, ("8.0", 4), ("8.0", 4));
    add_end(&tree, upper, ("2.5", 4), ("2.5", 4));
    let drive = only_drive(&tree);
    assert_eq!(drive.hint, None);
    let Reading::Value(Link::Pcie { bridges, .. }) = drive.link else {
        panic!("no PCI Express link");
    };
    let maxima: Vec<_> = bridges.iter().map(|bridge| bridge.maximum).collect();
    assert_eq!(
        maxima,
        [
            Reading::Value(link(PcieGeneration::Gen3, 4)),
            Reading::Value(link(PcieGeneration::Gen1, 4))
        ]
    );
}

#[test]
fn a_drive_with_paths_has_the_link_of_its_only_controller() {
    let tree = Tree::new();
    let subsystem = "/sys/devices/virtual/nvme-subsystem/nvme-subsys0";
    add_disk(&tree, &format!("{subsystem}/nvme0n1"));
    let function = format!("{SLOT}/0000:01:00.0");
    tree.dir(&format!("{function}/nvme/nvme0"));
    tree.link(
        &format!("{subsystem}/nvme0"),
        &format!("{function}/nvme/nvme0"),
    );
    add_end(&tree, &function, ("8.0", 4), ("16.0", 4));
    add_end(&tree, SLOT, ("8.0", 4), ("8.0", 4));
    assert!(matches!(
        only_drive(&tree).hint,
        Some(Hint::SlotLimitsDrive { .. })
    ));

    let other = "/sys/devices/pci0000:00/0000:00:02.1/0000:02:00.0/nvme/nvme1";
    tree.dir(other);
    tree.link(&format!("{subsystem}/nvme1"), other);
    let drive = only_drive(&tree);
    assert_eq!(drive.link, Reading::NoValue(Reason::NotListed));
    assert_eq!(drive.hint, None);
}

#[test]
fn a_usb_port_can_allow_more() {
    let drive = only_drive(&usb("5000", "10000"));
    assert_eq!(
        drive.link,
        Reading::Value(Link::Usb {
            speed: Reading::Value(5_000),
            port: Reading::Value(10_000),
        })
    );
    assert_eq!(
        drive.hint,
        Some(Hint::PortAllowsMore {
            speed: 5_000,
            port: 10_000,
        })
    );
    assert_eq!(only_drive(&usb("10000", "10000")).hint, None);
}

#[test]
fn usb_2_is_a_limit_of_its_own() {
    // It is one also when the hub does not say its rate.
    for hub in ["480", "10000", ""] {
        let hint = only_drive(&usb("480", hub)).hint;
        assert_eq!(hint, Some(Hint::Usb2 { megabytes: 40 }), "{hub}");
    }
}

#[test]
fn a_sata_drive_has_no_hint() {
    let port = "/sys/devices/pci0000:00/0000:00:01.3/0000:02:00.1/ata6";
    let tree = Tree::new();
    add_disk(
        &tree,
        &format!("{port}/host5/target5:0:0/5:0:0:0/block/sda"),
    );
    let attributes = format!("{port}/link6/ata_link/link6");
    tree.file(&format!("{attributes}/sata_spd"), "6.0 Gbps\n")
        .file(&format!("{attributes}/sata_spd_limit"), "<unknown>\n");
    let drive = only_drive(&tree);
    let link = Link::Sata {
        speed: Reading::Value(6_000),
        limit: Reading::NoValue(Reason::NoValueNow),
    };
    assert_eq!(link.megabytes(), Some(600));
    assert_eq!(drive.link, Reading::Value(link));
    assert_eq!(drive.hint, None);

    // Behind a port multiplier it has a link of its own.
    let own = format!("{port}/link6.0/ata_link/link6.0");
    tree.file(&format!("{own}/sata_spd"), "3.0 Gbps\n")
        .file(&format!("{own}/sata_spd_limit"), "3.0 Gbps\n");
    assert_eq!(
        only_drive(&tree).link,
        Reading::Value(Link::Sata {
            speed: Reading::Value(3_000),
            limit: Reading::Value(3_000),
        })
    );
}

#[test]
fn a_missing_value_gives_its_reason_and_no_hint() {
    // The slot says nothing; the drive says a width of a link that is down.
    let tree = Tree::new();
    let function = format!("{SLOT}/0000:01:00.0");
    add_disk(&tree, &format!("{function}/nvme/nvme0/nvme0n1"));
    add_end(&tree, &function, ("8.0", 0), ("16.0", 4));
    let drive = only_drive(&tree);
    assert_eq!(drive.hint, None);
    let Reading::Value(Link::Pcie { drive, bridges }) = drive.link else {
        panic!("no PCI Express link");
    };
    assert_eq!(drive.current, Reading::NoValue(Reason::NoValueNow));
    assert_eq!(bridges[0].maximum, Reading::NoValue(Reason::NoSuchFile));

    // A slot whose rate the kernel does not know.
    let tree = nvme(("16.0", 4), ("8.0", 4));
    tree.file(&format!("{SLOT}/max_link_speed"), "Unknown\n");
    let drive = only_drive(&tree);
    assert_eq!(drive.hint, None);
    let Reading::Value(Link::Pcie { bridges, .. }) = drive.link else {
        panic!("no PCI Express link");
    };
    assert_eq!(bridges[0].maximum, Reading::NoValue(Reason::NoValueNow));

    // A hub without its rate, and a link without its own.
    let tree = usb("5000", "");
    let drive = only_drive(&tree);
    assert_eq!(drive.hint, None);
    assert_eq!(
        drive.link,
        Reading::Value(Link::Usb {
            speed: Reading::Value(5_000),
            port: Reading::NoValue(Reason::Malformed),
        })
    );
    assert_eq!(only_drive(&usb("", "10000")).hint, None);
}
