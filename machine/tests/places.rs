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

//! The places of hand-built machines, live and through recording and replay.

use std::{collections::BTreeMap, fmt::Write as _};

use machine::{
    Bound, Failure, Fakes, Outcome, Reading, Reason, Root, Space,
    identity::Identity,
    places::{self, Kind, MountedAt, Obstacle, Place, PlaceIdentity},
    recording::Recorder,
    redact::{Mapping, Redactor},
    test_util::Tree,
};

const MOUNTINFO: &str = "/proc/self/mountinfo";
const OWN_STORAGE: &str = "/home/data/podokes";

/// One line of a mount table, as the test wants it.
#[derive(Clone)]
struct Line {
    id: u64,
    parent: u64,
    device: &'static str,
    root: &'static str,
    point: &'static str,
    options: &'static str,
    file_system: &'static str,
    source: &'static str,
    super_options: &'static str,
}

const fn line(id: u64, device: &'static str, point: &'static str) -> Line {
    Line {
        id,
        parent: 1,
        device,
        root: "/",
        point,
        options: "rw,relatime",
        file_system: "ext4",
        source: "/dev/sdx",
        super_options: "rw",
    }
}

/// The root filesystem every table starts with.
const ROOT: Line = Line {
    parent: 0,
    source: "/dev/sda2",
    ..line(1, "8:2", "/")
};

fn table(lines: &[Line]) -> String {
    lines.iter().fold(String::new(), |mut table, line| {
        writeln!(
            table,
            "{} {} {} {} {} {} - {} {} {}",
            line.id,
            line.parent,
            line.device,
            line.root,
            line.point,
            line.options,
            line.file_system,
            line.source,
            line.super_options
        )
        .unwrap_or_else(|error| panic!("a String is written: {error}"));
        table
    })
}

/// Space that tells one mount from another: `free` bytes are free.
const fn space(free: u64) -> Space {
    Space {
        total: 1000,
        free,
        available: free,
        read_only: false,
    }
}

/// The probes of a stable machine with `lines`: every mount answers for itself, with its ID as its
/// free bytes.
fn stable(lines: &[Line]) -> Fakes {
    let mut fakes = Fakes::new().fresh(MOUNTINFO, [Ok(table(lines))]);
    for line in lines {
        let point = line.point.replace("\\040", " ");
        let read_only = [line.options, line.super_options]
            .iter()
            .any(|options| options.split(',').any(|option| option == "ro"));
        let space = Space {
            read_only,
            ..space(line.id)
        };
        fakes = fakes
            .mount_ids(&point, [Ok(line.id)])
            .space(&point, [Ok(space)])
            .writable(&point, [Ok(!read_only)]);
    }
    // The application's own storage does not exist yet: the root answers for it.
    fakes
}

/// The places of the machine, by path, the same live, while recording and in the replay.
fn read(tree: &Tree, fakes: &Fakes) -> BTreeMap<String, Place> {
    let places = |root: &Root| match places::read(root, OWN_STORAGE) {
        Reading::Value(places) => places,
        Reading::NoValue(reason) => panic!("no places: {reason}"),
    };
    let live = places(&Root::live_with(tree.path(), fakes.clone()));
    let recorder = Recorder::with_fakes(tree.path(), fakes.clone());
    assert_eq!(places(recorder.root()), live, "recorded");
    let mut redactor = Redactor::new(&Identity::default(), Mapping::default());
    let recording = recorder.finish(OWN_STORAGE, &mut redactor);
    // The replay has placeholders for the private values, and is the same but for them.
    let as_json = |places| serde_json::to_value(places).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(
        as_json(places(&recording.into_root())),
        redactor.json(as_json(live.clone())),
        "replayed"
    );
    live.into_iter()
        .map(|place| (place.path.clone(), place))
        .collect()
}

fn read_native(lines: &[Line]) -> BTreeMap<String, Place> {
    read(&Tree::new(), &stable(lines))
}

