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
- **Commits** follow Conventional Commits with a scope. Until the repository was public (task 2 of
  M7), reviewed commits went straight to `main`. Since then `main` is protected and every task or
  milestone is a pull request.
- **CI runs on every pull request and every push to `main`**, and every task still runs its checks
  locally first. `meta/tests/ci_wiring.rs` holds the triggers of each workflow. Retired with them:
  the rule that CI starts by hand only, which held while the repository was private, with a cap in
  M7 of one warm-up, three runs of `ci.yaml` and 300 job minutes.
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
3. **The repository stays private until the features are done** (M0 to M6), and goes public in M7,
   before its first release, `0.9.0` (maintainer, 2026-10-10). The cost is accepted: no
   early users before `0.9.0`, and Flathub's request for about two months of public history starts
   then, which matters only if a submission follows `1.0.0`.
4. **The interface is built against the demo mode**, which shows any of the drives A to H in any
   state. Nobody has to own a failing drive or a ZFS pool to work on the window.

## Before M0

- **`docs/internal/ui.md`**: done, written from the final prototype.
- **The detailed plan** of M0: done on 2026-10-13, the tasks below. M1 got its task list at the end
  of M0, and M2 got its own at the end of M1.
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

M1 got its task list at the end of M0, and M2 got its own at the end of M1.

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
   condition of the milestone below holds. **Done** on 2026-10-29: `laptop-1` on battery and
   `laptop-2` on mains, host and sandbox, both equal with the stick required; `nas-host`, 109 places
   that are all ZFS; and the desktop's captures taken again with a share over NFS, equal for 14
   places. The same share over SMB was compared live, also equal, and is in no capture. The first
   capture of castor showed every name of a dataset: they are private now and replaced folder by
   folder, wherever they appear, the label of a pool on its drives and a mount point at the top
   included. Nothing was left on the laptops or on castor.

**Done when** every reader passes against every recorded tree, and the drive found for each place
agrees with [spike 3](research/spikes/03-drive-behind-folder.md): the encrypted and plain NVMe
partitions, the SATA SSD, NTFS and Btrfs on the USB SSD, the stick, the hard disk, both laptops, and
ZFS, loop devices and the network share as "not one drive"; `compare-machine.sh` is equal on this
machine and both laptops; and the task list of M2 is written. **Done** on 2026-10-29, and checked
again as a whole the same day: `make verify`, `make check` with its 28 hooks, `make smoke-test` with
io_uring in the installed bundle, and `make flatpak-build-stable`, offline, pass. The 7 serial
numbers recorded before and 38 identifiers read live from this machine give 0 hits, at `HEAD` and in
every blob of the history. One permission more than planned is in both manifests,
`--filesystem=/sys/fs/btrfs:ro`, without which no Btrfs place can be verified in the sandbox.

**By hand**: plug in and mount the USB drives and the loop image; bring both laptops online; mount
the share from castor below `/mnt`. On castor the static capture tool is copied into the runtime
directory of the user's account, run read-only, and deleted with its output once that is copied
back.

## M2: the `bench` crate

Planned on 2026-10-29. The tasks go from what is pure to what needs a drive: schedules, the test
file, the jobs, the analysis and the record can each be tested alone, the runner joins them, and the
command line runs it in the Flatpak. The crate depends on `machine` and on neither GLib nor GTK. The
lock, the guard, the record and the harness start from the `engine` and the application of Cautes at
`f5f54ab`, with provenance comments where they are adapted.

