# Research

Findings and decisions behind Podokes. Internal, not user documentation. Last updated 2026-12-25.

## Documents

| Document | Question | State |
| --- | --- | --- |
| [brainstorm](../../brainstorm.md) | What to build, what exists, does the folder portal work? | Done 2026-09-19 |
| [spike-plan.md](spike-plan.md) | What has to be known before the interface and the architecture? | Approved 2026-09-20 |
| [02-reference.md](02-reference.md) | What does Podokes take from Cautes and GX52? | Done 2026-10-04 |
| [Spike 1](spikes/01-fio-flatpak.md) | Does fio in a real Flatpak measure the same as outside? | Done |
| [Spike 2](spikes/02-fio-control.md) | Can the application drive fio reliably? | Done |
| [Spike 3](spikes/03-drive-behind-folder.md) | Which drive is behind a folder, and is the result real? | Done |
| [Spike 4](spikes/04-repeatability.md) | How repeatable is a result? | Done |
| [Spike 5](spikes/05-sustained-write.md) | Can the drop in a sustained write be found? | Done, with one real drop |

The brief for the designer of the interface is
[../design/interface-brief.md](../design/interface-brief.md). The tools behind the spikes are in
[`spikes/`](../../../spikes), one directory per spike. Their raw results are outside the repository,
in `~/.cache/podokes-spike` on the development machine.

## Decisions

Decided by the maintainer unless marked otherwise. "From spike N" means the spike's finding decided
it, with its evidence there.

### Project

- **Name** Podokes, application ID `com.leinardi.Podokes`. Final. (2026-10-03)
- **Licence** GPL-3.0-or-later. (2026-10-03)
- **Platforms**: x86-64 and aarch64; GNOME 50 or later. (2026-10-03)
- **Distribution**: Flatpak is the main channel, and the application stays easy for distributions
  to package. A Flathub submission is optional and decided later; if it happens, the maintainer
  opens the submission. Until then the manifests are maintained here, and every design choice
  respects Flathub's technical rules: minimal permissions, portals where they fit, an offline
  build. (2026-10-03)
- **Process**: the one of Cautes. Research and spikes, the interface brief, a prototype by a
  designer with the Adwaita design system, then the architecture and the roadmap, `ui.md` from the
  final prototype, and one planned milestone at a time up to `1.0.0`. (2026-10-03)
- **Reuse** from Cautes and GX52 wherever it fits, and the shared tooling of the sibling projects
  (make-common, rust-common). The shipped program has no git dependencies; only the `meta` tests
  use rust-common's `repo-meta`, in a workspace of their own. (2026-10-03)
- **Repository**: private at first, committed straight to `main` and reviewed with the ARL plugin.
  It goes public in M7 (task 2), when the features are done, with a first release, `0.9.0`; from
  then `main` is protected and every change is a pull request. Until then CI runs only when started
  by hand. (Changed 2026-10-10; first set as "public when CI is needed".)
- **Task lists**: the one of M2 is written at the end of M1, not with that of M1. (2026-10-24)
- **History**: rewritten on 2026-10-13, with the maintainer's approval, to remove the drive serial
  numbers in three early commits. A scan of every blob, path and commit message finds none; the
  files at `HEAD` did not change.
- **M0 is local**: no GitHub repository, no push, and CI written but not run. The aarch64 Flatpak is
  built on the development machine under emulation until the repository exists. GitHub's
  documentation lists `ubuntu-26.04-arm` for private repositories, paid from the included minutes;
  the first run confirms it. (2026-10-13)
- **Shared code at its releases**, as in GX52; the versions are in
  [shared-code.md](../shared-code.md). The `meta` tests are thin calls into `repo-meta`, and only
  the rules of Podokes are written here. (2026-10-13)
- **Dependabot** with the configuration of GX52, except the entry of its documentation site, which
  comes with ours in M7; it takes effect once the repository exists. (2026-10-13)
- **Releases**: M0 brings only the configuration and `make release-bump`, with versions raised by
  hand until `1.0.0`. The release workflows and the documentation site come in M7. (2026-10-13)
