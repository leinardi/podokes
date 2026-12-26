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

//! What CI may skip, and what it must not: the advisory audit is the only gate a change can do without,
//! by the rules of .github/ci-changes.rules, and the wiring of ci.yaml to gh-composite-actions'
//! `ci-changes` and `ci-result` lets it skip on an explicit `false` only. The weekly scan reads the
//! advisories a push leaves out. Each workflow has exactly the triggers it is to have, the review of pull
//! requests runs in the public repository alone, only main saves a build cache, and nothing selects the
//! emulated fio check. Every rule has its negative control.

use meta::{document, edited, parse, repo};
use repo_meta::ci::{
    AuditSplit, ChangeRules, CiWiring, JobSkip, Output, cache_problems, command_problems,
    fetch_problems, python_problems,
};
use repo_meta::yaml::{Value, scalar_text};
use repo_meta::{Problem, report};

const CI: &str = ".github/workflows/ci.yaml";
const WARM_UP: &str = ".github/workflows/pre-commit-warmup.yaml";
const SCAN: &str = ".github/workflows/scheduled-scan.yaml";
const AI_REVIEW: &str = ".github/workflows/ai-review.yaml";
const DOCS: &str = ".github/workflows/docs.yaml";
const RELEASE: &str = ".github/workflows/release.yaml";
const PUBLISH: &str = ".github/workflows/release-publish.yaml";
const RULES: &str = ".github/ci-changes.rules";

/// The variable that lets `scripts/fio-check.sh` accept psync.
const EMULATED: &str = "PODOKES_FIO_CHECK_EMULATED";

/// What starts each workflow, whole: a trigger too many spends minutes or runs with more rights than a
/// pull request should have, and one too few leaves a change unchecked. The review of pull requests has
/// a check of its own.
const TRIGGERS: &[(&str, &str)] = &[
    (
        CI,
        "on:\n  pull_request:\n  push:\n    branches:\n      - main\n  workflow_dispatch:\n",
    ),
    (
        WARM_UP,
        "on:\n  push:\n    branches:\n      - main\n    paths:\n      - .pre-commit-config.yaml\n      - .github/workflows/pre-commit-warmup.yaml\n  schedule:\n    - cron: \"37 3 * * 1\"\n  workflow_dispatch:\n",
    ),
    (
        SCAN,
        "on:\n  schedule:\n    - cron: \"23 6 * * 1\"\n  workflow_dispatch:\n",
    ),
    (
        DOCS,
        "on:\n  pull_request:\n  push:\n    branches:\n      - main\n  workflow_dispatch:\n",
    ),
    (RELEASE, "on:\n  workflow_dispatch:\n"),
    (
        PUBLISH,
        "on:\n  push:\n    branches:\n      - main\n    paths:\n      - Cargo.toml\n      - Cargo.lock\n      - meson.build\n      - data/com.leinardi.Podokes.metainfo.xml.in.in\n",
    ),
];

const ON_PULL_REQUESTS: &str = "github.event_name == 'pull_request'";
const ON_MAIN: &str = "${{ github.ref == 'refs/heads/main' }}";

const ANNOTATE_ONLY: &[&str] = &[
    "actionlint",
    "pre-commit-hooks",
    "markdownlint",
    "shellcheck",
    "yamllint",
];

const WIRING: CiWiring<'static> = CiWiring {
    file: CI,
    result_job: "ci-result",
    changes_job: "changes",
    annotate_only: ANNOTATE_ONLY,
    skips: &[
        JobSkip::unneeded("audit", Output::Deps),
        JobSkip::non_pr("conventional-commits"),
    ],
};

const AUDIT: AuditSplit<'static> = AuditSplit {
    file: CI,
    offline_job: "deny",
    audit_job: "audit",
    audit_command: "make rust-deny",
};

/// The root manifest of each workspace, both of which cargo-deny checks.
const MANIFESTS: &[&str] = &["Cargo.toml", "meta/Cargo.toml"];

/// What `make rust-deny` reads besides the manifests, the lock files, the make files and the
/// toolchain, which the shared rule knows: the meta-tests' own policy, the files every make call reads,
/// and the workflow that runs the audit.
const AUDIT_INPUTS: &[&str] = &[
    "meta/deny.toml",
    "build-aux/release.conf",
    "scripts/release-conf.sh",
    CI,
];

fn text(value: Option<&Value>) -> String {
    value.map_or_default(scalar_text)
}

