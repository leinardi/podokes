# What Podokes takes from Cautes and GX52

Written on 2026-10-04. Podokes is a new application, but its two siblings were rebuilt in Rust with
GTK 4 and libadwaita shortly before it: [GX52](https://github.com/leinardi/gx52) between 2026-10-27
and 2026-11-18, and [Cautes](https://github.com/leinardi/cautes) from 2026-12-02, after studying
GX52 the same way. This note records what Podokes copies, what it adapts and what it does
differently. It was read from the two repositories: GX52's `main` after its shared-code work
(`fcc1eb1`), and Cautes's documents and the history of its milestone branches.

## How Cautes went

| Phase | What it delivered | When |
| --- | --- | --- |
| Research | Desk research, an engine survey, seven spikes, the index of decisions | 2 Dec |
| Interface | The brief, three review rounds of the prototype, the export | 2 Dec |
| Reference documents | `architecture.md`, the roadmap, the note on GX52 | 2 Dec |
| `ui.md` | The specification, extracted by one agent per area and checked by a second | 3 Dec |
| Plans | The tasks of M0 to M3 | 3 Dec |
| M0 to M3 | Tooling, the `machine` crate, the memory worker, the `engine` crate | 3 to 5 Dec |
| M4a, M4b | The window and the Test view, then the run, split when M4 proved too large | 5 to 8 Dec |
| Later | The release pipeline, Sensors, History, the command line for users, the support report | from 9 Dec |

Podokes has followed the same order up to `ui.md`. Two things Cautes added late are planned from
the start here: the command line for users and the support report, both added to its roadmap in
M6 (`085b475`, `c90c988`). And its interface milestone had to be split; Podokes spreads the
interface over M3 to M6 from the beginning.

## Copied with only the names changed

From GX52, in the form its shared-code work left it ([GX52's
shared-code.md](https://github.com/leinardi/gx52/blob/main/docs/internal/shared-code.md)):

- **Workspace skeleton**: `[workspace.lints]`, the profiles, `rust-toolchain.toml` pinned to the
  Flatpak SDK extension, `rustfmt.toml`, `clippy.toml`, the structure of `deny.toml`; `meta/` as
  a workspace of its own with rust-common's `repo-meta`, excluded from the root.
- **Meson, data and Flatpak**: `meson.build` with the `development` profile, `src/config.rs`,
  the desktop file, metainfo, GSettings schema, GResource and icons with their validation tests;
  the Devel and stable manifests and the offline build from `cargo-sources.json`.
- **Make, CI and release**: the thin `Makefile` with make-common's fragments, the workflows calling
  gh-reusable-workflows and gh-composite-actions by full commit SHA, Dependabot, pre-commit, the
  release scripts and `build-aux/release.conf`, `RELEASING.md`.
- **Project files and documentation site**: `AGENTS.md` with its validation matrix,
  `CONTRIBUTING.md`, `SECURITY.md`, `zensical.toml` and the split between published pages and
  `docs/internal/`.

From Cautes:

- **The `machine` pattern**: readers that take a `Root`, so a recorded tree is as good as a live
  one; the capture tool, redaction of serial numbers and the recorded trees as fixtures.
- **The run pattern**: a runner thread that sends `RunEvent`s, a `RunState` changed only by
  `apply`, a run record written while the test runs and replayed by History, so a past result and a
  live one are the same data in the same widgets.
- **Children that do not outlive the application**, without `unsafe`: Cautes's guard.
- **The command line**: commands taken before GTK in every build, translated words, `--json` output
  with a format number, exit statuses, Ctrl+C as the Stop button, the printer that never blocks a
  stop.
- **The support report**: an archive in English, an allowlist for what runs contribute, a scan for
  every private value before it is written.
- **The demo mode and the harness**: development-only entry points before GTK; the review controls
  of the prototype are the demo mode's specification.
- **Process**: `ui.md` with line references and decisions on the gaps; "done when" for every task;
  dated results appended to the roadmap.

## Adapted

| Cautes | Podokes |
| --- | --- |
| Engines as Flatpak modules with a patch set (Mlucas, OpenDCDiag) | fio and libaio as modules, unpatched; a distribution's fio of at least 3.41 for packages |
| `--device=dri`, `/run/udev:ro`, the tray's bus name | `/media`, `/run/media`, `/mnt`, and, since M1, `/run/udev:ro` and `/sys/fs/btrfs:ro`; nothing else in the first version |
| `machine`: processor, sensors, memory modules | `machine`: places, drives, links, counters, power, load |
| `engine`: plans, drivers, supervisor of many processes, verdicts | `bench`: schedules, the test file, fio jobs, a runner of one process at a time, verification and analysis |
| A memory worker binary | None: fio is the worker |
| Sampler once a second | Counters four times a second during a job only |
| Tray, Background portal, running with the window closed | None: closing the window asks and stops the test |
| `0.99.x` betas on Flathub, then `1.0.0` | Private until task 2 of M7, then `0.9.0` and `1.0.0` on GitHub; a Flathub submission decided at `1.0.0` |
| CI on every push and pull request | CI started by hand while private; on every push and pull request once public |

## Done differently, and why

1. **The repository stays private until the features are done** and goes public in M7, before
   `0.9.0`. GX52 and Cautes were public projects already. The serial numbers of
   test drives were removed from the early history on 2026-10-13. Until then CI runs only when
   started by hand, within the Actions allowance of a private repository.
2. **The manifests follow Flathub's technical rules.** This keeps an eventual submission small.
3. **No release before the features are done.** GX52 and Cautes had years of history from their
   Python versions; Podokes starts its public history with `0.9.0`. Flathub asks for about two
   months of it before a submission, which matters only if one follows `1.0.0`.
4. **Versions are set by hand until `1.0.0`.** A breaking-change commit would make the automatic
   derivation jump to `1.0.0`.
5. **The interface must not disturb what it measures.** No continuous animation during a test, live
   values at most four times a second, nothing written to the drive under test while a job runs.
   This has no counterpart in Cautes, whose own load was negligible next to its stress test.
6. **Thresholds that were not measured are marked provisional** in ui.md and checked in M2 before
   the interface depends on them.
