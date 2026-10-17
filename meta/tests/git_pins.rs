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

//! The pin of rust-common in meta/Cargo.toml: a release tag `vX.Y.Z` with `version = "X.Y"`, so that a
//! bump of the tag alone is refused here with its reason rather than by cargo without one.

use meta::{edited, repo};
use repo_meta::git_pins::{RUST_COMMON_URL, git_pins};
use repo_meta::{Problem, report};

const MANIFEST: &str = "meta/Cargo.toml";

fn problems(manifest: &str) -> Vec<Problem> {
    git_pins(&[(MANIFEST, manifest)], RUST_COMMON_URL)
}

#[test]
fn rust_common_is_pinned_to_a_release_tag() {
    let problems = problems(&repo().read(MANIFEST));
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control, on the real manifest: a tag moved alone, a branch, a commit, and no
/// dependency on rust-common at all.
#[test]
fn another_pin_is_refused() {
    let manifest = repo().read(MANIFEST);
    for (from, to) in [
        ("tag = \"v", "tag = \"v9"),
        ("tag = \"v", "branch = \"v"),
        ("tag = \"v", "rev = \"v"),
        ("leinardi/rust-common", "leinardi/other"),
    ] {
        let problems = problems(&edited(&manifest, from, to));
        assert_eq!(
            problems.len(),
            1,
            "{from:?} -> {to:?}: {}",
            report(&problems)
        );
    }
}