fn read_flatpak(lines: &[Line]) -> BTreeMap<String, Place> {
    let tree = Tree::new();
    tree.file("/.flatpak-info", "");
    read(&tree, &stable(lines))
}

/// The paths of the mounted places: all but the application's own storage.
fn mounted(places: &BTreeMap<String, Place>) -> Vec<&str> {
    places
        .values()
        .filter(|place| !place.is_own_storage)
        .map(|place| place.path.as_str())
        .collect()
}

fn mount<'places>(places: &'places BTreeMap<String, Place>, path: &str) -> &'places MountedAt {
    places
        .get(path)
        .and_then(|place| place.mount.value())
        .unwrap_or_else(|| panic!("{path} has no facts: {places:?}"))
}

#[test]
fn a_place_has_its_facts() {
    let tree = Tree::new();
    tree.file(
        "/run/udev/data/b8:17",
        "E:ID_FS_UUID=1A2B-3C4D\nE:ID_FS_LABEL=Holiday\n",
    );
    let stick = Line {
        file_system: "vfat",
        super_options: "rw,uid=1000,discard",
        source: "/dev/sdb1",
        ..line(40, "8:17", "/run/media/me/My\\040Stick")
    };
    let places = read(&tree, &stable(&[ROOT, stick]));
    let place = mount(&places, "/run/media/me/My Stick");
    assert_eq!(
        place.identity,
        PlaceIdentity::FileSystem("1A2B-3C4D".to_owned())
    );
    assert_eq!(place.label.as_deref(), Some("Holiday"));
    assert_eq!(
        (place.kind, place.file_system.as_str()),
        (Kind::Local, "vfat")
    );
    assert_eq!(place.source, "/dev/sdb1");
    assert_eq!(place.device.to_string(), "8:17");
    assert_eq!(place.options, ["rw", "relatime"]);
    assert_eq!(place.file_system_options, ["rw", "discard"]);
    assert_eq!(place.space, Reading::Value(space(40)));
    assert_eq!(place.obstacle, None);
}

#[test]
fn a_place_without_a_uuid_is_known_by_its_mount() {
    let places = read_native(&[ROOT, line(40, "8:17", "/mnt/disk")]);
    assert_eq!(
        mount(&places, "/mnt/disk").identity,
        PlaceIdentity::Mount {
            source: "/dev/sdx".to_owned(),
            mount_point: "/mnt/disk".to_owned()
        }
    );
}

#[test]
fn what_cannot_be_written_to_says_why() {
    let read_only = Line {
        options: "ro,relatime",
        ..line(40, "8:17", "/mnt/mount")
    };
    let read_only_file_system = Line {
        super_options: "ro",
        ..line(41, "8:18", "/mnt/filesystem")
    };
    let lines = [
        ROOT,
        read_only,
        read_only_file_system,
        line(42, "8:19", "/mnt/others"),
        line(43, "8:20", "/mnt/closed"),
        line(44, "8:21", "/mnt/mine"),
    ];
    let fakes = stable(&lines)
        .writable("/mnt/others", [Ok(false)])
        .failure("/mnt/closed", Failure::Denied);
    let places = read(&Tree::new(), &fakes);
    let obstacle = |path| mount(&places, path).obstacle;
    assert_eq!(obstacle("/mnt/mount"), Some(Obstacle::ReadOnly));
    assert_eq!(obstacle("/mnt/filesystem"), Some(Obstacle::ReadOnly));
    assert_eq!(obstacle("/mnt/others"), Some(Obstacle::NoAccess));
    assert_eq!(obstacle("/mnt/closed"), Some(Obstacle::NoAccess));
    assert_eq!(obstacle("/mnt/mine"), None);
    assert_eq!(
        mount(&places, "/mnt/closed").space,
        Reading::NoValue(Reason::NeedsPrivileges)
    );
}

