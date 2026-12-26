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

//! `scripts/scan-private.sh` finds a private value wherever a push would publish it, in every form it
//! has there, and never prints it. Every value here is made up. Those of the fixed patterns are put together
//! at run time, so that the scan of this repository does not find them in this file.

use std::fs;
use std::path::{Path, PathBuf};

use meta::repo;
use repo_meta::scratch::ScratchRepo;

/// The list: line by line a kind, a value, and what is planted for it.
const VALUES: [(&str, &str, &str); 9] = [
    // As it is.
    ("serial", "QX-7719-KLMA", "QX-7719-KLMA"),
    // In the other case.
    ("serial", "ZT55-0413-RW", "zt55-0413-rw"),
    // Without its separators.
    ("serial", "HM.2280.77Q1", "HM228077Q1"),
    // With the bytes of each pair swapped.
    ("serial", "5VQK93NB", "V5KQ39BN"),
    ("wwn", "0x5000c500a1b2c3d4", "5000C500A1B2C3D4"),
    (
        "uuid",
        "3b9d51c0-77aa-4f7e-9b1c-0d2e4f60718a",
        "3b9d51c077aa4f7e9b1c0d2e4f60718a",
    ),
    ("mac", "02:11:22:aa:bb:cc", "02-11-22-AA-BB-CC"),
    (
        "machine-id",
        "9f8e7d6c5b4a39281706f5e4d3c2b1a0",
        "9f8e7d6c5b4a39281706f5e4d3c2b1a0",
    ),
    ("name", "zebedee", "Zebedee"),
];

/// How a text gets into a repository.
type Plant = fn(&ScratchRepo, &str);

/// A repository with the script, one harmless commit, and the rules of `conf`.
fn scratch(conf: &str) -> ScratchRepo {
    let scratch = ScratchRepo::new();
    scratch.write("scripts/keep", "");
    fs::copy(repo().path("scripts/scan-private.sh"), script(&scratch)).expect("copy the script");
    scratch.write(".scan-private.conf", conf);
    scratch.write("README", "nothing to see\n");
    commit(&scratch, "add a file");
    scratch
}

fn script(scratch: &ScratchRepo) -> PathBuf {
    scratch.path().join("scripts/scan-private.sh")
}

fn commit(scratch: &ScratchRepo, message: &str) {
    scratch.git(&["add", "README", "scripts/keep", "."]);
    // git gives the author of a commit to its hooks, which run this test; it would win over the configuration.
    let author = "--author=Scratch Repository <scratch@example.invalid>";
    scratch.git(&["commit", "-q", "--allow-empty", author, "-m", message]);
}

/// A list with `text`, outside every repository.
fn list(name: &str, text: &str) -> String {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("scan-private-{name}.list"));
    fs::write(&path, text).expect("write the list");
    path.to_str().expect("a path in UTF-8").to_owned()
}

fn every_value(name: &str) -> String {
    let lines = VALUES.map(|(kind, value, _)| format!("{kind}\t{value}\n"));
    list(name, &lines.concat())
}

fn scan(scratch: &ScratchRepo, list: &str) -> (bool, String) {
    let (passed, printed) = scratch.run(&script(scratch), &[list]);
    for (_, value, planted) in VALUES {
        for form in [value, planted] {
            assert!(
                !printed.to_lowercase().contains(&form.to_lowercase()),
                "a value is printed: {printed}"
            );
        }
    }
    (passed, printed)
}