1. **(code) Tests, schedules and estimates**, `bench::test` and `bench::schedule`.
   - `Test` with its settings, and `Schedule`, a pure function of the test, the place, the facts of
     its drive and the free space: the steps with what each writes, its limits and an estimate, the
     two folders on Btrfs, and the reasons a test cannot run (not enough free space, a read-only
     place, fio missing or too old). The choice of the size of the test file on a slow drive, and
     the estimate, are functions that take the speeds seen so far.
   - The limit of a whole run, `--limit` of task 7, is a setting of `Test`: it can only shorten a
     test. The schedule plans within it; the runner enforces it.
   - Done when: DW, plus unit tests give the three schedules of
     [architecture.md](../architecture.md#tests-and-schedules) step by step: five rounds with the
     reads first and the random writes last; both Btrfs folders for the quick test, one for the
     others; the 13 block sizes; the limits of the sustained write, by time, by capacity and by free
     space, whichever comes first; 64 MiB, 256 MiB and 1 GiB at the speeds of spike 5; reading only;
     one workload; each reason for a refusal; and the estimates of the quick test for the stick and
     the hard disk agree with the research decisions, about 6 and 4 minutes. **Done** on 2026-10-30:
     all of it holds. The 6 minutes of the stick are for files of 256 MiB, chosen at its first
     20 MB/s, and its 7.5 MB/s after the drop. `bench::limit` holds what is left of the limit of a
     run, tested with given times; the runner of task 6 asks it.
2. **(code) The test file**, `bench::file`.
   - Random data, direct and aligned writes, `fsync`; the folder `.podokes-<run id>`; the attribute
     against copy-on-write, set before a file exists; `pending.json` written before the folder; the
     clean-up at the end, after a stop, at the next start and when a place comes back; the check
     that the folder is still on the same device. Nothing but a folder that the application itself
     entered in the list is ever removed, no link is followed, and a folder of a live run is left
     alone. The states of an entry and what is checked before a removal are in
     [architecture.md](../architecture.md#the-test-file).
   - Accepted: a crash after `mkdir` and before the marker is complete leaves one folder,
     `.podokes-<run id>`, empty or with an incomplete marker, which is never removed, because
     nothing proves that this run made it. It holds no test data.
   - An entry point of development builds, `podokes harness test-file --place PATH --size N --keep`
     and `podokes harness clean`, so that the installed Flatpak can use the writer and the removal
     before `podokes run` exists.
   - Settled here, by measurement: how the file is written so that the random data is not the limit
     on the fastest drive here, and how the attribute is set without `unsafe`.
   - Done when: DW, plus tests in a temporary folder cover a clean end, a stop in the middle of a
     write, a full filesystem, a list that does not parse, an entry whose folder is a link or
     belongs to a live run, and a place that is absent; on the development machine the writer
     reaches the speed of fio's own sequential write within the ranges of spike 4 on the NVMe drive,
     and on the Btrfs partition of the USB SSD the attribute is there, seen with `lsattr` on the
     host after a native write and after one from the installed Devel Flatpak; the removal is
     interrupted at each of its steps and finished by the next attempt; and the numbers and both
     choices are recorded in the research decisions. **Done** on 2026-10-31: all of it holds. The
     writer reaches 3,490 to 3,499 MB/s on the plain NVMe partition, fio's own best there 3,387 to
     3,497. On the Btrfs partition the subfolder and its file have the attribute, after a write from
     the native build and after one from the installed Devel Flatpak. A SIGKILL in the middle of a
     file of 4 GiB leaves a folder that the next start removes. One thing changed from the plan: the
     inode proves nothing on FAT and exFAT, so there the marker does. On the exFAT stick the folder
     of a run had another inode after the stick was plugged in again; its entry was kept while the
     stick was away, and the folder removed when it was back.
3. **(code) fio's jobs**, `bench::fio`.
   - One function builds the command line of a `Job`, for the runner and for Copy Commands. fio's
     path, its version (at least 3.41) and the engine: io_uring, else libaio, when it is refused as
     unavailable, never after an I/O error. The parser of the JSON takes what is used, ignores the
     rest, caps its size, and refuses an answer whose job or options are not the ones asked for.
   - The minimal guard, from Cautes: it starts fio with the descriptor of the test file that Podokes
     validated, holds the lease of the run, ends fio when the application dies, and reaps it. No
     real fio runs without it. Stop requests and the test with a real crash are in task 6.
   - Settled first: whether the bundled fio accepts `/proc/self/fd/<n>` with direct I/O, with
     io_uring and with libaio, in the Flatpak and outside. If it does not, the task stops and goes
     back to the maintainer; fio is never given a name instead.
   - Done when: DW, plus the arguments of every workload match the table of tests and the rules for
     jobs of [architecture.md](../architecture.md#fio-jobs), a copied path with spaces, one with a
     colon and one that starts with a dash included; recorded answers of fio 3.41 and 3.43 parse,
     also one of a stopped job and one with an error; a truncated, an oversized and a foreign answer
     are refused without a panic; and the bundled fio accepts each job of the three tests against a
     temporary folder, in `meson test` of the Devel build; a missing file fails the job and creates
     nothing; a file smaller than the job's range is refused before fio starts and is unchanged; a
     file put in place of the validated one gets no I/O; the copied commands run in a fresh shell
     against a prepared file, and refuse a missing or a small one; and a child of the guard is gone
     within 3 s of a SIGKILL of its parent, with the lease released only after it is reaped.
     **Done** on 2026-11-02: all of it holds, with fio 3.41 of the distribution and the bundled
     3.43. The bundled one accepts the descriptor with io_uring and with libaio, in the Flatpak and
     outside. Where the system refuses io_uring, tried with a filter of system calls, the jobs run
     with libaio. A program that ignores SIGTERM is gone 2 s after its parent was killed, and the
     lease is free only then. For the check in the installed Flatpak there is one more entry point
     of development builds, `podokes harness jobs --place PATH`, which runs the quick test's jobs
     through the installed guard.
4. **(code) Verification and analysis**, `bench::verify` and `bench::analysis`, pure functions.
   - Verified, not from the drive, not verified; other activity; limited by the processor; median,
     range and "varied a lot"; the comparison of two results; full speed; the drop and the uneven
     speed of a sustained write. And the three warnings before a start, from two readings of
     `machine`'s counters and load. Every threshold is one named constant that says where it comes
     from, *provisional* ones marked.
   - Done when: DW, plus the tests give the verdicts of spike 3, the drops and the absences of a
     drop of spike 5 for its recorded and its made-up curves, and the rule of spike 4 for its
     recorded runs; a missing counter, a counter that went backwards and a drive that is unknown
     give "not verified" and never "verified"; and each threshold is tested on both sides.
     **Done** on 2026-11-02: all of it holds, with the runs of the laptops and the curves of the
     four drives as test data. Two rules of [ui.md](ui.md) changed with them: other activity allows
     for the warm-up of a read, and a curve is uneven from a swing of 20 % on.
5. **(code) Events, state and the run record**, `bench::event`, `bench::state` and `bench::record`.
   - `RunEvent`, `RunState::apply`, and the four files of the [run
     record](../architecture.md#the-run-record) with their version number: written as the run goes,
     atomic where written once, read with a cap. No serial number is in a record; the drive is there
     by its `DriveId`. A run that ended before any value is not kept.
   - Done when: DW, plus a recorded journal replays to the state the live run had, value by value; a
     journal cut at every line, and in the middle of a line, loads as a failed run; a record of a
     newer format is refused and left as it is; a run without its end that no live run owns reads
     "Podokes was closed during the test"; and a test finds no serial number in any file of a
     record. **Done** on 2026-11-02: all of it holds. The state a record gives equals the live one
     to the last bit, and the journal was cut after every line and every 37 bytes. Notes and
     baselines come with the history of the window.
6. **(code) The runner**, `bench::runner`, with a fake fio.
   - The thread that owns a run: the steps, the live speed from the counters four times a second,
     the comparison of the bytes for every job, the record, the lock that allows one run at a time
     in the application and the command line together. Stopping is a request to the guard of task 3,
     which sends SIGTERM, then SIGKILL after 2 s (5 s for a stop since task 8, 2 s still when the
     application is gone); it ends the writing of a test file too. The guard
     signals and reaps fio in every build, and in the Flatpak the end of the sandbox is a second
     line, not the mechanism. The limit of a run is enforced here, as the
     [research decisions](research/README.md#the-tests) define it. Nothing is written to the drive
     under test while a job runs: the record waits when it is on that drive.
   - The fake fio is a small test program that follows a script: results, an error with its number,
     a crash, a hang, a refused engine, an answer cut short, SIGTERM ignored.
   - From the review of task 3: a guard that is itself killed leaves fio running until its time is
     over, and a stop has nobody to ask. The lease refuses a new run until then. The runner says so
     instead of waiting without a word.
   - Done when: DW, plus the runner handles every script with a fake clock, each with the right end,
     reason and clean-up; a stop is tested in every kind of step; the limit of a run is tested on
     the fake clock: a preparation that uses up the time starts no job, a job gets only the time and
     the bytes left, a read keeps its workload, a job without its JSON makes the count of bytes
     inconclusive, and a write that hangs over the deadline is asked to stop at it, submits nothing
     more and is reported as late; a second run is refused while one runs; with the real fio, seen
     writing before the kill, killing the application with SIGKILL leaves no fio process within 3 s,
     in the Flatpak and outside, and the folder is removed at the next start; and a journal is on
     the disk after every job. **Done** on 2026-11-05: all of it holds. The fake fio is a shell
     script, `bench/tests/testdata/fake-fio.sh`. With the real fio seen writing on the Btrfs
     partition of the USB SSD, a SIGKILL of the application left no fio after 0.3 s outside the
     Flatpak and after 0.1 s inside, and the next start removed the folder. A whole run of the real
     fio is part of `meson test` in the Devel Flatpak, and a complete quick test on that partition
     took 3 min 13 s, with every value verified. The unplug is only simulated until task 8. Two
     things came up: a sustained write on FAT is refused (measured on 2026-11-07, see the research
     decisions), and Btrfs's own writes can look like other activity (both in task 8). For the check
     with a real crash there is `podokes harness run`.
7. **(code) `podokes run`** and the harness.
   - `podokes run <test> [--place PATH] [options]`, taken before GTK: progress and results printed,
     Ctrl+C as Stop, the exit statuses and `--json` with a format number as in Cautes; the words are
     translatable. `--place` takes a place that `machine` lists; the rest of the command line comes
     with M6. The harness, in development builds only, prints the events.
   - `--limit <size>,<time>` bounds a whole run, as the
     [research decisions](research/README.md#the-tests) define it.
   - Done when: DW, plus in the Devel Flatpak each of the three tests runs on the internal drive
     from the command line and leaves a record that replays to the results it printed, the sustained
     write with `--limit 4GiB,30s`: the run's own count of written bytes stays within the limit, the
     stop is asked for by 30 s, a later end is reported, and the difference of the drive's counters
     is printed and recorded apart. This shows that the command line and the replay work; the
     evidence for a slowdown is the full sustained writes of task 8. A stopped run keeps its
     finished values; `make smoke-test` runs a short test on the installed bundle; a share and a
     loop image print "not verified" with the reason; and the command is described in
     architecture.md. **Done** on 2026-11-07, but for the share and the loop image. In the installed
     Devel Flatpak, on the internal drive, the quick test took 126 s, the block sizes 119 s, and the
     sustained write with its limit 1.7 s: it wrote exactly 4 GiB, and the drive counted 0.9 MB
     more. Every value was verified, and each record replays to the results that were printed. On a
     stick the same limit was reached by its time, and the last work ended 0.15 s after it, which
     the end says. Ctrl+C under `flatpak run` kept the finished value and left no process and no
     folder. The reasons of every place without one known drive are tested without a real one: the
     loop image at hand is writable by root only and there was no share. Both are run in task 8. On
     FAT the first files were written twice, once as zeros, until the file writer reserved the space
     without giving the file its length.
8. **(code, devices) Real drives and the thresholds.**
   - The quick test against the spike's tool on the SATA SSD, alternating; the quick test, block
     sizes and a sustained write on the stick and the hard disk, for the slow-drive rule and the
     estimates; whether a smaller test file changes the result of a slow drive; an unplug during a
     run; a laptop on battery. Every provisional threshold of [ui.md](ui.md), rules 24 and 31, is
     checked on quiet and on busy runs of these drives: kept, changed, or still provisional with the
     reason.
   - "Other activity" on Btrfs with copy-on-write: in the first complete quick test nothing else
     used the drive, and yet one of ten jobs of random writes there had it. The filesystem had
     written 44 MB of its own data during a job of 134 MB. That is no other program.
   - From task 7: a quick test on a network share and on a loop image prints "not verified" with the
     reason.
   - Whether the 2 s the guard gives fio to end are enough on a slow stick, so that the end of a
     sustained write has its JSON.
   - Done when: DW, plus the condition of the milestone below holds; every drive took at most 10
     minutes for a quick test, or the rule is changed; the estimates before and after the first file
     are compared with the time taken; and the recorded runs, without private values, are test data
     of tasks 4 and 5. **Done** on 2026-11-07, but for the network share. On the SATA SSD five
     rounds of Podokes and five of spike 4's tool, in turn, gave every median within 0.8 %. A quick
     test took 4 min 2 s on the stick and 4 min 35 s on the hard disk; block sizes about 3 minutes
     and the sustained write its 2 minutes on both, with no drop. Laptop 1 showed the warning on
     battery and measured up to 32 % less than on mains. A stick pulled out during a write ended
     the run within 4 s as unplugged, with five values kept, and its folder went when it was back.
     The loop image printed "Not verified: it is in a file that acts as a drive". Every threshold
     of ui.md rules 24 and 31 was checked on quiet and busy runs and is kept or stays provisional
     with its reason, in the research decisions. Three things changed: the estimates count the
     start and end of every job, which real runs showed; the guard waits 5 s instead of 2 s before
     SIGKILL, since fio on a slow FAT stick needed 1.65 s; and `podokes harness warnings` prints
     the warnings before a start, which nothing showed before the window. Nineteen records of
     these runs, without paths, UUIDs or serial hashes (`scripts/redact-records.sh`), are in
     `bench/tests/testdata/records`, where `bench/tests/real_records.rs` replays them, checks
     what they show and the estimates against their times, and finds nothing private in them; a
     list of the 74 serial numbers, UUIDs and names of this computer and laptop 1 finds none of
     them there either. The two records of laptop 1 went with its application data. No
     network share was mounted: that check moves to the "By hand" list of M3.

**Done when** each test runs from the command line in the Devel Flatpak and leaves a record that
replays to the same results; the runner handles every script of the fake fio; a record cut at any
line loads; the quick test on the development machine's SATA SSD gives the same medians as the
spike's tool within the ranges of spike 4; the provisional thresholds of ui.md are checked on real
drives and recorded in the research decisions.

**By hand**: the quick test, block sizes and the sustained write on the USB stick and the hard disk,
which test the slow-drive rule and the time estimates; an unplug during a run; a run on a laptop on
battery for the warning.

**Done** on 2026-11-07: all of it holds (tasks 6 to 8); the network share moves to M3. Checked again
as a whole the same day: `make verify`, `make check`, the six ignored tests with the real fio 3.41,
`make smoke-test` (the window, fio's jobs on io_uring, and `podokes run` reading 2,384 MB/s,
verified) and `make flatpak-build-stable` pass. 41 identifiers of this machine give 0 hits, at
`HEAD` and in every blob of the history.

## M3: the window and the quick test

- The application object, single instance, settings, the window with its sidebar of places.
- The demo mode over the drives A to H and scripted runs.
- The place page, warnings, the quick test while it runs and its answer, the results table, trust,
  remarks, stopping and failures, notifications, closing during a test.
- History at its simplest: the list by drive and the result dialog, without comparison or sharing.

Planned on 2026-11-07, at the end of M2. The window is built from the outside in: the shell and its
places first, then the demo mode, its capture and its check, with which every later page is
looked at, then the place page, the running test, its answer and the history. The interface talks to
`bench` and `machine` through worker threads and channels only; the window, the actions and the
place list start from GX52 and Cautes, with provenance comments where they are adapted.

1. **(code) The application and the window.** The application object, single instance, settings,
   the window with its split view and the sidebar of places, which a worker keeps up to date as
   drives come and go; the toasts for a drive plugged in and for a leftover folder removed; closing
   the window and quitting.
   - The folders of the records, the locks and `pending.json` are handed to the workers, never
     looked up by them, so that the demo mode can bring its own.
   - Done when: DW, plus nothing on the main thread reads `/sys` or starts a process, which a test
     of the worker's channel shows; with a fake mount monitor and a tree of `machine` that changes,
     a drive plugged in adds its places and an unplugged one loses them (the real drive is in task
     9); the window opens at the sizes of ui.md rule 8. **Done** on 2026-11-08: all of it holds. The
     worker and its channel are tested with a machine made up in memory, through which a USB stick
     comes and goes; the `main_thread` meta-test finds a read of the machine planted in the window.
     On a headless compositor the window lists this computer's drives, wide and narrow, and there
     the filesystem of `/home` was listed a second time beside "Home", which is fixed. The place
     page and the History view are only named so far, and nothing starts a test, so that closing the
     window during one is tested as rules without a window until task 6. The primary menu holds what
     works.
2. **(code) The demo mode.** The drives A to H of the brief and scripted runs behind the real
   interface, in development builds only, with the review controls of the prototype.
   - Done when: DW, plus each drive and each scripted run can be chosen from the command line and
     from the controls; a test fails if a demo string is not translatable; seeding the demo and its
     clean-up leave the data of the installed development build as they were, byte for byte.
     **Done** on 2026-11-08: all of it holds. The computers are made up in memory, the history is
     written by the recorder of `bench`, and the runs are made from the real schedules and played
     through `RunState::apply`; what they show has its page from tasks 5 to 8 on. The history is
     seeded with every kind of run, without notes and baselines, which are of M6. A test seeds and
     recovers in a process whose user directories are planted ones, with the folder of an
     interrupted test that the recovery would remove. Every text of the menu and of the refusals is
     looked up among the messages of the sources, with a planted one as the negative control. Nine
     states were looked at on a headless compositor, with data of a development build planted in the
     home, which stayed as they were. The controls "Other Programs Load the Processor", "Starting
     Fails" and "Window in Front" come with what they change, in tasks 5 and 6; the state "Failure ·
     Could not start" is there.
3. **(code) The demo's capture.** `podokes demo --capture DIR` and `make demo-capture`: a screenshot
   of every pair of the table below that is due, wide (1220 × 856) and narrow (400 × 820), light and
   dark, from the Devel Flatpak on a headless compositor. Each state names what has to be on the
   screen before its picture is taken: its own widget and, where a place is selected, the name of
   the place and the model of its drive.
   - Done when: DW, plus the manifest of the capture holds the window and the sidebar on each
     machine; two runs give files that are equal byte for byte; `--never-ready` fails and names the
     picture and its condition; and a test compares the manifest with the table, and fails for a
     pair that the table gives to another drive and for a missing one that is due. **Done** on
     2026-11-12: 52 pictures of 13 pairs; three captures in a row were equal byte for byte. The
     pictures were looked at, and showed three mistakes that are corrected: "History" was highlighted
     beside "The Drive Was Unplugged" and "No Drive Can Be Tested", because GTK selects the row that
     the focus falls on; two states put up right after each other wrote their histories into one
     directory at once; and what the demo writes was not always removed. The capture checks the first
     two from now on. The narrow picture of `window` shows the sidebar, and that of the laptop its
     only page, since a computer with one place has no sidebar.
4. **(code) The demo's headless check.** `make demo-check` drives the real application on a headless
   compositor: the section "Demo" leads the primary menu, another machine brings its own places and
   history, one job runs at a time, and the narrow window and the style change.
   - Done when: DW, plus `make demo-check` passes, and a wrong state planted in it fails. **Done** on
     2026-11-12: it passes in 2 s, and with the wrong state it fails and names the picture it did
     not find. It showed that a drive chosen in the menu "Drive" stopped the application for good,
     since the controls were changed while a change of them was being told; they are changed after
     it now. It also covers what the tests without a window could not: the switches "Other Programs
     Use the Drive" and that of the memory change the run that is played, and unplugging its drive
     ends it.
5. **(code) The place page.** The drive and its facts, the warnings before a start from two readings
   5 s apart, the estimate, the earlier results, the settings of the quick test and Start. The rows
   of the earlier results open a result from task 8 on.
   - Done when: DW, plus every warning of ui.md rule 24 and every refusal of the runner has its
     sentence on the page, in the demo mode and on a real place; the estimate comes from
     `bench::schedule`; the capture has the pairs of this task. **Done** on 2026-11-14: all of it
     holds. The page is a value made by one function and tested on every place of the demo, and
     each refusal of the runner is tested to stand on it with its sentence; those of the system share
     one that ends with the reason. On this
     computer `make demo-check` starts a test without a fio from the button and finds the reason on
     the page; the runs that write are in task 9. Start runs the real runner already, on a thread
     of its own, and the result is listed when it ends; what is shown meanwhile is task 6. The
     preferences have the settings of the quick test. The review control "Other Programs Load the
     Processor" is there. The drives of the demo had serial numbers too short to count as such, so
     that the results of one place were missing on the other places of the drive; they are longer
     now. The estimate for a drive that was not measured is provisional until task 9.
6. **(code) The quick test while it runs.** The runner on a worker, the live values at most four
   times a second, the steps, Stop, the failures, closing during a test, the notifications.
   - Done when: DW, plus nothing animates and nothing is written to the drive under test while a
     job runs; a stop, an unplug (error 5 from the fake fio, and a tree that loses the drive) and
     closing the window each end as ui.md says, simulated (the real ones are in task 9); after "Stop
     and Close" the application stays until the runner has returned, with a value measured and
     without one; the live updates are counted in a test and stay at four a second; the capture has
     the pairs of this task. **Done** on 2026-11-14: all of it holds. What the runner tells reaches
     the window in batches that are 250 ms apart, counted with a clock of the test, and the page is
     a value made from the events without GTK. `make demo-check` counts the frames of the window
     between two values, with a spinner as the control, and works the application on a made-up
     computer with the real runner and guard and a fio that follows a script: a stop, a stop
     followed by the question of closing with either answer, a drive that goes away with error 5,
     and a close with a value measured and without one, after which the record replays to the values
     shown and the run folder is gone. A test that ends shows how, without its values, until task 7.
     The length of a test on a drive that was not measured is provisional until task 9.
7. **(code) The answer.** The results table with every cell state of ui.md, trust, remarks, the
   file size and the limit, "fewer repeats" and "not verified" with the reason.
   - Done when: DW, plus each record of `bench/tests/testdata/records` is shown as its result in a
     test of the view models; every state appears in the demo mode; the capture has the pairs of
     this task. **Done** on 2026-11-14: all of it holds. The table and the answer are values made
     without GTK from the test and its state, and a test shows each of the 19 records through them.
     The capture has 704 pictures of 176 pairs, and the 240 of the pairs of tasks 3 and 5 did not
     change. The pictures showed values at different heights on Btrfs, a cell that moved its
     neighbour while it was measured, and the values of an opened row beside their columns; all
     three are corrected. When what Podokes needs is missing the answer says so; a refusal because
     of the place stands on its page.
8. **(code) History at its simplest.** The list by drive and the result dialog, from the records,
   without comparison or sharing; a damaged record and one that died are shown as such.
   - Done when: DW, plus the history lists the runs of M2's test data and of real runs, those of
     `podokes run` included, and a record cut at any line opens; the capture has the pairs of this
     task. **Done** on 2026-11-14: all of it holds but the runs on real drives, which are in task 9.
     The 19 records are listed and opened, each of them also cut after every line, with its end and
     without it, and there in the middle of the next line too. `make demo-check` runs the code of
     `podokes run` with a fio that follows a script, finds what it wrote in the history and compares
     the values of its dialog, and opens every result of the demo from its row. The capture has 736
     pictures of 184 pairs. Looking at a damaged sustained write showed a sentence made from the
     half of its seconds that was left, which said something else than the test had; it is left out
     now. Results of the same moment stood in the order of their folders, which is chance; they have
     one now.
9. **(devices) Real quick tests from the window.** A locally built bundle on both laptops, the USB
   stick, the hard disk, a loop image and a network share; screenshots wide and narrow, light and
   dark.
   - Done when: DW, plus the condition of the milestone below holds; plugging in the USB SSD adds
     its places within 2 s and unplugging removes them; with the real fio in the Devel Flatpak, a
     stop, the stick unplugged during a run, and the window closed during a run and during a stop
     each end as ui.md says; and the network share, open since M2, prints "not verified" with its
     reason in the window and in `podokes run`. **Done** on 2026-11-15: all of it holds. The quick
     tests ran from a bundle, started and read in the window: the stick in 6 min 13 s, the USB SSD
     on Btrfs and on NTFS, the hard disk in 4 min 37 s, laptop 1 (NVMe) and laptop 2 (SATA), both on
     battery with the warning, all of them verified; the loop image was not verified, being in a
     file that acts as a drive. The share from castor over NFS says "Not verified" because its files
     are on another computer, in the window and in `podokes run`; while its server refused the
     writing, its place was listed as "No access". A stop while reading was over in 2 s; one during
     small writes took the stick 15 s, in which fio waited for its last requests. The window closed
     during a run and during a stop left nothing behind. The stick, pulled out, ended its run as
     unplugged after 0.7 s with the values it had, and its folder was removed when it was back. The
     places of the USB SSD were there 0.3 s after they were mounted and 1.1 s after the drive was
     plugged in. These runs showed three defects, which are corrected. A drive that was ejected and
     then unplugged stayed in the sidebar, since the Flatpak hears only of mounts; the folder of
     udev is watched now, and it goes within 0.3 s. The estimates were too short: the assumed
     slowest drive got a smaller test file through a rounding, and a write counted 0.4 s where the
     stick needed 16 s for its last requests, which the estimate now takes from the earlier runs. On
     laptop 2 one of 40 repeats was shown as 0 MB/s and yet verified, which happens only when fio
     says that bytes took no time; such a read is measured again now. The record had gone with the
     laptop's data before it was looked at, and 40 further repeats did not show it, so this is
     concluded from the code and the cause in fio is not known. Pictures of the real runs were taken
     before, during and after them, light and wide, and on NTFS dark and narrow, and looked at; the
     maintainer has looked at those of the demo.

**The pairs of state and place that M3 shows.** The states are those of
[ui.md](ui.md#the-states-of-the-review-controls), with its rules for a state that needs another
drive: a pair that is not in the table does not exist, and asking the demo for it gives the place in
the last column. The task is the one that delivers the pair.

- The places: `a-home` and `a-steam` (A), `b`, `c`, `d`, `e`, `f-pool` and `f-share` (F), `folder`
  ("Projects", reached indirectly), `h` (the laptop), and `g-full`, `g-read-only`, `g-not-mounted`
  and `g-no-access` (G). `testable` stands for all but those of G.
- A state without a selected place is listed by machine: `desktop`, `laptop` and `none` (no drive
  that can be tested). "By its machine" gives the state on the machine of the place that was asked
  for; where a row leaves `none` out, `none` gives `desktop`.

| State | ID | Places or machines | Task | Any other place |
| --- | --- | --- | --- | --- |
| The window and its sidebar | `window` | `desktop`, `laptop` | M3.3 | by its machine |
| Reading the drives (2) | `loading` | `desktop`, `laptop`, `none` | M3.3 | by its machine |
| No drive can be tested (3) | `none` | `none` | M3.3 | `none` |
| A place that cannot be tested | `untestable` | `g-full`, `g-read-only`, `g-not-mounted`, `g-no-access` | M3.3 | `g-full` |
| Drive unplugged while selected (23) | `gone` | `c`, `d`, `e` | M3.3 | `d` |
| First start, nothing measured yet (1) | `first` | `testable` | M3.5 | `a-home` |
| Ready, with earlier results (4) | `ready` | `testable` but `f-share` | M3.5 | `a-home` |
| Ready, no earlier results for this drive (5) | `ready-new` | `testable` | M3.5 | `a-home` |
| Earlier results only from another place (6) | `ready-other` | `a-steam` | M3.5 | `a-steam` |
| Warnings before the start (7) | `warnings` | `testable` but `f-pool`, `f-share`, `folder` | M3.5 | `a-home` |
| A test file from last time was removed (8) | `leftover` | `testable` | M3.5 | `a-home` |
| Writing the test file (9) | `writing-file` | `testable` | M3.6 | `a-home` |
| Running (10) | `running` | `testable` | M3.6 | `a-home` |
| Stopping (11) | `stopping` | `testable` | M3.6 | `a-home` |
| Closing during a test (22) | `closing` | `testable` | M3.6 | `a-home` |
| Finished (12) | `finished` | `testable` | M3.7 | `a-home` |
| Finished, no baseline yet (14) | `no-baseline` | `a-steam`, `b`, `c`, `f-pool`, `f-share` | M3.7 | `b` |
| Values not from the drive (15) | `not-from-drive` | `a-home`, `a-steam`, `b`, `c`, `d`, `e`, `h` | M3.7 | `a-home` |
| Stopped by the user (16) | `stopped` | `testable` | M3.7 | `a-home` |
| Failure: drive unplugged (17) | `failed-unplugged` | `c`, `d`, `e` | M3.7 | `d` |
| Failure: drive became full (18) | `failed-full` | `testable` | M3.7 | `a-home` |
| Failure: read error (19) | `failed-read` | `testable` | M3.7 | `a-home` |
| Failure: write error (20) | `failed-write` | `testable` | M3.7 | `a-home` |
| Failure: could not start (21) | `failed-start` | `testable` | M3.7 | `a-home` |
| Drive plugged in while a result is shown (24) | `plugged` | `a-home` | M3.7 | `a-home` |
| History, empty (34) | `history-empty` | `desktop`, `laptop` | M3.8 | by its machine |
| History, a few runs (35) | `history` | `desktop`, `laptop` | M3.8 | by its machine |
| History, a damaged run and one that died | `history-damaged` | `desktop`, `laptop` | M3.8 | by its machine |
| History, a result opened (39) | `history-result` | `desktop`, `laptop` | M3.8 | by its machine |

- `window`, `untestable` and `history-damaged` are no states of the prototype's list: the first two
  are what its base and a drive G show, the third is of task 8.
- Values not from the drive, and the warning that other programs use it, need a drive whose counters
  are known, so the pool, the share and the folder reached indirectly are never in those states,
  though the prototype showed them. The share has no earlier results in the seeded history.
- **Deferred to M6**, with baselines and comparison: "Finished, compared with the baseline" (13) and
  the Compare states (40 to 46). Until then a finished test shows no comparison. Also in M6, as its
  tasks: hundreds of runs, a search and selecting in History (36 to 38), Share (47 to 50) and the
  dialogs (51 to 54). The states of block sizes (25 to 27) are in M4, those of the sustained write
  (28 to 33) in M5.

**Done when** `make demo-capture` shows every pair of the table above, wide and narrow, light and
dark, and a real quick test can be started, watched, stopped and read in the Devel Flatpak.

**By hand**: a quick test from a locally built bundle on both laptops, brought online; the USB SSD,
the stick and the hard disk plugged in, and the stick unplugged during a run; the share from castor
mounted below `/mnt`, for the check that M2 could not run; a look at the screenshots.

**Done** on 2026-11-15: all of it holds (tasks 1 to 9). Checked as a whole the same day: `make
verify`, `make check`, `make demo-check`, `make smoke-test`, `make demo-capture` with its 736
pictures of 184 pairs, which the maintainer looked at, and the six ignored tests with the real fio.
Checked again on 2026-11-21 before M4, at `e9db2d9`: these commands and `make flatpak-build-stable`
pass, `make demo-check` also fails with its planted error, and the 736 pictures are byte for byte
those that were there. None of 59 identifiers read from the development machine is in the tree or in
the history; those of the laptops and of castor were not at hand, so this does not cover them.

## M4: block sizes

- The start dialog, the run, the result with its sentence, graph and table; the Graph widget.

Planned on 2026-11-15, at the end of M3. `bench` runs and records block sizes since M2, and the run
page, the answer, the history and the demo of M3 know a kind of test, so the milestone adds what only
block sizes have. The Graph comes first, since the running test and the result both show it. DW
stands for the same checks as in M3.

1. **(code) The Graph widget.** One drawing for every curve, as ui.md describes it: the frame, the
   scale with its "nice" top, bands, lines, markers and rings, the readout under the pointer and the
   legend. It is a widget of its own, `PodokesGraph`, drawn with `GtkSnapshot`.
   - Its geometry (scale, ticks, points, the nearest one) is made without GTK from plain values, so
     that M5 adds its curve over time without a second widget. Nothing for M5 or M6 is built now.
   - A series can have gaps. A value known not to come from the drive is one: it has no part in the
     lines, the bands, the markers, the readout and the scale.
   - It draws again only when its value, its size, its style or the pointer changes, and its readout
     can be switched off.
   - Done when: DW, plus tests of the geometry cover no value, one size, one repeat and all 13
     sizes, wide and narrow, and an outlier from memory that changes neither the scale nor the rest;
     the lines differ by dash and marker, not by colour alone; the drawing has its summary as its
     label, keeps left to right in a right-to-left window, and follows light, dark and high contrast,
     which `make demo-check` looks at on a page of its own. **Done** on 2026-11-21: all of it holds.
     The check draws the graph in both widths, styles, directions and contrasts, compares the
     pictures, and counts the drawings: one for another graph or another size under the pointer, none
     for the same. The pictures were looked at, and showed a solid line that looked dashed in the
     legend, which is corrected. No page shows the graph until task 3.
2. **(code) The start.** The row "Block Sizes" of "More Tests" and its dialog, with the warnings,
   the estimate and the amount; "Run Again" starts at once. "Sustained Write" comes with M5.
   - The estimate and the amount come from the schedule of `bench`, not from the 6 GB of the
     prototype: with files of 1 GiB a test writes 8,455,716,864 bytes at most.
   - **A test runs only where it was started.** The dialog keeps the target it was opened for, the
     place with the identity of its filesystem, the device number, the root and the ID of its mount,
     and closes when that is no longer there. The worker compares the same target before it calls the
     runner, and the runner before it writes anything; a difference is `StartError::PlaceChanged`.
     This holds for every test and in `podokes run`: until now another filesystem mounted at the
     same path since was tested.
   - Done when: DW, plus the dialog shows each warning while it holds; the row cannot be used while
     a test runs or where the place cannot be tested; no test starts on another filesystem, folder or
     subvolume than the one that was shown, whoever notices the change first, and a refusal leaves
     nothing on the replacement; "Run Again" starts on a drive that was plugged in again; the state
     25, `blocks-start`, is in the demo and in the capture. **Done** on 2026-11-21: all of it holds.
     The tests put another filesystem, another device, another subvolume and a new mount of the same
     filesystem at the path, for a mount, a picked folder and the application's own storage: after
     the window has read it, before that, and between the worker and the runner. `make demo-check`
     does the first two with the dialog on the screen, and sees that a refusal leaves no lock, no list
     and no record. The capture has 776 pictures; those that changed are the pages of a place, which
     have "More Tests" now.
3. **(code) Block sizes while they run.** The header, the graph and the values, filled as the
   measurements finish, in the order of the schedule: all reads, then all writes (rule 27).
   - There is no readout while the test runs, so that the pointer cannot make the window draw.
   - Done when: DW, plus a size with fewer than three repeats says "{n} of 3" and the size measured
     now has the "now" style, from the first read on; the graph is drawn once for a finished
     measurement, and neither for a live speed nor for the pointer, which `make demo-check` counts,
     and nothing in it is animated; a stop and closing the window end as for the quick test; the state
     26, `blocks-running`, is in the demo and in the capture. **Done** on 2026-11-21: all of it holds.
     A test goes through a whole run on each of the ten places and finds the mark on every read and
     then on every write of all three rounds, and another graph after each of the 78 measurements and
     at no other time. `make demo-check` moves the pointer over the graph a hundred times a second:
     the window is not drawn for it, the graph is drawn once for each measurement that ends, and with
     the readout on, the control, it is drawn for the pointer. It stops and closes a test in round 2,
     which keeps its 31 repeats. The capture has 816 pictures, and none of the older ones changed.
     The review of task 2 left two notes, which are settled here: an open dialog keeps the warnings
     of its drive when another page comes up behind it, and `make demo-check` sees them come and go.
4. **(code) The result.** The sentence, the figures, the graph with its rings, and the values, on
   the page and in the dialog of the history, which shows only the table so far; the
   notification of block sizes.
   - One function of `bench` says what a test found, for the window and for `podokes run`: nothing,
     unless it finished, all 13 sizes have three repeats in both directions, no value is known not to
     come from the drive, and its record is not damaged. "Not verified" does not take it away.
   - A test that finished without an answer says so in its row and its notification, and with a value
     from memory the note of trust says why; "Verified." stands only when every value is confirmed.
   - Done when: DW, plus every record of block sizes in `bench/tests/testdata/records` is shown as
     its result in a test, also when it is cut after any line; the sentence, the figures, the rings
     and the bold sizes appear only by the rule above, and the same in the window and on the command
     line; a damaged record that has all its values names no full speed anywhere; on Btrfs the note
     names the folder it ran in (rule 28); stopped, failed and not verified results say so; the state
     27, `blocks-finished`, is in the demo and in the capture. **Done** on 2026-11-21: all of it holds.
     The end of a test has no toast in ui.md or in the application, for any test, so only the
     notification names the full speed. The capture has 856 pictures. Of the older ones only the four
     of the damaged history changed: its row says "Full speed not known" where it named a size.
     The review of task 3 left three small notes, which are settled here.
5. **(devices) Real block sizes from the window.** The SATA SSD of the development machine, the USB
   SSD on Btrfs, the stick and the hard disk, from a bundle; one stop and one close during a run, on
   the stick.
   - Done when: DW, plus the condition of the milestone below holds; the full speed the window names
     is the one that a separate script computes from `result.json`; the estimates before the start
     and after the first file are compared with the time taken; no run folder is left. **Done** on
     2026-11-21: all of it holds. The tests ran from a bundle, started and read in the window, and
     every value was verified. Full speed, reading and writing: 16 KiB on the SATA SSD, 32 and 64
     KiB on the USB SSD with Btrfs, 4 KiB on the hard disk, 512 KiB on the stick, each the same in
     the separate script. The estimate before the start, the one after the first file and the time
     taken: 2–4 min, 2 min 50 s and 2 min 14 s on the SATA SSD; 2–4 min, 2 min 50 s and 2 min 19 s
     on the USB SSD; 2–4 min, 3 min 40 s and 3 min 16 s on the hard disk; 3–4 min, 3 min 40 s and 6
     min 15 s on the stick. The last one was a defect, which is corrected: when the time of a write
     is over, eight requests still wait, and those of 16 MiB take such a stick 20 s. The estimate
     counts them now, and said "about 6 min" on the same stick 4 s after the start. Before the first
     test on a drive so slow the dialog still says 3–4 min, since the connection does not tell;
     after it, "About 6 min". A stop in round 1 was over in 3 s. The window closed while the stick
     wrote blocks of 16 MiB was gone after 19 s, when the last requests had ended. Neither left a
     file, and both runs are in the history as stopped, without a full speed. Pictures of the real
     runs were looked at, light and dark, each wide and narrow.

Baselines, comparing and sharing stay in M6, so the result has neither the notes about a baseline
nor "Compare With Baseline". "Compare · Block sizes, overlaid" (45) and "Share · Block sizes" (48)
are there too.

**The pairs of state and place that M4 adds**, in the form of the table of M3:

| State | ID | Places or machines | Task | Any other place |
| --- | --- | --- | --- | --- |
| Block Sizes, the start dialog (25) | `blocks-start` | `testable` | M4.2 | `a-home` |
| Block Sizes, running (26) | `blocks-running` | `testable` | M4.3 | `a-home` |
| Block Sizes, finished (27) | `blocks-finished` | `testable` | M4.4 | `a-home` |

**Done when** `make demo-capture` shows every pair of the table above, a real block-size test runs on
the development machine and on the stick, and M5 has its task list.

**By hand**: the USB SSD, the stick and the hard disk plugged in; a look at the screenshots.

**Done** on 2026-11-15: all of it holds (tasks 1 to 5), but for the maintainer's look at the
pictures. Checked as a whole the same day: `make verify`, `make check`, `make demo-check` with its
planted error, `make demo-capture` with its 856 pictures of 214 pairs, `scripts/demo-capture.sh
--never-ready`, `make smoke-test`, `make flatpak-build-stable` and the six ignored tests with the
real fio. Of the pictures of task 4 those of a place without earlier block sizes changed, whose
estimate is longer now. None of 102 identifiers read from the development machine and its drives is
in the tree or in the history.

Checked again on 2026-11-21, at `7278273`, before M5: `make verify`, `make check`, `make
demo-check`, the six ignored tests with the real fio, `make smoke-test`, `make flatpak-build-stable`
and `scripts/demo-capture.sh --never-ready` pass, and `make demo-capture` gives the same 856
pictures, byte for byte. 59 identifiers of the development machine are neither in the tree, nor in
any blob of the history, nor in a commit message; those of the laptops and of castor were not part
of this check.

## M5: the sustained write

- The start dialog with its limits, the live graph, the three endings, "Speed Every 10 Seconds".

Planned on 2026-11-21, at the end of M4. `bench` runs a sustained write and finds its drop since M2,
and the target of a start, the Graph, the run page, the answer and the history are there, so the
milestone adds the curve over time and what only this test has. DW stands for the same checks as in
M3.

**Settled before task 1**, on 2026-11-21. ui.md has the words (rules 28 to 31 and 39 to 43), and
[architecture.md](../architecture.md#a-sustained-write) what is recorded and how.

- **No sustained write without the drive's counters** (maintainer): a pool, a share, a folder
  reached through the system service. Whether they can be read is tried, by the reader of the
  places, by the runner before it plans, and once more just before each start of fio.
- **The test ends at one of three things**: a certain drop, the time, or the amount. More writing
  after a drop would only wear the drive.
- **The curve is made from the seconds**, live and in the history, not from the quarter seconds of
  `trace.csv`, which stays a file for others.
- **A gap in the counters is recorded**, and nothing is concluded across one that comes before the
  runner asks fio to stop.
- **Why the write ended is recorded** by the runner, from what fio and its guard say.
- **Records get format 2**, and so does `podokes run --json`. Those of format 1 are still read.
- **One function of `bench` says what a test found**, for the page, the dialog, the row, the
  notification and `podokes run`.
- **What the drive counted is of all programs**, and is never given as the test's own amount.
- **A real drop cannot be promised.** The stick at hand wrote 14.5 GB at 121 MB/s in M2 without one.
  It gets one long write. If it does not drop, the recorded curve of spike 5's stick shows the drop,
  and a real one stays open in the [gate for `1.0.0`](#gate-for-100).

1. **(code) The curve over time.** The Graph draws a second kind of value: the speed over time, as
   ui.md describes it, with its thin line and fill, the dashed box up to the limit, the shade and the
   two levels of a drop, and its readout.
   - The geometry is made without GTK, as for block sizes. A long run is thinned to 600 points, or
     300 when narrow, so that no dip or peak is lost. The readout under the pointer is made when it
     is shown.
   - Done when: DW, plus tests cover no sample, less than 10 s, four hours, a drop in the first 15 %
     and in the right 40 %; the drawing has its summary as its label and follows style, contrast and
     direction; the graph of block sizes is drawn as before. **Done** on 2026-11-28: all of it
     holds. Of four hours with a dip and a peak of one second each, both are among the 600 points,
     and among the 300. No two labels touch in three widths and three sizes of text, for drops from
     the start to the end. `make demo-check` looks at the curve in both widths, styles, directions
     and contrasts, and counts its drawings as those of block sizes. The pictures were looked at,
     and showed the line of a drop going through its own label in a narrow graph, which is
     corrected. The 856 pictures of the capture are unchanged. No page shows the curve until task 3.
2. **(code) The start.** The row "Sustained Write" and its dialog: the two limits, their notes, the
   estimate, and the button that names both. Before that, in `bench`: the refusal without counters,
   the gaps, the request to stop, the reason of the end and format 2, since a test that starts from
   the window has to leave a record of the new format.
   - The limits come from the schedule of `bench`, which keeps 10 % of the space free. The defaults
     are the settings, whose page in the Preferences comes with M6.
   - On FAT the test is refused, since the filesystem fills the file with zeros first, and so it is
     without counters and where less than 0.1 GB may be written: the row says so and cannot be used.
   - "Run Again" opens the dialog with the time and the amount of that test, lowered to today's
     limit.
   - Done when: DW, plus no amount can be started that is above the free space limit, also when the
     space shrank after the dialog opened; the wear note appears by its rule; the test runs only
     where it was started, as for block sizes; every ending is recorded as what it was, with a fake
     fio, also when fio ends by itself, is killed or reports an error in the moment it is asked to
     stop; a curve with a gap before that moment has no course, and the same curve without it has
     its drop; the records of format 1 in the test data load as before. **Done** on 2026-11-28: all
     of it holds. The endings, the gaps and the requests to stop are tested with the fake fio, and
     `make demo-check` types an amount and starts it in the window: it stays while the places are
     read again, the space that shrank before the start lowers it, and so does the runner with what
     it finds. The old check of `make smoke-test` was seen to fail with format 2 before it was
     changed. The capture has 904 pictures. Of the 856 older ones 234 changed, all of them with the
     page of a place, which has the new row. They were looked at: the very large write of the demo
     was 13 % of the stick, not 15 %, which is corrected.
3. **(code) While it runs.** The header with the time and what the drive has written, and the live
   graph.
   - Done when: DW, plus the page is drawn at most four times a second and the graph once a second,
     also after an hour, which `make demo-check` counts; the header names a drop once it is
     confirmed; the box ends at the limit that comes first; a gap is open in the curve while it
     lasts; a stop and closing the window end as for the other tests. **Done** on 2026-12-05: all of
     it holds. `make demo-check` tells the window an hour of a write, then 24 seconds more with their
     live speeds and a pointer over the graph: each is drawn once and nothing else is, also when the
     counters do not come back. With the readout on the graph follows the pointer, which is the
     control. A stop and a close with the fake fio leave a record with the seconds of the page. The
     demo now swings the seconds of a drive as far as its live speed, so the stick and the hard disk
     have the note on an uneven curve; the pictures showed that a drop in the first seconds got it
     too, so it waits for 30 s. The capture has 347 pictures. Of the 337 older ones 38 changed, all
     with a sustained write in their history, whose speeds follow the new swing.
4. **(code) The result.** The sentence for each ending, the three figures, the graph, "Speed Every 10
   Seconds" and the notes, on the page and in the dialog of the history, and the notification.
   - One function says what a test found, for the window, the history and `podokes run`. A damaged
     record, a value from memory or a gap before the request to stop names neither a drop nor its
     absence.
   - Done when: DW, plus every record of a sustained write in `bench/tests/testdata/records` is
     shown as its result, also when it is cut after any line; no sentence says that a drive does not
     slow down; a drop too late to confirm, an uneven curve and an amount lowered by the free space
     have their notes. **Done** on 2026-12-05: all of it holds. Writes made from the recorded curves
     give the same sentence on the page, in the dialog, in the row, in the notification, in the text
     and in `--json`, for each way they can end; a value from memory or a gap before the request
     takes it away from all of them, and the same write without it has it. Two records with a drop
     and without were cut after every line and in the middle of each. In `make demo-check` a fake
     fio writes as the stick of spike 5 did: the runner sees its drop and ends it after about 34 s,
     and the page, the history and the record agree. A list of four hours, 1,443 rows, is made in
     0.23 s when it is opened. That a short curve is not called uneven holds for results and
     `podokes run` too since here. The capture has 370 pictures. Of the 347 older ones 13 changed,
     all with a sustained write that ended at one of its limits in their history, whose row names
     that limit now. The notes and the open list are below the edge of the pictures, so they were
     looked at in taller ones.
5. **(devices) Real sustained writes from the window.** The stick, the SATA SSD, the USB SSD on Btrfs
   and the hard disk, from a bundle; one stop and one close during a run, on the stick.
   - The stick at hand has exFAT and ext4 now; the FAT stick shows the refusal.
   - The amount is typed before each start and read back from the button. It is the size of the
     file, so no run can write more: 60 GB for the long write on the stick, 5 GB each for its stop
     and its close, 60 GB on the SATA SSD, 30 GB on the USB SSD, 15 GB on the hard disk, 175 GB in
     all.
   - Done when: DW, plus the condition of the milestone below holds; the course and its numbers are
     exactly those that a separate script computes from the seconds of `journal.jsonl` up to the
     request to stop, and `trace.csv` gives the bytes of the same seconds within 1 %; no run folder
     is left. **Done** on 2026-12-07: all of it holds, but no real drive dropped. The tests ran from
     a bundle, started and read in the window, and every one was verified. No slowdown within 60 GB
     on the stick (9 min 30 s at 105 MB/s), within 2 minutes on the SATA SSD (57 GB at 472 MB/s) and
     on the hard disk (13 GB at 110 MB/s), and within 30 GB on the USB SSD with Btrfs (1 min 06 s at
     455 MB/s). A single second at 46 MB/s on the SATA SSD, whose median is 494, was not taken for a
     slowdown. A separate script finds the same course in all six records, and `trace.csv` gives
     0.25 to 0.31 % more than the seconds. The stop on the stick was over in 3 s; the window closed
     during a write was gone 4 s after Ctrl+W. Both runs are in the history as stopped, with "No
     slowdown until then". Podokes wrote 164 GB: 64 GB on the stick (60.0 in the long write, 2.1 in
     the one that was stopped, 2.0 in the one whose window was closed), 57 GB on the SATA SSD, 30 GB
     on the USB SSD and 13 GB on the hard disk. No run folder was left, and the same look found it
     on the stick and the two SSDs while their tests ran. The FAT stick refuses the test and says
     why. Pictures of the real runs were looked at, light and dark, each wide and narrow. They
     showed a defect, which is corrected: the dialog of a sustained write opened scrolled down to
     the list below its graph, which took the focus, so its sentence was out of sight. It now begins
     at its top, which `make demo-check` looks at.

**Fewer pictures**, settled with the maintainer on 2026-12-05, after task 2: four pictures of each
pair were 904, and nearly the same ones for most places. Every pair still has its picture, wide and
light, whose text is checked. Only one pair of each state, and three whose page is built in another
way, are taken narrow and dark too: 337 pictures then, and 4 for a new state with 1 for each further
place. What this can miss is a mistake that shows only narrow or dark in one of the other places.

**The pairs of state and place that M5 adds**, in the form of the table of M3. The states are 28 to
33 of [ui.md](ui.md#the-states-of-the-review-controls):

| State | ID | Places or machines | Task | Any other place |
| --- | --- | --- | --- | --- |
| Sustained Write, the start dialog (28) | `sustained-start` | `testable` but `f-pool`, `f-share`, `folder` | M5.2 | `b` |
| Sustained Write, a very large write (29) | `sustained-large` | `b`, `c`, `d`, `e`, `h` | M5.2 | `b` |
| Sustained Write, running (30) | `sustained-running` | `testable` but `f-pool`, `f-share`, `folder` | M5.3 | `b` |
| Sustained Write, a drop found (31) | `sustained-drop` | `a-steam`, `d`, `h` | M5.4 | `d` |
| Sustained Write, no slowdown (32) | `sustained-steady` | `a-home`, `b`, `c`, `e` | M5.4 | `b` |
| Sustained Write, stopped (33) | `sustained-stopped` | `testable` but `f-pool`, `f-share`, `folder` | M5.4 | `b` |

**Done when** `make demo-capture` shows every pair of the table above; the real writes of task 5
agree with the separate script; the SATA SSD shows no drop within its limit; the drop is shown by a
real drive, or by the recorded curve of spike 5's stick with the open point in the gate for `1.0.0`;
and M6 has its task list.

**By hand**: the stick, the USB SSD and the hard disk plugged in and mounted; a look at the
screenshots. No drive is formatted.

**Done** on 2026-12-07: all of it holds (tasks 1 to 5), but for the maintainer's look at the
pictures. The stick was the drive that could drop, and did not within 60 GB, so the drop is shown by
the recorded curve of spike 5's stick, and a real one stays open in the [gate for
`1.0.0`](#gate-for-100). Checked as a whole the same day: `make verify`, `make check`, `make
meson-test`, `make demo-check` with its planted error, `make demo-capture` with its 370 pictures,
`scripts/demo-capture.sh --never-ready`, `make smoke-test`, `make flatpak-build-stable` and the six
ignored tests with the real fio. The pictures are those of task 4, byte for byte. None of 163
identifiers read from the development machine and its drives is in the tree, in any object of the
history or in a commit message.

**Checked again** on 2026-12-07, before M6, at `7156a8a`: `make verify`, `make check`, `make
demo-check`, the six ignored tests with the real fio, `make smoke-test`, `make flatpak-build-stable`
and `scripts/demo-capture.sh --never-ready` pass, and `make demo-capture` gives the 370 pictures
that were there, byte for byte. Of 114 identifiers of the development machine no serial number, UUID
or name is in any object of the history; the only two hits are PCI addresses that USB root hubs give
as their "serial".

## M6: comparison, sharing and the rest of History

- History in full: search, filter, selection, deleting with Undo, notes, baselines, retention.
- Comparisons of quick tests, block sizes and sustained writes.
- Sharing: the result card, the forum text, JSON and CSV through the file chooser portal.
- Preferences, the support report, the shortcuts and About dialogs.
- The rest of the command line: `places`, `history`, `export`, `report`.

Planned on 2026-12-07, at the end of M5. Every test has its page, its result and its record, so the
milestone adds what is done with results afterwards. What belongs to a result but is not measured,
its note and whether it is a baseline, comes first, since the history, the comparison and sharing
all show it. DW stands for the same checks as in M3.

**Settled before task 1**, on 2026-12-07. The rules are in [ui.md](ui.md#decisions-on-the-gaps) (32
to 37 and 44, and the sections "In the application (M6)") and in
[architecture.md](../architecture.md#notes-baselines-and-deleting):

- Nothing changes the history while a test runs, and a lock excludes the two. (maintainer)
- A shared result has the model of a real drive, as the drive reports it, and the note only when it
  was asked for. Nothing else in it is a text of others. (maintainer)
- A shared result names fio and its version, as fio's licence asks: "Measured with fio 3.43".
  (Design, round 5 of the prototype)
- The support report is an archive, and has no output of fio, which is not kept.
- The rule for "faster" and "slower" in quick tests is that of spike 4. Curves get no verdict.
- Task 9 makes ten quick tests on the SATA SSD, with at most 120 GB written by Podokes. (maintainer)

1. **(code) Notes, baselines and deleting.** `history.json` holds the notes and the baselines, one
   baseline for each place and kind of test, beside the records, which stay as they are. Deleting
   takes a record away and can be undone; retention spares the baselines.
   - Decided: `history.lock` excludes a test and a change; a deletion is a rename into a folder of
     its own; `clearing.json` alone says that "Clear History" goes on, and the records it lists are
     gone for every reader; "Keep Results" deletes only when it is certain which results are
     baselines.
   - Done when: DW, plus a file that is damaged, missing or of a newer version loses no record; two
     instances, or `podokes run` beside the window, lose no note; an undone deletion gives the same
     bytes back; a crash after any step of a deletion, an undo or a clearing leaves every record
     whole or gone, with its marks;
     nothing of it reads or writes on the GTK main thread. **Done** on 2026-12-08: all of it holds.
     Each change dies at every point it passes, once for each time it passes it, and the next start
     leaves each result whole or gone. An error in the middle of a deletion or an undo deletes
     nothing either. A clearing that dies there, a newer result that is marked, and any number of
     starts keep the newer one with its marks. A record that is cleared or deleted while it is read
     is not given; without the second look that fails. Two processes write 200 notes at once and
     lose none; a test in another process keeps every change out, and a writer that hangs refuses
     the start after 5 s. With the lock taken out of the test those fail. The window finishes at its
     start, and after a test, what was cut off or refused; it shows nothing of the notes and
     baselines yet. `podokes run` that is refused for a writer ends with status 4.
2. **(code) The History page in full.** The search, the filter by drive, the selection and its
   actions, Undo, and "Clear History".
   - Done when: DW, plus hundreds of results open and are searched without a blocked main thread, in
     a list that makes only the rows it shows; the focus stays where it was when results come or go;
     the states 36, 37 and 38 are in the capture. **Done** on 2026-12-09: all of it holds. In `make
     demo-check` 1,000 results are read and searched, and the window never fails to answer for more
     than 50 ms; every match is listed, with fewer than 300 rows made. What is known is not read
     again: a look compares the time and the size of the files of each record. The list gets 25
     lines a frame, since GTK makes 200 rows at once for a new list, which held the window for 100
     ms. A result that is deleted above the row with the focus, and undone, leaves the focus and the
     place of that row. Undo, a deletion that is refused, one made elsewhere and an undo after a
     clearing are checked in the window. "Clear History" works and is tested, but its row is in the
     Preferences of task 7. "Compare" stays insensitive until task 4. The capture has 384 pictures,
     14 more than before. They showed three defects, which are corrected: the header bar of a
     selection was too wide for a narrow window; results that came in above the first one were out
     of sight; and the description of a drive was bold.
   - Decided: a list view with sections over spliced objects; what was read of a record that has
     ended is kept in memory.
3. **(code) What a result has beside its values.** The note, the menu and the baseline, in the
   dialog and on the page of a test that has ended: the difference to the baseline, "Mark as
   Baseline", and "Run Again" from the dialog.
   - Done when: DW, plus only a whole and undamaged test can be a baseline; a difference is told
     only between values that were measured in the same way, and never of one that did not come from
     the drive; the states 13 and 14 are in the capture. **Done** on 2026-12-09: all of it holds. Each
     reason why two tests cannot be compared has a test with a control that differs in that alone,
     and the pairs of spike 4 give what the spike found. In `make demo-check` a note is typed while
     the lock of the history is held: the dialog, and the window behind it, stay with the text until
     the lock is free or the user discards it. A result that is deleted elsewhere closes its dialog,
     unless it has a draft. A mark from the page and one from the dialog give the same file. "Run
     Again" uses the settings of the run and asks before a sustained write. A window with an open
     dialog closes that alone, so quitting needs a second click; that is how libadwaita has it. The
     tests that end in the demo have records now. The capture has 391 pictures. "Compare With
     Baseline" is shown and stays insensitive until task 4.
   - Decided: a draft of a note is never dropped silently; the function that compares two records is
     made here, since the note on the answer needs it.
4. **(code) Comparing quick tests.** The dialog, its reference, the table and the verdicts.
   - Done when: DW, plus the verdicts come from one function of `bench`, whose tests have the pairs
     of runs of the research; tests that cannot be compared say why; the states 40 to 44 are in the
     capture. **Done** on 2026-12-09: all of it holds. A test compares every pair of the seeded quick
     tests with what the function of task 3 says of it, in both directions and with each as the
     reference; the pairs have all four outcomes. In `make demo-check` the dialog opens from a
     selection, from a result and from the page of a test; its reference and its direction are
     changed; a note that is changed and a result that is deleted behind it reach it. The capture has
     411 pictures, 20 more than before. They showed two defects, which are corrected: the table had
     an empty area below its last row, since a scrolled window is as high as wrapped text at its
     narrowest, and the icon of a verdict was between the two lines of its text. "Compare" and
     "Compare With Baseline" stayed insensitive for curves until task 5.
5. **(code) Comparing curves.** Block sizes and sustained writes, overlaid by the Graph, with the
   values as text.
   - Done when: DW, plus the lines differ by more than their colour; no text calls one of them
     faster; the gap of one run hides nothing of another; the states 45 and 46 are in the capture.
     **Done** on 2026-12-09: all of it holds. The four looks differ in their dashes and in the shape
     of their markers; `make demo-check` draws a sample of each in both styles and contrasts and
     compares where something is drawn, whatever its colour. A test reads every text of the
     overlays of the seeded runs and finds neither "faster" nor "slower" beside the line that says
     so. A run beside one with a gap is drawn as alone; the one whose bytes are not known ends at its
     gap and says why. The seconds after the request to stop are left out, also when a gap had begun
     before it. Up to four curves can be compared, and the button says so beyond that. The capture
     has 419 pictures, eight more than before. They showed that the dialog of sustained writes opened
     at its table instead of at its top, which is corrected and checked.
6. **(code) Sharing.** The result card as a picture, light and dark, the text for forums, and JSON
   and CSV through the file chooser portal.
   - Done when: DW, plus a test looks for the serial number, the names of the computer and of the
     user, the folder paths and the name of the place in every form, and finds none; the note is
     there only when it was asked for; what was not verified says so in each, and each names fio;
     the states 47 to 50 and 55 are in the capture. **Done** on 2026-12-09: all of it holds. Private
     names are planted in every field of a record that can have one, and none is in the card, the
     text, JSON or CSV; nor do the 19 records of real drives give away their place, serial hash or
     ID. On this machine and in its Flatpak nothing that a model is compared with is unreadable, so
     the models are shared. `make demo-check` looks at the texts of each card, also a third longer
     and mirrored, and finds none that touches another; what is copied and saved is what is shown,
     and nothing is saved while a test runs. JSON gives a time in seconds and nanoseconds, as
     `podokes run` does. The capture has 441 pictures, 22 more than before. They showed that the
     dialog stayed as high as the image when another part was opened, which is corrected and
     checked.
   - Decided: one value filled field by field is all that is shared, and the model is left out when
     a private name is in it or could not be looked for.
7. **(code) Preferences, the support report, the shortcuts and About.** The groups of the
   Preferences that are missing, the report and where it is offered, and the licence of fio in the
   About dialog.
   - Done when: DW, plus every setting takes effect without a restart; the same test as for sharing
     finds nothing private in the report; the states 51 to 54 are in the capture. **Done** on
     2026-12-09: all of it holds. A report of this computer has 209 files and 22 kB; none of the 79
     serial numbers, UUIDs, labels and names of the computer, its user and its places is in it. The
     recording kept the names of the places at first, which the dialog says are left out: they are
     hidden in the reports now. `make demo-check` opens each dialog, chooses a period, clears the
     history and saves a report, also around a test. It showed that the report opened late, over what
     had been opened meanwhile, and that "Clear History…" could be pressed during a test; both are
     corrected. The capture has 457 pictures, 16 more than before.
   - Decided: the report is adapted from Cautes, with `tar` and `flate2`.
8. **(code) The rest of the command line.** `places`, `history`, `export` and `report`, which use
   what the window uses.
   - Done when: DW, plus the text and the files are those of the window, byte for byte; each command
     works in the Flatpak without a display. **Done** on 2026-12-18: all of it holds. `make demo-check`
     compares what is printed with what the dialog shows and saves, and a test does so for the 19
     records of real drives; the reasons of `places` are compared with the pages of all places of the
     demo. `make smoke-test` runs the four commands on the record of its own test, without a display,
     and once with a data directory that is read-only. A report made on this computer has none of its
     serial numbers, UUIDs and names.
9. **(devices) Real results.** A run recorded by the command line is opened, noted, compared and
   shared in the window, from a bundle, and the same drive is measured again and again to see how
   often two equal runs are called different.
   - Done when: DW, plus the condition of the milestone below holds, and M7 has its task list.
     **Done** on 2026-12-21: all of it holds. Ten quick tests with the usual settings ran on the
     SATA SSD, one minute apart, from the command line of the bundle. All ten finished whole and
     verified, and Podokes wrote 115.8 GB, of at most 120; the drive counted as much, and 343.7 GB
     read. No run folder was left. Each of the 45 pairs can be compared, and none of the 360
     comparisons is called different, in any of the eight rows, beside at most 0.8 % in [spike
     4](research/spikes/04-repeatability.md#the-rule). The same program calls all eight values of
     another drive slower. The rule needs both of its halves: the medians of random 4 KiB writes at
     depth 32 are more than 5 % apart in 6 of their 45 pairs, 7.8 % at most, and only their ranges,
     which overlap, keep these from being called different. All ten are of one evening, so tests of
     different days stay an open question, for M7. In the window of the bundle, with a copy of that
     history and the sustained writes of M5: a result of the command line was opened, noted, made
     the baseline and compared with another; it was saved as image, JSON and CSV through the file
     chooser portal and copied as text; it was deleted, and Undo gave the same bytes back, with its
     note and its mark; and the four long writes of M5 were laid over each other. A list of 79
     names, serial numbers and UUIDs of this computer finds nothing in what was shared or in the
     support report, and neither is the note there; the same list finds three in the record itself.
     The first save failed, but not because of Podokes: the check ran in a session of its own with
     another runtime directory, so the path that the portal gave did not exist in the sandbox. With
     that path there, every save worked. It showed a defect, which is corrected: a result of today
     was found by "today", but not by its date, which its dialog and the shared files give.

**The pairs of state and place that M6 adds**, in the form of the table of M3:

| State | ID | Places or machines | Task | Any other place |
| --- | --- | --- | --- | --- |
| History, hundreds of runs (36) | `history-many` | `desktop` | M6.2 | by its machine |
| History, a search with no results (37) | `history-search` | `desktop`, `laptop` | M6.2 | by its machine |
| History, selecting runs to compare (38) | `history-select` | `desktop`, `laptop` | M6.2 | by its machine |
| Finished, compared with the baseline (13) | `baseline` | `a-home`, `d`, `e`, `h` | M6.3 | `a-home` |
| Compare, nothing to compare (40) | `compare-nothing` | `a-home` | M6.4 | `a-home` |
| Compare, no meaningful difference (41) | `compare-same` | `a-home` | M6.4 | `a-home` |
| Compare, mixed results (42) | `compare-mixed` | `h` | M6.4 | `h` |
| Compare, three runs (43) | `compare-three` | `e` | M6.4 | `e` |
| Compare, not comparable (44) | `compare-unlike` | `d` | M6.4 | `d` |
| Compare, block sizes overlaid (45) | `compare-blocks` | `a-home` | M6.5 | `a-home` |
| Compare, sustained writes overlaid (46) | `compare-sustained` | `h` | M6.5 | `h` |
| Share, a quick test (47) | `share-quick` | `a-home` | M6.6 | `a-home` |
| Share, block sizes (48) | `share-blocks` | `a-home`, `h` | M6.6 | `a-home` |
| Share, a sustained write (49) | `share-sustained` | `d`, `h` | M6.6 | `d` |
| Share, text for forums (50) | `share-text` | `a-home` | M6.6 | `a-home` |
| Share, fio version missing (55) | `share-no-fio` | `a-home` | M6.6 | `a-home` |
| Preferences (51) | `preferences` | `desktop` | M6.7 | by its machine |
| Support report (52) | `report` | `desktop` | M6.7 | by its machine |
| Keyboard shortcuts (53) | `shortcuts` | `desktop` | M6.7 | by its machine |
| About (54) | `about` | `desktop` | M6.7 | by its machine |

The states 14 and 39 have their pairs since M3, and get what is new with task 3.

**Done when** every remaining state of ui.md can be shown in the demo mode, a run recorded by the
command line opens, compares and shares in the window, and nothing that is known to be private is in
what was shared, but a note that was asked for; the model is the text of the drive.

**By hand**: the partition of the SATA SSD mounted for task 9, with 30 GB free; a look at the
screenshots.

**Done** on 2026-12-21: all of it holds (tasks 1 to 9), but for the maintainer's look at the
pictures. Checked as a whole the same day: `make verify`, `make check`, `make meson-test`, `make
demo-check` with its planted error, `make demo-capture` with its 457 pictures,
`scripts/demo-capture.sh --never-ready`, `make smoke-test`, `make flatpak-build-stable` and the six
ignored tests with the real fio. Of 119 identifiers of the development machine and its drives, and
its name, no serial number, UUID or name is in the tree, in any object of the history or in a commit
message; the only two hits are PCI addresses that USB root hubs give as their "serial".

**Checked again** on 2026-12-24, before M7: the same checks pass, and `make demo-capture` gives the
same 457 pictures byte for byte. Since then the commits have new dates and signatures, which changed
documents only, and the application icon came in.

## M7: public, `0.9.0` and `1.0.0`

- **Going public**, once what a stranger sees and the release pipeline are made: every file and
  commit scanned for private data (the drive serial numbers are gone since M0), the repository made
  public, `main` protected, CI triggered by pushes and pull requests, with the jobs that only serve
  them and their `meta` tests.
- The release pipeline from GX52 and Cautes: `RELEASING.md`, `docs/internal/release.md`, GitHub
  releases with the Flatpak bundle; `0.9.0` released as soon as the repository is public.
- The documentation site and the pages for users, the README and the screenshots from the demo mode.
- The metainfo as Flathub's quality guidelines review it, whether or not a submission follows.
- The application icon, designed with the GNOME icon guidelines.
- An audit of the whole application against ui.md and the brief's states.

Planned on 2026-12-21, at the end of M6. The features are done, so the milestone adds none. What a
stranger sees comes first and is checked before it can be seen; then the release that brings the
first users; then what `1.0.0` promises them. DW stands for the same checks as in M3, and once the
repository is public for a green CI run of the pull request as well.

**Settled before task 1**, by the maintainer on 2026-12-25. The repository exists since then:
`leinardi/podokes`, private, with `main` pushed. A private repository gets no ruleset, so `main` is
not protected yet.

- **Two runs, with a plan each.** The tasks keep their numbers, but not their order: 1, 3 and 8 are
  the first run, while the repository is private; 2 and 4 are the way out, done by the maintainer;
  6, 7, 9 and 10 are the second run, planned after `0.9.0` and made as pull requests.
- **What starts by itself waits on a branch.** Every trigger but `workflow_dispatch`, and the release
  workflows, are made on `ci/public`, cut from `main` when the rest of the first run is done. It
  becomes the first pull request of the public repository, where minutes are free, and so proves
  itself. On `main` nothing starts CI while the repository is private.
- **Pull requests are reviewed by [ai-code-review](https://github.com/leinardi/ai-code-review)**, as
  in GX52 and Cautes. Its workflow is the one exception to the rule above: `pull_request_target` runs
  the version on `main`, so on `ci/public` it would miss the first pull request. It is on `main` with
  a condition that skips it while the repository is private.
- **CI by hand, and rarely**, within the cap of the [rules](#rules-for-every-code-task). The minutes
  are added up from `gh run view --json jobs`. A failure is reproduced and corrected locally first,
  and only the failed jobs run again. At the cap the work goes on without CI, and says so.
- **`main` is pushed where a task says so**, never with force. `ci/public` stays local until the
  repository is public. The first run changes neither the visibility nor the settings.
- **The history is not rewritten again.** The name "castor" is harmless and stays. The scan of task
  1 lists it as accepted, as it does the two PCI addresses that USB root hubs give as their serial.
- **Brand colours**, from the purple of the icon (`#9141ac`, `#813d9c`, `#613583`): light
  `#e5b8ee`, dark `#3d1a4f`. The body of the icon has a contrast of 3.5 : 1 and 2.4 : 1 on them, its
  side 4.0 : 1 and 2.1 : 1.
- **`0.9.0` goes to GitHub only.** Task 3 commits the marker `build-aux/flathub/first-submission`,
  which says that Flathub has no repository for the application, and sets `FLATHUB := none` in the
  Makefile before the fragments, so that `make release` needs no word more. Both stay until the
  decision on Flathub, in the second run, which brings `flathub.mk` and `flathub-release.sh`. That
  decision is "not now", for the reason given [below](#gate-for-100): both stay, and neither of the
  two files comes.
- **A `0.x` is a pre-release on GitHub**, so `releases/latest` finds nothing. The README and the
  documents link to `/releases`.
- **fio is named** in the README and the store listing as the engine that comes with Podokes. It is
  part of the application, not another product, and its licence asks to be named. No other is.

**Settled before the second run**, by the maintainer on 2026-12-26.

- **`1.0.0` goes to GitHub only.** The gate's condition on Flathub is answered with "not now", and
  the reason stands [there](#gate-for-100).
- **Two pull requests before the gate**: the audit (task 6) from `m7/audit`, and the documentation
  (task 7) from `m7/docs`, which is cut from it.
- **What the gate may write**: 116 GB on the SATA SSD of M6 task 9, 300 GB on the 990 PRO of a laptop
  for the drop, 40 GB on the USB SSD and a laptop, up to 20 GB on the development machine for its
  three tests, and up to 10 GB on the other laptop for a history made with `0.9.0`. The quick test
  of the published `1.0.0` writes 12 GB more on each laptop. No drive is formatted.
- **The gate is measured with the bundle of the dry run of `1.0.0`**, which has the corrections of
  the audit. There is no release in between.
- **One laptop stays on the published `0.9.0`** until `1.0.0` is out, so that the way of the users
  is the one that is tested.
- **The maintainer looks at the pictures of the demo as a contact sheet**, with one for each state.
  **Done** on 2027-01-01, those of M8 among them, and approved. One showed "No slowdown" above a
  curve that falls at its end. The demo had drawn the part of a second that was left as a whole one,
  which the runner never does, and a drop in the last seconds of a write got no note: now it does
  ([rule 30](ui.md#decisions-on-the-gaps)).
- **The gate and `1.0.0` wait for [M8](#m8-the-grid-of-a-quick-test)** (maintainer, 2027-01-01), so
  that the gate measures what is released.

1. **(code) Ready to be seen.** Everything that has to be right before the repository is public,
   made and checked while it is still private.
   - Dependabot's first pull requests are merged, and CI has run once, by hand, on both
     architectures. It is the first time that the bundled fio runs on a real aarch64 machine, with
     io_uring or libaio (M0 task 4b).
   - The scan of every reachable blob, path, commit message and identity, for the serial numbers,
     UUIDs and names of every computer and drive the project was tested on. The list is kept out of
     the repository; the scan has a control, a planted value that it finds.
   - The triggers of `ci.yaml` and of the warm-up, the jobs that only serve pull requests and the
     scheduled scan, from GX52 and Cautes. The `meta` tests that refuse every trigger until M7 now
     ask for the right ones.
   - The README is written, and `CONTRIBUTING.md` and `SECURITY.md` say what is true of a public
     repository. No badge shows something that does not exist.
   - Done when: DW, plus the scan finds nothing, and its control is found; each trigger that is
     missing or too many fails a `meta` test.
   - **Dependabot's pull requests**, done on 2026-12-25: #1 (actions), #6 (hooks, in place of #3) and
     #2 (`nix` 0.32 and `signal-hook` 0.4), each merged with a merge commit. Neither crate needed a
     change of the code: `pipe::register` of `signal-hook` now takes an `OwnedFd`, which the guard's
     sockets already give. The guard's tests, among them the one that kills its parent, the six
     ignored tests with the real fio, `make smoke-test` and `make flatpak-build-stable` pass with
     them. The new shellcheck refuses `cp -r`, so two scripts say `cp -R`. lychee is gone since #5,
     and with it the one hook that Dependabot could not update.
   - **The first runs of CI**, done on 2026-12-25: `ci-result` is green with the second.
     - `ubuntu-26.04-arm` serves a private repository. On it, as on x86-64, the bundled fio 3.43
       writes and reads directly with io_uring, in `meson test` and in the smoke test, whose
       `podokes run` gives a verified result. That was open since M0 task 4b.
     - The first run failed twice for reasons that no local check shows. The runner of a private
       repository on x86-64 has 1.5 GB free once the image is unpacked, too little for the Rust
       extension, so its preinstalled tools are removed first, which gives 7.0 GB; a public
       repository's runner has the room, as GX52's runs show. And one test made a move fail by its
       permissions, which do not stop root, as which CI tests; it now puts a directory in the way.
     - Minutes of the jobs, each rounded up as they are billed: 4 for the warm-up, 31 for the first
       run and 39 for the second, 74 of the 300. In the second: Flatpak on x86-64 14.6 and on
       aarch64 11.5, the SDK checks 6.8, the hooks 0.7, `meta` 0.6, `deny` 0.5, the audit 0.4 and
       `ci-result` 0.1.
   - **The README and the community files**, done on 2026-12-25. Every command of the README was run
     as it stands there, but for two things: the bundle was the Devel one of `make flatpak-bundle`,
     under the name and in the place of the release's, and `make meson-run` showed its window on a
     headless weston. The quick test on the command line gave a verified result.
     - `SECURITY.md` now names the two texts of a shared result that can hold anything, the drive's
       model and the note. `CONTRIBUTING.md` asked for too little: a C compiler, fio for the
       uninstalled build, cargo-deny for `make check` and the lowest versions were missing.
     - The documents were read once as a stranger reads them. What was wrong or only true of the
       start is corrected. What says that CI starts by hand changes on `ci/public`, with the
       triggers.
   - **The scan**, done on 2026-12-25 with `scripts/scan-private.sh`, but not for every computer: it
     finds nothing in the 106 commits, 2,004 blobs, 2,398 paths and 10 refs of that day. The list had
     24 serial numbers, 14 WWNs, 74 UUIDs, 60 MAC addresses, a machine ID and 2 names, of the
     development machine with its seven drives and of castor, which was read with `lsblk` and `ip`
     only.
     - **Both laptops were offline**, and the stick that says "DataTraveler 2.0" was not plugged in.
       Their values are not on the list. The maintainer accepted that risk on 2026-12-26: the
       repository can go public without a scan for them.
     - What stands in for it: every UUID, MAC address, WWN and number of 32 digits in the history was
       looked at once. They are the types of partitions, IDs of runs and made-up ones, and the serial
       numbers of the recordings are all redacted.
     - The control is in `meta/tests/scan_private.rs`: nine values, each planted in ten places. The
       five screenshots are pictures, which the scan does not look into; they show the demo.
   - **The triggers**, made on 2026-12-26 on `ci/public`, from GX52 and Cautes, with the jobs that
     serve pull requests alone. A pull request that changes no dependency skips the audit of the
     advisories, and nothing else is ever skipped.
     - The weekly scan also compares fio and libaio with the tags of their projects, since
       Dependabot knows no module of a manifest. Run here, it finds 3.43 and 0.3.113 to be the
       newest, and it fails on an older fio and on a version that does not exist.
     - `meta/tests/ci_wiring.rs` asks for exactly these triggers and refuses each one that is
       missing, one too many, and `pull_request_target`.
     - The step that freed the disk of a private repository's runner is gone. That the workflows run
       on these events is shown by the first pull request.
2. **Public.** The maintainer makes the repository public, after a look at what GitHub has: a mirror
   clone through the scan, the pull requests and the logs of all runs.
   - `main` is protected with `ci-result` as the check it asks for, private reports of
     vulnerabilities are on, and Dependabot runs.
   - The App `leinardi-ai-review-public` is installed on the repository, with its secrets
     `REVIEW_APP_PRIVATE_KEY` and `CLAUDE_CODE_OAUTH_TOKEN` and its variable `REVIEW_APP_CLIENT_ID`;
     `gh-leinardi-iac` allows `pull_request_target` for `ai-review.yaml` and requires the check
     `ai-code-review (main)`.
   - The first pull request is `ci/public`, with the triggers and the release pipeline.
   - Done when: a push and a pull request each have a green run on both architectures, and a direct
     push to `main` is refused. **Done** on 2026-12-26: all of it holds.
     - Before it, a mirror clone of what GitHub had, the texts of the six pull requests and the logs
       of all ten runs went through the scan. It found nothing but the home folders of GitHub's own
       runners.
     - `gh-leinardi-iac` made the repository public, with secret scanning and the protection of
       pushes. It needed a second apply for those two, by the design of its module.
     - The first pull request was #7. CI takes 6 minutes, on both architectures.
3. **(code) The release pipeline.** `release.sh`, `release-policy.sh` and the release workflows,
   `RELEASING.md` and `docs/internal/release.md`.
   - A release is a tag, a GitHub release and the Flatpak bundle of each architecture, built by CI
     from the tag. The version is set by hand until `1.0.0`.
   - Done when: DW, plus `make release-dry-run` says what a release would do and changes nothing;
     the version, the tag, the metainfo and the bundle agree, and each one that does not fails a
     test. The dry run needs the public repository, so the first run ends without it, and it comes
     before task 4. **Made** on 2026-12-26 on `ci/public`, but for the dry run:
     - In a disposable clone `make release-bump VERSION=0.9.0` changes its four files only, and the
       entry has the notes of `first.txt`. The policy takes 0.9.0 and refuses an empty version and
       2.0.0. The payload names libaio, fio and Podokes, and its manifest passes the linter.
     - 0.9.0 was built there as the gate does it, with `meson test` and the checks of fio. The
       linter of the repository reports only the screenshots, which nobody can fetch from a private
       repository.
     - `make smoke-test-stable` runs the smoke test on a bundle of the stable manifest. A bundle of
       the other ID is refused, by the script and in a test of it.
     - `make release` without `FLATHUB=none` stops before it asks GitHub anything, and `FLATHUB` is
       `none` in the `Makefile`.
     - What only the public repository could show, **done** on 2026-12-26: a push and a pull request
       start CI, the dry run of 0.9.0 passed on both architectures, and the linter finds the
       screenshots. The x86-64 bundle of the dry run passed the smoke test.
4. **(devices) `0.9.0`.** Released with the pipeline.
   - Done when: the bundle downloaded from the release installs on a computer that never had
     Podokes, runs a quick test there, and leaves no file behind.
   - Changed on 2026-12-26: the only two computers there are for it, the laptops, were used in the
     development, for the spikes and the recordings. So it is one of them, on which Podokes is not
     installed and has no data. (maintainer)
   - **Released** on 2026-12-26. The bundle that was downloaded from the release passes the smoke
     test on the development machine, with a verified quick test. The aarch64 one was tested by its
     build only.
     - CI on the merge of the bump failed, and later the gate on aarch64, both in one test of the
       runner whose fake fio could end before the fake clock had told a time. Nothing had been tagged,
       as intended, and re-runs finished the release. The test waits for the clock since #9.
     - The page of the release had only GitHub's list of pull requests. The notes of `first.txt` were
       put above it by hand.
   - **Done** on 2026-12-26, on both laptops instead of one. Neither had Podokes or data of it. The
     bundle came from the page of the release, and its checksum matched.
     - A full quick test was verified on each. Large files, many at once: 6,245 MB/s reading and
       3,532 MB/s writing on the Samsung 990 PRO 2TB, on battery, and 523 and 256 MB/s on the
       Micron 1100 SATA 512GB, on mains.
     - Each test wrote 12 GB and left no file behind. The window started and quit.
     - Not checked: how the window looked, and whether the command line showed its warning about the
       battery. The first is for the contact sheet, the second for the gate.
   - **A fault of CI**, corrected on 2026-12-26 with #10: on some of GitHub's runners the disk is a
     device-mapper volume over two NVMe drives. No counters say what such a place wrote, so Podokes
     refuses a sustained write there, which is right. The test with the real fio now expects it.
5. **(code) The icon.** The application icon, its symbolic form and the one of the Devel build, with
   the `gnome-app-icon` skill, in place of the three placeholders.
   - Done when: DW, plus the three are told apart at 16 pixels, on a light and on a dark background,
     and the maintainer has chosen the design. **In place** since 2026-12-25, ahead of its turn: the
     maintainer chose a drive with a wing in its dial, out of seven designs, and the wing alone for
     the symbolic icon. At 16 pixels the stripes of the Devel build and the single colour of the
     symbolic icon tell the three apart, on both backgrounds, though the wing itself is hardly
     recognised at that size, which the maintainer accepted. `make meson-test` and `make check`
     pass, and CI is green since #7. Still open: the rest of DW.
6. **(code) The audit.** Every rule and every state of [ui.md](ui.md) and of the brief is held
   against the application: the demo, the real window, a narrow one, the dark style, large text, the
   keyboard alone and a screen reader.
   - What differs is corrected, or ui.md says what was decided instead and why.
   - Every value that is marked provisional in ui.md or in the code is measured, or stays marked.
   - Done when: DW, plus a table names each rule and state with where it was seen, and none is open.
     **Done** on 2026-12-26, and merged on 2027-01-01 with #13, whose CI run is green: the
     [audit](audit.md) has the table, what changed for users and what could not be checked. At the
     wish of the maintainer it has a row for each rule, and the states together. `make demo-check`
     looks at the room of every text and at what a screen reader is told in every state, and at
     the keyboard alone in 24 main ones, and a fault planted in each fails. Two provisional values are
     settled; the others stay marked, each with its evidence.
7. **(code) The documentation.** The site from GX52's setup, with pages for users: what the three
   tests measure, what "verified" means and what it does not, what a test writes to the drive, how
   two results are compared, the command line, and what a shared result and a report hold.
   - The README and the site take their screenshots from the demo mode, by a command.
   - The home page has a short section on the name, as that of Cautes has: "Podokes is said
     /poˈdɔː.kɛːs/, "poh-DAW-kess". It is the ancient Greek *podōkēs* (ποδώκης), "swift-footed", which
     Homer calls Achilles." The README has the same reading.
   - Done when: DW, plus every command and every number on the pages is checked against the code,
     and the site is built without a warning and served by GitHub Pages. **Done** on 2027-01-01,
     with #14: the site is at <https://leinardi.github.io/podokes/>. Pages is set up in
     gh-leinardi-iac, as the other settings of the repository are.
     - Before the merge the home page was written anew, around the doubts of a reader, and the
       screenshots are taken in the dark style too. Nobody has tried it with the keyboard alone or
       with a screen reader yet.
     - `make docs-build` is strict and has no warning. The home page was looked at in light and dark
       at 1440, 768 and 390 pixels, the other pages at 1280 and 390, on a build for this computer.
     - The page of the command line has the help word for word. A test of the application holds the
       two together, not one of `meta/`, which cannot call the code that prints it.
     - Each command of that page was run from the build of this branch, small tests of the drive
       included, or refused for the reason the page gives. The commands that install a bundle are
       those of the laptop test of task 4; removing one was not tried.
     - The numbers come from the constants of the code and the dated measurements of the
       [research](research/README.md#the-tests).
8. **(code) The metainfo.** The description, the screenshots, the brand colours and the release
   notes, by Flathub's quality guidelines.
   - Done when: DW, plus `flatpak-builder-lint` passes on the manifest and on the built repository
     without an exception that is not explained, and each guideline is answered in a list. **Done**
     on 2026-12-25: the description, the colours, five screenshots with captions and the notes of the
     first release are there, and the list is in [release.md](release.md#the-store-listing). `make
     screenshots` takes the pictures from the demo; two runs give the same files byte for byte. The
     457 pictures of the review are those of the commit before; against those of 2026-12-24, 22
     differ, all of the shared card and of About, which show the icon that came in since. The linter
     passes on both manifests. On the built repository it reports two things, which end with task 4:
     the screenshots, which it cannot fetch from a private repository, and that there is no
     `<release>` before the first one.
9. **(devices) The gate.** After M8. The conditions below, each with its evidence, from the bundle
   of the dry run of `1.0.0`, on the development machine, a laptop and a USB drive.
   - Ten quick tests on the SATA SSD again, on another day than those of M6 task 9, and compared
     with them: whether two equal tests of different days are called different has been open since
     spike 4. They write up to 116 GB, which the maintainer approves first.
   - Done when: every condition of the gate has a dated result.
     **Done** on 2027-01-02: every condition holds, and the [results](#the-results) are below.
10. **`1.0.0`.** After M8. Released with the pipeline, once the gate is passed. From then on the version
    follows from the types of the commits.
    - Done when: the bundle of the release has passed task 4's check, on both laptops: as an upgrade
      from `0.9.0` on one, and from the bundle of the gate on the other.
      **Released** on 2027-01-02 from `d352e1e`, on GitHub only, and **done** on the same day.
    - The notes for users are in `first-stable.txt` (#21), which was found missing before the bump,
      and stand on the page of the release too.
    - The x86-64 bundle from the page of the release passes the smoke test on the development
      machine. The aarch64 one was tested by its build only.
    - **Laptop 2 went from `0.9.0` to `1.0.0`**, the path of the users (Flatpak commits `6e17d1d` and
      `d10075e`). Its 25 files of data were the same after it, with the note, the baseline and the
      stopped test. The exports as JSON and CSV are equal to those made with `0.9.0`; the text for
      forums has the short labels of M8 and nothing else new.
    - **Laptop 1 went from the bundle of the gate to `1.0.0`** (`6443810` and `d10075e`), with the
      same history and the same files.
    - A quick test was verified on each, on battery, and wrote 12 GB and left no file behind. Large
      files, many at once: 5,844 MB/s reading and 3,703 MB/s writing on the Samsung 990 PRO 2TB,
      beside 6,197 and 3,808 in the gate, and 538 and 513 MB/s on the Micron 1100 SATA 512GB, beside
      523 and 256 on mains on 2026-12-26. That drive writes at one of two speeds, as spike 4 found.

**By hand** (maintainer): the two laptops online and the USB drives plugged in, for the scan (task
1), the public repository, its settings and the App of the reviews (2), the choice of the icon (5),
the releases (4 and 10), GitHub Pages switched on (7), the laptop, the USB drive and a drive that
slows down in a sustained write (9), and the decision on Flathub (10), which is taken.

### Gate for `1.0.0`

- Every state of the brief is shown in the demo mode and has been looked at.
- Each test has run on the development machine, a laptop and a USB drive from the `0.9.0` bundle or
  a later one.
- No open bug report from `0.9.0` that a user of the quick test would meet.
- A crash during a test leaves no test file behind after the next start.
- A sustained write has found the drop of a real drive. Until one has, the drop is shown by recorded
  curves only (M5).
- fio's licence is installed and named in the About dialog.
- The decision on a Flathub submission is taken; if it is yes, the maintainer opens the submission.
  **Taken** on 2026-12-26: not now. Flathub's requirements refuse manifests with content that an AI
  generated or assisted with, and submissions that an AI tool opens. The marker `first-submission`
  and `FLATHUB := none` stay. If this changes, the maintainer writes that manifest and opens the
  submission.

#### The results

Measured on 2027-01-01 and 2027-01-02 with the x86-64 bundle of the dry run of `1.0.0` at `47ec8b5`
(run 53192195226, green on both architectures). Exceptions are named.

| Condition | Result | Evidence |
| --- | --- | --- |
| Every state shown and looked at | holds, 2027-01-01 | `make demo-capture`, the [audit](audit.md) and a sheet with one picture of each state, which the maintainer approved |
| Each test on the development machine, a laptop and a USB drive | holds, 2027-01-02 | the table below: every run verified, no test file left |
| No open bug report | holds, 2027-01-02 | GitHub has no open issue |
| A crash leaves no test file | holds, 2027-01-01 | the window and the command line as the next start, below |
| The drop of a real drive | holds, 2027-01-02 | the Samsung 990 PRO 2TB, below |
| fio's licence | holds, 2027-01-01 | `COPYING` and `MORAL-LICENSE` are in the bundle; the code of About names fio with its page (`src/window/menu_dialogs.rs`) |
| Flathub | taken, 2026-12-26 | not now, above |

| Computer and drive | Quick test | Block sizes | Sustained write |
| --- | --- | --- | --- |
| Development machine, SanDisk SATA SSD, ext4 | ten, with the Devel bundle of the same tree | 8.5 GB | 5 GiB |
| Development machine, USB SSD, Btrfs | 23.2 GB | 8.5 GB | 5 GiB |
| Laptop 1, Samsung 990 PRO 2TB, ext4, encrypted | 12 GB, on battery | 8.5 GB, on mains | 268 GB, on mains |

- **The drop.** With `--amount 279GiB --time 5m`, the 990 PRO fell after about 231 GB from 6,406 to
  1,543 MB/s. The test ended by itself after 61 s and 268 GB, once the drop was certain, as rule 40
  of [ui.md](ui.md) says. A separate script finds the fall at 231.1 GB in the samples that are taken
  four times a second, and Podokes says 230.8 GB.
- **The crash.** During a sustained write, `podokes` was killed with `SIGKILL`. The guard and fio
  were gone within 0.1 s, and the folder of the run, its files and its entry in `pending.json` were
  still there. The next start removed them: once that of the window, which said so, and once that of
  the command line.
- **Equal tests of different days.** The ten tests of M6 task 9, of 2026-12-21, are no longer in the
  history, so ten quick tests of 2027-01-01 were compared with ten of 2026-12-24, on the same SATA
  SSD.
  - Of the 800 values of the 100 pairs, 5 were called different, 0.6 %. All five are large files,
    many at once, writing, and all are of one new test, whose repeats were between 371 and 502 MB/s
    and which Podokes marked "varied a lot".
  - In 14 of the 50 new repeats that write was below 400 MB/s, in none of 2026-12-24. The counters
    show no writes of other programs, so the drive itself is the likely cause, which is not proven.
    Among the new tests 1 value of 360 was called different, among the old ones none.
  - In that one row it is 5 of 100, 5 %, beside at most 0.8 % in the worst row of spike 4, whose
    rounds were of one day. So other days do add differences. The rule stays as it is, because this
    difference was there: the drive was slower and less steady in that test.
  - None of the 400 measurements has the mark for other activity, so its limit marks nothing by
    mistake on a quiet SSD.
- **The upgrade on laptop 1**, from the published `0.9.0` to the bundle of the gate, kept the result
  of 2026-12-26. Its quick test on battery gave 6,197 MB/s reading and 3,808 MB/s writing for large
  files, many at once, against 6,245 and 3,532 then, also on battery.
- **The warning about the battery** was left open by task 4. The window shows it, as the maintainer
  saw on laptop 1. `podokes run` has no warnings before a start, so there was nothing to look for;
  whether it should have them is a question for after `1.0.0`.
- **Laptop 2** stays on the published `0.9.0` until `1.0.0` is out. It has a history for that
  upgrade: four results, among them a stopped test, with a note and a baseline. Their exports and
  the checksums of its data are kept outside the repository.
- **Not done**: nobody listened to the application with a screen reader. The maintainer skipped it
  on 2027-01-02. What a screen reader is told is checked by `make demo-check` only.

## M8: the grid of a quick test

- A second, optional view of a finished quick test: four rows, reading and writing, large numbers,
  each on a bar with one fixed scale.
- No setting is written to a drive while a test runs.

Planned on 2027-01-01, before tasks 9 and 10 of M7. People who come from Windows know disk
benchmarks as such a grid, and the quick test already measures exactly its eight values. What to
build is in [ui.md](ui.md#the-grid-of-a-quick-test), with the rules 45 to 50, from round 7 of the
prototype. Nothing in M8 changes what is measured, so it needs no drive. DW stands for the same
checks as in M7. The tasks are one pull request, from `m8/grid`, and its CI run is that of all.

**Settled before task 1**, on 2027-01-01. (maintainer)

- Details stays the default. The switch is in the head of the result, and the choice is remembered.
- The bar has one fixed scale, the same for every drive, row and direction.
- The grid has no value of its own: it is made from the cells of the table, without GTK.
- The short labels, such as `SEQ1M Q8T1`, are the same in the grid, the shared image and the text for
  forums. The shared image and the command line get no grid and no bars.
- The store listing and the site get one picture of the grid, `quick-test-grid`.

1. **(code) The documents.** This section, the part of ui.md with its rules and states, and the
   state in `AGENTS.md`.
   - Done when: DW, plus ui.md answers every case where the prototype is silent. **Done** on
     2027-01-01: all of it holds.
2. **(code) What the grid says, without GTK.** `src/result_grid.rs` makes the head, the rows, the
   tiles and the notes from the cells of the table, which get the speed as a number, the range of a
   value that varied, and all there is to know of the value of normal files.
   - Done when: DW, plus unit tests for each case of ui.md, each end of a test, each pair of trust of
     the two values on Btrfs, a limit that cuts the last repeat, and the scale; and the records of
     real drives give the same numbers, marks and sentences in the grid as in the table. **Done** on
     2027-01-01: all of it holds. The value of normal files now keeps its repeats and every mark, so
     the table and the grid derive its doubt from the same place. One thing changed in the table: on
     Btrfs, normal files that could not be checked say so too where the value of the drive came from
     memory, and a doubt that both values have stands once. The labels of the shared image and of the
     text for forums are the new ones. The views show the grid from task 4 on.
3. **(code) No setting is written during a test.** The file of the settings can be on the drive that
   is measured. One state of the settings is used by all; it is written at once without a test, and
   with one after its worker has returned. A test waits for writes that were made before its start.
   - Done when: DW, plus checks in the real window show that nothing is written meanwhile, that the
     start waits and that "Stop" and closing do not, and that a second process finds the choice.
     Each fails with its guard taken out. **Done** on 2027-01-01: all of it holds. Six guards were
     taken out, one at a time, and the check of each failed: no writing during a test, writing after
     it, the wait of the start, "Stop" ending that wait, the look at "Stop" after it, and the
     application staying until the drain returns.
4. **(code) The widgets and the switch.** The grid, its tile with the bar, the switch in the head of
   the answer and the setting `quick-result-view`, on the page and in the dialog of a result.
   - Done when: DW, plus the switch keeps the focus, "Done" still has it when a test ends, and the
     checks of task 3 switch the view too. **Done** on 2027-01-01: all of it holds. The accessibility
     bus gives the table, its rows, the heads of the rows and the cells; the heads of the columns are
     cells, as ui.md says. A number that is still typed when the Preferences close is taken, and the
     style of the image is not chosen where it is locked.
5. **(code) The demo and its checks.** The states 56 to 71, and checks of the switch, the choice,
   the bars and the screen reader, each with a planted fault.
   - Done when: DW, plus `make demo-capture` has the pairs below, each picture was looked at, all
     eight values of a complete test are visible without scrolling in the usual window, and of the
     older pictures only those with the switch, the short labels or "both values" changed. **Done**
     on 2027-01-01, with 69 new pictures, 526 in all, but for the last point: 54 older ones changed
     too, for the better. Looking at the new ones showed two faults that were there before, and one
     of the grid. An answer could open scrolled down to where "Done" was in the answer before, and
     so could the page when the sidebar folded, which also moved the focus: now an answer begins at
     its top, and the focus stays. A long remark in large text took room from the names, and the
     columns did not line up. `make demo-check` looks for all three, and a fault is planted in
     each part of the new check, in the switch by the keyboard and in a tile for a screen reader.
6. **(code) What users read.** The pages on the tests, on trust and on the history, the picture in
   the listing and on the site, and the audit with the new rules and states.
   - Done when: DW, plus `make docs-build` has no warning, and `make screenshots` twice gives the
     same files. **Done** on 2027-01-01: all of it holds. The pictures of the quick test have the
     switch now.

**The pairs of state and place that M8 adds**, in the form of the table of M3. `x` is the drive X of
the prototype, "Scratch", which only this state has; it is not among the `testable` ones.

| State | ID | Places or machines | Task | Any other place |
| --- | --- | --- | --- | --- |
| Grid, finished (56) | `grid-finished` | `a-home`, `h`, `folder` | M8.5 | `a-home` |
| Grid, a very fast drive (57) | `grid-fast` | `x` | M8.5 | `x` |
| Grid, a slow drive (58) | `grid-slow` | `d` | M8.5 | `d` |
| Grid, an older result (59) | `grid-history` | `desktop`, `laptop` | M8.5 | by its machine |
| Grid, compared with the baseline (60) | `grid-baseline` | `a-home` | M8.5 | `a-home` |
| Grid, marked values (61) | `grid-marks` | `a-home` | M8.5 | `a-home` |
| Grid, values not from the drive (62) | `grid-not-from-drive` | `a-home`, `c` | M8.5 | `a-home` |
| Grid, cannot be verified (63) | `grid-not-verified` | `f-pool`, `f-share` | M8.5 | `f-pool` |
| Grid, Btrfs (64) | `grid-btrfs` | `c` | M8.5 | `c` |
| Grid, reading only (65) | `grid-reading-only` | `a-home` | M8.5 | `a-home` |
| Grid, one workload (66) | `grid-one` | `a-home` | M8.5 | `a-home` |
| Grid, stopped with fewer repeats (67) | `grid-stopped` | `a-home` | M8.5 | `a-home` |
| Grid, stopped in the first round (68) | `grid-early` | `a-home` | M8.5 | `a-home` |
| Grid, failed, drive unplugged (69) | `grid-failed` | `d` | M8.5 | `d` |
| Grid chosen, a test runs (70) | `grid-running` | `a-home` | M8.5 | `a-home` |
| Grid chosen, a result of block sizes (71) | `grid-blocks` | `a-home` | M8.5 | `a-home` |

**By hand** (maintainer): a look at the pictures of the grid, done on 2027-01-01; the grid on a real
result in the Devel build; and the merge of the pull request, done on the same day with #18.

## After `1.0.0`

- ZFS pools verified through the drives udev names, with the permission for `/run/udev` of M1.
- Mixed read and write, and copy workloads with large or many small files.
- A file-based check of a stick's real capacity.
- Temperature during a run.

**Done** since:

- `podokes run` warns of the battery and of the power saver before a start, as the window does, which
  the gate left open. (2027-01-02)
- "Quit" in the primary menu, as in Cautes and GX52. (2027-01-02)