/// The kinds of filesystem a table can have, at `base`: the last four store nothing.
fn every_kind() -> Vec<Line> {
    let of = |id, device, point, file_system, source| Line {
        file_system,
        source,
        ..line(id, device, point)
    };
    vec![
        ROOT,
        of(40, "0:50", "/mnt/share", "cifs", "//server/films"),
        of(41, "0:51", "/mnt/export", "nfs4", "server:/films"),
        of(42, "0:52", "/mnt/pool", "zfs", "tank/films"),
        of(43, "7:3", "/mnt/image", "ext4", "/dev/loop3"),
        of(44, "0:53", "/mnt/btrfs", "btrfs", "/dev/sdb1"),
        of(45, "0:54", "/mnt/memory", "tmpfs", "tmpfs"),
        of(46, "0:55", "/mnt/layers", "overlay", "overlay"),
        of(47, "0:56", "/mnt/proc", "proc", "proc"),
        of(48, "0:57", "/mnt/portal", "fuse.portal", "portal"),
    ]
}

#[test]
fn every_kind_of_storage_is_told_and_nothing_else_is_a_place() {
    for places in [read_native(&every_kind()), read_flatpak(&every_kind())] {
        let kind = |path| mount(&places, path).kind;
        assert_eq!(kind("/mnt/share"), Kind::Network);
        assert_eq!(kind("/mnt/export"), Kind::Network);
        assert_eq!(kind("/mnt/pool"), Kind::Zfs);
        assert_eq!(kind("/mnt/image"), Kind::Loop);
        assert_eq!(kind("/mnt/btrfs"), Kind::Local);
        for path in ["/mnt/memory", "/mnt/layers", "/mnt/proc", "/mnt/portal"] {
            assert!(!places.contains_key(path), "{path}");
        }
    }
}

/// Mounts inside and outside the folders of the sandbox, with each exclusion of a native build.
fn everywhere() -> Vec<Line> {
    vec![
        ROOT,
        line(30, "8:1", "/boot"),
        line(31, "8:3", "/boot/efi"),
        line(32, "8:4", "/efi"),
        line(33, "8:5", "/data"),
        line(34, "8:5", "/srv/data"),
        Line {
            root: "/films",
            ..line(35, "8:5", "/srv/films")
        },
        Line {
            file_system: "squashfs",
            options: "ro",
            source: "/dev/loop1",
            ..line(36, "7:1", "/snap/tool/1")
        },
        Line {
            file_system: "ext4",
            options: "ro",
            source: "/dev/loop2",
            ..line(37, "7:2", "/opt/package")
        },
        line(38, "8:17", "/media/me/disk"),
        line(39, "8:18", "/run/media/me/stick"),
        Line {
            file_system: "iso9660",
            options: "ro",
            source: "/dev/loop3",
            ..line(40, "7:3", "/run/media/me/image")
        },
        // The sandbox binds the folder of the root filesystem itself.
        Line {
            root: "/mnt",
            source: "/dev/sda2",
            ..line(41, "8:2", "/mnt")
        },
        Line {
            parent: 41,
            ..line(42, "8:19", "/mnt/backup")
        },
        line(43, "8:20", "/mnt2"),
    ]
}

#[test]
fn the_flatpak_lists_the_mounts_below_its_folders() {
    assert_eq!(
        mounted(&read_flatpak(&everywhere())),
        [
            "/media/me/disk",
            "/mnt/backup",
            "/run/media/me/image",
            "/run/media/me/stick"
        ]
    );
}

#[test]
fn a_native_build_lists_every_real_mount() {
    assert_eq!(
        mounted(&read_native(&everywhere())),
        [
            "/",
            "/data",
            "/media/me/disk",
            "/mnt/backup",
            "/mnt2",
            "/run/media/me/image",
            "/run/media/me/stick"
        ]
    );
}

