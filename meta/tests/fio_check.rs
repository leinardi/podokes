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

//! `scripts/fio-check.sh` passes over an engine only when the system refuses it, takes psync only when
//! emulation is named, and fails on everything else. A fake fio plays each case; the real one runs in
//! the Flatpak.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use meta::repo;

/// A fio that refuses the engines of `$REFUSED` with `$ERRNO`, fails its jobs with `$FAIL`, and
/// reports `$BYTES` for the direction it was asked for.
const FAKE: &str = r#"#!/usr/bin/env bash
[[ $1 == --version ]] && { echo "$BANNER"; exit; }
for arg in "$@"; do
	case $arg in
	--ioengine=*) engine=${arg#*=} ;;
	--rw=rand*) direction=${arg#--rw=rand} ;;
	esac
done
if [[ " $REFUSED " == *" $engine "* ]]; then
	echo "fio: pid=1, err=$ERRNO/file:engines/$engine.c:1, func=io_queue_init, error=refused"
	exit 1
fi
if [[ $FAIL == "$direction" ]]; then
	echo "fio: pid=1, err=5/file:io_u.c:1, func=io_u error, error=Input/output error"
	exit 1
fi
for section in read write; do
	bytes=0
	[[ $section == "$direction" ]] && bytes=$BYTES
	printf '"%s" : {\n  "io_bytes" : %s,\n  "io_kbytes" : 1,\n' "$section" "$bytes"
done
"#;

/// Whether the check passes, and what it printed, with `settings` over a fio where all works.
fn check(name: &str, settings: &[(&str, &str)]) -> (bool, String) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("fio-check-{name}"));
    fs::create_dir_all(&dir).expect("create the directory");
    let fio = dir.join("fio");
    fs::write(&fio, FAKE).expect("write the fake fio");
    fs::set_permissions(&fio, fs::Permissions::from_mode(0o755)).expect("make it executable");
    let output = Command::new(repo().path("scripts/fio-check.sh"))
        .args([&fio, &dir])
        .env_remove("PODOKES_FIO_CHECK_EMULATED")
        .envs([
            ("BANNER", "fio-3.43"),
            ("REFUSED", ""),
            ("ERRNO", "1"),
            ("FAIL", ""),
            ("BYTES", "16777216"),
        ])
        .envs(settings.iter().copied())
        .output()
        .expect("run the check");
    let printed = [output.stdout, output.stderr].concat();
    (
        output.status.success(),
        String::from_utf8_lossy(&printed).into_owned(),
    )
}

#[test]
fn an_engine_the_system_refuses_is_passed_over() {
    let both = ("REFUSED", "io_uring libaio");
    let emulated = ("PODOKES_FIO_CHECK_EMULATED", "1");
    for (name, settings, engine) in [
        ("plain", &[][..], "io_uring"),
        ("no-uring", &[("REFUSED", "io_uring")], "libaio"),
        (
            "enosys",
            &[("REFUSED", "io_uring"), ("ERRNO", "38")],
            "libaio",
        ),
        ("emulated", &[both, emulated], "psync"),
        ("emulated-uring", &[emulated], "io_uring"),
    ] {
        let (passed, printed) = check(name, settings);
        assert!(passed, "{name}: {printed}");
        assert!(
            printed.contains(&format!("directly with {engine}")),
            "{name}: {printed}"
        );
    }
}

#[test]
fn everything_else_fails() {
    let refused = ("REFUSED", "io_uring libaio");
    for (name, settings, reason) in [
        ("no-engine", &[refused][..], "no engine is available"),
        (
            "other-errno",
            &[("REFUSED", "io_uring"), ("ERRNO", "12")],
            "the write with io_uring failed",
        ),
        (
            "write-error",
            &[("FAIL", "write")],
            "the write with io_uring failed",
        ),
        (
            "read-error",
            &[("FAIL", "read")],
            "the read with io_uring failed",
        ),
        (
            "no-bytes",
            &[("BYTES", "0")],
            "the write with io_uring failed",
        ),
        ("old", &[("BANNER", "fio-3.9")], "older than 3.41"),
        (
            "no-version",
            &[("BANNER", "fio")],
            "cannot read the version",
        ),
    ] {
        let (passed, printed) = check(name, settings);
        assert!(!passed && printed.contains(reason), "{name}: {printed}");
    }
}