/// The steps of every job, each with the job's name.
fn steps(workflow: &Value) -> impl Iterator<Item = (&str, &Value)> {
    workflow
        .get("jobs")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .flat_map(|(name, job)| {
            job.get("steps")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(move |step| (name.as_str(), step))
        })
}

/// A cache saved off main, which no other branch can restore: of the Rust builds, of the Flatpak builds
/// and of the SDK checks. One Flatpak entry is about 2.5 GB of the 10 GB GitHub keeps.
fn saved_off_main(workflow: &Value) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut kinds = 0;
    for (name, step) in steps(workflow) {
        let uses = text(step.get("uses"));
        let action = uses.split('@').next().unwrap_or_default();
        let input = |key: &str| text(step.get("with").and_then(|with| with.get(key)));
        let saves_on_main = match action {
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
    if kinds == 0 {
        problems.push(Problem::at(
            CI,
            "saves no cache; the check would see nothing",
        ));
    }
    problems
}

/// An annotation job that runs, or fails, off a pull request; and a run off a pull request that another
/// could cancel or replace, although a release waits for CI on its exact commit.
fn run_problems(workflow: &Value) -> Vec<Problem> {
    let mut problems = Vec::new();
    for name in ANNOTATE_ONLY {
        let job = workflow.get("jobs").and_then(|jobs| jobs.get(name));
        if text(job.and_then(|job| job.get("if"))) != ON_PULL_REQUESTS {
            problems.push(Problem::at(
                CI,
                format!("{name} does not run on pull requests alone"),
            ));
        }
    }
    let concurrency =
        |key: &str| text(workflow.get("concurrency").and_then(|group| group.get(key)));
    if concurrency("cancel-in-progress") != format!("${{{{ {ON_PULL_REQUESTS} }}}}")
        || !concurrency("group").ends_with("|| github.run_id }}")
    {
        problems.push(Problem::at(
            CI,
            "a run off a pull request can be cancelled or replaced",
        ));
    }
    problems
}

fn all_problems(ci: &Value, warm_up: &Value, scan: &Value) -> Vec<Problem> {
    let workflows = [(CI, ci), (WARM_UP, warm_up)];
    [
        WIRING.problems(ci),
        AUDIT.problems(ci),
        fetch_problems(CI, ci, AUDIT.offline_job, MANIFESTS),
        command_problems(SCAN, scan, &[("dependencies", AUDIT.audit_command)]),
        cache_problems(&workflows),
        saved_off_main(ci),
        python_problems(&workflows),
        run_problems(ci),
    ]
    .concat()
}

#[test]
fn ci_skips_only_the_audit() {
    let problems = all_problems(&document(CI), &document(WARM_UP), &document(SCAN));
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// One alteration of the real ci.yaml per rule, and what its problem must say. What else each shared
/// check refuses, repo-meta's own tests show.
const BREAKS: &[(&str, &str, &str)] = &[
    ("    if: always()\n", "", "ci-result"),
    ("!cancelled() && needs.changes", "needs.changes", "audit"),
    (
        "  deny:\n",
        "  deny:\n    if: github.actor != 'x'\n",
        "deny has an if",
    ),
    ("fetch-depth: 2", "fetch-depth: 1", "fetch-depth: 2"),
    ("audit:deps", "audit,deny:deps", "ci-result"),
    (
        "run: cargo fetch --locked\n",
        "run: cargo fetch\n",
        "cargo fetch --locked",
    ),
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
        "          shared-key: ci\n",
        "          shared-key: ci\n          key: static\n",
        "beside shared-key",
    ),
    (
        "shared-key: ci-pre-commit",
        "shared-key: ci",
        "more than one writer",
    ),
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
    (
        "actions/cache/restore@",
        "actions/cache@",
        "pre-commit-all saves a cache off main",
    ),
    ("python-version: \"", "python-version: \"9", "Python"),
    (
        "head.sha }}\n          python-version: \"",
        "head.sha }}\n          reporter: \"",
        "names no Python release",
    ),
    (
        "|${{ steps.python.outputs.python-version }}",
        "",
        "never finds the warm-up's entry",
    ),
    (
        "    if: github.event_name == 'pull_request'\n    runs-on",
        "    runs-on",
        "does not run on pull requests alone",
    ),
    (
        "cancel-in-progress: ${{ github.event_name == 'pull_request' }}",
        "cancel-in-progress: true",
        "can be cancelled",
    ),
    ("github.run_id", "github.ref", "can be cancelled"),
];

#[test]
fn the_wiring_is_checked() {
    let (ci, warm_up, scan) = (repo().read(CI), document(WARM_UP), document(SCAN));
    for (from, to, want) in BREAKS {
        let problems = all_problems(&parse(CI, &edited(&ci, from, to)), &warm_up, &scan);
        assert!(
            report(&problems).contains(want),
            "{from:?} -> {to:?}: {}",
            report(&problems)
        );
    }
    let offline = edited(
        &repo().read(SCAN),
        "run: make rust-deny\n",
        "run: make rust-deny-offline\n",
    );
    let problems = all_problems(&document(CI), &warm_up, &parse(SCAN, &offline));
    assert!(
        problems.len() == 1 && report(&problems).contains("dependencies"),
        "{}",
        report(&problems)
    );
}

fn rules(content: &str) -> ChangeRules {
    ChangeRules::parse(RULES, content).unwrap_or_else(|problem| panic!("{problem}"))
}

#[test]
fn every_file_has_a_rule() {
    let rules = rules(&repo().read(RULES));
    let problems = rules.problems(&repo().tracked_or_new(&[]), AUDIT_INPUTS);
    assert!(problems.is_empty(), "{}", report(&problems));
    // The rules save something: documentation and the application's sources skip the audit.
    for path in ["docs/architecture.md", "src/main.rs"] {
        assert_eq!(rules.outputs(path), Some(&[][..]), "{path}");
    }
    // Only the audit may be skipped, so a rule is deps or none.
    for path in repo().tracked_or_new(&[]) {
        let outputs = rules.outputs(&path).unwrap_or_default();
        assert!(outputs.is_empty() || outputs == [Output::Deps], "{path}");
    }
}

/// The negative control of the rules: a file nobody listed, and dependency inputs hidden behind an
/// earlier rule.
#[test]
fn rules_are_checked() {
    let content = repo().read(RULES);
    let mut tracked = repo().tracked_or_new(&[]);
    tracked.push("new-file".to_owned());
    let problems = rules(&content).problems(&tracked, AUDIT_INPUTS);
    assert!(
        problems.len() == 1 && report(&problems).contains("new-file"),
        "{}",
        report(&problems)
    );
    let hidden = rules(&format!(
        "none  machine/*\nnone  meta/*\nnone  build-aux/*\n{}",
        content.replace("deps  .mk/*", "none  .mk/*")
    ));
    let problems = report(&hidden.problems(&repo().tracked_or_new(&[]), AUDIT_INPUTS));
    for path in [
        "machine/Cargo.toml",
        "meta/Cargo.toml",
        "meta/Cargo.lock",
        "meta/deny.toml",
        "build-aux/release.conf",
        ".mk/rust.mk",
    ] {
        assert!(problems.contains(path), "{path}: {problems}");
    }
}

/// What starts a workflow, without the inputs of a dispatch, which `release_workflows.rs` checks.
fn triggers_without_inputs(workflow: &Value) -> Option<Value> {
    let mut triggers = workflow.get("on")?.clone();
    if let Some(dispatch) = triggers.get_mut("workflow_dispatch")
        && let Some(settings) = dispatch.as_object_mut()
    {
        settings.remove("inputs");
        if settings.is_empty() {
            *dispatch = Value::Null;
        }
    }
    Some(triggers)
}

/// The workflows that start on anything but what `TRIGGERS` says, and those it does not know.
fn trigger_problems(workflows: &[(String, Value)]) -> Vec<Problem> {
    let mut problems: Vec<Problem> = workflows
        .iter()
        .filter(|(file, _)| file != AI_REVIEW)
        .filter_map(|(file, workflow)| {
            let Some((_, wanted)) = TRIGGERS.iter().find(|(known, _)| known == file) else {
                return Some(Problem::at(file, "has no triggers it is to have"));
            };
            (triggers_without_inputs(workflow).as_ref() != parse(file, wanted).get("on"))
                .then(|| Problem::at(file, format!("does not run on {wanted:?} alone")))
        })
        .collect();
    problems.extend(
        TRIGGERS
            .iter()
            .filter(|(known, _)| !workflows.iter().any(|(file, _)| file == known))
            .map(|(known, _)| Problem::at(*known, "is missing")),
    );
    problems
}

fn workflows() -> Vec<(String, Value)> {
    repo()
        .files_under(".github/workflows", &[".yaml", ".yml"])
        .into_iter()
        .map(|file| {
            let workflow = document(&file);
            (file, workflow)
        })
        .collect()
}

#[test]
fn each_workflow_has_its_triggers() {
    let problems = trigger_problems(&workflows());
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control, on the real workflows: each trigger missing, one too many, one that is wider,
/// `pull_request_target`, a workflow nobody listed, and one that is gone.
#[test]
fn another_trigger_is_refused() {
    let workflows = workflows();
    for (file, from, to) in [
        (CI, "  pull_request:\n", ""),
        (CI, "  pull_request:\n", "  pull_request_target:\n"),
        (CI, "  push:\n    branches:\n      - main\n", ""),
        (CI, "    branches:\n      - main\n", ""),
        (CI, "  workflow_dispatch:\n", ""),
        (
            CI,
            "  workflow_dispatch:\n",
            "  workflow_dispatch:\n  schedule:\n    - cron: \"0 0 * * *\"\n",
        ),
        (WARM_UP, "      - .pre-commit-config.yaml\n", ""),
        (WARM_UP, "  schedule:\n    - cron: \"37 3 * * 1\"\n", ""),
        (WARM_UP, "    branches:\n      - main\n", ""),
        (WARM_UP, "  workflow_dispatch:\n", ""),
        (DOCS, "  pull_request:\n", ""),
        (DOCS, "  pull_request:\n", "  pull_request_target:\n"),
        (DOCS, "    branches:\n      - main\n", ""),
        (SCAN, "\"23 6 * * 1\"", "\"23 6 * * *\""),
        (SCAN, "  workflow_dispatch:\n", ""),
        (
            RELEASE,
            "  workflow_dispatch:\n",
            "  push:\n  workflow_dispatch:\n",
        ),
        (PUBLISH, "    branches:\n      - main\n", ""),
        (PUBLISH, "      - Cargo.lock\n", ""),
        (
            SCAN,
            "  workflow_dispatch:\n",
            "  workflow_dispatch:\n  pull_request:\n",
        ),
    ] {
        let mut altered = workflows.clone();
        let (_, workflow) = altered
            .iter_mut()
            .find(|(name, _)| name == file)
            .unwrap_or_else(|| panic!("{file} is not read"));
        *workflow = parse(file, &edited(&repo().read(file), from, to));
        let problems = trigger_problems(&altered);
        assert!(
            problems.len() == 1 && report(&problems).contains(file),
            "{file}: {from:?} -> {to:?}: {}",
            report(&problems)
        );
    }
    let mut another = workflows.clone();
    another.push((".github/workflows/other.yaml".to_owned(), document(CI)));
    assert!(report(&trigger_problems(&another)).contains("other.yaml"));
    let fewer: Vec<_> = workflows
        .into_iter()
        .filter(|(file, _)| file != SCAN)
        .collect();
    assert!(report(&trigger_problems(&fewer)).contains("is missing"));
}

/// The weekly scan compares each module of the manifests that has a source of its own, in a job that
/// nothing skips.
fn module_problems(scan: &Value) -> Vec<Problem> {
    let job = &scan["jobs"]["modules"];
    let script: String = job["steps"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|step| text(step.get("run")))
        .collect();
    let mut problems: Vec<Problem> = repo()
        .files_under("build-aux/modules", &[".json"])
        .iter()
        .filter_map(|file| {
            let name = file.rsplit('/').next()?.strip_suffix(".json")?;
            let compares = script
                .lines()
                .any(|line| line.trim_start().starts_with(&format!("compare {name} ")));
            (!compares).then(|| Problem::at(SCAN, format!("does not compare {name}")))
        })
        .collect();
    if job.get("if").is_some() {
        problems.push(Problem::at(SCAN, "modules has an if"));
    }
    problems
}

#[test]
fn the_weekly_scan_compares_every_module() {
    let problems = module_problems(&document(SCAN));
    assert!(problems.is_empty(), "{}", report(&problems));
    let scan = repo().read(SCAN);
    for (from, to, want) in [
        (
            "          compare fio ",
            "          : ",
            "does not compare fio",
        ),
        (
            "          compare libaio ",
            "          : ",
            "does not compare libaio",
        ),
        ("  modules:\n", "  modules:\n    if: false\n", "has an if"),
    ] {
        let problems = module_problems(&parse(SCAN, &edited(&scan, from, to)));
        assert!(
            report(&problems).contains(want),
            "{from:?}: {}",
            report(&problems)
        );
    }
}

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