#[test]
fn the_applications_storage_is_on_the_mount_that_holds_it() {
    let lines = [
        ROOT,
        line(30, "8:5", "/home"),
        Line {
            parent: 30,
            ..line(31, "8:6", "/home/data2")
        },
    ];
    let native = Tree::new();
    native.dir("/home");
    let flatpak = Tree::new();
    flatpak.dir("/home").file("/.flatpak-info", "");
    for tree in [native, flatpak] {
        let places = read(&tree, &stable(&lines));
        assert!(places[OWN_STORAGE].is_own_storage);
        let own = mount(&places, OWN_STORAGE);
        assert_eq!(own.mount_point, "/home");
        assert_eq!(own.space, Reading::Value(space(30)));
    }
}

#[test]
fn subvolumes_are_places_and_a_folder_of_one_is_not() {
    let subvolume = |id, root, point, super_options| Line {
        root,
        file_system: "btrfs",
        source: "/dev/sda2",
        super_options,
        ..line(id, "0:30", point)
    };
    let root = Line {
        parent: 0,
        ..subvolume(1, "/@", "/", "rw,subvol=/@")
    };
    let places = read_native(&[
        root,
        subvolume(30, "/@home", "/home", "rw,subvol=/@home"),
        subvolume(31, "/@/usr/share", "/var/share", "rw,subvol=/@"),
        subvolume(
            32,
            "/@my\\040films,b",
            "/films",
            "rw,subvol=/@my\\040films,b",
        ),
        // Its subvolume is not mounted itself.
        subvolume(33, "/@old/files", "/old", "rw,subvol=/@old"),
    ]);
    assert_eq!(mounted(&places), ["/", "/films", "/home", "/old"]);
    let films = mount(&places, "/films");
    assert_eq!(films.file_system_options, ["rw", "subvol=/@my films,b"]);
}

#[test]
fn a_folder_is_a_place_when_its_filesystem_is_not_as_good_a_one() {
    let bound = |id, device, root, point| Line {
        root,
        ..line(id, device, point)
    };
    let places = read_native(&[
        ROOT,
        // As an image-based system does: all of it read-only, a folder of it writable.
        Line {
            options: "ro",
            ..line(30, "8:5", "/sysroot")
        },
        bound(31, "8:5", "/deploy/var", "/var"),
        Line {
            options: "ro",
            ..bound(32, "8:5", "/deploy/usr", "/usr")
        },
        // All of it is mounted where no place is.
        line(33, "8:6", "/boot"),
        bound(34, "8:6", "/files", "/files"),
    ]);
    assert_eq!(mounted(&places), ["/", "/files", "/sysroot", "/var"]);
}

#[test]
fn a_table_that_cannot_be_read_again_says_why() {
    let first = Ok(table(&with_disk(40, "8:17", "rw")));
    let fakes =
        stable(&with_disk(40, "8:17", "rw")).fresh(MOUNTINFO, [first, Err(Failure::Denied)]);
    let places = read(&Tree::new(), &fakes);
    assert_eq!(
        places[DISK].mount,
        Reading::NoValue(Reason::NeedsPrivileges)
    );
}

#[test]
fn a_hidden_mount_is_no_place() {
    let lines = [
        ROOT,
        line(30, "8:5", "/mnt/disk"),
        // Mounted over the first, and over the folder that holds another.
        Line {
            parent: 30,
            ..line(31, "8:6", "/mnt/disk")
        },
        line(32, "8:7", "/srv/a/disk"),
        line(33, "8:8", "/srv/a"),
    ];
    let places = read(&Tree::new(), &stable(&lines));
    assert_eq!(mounted(&places), ["/", "/mnt/disk", "/srv/a"]);
    assert_eq!(mount(&places, "/mnt/disk").device.to_string(), "8:6");
}

#[test]
fn a_table_over_its_bound_gives_no_places() {
    let tree = Tree::new();
    tree.file(MOUNTINFO, "x".repeat(4 * 1024 * 1024 + 1));
    let places = places::read(&Root::live(tree.path()), OWN_STORAGE);
    let Reading::NoValue(reason) = places else {
        panic!("{places:?}");
    };
    assert_eq!(
        reason,
        Reason::InputTooLarge {
            bound: Bound::MOUNTINFO
        }
    );
    assert_eq!(reason.to_string(), "input larger than expected");
}

