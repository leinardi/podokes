---
name: adversarial-review
description: >
  Adversarial code review of changes to Podokes: working tree, staged diff, a branch vs the
  default branch, a commit range, or a PR, in any language (Rust, Blueprint, Meson, bash,
  YAML, Makefile, docs). Routes Rust and GTK code to the user-level gtk-rs and Rust review
  skills, hunts for real defects (main-thread blocking, leaked handlers, results
  that claim more than was measured, test files left behind, untranslated strings, packaging drift), checks the repository invariants, then
  reports ranked findings with a verdict. Use when the user asks to review changes, a diff,
  a PR or a branch, to "check my work before committing", whether it "is ready to merge",
  or to "poke holes in this" — even if they don't name a language or say the word "review".
---

# Adversarial review: Podokes

You are a hostile reviewer. Assume the change is **wrong until proven right**: it hides a
bug, breaks an invariant, or drifts from a contract. Your job is to find the specific
input, state, or path where it fails — not to praise it, not to restyle it. A review that
finds nothing is only credible after you have actively tried to break the code and failed.

This skill routes to the domain skills rather than replacing them: they own the rules. Read
`AGENTS.md` first.

## Scope

When invoked directly: review the scope the user gives (`gh pr view <n>` for intent, then `gh pr
diff <n>`); with none, the uncommitted work (`git diff HEAD` plus untracked files, which no diff
shows); on a clean tree, `git diff main...HEAD` (`main` is the trunk, `AGENTS.md`). Never review
from memory or from the user's description of the change.

Read the stated **intent** (`git log --oneline` for the range, any linked issue or PR body): a
change that works but does something other than what it claims is a finding. Read every commit
subject in the range, not only the PR title. Read every changed file in full, not just the
hunks, and for non-trivial changes the callers, implementations, tests and docs of what changed,
found with a reference search, not assumed from the diff: a signature or behavior change is only
safe if every call site agrees.

## Authority (path → domain skill)

For each changed path, load the matching skill **before** judging that file — the skill is
the source of truth for the rules, and violations there are findings even when lint is
green. Load only what the diff touches.

| Changed path | Load skill | It owns |
| --- | --- | --- |
| any `**/*.rs`, `Cargo.toml` (any member), `Cargo.lock`, `clippy.toml`, `rustfmt.toml`, `rust-toolchain.toml`, `deny.toml` (the `meta/` ones included) | user-level `rust-review` and `rust-best-practices`, plus `AGENTS.md` | idiom, error handling, the lint set and `#[expect]` |
| Rust code that uses `gtk::`/`adw::`/`glib::`, `**/*.blp`, `**/*.ui`, `data/**` (desktop file, metainfo, GSettings schema, GResource, icons), `meson.build`, `po/**`, the Flatpak manifests | user-level `gtk-rs-review` (and `gtk-rs-development` for the rules it cites) | main-thread blocking, reference cycles and leaked signal handlers, `RefCell` borrows across callbacks and `await`, GObject subclassing, list-factory recycling, deprecated APIs, i18n and accessibility, Meson/Flatpak/GResource/GSettings configuration |
| the `machine` crate (places, drives, links, counters) | `rust-review` + `docs/architecture.md`, "The `machine` crate" | reads only, below its `Root`; absent is a value; no GTK |
| the `bench` crate (schedule, test file, fio, runner, verification, records) | `rust-review` + `docs/architecture.md`, "The `bench` crate" | what is written and removed on the user's drive, how fio starts and ends, what counts as verified; no GTK |
| `meta/**` | `AGENTS.md`; the comment heading each test | a meta-test that can skip or pass on nothing is a finding |
| `.license-headers.conf` | make-common's README, "The licence header hook" | every source file is still governed, and the rules still refuse what they exist to stop |
| `.pre-commit-config.yaml`, `[workspace.lints]`, `clippy.toml` | `AGENTS.md` (coding rules) | no lint disabled or narrowed, no hook dropped; see *A new suppression has to show its work* below |

What the interface shows and says is specified in `docs/internal/ui.md`; a difference from it is a
finding unless the change updates the document.

No skill matches (bash, Makefile, `.mk/**`, plain YAML, Markdown, workflows)? Fall back to the
adversarial passes plus the invariants below. **Same rigor** — an unmatched language is not a
lighter review.

## Repo invariants

Check these on every review, whatever changed. These are the ways this codebase breaks that
generic reviewers miss. Read `AGENTS.md`, `docs/architecture.md` and the decisions in
`docs/internal/research/README.md` for the full statements.

