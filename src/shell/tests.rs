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
    Reading, Snapshot,
    places::{MountedAt, PlaceIdentity},
    synthetic::Machine,
};

use super::*;
use crate::{
    place_entry::{Blocked, entries},
    test_machine::{STICK, computer, plug_in},
};

const OWN_STORAGE: &str = "/home/alex/.local/share/podokes";
const IDLE: Busy = Busy {
    test: false,
    dialog: false,
};

fn seen(machine: &Machine) -> Seen {
    let snapshot = Snapshot::read(&machine.root(), OWN_STORAGE);
    Seen {
        entries: entries(&machine.root(), &snapshot, None),
        drives: snapshot
            .drives
            .value()
            .into_iter()
            .flatten()
            .map(DriveKey::of)
            .collect(),
        ..Seen::default()
    }
}

/// The computer with nothing plugged in, with a stick that is not mounted, and with one that is.
fn stages() -> [Seen; 3] {
    let alone = computer(Path::new(OWN_STORAGE));
    let mut plugged = alone.clone();
    plug_in(&mut plugged, false);
    let mut mounted = alone.clone();
    plug_in(&mut mounted, true);
    [seen(&alone), seen(&plugged), seen(&mounted)]
}

fn started(with: &Seen) -> Shell {
    let mut shell = Shell::default();
    assert_eq!(shell.update(with.clone(), IDLE), []);
    shell
}

/// The name of the place that is shown.
fn shown(shell: &Shell) -> Option<&str> {
    match shell.content() {
        Content::Place(key) => shell.entry(key).map(|entry| entry.name.as_str()),
        Content::Loading
        | Content::Unplugged(_)
        | Content::NoneTestable
        | Content::Test
        | Content::History => None,
    }
}

fn key_of(seen: &Seen, name: &str) -> PlaceKey {
    seen.entries
        .iter()
        .find(|entry| entry.name == name)
        .map_or_else(|| panic!("{name} is listed"), |entry| entry.key.clone())
}

fn connected(show: Option<PlaceKey>) -> Notice {
    Notice::Connected {
        name: "KINGSTON".to_owned(),
        model: "DataTraveler 2.0".to_owned(),
        show,
    }
}

#[test]
fn the_start_shows_the_first_place_of_this_computer() {
    let [alone, _, mounted] = stages();
    assert_eq!(shown(&started(&alone)), Some("Home"));
    // What is plugged in at the start is no news.
    assert_eq!(shown(&started(&mounted)), Some("Home"));
}

#[test]
fn a_drive_that_is_plugged_in_is_selected_once_it_has_a_place() {
    let [alone, plugged, mounted] = stages();
    let mut shell = started(&alone);
    assert_eq!(shell.update(plugged, IDLE), []);
    assert_eq!(shown(&shell), Some("Home"));
    assert_eq!(shell.update(mounted.clone(), IDLE), [connected(None)]);
    assert_eq!(shown(&shell), Some("KINGSTON"));
    assert_eq!(shell.update(mounted, IDLE), [], "told once");
}

#[test]
fn a_drive_that_is_plugged_in_is_only_offered_when_something_is_in_the_way() {
    let [alone, _, mounted] = stages();
    let offer = connected(Some(key_of(&mounted, "KINGSTON")));
    for busy in [
        Busy { test: true, ..IDLE },
        Busy {
            dialog: true,
            ..IDLE
        },
    ] {
        let mut shell = started(&alone);
        assert_eq!(
            shell.update(mounted.clone(), busy),
            std::slice::from_ref(&offer)
        );
        assert_eq!(shown(&shell), Some("Home"));
    }
    let mut shell = started(&alone);
    shell.show_history();
    assert_eq!(shell.update(mounted.clone(), IDLE), [offer]);
    assert_eq!(*shell.content(), Content::History);
    // "Show" of the toast.
    assert!(shell.select(&key_of(&mounted, "KINGSTON")));
    assert_eq!(shown(&shell), Some("KINGSTON"));
}