const DISK: &str = "/mnt/disk";

/// The place at [`DISK`] when the table reads as `tables` one after the other, and each probe as in
/// `probes`: the mount ID, the space and whether it is writable.
fn read_changing(tables: &[Vec<Line>], probes: &[(u64, Space, bool)]) -> Option<Place> {
    let fakes = stable(&[ROOT])
        .fresh(MOUNTINFO, tables.iter().map(|lines| Ok(table(lines))))
        .mount_ids(DISK, probes.iter().map(|probe| Ok(probe.0)))
        .space(DISK, probes.iter().map(|probe| Ok(probe.1)))
        .writable(DISK, probes.iter().map(|probe| Ok(probe.2)));
    read(&Tree::new(), &fakes).remove(DISK)
}

fn with_disk(id: u64, device: &'static str, options: &'static str) -> Vec<Line> {
    vec![
        ROOT,
        Line {
            options,
            ..line(id, device, DISK)
        },
    ]
}

#[test]
fn a_mount_that_changes_twice_gives_no_facts() {
    let tables = [
        with_disk(40, "8:17", "rw"),
        with_disk(41, "8:18", "rw"),
        with_disk(42, "8:19", "rw"),
        with_disk(43, "8:20", "rw"),
    ];
    let probes = [(40, space(1), true), (42, space(2), true)];
    let place = read_changing(&tables, &probes).expect("the place is listed");
    assert_eq!(place.mount, Reading::NoValue(Reason::ChangedWhileRead));
}

#[test]
fn a_mount_replaced_once_gives_the_facts_of_the_second() {
    let second = with_disk(41, "8:18", "rw");
    let tables = [with_disk(40, "8:17", "rw"), second.clone(), second];
    // The first probe already saw the second mount, or still the first: neither counts.
    for first_id in [40, 41] {
        let probes = [(first_id, space(1), false), (41, space(2), true)];
        let place = read_changing(&tables, &probes).expect("the place is listed");
        let mount = place.mount.value().expect("the retry saw one mount");
        assert_eq!(mount.device.to_string(), "8:18");
        assert_eq!(mount.space, Reading::Value(space(2)));
        assert_eq!(mount.obstacle, None);
    }
}

#[test]
fn a_mount_replaced_between_the_reads_of_the_table_is_seen_by_its_id() {
    // The table is the same before and after; the probe was of another mount.
    let tables = [with_disk(40, "8:17", "rw")];
    let place = read_changing(&tables, &[(99, space(1), true), (40, space(2), true)])
        .expect("the place is listed");
    let mount = place.mount.value().expect("the retry saw one mount");
    assert_eq!(mount.space, Reading::Value(space(2)));
}

#[test]
fn a_remount_with_the_same_id_is_seen() {
    let read_only = Space {
        read_only: true,
        ..space(2)
    };
    let after = with_disk(40, "8:17", "ro");
    let tables = [with_disk(40, "8:17", "rw"), after.clone(), after];
    let place = read_changing(&tables, &[(40, space(1), true), (40, read_only, false)])
        .expect("the place is listed");
    let mount = place.mount.value().expect("the retry saw one mount");
    assert_eq!(mount.obstacle, Some(Obstacle::ReadOnly));
    assert_eq!(mount.space, Reading::Value(read_only));

    // The table does not show the remount yet, only the probe does, each time.
    let tables = [with_disk(40, "8:17", "rw")];
    let place = read_changing(&tables, &[(40, read_only, false)]).expect("the place is listed");
    assert_eq!(place.mount, Reading::NoValue(Reason::ChangedWhileRead));
}

#[test]
fn a_mount_that_is_gone_at_the_retry_is_no_place() {
    let tables = [with_disk(40, "8:17", "rw"), vec![ROOT]];
    assert_eq!(read_changing(&tables, &[(1, space(1), true)]), None);
}

