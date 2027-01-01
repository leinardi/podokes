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

//! The main thread of the application reads no file and starts no process (docs/architecture.md,
//! "Processes and threads"). The machine is read through a `Root`, so only the modules that run on a thread
//! of their own, or before there is a window, may make one, or name `std::fs` or `std::process`. Every
//! other source of `src/` is part of the window until it is listed here.

use meta::repo;
use repo_meta::pattern;

/// The sources that do not run on the main thread of the window, each with why.
const ELSEWHERE: [(&str, &str); 18] = [
    ("src/cli/", "the command line, which has no window"),
    (
        "src/conditions.rs",
        "the thread that watches what may disturb a test",
    ),
    ("src/demo.rs", "before there is a window"),
    (
        "src/demo/hardware.rs",
        "a computer in memory, of which nothing is a file",
    ),
    (
        "src/demo/seed.rs",
        "called through gio::spawn_blocking only",
    ),
    (
        "src/demo/stage/check.rs",
        "the check of the demo, which is part of the tests only",
    ),
    (
        "src/demo/stage/check/",
        "the check of the demo, which is part of the tests only",
    ),
    (
        "src/harness.rs",
        "a command of development builds, without a window",
    ),
    ("src/history.rs", "called through gio::spawn_blocking only"),
    (
        "src/history_worker.rs",
        "the thread that changes the history and saves files",
    ),
    ("src/main.rs", "before there is a window"),
    ("src/report.rs", "called through gio::spawn_blocking only"),
    ("src/report/", "called through gio::spawn_blocking only"),
    (
        "src/share/model.rs",
        "called through gio::spawn_blocking only",
    ),
    (
        "src/window/check.rs",
        "a check of the window, which is part of the tests only",
    ),
    (
        "src/window/check/",
        "a check of the window, which is part of the tests only",
    ),
    ("src/run_worker.rs", "the thread that runs a test"),
    ("src/places_worker.rs", "the thread that reads the machine"),
];

/// What reads the machine or a file, or starts a process.
const READS: &str = r#"\bRoot::|\bSnapshot::read|\b(places|drives|counters|power|load)::read|std::(fs|process)\b|\bfs::|\bFile::open|\bCommand::new|std::\{[^}]*\b(fs|process)\b|record::(load_from|prune)|\bRuns::new|\bMarks::read|\bChanges::(begin|clear|has_leftovers)|\b(HistoryLock|ActiveRun)::acquire|"/(sys|proc)\b"#;

/// The part of a source before its tests, without its comments.
fn code(content: &str) -> String {
    let code = content
        .split_once("#[cfg(test)]\nmod tests")
        .map_or(content, |(code, _)| code);
    code.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The sources that read something and are not listed, and the listed ones that do not exist.
fn problems(sources: &[(String, String)]) -> Vec<String> {
    let reads = pattern(READS);
    let unlisted = sources
        .iter()
        .filter(|(path, _)| {
            !path.ends_with("/tests.rs")
                && !path.contains("/tests/")
                && !["src/test_machine.rs", "src/test_records.rs"].contains(&path.as_str())
                && ELSEWHERE
                    .iter()
                    .all(|(listed, _)| !path.starts_with(listed))
        })
        .filter_map(|(path, content)| {
            let code = code(content);
            let found = reads.find(&code)?;
            Some(format!(
                "{path} has {:?} and may run on the main thread",
                found.as_str()
            ))
        });
    let unused = ELSEWHERE
        .iter()
        .filter(|(listed, _)| !sources.iter().any(|(path, _)| path.starts_with(listed)))
        .map(|(listed, _)| format!("{listed} is listed and does not exist"));
    unlisted.chain(unused).collect()
}

fn sources() -> Vec<(String, String)> {
    let repo = repo();
    repo.read_all(&repo.files_under("src", &[".rs"]))
}

#[test]
fn the_window_reads_no_file_and_starts_no_process() {
    let problems = problems(&sources());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The negative control: each kind of read, planted in the window.
#[test]
fn a_read_in_the_window_is_found() {
    for planted in [
        "let root = Root::live(\"/\");",
        "let snapshot = Snapshot::read(&root, \"/data\");",
        "let places = places::read(root, \"/data\");",
        "use std::fs;",
        "use std::{fs, io};",
        "let text = std::fs::read_to_string(path);",
        "let child = std::process::Command::new(\"lsblk\");",
        "let runs = Runs::new(&paths.data).list();",
        "let marks = Marks::read(&paths.data);",
        "let changes = Changes::begin(&paths.data);",
        "Changes::clear(&paths.data);",
        "let lock = HistoryLock::acquire(&paths.data);",
        "let loaded = record::load_from(&directory);",
        "let path = \"/sys/block\";",
    ] {
        let mut sources = sources();
        let window = sources
            .iter_mut()
            .find(|(path, _)| path == "src/window.rs")
            .unwrap_or_else(|| panic!("src/window.rs is gone"));
        window.1.insert_str(0, &format!("{planted}\n"));
        assert_eq!(problems(&sources).len(), 1, "{planted}");
    }
    // A comment reads nothing.
    let mut sources = sources();
    sources[0]
        .1
        .insert_str(0, "// Root::live and std::fs are for the worker.\n");
    assert_eq!(problems(&sources), [""; 0]);
}