#[test]
fn the_selected_drive_can_go_and_come_back() {
    let [alone, _, mounted] = stages();
    let stick = key_of(&mounted, "KINGSTON");
    let mut shell = started(&mounted);
    assert!(shell.select(&stick));
    assert_eq!(shell.update(alone.clone(), IDLE), []);
    let Content::Unplugged(gone) = shell.content() else {
        panic!("{:?}", shell.content());
    };
    assert_eq!(
        (gone.name.as_str(), gone.model.as_str()),
        ("KINGSTON", "DataTraveler 2.0")
    );
    assert!(!shell.select(&stick));
    // It was the one that was shown, so it needs no toast.
    assert_eq!(shell.update(mounted.clone(), IDLE), []);
    assert_eq!(shown(&shell), Some("KINGSTON"));

    // A place that is not selected just leaves.
    assert!(shell.select(&PlaceKey::OwnStorage));
    assert_eq!(shell.update(alone, IDLE), []);
    assert_eq!(shown(&shell), Some("Home"));
}

#[test]
fn a_drive_that_is_only_closed_or_opened_keeps_its_page() {
    let [_, plugged, mounted] = stages();
    let mut shell = started(&mounted);
    assert!(shell.select(&key_of(&mounted, "KINGSTON")));
    assert_eq!(shell.update(plugged, IDLE), []);
    assert_eq!(shown(&shell), Some("DataTraveler 2.0"));
    assert_eq!(shell.update(mounted, IDLE), []);
    assert_eq!(shown(&shell), Some("KINGSTON"));
}

#[test]
fn without_a_place_to_test_the_window_says_so_until_there_is_one() {
    let [alone, ..] = stages();
    let mut blocked = alone.clone();
    blocked.entries.retain(|entry| !entry.can_be_tested());
    let mut shell = started(&blocked);
    assert_eq!(*shell.content(), Content::NoneTestable);
    // Its page can still be read.
    assert!(shell.select(&key_of(&blocked, "ST2000DM008-2FR102")));
    let mut shell = started(&blocked);
    assert_eq!(shell.update(alone, IDLE), []);
    assert_eq!(shown(&shell), Some("Home"));
}

#[test]
fn one_place_alone_has_no_sidebar_and_a_way_back_from_the_history() {
    let [mut alone, ..] = stages();
    alone.entries.truncate(1);
    let mut shell = started(&alone);
    assert!(shell.has_one_place());
    shell.show_history();
    shell.leave_history();
    assert_eq!(shown(&shell), Some("Home"));
    // A folder that was picked is something to choose.
    alone.entries[0].folder = Some(crate::place_entry::Reach::Direct);
    assert!(!started(&alone).has_one_place());
}

#[test]
fn a_removed_test_file_is_told() {
    let [mut alone, ..] = stages();
    let removed = Removed {
        bytes: 1 << 30,
        place: "Home".to_owned(),
    };
    alone.removed.push(removed.clone());
    let mut shell = Shell::default();
    assert_eq!(
        shell.update(alone, IDLE),
        [Notice::Removed(removed)],
        "also at the start"
    );
}

#[test]
fn nothing_is_shown_before_the_first_reading() {
    let mut shell = Shell::default();
    shell.show_history();
    assert_eq!(*shell.content(), Content::Loading);
}

#[test]
fn a_picked_folder_is_shown_and_one_that_cannot_be_read_is_told() {
    let mut machine = computer(Path::new(OWN_STORAGE));
    machine.folder_on("/srv/Videos", "/");
    let root = machine.root();
    let folder = machine::places::read_folder(&root, "/srv/Videos");
    let alone = seen(&machine);
    let with_folder = Seen {
        entries: entries(&root, &Snapshot::read(&root, OWN_STORAGE), folder.value()),
        ..alone.clone()
    };
    let answer = Seen {
        pick: Some(Pick::Read),
        ..with_folder.clone()
    };
    let mut shell = started(&alone);
    assert_eq!(shell.update(answer.clone(), IDLE), []);
    assert_eq!(shown(&shell), Some("Videos"));
    // The same one again, from another page.
    shell.show_history();
    assert_eq!(shell.update(answer.clone(), IDLE), []);
    assert_eq!(shown(&shell), Some("Videos"));
    // Another one that cannot be read does not take its place.
    let unreadable = Seen {
        pick: Some(Pick::Unreadable),
        ..answer
    };
    assert_eq!(shell.update(unreadable, IDLE), [Notice::FolderUnreadable]);
    assert_eq!(shown(&shell), Some("Videos"));
    // A folder that was removed is no drive that was unplugged.
    assert_eq!(shell.update(alone.clone(), IDLE), []);
    assert_eq!(shown(&shell), Some("Home"));

    let mut unplugged = alone;
    unplugged.entries.clear();
    unplugged.drives.clear();
    let mut shell = started(&with_folder);
    assert!(shell.select(&PlaceKey::Folder));
    assert_eq!(shell.update(unplugged, IDLE), []);
    assert!(matches!(shell.content(), Content::Unplugged(_)));
}

