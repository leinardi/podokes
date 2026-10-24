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
- **Done when**, in addition to the task's own condition (written "DW, plus" below):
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
- A task marked **(code)** touches code, build files or CI. The shared conditions apply to every one
  from M0 task 3 on, whether or not its own condition repeats them.
- **The shared conditions grow with M0.** Before the Meson build exists, `make verify` and
  `make check` are replaced by what can run: in M0 task 1b, `pre-commit run --all-files` (1a comes
  before the hooks and has only its own condition); in M0 task 2, that plus `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo deny check`, in both
  workspaces. These are the bootstrap checks. From M0 task 3 on, the full conditions apply.
- **A hook or a `meta` test takes effect with what it checks.** Task 1b of M0 brings every hook of
  GX52 at once; those for Rust, Blueprint, Meson and the manifests skip until a file of theirs
  exists. A `meta` test is written in the task that brings what it reads: the versions with the
  scaffold, the workflows with `ci.yaml`.
- **Every `meta` test has a control**: a planted violation that it has to report.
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
2. **fio is in the Flatpak from M0.** It is built for both architectures from the first week (for
   aarch64 under emulation, until the first CI run) and runs a short job, so packaging problems
   surface before any interface exists.
3. **The repository stays private until the features are done** (M0 to M6), and goes public with a
   first release, `0.9.0`, at the start of M7 (maintainer, 2026-10-10). The cost is accepted: no
   early users before `0.9.0`, and Flathub's request for about two months of public history starts
   then, which matters only if a submission follows `1.0.0`.
4. **The interface is built against the demo mode**, which shows any of the drives A to H in any
   state. Nobody has to own a failing drive or a ZFS pool to work on the window.

## Before M0

- **`docs/internal/ui.md`**: done, written from the final prototype.
- **The detailed plan** of M0: done on 2026-10-13, the tasks below. M1 got its task list at the end
  of M0, and M2 gets its own at the end of M1.
- **Publishing**: at the start of M7. The drive serial numbers in three early commits were removed
  from the history on 2026-10-13 (M0 task 0).

## M0: project setup

The skeleton of the application. The work is local: there is no GitHub repository yet, nothing is
pushed, and `ci.yaml` is written but not run. GX52 is copied at its merge of the shared release
tooling (`6b0934e`), with the shared code at the same releases: rust-common v4.3.0, make-common
v1.22.0, gh-reusable-workflows v1.9.0.

0. **History rewrite**: the drive serial numbers in three early commits removed from the history,
   before any other work of M0. Done when: a scan of every reachable blob, every path and every
   commit's metadata for all serial numbers ever recorded gives 0 hits, the tree of `HEAD` differs
   from the backup's by nothing but redactions, and the number of commits is unchanged. **Done** on
   2026-10-13: three blobs held serial numbers before, no path and no metadata did; after, 0, 0 and
   0, with no unreachable object. The tree of `HEAD` is unchanged, and so is the number of commits,
   20.
1. **(code) Tooling from GX52**, in two parts.
   - **1a**: the Makefile (help, pre-commit, meson, flatpak and app-release from make-common), the
     fetched fragments and scripts, and `build-aux/release.conf`, which `flatpak.mk` checks
     whenever Make parses the Makefile. Done when: `make help` lists the targets.
     **Done** on 2026-10-13: the fetched files are those of make-common v1.22.0. Of the release
     scripts only `app-release-bump.sh` and `release-conf.sh` are here; `release` and
     `release-dry-run` need `release.sh`, so `make help` leaves them out until M7.
   - **1b**: the local fragments (`rust.mk`, `verify.mk`, `audit-deps.mk`); pre-commit with every
     hook of GX52 and their configurations; the licence and its headers; `.github/` with
     `CODEOWNERS`, the templates and Dependabot; `AGENTS.md` with its validation matrix;
     `CONTRIBUTING.md`, `SECURITY.md` and `CODE_OF_CONDUCT.md`; `docs/internal/shared-code.md`,
     what is pinned where; `.claude/settings.json` with `scripts/hooks/rustfmt-on-edit.sh`; the
     `adversarial-review` skill with the trust boundaries of Podokes (the JSON of fio, `/sys`,
     mountinfo, udev data, run records and history files, the names of mount points). `spikes/` and
     `art/prototype/` are records: they are left out of every hook but the basic file checks, in
     each tool's own configuration as well as in pre-commit's, because some hooks scan the whole
     tree themselves. The documents are fixed for markdownlint without renumbering the rules of
     [ui.md](ui.md). Done when: `pre-commit run --all-files` passes, `make help` lists the targets,
     and the commit-msg hook accepts `build(tooling): ...` and refuses a message without a scope.
     **Done** on 2026-10-17: all three hold. A broken link, a Markdown error and a script without a
     header planted in `spikes/` go unreported, and the same files in `docs/` fail. The first portal
     test moved from `docs/portal-test` to `spikes/00-portal-test`, among the other records.
     [ui.md](ui.md) turns off the three rules of markdownlint that would change its numbers and its
     strings.
