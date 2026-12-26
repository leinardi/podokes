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

//! `scripts/smoke-test.sh` tests the application it was asked for: a bundle that holds the other one of
//! the Devel build and the stable application is refused before anything of it runs. Fakes stand in for
//! Flatpak and the compositor; the real ones run in `make smoke-test` and `make smoke-test-stable`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use meta::repo;

const STABLE: &str = "com.leinardi.Podokes";
const DEVEL: &str = "com.leinardi.Podokes.Devel";

/// The programs the script starts before it runs the application, and those it only looks for.
const FAKES: [(&str, &str); 5] = [
    (
        "flatpak",
        "case $1 in info | install) ;; list) echo \"$HOLDS\" ;; *) echo \"flatpak $*\" >&2; exit 1 ;; esac",
    ),
    // It ends at once, which is where a bundle that is not refused comes to.
    ("weston", "exit 1"),
    ("dbus-run-session", "shift 2; exec \"$@\""),
    ("gdbus", "exit 1"),
    ("python3", "exit 1"),
];

/// What the script says of a bundle that holds `application`, with `arguments` before the bundle.
fn smoke_test(name: &str, arguments: &[&str], application: &str) -> String {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("smoke-test-{name}"));
    fs::create_dir_all(&dir).expect("create the directory");
    for (program, script) in FAKES {
        let path = dir.join(program);
        fs::write(&path, format!("#!/usr/bin/env bash\n{script}\n")).expect("write a fake");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("make it executable");
    }
    let bundle = dir.join("bundle.flatpak");
    fs::write(&bundle, "").expect("write the bundle");
    let path = std::env::var("PATH").expect("a PATH");
    let output = Command::new(repo().path("scripts/smoke-test.sh"))
        .args(arguments)
        .arg(&bundle)
        .env("PATH", format!("{}:{path}", dir.display()))
        .env("HOLDS", application)
        .output()
        .expect("run the smoke test");
    assert!(!output.status.success(), "{name}: it passed with fakes");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_bundle_of_the_other_application_is_refused() {
    for (name, arguments, holds, want) in [
        (
            "devel",
            &[][..],
            STABLE,
            format!("holds {STABLE}, not {DEVEL}"),
        ),
        (
            "stable",
            &["--stable"],
            DEVEL,
            format!("holds {DEVEL}, not {STABLE}"),
        ),
        ("none", &["--stable"], "", format!("holds , not {STABLE}")),
    ] {
        let said = smoke_test(name, arguments, holds);
        assert!(
            said.contains(&want) && !said.contains("weston exited"),
            "{name}: {said}"
        );
    }
}

/// The control: the right one goes on to the compositor.
#[test]
fn a_bundle_of_the_application_goes_on() {
    for (name, arguments, holds) in [
        ("devel-right", &[][..], DEVEL),
        ("stable-right", &["--stable"], STABLE),
    ] {
        let said = smoke_test(name, arguments, holds);
        assert!(said.contains("weston exited"), "{name}: {said}");
    }
}