fn entry_of(seen: &Seen, name: &str) -> PlaceEntry {
    let key = key_of(seen, name);
    let entry = seen.entries.iter().find(|entry| entry.key == key);
    entry.expect("the entry").clone()
}

/// The test takes the place of the page it was started from, until the user leaves it.
#[test]
fn a_test_is_shown_where_its_place_would_be() {
    let [alone, _, mounted] = stages();
    let stick = key_of(&mounted, "KINGSTON");
    let mut shell = started(&mounted);
    assert!(shell.select(&stick));
    shell.start_test(entry_of(&mounted, "KINGSTON"));
    assert_eq!(*shell.content(), Content::Test);
    // Other pages can be shown meanwhile, and the row of the place, the banner and "Back" lead to the test.
    assert!(shell.select(&key_of(&mounted, "Home")));
    assert_eq!(shown(&shell), Some("Home"));
    assert!(shell.select(&stick));
    assert_eq!(*shell.content(), Content::Test);
    shell.show_history();
    shell.leave_history();
    assert_eq!(*shell.content(), Content::Test);
    shell.show_history();
    shell.show_test();
    assert_eq!(*shell.content(), Content::Test);
    // Nothing that is plugged in or read changes it.
    assert_eq!(shell.update(mounted.clone(), IDLE), []);
    assert_eq!(*shell.content(), Content::Test);
    shell.end_test();
    assert_eq!(shown(&shell), Some("KINGSTON"));
    assert_eq!(shell.tested(), None);

    // The end of a test that is not shown changes no page.
    shell.start_test(entry_of(&mounted, "KINGSTON"));
    shell.show_history();
    shell.end_test();
    assert_eq!(*shell.content(), Content::History);

    // One whose drive is gone is still shown, and the page of that comes after it.
    shell.start_test(entry_of(&mounted, "KINGSTON"));
    assert_eq!(shell.update(alone, Busy { test: true, ..IDLE }), []);
    assert_eq!(*shell.content(), Content::Test);
    assert_eq!(shell.tested_now(), None);
    shell.show_history();
    shell.leave_history();
    assert_eq!(*shell.content(), Content::Test);
    shell.end_test();
    assert!(matches!(shell.content(), Content::Unplugged(gone) if gone.name == "KINGSTON"));
}

/// Another folder that was picked is not the one that is tested.
#[test]
fn a_test_in_a_folder_is_not_that_of_the_next_folder() {
    let mut machine = computer(Path::new(OWN_STORAGE));
    let folders = ["/home/alex/Projects", "/home/alex/Music"];
    for folder in folders {
        machine.folder_on(folder, "/");
    }
    let root = machine.root();
    let [first, second] = folders.map(|folder| {
        let place = machine::places::read_folder(&root, folder);
        Seen {
            entries: entries(&root, &Snapshot::read(&root, OWN_STORAGE), place.value()),
            pick: Some(Pick::Read),
            ..seen(&machine)
        }
    });
    let mut shell = started(&first);
    assert_eq!(shown(&shell), Some("Projects"));
    shell.start_test(entry_of(&first, "Projects"));
    shell.update(second, IDLE);
    assert_eq!(shown(&shell), Some("Music"));
    shell.show_test();
    shell.end_test();
    assert_eq!(shown(&shell), Some("Home"));
}

