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

// From meta/tests/screenshots.rs of Cautes at a22ba0e, adapted.

//! The screenshots of the store listing (docs/internal/release.md, "Screenshots"): every image the metainfo
//! names is a PNG in `data/screenshots/` that git has, that folder has no other, and every address is that
//! of the trunk, which the release rewrites for a dry run of another branch. The site and the README show
//! the same pictures in the dark style, from `data/screenshots-dark/`.

use std::fs;

use meta::{edited, repo};
use repo_meta::{flatpak::screenshot_problems, report, scratch::ScratchRepo};

const METAINFO: &str = "data/com.leinardi.Podokes.metainfo.xml.in.in";
const SCREENSHOTS: &str = "data/screenshots";
const DARK: &str = "data/screenshots-dark";
const TRUNK: &str = "https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/";

#[test]
fn every_screenshot_of_the_listing_is_in_the_repository() {
    let problems = screenshot_problems(&repo(), METAINFO, SCREENSHOTS);
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control: the real metainfo in a repository without its screenshots, and with one too many.
#[test]
fn a_screenshot_missing_or_too_many_is_refused() {
    let scratch = ScratchRepo::new();
    let metainfo = repo().read(METAINFO);
    scratch.write(METAINFO, &metainfo);
    let problems = screenshot_problems(&scratch.repo(), METAINFO, SCREENSHOTS);
    let images = metainfo.matches("<image>").count();
    assert_eq!(problems.len(), images, "{}", report(&problems));

    assert_eq!(in_this_repository(&metainfo), "");
    let first = "quick-test.png";
    let without = metainfo.replace(first, "history.png");
    assert_ne!(without, metainfo, "{first} is gone");
    let problems = in_this_repository(&without);
    assert!(problems.contains(first), "{problems}");
}

/// What is wrong with `metainfo` beside the screenshots of this repository.
fn in_this_repository(metainfo: &str) -> String {
    let scratch = ScratchRepo::new();
    scratch.write(METAINFO, metainfo);
    for path in repo().tracked(&[SCREENSHOTS]) {
        let copy = scratch.path().join(&path);
        let folder = copy.parent().expect("a folder");
        fs::create_dir_all(folder).expect("the folder");
        fs::copy(repo().path(&path), &copy).expect("a copy");
    }
    scratch.git(&["add", "."]);
    report(&screenshot_problems(&scratch.repo(), METAINFO, SCREENSHOTS))
}

/// The names of the files that git has in `folder`.
fn names(folder: &str) -> Vec<String> {
    let mut names: Vec<String> = repo()
        .tracked(&[folder])
        .iter()
        .filter_map(|path| path.rsplit('/').next().map(str::to_owned))
        .collect();
    names.sort();
    names
}

#[test]
fn every_screenshot_is_there_in_the_dark_style_too() {
    let light = names(SCREENSHOTS);
    assert!(!light.is_empty(), "there is no screenshot");
    assert_eq!(names(DARK), light);
}

/// The images of `metainfo` that are not on the trunk.
fn elsewhere(metainfo: &str) -> usize {
    metainfo
        .split("<image>")
        .skip(1)
        .filter(|image| !image.starts_with(TRUNK))
        .count()
}

#[test]
fn the_screenshots_are_those_of_the_trunk() {
    let metainfo = repo().read(METAINFO);
    assert!(metainfo.contains("<image>"), "there is no screenshot");
    assert_eq!(elsewhere(&metainfo), 0);
    let tagged = edited(&metainfo, "/main/data/", "/v1.0.0/data/");
    assert_eq!(elsewhere(&tagged), 1);
}