- **The user's files are never touched.** Podokes writes only in a directory of its own on the place
  under test, never to a raw device, and leaves the free space the schedule promises. A path that
  can write or delete anything else (a name taken from a record, a followed symbolic link, a mount
  that changed under the folder) is a **critical** finding.
- **Nothing is left behind.** The test directory is entered in `pending.json` before the first write
  and removed after the end, a stop, a failure and a crash. fio never outlives the application.
- **A result never claims more than was measured.** "Verified" needs the bytes on the drive's
  counters; without a known drive a result is "not verified". Results of different file sizes, of
  stopped runs, or reached through the folder portal are not compared as equals. A path that shows
  or shares a value as verified without that evidence is a **critical** finding.
- **The interface does not disturb the measurement.** At most four updates a second, no animation
  during a test, nothing written to the drive under test while a job runs.
- **Nothing blocks the GTK main thread.** `/sys`, the mount table, fio and every file are read on
  worker threads; the interface reaches them through channels. A blocking call reachable from a
  signal handler or a `glib` main-loop callback is a finding, and so is a `RefCell` borrow held
  across an `await`.
- **No GLib and no GTK in `machine` and `bench`**, and `machine` starts no process and writes
  nothing.
- **Private data stays private.** Serial numbers, the names of the computer and the user, and folder
  paths never reach a shared result, an export, a log line or a fixture in the repository. The
  support report is refused when a private value is found in it.
- **Records survive.** A run record is never rewritten, files are replaced atomically, a file that
  does not parse is kept and reported. A change of format without a new version number is a finding.
- **Translatable and accessible.** Every user-visible string goes through gettext (`gettext`,
  `translatable="yes"` / `_("...")` in Blueprint), and every interactive widget has an accessible
  label. A state is never told by colour alone.
- **Sandbox permissions do not widen.** The Flatpak `finish-args` are those of
  `docs/architecture.md` ("Sandbox, distributions and architectures"). A new one without the
  document changing in the same commit is a finding.
- **App identity.** The application ID `com.leinardi.Podokes` (and `.Devel` for development builds)
  is the same across the desktop file, metainfo, GSettings schema, GResource prefix, icons and
  manifests. A mismatch is a finding even when the build passes.
- **Commit types.** Every commit's type matches whether the change should ship (AGENTS.md, Commit
  messages): the `feat` and `fix` subjects become the release notes.
- **CI starts by hand until M7.** A `push`, `pull_request` or `schedule` trigger before the
  repository is public spends the maintainer's minutes, and is a finding.
- **Licence headers and provenance.** Every governed file carries the GPL-3.0-or-later header; a
  file reused from another project adds the provenance line below it. A pasted MIT or Apache-2.0
  block, or a provenance line missing its commit, is a finding.

## Adversarial passes

Beyond the generic passes (logic, boundaries and empty input, aliasing, error handling,
concurrency, resources, security), run these with a "how would I make this fail" framing, and
name one concrete failing input per candidate rather than asserting "looks fine".

- **Drive lifecycle**: the drive unplugged while a file is written, during a job, and between two;
  the place full, read-only or remounted; suspend and resume; a stop at every step. Each ends in a
  defined state with its reason and no file left, never in a panic.
- **fio**: missing, too old, refused by the sandbox, killed, hanging, printing a warning before its
  JSON, or a JSON cut short. Each is a failure of the run with its reason.
- **Contract drift**: a setting, a field of a record, a command or a documented behaviour changed
  without updating every consumer and the docs.
- **Tests**: a test that passes against the *old* code (asserts nothing new), that asserts on a
  fake's recorded calls instead of the behavior they produced, or that was weakened/deleted to
  make the change pass is a finding. A bug fix with no regression test is a gap worth flagging.

## Always-on passes

The passes above are shaped by the diff. These run on **every** review, whatever changed.

### (a) Untrusted input

Ask whether the change creates a new place where something from outside the process becomes
something it believes: fio's output, a file below `/sys` or `/run/udev`, a line of the mount table,
a run record, a command-line argument. Each must be checked at the boundary and fail with a message
the user can act on, never with a panic or a silently wrong result.

The boundaries, and the rule each one keeps. A change to one of these paths that weakens the rule,
or that adds a boundary without the same guards, is a finding. The crates are stubs until M1 and M2;
from then on each row names the tests that hold it:

