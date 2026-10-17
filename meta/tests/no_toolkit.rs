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

//! `machine` and `bench` reach neither GLib nor GTK (docs/architecture.md, "Workspace"): a complete
//! test runs without a window, and their tests without a display. The compiler does not refuse such a
//! dependency, so this test reads the resolved graph, transitive, build and test dependencies
//! included.

use std::collections::{BTreeMap, VecDeque};
use std::path::Path;

use meta::repo;
use repo_meta::boundary::metadata;
use repo_meta::scratch::ScratchRepo;
use repo_meta::yaml::Value;
use repo_meta::{Problem, pattern, report};

/// The members that must stay without a toolkit.
const MEMBERS: [&str; 2] = ["bench", "machine"];

/// The packages of GLib, GTK and what they bring: the bindings and their `-sys` crates.
const TOOLKIT: &str =
    "^(glib|gobject|gio|gdk|gsk|gtk|libadwaita|pango|pangocairo|cairo|graphene)([0-9]|-|$)";

/// Every path from a member of [`MEMBERS`] to a package of the toolkit in `metadata`, the output of
/// `cargo metadata`. A member that is not in the graph is a problem too.
fn toolkit_problems(metadata: &Value) -> Vec<Problem> {
    let toolkit = pattern(TOOLKIT);
    let text = |value: &Value, key: &str| value[key].as_str().unwrap_or_default().to_owned();
    let list = |value: &Value| value.as_array().cloned().unwrap_or_default();
    let names: BTreeMap<String, String> = list(&metadata["packages"])
        .iter()
        .map(|package| (text(package, "id"), text(package, "name")))
        .collect();
    let edges: BTreeMap<String, Vec<String>> = list(&metadata["resolve"]["nodes"])
        .iter()
        .map(|node| {
            let next = list(&node["dependencies"]);
            let next = next.iter().filter_map(Value::as_str).map(str::to_owned);
            (text(node, "id"), next.collect())
        })
        .collect();
    let members = list(&metadata["workspace_members"]);
    let mut problems = Vec::new();
    for member in MEMBERS {
        let Some(start) = members
            .iter()
            .filter_map(Value::as_str)
            .find(|id| names.get(*id).is_some_and(|name| name == member))
            .filter(|id| edges.contains_key(*id))
        else {
            problems.push(Problem::new(format!("{member} is not in the graph")));
            continue;
        };
        let mut paths = BTreeMap::from([(start, member.to_owned())]);
        let mut queue = VecDeque::from([start]);
        while let Some(id) = queue.pop_front() {
            for next in edges.get(id).into_iter().flatten() {
                if paths.contains_key(next.as_str()) {
                    continue;
                }
                let name = names.get(next).map_or("?", String::as_str);
                let path = format!("{} -> {name}", paths[id]);
                if toolkit.is_match(name) {
                    problems.push(Problem::new(path.clone()));
                }
                paths.insert(next, path);
                queue.push_back(next);
            }
        }
    }
    problems
}

#[test]
fn machine_and_bench_reach_no_toolkit() {
    let metadata = metadata(repo().root()).unwrap_or_else(|problem| panic!("{problem}"));
    let problems = toolkit_problems(&metadata);
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control, a workspace of the same shape: `bench` reaches GTK through another package,
/// as a dependency and as one of its tests alone, and `machine` is missing.
#[test]
fn a_toolkit_is_found_through_another_package() {
    let package = |name: &str, rest: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n{rest}")
    };
    let graph = |machine: &str, bench: &str| {
        let scratch = ScratchRepo::new();
        let members = "[workspace]\nmembers = [\"bench\", \"machine\"]\nresolver = \"3\"\n";
        scratch.write("Cargo.toml", members);
        scratch.write("machine/Cargo.toml", &package(machine, ""));
        scratch.write("bench/Cargo.toml", &package("bench", bench));
        scratch.write(
            "vendor/middle/Cargo.toml",
            &package("middle", "[dependencies]\ngtk4 = { path = \"../gtk4\" }\n"),
        );
        scratch.write("vendor/gtk4/Cargo.toml", &package("gtk4", ""));
        for member in ["machine", "bench", "vendor/middle", "vendor/gtk4"] {
            scratch.write(&format!("{member}/src/lib.rs"), "");
        }
        let (done, output) = scratch.run(
            Path::new(env!("CARGO")),
            &["generate-lockfile", "--offline"],
        );
        assert!(done, "{output}");
        metadata(scratch.path()).unwrap_or_else(|problem| panic!("{problem}"))
    };
    assert_eq!(toolkit_problems(&graph("machine", "")), []);
    for table in ["dependencies", "dev-dependencies"] {
        let bench = format!("[{table}]\nmiddle = {{ path = \"../vendor/middle\" }}\n");
        let problems = report(&toolkit_problems(&graph("machine", &bench)));
        assert!(problems.contains("bench -> middle -> gtk4"), "{problems}");
    }
    let problems = report(&toolkit_problems(&graph("other", "")));
    assert!(
        problems.contains("machine is not in the graph"),
        "{problems}"
    );
}

/// The names the pattern has to know, and some it has to leave alone.
#[test]
fn the_toolkit_is_known_by_name() {
    let toolkit = pattern(TOOLKIT);
    for name in [
        "glib",
        "glib-sys",
        "gobject-sys",
        "gio",
        "gdk4-wayland",
        "gtk4",
        "gsk4-sys",
    ] {
        assert!(toolkit.is_match(name), "{name}");
    }
    for name in [
        "libadwaita",
        "pango-sys",
        "cairo-rs",
        "graphene-rs",
        "gdk-pixbuf",
    ] {
        assert!(toolkit.is_match(name), "{name}");
    }
    for name in ["glob", "gettext-rs", "gimli", "serde", "rustix"] {
        assert!(!toolkit.is_match(name), "{name}");
    }
}