2. **(code) Workspace**: the root package `podokes` (a stub `main`), and `machine` and `bench` as
   libraries with nothing but their documentation; edition 2024, the workspace lints and profiles of
   GX52, `clippy.toml` with the ban on reading the time outside the injected clock, `rustfmt.toml`,
   `rust-toolchain.toml`, `deny.toml`. `meta/` is a workspace of its own, with its own lock and
   `deny.toml`, and `repo-meta` from rust-common by its release tag. The `meta` tests whose inputs
   exist, each a thin call into `repo-meta` where it has a module for it: one Rust release across
   the local pins, every member opts into the workspace lints, the `tag` and the `version` of
   `repo-meta` agree, no flag that makes a check vacuous in the Makefile, its fragments and the
   hooks, no item lifts `unsafe_code`. Two of our own: `machine` and `bench` reach neither GLib nor
   GTK in the dependency graph, and the exclusions of task 1 name both record directories in every
   tool. Done when: the bootstrap checks pass; `machine` without `[lints] workspace = true` fails
   `workspace_lints`; `bench` with a GTK dependency fails its test. **Done** on 2026-10-17: the
   bootstrap checks pass in both workspaces, and both planted violations fail in a copy of the
   repository, the second through the real `gtk4`. The test of the exclusions found two hooks
   without one (`actionlint`).
3. **(code) Meson scaffold** with the `gtk-rs-new-app` skill, in the shape of GX52's: the app ID
   `com.leinardi.Podokes` with the Devel profile, `config.rs` from `option_env!`, the desktop file,
   the metainfo at version `0.0.0` without a release yet, GSettings with the keys of the window
   state, GResource, three placeholder icons, `po/` with the domain `podokes`, `set_locale` with the
   only exception to `unsafe_code`, and an empty `AdwApplicationWindow` from Blueprint. The metainfo
   keeps an empty `<releases>` block, which `app-release-bump.sh` fills. The `meta` tests that come
   with it: the `cargo-test` of the Meson build tests every member; Cargo, its lock and Meson agree
   on the version, and at `0.0.0` the metainfo has no release, while any other version needs a
   newest release equal to it, with a control for each case; the keys of `release.conf` agree with
   Meson; the translations; the `set_locale` exception. Done when: DW, plus `meson setup`, `compile`
   and `test` pass on the host, the data files validate, `make release-bump VERSION=0.9.0` in a
   disposable clone rewrites the versions and fills `<releases>`, the version test passes there, and
   `make meson-run` on a headless weston shows the empty Devel window (screenshot) and exits 0 on
   `app.quit`. **Done** on 2026-10-17: all of it holds. `repo-meta` accepts an older `<release>`
   beside `0.0.0`, for an application rewritten after its first releases, so the rule that `0.0.0`
   has none is in the `version` test here. A headless run gets a runtime directory of its own,
   because its private bus can start portals, which mount below that directory.
