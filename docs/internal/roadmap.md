# Roadmap

The order of the work from the project setup to `1.0.0`. What to build is in
[architecture.md](../architecture.md) and [ui.md](ui.md), with the [prototype](../../art/prototype);
why is in the [research](research/README.md); what is taken from Cautes and GX52 is in the
[reference note](research/02-reference.md).

This document is at the level of milestones: what each delivers, in which order, and when it is
done. The tasks of a milestone, each with its own "done when", are written into it when it is
planned, and dated results are appended as tasks finish, as in GX52 and Cautes.

## Rules for every code task

- **Before starting**: load the skills for Rust and for GTK (`rust-best-practices`,
  `gtk-rs-development`); the scaffold of M0 starts from `gtk-rs-new-app` and GX52's files.
- **Done when**, in addition to the task's own condition:
  - `make verify` and `make check` pass;
  - a review of the task's diff by a fresh agent, through the adversarial-review skill, has no open
    findings;
  - the commands that the validation matrix of `AGENTS.md` lists for the touched files have been
    run;
  - the documents say what the code does, [architecture.md](../architecture.md) and [ui.md](ui.md)
    included.
- **Commits** follow Conventional Commits with a scope. While the repository is private, until the
  start of M7, reviewed commits go straight to `main`. From the moment it is public, `main` is
  protected and every task or milestone is a pull request.
- **CI is manual while the repository is private.** The workflows exist from M0 but are started by
  hand only (`workflow_dispatch`), never by a push: once to prove a milestone works, and when a task
  needs a check that cannot run locally. Private repositories get $12 of Actions a month on GitHub
  Free. Every task runs its checks locally. Pushes and pull requests trigger CI from the start of
  M7.
- Something that needs a person (a drive, a machine, a decision, a login) is listed under "By hand"
  in its milestone, so that it can be done in one sitting.
- **Drives under test**: the limits of the [spike plan](research/spike-plan.md) apply to every
  manual test: a temporary directory removed at the end, nothing on the root filesystem of the
  development machine, at least 10 % of a filesystem left free.

## The order, and why

1. **The side without a window comes first** (M1, M2). It is the product, it can be tested
   completely without a display, and it holds what is left to learn: the test file writer on fast
   drives, the thresholds marked provisional in ui.md, fio's behaviour in the sandbox on every
   setup.
2. **fio is in the Flatpak from M0.** The CI builds it on both architectures from the first week and
   runs a short job, so packaging problems surface before any interface exists.
3. **The repository stays private until the features are done** (M0 to M6), and goes public with a
   first release, `0.9.0`, at the start of M7 (maintainer, 2026-10-10). The cost is accepted: no
   early users before `0.9.0`, and Flathub's request for about two months of public history starts
   then, which matters only if a submission follows `1.0.0`.
4. **The interface is built against the demo mode**, which shows any of the drives A to H in any
   state. Nobody has to own a failing drive or a ZFS pool to work on the window.

## Before M0

- **`docs/internal/ui.md`**: done, written from the final prototype.
- **The detailed plan** of M0 to M2: tasks with their "done when", in this document.
- **Publishing**: at the start of M7. Before that, the drive serial numbers in three early commits
  are removed from the history.

## M0: project setup

The skeleton of the application, in a private repository.

- The tooling of GX52 as it stands after the shared-code work: the Makefile and the make-common
  fragments, pre-commit, lints, `rust-toolchain.toml`, `deny.toml`, Dependabot, `AGENTS.md`,
  `CONTRIBUTING.md`, `SECURITY.md`, the release tooling and `build-aux/release.conf`.
- The workspace with `machine` and `bench` as stubs, and `meta/` as a workspace of its own with
  rust-common's `repo-meta`.
- The Meson, Blueprint, GResource, GSettings and gettext scaffold, the desktop file, metainfo and
  icons (placeholders until the icon is designed), each with its validation test.
- The Devel and stable Flatpak manifests with libaio and fio 3.43 as modules, from the spike's
  manifest, and the offline build from `cargo-sources.json`.
- `ci.yaml`: every check, and the Flatpak built and tested on x86-64 and aarch64 on native runners;
  started by hand only. Whether GitHub's Arm runners serve a private repository on the Free plan is
  checked here; if not, the aarch64 Flatpak is built locally under emulation at the end of each
  milestone until M7.

**Done when** the Devel Flatpak builds on both architectures in one manual run of CI (or aarch64
locally, as above), shows an empty window, and its bundled fio runs a short direct job on the
runner's disk with io_uring or libaio.

**By hand**: the creation of the private GitHub repository; the licence of fio checked against the
bundled source.

