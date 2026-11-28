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

use std::path::Path;

use machine::{
    Root,
    places::read_folder,
    recording::Recording,
    synthetic::{Machine, On, Volume},
};

use super::*;
use crate::{
    test_machine::{computer, plug_in, volume},
    words::places as words,
};

const OWN_STORAGE: &str = "/home/alex/.local/share/podokes";

/// The entries of the machine of `root`, as the sidebar says them: section, name, second line and tooltip.
fn said(root: &Root, own_storage: &str) -> Vec<(Section, String, String, String)> {
    entries(root, &Snapshot::read(root, own_storage), None)
        .iter()
        .map(|entry| {
            (
                entry.section,
                entry.name.clone(),
                words::subtitle(entry),
                words::tooltip(entry),
            )
        })
        .collect()
}

/// A home on a filesystem of its own is not listed as "home" too, and the system beside it is.
#[test]
fn the_home_is_listed_once() {
    let mut machine = computer(Path::new(OWN_STORAGE));
    machine.mount(&volume(
        "/home",
        On::Partition {
            disk: 1,
            number: 2,
            is_encrypted: false,
        },
    ));
    machine.folder_on(OWN_STORAGE, "/home");
    let said = said(&machine.root(), OWN_STORAGE);
    let names: Vec<&str> = said.iter().map(|(_, name, ..)| name.as_str()).collect();
    assert_eq!(names, ["Home", "System"]);
}

/// A clone has the UUID of what it was made of: both are listed, each under a key of its own, also when it
/// is a clone of the home filesystem.
#[test]
fn a_cloned_drive_is_a_place_of_its_own() {
    let mount = |machine: &mut Machine, point: &str, disk: usize| {
        machine.mount(&Volume {
            uuid: Some("11111111-0000-4000-8000-000000000001".to_owned()),
            ..volume(
                point,
                On::Partition {
                    disk,
                    number: 1,
                    is_encrypted: false,
                },
            )
        });
    };
    let mut host = computer(Path::new(OWN_STORAGE));
    plug_in(&mut host, false);
    // The sandbox lists a filesystem at each of its mount points.
    let mut sandbox = host.clone().in_flatpak();
    mount(&mut host, "/home", 1);
    host.folder_on(OWN_STORAGE, "/home");
    mount(&mut host, "/media/clone", 2);
    mount(&mut sandbox, "/media/first", 1);
    mount(&mut sandbox, "/media/clone", 2);
    mount(&mut sandbox, "/mnt/again", 1);
    for (machine, expected) in [
        (host, &["Home", "System", "clone"][..]),
        (sandbox, &["Home", "again", "clone", "first"]),
    ] {
        let entries = entries(
            &machine.root(),
            &Snapshot::read(&machine.root(), OWN_STORAGE),
            None,
        );
        let mut names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, expected);
        for (index, entry) in entries.iter().enumerate() {
            let first = entries.iter().position(|other| other.key == entry.key);
            assert_eq!(first, Some(index), "{}", entry.name);
        }
    }
}

#[test]
fn the_places_are_named_and_put_into_sections() {
    let mut machine = computer(Path::new(OWN_STORAGE));
    plug_in(&mut machine, true);
    machine.mount(&Volume {
        file_system: "nfs4",
        ..volume("/mnt/media", On::Elsewhere("nas:/media"))
    });
    machine.mount(&Volume {
        file_system: "zfs",
        label: Some("ignored"),
        ..volume("/tank", On::Elsewhere("tank"))
    });
    let said = said(&machine.root(), OWN_STORAGE);
    let said: Vec<(Section, &str, &str, &str)> = said
        .iter()
        .map(|(section, name, subtitle, tooltip)| {
            (*section, name.as_str(), subtitle.as_str(), tooltip.as_str())
        })
        .collect();
    assert_eq!(
        said,
        [
            (
                Section::ThisComputer,
                "Home",
                "Internal",
                "Internal, 500 GB"
            ),
            (
                Section::ThisComputer,
                "ST2000DM008-2FR102",
                "Not opened",
                "Not opened: ST2000DM008-2FR102, 2 TB"
            ),
            (
                Section::PluggedIn,
                "KINGSTON",
                "DataTraveler 2.0",
                "DataTraveler 2.0, 16 GB"
            ),
            (
                Section::OtherStorage,
                "media",
                "Network share",
                "Network share"
            ),
            (Section::OtherStorage, "tank", "ZFS pool", "ZFS pool"),
        ]
    );
}