#[test]
fn an_unchanged_subvolume_is_kept() {
    // Its folder's st_dev is not the device of the table: only the mount ID is compared.
    let btrfs = Line {
        root: "/@films",
        file_system: "btrfs",
        source: "/dev/sdb1",
        super_options: "rw,compress=zstd:3,subvol=/@films",
        ..line(40, "0:45", DISK)
    };
    let tree = Tree::new();
    tree.file("/sys/class/block/sdb1/dev", "8:17\n").file(
        "/run/udev/data/b8:17",
        "E:ID_FS_UUID=0a1b2c3d-1111-4222-8333-444455556666\n",
    );
    let fakes = stable(&[ROOT, btrfs]);
    let places = read(&tree, &fakes);
    let place = mount(&places, DISK);
    assert_eq!(place.space, Reading::Value(space(40)));
    assert_eq!(
        place.file_system_options,
        ["rw", "compress=zstd:3", "subvol=/@films"]
    );
    assert_eq!(
        place.identity,
        PlaceIdentity::FileSystem("0a1b2c3d-1111-4222-8333-444455556666".to_owned())
    );
}

#[test]
fn a_probe_that_fails_gives_its_reason() {
    let lines = with_disk(40, "8:17", "rw");
    let gone: Outcome<Space> = Err(Failure::Unreadable { errno: Some(5) });
    let fakes = stable(&lines).space(DISK, [gone]);
    let places = read(&Tree::new(), &fakes);
    let reason = Reason::Unreadable { errno: Some(5) };
    assert_eq!(mount(&places, DISK).space, Reading::NoValue(reason));

    // A kernel that does not tell the mount: nothing ties the probe to it.
    let old = Failure::Unreadable { errno: None };
    let fakes = stable(&lines).mount_ids(DISK, [Err(old)]);
    let places = read(&Tree::new(), &fakes);
    assert_eq!(places[DISK].mount, Reading::NoValue(old.into()));
}

/// Every place answers for itself when it is looked up alone, the application's own storage too, whose folder is
/// not there yet. Once something else is mounted there, it answers with that.
#[test]
fn a_place_is_looked_up_again_by_itself() {
    let tree = Tree::new();
    for point in ["/mnt/disk", "/mnt/other"] {
        tree.dir(point);
    }
    let lines = [
        ROOT,
        line(40, "8:17", "/mnt/disk"),
        line(41, "8:18", "/mnt/other"),
    ];
    let root = Root::live_with(tree.path(), stable(&lines));
    let Reading::Value(places) = places::read(&root, OWN_STORAGE) else {
        panic!("no places");
    };
    let key = |place: &Place| place.mount.clone().map(|mount| mount.key());
    let found: Vec<&str> = places.iter().map(|place| place.path.as_str()).collect();
    assert_eq!(found, [OWN_STORAGE, "/", "/mnt/disk", "/mnt/other"]);
    for place in &places {
        assert_eq!(
            places::mounted_now(&root, place),
            key(place),
            "{}",
            place.path
        );
    }

    let replaced = [
        ROOT,
        line(42, "8:33", "/mnt/disk"),
        Line {
            root: "/@other",
            ..line(41, "8:18", "/mnt/other")
        },
    ];
    let root = Root::live_with(tree.path(), stable(&replaced));
    for place in &places {
        let now = places::mounted_now(&root, place);
        assert!(now.value().is_some(), "{}", place.path);
        let is_same = !place.path.starts_with("/mnt");
        assert_eq!(now == key(place), is_same, "{}", place.path);
    }
    // Unmounted, its folder is one of the filesystem above it.
    let root = Root::live_with(tree.path(), stable(&[ROOT]).mount_ids("/mnt/disk", [Ok(1)]));
    let now = places::mounted_now(&root, &places[2]);
    assert_eq!(now, key(&places[1]));
}
