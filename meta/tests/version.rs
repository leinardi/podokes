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

//! One version in the four files `make release-bump` writes: the root package's in `Cargo.toml`, its
//! `Cargo.lock` entry, the Meson project version and the newest `<release>` of the metainfo agree. At
//! `0.0.0`, before the first release, the metainfo has no `<release>`.

use meta::{edited, repo};
use repo_meta::flatpak::{Source, UNRELEASED, VersionFiles, newest_release};
use repo_meta::{Problem, report};

const FILES: [&str; 4] = [
    "Cargo.toml",
    "Cargo.lock",
    "meson.build",
    "data/com.leinardi.Podokes.metainfo.xml.in.in",
];

/// The disagreements between the four files, given their texts in the order of [`FILES`]. `repo-meta`
/// allows an older `<release>` beside `0.0.0`, for an application with a history before its rewrite;
/// Podokes has none, so its metainfo stays empty until the first release.
fn problems(texts: &[String; 4]) -> Vec<Problem> {
    let unreleased = manifest_version(&texts[0]) == UNRELEASED;
    let early = newest_release(&texts[3])
        .filter(|_| unreleased)
        .map(|release| {
            let message = format!("has a <release> for {release} before the first release");
            Problem::at(FILES[3], message)
        });
    let source = |index: usize| Source {
        file: FILES[index],
        content: &texts[index],
    };
    VersionFiles {
        package: "podokes",
        manifest: source(0),
        lock: source(1),
        meson: source(2),
        metainfo: source(3),
    }
    .problems()
    .into_iter()
    .chain(early)
    .collect()
}

/// The version of the root package in `manifest`, the text of `Cargo.toml`.
fn manifest_version(manifest: &str) -> &str {
    manifest
        .split_once("\nversion = \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(version, _)| version)
        .expect("the root package has a version")
}

/// The real files at `version`, with the `<release>` entries `releases`, newest first.
fn at_version(version: &str, releases: &[&str]) -> [String; 4] {
    let mut texts = FILES.map(|file| repo().read(file));
    let current = manifest_version(&texts[0]).to_owned();
    for (index, before) in [
        (0, "\nversion = \""),
        (1, "name = \"podokes\"\nversion = \""),
        (2, "version: '"),
    ] {
        let line = format!("{before}{current}");
        assert!(
            texts[index].contains(&line),
            "{} lacks {line:?}",
            FILES[index]
        );
        texts[index] = texts[index].replacen(&line, &format!("{before}{version}"), 1);
    }
    let (head, rest) = texts[3]
        .split_once("  <releases>\n")
        .expect("the line release-bump writes below");
    let (_, tail) = rest.split_once("  </releases>").expect("its end");
    let entries: Vec<String> = releases
        .iter()
        .map(|release| format!("    <release version=\"{release}\" date=\"2026-12-21\"/>\n"))
        .collect();
    let entries = entries.concat();
    texts[3] = format!("{head}  <releases>\n{entries}  </releases>{tail}");
    texts
}

#[test]
fn the_version_has_one_source() {
    let problems = problems(&FILES.map(|file| repo().read(file)));
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control before the first release: the metainfo names a release nobody made, or another
/// file has moved on.
#[test]
fn an_unreleased_version_has_no_release() {
    let texts = at_version(UNRELEASED, &[]);
    assert_eq!(newest_release(&texts[3]), None);
    assert_eq!(problems(&texts), []);
    assert_eq!(problems(&at_version(UNRELEASED, &["0.9.0"])).len(), 1);
    each_file_is_compared(&texts, UNRELEASED, 3);
}

/// The negative control after it: no release, an older one on top, or a file of another version.
#[test]
fn a_released_version_has_its_release() {
    let texts = at_version("0.9.0", &["0.9.0", "0.8.0"]);
    assert_eq!(problems(&texts), []);
    for releases in [&[][..], &["0.8.0"], &["0.8.0", "0.9.0"]] {
        let problems = problems(&at_version("0.9.0", releases));
        assert_eq!(problems.len(), 1, "{releases:?}: {}", report(&problems));
    }
    each_file_is_compared(&texts, "0.9.0", 4);
}

/// Each of the first `count` files of `texts`, given another version, disagrees with the others.
fn each_file_is_compared(texts: &[String; 4], version: &str, count: usize) {
    let lines = [
        format!("version = \"{version}\"\ndescription"),
        format!("name = \"podokes\"\nversion = \"{version}\""),
        format!("version: '{version}'"),
        format!("<release version=\"{version}\""),
    ];
    for (index, line) in lines.iter().enumerate().take(count) {
        let mut altered = texts.clone();
        altered[index] = edited(&texts[index], line, &line.replace(version, "9.9.9"));
        assert!(!problems(&altered).is_empty(), "{}", FILES[index]);
    }
}