- **Going public** in two runs: what a stranger sees and the release pipeline are made while the
  repository is private; the audit, the site, the gate and `1.0.0` follow `0.9.0`. The triggers wait
  on the branch `ci/public`, and CI by hand has a cap. The points are in the
  [roadmap](../roadmap.md#m7-public-090-and-100). (2026-12-25)
- **The name "castor"**, a computer of the maintainer, is harmless and stays in the documents and the
  history, which is not rewritten again. (2026-12-25)
- **Links in the Markdown** are checked by a rule of markdownlint instead of lychee, whose tags
  Dependabot cannot read. (2026-12-25)
- **Pull requests are reviewed by ai-code-review**, the maintainer's own action, as in GX52 and
  Cautes. (2026-12-25)
- **`0.9.0` goes to GitHub only**, as a pre-release, as every `0.x`. (2026-12-25)
- **fio is named** in the README and the store listing: it is part of the application, and its licence
  asks for it. (2026-12-25)
- **No other product is named** in the application, its store listing or the design brief. The
  research may name them. (2026-10-03)

### Scope of the first version

- Quick test, block sizes, sustained write, history with baseline and comparison, verified results,
  hints on what holds a drive back, result card and export. (brainstorm, 2026-09-19)
- **A command line for users** at the level of Cautes: run, list drives, history, export, report.
  (2026-10-03)
- **No background mode and no tray icon.** Closing the window during a test asks whether to stop it.
  One notification when a run ends while the window is not in front. (2026-10-03)
- **Not in the first version**: drive health and SMART, fake-capacity checks, raw devices, scores
  and rankings, temperature, scheduled tests, mixed and copy workloads.

### Sandbox and access

- **Permissions**: `--filesystem=/media`, `/run/media` and `/mnt`. The home drive is tested in the
  application's own storage. The folder portal is a labelled fallback whose results are never
  compared with direct ones, since it distorts random and single-request results by up to 65 %.
  (brainstorm and spike 1)
- **No root and no helper.** `/sys` and `/proc/self/mountinfo` are enough to name the drive;
  UDisks2 is not used. (spike 3)
- **`--filesystem=/run/udev:ro`** joins the permissions, as in Cautes. `/sys` stays the base; udev
  adds the filesystem's UUID, for the identity of a place, the partition types, for "from Windows",
  and the labels of ZFS for later. Checked: the sandbox has no `/run/udev` without it. (2026-10-24)
- **`--filesystem=/sys/fs/btrfs:ro`** joins them too: the members of a Btrfs filesystem are listed
  only there, and the sandbox has no `/sys/fs`, so every Btrfs place would be "Cannot be verified"
  in the Flatpak. `/sys/fs:ro` would also show it when the module loads after the start, but opens
  much more. Checked: the folder is there with it, and the linter accepts it. (2026-10-24)
- **Places of a native build**: every real mount, with the exclusions listed in
  [architecture.md](../../architecture.md#which-mounts-are-places). (2026-10-24)
- **The full model of a SATA drive** comes from `device/vpd_pg89`, readable inside the sandbox too.
  Checked: "SanDisk SDSSDH32000G" where `model` says "SanDisk SDSSDH32". (2026-10-24)
- **Identity of a drive**: its model and a keyed hash of its serial number, HMAC-SHA-256 truncated
  to 128 bits, with a random key for each installation. The `machine` crate stores nothing.
  (2026-10-24)
- **castor is only read**: the static capture tool is copied into the runtime directory of the
  user's account there, run read-only, its redacted tree copied back, and both deleted. (2026-10-24)
- A drive mounted after the start is visible if its parent folder existed at the start; otherwise
  the application has to be restarted, and says so. (spike 1)

### fio

- **fio runs as a subprocess** with JSON output, bundled in the Flatpak with libaio. Distributions
  may use theirs: minimum 3.41, the oldest tested. (spikes 1 and 2)
- **Engine** io_uring, with libaio as the fallback where io_uring is blocked. (spike 1)
- **The application writes the test file itself**, with random data and direct writes, syncs it and
  uses it for one round only. fio never creates it. (spikes 2 and 4)
- The folder is checked before every job: it exists and is on the same device. (spike 2)
- **fio's licence** is the GPL, version 2 only: `COPYING` of the bundled 3.43 is version 2, and its
  `MORAL-LICENSE` says so in words. The latter also asks whoever publishes results to name fio and
  its version. (M0, 2026-10-18) So every shared result does: "Measured with fio 3.43", or "Measured
  with fio, version not recorded". (Design, 2026-12-07)
- **Live values come from the drive's counters, results from fio's JSON.** (spike 2)
- **Stop** is SIGTERM, then SIGKILL after 5 s, or after 2 s when the application is gone. fio must
  not outlive the application. (spike 2; 5 s instead of 2 s for a stop since M2, 2026-11-07: on a
  FAT stick that writes 6 MB/s, fio took 1.65 s to finish its 8 MiB of requests and answer)
- No `--refill_buffers`. A row that used 90 % of a processor core or more is marked as limited by
  the processor. (spike 2)

### Verified results

- A result is **verified** when at least 90 % of fio's bytes appear on the drive's counters, **not
  from the drive** below that, and **cannot be verified** when no physical drive is known: network
  shares, loop devices, ZFS in the first version, Btrfs over several drives. More bytes than fio's
  prove nothing. (spike 3)
- A loop device is never counted as a drive. (spike 3)
- **Btrfs**: the write rows run twice, in a folder without copy-on-write, which is the drive's
  result, and in a normal folder, which is what the user's files get. Both are shown; reads run
  once. (maintainer, 2026-09-26)

### The tests

- **Quick test**: five rounds, each with a new test file of 1 GiB and one run of every row. Within a
  round all reads come before the writes and random writes come last. Reads run for 3 s after 1 s
  of warm-up. A write run stops at its amount (512 MiB sequential, 128 MiB random at depth 32,
  32 MiB random at depth 1) or after 5 s, whichever comes first. About 12 GB written on a fast
  drive, 2 to 3 minutes. (spike 4; the time limit on writes from spike 5)
- **Writing the test file**: 8 threads, each with a generator of its own (xoshiro256++) and blocks
  of 1 MiB, into a file whose space is reserved. On the plain NVMe partition of the development
  machine, 1 GiB with the final sync, three rounds, MB/s: fio with depth 8 on a reserved file 3,387
  to 3,497 and on a new one 2,796 to 2,933; this writer 3,490 to 3,499 with 8 threads, 3,384 to
  3,414 with 4, and 2,346 to 2,500 with one, with blocks of 1 or 8 MiB. The slot limits that drive,
  so a faster one was not seen. A debug build writes at about 2,300. (M2, 2026-10-31)
- **The attribute against copy-on-write** is set with the `ioctl_setflags` of rustix, a safe call;
  `chattr` is not needed. (M2, 2026-10-31)
- **Inodes do not identify a folder on FAT and exFAT**, which number them anew at every mount. There
  the run ID in the marker does, or a folder on an unplugged stick would never be removed. Seen on
  an exFAT stick: 32884 before it was unplugged, 32997 after. (M2, 2026-10-31)
- **fio gets the test file as its standard input**, with `--filename=/proc/self/fd/0`. fio 3.41 of
  the distribution and the bundled 3.43 open such a path for direct I/O with io_uring and with
  libaio, in the Flatpak and outside; a file put under the old name gets nothing. (M2, 2026-11-02)
- **The guard of fio** is a program that Podokes starts for each job, simpler than the one of
  Cautes: one program, a stop by SIGTERM, and the outcome as its last line of standard error. fio
  3.41 and 3.43 end within a fraction of a second of a SIGTERM, with exit status 128 and a complete
  JSON after a line of text. A job stopped while it warms up reports the warm-up, with no latency.
  (M2, 2026-11-02)
- **Latency** is fio's total latency, not the completion latency: with libaio on Btrfs normal files
  the latter is 1.7 µs for requests of 3.9 ms. (M2, 2026-11-02)
- **A job takes longer than its schedule**: about 0.4 s to start and end, and with fio 3.43 a warm-up
  of 1 s lasts about 2 s. The measured time is 3 s in both versions. The estimates count both:
  without them, real quick tests on the stick and the hard disk took 10 to 40 s more than the longest
  estimate; with them, 11 of the 16 finished quick tests and block sizes of the test data
  (`bench/tests/testdata/records`) took between the two ends. Three on the hard disk took 2 to 3 s
  more than the longest, two while another program wrote and one with 64 MiB files. Two ended
  before the shortest, by 6 and 11 s: one whose first file was written slowly while another program
  wrote, and the block sizes on the hard disk. (M2, 2026-11-07)
- **A slow stick's last requests**: with 32 small writes at once on a USB 2.0 stick, fio ended 14 to
  18 s after the 5 s of the job, waiting for the kernel; its other writes and those of the other
  drives looked at ended within 2 s. The estimate takes that time from what was seen. (M3, 2026-11-15)
- **Slow drives**: the size of the test file follows the drive. While the first file is written,
  its size is set so that writing it takes about 15 s, rounded down to 64 MiB, 256 MiB or 1 GiB so
  that similar drives match more often, and every round uses that size. The aim is at most 10
  minutes for a quick test on the slowest drive. By the speeds measured, about 6 minutes on the USB
  stick and 4 on the hard disk; calculated, not yet run. A result names its file size and is
  compared only with results of the same size. (2026-10-03) Run on 2026-11-07: 4 min 2 s on a USB
  stick that writes 115 MB/s, 4 min 35 s on a hard disk; both chose 1 GiB. A smaller file changes
  the result: with 64 MiB files the stick's sequential reads spread over 23 %, and random writes
  of the hard disk rose from 1.5 to 2.3 MB/s, because the requests land closer together. 256 MiB and
  1 GiB agree within 1 to 3 %. (M2)
- **Podokes against spike 4's tool**: five pairs of rounds in turn on the SATA SSD of the
  development machine, the order swapped every time: every median of the quick test within 0.8 % of
  the tool's, and "no clear difference" by the rule below for all eight. Laptop 1 on mains gives the
  medians of spike 4 within its ranges. (M2, 2026-11-07)
- **On battery** laptop 1 measured large reads 7 % and reads one request at a time 32 % slower than
  on mains, minutes apart: the warning before a start is earned. Its two records went with the
  application's data; these figures come from what `podokes run --json` printed. (M2, 2026-11-07)
- **Thresholds on real drives** (ui.md rules 24 and 31), quick tests of three rounds while another
  program wrote or the processor was busy, M2, 2026-11-07, in `bench/tests/testdata/records` but
  for laptop 1:
  - A busy processor warns from 50 %: at 51 % the values moved by at most 4 %, at 100 % random
    reads at depth 32 fell 17 % and random writes 38 %. Kept.
  - Another program writing 10 MB/s cost the SATA SSD about 3 % and marked only the small jobs; at
    50 MB/s values fell 7 to 20 % and every one was marked. On the hard disk 5 MB/s cost the
    sequential values 5 to 7 %, through its seeks, and neither marked them nor warned: the 10 %
    of the job's bytes and the 10 MB/s before a start stay provisional for hard disks.
  - On a quiet machine "other activity" was right every time it appeared: a program of the
    computer had read about 100 MB/s from the drive, or written 17 MB during a job of 162 MB; the
    second changed nothing measurable.
  - "Varied a lot" (25 %) marked the writes of laptop 1, which vary, and none of the steady drives.
    Kept.
  - The sustained writes of the stick and the hard disk swing by 16 and 6 % around their level,
    below the 20 % for "uneven", and neither drops within 2 minutes. No uneven drive was at hand,
    so 20 % stays provisional.
- **A stop takes up to 5 s before SIGKILL**: fio on a FAT stick that writes 6 MB/s took 1.65 s to
  finish its 8 MiB of requests and give its answer. When the application is gone nobody reads the
  answer, and fio still gets 2 s. (M2, 2026-11-07)
- **An unplugged stick** ends the run within 4 s as "unplugged", keeps the values measured before,
  and leaves the folder on the list until the stick is back, when it is removed. (M2, 2026-11-07)
- **"Faster" or "slower"** only when the ranges of the two results do not overlap and their medians
  differ by more than 5 %. Otherwise "no meaningful difference". (spike 4)
- **Block sizes**: three rounds, each with a new test file; in each round all reads, 2 s for each
  size, then all writes, 128 MiB or 2 s for each size. The result is the median and the range per
  size. Comparisons overlay the curves and do not say "faster" or "slower", because no rule was
  tested for them. About 6 GB written and 2 to 3 minutes on a fast drive; calculated from spike 4.
  (2026-10-03) Eight requests wait at once, as in spike 4. (M2, 2026-10-30)
- **Free space**: every test, not only the sustained write, leaves at least 10 % of the free space.
  (M2, 2026-10-30)
- **Sustained write**: a drop is a level, the median over 10 s, below 70 % of the best level so far,
  held for at least 20 s, so the live view can name a drop only about 20 s after it began. Default
  limit: 2 minutes, at most 10 % of the drive's capacity, and never leaving less than 10 % of the
  free space; the user can raise both. The result names the limit that came first, "No slowdown
  within 2 minutes (55 GB)", never that the drive does not slow down. (spike 5; the limit from the
  prototype review, 2026-10-03, because 20 GB takes 6 s on a fast drive, too short for the rule)
  It ends once a drop is certain, since more writing would only wear the drive, and it is refused
  where the drive's counters cannot be read, because the speed over time comes from them. (maintainer,
  2026-11-21)
