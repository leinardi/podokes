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

//! `build-aux/release.conf`, which the make fragments and `make release-bump` read, names this
//! application: the two Flatpak manifests, the Meson project, the root package, the metainfo and the
//! repository. What a value may be, `scripts/release-conf.sh` checks whenever make runs. And a release
//! goes to GitHub only as long as the marker says that Flathub has no repository for the application.

use meta::{document, edited, repo};
use repo_meta::toolchain::make_value;
use repo_meta::yaml::Value as Json;
use toml::{Table, Value};

const CONF: &str = "build-aux/release.conf";
/// The stable manifest and the Devel one.
const MANIFESTS: [&str; 2] = [
    "build-aux/com.leinardi.Podokes.json",
    "build-aux/com.leinardi.Podokes.Devel.json",
];

/// What `conf` says that the repository does not, by key.
fn conf_problems(conf: &str) -> Vec<&'static str> {
    let repo = repo();
    let cargo: Table = repo
        .read("Cargo.toml")
        .parse()
        .unwrap_or_else(|error| panic!("parse Cargo.toml: {error}"));
    let cargo = Value::Table(cargo);
    let text = |path: &[&str]| {
        path.iter()
            .try_fold(&cargo, |value, key| value.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let meson = repo.read("meson.build");
    let key = |name: &str| make_value(conf, name).unwrap_or_default();
    let (app, module) = (key("APP_ID"), key("MODULE"));
    let [stable, devel] = MANIFESTS.map(document);
    let id = |manifest: &Json| manifest.get("id").and_then(Json::as_str).map(str::to_owned);
    let modules = stable.get("modules").and_then(Json::as_array);
    let named = modules.is_some_and(|modules| {
        modules
            .iter()
            .any(|entry| entry.get("name").and_then(Json::as_str) == Some(module.as_str()))
    });
    [
        ("APP_ID", id(&stable) == Some(app.clone())),
        ("APP_ID", id(&devel) == Some(format!("{app}.Devel"))),
        ("APP_ID", meson.contains(&format!("\nbase_id = '{app}'\n"))),
        (
            "APP_ID",
            repo.path(&format!("data/{app}.metainfo.xml.in.in"))
                .is_file(),
        ),
        ("MODULE", module == text(&["package", "name"])),
        ("MODULE", named),
        (
            "MODULE",
            meson.starts_with(&format!("project(\n    '{module}',\n")),
        ),
        (
            "REPOSITORY",
            format!("https://github.com/{}", key("REPOSITORY"))
                == text(&["workspace", "package", "repository"]),
        ),
    ]
    .into_iter()
    .filter(|(_, agrees)| !agrees)
    .map(|(name, _)| name)
    .collect()
}

#[test]
fn the_release_configuration_names_this_application() {
    let conf = repo().read(CONF);
    assert_eq!(conf_problems(&conf), Vec::<&str>::new());
}

/// The negative control, on the real file: each key with another value.
#[test]
fn another_application_is_refused() {
    let conf = repo().read(CONF);
    for (from, to, want) in [
        (
            "com.leinardi.Podokes",
            "com.leinardi.Other",
            vec!["APP_ID"; 4],
        ),
        ("MODULE=podokes", "MODULE=other", vec!["MODULE"; 3]),
        ("leinardi/podokes", "leinardi/other", vec!["REPOSITORY"]),
    ] {
        assert_eq!(conf_problems(&edited(&conf, from, to)), want, "{to}");
    }
}

const MAKEFILE: &str = "Makefile";
/// While this file is there, Flathub has no repository for the application (scripts/release.sh).
const MARKER: &str = "build-aux/flathub/first-submission";

const GITHUB_ONLY: &str = "FLATHUB               := none\n";

/// What is wrong with where a release goes: GitHub only without the marker, or Flathub with it. The
/// value counts only before the fragments, which give `FLATHUB` its default.
fn flathub_problem(makefile: &str, marker: bool) -> Option<&'static str> {
    let before = makefile.split("\ninclude ").next().unwrap_or_default();
    let github_only = make_value(before, "FLATHUB").as_deref() == Some("none");
    match (github_only, marker) {
        (false, true) => Some("FLATHUB is not none, and the marker is there"),
        (true, false) => Some("FLATHUB is none, and the marker is gone"),
        _ => None,
    }
}

#[test]
fn a_release_goes_to_github_only_while_flathub_has_no_repository() {
    let marker = repo().tracked_or_new(&[]).iter().any(|file| file == MARKER);
    let makefile = repo().read(MAKEFILE);
    assert_eq!(flathub_problem(&makefile, marker), None);
    // The controls: the marker the other way round, and the line gone, with another value, and too late.
    assert!(flathub_problem(&makefile, !marker).is_some());
    let late = format!("{}{GITHUB_ONLY}", edited(&makefile, GITHUB_ONLY, ""));
    for altered in [
        edited(&makefile, GITHUB_ONLY, ""),
        edited(&makefile, GITHUB_ONLY, "FLATHUB               :=\n"),
        late,
    ] {
        assert!(flathub_problem(&altered, true).is_some());
    }
}
