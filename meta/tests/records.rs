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

//! `spikes/` and `art/prototype/` are records of the research and of the interface design: no tool
//! rewrites them or judges them, but the checks of pre-commit-hooks that change nothing. Each tool has
//! an exclusion of its own (some list the files themselves, whatever pre-commit passes), so this test
//! holds them all to the same two directories, and to no more than those.

use meta::{edited, parse, repo};
use repo_meta::yaml::Value;
use repo_meta::{Problem, pattern, report};

/// The records, as directories.
const RECORDS: [&str; 2] = ["spikes/", "art/prototype/"];

/// Paths no exclusion of a record may cover.
const OURS: [&str; 5] = [
    "docs/architecture.md",
    "src/main.rs",
    "scripts/hooks/rustfmt-on-edit.sh",
    "data/art/prototype/x.md",
    "docs/internal/research/spikes/01-fio-flatpak.md",
];

const PRE_COMMIT: &str = ".pre-commit-config.yaml";
const LICENSES: &str = ".license-headers.conf";
const MARKDOWNLINT: &str = ".markdownlint-cli2.yaml";
const YAMLLINT: &str = ".yamllint.yaml";

/// The repository of the hooks that read the records, except [`FIXERS`].
const FILE_CHECKS: &str = "https://github.com/pre-commit/pre-commit-hooks";
/// Its hooks that rewrite files.
const FIXERS: [&str; 2] = ["end-of-file-fixer", "trailing-whitespace"];
/// The hooks that list the files themselves: their own configuration excludes the records.
const WHOLE_TREE: [&str; 2] = ["lychee", "check-license-headers"];

fn strings(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// What is wrong with `exclude`, the regular expression of `what`, on paths starting with `prefix`.
fn pattern_problems(what: &str, exclude: Option<&str>, prefix: &str) -> Vec<Problem> {
    let Some(exclude) = exclude else {
        return vec![Problem::at(PRE_COMMIT, format!("{what} excludes nothing"))];
    };
    let exclude = pattern(exclude);
    let missed = RECORDS
        .iter()
        .map(|record| format!("{prefix}{record}x/file.md"))
        .filter(|path| !exclude.is_match(path))
        .map(|path| Problem::at(PRE_COMMIT, format!("{what} does not exclude {path}")));
    let hidden = OURS
        .iter()
        .map(|path| format!("{prefix}{path}"))
        .filter(|path| exclude.is_match(path))
        .map(|path| Problem::at(PRE_COMMIT, format!("{what} excludes {path}")));
    missed.chain(hidden).collect()
}

/// What is wrong with the hooks of a pre-commit configuration.
fn hook_problems(content: &str) -> Vec<Problem> {
    let config = parse(PRE_COMMIT, content);
    let mut problems = Vec::new();
    let mut judged = 0_usize;
    for source in config["repos"].as_array().into_iter().flatten() {
        for hook in source["hooks"].as_array().into_iter().flatten() {
            let id = hook["id"].as_str().unwrap_or_default();
            let reads_records = source["repo"] == FILE_CHECKS && !FIXERS.contains(&id);
            // A hook on the commit message is given no file of the repository.
            if reads_records || strings(&hook["stages"]) == ["commit-msg"] {
                continue;
            }
            judged += 1;
            if id == "lychee" {
                let args = strings(&hook["args"]);
                let exclude = args
                    .iter()
                    .position(|arg| *arg == "--exclude-path")
                    .and_then(|index| args.get(index + 1));
                // lychee walks from ".", so its paths start with "./".
                problems.extend(pattern_problems(id, exclude.copied(), "./"));
            } else if !WHOLE_TREE.contains(&id) {
                let name = hook["alias"].as_str().unwrap_or(id);
                problems.extend(pattern_problems(name, hook["exclude"].as_str(), ""));
            }
        }
    }
    if judged == 0 {
        problems.push(Problem::at(PRE_COMMIT, "has no hook to judge"));
    }
    problems
}

/// What is wrong with `found`, the exclusions `file` writes, which must be `wanted`.
fn list_problems(file: &str, found: &[&str], wanted: &[String]) -> Vec<Problem> {
    if found == wanted {
        return Vec::new();
    }
    vec![Problem::at(
        file,
        format!("excludes {found:?}, want {wanted:?}"),
    )]
}

fn license_problems(content: &str) -> Vec<Problem> {
    let found: Vec<&str> = content
        .lines()
        .filter_map(|line| line.trim().strip_prefix("exempt "))
        .collect();
    list_problems(LICENSES, &found, &RECORDS.map(str::to_owned))
}

fn markdownlint_problems(content: &str) -> Vec<Problem> {
    let config = parse(MARKDOWNLINT, content);
    let wanted = RECORDS.map(|record| format!("{record}**"));
    list_problems(MARKDOWNLINT, &strings(&config["ignores"]), &wanted)
}

fn yamllint_problems(content: &str) -> Vec<Problem> {
    let config = parse(YAMLLINT, content);
    let wanted = RECORDS.map(str::to_owned);
    list_problems(YAMLLINT, &strings(&config["ignore"]), &wanted)
}

/// A tool's configuration and its check.
type Tool = (&'static str, fn(&str) -> Vec<Problem>);

const TOOLS: [Tool; 4] = [
    (PRE_COMMIT, hook_problems),
    (LICENSES, license_problems),
    (MARKDOWNLINT, markdownlint_problems),
    (YAMLLINT, yamllint_problems),
];

#[test]
fn every_tool_leaves_the_records_alone() {
    for record in RECORDS {
        assert!(repo().path(record).is_dir(), "{record} is gone");
    }
    let problems: Vec<Problem> = TOOLS
        .iter()
        .flat_map(|(file, check)| check(&repo().read(file)))
        .collect();
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control, on the real configurations: an exclusion missing, narrowed or widened, in
/// each tool.
#[test]
fn a_weaker_exclusion_is_refused() {
    for (file, from, to) in [
        (PRE_COMMIT, "        exclude: *records\n", ""),
        (
            PRE_COMMIT,
            "&records ^(spikes|art/prototype)/",
            "&records ^spikes/",
        ),
        (
            PRE_COMMIT,
            "&records ^(spikes|art/prototype)/",
            "&records (spikes|art/prototype)/",
        ),
        (
            PRE_COMMIT,
            "(^|/)testdata/|^(spikes|art/prototype)/",
            "(^|/)testdata/",
        ),
        (PRE_COMMIT, "\"--exclude-path\",", ""),
        (PRE_COMMIT, "?(spikes|art/prototype)/", "?(spikes)/"),
        (LICENSES, "exempt spikes/\n", ""),
        (
            LICENSES,
            "exempt spikes/\n",
            "exempt spikes/\nexempt docs/\n",
        ),
        (MARKDOWNLINT, "  - \"art/prototype/**\"\n", ""),
        (YAMLLINT, "  - spikes/\n", ""),
    ] {
        let check = TOOLS
            .iter()
            .find(|(name, _)| *name == file)
            .map(|(_, check)| check)
            .expect("a tool");
        let problems = check(&edited(&repo().read(file), from, to));
        assert!(!problems.is_empty(), "{file}: {from:?} -> {to:?}");
    }
}
