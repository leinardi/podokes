# AGENTS.md

## What this is

Podokes is a GNOME desktop application that measures how fast a drive is and says whether the result
can be trusted: a quick test, block sizes and a sustained write, run by fio and checked against the
drive's own counters, with a history to compare them. The application ID is `com.leinardi.Podokes`;
Flatpak is the main channel.

It is written in Rust with gtk4-rs, libadwaita and Blueprint. The trunk is `main`. The repository is
`leinardi/podokes` on GitHub. The [roadmap](docs/internal/roadmap.md) holds the order of the work,
the tasks of the current milestone and their results; what to build is in
[`docs/architecture.md`](docs/architecture.md) and [`docs/internal/ui.md`](docs/internal/ui.md), and
why is in the [research](docs/internal/research/README.md).

**State**: M0 to M6 are complete, but for the maintainer's look at the pictures. Of M7 (public,
`0.9.0` and `1.0.0`), the repository is public, `0.9.0` is released and tested on two laptops, and
the audit and the documentation are done, with the site at <https://leinardi.github.io/podokes/>;
left are the gate and `1.0.0`, on GitHub only. M8 (a grid as a second view of a finished quick
test), which they waited for, is complete, but for the maintainer's look at the pictures. In place
are the tooling, the Cargo workspaces, the Meson build, the Flatpak manifests with fio, the CI and
release workflows, the `machine` crate with the recorded trees of four computers, the `bench` crate
with records of real drives as test data, the command line (`run`, `places`, `history`, `export`,
`report`), the window with its sidebar of places, the page of a place, those of the three tests
while they run and when they have ended, the history, comparisons, sharing, the preferences and the
support report, and a demo mode. CI runs on every pull request and every push to `main`, and every
pull request is [reviewed](#pull-request-reviews).

Layout: a Cargo workspace with `podokes` (the application, in `src/`), `bench` (tests, the runner of
fio, verification, records; no GTK) and `machine` (places, drives, counters; no GTK), built by Meson
(`meson.build`, `data/`, `po/`, Flatpak manifests in `build-aux/`). `meta/` holds the tests of the
repository itself, in a workspace of its own with its own `Cargo.lock` and `deny.toml`: the root
excludes it, so nothing it depends on enters the application's lock file or `cargo-sources.json`. A
bare `cargo` command at the root therefore leaves `meta/` out; the make targets run in both.

`spikes/` and `art/prototype/` are records of the research and of the interface design. They are not
edited by hand: a new export of the design replaces files of `art/prototype/`, and nothing else does.
Every hook but the checks of pre-commit-hooks leaves both out.

## Common commands

```bash
make verify        # verify-rust and meson-test: every check a change has to pass
# Each rust-*, deny and audit target runs its command in both workspaces: as written here, and with
# --manifest-path meta/Cargo.toml.
make verify-rust   # rust-build, rust-fmt-check, rust-clippy (-D warnings), rust-test, rust-doc
make rust-build    # cargo build --workspace --all-targets --all-features --locked
make rust-test     # cargo test --workspace --locked
make rust-clippy   # cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
make rust-fmt      # cargo fmt --all
make rust-fmt-check  # cargo fmt --all --check
make rust-doc      # cargo doc --workspace --all-features --no-deps --locked, warnings as errors
make rust-deny     # cargo deny --workspace check (network required)
make rust-deny-offline  # the same without the advisories, offline (after fetching both locks)
make machine-capture  # the static capture tool, target/x86_64-unknown-linux-musl/release/examples/capture
make compare-machine  # the readers on this computer and in the Devel Flatpak say the same (REQUIRED_PLACES=file)
make audit-deps    # cargo deny --workspace check advisories (network required)
make check         # pre-commit on all files: the authoritative local gate
make check-stage   # pre-commit on the staging area only
make pre-commit-install  # install the pre-commit and commit-msg hooks
make help          # every target with its one-line description

make meson-setup   # meson setup _build -Dprofile=development (once; Meson reconfigures itself)
make meson-compile # build the Devel application (com.leinardi.Podokes.Devel) with Meson
make meson-test    # meson test
make meson-run     # meson devenv -C _build ./src/podokes: run uninstalled
# The demo: made-up drives, history and runs behind the real window (docs/architecture.md)
GSETTINGS_BACKEND=memory meson devenv -C _build ./src/podokes demo --place d --state running
make demo-check    # meson-compile, then on the real window, headless: the demo's controls, a refused start, every text's room, the keyboard, the screen reader; planted errors fail (DEMO_CHECK_ONLY=name with the script runs one)
make demo-capture  # flatpak-install, then a picture of every state that is due, in _demo/captures
make screenshots   # flatpak-install, then the screenshots: of the store listing in data/screenshots, dark ones in data/screenshots-dark

make flatpak-build # Devel Flatpak into _flatpak/repo via org.flatpak.Builder (runs meson test)
make flatpak-install  # the same without the tests, installed
make flatpak-bundle   # _flatpak/com.leinardi.Podokes.Devel.flatpak
make smoke-test    # flatpak-bundle, then on a headless weston: window mapped, app.quit, fio's direct jobs
make flatpak-build-stable   # the stable manifest, offline and from a clean state
make smoke-test-stable   # the same, then its bundle through the smoke test, as a release has it
make flatpak-lint-manifest  # flatpak-builder-lint on both manifests (also a pre-commit hook)
make cargo-sources # regenerate build-aux/cargo-sources.json from Cargo.lock (network required)

make docs-build    # the documentation site, strict, into site/ (uv; network the first time)
make docs-serve    # the same with live reload, on localhost:8000

make -s release-version           # the version the tree carries (Cargo.toml [package] version)
make release-bump VERSION=X.Y.Z   # write it into the four version files, no commit
make release-dry-run VERSION=X.Y.Z   # on GitHub, for the current branch (RELEASING.md)
make release VERSION=X.Y.Z        # the whole release, by the maintainer only (RELEASING.md)
```

The Makefile pulls shared fragments and scripts from `leinardi/make-common@v1` into `.mk/` and
`scripts/`. They are committed, so a checkout needs no download. To refresh: `make
mk-common-update`, then commit what changed: the fetched files, and the commit they come from in
`.mk/.mk-common-version`, are the pin. Repo-local targets go in their own `.mk/<fragment>.mk`,
listed in the Makefile's `MK_LOCAL_FILES`; never add recipes to the Makefile itself.

### Generated or vendored: never hand-edit

- The `.mk` fragments of `MK_COMMON_FILES`, the scripts of `MK_COMMON_SCRIPTS` (both in the
  `Makefile`) and `scripts/bootstrap-mk-common.sh`: fetched from make-common, under its MIT licence.
  A change is ported upstream. What is Podokes's in them is in `build-aux/release.conf`
  ([shared-code.md](docs/internal/shared-code.md)).

## Conventions worth knowing

- Every Rust and shell source, the Makefile and the repo-local `.mk` fragments carry the
  GPL-3.0-or-later header (the IntelliJ `GPL-3.0-or-later` copyright profile), with the year of the
  file's first commit, after any shebang. The `check-license-headers` hook, from make-common, checks
  the whole tree with `.license-headers.conf`; make-common's files are exempt. A Rust file reused
  from an MIT or Apache-2.0 project of the same author adds a provenance comment below the header
  (`Adapted from <repo>/<path> at <commit>, originally <MIT|Apache-2.0>-licensed, Copyright (c)
  <year> Roberto Leinardi`), complete, and never the original licence block.
- `machine` and `bench` depend on neither GLib nor GTK. `machine` only reads, below the root
  directory it is given, and starts no process.
- Nothing blocks the GTK main thread: it reads no file in `/sys` and starts no process. Workers talk
  to it through channels.
- The interface must not disturb the measurement: live values reach the widgets at most four times a
  second, nothing animates during a test, and nothing writes to the drive under test while a job
  runs.
- Time comes from the injected clocks; reading it directly is banned by clippy.
- Every user-visible string is translatable from the first commit, and every interactive widget has
  an accessible label.
- The application ID is `com.leinardi.Podokes`; development builds use `com.leinardi.Podokes.Devel`,
  so both can be installed side by side.
- Prose in Markdown wraps at 100 columns (markdownlint in `make check`).
- A serial number of a drive never enters the repository, not even in a fixture or a commit message.
- The pages of `docs/` outside `docs/internal/` are the site (`zensical.toml`). They link to what is
  not published by its address on GitHub, and their screenshots are those of `data/screenshots/` and
  `data/screenshots-dark/`.
- No other product is named in the application, its store listing or the site. fio is, as a part of
  Podokes, and `docs/architecture.md` names the author's own projects that code comes from.

## Project skills

Skills live in `.agents/skills/` (symlinked as `.claude/skills`). Load them before the work, not
after review:

- `adversarial-review`: for any review request ("review my diff", "is this ready to merge").

For Rust and GTK code, also load, where they are installed, the user-level `rust-best-practices` and
`gtk-rs-development` skills (and `rust-review` and `gtk-rs-review` when reviewing).

## Quality rules not enforced by tooling

- **Reuse before writing.** Check the workspace for an existing helper before adding one, and check
  GX52 and Cautes for a component that can be adapted instead of rewritten
  ([what is taken from them](docs/internal/research/02-reference.md)).
- **A number is never better than its evidence.** What was not verified against the drive's counters
  is never shown as verified, and a threshold that was not measured is marked provisional.
- **Deletion smell.** Removing a user-visible surface (a setting, a command, a documented behaviour)
  and flipping its test to assert absence needs a line in `docs/**` that retires it; a commit
  message is not enough.
- **Suppressions show their work.** A new `#[expect(...)]` or `# shellcheck disable=` explains why
  the fix does not apply here, not which rule fired; `#[expect]` carries it in `reason = "..."`.

## Validation matrix

Run before considering an edit done. `make check` applies to every row.

| You edited | Run |
| --- | --- |
| `**/*.rs`, `clippy.toml`, `rustfmt.toml` | `make verify`, then `make check-stage` |
| a `Cargo.toml`, `Cargo.lock` or `deny.toml` (`meta/` included), `rust-toolchain.toml` | `make verify`, `make rust-deny` (network) |
| `**/*.blp`, `meson.build`, `meson.options`, `data/**`, `po/**` | `make meson-test`, `make check` (Blueprint and Meson format hooks); `make meson-run` when the change is visible |
| `meson.build`, `data/com.leinardi.Podokes.metainfo.xml.in.in` (the version) | `cargo test --manifest-path meta/Cargo.toml --locked --test version` |
| `build-aux/*.json`, `build-aux/modules/**` | `make flatpak-lint-manifest`, `make smoke-test` (which runs `make flatpak-build` and its tests; `make flatpak-install` skips the tests), `make flatpak-build-stable`; a permission also in the list of `docs/architecture.md`, which `cargo test --manifest-path meta/Cargo.toml --locked --test permissions` compares |
| `src/demo/**`, `machine/src/synthetic.rs`, `src/graph.rs`, `src/window/**`, `src/application.rs`, `src/application/**`, `scripts/demo-{capture,check}.sh`, `scripts/demo-desktop.py`, `.mk/demo.mk` | `make verify`, `make demo-check`, `make demo-capture` and a look at the pictures it changes; for `src/demo/capture/**` and the script also `scripts/demo-capture.sh --never-ready` |
| `data/screenshots/**`, `data/screenshots-dark/**`, `STORE` in `src/demo/capture/manifest.rs`, `.mk/screenshots.mk`, the listing in the metainfo | never by hand: `make screenshots` twice, which gives the same files, and a look at them; `cargo test --manifest-path meta/Cargo.toml --locked --test metainfo --test screenshots`; the table in `docs/internal/release.md` |
| `src/cli.rs`, `src/cli/**` | `make verify`, `make smoke-test` (it runs every command in the Flatpak, without a display) |
| `scripts/fio-check.sh`, `scripts/smoke-test.sh`, `.mk/smoke-test.mk` | `make smoke-test`, `make smoke-test-stable`, `cargo test --manifest-path meta/Cargo.toml --locked --test fio_check --test smoke_test` |
| `bench/src/guard.rs`, `bench/src/fio/**`, `bench/src/runner.rs`, `bench/src/runner/**`, `bench/tests/real_fio.rs` | `make verify`, `PODOKES_FIO=/usr/bin/fio cargo test -p bench --test real_fio -- --ignored`, `make smoke-test` (its build gives the bundled fio the same jobs) |
| `.license-headers.conf` | `pre-commit run check-license-headers --all-files --verbose`, `cargo test --manifest-path meta/Cargo.toml --locked --test records` |
| `.markdownlint-cli2.yaml`, `.yamllint.yaml` | `cargo test --manifest-path meta/Cargo.toml --locked --test records` |
| `build-aux/release.conf`, `build-aux/flathub/**`, the fetched make fragments and scripts (`make mk-common-update`) | `cargo test --manifest-path meta/Cargo.toml --locked`, `make help`; in a disposable clone `make release-bump VERSION=X.Y.Z`, and `scripts/flathub-manifest.sh` on its stable manifest, whose payload names every module |
| `scripts/compare-machine.sh`, `.mk/compare-machine.mk`, `machine/src/compare.rs` | `make compare-machine`, with a drive mounted below `/media`, `/run/media` or `/mnt` |
| `machine/tests/testdata/captures/**`, `machine/tests/expectations/**` | never by hand: `scripts/compare-machine.sh --captures <prefix>`, or `capture <folder>` on a computer that has no Flatpak; a list of the serial numbers, UUIDs and names of the machine, kept out of the repository, finds nothing in them; `cargo test -p machine --test captures` |
| `bench/tests/testdata/records/**`, `scripts/redact-records.sh` | never by hand: `scripts/redact-records.sh OUT NAME=RECORD...` copies records of real runs without their paths, UUIDs and serial hashes; a list of the serial numbers, UUIDs and names of the machines, kept out of the repository, finds nothing in them; `cargo test -p bench --test real_records` |
| `scripts/scan-private.sh`, `.scan-private.conf` | `cargo test --manifest-path meta/Cargo.toml --locked --test scan_private`, `scripts/scan-private.sh LIST` with the list of private values, which is kept out of the repository |
| `machine/src/{capture,inventory,recording,redact,validate}.rs`, `machine/examples/capture/**` | `make verify`, `make machine-capture`, then `capture --snapshot` of this machine with the built tool |
| `meta/**` | `make verify` |
| `.pre-commit-config.yaml`, `Makefile`, `.mk/**` | `make check`, `cargo test --manifest-path meta/Cargo.toml --locked`, `make help` |
| `.github/workflows/**`, `.github/ci-changes.rules` | `pre-commit run actionlint --all-files`, `cargo test --manifest-path meta/Cargo.toml --locked` |
| `.ai-code-review.yaml` | `uvx check-jsonschema --schemafile https://raw.githubusercontent.com/leinardi/ai-code-review/v1/schema/settings.schema.json .ai-code-review.yaml` (network) |
| `scripts/hooks/rustfmt-on-edit.sh` | shellcheck (in `make check`); run it once by editing a `.rs` file in Claude Code |
| `zensical.toml`, `tools/docs/**`, `overrides/**`, `docs/stylesheets/**`, `docs/assets/**`, `.github/workflows/docs.yaml`, a page of `docs/` outside `docs/internal/` | `make docs-build`, without a warning, and the Markdown row; for the home page a look at 1440, 768 and 390 pixels, light and dark |
| the help in `src/words/cli.rs`, `docs/command-line.md` | both together: `cargo test -p podokes the_page_of_the_site` compares them |
| `docs/**/*.md`, other Markdown, `.agents/skills/**` | `pre-commit run markdownlint-cli2 --all-files` (relative links and fragments; without `--all-files`, pre-commit hides unstaged edits from the hook) |

## Pull request reviews

[ai-code-review](https://github.com/leinardi/ai-code-review) reviews every pull request with Claude
(`.github/workflows/ai-review.yaml`, settings in `.ai-code-review.yaml`; the versions on `main`
count). The App `leinardi-ai-review-public` posts the results.

- **It starts by itself** when a pull request is opened, marked ready or pushed to. Comment `/review`,
  with nothing else in the comment, to get a review again or after a failed one. Every review uses the
  maintainer's Claude plan, so push finished work, not every small step.
- **One comment is the summary**, edited after each round: the result, the open findings and a prompt
  with all of them. New findings on the diff also get inline comments. Older reviews are hidden.
- **Check each finding against the code.** Fix it, or answer in its conversation why it does not hold:
  the next round reads the answer. Conversations about fixed findings are resolved automatically.
- **The check `ai-code-review (main)`** is green when nothing blocks the merge, yellow while there is
  no result, and red for blocking findings or a failed review; its text gives the reason.
- **Approvals:** the App approves the maintainer's pull requests when nothing blocks them. It never
  approves those of bots, such as Dependabot, or from forks: they get the comment, the check and,
  where something blocks, a request for changes, and the maintainer decides. A fork's pull request
  needs a `/review` from the maintainer for each commit.
- A push makes the approval outdated, so update a pull request once, right before the merge.

## Commit messages

All commits MUST be Conventional Commits 1.0.0 **with a scope**:
`<type>(<scope>)[!]: <description>`, optional blank-line body and footers. Enforced by the
`conventional-pre-commit` `commit-msg` hook (`--force-scope`). Types: `feat`, `fix`, `docs`, `test`,
`refactor`, `perf`, `build`, `ci`, `chore`, `style`, `revert`. Breaking changes use `!` before `:`
or a `BREAKING CHANGE:` footer. Examples: `fix(runner): stop fio before the folder is removed`,
`ci(dependabot): group cargo updates`.

**Pick the type by whether the change should ship, not by what kind of change it is.** Anything that
changes the application and that users should receive is `fix` (or `feat`), even when it is a
performance improvement, a refactor or a revert: the `feat` and `fix` subjects become the release
notes. Until `1.0.0` the version is set by hand with `make release-bump`; from then on it is derived
from the types (`!` a major, `feat` a minor, `fix` a patch, everything else nothing).
