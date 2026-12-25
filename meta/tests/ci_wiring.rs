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

//! How the workflows run: by hand only until M7 (docs/internal/roadmap.md), but for the review of pull
//! requests, which is skipped while the repository is private; every gate on every run,
//! the advisories in a job of their own, fio never on the engine meant for emulators, and only main
//! saves a cache. Every rule has its negative control.

use meta::{document, edited, parse, repo};
use repo_meta::ci::{AuditSplit, CiWiring, cache_problems, fetch_problems, python_problems};
use repo_meta::yaml::{Value, scalar_text};
use repo_meta::{Problem, report};

const CI: &str = ".github/workflows/ci.yaml";
const WARM_UP: &str = ".github/workflows/pre-commit-warmup.yaml";
const AI_REVIEW: &str = ".github/workflows/ai-review.yaml";

const ON_MAIN: &str = "${{ github.ref == 'refs/heads/main' }}";

/// The variable that lets `scripts/fio-check.sh` accept psync.
const EMULATED: &str = "PODOKES_FIO_CHECK_EMULATED";

const WIRING: CiWiring<'static> = CiWiring {
    file: CI,
    result_job: "ci-result",
    changes_job: "changes",
    annotate_only: &[],
    // No job may be skipped, the audit included.
    skips: &[],
};

const AUDIT: AuditSplit<'static> = AuditSplit {
    file: CI,
    offline_job: "deny",
    audit_job: "audit",
    audit_command: "make rust-deny",
};

/// The root manifest of each workspace, both of which cargo-deny checks.
const MANIFESTS: &[&str] = &["Cargo.toml", "meta/Cargo.toml"];

/// The events that start a workflow, in each way YAML can write them.
fn triggers_of(workflow: &Value) -> Vec<&str> {
    match workflow.get("on") {
        Some(Value::Object(triggers)) => triggers.keys().map(String::as_str).collect(),
        Some(Value::Array(triggers)) => triggers.iter().filter_map(Value::as_str).collect(),
        Some(trigger) => trigger.as_str().into_iter().collect(),
        None => Vec::new(),
    }
}

/// What is wrong with the review of pull requests, the one workflow that events start on main: other
/// events than its own, a job that does not wait for the public repository, or a step or another
/// workflow beside its two calls, since `pull_request_target` runs with the secrets.
fn review_problems(workflow: &Value) -> Vec<Problem> {
    const CONDITION: &str = "github.event.repository.private == false \
        && ((github.event_name == 'pull_request_target' \
        && (github.event.action != 'edited' || github.event.changes.base \
        || github.event.changes.title)) \
        || (github.event.issue.pull_request && startsWith(github.event.comment.body, '/review')))";
    const CALLS: [(&str, &str); 2] = [
        (
            "review",
            "leinardi/ai-code-review/.github/workflows/review.yaml@v1",
        ),
        (
            "resolve",
            "leinardi/ai-code-review/.github/workflows/resolve.yaml@v1",
        ),
    ];
    let mut problems = Vec::new();
    let mut triggers = triggers_of(workflow);
    triggers.sort_unstable();
    if triggers != ["issue_comment", "pull_request_target"] {
        problems.push(Problem::at(AI_REVIEW, format!("runs on {triggers:?}")));
    }
    let jobs = &workflow["jobs"];
    let mut calls: Vec<(&str, &str)> = jobs
        .as_object()
        .into_iter()
        .flatten()
        .map(|(name, job)| (name.as_str(), job["uses"].as_str().unwrap_or_default()))
        .collect();
    calls.sort_unstable_by_key(|(name, _)| *name != "review");
    if calls != CALLS {
        problems.push(Problem::at(AI_REVIEW, format!("calls {calls:?}")));
    }
    // The whole of it: `&&` binds tighter than `||`, so without the outer parentheses a comment would
    // start a review whatever the first part says.
    let condition = jobs["review"]["if"].as_str().unwrap_or_default();
    if !condition
        .split_whitespace()
        .eq(CONDITION.split_whitespace())
    {
        problems.push(Problem::at(
            AI_REVIEW,
            format!("review runs if {condition:?}, want {CONDITION:?}"),
        ));
    }
    if jobs["resolve"]["needs"].as_str() != Some("review") {
        problems.push(Problem::at(AI_REVIEW, "resolve does not wait for review"));
    }
    problems
}