#[test]
fn a_value_is_found_wherever_a_push_publishes_it() {
    let list = every_value("places");
    let planted = VALUES.map(|(_, _, planted)| planted).join("_");
    let text = planted.as_str();
    let places: [(&str, Plant); 10] = [
        ("blob", |scratch, text| {
            scratch.write("notes", text);
            commit(scratch, "add notes");
        }),
        ("blob", |scratch, text| {
            scratch.write("notes", text);
            commit(scratch, "add notes");
            scratch.git(&["rm", "-q", "notes"]);
            commit(scratch, "remove them");
        }),
        ("the path of", |scratch, text| {
            scratch.write(&format!("{text}/file"), "");
            commit(scratch, "add a folder");
        }),
        ("commit", |scratch, text| commit(scratch, text)),
        ("commit", |scratch, text| {
            scratch.git(&["config", "user.name", text]);
            commit(scratch, "as someone else");
        }),
        ("tag", |scratch, text| {
            scratch.git(&["tag", "-a", "v1", "-m", text]);
        }),
        // A tag of a blob, which is in no commit.
        ("blob", |scratch, text| {
            scratch.write("loose", text);
            scratch.git(&["add", "loose"]);
            scratch.git(&["tag", "loose", ":loose"]);
            scratch.git(&["rm", "-q", "--cached", "loose"]);
        }),
        // A tag of a tree, which is in no commit.
        ("the path of", |scratch, text| {
            scratch.write(&format!("{text}/file"), "");
            scratch.git(&["add", "-A"]);
            scratch.git(&["stash", "-q"]);
            scratch.git(&["tag", "tree", "stash^{tree}"]);
            scratch.git(&["stash", "drop", "-q"]);
        }),
        ("blob", |scratch, text| {
            scratch.git(&["checkout", "-q", "-b", "side"]);
            scratch.write("notes", text);
            commit(scratch, "add notes");
            scratch.git(&["checkout", "-q", "main"]);
        }),
        ("the name of the ref", |scratch, text| {
            scratch.git(&["branch", text]);
        }),
    ];
    for (number, (place, plant)) in places.into_iter().enumerate() {
        let scratch = scratch("");
        let (passed, printed) = scan(&scratch, &list);
        assert!(passed && printed.contains("Found nothing"), "{printed}");
        plant(&scratch, text);
        let (passed, printed) = scan(&scratch, &list);
        assert!(!passed, "place {number}: {printed}");
        for (line, (kind, _, _)) in (1..).zip(VALUES) {
            let found = format!("FOUND {kind} (line {line} of the list) in {place}");
            assert!(
                printed.contains(&found),
                "place {number}, {found}: {printed}"
            );
        }
    }
}

#[test]
fn a_serial_of_odd_length_is_found_as_ata_pads_it() {
    let others = VALUES.map(|(kind, value, _)| format!("{kind} {value}\n"))[4..].concat();
    let text = format!("serial J4G77T1\n{others}");
    let list = list("odd", &text);
    for planted in ["J G4771T", "4J7GT7 1"] {
        let scratch = scratch("");
        scratch.write("identify", planted);
        commit(&scratch, "add what the drive says");
        let (passed, printed) = scan(&scratch, &list);
        assert!(
            !passed && printed.contains("FOUND serial (line 1"),
            "{printed}"
        );
    }
}

#[test]
fn a_comment_is_no_part_of_a_value() {
    let lines = VALUES.map(|(kind, value, _)| format!("{kind}  {value}  # of a laptop\n"));
    let list = list("comment", &format!("# made up\n\n{}", lines.concat()));
    let scratch = scratch("");
    scratch.write("notes", VALUES[0].1);
    commit(&scratch, "add notes");
    let (passed, printed) = scan(&scratch, &list);
    assert!(
        !passed && printed.contains("FOUND serial (line 3"),
        "{printed}"
    );
}

#[test]
fn a_name_is_a_whole_word() {
    let scratch = scratch("");
    scratch.write("notes", "zebedeeish");
    commit(&scratch, "add notes");
    let (passed, printed) = scan(&scratch, &every_value("word"));
    assert!(passed, "{printed}");
}