4. **(code) Flatpak with fio**, in two parts.
   - **4a**, on x86-64: the libaio and fio 3.43 modules in `build-aux/modules/`, from the manifest
     of [spike 1](research/spikes/01-fio-flatpak.md), with both licences installed; the Devel and
     the stable manifest with the permissions of [architecture.md](../architecture.md). One fio
     check, used twice: fio is 3.41 or later, and a 16 MiB direct random write and then read
     complete with io_uring, else libaio; it prints the engine and fails on any I/O error. psync is
     allowed only when emulation is selected explicitly, and only when io_uring and libaio both fail
     as unavailable. It runs in `meson test` of the Devel build, and in `make smoke-test` on the
     installed bundle, after its window has mapped and quit. The `meta` test of `release.conf` now
     compares its `APP_ID` with the `id` of both manifests. The licence of fio is read from the
     bundled source and recorded. Done when: DW, plus `make flatpak-build` passes `meson test` with
     the check, `make smoke-test` passes on io_uring or libaio, and the stable manifest builds
     offline from `cargo-sources.json`. **Done** on 2026-10-18: all three hold, with io_uring in the
     build and in the installed application. fio is GPL version 2 only. A `meta` test plays the
     refused engines and the I/O errors to the check with a fake fio. The smoke test has a session
     bus without services and a runtime directory of its own, as in Cautes: an earlier trial in the
     user's runtime directory took down the mount of their document portal, and no Flatpak started
     until the portal was restarted.
   - **4b**, aarch64: the Devel manifest built locally under qemu. Done when: DW, plus it builds and
     passes `meson test` with emulation selected, and the engine used is recorded; if it was psync,
     the check of io_uring or libaio on aarch64 moves to the first CI run. **Done** on 2026-10-18:
     it builds and passes, in about 12 minutes. qemu offers neither io_uring nor libaio, so the
     engine was psync, and the check of the other two on aarch64 is part of the first CI run.
     Without `PODOKES_FIO_CHECK_EMULATED` the check fails there. The build used a copy of the Devel
     manifest with that variable in its `test-args`, so no manifest in the repository selects
     emulation.
5. **(code) `ci.yaml`** from GX52, started by `workflow_dispatch` only: every hook, the `meta`
   tests, the dependency checks and the audit, the Flatpak on x86-64 and `ubuntu-26.04-arm` with the
   smoke test on each and emulation never selected, the SDK checks, and `ci-result`, which requires
   all of them; and `pre-commit-warmup.yaml`, by hand too. The jobs that only serve pull requests
   and the release workflows wait for M7. The `meta` tests of the workflows: every gate is in
   `ci-result`, every hook a job skips has a job that runs it, the offline `cargo deny` job fetches
   both workspaces first, the Rust pins, the vacuous flags, and no workflow has a `push`,
   `pull_request` or `schedule` trigger until M7. Done when: DW, plus `pre-commit run actionlint
   --all-files` and the workflow tests pass, and each planted violation fails: a `push:` trigger, an
   audit skipped in `ci-result`, a Rust pin out of step. **Done** on 2026-10-21: all of it holds,
   and a test refuses a file of CI, of the builds or of the smoke test that selects the emulated fio
   check. The commands of the SDK checks pass locally in the same SDK. The workflows themselves have
   not run.

M1 got its task list at the end of M0; M2 gets its own at the end of M1.

**Done when** the Devel Flatpak builds locally on x86-64 and, under emulation, on aarch64, shows an
empty window, and its bundled fio runs a short direct job.

**By hand**: the creation of the private GitHub repository, whenever the maintainer wants it, and
then the first manual run of CI. It confirms that `ubuntu-26.04-arm` serves a private repository
from the included minutes, as GitHub's documentation says, and runs the fio check on a native
aarch64 machine.

## M1: the `machine` crate

Planned on 2026-10-24. Every reader takes a `Root`, so recorded trees of the machines the research
measured become fixtures. The crate starts from the `machine` of Cautes at `f5f54ab`: its root,
readings, recording, redaction, validation, capture tool and comparison are copied with provenance
comments where they are adapted; its processor, sensor and memory readers are not taken. The rules
for every code task above apply, those for hooks and `meta` tests included.

