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

// From meta/tests/diagnostics.rs of Cautes at 474500f, adapted.

//! The log in memory keeps the events of one `tracing` target, which only the `diagnostic!` macro of `src/log.rs` may
//! write (docs/architecture.md, "Errors and logging"): that its fields hold no free text is checked when they compile, but
//! not for an event that is written by hand. So no other source has the name of the target, and no module of the
//! application has a path that would be it, since `tracing` names an event without a target after its module.

use meta::repo;

/// The target, written so that this file does not have it.
const TARGET: &str = concat!("podokes::", "diagnostic");
/// The one file that may name it.
const OWNER: &str = "src/log.rs";
/// The modules whose path would be the target.
const MODULES: [&str; 2] = ["src/diagnostic.rs", "src/diagnostic/mod.rs"];

fn offenders(sources: &[(String, String)]) -> Vec<&str> {
    let names_it = |path: &str, text: &str| path != OWNER && text.contains(TARGET);
    let offenders = sources
        .iter()
        .filter(|(path, text)| MODULES.contains(&path.as_str()) || names_it(path, text));
    offenders.map(|(path, _)| path.as_str()).collect()
}

fn sources() -> Vec<(String, String)> {
    let repo = repo();
    let folders = ["src", "bench", "machine", "meta"];
    let files = folders
        .iter()
        .flat_map(|folder| repo.files_under(folder, &[".rs"]));
    repo.read_all(&files.collect::<Vec<_>>())
}

#[test]
fn only_the_macro_writes_the_diagnostic_target() {
    let sources = sources();
    let owner = sources.iter().find(|(path, _)| path == OWNER);
    assert!(
        owner.is_some_and(|(_, text)| text.contains(TARGET)),
        "{OWNER} does not name {TARGET}, so this test checks nothing"
    );
    assert_eq!(offenders(&sources), [] as [&str; 0]);
}

/// The negative control: the text of the log is refused anywhere else, and so is the module.
#[test]
fn the_target_elsewhere_is_found() {
    let planted = [
        (
            "src/cli/run.rs".to_owned(),
            format!("debug!(target: \"{TARGET}\", path)"),
        ),
        ("src/diagnostic.rs".to_owned(), "//! Nothing.\n".to_owned()),
    ];
    assert_eq!(offenders(&planted), ["src/cli/run.rs", "src/diagnostic.rs"]);
}
