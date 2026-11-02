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

//! The `cargo-test` of the Meson build tests every member of the application's workspace, so that a
//! new crate cannot fall out of `meson test`, which is what the Flatpak build runs.

use std::collections::BTreeSet;

use meta::{edited, repo};
use repo_meta::meson::meson_packages;
use repo_meta::workspace::packages;

const BUILD: &str = "src/meson.build";

fn members() -> BTreeSet<String> {
    packages(&repo()).unwrap_or_else(|problem| panic!("{problem}"))
}

#[test]
fn meson_tests_every_member() {
    let members = members();
    assert!(members.contains("machine"), "{members:?}");
    assert_eq!(meson_packages(&repo().read(BUILD)), members);
}

/// The negative control, on the real file: a member dropped, one replaced, and a run that a filter
/// narrows.
#[test]
fn a_narrower_run_is_refused() {
    let build = repo().read(BUILD);
    for (from, to) in [
        ("        '-p',\n        'machine',\n", ""),
        (
            "'bench',\n        '-p',\n        'machine'",
            "'other',\n        '-p',\n        'machine'",
        ),
        (
            "        'test',\n",
            "        'test',\n        'some_test',\n",
        ),
    ] {
        assert_ne!(
            meson_packages(&edited(&build, from, to)),
            members(),
            "{from:?} -> {to:?}"
        );
    }
}