1. **(code) Root, readings and recording.**
   - `Root` (live, recording, replay), `Reading` and `Reason`, `Private`, the recording format and
     `test_util::Tree`, from Cautes. New on `Root`: `statvfs`, `writable`, `mount_id_of` and
     `read_fresh`, none of them memoized: each call is recorded in order, per path, and replayed in
     the same order, so that a retry gets the observations of its own attempt.
   - Redaction of the host name, the login name and home directory, the serial numbers of drives and
     the UUIDs of filesystems, partitions and device-mapper, each replaced consistently. Volume
     labels are kept. Of a udev data file only the properties the readers use are kept.
   - Validation independent of the redactor: an inventory of private values gathered straight from
     their sources, and every emitted byte checked against it, as text, as hex and trimmed.
   - The `capture` example and `make machine-capture`, a static binary: a redacted tree with its
     manifest and snapshot, published only when it holds no private value and replays to that
     snapshot; `--snapshot` prints the snapshot after the same check.
   - Done when: DW, plus a test reader gives the same values and failures live, recorded and
     replayed, also from a git clone of the recording; `capture` over a synthetic tree writes a tree
     that replays to its snapshot and holds none of its serial numbers, UUIDs or login name; a
     private value the redactor misses fails the capture and publishes nothing, also with
     `--snapshot`, for a short serial number that matches no shape and for one in a mount path;
     `read_fresh` replays two different observations of one path in order; redaction tests cover
     each private kind; `make rust-deny`, `make cargo-sources` and `make flatpak-build-stable` pass
     with `rustix`. **Done** on 2026-10-24: all of it holds. A capture also compares what the
     machine gave, redacted, with what the replay gives, so a redaction that damages a value fails
     it too. The snapshot holds the kernel and the application's storage so far; the readers of the
     next tasks fill it. `/proc/self` is kept as a name in a recording, not followed to a process
     number.