/// `seen` after `change` was done to what is mounted at the place called `name`, at the same path.
fn changed(seen: &Seen, name: &str, change: impl Fn(&mut MountedAt)) -> Seen {
    let mut seen = seen.clone();
    let entry = seen.entries.iter_mut().find(|entry| entry.name == name);
    let entry = entry.expect("the entry");
    let place = entry.place.as_mut().expect("a place");
    let Reading::Value(mount) = &mut place.mount else {
        panic!("nothing is known of {name}");
    };
    change(mount);
    if let PlaceKey::Mount { identity, .. } = &mut entry.key {
        *identity = mount.identity.clone();
    }
    seen
}

fn other_filesystem(mount: &mut MountedAt) {
    mount.identity = PlaceIdentity::FileSystem("another".to_owned());
}

fn mounted_again(mount: &mut MountedAt) {
    mount.mount_id += 100;
    mount.device = "8:177".parse().expect("a device");
}

fn other_subvolume(mount: &mut MountedAt) {
    mount.root = "/@other".to_owned();
}

/// The computer with the stick, and with the folder "Projects" of it or "Music" picked.
fn with_folders() -> [Seen; 2] {
    let mut machine = computer(Path::new(OWN_STORAGE));
    plug_in(&mut machine, true);
    let folders = ["Projects", "Music"].map(|name| format!("{STICK}/{name}"));
    for folder in &folders {
        machine.folder_on(folder, STICK);
    }
    let root = machine.root();
    folders.map(|folder| {
        let place = machine::places::read_folder(&root, &folder);
        Seen {
            entries: entries(&root, &Snapshot::read(&root, OWN_STORAGE), place.value()),
            ..seen(&machine)
        }
    })
}

/// A target is of one mount: the place at its path is another one as soon as anything else is mounted there.
#[test]
fn a_target_is_there_only_while_nothing_about_it_changes() {
    let [first, second] = with_folders();
    for name in ["Home", "KINGSTON", "Projects"] {
        let target = entry_of(&first, name).target().expect("a target");
        let mut shell = started(&first);
        let now = |shell: &Shell| shell.target_now(&target).map(|entry| entry.name.clone());
        assert_eq!(now(&shell).as_deref(), Some(name));
        for change in [other_filesystem, mounted_again, other_subvolume] {
            shell.update(changed(&first, name, change), IDLE);
            assert_eq!(now(&shell), None, "{name}");
        }
        let mut full = first.clone();
        for entry in &mut full.entries {
            entry.blocked = Some(Blocked::ReadOnly);
        }
        shell.update(full, IDLE);
        assert_eq!(now(&shell), None, "{name}");
        // The folder that was picked since has the same key.
        shell.update(second.clone(), IDLE);
        assert_eq!(now(&shell).is_some(), name != "Projects");
        let [alone, ..] = stages();
        shell.update(alone, IDLE);
        assert_eq!(now(&shell).is_some(), name == "Home");
    }
}

/// "Run Again" is for the same files: a drive that was plugged in again has them, another filesystem or subvolume
/// at the same path has not.
#[test]
fn a_test_runs_again_only_on_the_same_files() {
    let [first, second] = with_folders();
    for name in ["Home", "KINGSTON", "Projects"] {
        let mut shell = started(&first);
        shell.start_test(entry_of(&first, name));
        let again = |shell: &Shell| shell.tested_again().map(|entry| entry.name.clone());
        assert_eq!(again(&shell).as_deref(), Some(name));
        shell.update(changed(&first, name, mounted_again), IDLE);
        assert_eq!(again(&shell).as_deref(), Some(name));
        // It starts on what is mounted now, not on what is gone.
        let now = shell.tested_again().and_then(PlaceEntry::target);
        assert_ne!(now, entry_of(&first, name).target());
        for change in [other_filesystem, other_subvolume] {
            shell.update(changed(&first, name, change), IDLE);
            assert_eq!(again(&shell), None, "{name}");
        }
        shell.update(second.clone(), IDLE);
        assert_eq!(again(&shell).is_some(), name != "Projects");
    }
}
