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

//! The comparison of what the host and the sandbox show, over hand-built machines.

use machine::{
    Fakes, Snapshot, Space,
    capture::{Capture, Source},
    compare::{self, CompareError, Comparison, Outcome, RequiredPlace, Side},
    redact::{Mapping, Redactor},
    test_util::Tree,
};
use serde_json::{Value, json};

const MOUNTINFO: &str = "/proc/self/mountinfo";
const STICK: &str = "/run/media/alexandra/1A2B-3C4D";
const SHARE: &str = "/mnt/share";
const HOME: &str = "22 1 8:16 / /home rw - ext4 /dev/sdb rw";
const STICK_LINE: &str = "40 22 8:1 / /run/media/alexandra/1A2B-3C4D rw - vfat /dev/sda1 rw";
const SHARE_LINE: &str = "41 22 0:50 / /mnt/share rw - cifs //fileserver/my\\040films rw";
const FOLDER_LINE: &str = "39 22 0:30 /mnt /mnt rw - tmpfs tmpfs rw";
const SHARE_BELOW: &str = "41 39 0:50 / /mnt/share rw - cifs //fileserver/my\\040films rw";
const REQUIRED: &str = r#"[
    {"mount_point": "/run/media/alexandra/1A2B-3C4D", "uuid": "1A2B-3C4D"},
    {"mount_point": "/mnt/share", "file_system": "cifs", "source": "//fileserver/my films"}
]"#;

/// A machine as one side sees it: the mounts, the UUID of the stick and the model of its drive.
struct View<'a> {
    is_flatpak: bool,
    mounts: &'a [&'a str],
    uuid: &'a str,
    model: &'a str,
}

const HOST: View<'static> = View {
    is_flatpak: false,
    mounts: &[HOME, STICK_LINE, SHARE_LINE],
    uuid: "1A2B-3C4D",
    model: "Stick",
};
const SANDBOX: View<'static> = View {
    is_flatpak: true,
    // The folders of the sandbox are mounts of their own, and no places.
    mounts: &[HOME, FOLDER_LINE, STICK_LINE, SHARE_BELOW],
    ..HOST
};

impl View<'_> {
    /// The capture of the machine, with the placeholders of `mapping`.
    fn capture(&self, mapping: Mapping) -> Capture {
        let tree = Tree::new();
        for (directory, number) in [
            ("/sys/devices/pci0000:00/usb1/1-1/host1/block/sda", "8:0"),
            ("/sys/devices/pci0000:00/ata1/host2/block/sdb", "8:16"),
        ] {
            let name = directory.rsplit('/').next().unwrap_or_default();
            let below = directory.trim_start_matches("/sys/");
            tree.file(&format!("{directory}/dev"), format!("{number}\n"))
                .file(&format!("{directory}/size"), "2048\n")
                .dir(&format!("{directory}/slaves"))
                .file(
                    &format!("{directory}/device/model"),
                    format!("{}\n", self.model),
                )
                .link(&format!("/sys/block/{name}"), &format!("../{below}"))
                .link(
                    &format!("/sys/dev/block/{number}"),
                    &format!("../../{below}"),
                );
        }
        let partition = "/sys/devices/pci0000:00/usb1/1-1/host1/block/sda/sda1";
        tree.file(&format!("{partition}/dev"), "8:1\n")
            .file(&format!("{partition}/partition"), "1\n")
            .link(
                "/sys/dev/block/8:1",
                "../../devices/pci0000:00/usb1/1-1/host1/block/sda/sda1",
            )
            .file(
                "/run/udev/data/b8:1",
                format!("E:ID_FS_UUID={}\n", self.uuid),
            )
            .file("/proc/sys/kernel/hostname", "tuxedo-tower\n")
            .file(
                "/etc/passwd",
                "alexandra:x:1000:1000:A:/home/alexandra:/bin/sh\n",
            )
            .file(
                "/proc/self/status",
                "Name:\tcapture\nUid:\t1000\t1000\t1000\t1000\n",
            )
            .dir("/home/app");
        if self.is_flatpak {
            tree.file("/.flatpak-info", "[Application]\n");
        }
        let space = Space {
            total: 1 << 30,
            // What is free is another amount on each side.
            free: if self.is_flatpak { 100 } else { 200 },
            available: 100,
            read_only: false,
        };
        let mut fakes = Fakes::new().fresh(MOUNTINFO, [Ok(self.mounts.join("\n"))]);
        for (path, id) in [("/home", 22), (STICK, 40), (SHARE, 41)] {
            fakes = fakes
                .mount_ids(path, [Ok(id)])
                .space(path, [Ok(space)])
                .writable(path, [Ok(true)]);
        }
        let own_storage = if self.is_flatpak {
            "/home/app"
        } else {
            "/home"
        };
        Source::new(tree.path(), own_storage)
            .with_fakes(fakes)
            .with_mapping(mapping)
            .record(Snapshot::read)
            .unwrap_or_else(|error| panic!("{error}"))
    }
}