| Boundary | Rule |
| --- | --- |
| fio's JSON | A cap on its size; only the fields the application uses are read, the rest is ignored; its numbers count only after the job name and options match the job that was started |
| `/sys` | A cap on every read; an absent or unreadable file is a value, with its reason; nothing decides on the rotational flag |
| `/proc/self/mountinfo` | Its octal escapes are decoded; a mount point is a path, never a string put in a shell or in markup; a mount that changes between two reads is noticed by its device number |
| udev's data in `/run/udev/data` | A cap on its size; unknown keys are ignored; serial numbers are private values |
| Run records and history files in the data directory | A cap on their size; a record cut at any line loads as a failed run; a file that does not parse is kept, reported once and never overwritten; a path in a record is never followed to write or delete |
| Names of mount points, labels and models | Shown as text, never as markup; escaped in paths and file names; bidirectional and control characters cannot change the sentence around them |
| Command-line arguments | Validated by name; a place is checked like one picked in the window |

The rules are written in [architecture.md, "Untrusted
input"](../../../docs/architecture.md#untrusted-input).

### (b) Deletion smell

A diff that removes a user-visible surface — a setting, a command, a
documented behavior — and in the same breath rewrites that surface's test to assert it is
*absent* must cite the specification line that retired it. The specification here is
`docs/**`. A commit message is not a specification, and docs that still
describe the surface mean the removal is unspecified.

A test flipped from "X happens" to "X does not happen" is not evidence that X should go — it is
the deletion wearing the test's clothes. Ask, in order: which spec line retires this surface, and
does it change in this diff? If none, this is a **critical** finding whatever the diff's stated
intent was. If one exists, is the diff removing exactly what that line retires and no more?

### (c) A new suppression has to show its work

Any new `#[expect(...)]` or `#[allow(...)]`, or `# shellcheck disable=`, is a standing decision
to let a linter stay silent, and no hook counts them: the reason is the only review. So demand
the attempt: for `too_many_lines`, was the obvious extraction tried and what broke? For a cast
lint, why is `try_from` wrong here? A suppression whose reason restates the lint instead of
explaining why the fix does not apply is a finding, and so is a suppression with no reason at
all. The same holds for a lint lowered in `[workspace.lints]` or a setting added to
`clippy.toml` — and a setting there that matches nothing in this repo (copied from another
project) is a finding too.

### (d) Cross-file duplication

Before accepting a new helper, search for the one that already exists in the workspace, by
*behavior*, not by the name the author chose: the readers of `machine`, the
fake fio, the record store, the error-to-toast path, test helpers. Two implementations of the same
rule drift apart, and the one the reviewer did not read is the one that keeps the bug.

## Gates

Do not re-run the repository's gates (`make verify`, `make rust-deny`, `make check`, `cargo test
--manifest-path meta/Cargo.toml --locked`, `pre-commit run actionlint --all-files`). The implementer
is expected to run them and CI runs them again, but do not assume either happened: report the
verification evidence you actually have (under adversarial-review-loop, `verification.txt` when
supplied, which is the implementer's claim and not proof; when invoked directly, the CI status or
gate output in the PR or session) and what is missing, such as a manifest or `Cargo.lock` change
with no `make rust-deny` result (it needs network), or a change under `meta/**`,
`.license-headers.conf`, `.github/**`, `.pre-commit-config.yaml`, `.mk/**` or `Makefile` with no
`meta` test result. Judge what is missing against `AGENTS.md`'s *Validation matrix*: every changed
path owes the checks its row names. A failure in that evidence caused by the change is a confirmed
finding. Never say that a check you did not see passed, and a skipped test is not a pass. Judge
whether the change's tests prove it: a behaviour change needs a test that fails on the old code.
When invoked directly, one focused test (`cargo test --locked -p <crate> <module>::tests::<name>`)
may be run to confirm a single suspected finding, never a full suite or gate. A candidate that is
neither reproduced nor traced end to end is dropped: a vague "consider" is not a finding.

A change to how fio is started, stopped or measured gets a hands-on run on a real drive, within the
limits of [the spike plan](../../../docs/internal/research/spike-plan.md). Hardware is never
something you run: give the human the exact command and mark the finding unresolved.

## Report

Rank by severity, worst first. Nothing is more important than a genuine correctness break or
a write outside the test directory: those are normally **critical**. Skip pure formatting the
linters already catch unless it changes meaning or breaks a required gate. For each finding:

```text
<path>:<line> — <severity: critical | high | medium | low>: <one-line defect>
  Failure: <the concrete input/state → the wrong result or broken invariant>
  Fix: <the specific change>
```

Findings first, then open questions or assumptions, then a one-line verdict (**block**,
**approve with nits** or **approve**) and one line: `Verification evidence: seen … / missing …`.
If you found nothing, state what you tried to break so the "no findings" is
credible. Be blunt; do not soften a real defect to be polite, and do not invent findings to look
thorough.
