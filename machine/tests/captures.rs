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

//! The captures of real machines (`tests/testdata/captures/`, as they were captured): each replays to the
//! snapshot taken with it, holds nothing with the shape of an identifier, and has the drives that spike
//! 3 found behind its places (`tests/expectations/`).

use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use machine::{
    Snapshot,
    capture::to_json,
    compare::{self, Outcome},
    inventory::Inventory,
    recording::Recording,
    validate,
};
use serde_json::Value;

/// The machines, each with a capture of the host and maybe one of the sandbox.
const HOSTS: [&str; 4] = ["desktop-host", "laptop-1-host", "laptop-2-host", "nas-host"];
/// The captures taken with one mapping: the host, then the sandbox.
const PAIRS: [(&str, &str); 3] = [
    ("desktop-host", "desktop-sandbox"),
    ("laptop-1-host", "laptop-1-sandbox"),
    ("laptop-2-host", "laptop-2-sandbox"),
];

fn directory(of: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join(of)
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn json(path: &Path) -> Value {
    serde_json::from_str(&read(path)).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// Every capture, by name.
fn captures() -> BTreeSet<String> {
    let names: BTreeSet<String> = fs::read_dir(directory("testdata/captures"))
        .unwrap_or_else(|error| panic!("the captures: {error}"))
        .map(|entry| {
            let entry = entry.unwrap_or_else(|error| panic!("a capture: {error}"));
            entry.file_name().to_string_lossy().into_owned()
        })
        .collect();
    let known: BTreeSet<String> = HOSTS
        .into_iter()
        .chain(
            PAIRS
                .into_iter()
                .flat_map(|(host, sandbox)| [host, sandbox]),
        )
        .map(str::to_owned)
        .collect();
    assert_eq!(
        names, known,
        "a capture without a test, or a test without its capture"
    );
    names
}

fn snapshot(name: &str) -> String {
    read(
        &directory("testdata/captures")
            .join(name)
            .join("snapshot.json"),
    )
}

fn recording(name: &str) -> Recording {
    Recording::load(&directory("testdata/captures").join(name))
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

#[test]
fn each_capture_replays_to_its_snapshot() {
    for name in captures() {
        let recording = recording(&name);
        let own_storage = recording.own_storage().to_owned();
        let replayed = Snapshot::read(&recording.into_root(), &own_storage);
        let replayed = to_json(&replayed).expect("a snapshot serialises");
        assert_eq!(replayed, snapshot(&name), "{name}");
    }
}

/// That no value of the machine is there was checked when it was captured, with the values at hand. This
/// is what can be checked without them.
#[test]
fn no_capture_holds_the_shape_of_an_identifier() {
    for name in captures() {
        let findings = validate::check(&recording(&name), &snapshot(&name), &Inventory::default());
        assert!(findings.is_empty(), "{name}: {findings:?}");
    }
}

#[test]
fn the_sandbox_shows_what_the_host_shows() {
    for (host, sandbox) in PAIRS {
        let comparison = compare::compare(&snapshot(host), &snapshot(sandbox), &[])
            .unwrap_or_else(|error| panic!("{host}: {error}"));
        assert_eq!(comparison.outcome, Outcome::Equal, "{comparison:?}");
    }
}

/// What does not hold of the `expectations` in `snapshot`: for each place, by its path, what is behind it
/// and what its drive says. A `null` says that there is nothing.
fn failures(expectations: &Value, snapshot: &Value) -> Vec<String> {
    const OF_MOUNT: [&str; 3] = ["file_system", "kind", "behind"];
    const OF_DRIVE: [&str; 5] = ["model", "transport", "link", "hint", "from_windows"];
    let list = |name: &str| {
        let list = snapshot[name]["value"].as_array().cloned();
        list.unwrap_or_default()
    };
    let (places, drives) = (list("places"), list("drives"));
    let items = expectations["places"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut failures = Vec::new();
    if items.is_empty() {
        failures.push("no place is expected".to_owned());
    }
    let power = &snapshot["power"]["value"];
    if expectations["power"] != *power {
        failures.push(format!(
            "the power is {power}, not {}",
            expectations["power"]
        ));
    }
    for item in items {
        let path = &item["path"];
        let expected = item.as_object().cloned().unwrap_or_default();
        let asserted = expected.keys().filter(|key| *key != "path").count();
        if asserted == 0 {
            failures.push(format!("{path}: nothing is expected of it"));
        }
        let Some(place) = places.iter().find(|place| place["path"] == *path) else {
            failures.push(format!("{path}: no such place"));
            continue;
        };
        let mount = &place["mount"]["value"];
        let name = &mount["behind"]["drive"]["name"];
        let drive = drives.iter().find(|drive| drive["name"] == *name);
        for (key, expected) in expected.iter().filter(|(key, _)| *key != "path") {
            let found = if OF_MOUNT.contains(&key.as_str()) {
                mount.get(key)
            } else if OF_DRIVE.contains(&key.as_str()) {
                let found = drive.and_then(|drive| drive.get(key));
                // A reading is compared by its value.
                found.map(|found| found.get("value").unwrap_or(found))
            } else {
                failures.push(format!("{path}: {key} is nothing that can be expected"));
                continue;
            };
            if found != Some(expected) {
                failures.push(format!("{path}: {key} is {found:?}, not {expected}"));
            }
        }
    }
    failures
}

#[test]
fn the_drives_are_those_spike_3_found() {
    for name in captures() {
        let expectations = json(&directory("expectations").join(format!("{name}.json")));
        let snapshot: Value = serde_json::from_str(&snapshot(&name))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let failures = failures(&expectations, &snapshot);
        assert!(failures.is_empty(), "{name}:\n{}", failures.join("\n"));
    }
}

#[test]
fn no_place_of_the_nas_has_a_drive_of_its_own() {
    let snapshot: Value =
        serde_json::from_str(&snapshot("nas-host")).unwrap_or_else(|error| panic!("{error}"));
    let places = snapshot["places"]["value"].as_array().expect("the places");
    assert_eq!(places.len(), 109);
    for place in places {
        let mount = &place["mount"]["value"];
        assert_eq!(mount["kind"], "zfs", "{place}");
        assert_eq!(mount["behind"]["not_one_drive"], "zfs", "{place}");
    }
}

#[test]
fn an_expectation_that_asserts_nothing_is_refused() {
    let snapshot = serde_json::json!({
        "places": { "value": [
            { "path": "/mnt/a", "mount": { "value": { "kind": "local" } } }
        ] },
        "drives": { "value": [] },
        "power": { "value": "mains" }
    });
    let check = |text: &str| {
        let expectations = serde_json::from_str(text).unwrap_or_else(|error| panic!("{error}"));
        failures(&expectations, &snapshot).len()
    };
    assert_eq!(
        check(r#"{"power": "mains", "places": [{"path": "/mnt/a", "kind": "local"}]}"#),
        0
    );
    for refused in [
        r#"{"power": "mains"}"#,
        r#"{"places": [{"path": "/mnt/a", "kind": "local"}]}"#,
        r#"{"power": "mains", "places": []}"#,
        r#"{"power": "mains", "places": [{"path": "/mnt/a"}]}"#,
        r#"{"power": "mains", "places": [{"path": "/mnt/b", "kind": "local"}]}"#,
        r#"{"power": "mains", "places": [{"path": "/mnt/a", "kind": "loop"}]}"#,
        r#"{"power": "mains", "places": [{"path": "/mnt/a", "kinds": "local"}]}"#,
        r#"{"power": "mains", "places": [{"path": "/mnt/a", "model": "Disk"}]}"#,
        r#"{"power": "mains", "places": [{"path": "/mnt/a", "model": null}]}"#,
    ] {
        assert_eq!(check(refused), 1, "{refused}");
    }
}