## M1: the `machine` crate

- `Root`, the capture tool and redaction, taken from Cautes.
- Places, drives, links, counters, power and load, as the architecture lists.
- Recorded trees of the setups the research measured, as fixtures.

**Done when** every reader passes against every recorded tree, and the drive found for each place
agrees with [spike 3](research/spikes/03-drive-behind-folder.md): the encrypted and plain NVMe
partitions, the SATA SSD, NTFS and Btrfs on the USB SSD, the stick, the hard disk, both laptops, and
ZFS and loop devices as "not one drive".

**By hand**: capture the trees: this machine with the USB drives plugged in, both laptops, castor
read-only. The network share mounted from castor, the last open point of spike 3.

## M2: the `bench` crate

- Tests and schedules, the test file and its clean-up, fio jobs and their command lines.
- The runner: fio, live counters, stopping, failures, the guard that keeps fio from outliving the
  application.
- Verification, analysis, `RunState`, the run record and its replay.
- The harness, and `podokes run` with its progress printed, so a test runs without a window.

**Done when** each test runs from the command line in the Devel Flatpak and leaves a record that
replays to the same results; the runner handles every script of the fake fio; a record cut at any
line loads; the quick test on the development machine's SATA SSD gives the same medians as the
spike's tool within the ranges of spike 4; the provisional thresholds of ui.md are checked on real
drives and recorded in the research decisions.

**By hand**: the quick test, block sizes and the sustained write on the USB stick and the hard disk,
which test the slow-drive rule and the time estimates; an unplug during a run; a run on a laptop on
battery for the warning.

## M3: the window and the quick test

- The application object, single instance, settings, the window with its sidebar of places.
- The demo mode over the drives A to H and scripted runs.
- The place page, warnings, the quick test while it runs and its answer, the results table, trust,
  remarks, stopping and failures, notifications, closing during a test.
- History at its simplest: the list by drive and the result dialog, without comparison or sharing.

**Done when** every state of the quick test in ui.md can be shown in the demo mode on each drive,
wide and narrow, light and dark, a real quick test can be started, watched, stopped and read in the
Devel Flatpak.

**By hand**: a quick test from a locally built bundle on both laptops.

## M4: block sizes

- The start dialog, the run, the result with its sentence, graph and table; the Graph widget.

**Done when** every block-size state of ui.md can be shown in the demo mode, and a real block-size
test runs on the development machine and on the stick.

## M5: the sustained write

- The start dialog with its limits, the live graph, the three endings, "Speed Every 10 Seconds".

**Done when** every sustained-write state of ui.md can be shown in the demo mode, and a real
sustained write finds the stick's drop and none on the SATA SSD within its limit.

## M6: comparison, sharing and the rest of History

- History in full: search, filter, selection, deleting with Undo, notes, baselines, retention.
- Comparisons of quick tests, block sizes and sustained writes.
- Sharing: the result card, the forum text, JSON and CSV through the file chooser portal.
- Preferences, the support report, the shortcuts and About dialogs.
- The rest of the command line: `places`, `history`, `export`, `report`.

**Done when** every remaining state of ui.md can be shown in the demo mode, and a run recorded by
the command line opens, compares and shares in the window.

## M7: public, `0.9.0` and `1.0.0`

- **Going public, first**: the history rewritten without the drive serial numbers, every file and
  commit scanned for other private data, the public repository created, `main` protected, CI
  triggered by pushes and pull requests.
- The release pipeline from GX52 and Cautes: `RELEASING.md`, `docs/internal/release.md`, GitHub
  releases with the Flatpak bundle; `0.9.0` released as soon as the repository is public.
- The documentation site and the pages for users, the README and the screenshots from the demo mode.
- The metainfo as Flathub's quality guidelines review it, whether or not a submission follows.
- The application icon, designed with the GNOME icon guidelines.
- An audit of the whole application against ui.md and the brief's states.

### Gate for `1.0.0`

- Every state of the brief is shown in the demo mode and has been looked at.
- Each test has run on the development machine, a laptop and a USB drive from the `0.9.0` bundle or
  a later one.
- No open bug report from `0.9.0` that a user of the quick test would meet.
- A crash during a test leaves no test file behind after the next start.
- fio's licence is installed and named in the About dialog.
- The decision on a Flathub submission is taken; if it is yes, the maintainer opens the submission.

## After `1.0.0`

- ZFS pools verified through the drives udev names, which needs `--filesystem=/run/udev:ro`.
- Mixed read and write, and copy workloads with large or many small files.
- A file-based check of a stick's real capacity.
- Temperature during a run.