/// The comparison of two views that share a mapping, with the places `required` in JSON.
fn compared(host: &View, sandbox: &View, required: &str) -> Comparison {
    let on_host = host.capture(Mapping::default());
    let in_sandbox = sandbox.capture(on_host.mapping.clone());
    let tree = Tree::new();
    tree.file("/proc/sys/kernel/hostname", "tuxedo-tower\n");
    let source = Source::new(tree.path(), "/none").with_login("alexandra");
    let mut redactor = Redactor::new(source.identity(), in_sandbox.mapping);
    redactor.learn_mapped();
    let required: Vec<RequiredPlace> =
        serde_json::from_str(required).unwrap_or_else(|error| panic!("{required}: {error}"));
    let required: Vec<RequiredPlace> = required
        .into_iter()
        .map(|place| place.redacted(&mut redactor))
        .collect();
    compare::compare(&on_host.snapshot, &in_sandbox.snapshot, &required)
        .unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn the_same_machine_is_equal_on_both_sides() {
    let comparison = compared(&HOST, &SANDBOX, REQUIRED);
    assert_eq!(comparison.outcome, Outcome::Equal, "{comparison:?}");
    assert_eq!(
        comparison.places,
        ["/mnt/share", "/run/media/USER/REDACTED-UUID-1"]
    );
    // Their own storage is not the same, which is reported and decides nothing.
    assert_ne!(
        comparison.own_storage.host["path"],
        comparison.own_storage.sandbox["path"]
    );
    let report = serde_json::to_string(&comparison).expect("a comparison serialises");
    for private in ["alexandra", "1A2B", "fileserver", "films"] {
        assert!(!report.contains(private), "{private}: {report}");
    }
}

#[test]
fn the_drive_is_part_of_what_is_compared() {
    let snapshot: Value = serde_json::from_str(&HOST.capture(Mapping::default()).snapshot)
        .unwrap_or_else(|error| panic!("{error}"));
    let behind = snapshot["places"]["value"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|place| &place["mount"]["value"]["behind"])
        .find(|behind| behind["drive"]["name"] == "sda");
    assert!(behind.is_some(), "{snapshot:#}");
}

#[test]
fn nothing_to_compare_is_inconclusive() {
    let host = View {
        mounts: &[HOME],
        ..HOST
    };
    let sandbox = View {
        mounts: &[HOME],
        ..SANDBOX
    };
    assert_eq!(
        compared(&host, &sandbox, "[]").outcome,
        Outcome::Inconclusive
    );

    // Unless a place had to be there: both sides miss it.
    let comparison = compared(&host, &sandbox, REQUIRED);
    assert_eq!(comparison.outcome, Outcome::Different);
    assert_eq!(comparison.required.len(), 4);
    assert!(
        comparison
            .required
            .iter()
            .all(|missing| !missing.is_another)
    );
}

#[test]
fn a_place_on_one_side_only_is_a_difference() {
    let sandbox = View {
        mounts: &[HOME, SHARE_LINE],
        ..SANDBOX
    };
    let comparison = compared(&HOST, &sandbox, REQUIRED);
    assert_eq!(comparison.outcome, Outcome::Different);
    assert_eq!(comparison.differences.len(), 1);
    assert_eq!(comparison.differences[0].field, "mount");
    assert_eq!(comparison.differences[0].host, "/dev/sda1");
    assert!(comparison.differences[0].sandbox.is_null());
    let sides: Vec<Side> = comparison
        .required
        .iter()
        .map(|missing| missing.side)
        .collect();
    assert_eq!(sides, [Side::Sandbox]);
}

#[test]
fn a_required_place_with_another_filesystem_fails() {
    // Both sides agree, on what was not asked for.
    let host = View {
        uuid: "5E6F-7A8B",
        ..HOST
    };
    let sandbox = View {
        uuid: "5E6F-7A8B",
        ..SANDBOX
    };
    let comparison = compared(&host, &sandbox, REQUIRED);
    assert_eq!(comparison.outcome, Outcome::Different);
    assert!(comparison.differences.is_empty(), "{comparison:?}");
    assert_eq!(comparison.required.len(), 2);

    let other = REQUIRED.replace("my films", "others");
    let comparison = compared(&HOST, &SANDBOX, &other);
    assert_eq!(comparison.outcome, Outcome::Different);
    assert_eq!(comparison.required.len(), 2);
    assert!(comparison.required.iter().all(|missing| missing.is_another));
}

#[test]
fn another_uuid_or_model_is_a_difference() {
    let fields = |sandbox: &View| {
        let comparison = compared(&HOST, sandbox, "[]");
        assert_eq!(comparison.outcome, Outcome::Different);
        comparison
            .differences
            .into_iter()
            .map(|difference| difference.field)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        fields(&View {
            uuid: "5E6F-7A8B",
            ..SANDBOX
        }),
        ["identity"]
    );
    assert_eq!(
        fields(&View {
            model: "Other",
            ..SANDBOX
        }),
        ["model"]
    );
}

/// The snapshots of both sides, with `change` made to the drive of the stick and to what is behind it.
fn compared_with(
    change_host: impl Fn(&mut Value, &mut Value),
    change_sandbox: impl Fn(&mut Value, &mut Value),
) -> Comparison {
    let on_host = HOST.capture(Mapping::default());
    let in_sandbox = SANDBOX.capture(on_host.mapping.clone());
    let changed = |snapshot: &str, change: &dyn Fn(&mut Value, &mut Value)| {
        let mut snapshot: Value =
            serde_json::from_str(snapshot).unwrap_or_else(|error| panic!("{error}"));
        let mut drive = snapshot["drives"]["value"][0].take();
        assert_eq!(drive["name"], "sda");
        let places = snapshot["places"]["value"].as_array_mut();
        let behind = places
            .into_iter()
            .flatten()
            .filter_map(|place| place.pointer_mut("/mount/value/behind"))
            .find(|behind| behind["drive"]["name"] == "sda")
            .unwrap_or_else(|| panic!("no place on the stick"));
        change(&mut drive, behind);
        snapshot["drives"]["value"][0] = drive;
        snapshot.to_string()
    };
    compare::compare(
        &changed(&on_host.snapshot, &change_host),
        &changed(&in_sandbox.snapshot, &change_sandbox),
        &[],
    )
    .unwrap_or_else(|error| panic!("{error}"))
}

#[test]
fn another_drive_link_or_hint_is_a_difference() {
    let fields = |change: &dyn Fn(&mut Value, &mut Value)| {
        let comparison = compared_with(|_, _| {}, change);
        assert_eq!(comparison.outcome, Outcome::Different);
        comparison
            .differences
            .into_iter()
            .map(|difference| difference.field)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        fields(&|_, behind| behind["drive"]["layers"] = json!([])),
        ["behind"]
    );
    assert_eq!(
        fields(&|drive, _| drive["link"] = json!({ "value": "other" })),
        ["link"]
    );
    assert_eq!(
        fields(&|drive, _| drive["hint"] = json!({ "usb2": { "megabytes": 40 } })),
        ["hint"]
    );
}

#[test]
fn the_rate_a_link_has_now_is_not_compared() {
    let link = |current: &str, maximum: &str| {
        let end = json!({ "current": current, "maximum": maximum });
        json!({ "value": { "pcie": { "drive": end, "bridges": [end] } } })
    };
    let with = |link: Value| move |drive: &mut Value, _: &mut Value| drive["link"] = link.clone();
    let comparison = compared_with(with(link("gen4", "gen4")), with(link("gen1", "gen4")));
    assert_eq!(comparison.outcome, Outcome::Equal, "{comparison:?}");
    let comparison = compared_with(with(link("gen4", "gen4")), with(link("gen4", "gen3")));
    assert_eq!(comparison.outcome, Outcome::Different);
}

#[test]
fn a_server_named_like_a_word_of_the_kernel_has_the_same_placeholder_on_both_sides() {
    for server in ["data", "block", "devices"] {
        let share = SHARE_LINE.replace("fileserver", server);
        let mounts = [HOME, STICK_LINE, &share];
        let host = View {
            mounts: &mounts,
            ..HOST
        };
        let sandbox = View {
            mounts: &mounts,
            ..SANDBOX
        };
        let required = REQUIRED.replace("fileserver", server);
        let comparison = compared(&host, &sandbox, &required);
        assert_eq!(
            comparison.outcome,
            Outcome::Equal,
            "{server}: {comparison:?}"
        );
    }
}

#[test]
fn only_a_host_and_a_sandbox_are_compared() {
    let host = HOST.capture(Mapping::default()).snapshot;
    let sandbox = SANDBOX.capture(Mapping::default()).snapshot;
    for (first, second) in [(&host, &host), (&sandbox, &sandbox), (&sandbox, &host)] {
        assert!(matches!(
            compare::compare(first, second, &[]),
            Err(CompareError::WrongSides)
        ));
    }
    assert!(matches!(
        compare::compare(&host, "{}", &[]),
        Err(CompareError::NotASnapshot(_))
    ));
}

#[test]
fn a_required_place_is_one_of_two_forms() {
    for text in [
        r#"[{"mount_point": "/mnt/a"}]"#,
        r#"[{"mount_point": "/mnt/a", "uid": "1A2B-3C4D"}]"#,
        r#"[{"mount_point": "/mnt/a", "file_system": "cifs"}]"#,
        r#"[{"mount_point": "/mnt/a", "uuid": "1A2B-3C4D", "source": "//a/b"}]"#,
    ] {
        assert!(
            serde_json::from_str::<Vec<RequiredPlace>>(text).is_err(),
            "{text}"
        );
    }
}
