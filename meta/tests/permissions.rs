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

//! The permissions of the Flatpak: the `finish-args` of both manifests are the list
//! docs/architecture.md gives, so that none is added without saying so there. The Devel manifest can
//! have variables of the environment besides.

use std::collections::BTreeSet;

use meta::{document, edited, parse, repo};
use repo_meta::yaml::Value;
use repo_meta::{Problem, pattern, report};

const ARCHITECTURE: &str = "docs/architecture.md";
const STABLE: &str = "build-aux/com.leinardi.Podokes.json";
const DEVEL: &str = "build-aux/com.leinardi.Podokes.Devel.json";

/// The permissions the paragraph "**Permissions**" of `architecture` names, in backticks.
fn documented(architecture: &str) -> BTreeSet<String> {
    let start = architecture
        .find("- **Permissions**")
        .unwrap_or_else(|| panic!("{ARCHITECTURE} has no list of permissions"));
    let item = &architecture[start + 1..];
    let item = item.find("\n- ").map_or(item, |end| &item[..end]);
    pattern(r"`(--[^`]+)`")
        .captures_iter(item)
        .map(|found| found[1].to_owned())
        .collect()
}

/// The `finish-args` of `manifest`.
fn granted(manifest: &Value) -> Vec<String> {
    manifest
        .get("finish-args")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|argument| argument.as_str().map(str::to_owned))
        .collect()
}

/// Everything wrong with the permissions of the two manifests against `architecture`.
fn problems(architecture: &str, stable: &Value, devel: &Value) -> Vec<Problem> {
    let documented = documented(architecture);
    let mut problems = Vec::new();
    if documented.is_empty() {
        problems.push(Problem::at(ARCHITECTURE, "names no permission".to_owned()));
    }
    for (file, manifest) in [(STABLE, stable), (DEVEL, devel)] {
        let mut arguments = granted(manifest);
        if file == DEVEL {
            arguments.retain(|argument| !argument.starts_with("--env="));
        }
        for argument in &arguments {
            if !documented.contains(argument) {
                problems.push(Problem::at(
                    file,
                    format!("{argument} is not in {ARCHITECTURE}"),
                ));
            }
        }
        for argument in &documented {
            if !arguments.contains(argument) {
                problems.push(Problem::at(file, format!("{argument} is missing")));
            }
        }
    }
    problems
}

#[test]
fn the_permissions_are_the_documented_ones() {
    let problems = problems(
        &repo().read(ARCHITECTURE),
        &document(STABLE),
        &document(DEVEL),
    );
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control, on the real files: a permission added to one manifest, one taken from it, a
/// variable in the stable one, a wider one, and one the document no longer names.
#[test]
fn another_permission_is_refused() {
    const UDEV: &str = "\"--filesystem=/run/udev:ro\"";
    let architecture = repo().read(ARCHITECTURE);
    let (stable, devel) = (repo().read(STABLE), repo().read(DEVEL));
    for (from, to, count) in [
        (UDEV, format!("{UDEV},\n\"--share=network\""), 1),
        (UDEV, format!("{UDEV},\n\"--env=RUST_LOG=debug\""), 1),
        (UDEV, "\"--filesystem=/run/udev\"".to_owned(), 2),
        ("\"--filesystem=/mnt\",", String::new(), 1),
    ] {
        let altered = parse(STABLE, &edited(&stable, from, &to));
        let found = problems(&architecture, &altered, &parse(DEVEL, &devel));
        assert_eq!(found.len(), count, "{to}: {}", report(&found));
    }
    let altered = parse(
        DEVEL,
        &edited(&devel, UDEV, &format!("{UDEV},\n\"--device=all\"")),
    );
    let found = problems(&architecture, &parse(STABLE, &stable), &altered);
    assert_eq!(found.len(), 1, "{}", report(&found));

    let undocumented = edited(&architecture, "`--filesystem=/run/udev:ro`", "udev's data");
    let found = problems(
        &undocumented,
        &parse(STABLE, &stable),
        &parse(DEVEL, &devel),
    );
    assert_eq!(found.len(), 2, "{}", report(&found));
}