#[test]
fn a_place_says_why_it_cannot_be_tested() {
    let mut machine = computer(Path::new(OWN_STORAGE));
    let share = On::Elsewhere("nas:/a");
    for (name, change) in [
        ("full", (400_000_000, false, true)),
        ("read-only", (100_000_000_000, true, true)),
        ("closed", (100_000_000_000, false, false)),
    ] {
        let (free, is_read_only, is_writable) = change;
        machine.mount(&Volume {
            file_system: "nfs4",
            free,
            is_read_only,
            is_writable,
            ..volume(&format!("/mnt/{name}"), share)
        });
    }
    let entries = entries(
        &machine.root(),
        &Snapshot::read(&machine.root(), OWN_STORAGE),
        None,
    );
    let page = |name: &str| {
        let entry = entries
            .iter()
            .find(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("{name} is listed"));
        let why = entry.blocked.unwrap_or_else(|| panic!("{name} is blocked"));
        (why, words::blocked_page(entry, why, false).description)
    };
    let (full, text) = page("full");
    assert!(matches!(full, Blocked::Full { free: 400_000_000, needed } if needed > 1 << 30));
    assert!(
        text.starts_with("full has 0.4 GB free.") && text.contains("free at least 1."),
        "{text}"
    );
    assert_eq!(page("read-only").0, Blocked::ReadOnly);
    assert_eq!(page("closed").0, Blocked::NoAccess);
    let (why, text) = page("ST2000DM008-2FR102");
    assert_eq!(why, Blocked::NotOpened);
    assert!(
        text.contains("This 2 TB drive (ST2000DM008-2FR102) has 4 partitions from Windows"),
        "{text}"
    );
}

#[test]
fn a_picked_folder_says_how_it_is_reached() {
    let mut machine = computer(Path::new(OWN_STORAGE));
    machine.mount(&Volume {
        file_system: "fuse.portal",
        ..volume("/run/user/1000/doc", On::Elsewhere("portal"))
    });
    machine.folder_on("/run/user/1000/doc/3f1a/Projects", "/run/user/1000/doc");
    machine.folder_on("/srv/Videos", "/");
    let root = machine.root();
    let snapshot = Snapshot::read(&root, OWN_STORAGE);
    for (path, name, subtitle, tooltip) in [
        (
            "/run/user/1000/doc/3f1a/Projects",
            "Projects",
            "Folder, reached indirectly",
            "Folder",
        ),
        ("/srv/Videos", "Videos", "Internal", "Folder on Internal"),
    ] {
        let place = read_folder(&root, path);
        let entries = entries(&root, &snapshot, place.value());
        let entry = entries.last().expect("the folder is the last one");
        assert_eq!(entry.key, PlaceKey::Folder);
        assert_eq!(entry.section, Section::OtherStorage);
        assert_eq!(entry.name, name);
        assert_eq!(words::subtitle(entry), subtitle);
        assert_eq!(words::tooltip(entry), tooltip);
    }
}

/// The computers that were recorded, seen from the host and from the sandbox: every place has a name and a
/// second line, and the home drive is the first one.
#[test]
fn the_recorded_computers_have_their_places() {
    let captures = Path::new(env!("CARGO_MANIFEST_DIR")).join("machine/tests/testdata/captures");
    for name in [
        "desktop-host",
        "desktop-sandbox",
        "laptop-1-sandbox",
        "laptop-2-sandbox",
        "nas-host",
    ] {
        let recording = Recording::load(&captures.join(name)).expect("a capture");
        let own_storage = recording.own_storage().to_owned();
        let said = said(&recording.into_root(), &own_storage);
        let [(section, first, _, _), ..] = said.as_slice() else {
            panic!("{name} has no place");
        };
        assert_eq!((*section, first.as_str()), (Section::ThisComputer, "Home"));
        for (_, title, subtitle, tooltip) in &said {
            assert!(
                !title.is_empty() && !subtitle.is_empty() && !tooltip.is_empty(),
                "{name}: {title} {subtitle} {tooltip}"
            );
        }
        assert!(
            said.iter().is_sorted_by_key(|(section, ..)| *section),
            "{name}"
        );
    }
}