#[test]
fn the_fixed_patterns_need_no_list() {
    let list = every_value("patterns");
    for (kind, text) in [
        ("e-mail", ["eve", "@mail.example-company.com"].concat()),
        ("private-address", ["192.168", ".7.20"].concat()),
        ("private-address", ["10.11", ".12.13"].concat()),
        ("private-address", ["172.20", ".0.1"].concat()),
        ("home", ["/home", "/eve/notes"].concat()),
        (
            "secret",
            ["-----BEGIN OPENSSH ", "PRIVATE KEY-----"].concat(),
        ),
        (
            "secret",
            ["-----BEGIN PGP ", "PRIVATE KEY BLOCK-----"].concat(),
        ),
        ("secret", ["ghp", "_", &"a1".repeat(18)].concat()),
    ] {
        let scratch = scratch("");
        scratch.write("notes", &format!("see {text}."));
        commit(&scratch, "add notes");
        let (passed, printed) = scan(&scratch, &list);
        assert!(
            !passed
                && printed.contains(&format!("FOUND {kind} in blob"))
                && !printed.contains(&text),
            "{kind}: {printed}"
        );
    }
    let scratch = scratch("");
    scratch.write(
        "notes",
        "ann@example.com, 172.15.0.1, 8.8.8.8, 1.10.0.0.1 and icon@2x.png2",
    );
    commit(&scratch, "add notes");
    let (passed, printed) = scan(&scratch, &list);
    assert!(passed, "{printed}");
}

#[test]
fn what_is_accepted_at_one_place_is_found_at_another() {
    let list = every_value("accepted");
    let conf = "accept name zebedee docs/* -- made up\n";
    let scratch = scratch(conf);
    scratch.write("docs/one", "zebedee");
    commit(&scratch, "add a document");
    let (passed, printed) = scan(&scratch, &list);
    assert!(passed && printed.contains("Accepted: 2"), "{printed}");
    // The same blob, so one object with an accepted path and another.
    scratch.write("src/one", "zebedee");
    commit(&scratch, "add a source");
    let (passed, printed) = scan(&scratch, &list);
    assert!(!passed && printed.contains("FOUND name"), "{printed}");
    // Another kind of value at the accepted place.
    let other = self::scratch(conf);
    other.write("docs/one", VALUES[0].1);
    commit(&other, "add a document");
    let (passed, printed) = scan(&other, &list);
    assert!(!passed && printed.contains("FOUND serial"), "{printed}");
}

#[test]
fn a_rule_has_a_reason_and_a_use() {
    let list = every_value("rules");
    let unused = scratch("known home /home/user -- made up\n");
    let (_, printed) = scan(&unused, &list);
    assert!(printed.contains("nothing needed, on line 1"), "{printed}");
    for conf in [
        "known home /home/user\n",
        "known home /home/user -- \n",
        "known serial 1234567 -- a value of the list needs a place\n",
        "accept name someone -- no place\n",
    ] {
        let (passed, printed) = scan(&scratch(conf), &list);
        assert!(
            !passed && printed.contains(".scan-private.conf:1:"),
            "{printed}"
        );
    }
}

#[test]
fn a_scan_that_cannot_be_complete_fails() {
    let scratch = scratch("");
    for (name, text, reason) in [
        (
            "empty",
            String::new(),
            "no value of the kind serial, wwn, uuid",
        ),
        (
            "short",
            VALUES.map(|(kind, value, _)| format!("{kind} {value}\n"))[..8].concat(),
            "no value of the kind name",
        ),
        (
            "unknown",
            "colour 1234567\n".to_owned(),
            "line 1 of the list has no kind",
        ),
        (
            "chance",
            "serial 12345\n".to_owned(),
            "line 1 of the list has a value too short",
        ),
    ] {
        let (passed, printed) = scan(&scratch, &list(name, &text));
        assert!(!passed && printed.contains(reason), "{name}: {printed}");
    }
    let values = fs::read_to_string(every_value("inside")).expect("read the list");
    scratch.write("private.list", &values);
    let (passed, printed) = scan(&scratch, "private.list");
    assert!(
        !passed && printed.contains("inside a repository"),
        "{printed}"
    );

    commit(
        &self::scratch(""),
        "a second commit is needed for a shallow clone",
    );
    commit(&scratch, "one more");
    let shallow = scratch.path().join("shallow");
    let shallow = shallow.to_str().expect("a path in UTF-8");
    let from = format!("file://{}", scratch.path().display());
    scratch.git(&["clone", "-q", "--depth", "1", &from, shallow]);
    let (passed, printed) = scratch.run(&script(&scratch), &[&every_value("shallow"), shallow]);
    assert!(!passed && printed.contains("shallow clone"), "{printed}");
}