/// A workflow that anything but a person starts.
fn trigger_problems(file: &str, workflow: &Value) -> Option<Problem> {
    let triggers = triggers_of(workflow);
    (triggers != ["workflow_dispatch"]).then(|| {
        Problem::at(
            file,
            format!("runs on {triggers:?}, not on workflow_dispatch alone"),
        )
    })
}

/// The files of CI, of the builds and of the smoke test that select the emulated fio check, where a real machine
/// would then pass on psync.
fn emulation_problems(files: &[(String, String)]) -> Vec<Problem> {
    files
        .iter()
        .filter(|(_, content)| {
            content
                .lines()
                .any(|line| line.contains(EMULATED) && !line.trim_start().starts_with('#'))
        })
        .map(|(file, _)| Problem::at(file, format!("sets {EMULATED}")))
        .collect()
}

/// The files [`emulation_problems`] reads, with their texts.
fn build_files() -> Vec<(String, String)> {
    let repo = repo();
    let mut files = repo.files_under(".github", &[".yaml", ".yml"]);
    files.extend(repo.files_under("build-aux", &[".json"]));
    files.extend(repo.files_under(".mk", &[".mk"]));
    files.extend(["Makefile", "meson.build", "scripts/smoke-test.sh"].map(str::to_owned));
    repo.read_all(&files)
}

/// A cache saved off main, which no other branch can restore: of the Rust builds, of the Flatpak builds
/// and of the SDK checks. GitHub keeps 10 GB of them.
fn saved_off_main(workflow: &Value) -> Vec<Problem> {
    let text = |value: Option<&Value>| value.map_or_default(scalar_text);
    let jobs = workflow.get("jobs").and_then(Value::as_object);
    let mut problems = Vec::new();
    let mut kinds = 0;
    for (name, job) in jobs.into_iter().flatten() {
        let steps = job.get("steps").and_then(Value::as_array);
        for step in steps.into_iter().flatten() {
            let uses = text(step.get("uses"));
            let input = |key: &str| text(step.get("with").and_then(|with| with.get(key)));
            let saves_on_main = match uses.split('@').next().unwrap_or_default() {
                "Swatinem/rust-cache" => input("save-if") == ON_MAIN,
                "flatpak/flatpak-github-actions/flatpak-builder" => input("save-cache") == ON_MAIN,
                "actions/cache/save" => {
                    text(step.get("if")).starts_with("github.ref == 'refs/heads/main' && ")
                }
                "actions/cache" => false,
                _ => continue,
            };
            kinds += 1;
            if !saves_on_main {
                problems.push(Problem::at(CI, format!("{name} saves a cache off main")));
            }
        }
    }
    if kinds == 0 {
        problems.push(Problem::at(
            CI,
            "saves no cache; the check would see nothing",
        ));
    }
    problems
}

fn ci_problems(ci: &Value) -> Vec<Problem> {
    let warm_up = document(WARM_UP);
    let workflows = [(CI, ci), (WARM_UP, &warm_up)];
    [
        WIRING.problems(ci),
        AUDIT.problems(ci),
        fetch_problems(CI, ci, AUDIT.offline_job, MANIFESTS),
        cache_problems(&workflows),
        python_problems(&workflows),
        saved_off_main(ci),
    ]
    .concat()
}