- **The limit of a run**, `--limit <size>,<time>` of `podokes run`, is a budget for the whole run.
  (maintainer, 2026-10-29)
  - The size counts every byte the run writes, the application's test files and fio's writes
    together. The time goes from the first write of the run, preparation included, to the end of its
    last job. The run ends at whichever comes first, or at the test's own limits: a limit never
    lengthens a test.
  - No request is submitted that would pass the size, and none after the deadline. A step that would
    get less than 1 s, or less than one block to write, is not started, and the run ends as "limit
    reached".
  - Reads keep their amounts; only the time bounds them.
  - At the deadline a stop is asked for. A request already in the drive ends when the drive lets it,
    so the end may come later, and is then reported as "ended N s after the limit".
  - Whether the size was kept is judged by the run's own count: what the application wrote and the
    write bytes of fio's JSON. If the JSON of a job is missing or incomplete, that is inconclusive,
    never a pass. The drive's counters are reported apart, because they hold other programs' writes
    too.
- **The check of the sustained write on the internal drive** (M2, task 7) runs with
  `--limit 4GiB,30s` instead of the full 2 minutes. The evidence for a slowdown comes from the full
  runs on the stick and the hard disk. (maintainer, 2026-10-29)
- **Stopped tests** keep the values of finished repeats, labelled with their number ("3 of 5
  repeats"). Such values are never compared and cannot be a baseline. (2026-10-03)
- **Numbers**: whole MB/s from 100 up, one decimal from 1 to 100, two significant digits below 1.
  (2026-10-03)
- **A drive plugged in** is selected only when a place is shown, nothing runs and no dialog is
  open; otherwise a toast offers it. **Time estimates** may use facts such as the link speed, are
  labelled as estimates and are refined during the run. (prototype review, 2026-10-03)
- **Baselines**: one per place and kind of test, and only a complete run qualifies. (prototype
  review, 2026-10-03)
- **Block sizes, full speed**: the smallest size that reaches 90 % of the highest median. A
  definition, not measured. (prototype review, 2026-10-03)
- **Sharing** leaves the note out unless the user includes it. **The support report** includes the
  last five results, without notes, as Cautes does. (prototype review, 2026-10-03)
- **A shared result has the model of a real drive**, as the drive reports it, once it was compared
  with every private name that is known. A name that nobody knows any more is not found, and the
  dialog promises no more than that. (maintainer, 2026-12-07)
- **Nothing changes the history while a test runs**: no note, no mark, no deletion and no saved file.
  Looking, comparing and copying work. (maintainer, 2026-12-07)
- **Other activity**: what the drive's counters show beyond the test's own bytes is recorded, and a
  run with much of it is marked. (spike 4) The warm-up of a read is on the counters and not in fio's
  bytes, so taken literally every read of an idle computer would be marked. Up to twice the job's
  speed is allowed for the time outside the measurement. That marks none of the 372 jobs of spike
  4's second series, on idle laptops, and 12 of the 407 of its first, where updates are known as the
  cause on laptop 1 only. A write needs no allowance: on ext4, Btrfs with and
  without copy-on-write, NTFS and exFAT the drive counted 100 % of it. (M2, 2026-11-02)
- **Btrfs frees space late.** After a file of 2 GiB was removed, `statfs` still counted it as used
  1 s later, and as free after `syncfs`. ext4 and NTFS say so at once. (M2, 2026-11-05)
- **The file of a sustained write is reserved, not written.** For 2 GiB, `fallocate` moved 0.1 to
  0.2 MB on ext4, Btrfs and NTFS. exFAT has no `fallocate`; giving the file its length moved
  nothing, and fio's bytes then reached the drive one to one. On FAT, giving a
  file of 256 MiB its length, with `fallocate` or without, made the kernel write 269 MB of zeros,
  50 s on the stick at hand, so a sustained write would start on a drive that has just written all
  of it. It is refused there. (M2, 2026-11-07)
- **A test file on FAT was written twice** by the first version of the writer, for the same reason:
  268 MB on the drive for 134 MB. With the space reserved but not the length, and one thread that
  writes in order, it is one to one, and took 22 s instead of 59 s. (M2, 2026-11-07)
- **A warm-up is no proof.** Its bytes, by the job's speed, are taken off the counters before the
  90 % check, or a read of 3 s after 1 s of warm-up could come from memory by half and pass. All
  direct reads of spike 4 still pass. (M2, 2026-11-02)
- **An uneven curve** swings by more than 20 % around its level, *provisional*: 30 %, the first
  proposal, would miss the hard disk of spike 5. (M2, 2026-11-02)

## Interface

Designed as an interactive prototype from the [brief](../design/interface-brief.md), with the
Adwaita design system and the structure of the prototype of Cautes, reviewed in three rounds on
2026-10-03 and exported to [`art/prototype`](../../../art/prototype). What the review settled
beyond the brief and the decisions above:

- **Structure**: a sidebar of places in three groups (This Computer, Plugged In, Other Storage),
  with History as its first row and "Another Folder…" as its last. Places that cannot be tested are
  listed with their reason. With only one place there is no sidebar.
- **The place page** asks "How Fast Is This Drive?" with one button, the time and the amount it
  writes, and no confirmation. Block Sizes and Sustained Write start from a short dialog. A test
  takes the place of the page while it runs and when it ends, as in Cautes.
- **The answer of a quick test** is large files, many requests at once, reading and writing, with
  their ranges; all four workloads are in the table. Each value has a strip with every repeat on a
  scale relative to its median. No score, no colour for good or bad.
- **The live graph of a quick test** starts over at each workload, shows its highest value, and
  disappears when the test ends; the speed traces stay in the saved run.
- **"Not from the drive"** is struck through wherever the value appears. ZFS pools and network
  shares are "Not verified" throughout.
- **Block sizes** answer with a sentence: the smallest size reaching 90 % of the highest median.
- **Results** open in a dialog with a note, Share, Run Again, Mark as Baseline, Compare With
  Baseline and Delete. Deleting offers Undo instead of asking first; Clear History asks.
- **Comparisons** of quick tests have a column per run against a reference that can be changed;
  block sizes and sustained writes are overlaid curves, the latter against the amount written, with
  their values as text.
- **Sharing** is one dialog with Image, Text and Files. The card is 800 × 450, light or dark, with a
  layout per kind of test. Copy Commands holds the real folder path, since it is not a shared
  result.
- **Accessibility**: every value and verdict reads as one sentence; graphs have a summary and their
  values as text. Graphs, spread strips, fio commands and the forum text stay left to right in a
  right-to-left layout.
- **The application icon**, a placeholder in the prototype, was chosen on 2026-12-25: a drive with a
  dial on its face, and a wing in place of the hand, for "swift-footed". The symbolic icon is the
  same wing cut out of the drive.

The specification of every view, dialog and state, written from the prototype, is
[`../ui.md`](../ui.md).

## Settled by the gate for `1.0.0`

The numbers are in the [roadmap](../roadmap.md#the-results). (2027-01-02)

- **The drop of an SSD with a large fast cache**: the Samsung 990 PRO 2TB slowed down after about
  231 GB, which Podokes found. The default limit of 10 % of the capacity, 200 GB there, would have
  ended before it.
- **Two tests of one drive on different days**: the rule for a difference stays. It called 0.6 % of
  the values different, and 5 % in the worst row, beside 0.8 % within one day. All are of one
  test, in which the drive was slower and less steady.

## Open

- Inside the sandbox: the udev label that names the drives of a ZFS pool, for a later version.