2. **(code) Places**, `machine::places`: the two listing modes of
   [architecture.md](../architecture.md#which-mounts-are-places), the facts of each place, its
   identity, its kind (local, network, ZFS, loop) and why it cannot be tested (read-only, no
   access). "Full" is the caller's decision, from the free bytes.
   - The facts belong to one mount: mountinfo is read before and after the probes, and a place is
     kept only when its entry is the same in both, the mount ID of the mount point is the entry's,
     and the read-only flag of `statvfs` agrees. One retry, then the reason "changed while read" and
     no facts.
   - Done when: DW, plus hand-built trees give the right places and reasons for: mount points with
     spaces, a read-only mount, an unwritable one, a network share, ZFS, a loop image, both listing
     modes with their exclusions, a mountinfo over its cap; and, live and through recording and
     replay, a mount that changes during both attempts, one replaced once (the facts are all of the
     second), one remounted read-only between the reads, and an unchanged Btrfs subvolume, which is
     kept. **Done** on 2026-10-24: all of it holds, and `capture` of this machine, with 139 mounts,
     validates and lists the five places expected. Three things the plan did not say: a mount hidden
     by another is no place; a folder of a listed filesystem bound elsewhere, as snaps do, is none;
     and the names of containers in the mount table are replaced too.
3. **(code) Drives**, `machine::drives`, and the udev permission.
   - From a place to its drives through partitions, device-mapper and Btrfs. One known drive on
     Btrfs needs evidence of the whole membership (`devinfo/` with one device that is not missing,
     and one link in `devices/` that is the mount's source); anything absent or inconsistent is
     "drive unknown", never the source's drive.
   - A drive's facts: model, size, removable, transport, internal or USB, the private serial number
     and the `DriveId` from the caller's key. The drives with no mounted partition, with "from
     Windows".
   - `--filesystem=/run/udev:ro` in both manifests, and a `meta` test, `permissions`, that pins
     their `finish-args` to the list in architecture.md.
   - Done when: DW, plus hand-built trees give the drive and chain for ext4 on LVM on LUKS on NVMe,
     a plain partition, SATA and USB; Btrfs on one device, by partition and by `/dev/mapper` name,
     in trees without `/dev`; "drive unknown" for Btrfs with its membership missing or unreadable;
     never a known drive for a degraded Btrfs of two; "not one drive" for Btrfs on two devices, ZFS,
     a network share and a loop device; the full model from `vpd_pg89`; "Not opened" with its
     partitions; and a `DriveId` that depends on the serial number and the key. `permissions` fails
     on a planted extra permission, `make smoke-test` passes with the new one, and the dependency
     checks of task 1 pass again with `hmac` and `sha2`. **Done** on 2026-10-24: all of it holds,
     and on this machine the drive behind each place is the one spike 3 found, through LVM and LUKS
     too. The plan did not know that the sandbox has no `/sys/fs`: both manifests also have
     `--filesystem=/sys/fs/btrfs:ro`, without which no Btrfs place could be verified in the Flatpak.
     A Btrfs place in the sandbox is tried with a device in task 6.
4. **(code) Links and hints**, `machine::links`: PCIe speed and width of the drive and every bridge
   above it, USB speed and the port's maximum, SATA speed and its limit; typed hints without text
   (the slot limits the drive, the port allows more than the link, USB 2.0); the table of limits
   with its sources. Done when: DW, plus hand-built trees give the slot hint of the 990 PRO of
   [spike 3](research/spikes/03-drive-behind-folder.md) with about 3,900 MB/s, the port hint of the
   USB SSD, the USB 2.0 hint of the stick, no hint for a SATA SSD at 6 Gb/s, and no hint, with a
   reason, for a missing attribute. **Done** on 2026-10-24: all of it holds, and this machine gives
   the slot hint for its 990 PRO and none for its three SATA SSDs. Only the slot decides, not the
   bridges above it. Most SATA ports have no limit set, which the kernel gives as unknown, so there
   the limit has no value.
5. **(code) Counters, power, load and the snapshot**: `counters`, `power`, `load`, the `Snapshot` of
   everything, and `compare` with `scripts/compare-machine.sh`, which compares the host's snapshot
   with the sandbox's. The thresholds for "busy" come with M2.
   - Both sides are read by the same static tool and share one redaction mapping, kept in a private
     temporary directory and removed after the run, whether it passes or fails. Required places,
     named in a local untracked file, have to be there on both sides with the same UUID or source.
     The application's own storage is reported apart and does not decide.
   - Done when: DW, plus two snapshots of a hand-built tree give the expected deltas, busy share and
     load; a missing or `ENODATA` file of each kind gives no value with its reason; `capture` over
     the live machine validates; `compare` is inconclusive, and fails, without a comparable place; a
     required place on the host only, or with another UUID, fails; with the installed Devel bundle
     the mapping goes from the host to the sandbox and back, and its directory is gone after a
     passing and a failing run. **Done** on 2026-10-24: all of it holds. On this machine the
     comparison is equal for the two places below `/media`, also when both are required, and fails
     for a required place that is missing or has another UUID. The run installs the bundle for
     itself, with a home of its own in the cache, instead of using the data directory of the user's
     installation: nothing of the user is touched, and the mapping goes with that home. It is
     `make compare-machine`. Of `/proc/stat` a recording keeps only the row of the whole processor.
6. **(code, devices) Captures of this machine**, host and sandbox, with the USB SSD (NTFS and
   Btrfs), the stick, the hard disk and a loop image, in `machine/tests/testdata/captures/`; the
   rows of spike 3 as expectations in `machine/tests/expectations/`. Done when: DW, plus each
   capture replays to its snapshot and holds no private value of this machine, the expectations pass
   and refuse an item that asserts nothing, and `compare-machine.sh` gives "equal" here. **Done** on
   2026-10-24: `desktop-host` and `desktop-sandbox`, taken in one run with every drive mounted, and
   equal for 13 places, seven of them required. Btrfs on the USB SSD leads to its drive in the
   sandbox too, with the permission of task 3. The first captures showed that the mount table says
   more than expected: the names of packages, containers and services. The paths of every mount that
   the readers do not list as a place are hidden now, folder by folder.
7. **(code, devices) Other machines and the network share**: castor, host only and read-only, for
   ZFS; both laptops, host and sandbox, each with the stick as its required place; a share from
   castor below `/mnt`, which closes the last open point of spike 3. Done when: DW, plus the
   condition of the milestone below holds.

**Done when** every reader passes against every recorded tree, and the drive found for each place
agrees with [spike 3](research/spikes/03-drive-behind-folder.md): the encrypted and plain NVMe
partitions, the SATA SSD, NTFS and Btrfs on the USB SSD, the stick, the hard disk, both laptops, and
ZFS, loop devices and the network share as "not one drive"; `compare-machine.sh` is equal on this
machine and both laptops; and the task list of M2 is written.

**By hand**: plug in and mount the USB drives and the loop image; bring both laptops online; mount
the share from castor below `/mnt`. On castor the static capture tool is copied into the runtime
directory of the user's account, run read-only, and deleted with its output once that is copied
back.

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

- **Going public, first**: every file and commit scanned for private data (the drive serial numbers
  are gone since M0), the public repository created, `main` protected, CI triggered by pushes and
  pull requests, with the jobs that only serve them and their `meta` tests.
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

- ZFS pools verified through the drives udev names, with the permission for `/run/udev` of M1.
- Mixed read and write, and copy workloads with large or many small files.
- A file-based check of a stick's real capacity.
- Temperature during a run.