#[test]
fn every_gate_runs_every_time() {
    let problems = ci_problems(&document(CI));
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// One alteration of the real ci.yaml per rule, and what its problem must say. What else each shared
/// check refuses, repo-meta's own tests show.
const BREAKS: &[(&str, &str, &str)] = &[
    ("    if: always()\n", "", "ci-result"),
    (
        "          jobs: pre-commit-all meta deny audit",
        "          skips: audit:deps\n          jobs: pre-commit-all meta deny audit",
        "accepts the skips",
    ),
    (
        "  audit:\n",
        "  audit:\n    if: github.actor != 'x'\n",
        "audit has an if",
    ),
    ("      - audit\n", "", "audit"),
    (
        "run: cargo fetch --locked --manifest-path meta/Cargo.toml\n",
        "run: cargo fetch --locked\n",
        "cargo fetch --locked --manifest-path meta/Cargo.toml",
    ),
    (
        "run: make rust-deny-offline",
        "run: make rust-deny",
        "deny reads the advisories",
    ),
    (
        "run: make rust-deny\n",
        "run: make rust-deny-offline\n",
        "audit does not run make rust-deny",
    ),
    (
        "shared-key: ci-pre-commit",
        "shared-key: ci",
        "more than one writer",
    ),
    ("python-version: \"", "python-version: \"9", "Python"),
    (
        "          save-if: ${{ github.ref == 'refs/heads/main' }}\n",
        "",
        "saves a cache off main",
    ),
    (
        "save-cache: ${{ github.ref == 'refs/heads/main' }}",
        "save-cache: true",
        "flatpak saves a cache off main",
    ),
    (
        "if: github.ref == 'refs/heads/main' && steps.cache",
        "if: steps.cache",
        "sdk-checks saves a cache off main",
    ),
];

#[test]
fn a_weaker_run_is_refused() {
    let ci = repo().read(CI);
    for (from, to, want) in BREAKS {
        let problems = ci_problems(&parse(CI, &edited(&ci, from, to)));
        assert!(
            report(&problems).contains(want),
            "{from:?} -> {to:?}: {}",
            report(&problems)
        );
    }
}

#[test]
fn only_a_person_starts_a_workflow() {
    let files = repo().files_under(".github/workflows", &[".yaml", ".yml"]);
    assert!(files.len() >= 3, "{files:?}");
    let problems: Vec<Problem> = files
        .iter()
        .filter(|file| *file != AI_REVIEW)
        .filter_map(|file| trigger_problems(file, &document(file)))
        .collect();
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control, on the real workflow: each trigger that waits for M7, in each way YAML can
/// write it, and none.
#[test]
fn another_trigger_is_refused() {
    const DISPATCH: &str = "on:\n  workflow_dispatch:\n";
    let ci = repo().read(CI);
    for triggers in [
        "on:\n  workflow_dispatch:\n  push:\n",
        "on:\n  workflow_dispatch:\n  pull_request:\n",
        "on:\n  workflow_dispatch:\n  schedule:\n    - cron: \"37 3 * * 1\"\n",
        "on: [workflow_dispatch, push]\n",
        "on: push\n",
        "",
    ] {
        let workflow = parse(CI, &edited(&ci, DISPATCH, triggers));
        assert!(trigger_problems(CI, &workflow).is_some(), "{triggers:?}");
    }
}

#[test]
fn reviews_wait_for_the_public_repository() {
    let problems = review_problems(&document(AI_REVIEW));
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control, on the real workflow.
#[test]
fn another_review_is_refused() {
    let review = repo().read(AI_REVIEW);
    for (from, to, want) in [
        (
            "  issue_comment:\n",
            "  push:\n  issue_comment:\n",
            "runs on",
        ),
        (
            "github.event.repository.private == false\n      && (",
            "(",
            "review runs if",
        ),
        (
            "private == false\n      &&",
            "private == false\n      ||",
            "review runs if",
        ),
        // The outer parentheses gone: a comment starts it on a private repository.
        (
            "&& ((github.event_name",
            "&& (github.event_name",
            "review runs if",
        ),
        ("    needs: review\n", "", "resolve does not wait"),
        (
            "ai-code-review/.github/workflows/review.yaml@v1",
            "other/.github/workflows/review.yaml@v1",
            "calls",
        ),
        (
            "jobs:\n",
            "jobs:\n  other:\n    runs-on: ubuntu-26.04\n    steps:\n      - run: true\n",
            "calls",
        ),
    ] {
        let problems = review_problems(&parse(AI_REVIEW, &edited(&review, from, to)));
        assert!(
            report(&problems).contains(want),
            "{from:?} -> {to:?}: {}",
            report(&problems)
        );
    }
}

#[test]
fn nothing_selects_the_emulated_fio_check() {
    let files = build_files();
    let problems = emulation_problems(&files);
    assert!(problems.is_empty(), "{}", report(&problems));
    // The negative control, in a file of each kind.
    for (file, line) in [
        (CI, "          PODOKES_FIO_CHECK_EMULATED: 1"),
        (
            "build-aux/com.leinardi.Podokes.Devel.json",
            "\"--env=PODOKES_FIO_CHECK_EMULATED=1\"",
        ),
        (".mk/smoke-test.mk", "\tPODOKES_FIO_CHECK_EMULATED=1 true"),
        ("meson.build", "env: {'PODOKES_FIO_CHECK_EMULATED': '1'}"),
        (
            "scripts/smoke-test.sh",
            "export PODOKES_FIO_CHECK_EMULATED=1",
        ),
    ] {
        let mut altered = files.clone();
        let (_, content) = altered
            .iter_mut()
            .find(|(name, _)| name == file)
            .unwrap_or_else(|| panic!("{file} is not read"));
        content.extend(["\n", line, "\n"]);
        assert_eq!(emulation_problems(&altered).len(), 1, "{file}");
    }
}
