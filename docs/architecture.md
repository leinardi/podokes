# Architecture

How Podokes is put together: the crates, the processes and threads, where state lives, what is
stored, and how it is tested. It follows Cautes and GX52 where the applications are alike; [the
reference note][reference] says what is copied and what differs. The facts
about fio, drives and the sandbox come from the [research][research]; the
interface comes from the [prototype][prototype] and its specification,
[ui.md][ui].

A task that changes what this document says changes the document in the same commit.

## Overview

Podokes runs fio as a child process on a test file it writes itself, watches the drive's own
counters while fio runs, and turns what both report into results it can vouch for.

```mermaid
%%{init: {"flowchart": {"wrappingWidth": 420}}}%%
flowchart TB
    app["<b>podokes</b> (GTK 4, libadwaita)<br>places, runs, history, sharing, preferences"]
    bench["<b>bench</b><br>schedule, test file, runner, fio supervisor,<br>verification, analysis, records"]
    machine["<b>machine</b><br>places, drives, links,<br>counters, power, load"]
    fio["<b>fio</b><br>one per job"]

    app -->|commands| bench
    bench -->|events| app
    bench ~~~ machine
    machine -->|counters, 4/s| bench
    bench -->|signals| fio
    fio -->|"JSON, by a pipe"| bench
```

Everything below the top box has no GTK in it and runs a complete test without a window. The
command line uses it the same way.

## Workspace

One Cargo workspace, edition 2024, licence GPL-3.0-or-later, lints from `[workspace.lints]` as in
GX52 and Cautes.

| Member | Kind | Purpose | May depend on |
| --- | --- | --- | --- |
| `.` (`podokes`) | binary | The application: GTK, libadwaita, portals; the command line | everything below |
| `bench/` | library, and the program `podokes-fio-guard` | Tests and schedules, the test file, fio jobs, the runner and supervisor, verification, analysis, run records and history | `machine` |
| `machine/` | library | Reads the machine: places, the drive behind each, links, counters, filesystems, free space, power source, processor load | nothing of ours |
| `meta/` | tests, a workspace of its own | Tests of the repository itself, with rust-common's `repo-meta` | nothing of ours |

Rules the compiler enforces through these boundaries:

- `machine` and `bench` do not depend on GLib or GTK.
- `machine` starts no process and writes nothing. It only reads, below a root directory it is given.
  Its `test-util` feature builds synthetic trees in temporary directories, for tests only. The
  module `synthetic` makes up a whole computer in memory, for the demo mode and for the
  application's tests.
- `unsafe_code` is denied for the whole workspace. The expected exceptions, item by item with
  `#[expect(unsafe_code, reason = "...")]`: `set_locale` in `src/main.rs`, as in Cautes, and none
  in `bench`, whose guard ties fio to the application without a `pre_exec` hook (see [Starting and
  ending fio](#starting-and-ending-fio)). The `unsafe_items` meta-test keeps the list.
- `meta/` is excluded from the root workspace, so `repo-meta` and what it needs stay in
  `meta/Cargo.lock` and never reach the application's `Cargo.lock` or the `cargo-sources.json` of
  an offline build. The shipped program has no git dependency.

The version is the root package's, set by the release scripts in `Cargo.toml`, `Cargo.lock`,
`meson.build` and a `<release>` of the metainfo. Before the first release it is `0.0.0`, and the
metainfo has no `<release>`. The other members keep `0.0.0`.

fio and libaio are not Cargo members. They are modules of the Flatpak manifest
([spike 1][spike-1]), and a dependency for distributions.

## Names

The application ID is `com.leinardi.Podokes`; development builds append `.Devel` and have their own
settings schema, data directory and icon.

- Binary `podokes`, gettext domain `podokes`, data directory `podokes` (`podokes-devel` for
  development builds).
- GObject types start with `Podokes`: `PodokesApplication`, `PodokesWindow`, `PodokesGraph`.
- fio is named to the user as it is: in Copy Commands, in the support report and in the About dialog
  with its licence, GPL version 2 only.

## The `machine` crate

Everything Podokes knows about the computer, read without privileges from `/sys`,
`/proc/self/mountinfo`, `/run/udev` and `statvfs`. Every reader takes a `Root`, the directory that
stands for `/`, so that a recorded tree is as good as a live one. That is the seam for tests and for
the demo mode, as in Cautes, whose `Root`, capture tool and redaction this crate starts from.

| Module | Reads | Notes |
| --- | --- | --- |
| `places` | `/proc/self/mountinfo`, `statvfs`, `access`, `statx`, `/run/udev/data` | The places, by the [rule below](#which-mounts-are-places). Filesystem, mount options, read-only, size, free space and writable, all of one mount: an entry that changes while it is read gives no facts. Why a place cannot be tested: read-only, no access; "full" is decided by the caller, from the free bytes |
| `drives` | `/sys/dev/block`, `/sys/class/block`, `/sys/fs/btrfs`, the drive's VPD pages, `/run/udev/data` | From a place to its physical drives: device numbers, then down through device-mapper (LUKS, LVM) and partitions. Btrfs through the source its mount names, and only when its list of members proves there is one. Model, size, removable, the transport; the drives with no mounted partition. `/sys` is the base, and udev adds what it lacks: filesystem UUIDs and partition types. A loop device is never a drive |
| `links` | the device's ancestors in `/sys/devices` | PCIe speed and width of the drive and of every bridge above it, USB speed and the hub's, SATA speed and its limit; the hints made of them, as values without text |
| `counters` | `/sys/block/<disk>/stat` | Bytes read and written, and the time the drive was busy, for one or several drives; what happened between two readings |
| `power` | `/sys/class/power_supply` | On mains or battery |
| `load` | `/proc/stat` | Processor use between two readings, for the warning before a start and the "limited by the processor" remark |
| `compare` | two snapshots | Whether the sandbox shows what the host shows, see [below](#host-and-sandbox) |

What the research settled for this crate:

- **A place's drive is known, not known, or not one drive.** The result is a list of physical drives
  with the chain that led there, or the reason there is none: a network share, a loop device, a ZFS
  pool in the first version, Btrfs on several drives. The interface says "Not verified" with that
  reason ([spike 3][spike-3]).
- **"Not opened" is what is seen.** A drive says whether a filesystem on it is mounted, whether
  another device is made of it, or whether neither is seen. The sandbox does not see a filesystem
  mounted outside its folders, so there "not seen" does not prove that a drive is not opened.
- **Flags are not facts.** The kernel's rotational flag is wrong for some USB sticks, so nothing
  decides on it.
- **The full model of a SATA drive** comes from the ATA IDENTIFY data in `device/vpd_pg89`, because
  the kernel's `model` is cut at 16 characters.
- **A hint needs the values it is made of.** The slot limits a drive when the best the two can do
  together is less than the best the drive can: the speed now may be that of an idle drive, and a
  bridge further up may be a tunnel with a speed that is not its own, so neither decides. A USB link
  says that its port allows more, or, from its own speed alone, that it is USB 2.0; a SATA link says
  nothing. Without one of the values there is no hint. The amounts are the link's rate less its
  encoding, to two digits, and for USB 2.0 what drives get in practice.
- **Absent is a value**, as in Cautes: every item is an `Option` or a list that can be empty, with
  the reason where one is known.
- **Identity.** A drive is known by its model and a keyed hash of its serial number: HMAC-SHA-256
  truncated to 128 bits. For a drive in a USB enclosure the hash covers the serial number of the
  enclosure, that of the drive where the enclosure tells it, and which of its drives it is, so that
  two drives in one dock are two; the same drive in another enclosure, or in another bay, is then
  another one. The key is random for each installation and passed by the caller; the crate stores
  nothing. A place is known by its filesystem's UUID where udev has one, else by its mount
  source and mount point. The serial number itself is private and leaves the crate only through an
  explicit call.
- **Recordings.** A `Root` is live, recording or a replay. A recording keeps the first observation
  of every file, listing and link, and every observation, in order, of what is looked at afresh: a
  second read of the mount table and the probes of a mount (`statvfs`, `access`, the mount ID of
  `statx`). The capture tool (`make machine-capture`) writes one with its snapshot. It is redacted,
  each private value by the same placeholder everywhere, the servers and folders of network shares
  and the names of ZFS datasets included, and the paths of mounts that are no place, which say what
  is installed and running, then checked against an inventory of the private values that is gathered
  on its own, and published only if it is clean and replays to that snapshot.
- **Places change.** A drive plugged in is found by reading the mounts again; the application asks
  for that when GIO reports a change of the desktop's drives, of the kernel's mount table or of
  `/run/udev/data`, where udev keeps a file for each block device. The last one is what tells of a
  drive without a mount in the Flatpak, where the desktop's monitor sees mounts only. A permitted
  folder that did not exist when the sandbox started stays invisible, and the interface says so
  ([spike 1][spike-1]).

### Host and sandbox

`make compare-machine` checks that the Flatpak sees what the host sees. The same static capture tool
takes a snapshot on the host and one inside the Devel Flatpak, in a Flatpak installation and a home
of their own that are removed after the run. Both share one mapping from private values to
placeholders, so only placeholders are compared and printed.

- Compared: every place below `/media`, `/run/media` and `/mnt`, with its identity, filesystem,
  source and the drive behind it, and that drive's model, link and hint.
- Not compared: what changes by itself (free space, counters, load, the speed a PCI Express link has
  now), and the application's own storage, which is somewhere else in the sandbox and is only
  reported.
- A place on one side only is a difference. Places that must be there on both sides are named in a
  file outside the repository. With no place to compare the result is "inconclusive", which is not a
  pass. A drive that is unknown on both sides is equal: that the right one is found is for the
  expectations of the captures to say.

### Which mounts are places

These are the places the readers find. A folder that the user picks is read on its own
(`places::read_folder`), whatever it is on; what the document portal brings in is then reached
indirectly.

- **In the Flatpak** (`/.flatpak-info` exists): the application's own storage, and every mount below
  `/media`, `/run/media` and `/mnt` that stores data. The three folders themselves are the sandbox's
  own mounts, so a drive mounted at `/mnt` itself is not listed.
- **In a native build**: the application's own storage, and every mount of a filesystem on a block
  device, of a ZFS dataset or of a network share, except
  - pseudo and memory filesystems (`proc`, `sysfs`, `tmpfs`, `devtmpfs`, `overlay`, `cgroup2` and
    the like);
  - read-only images (`squashfs`, `erofs` and other read-only loop mounts outside those three
    folders, which are packages');
  - `/boot` and `/efi`, and anything below them;
  - a bind mount of a place already listed (the same source and root), or of a folder in it, unless
    that place is read-only and the folder is not.

A mount hidden by another one is not a place in either. The facts of a place are of one mount: the
mount table is read before and after the place is probed, the mount ID ties the probe to its line,
and a place that changes twice says "changed while read" and nothing else.

## The `bench` crate

### Tests and schedules

A `Test` is a quick test, a block-size test or a sustained write, with its settings: the test file
size (automatic or fixed), the number of rounds, reading only, the workloads, the limits. A test, a
place and the facts about its drive give a `Schedule`: the ordered list of steps (write a test file,
run a job) with what each writes, its limits and an estimate. Building it is a pure function, so
"five rounds, reads before writes, random writes last, both Btrfs folders" is a unit test.

| Test | Schedule ([research decisions][research-tests]) |
| --- | --- |
| Quick test | Five rounds. Each: a new test file (1 GiB, or 64 or 256 MiB on a slow drive, chosen while the first is written), the four reads for 3 s after 1 s of warm-up, then the four writes, each stopped at its amount (512, 512, 128, 32 MiB) or after 5 s. On Btrfs the writes run in a folder without copy-on-write and again in a normal folder |
| Block sizes | Three rounds. Each: a new test file, the 13 reads from 4 KiB to 16 MiB for 2 s each, then the 13 writes, 128 MiB or 2 s each. Without copy-on-write on Btrfs |
| Sustained write | One sequential write until a drop is confirmed or the limit ends it: 2 minutes, at most 10 % of the drive's capacity, never leaving less than 10 % of the free space |

A schedule also says when a test cannot run, and why: not enough free space, a read-only place, fio
missing or too old, a fixed file size that the filesystem does not take (FAT: 4 GiB), a sustained
write on FAT, where the kernel would fill the file with zeros before it is written in place, or
without the drive's counters, a limit of the run below the test files of its first round.

- **Order on Btrfs**: both test files of a round are written first, then all reads, the sequential
  writes in both folders, and the random writes in both folders. Reading only needs one file.
- **Block sizes** run in order with 8 requests waiting at once, as in spike 4, and the size of the
  test file is automatic.
- **Free space**: every test leaves at least 10 % of it. What a round needs is its test files and,
  in the normal folder of Btrfs, what it writes there, because copy-on-write stores the new data
  beside the old at first. The files of a round are removed before the next one starts.
- **The automatic size** starts at 1 GiB, and the speed at which the first file is written settles
  it: the largest of the three sizes that takes at most 15 s.
- **The file of a sustained write** is not written in advance, since that would fill the cache the
  test looks for. The application reserves it with its full size, and the job fills it.
- **The limit of a run** (`--limit`) makes the automatic size start smaller where the test files of
  a round, two on Btrfs, do not fit with 1 GiB, and shortens a sustained write. For the rest,
  `bench::limit` says before each step and request what is still allowed. A test file that does not
  fit in what is left is not started, since no job can use a part of it.
- **An estimate** has two ends: writes whose speed was not seen yet take between the time at the
  speed of writing the test file and their whole time. Every job adds the 0.4 s that fio takes to
  start and end, and a read its warm-up twice, as real runs showed. A write that was not seen adds
  the requests that still wait when its time is over, at the speed of the test file: eight of 16 MiB
  are 20 s on a stick that writes 6 MB/s. A write that was seen, in this run or in an earlier one on
  the drive, adds what it really took beyond its time: a slow drive can need many seconds for its
  last requests. It narrows as the run sees them, and ends where the limit of the run does.

### The test file

The application writes each test file itself, with random data that does not compress, with direct
writes, syncs it, and uses it for one round only
([spike 2][spike-2],
[spike 4][spike-4]). fio never creates or lays out a file.

- Files live in a directory of the run, `.podokes-<run id>` at the top of the place, removed at the
  end of the run, after a stop or a failure too. On Btrfs it has a subfolder, `nocow`, with the
  no-copy-on-write attribute, set through `rustix` before any file is created: its files give the
  drive's result, and those directly in the directory of the run are the normal files. Elsewhere
  there is no subfolder.
- Before any write, the directory is entered in `$XDG_STATE_HOME/podokes/pending.json`. At the next
  start, and whenever a place comes back, a directory listed there and not owned by a live run is
  removed, and a toast says so. This is how a crash or a power cut is cleaned up.
- The folder is checked before every job: it exists and is still on the same device.

**Registration is durable.** Every change of `pending.json` writes a temporary file, syncs it,
renames it over the old one and syncs the directory, so an interruption leaves the old list or the
new one. An entry goes through these states:

1. **Reserved**: the run ID, the path of the folder and the identity of the place, the one of the
   [`machine` crate](#the-machine-crate): the UUID of its filesystem, else its mount source and
   mount point. Then the folder is made with `mkdir`; if it exists already it
   is not ours, the run fails, the entry is dropped and the folder is not touched. Then the marker,
   `.podokes-run`, with the run ID, is created in it with `O_EXCL` and synced with the folder.
2. **Owned**: the entry has the inode of the folder, where the filesystem keeps that number. FAT and
   exFAT, which most sticks have, number their inodes anew at every mount, so there the entry has
   none, and the run ID in the marker, 128 random bits, is the proof alone. The same goes for
   filesystems of which it is not known. Only now are the subfolder of Btrfs and the
   test files made. The one entry, inode and marker cover both.
3. **Removing**: set before anything is deleted. Then go the test files in `nocow`, the subfolder
   itself, the test files beside it, the marker, the folder with `rmdir`, a sync of the folder above
   it, and last the entry. Files are removed by the application's own names only, and the subfolder
   is opened like the folder, without following a link and on the same mount.

**What is checked before a removal.** The folder is opened without following a link, and everything
in it is removed relative to that open folder. It has to be on the mount with the identity of the
entry, and no live run may own it. Then, by state:

| State | Further checks | What happens |
| --- | --- | --- |
| Reserved, no folder | none | The entry is dropped: no data was written |
| Reserved, folder without a marker, or with an empty or incomplete one | none: whose it is cannot be known | The folder stays, the log says so, the entry is dropped |
| Reserved, marker with this run ID | the run ID | The inode is recorded, then as owned |
| Owned | the inode if the entry has one, and the run ID in the marker | Marked as removing, then removed |
| Removing | the inode; the marker may be gone. Without an inode: the run ID in the marker, or an empty folder | The removal goes on where it stopped |
| Owned or removing, no folder | the place is known for certain, see below | The folder above is synced, then the entry is dropped |

When something does not fit:

- **The place is not mounted**, or a live run owns the folder: the entry is kept as it is, until a
  mount with the same identity comes back or that run has ended.
- **A check of the folder fails** (a link, another inode, another run ID): it is not ours. It is
  left as it is, the log says why, and the entry is dropped.
- **Something else is in the folder**: the application's files are gone, the rest stays with the
  marker, the log says so, and the entry is kept as removing for the next attempt.
- **No folder, and the place is known by a device name only** (no UUID, and a source such as
  `/dev/sdb1`): another drive may have that name now, so an owned or removing entry is kept. A UUID,
  the source of a network share and the name of a dataset are certain.

Only the active run changes the list: it holds the lock of [the runner](#the-runner), so nobody
else's folder is live while it looks. A list that cannot be understood is renamed and kept, and a
new one is started.

**Writing** (`bench::file::write`). The space of the file is reserved with `fallocate`, then 8
threads fill it, each with its own random data in blocks of 1 MiB, with direct writes; the file is
synced at the end. That is as fast as fio's own sequential write on the fastest drive measured
([research decisions][research-tests]). Where the filesystem cannot reserve
space, one thread writes in order, because the filesystem would take one write at a time anyway. On
FAT, reserving with a new length would write zeros for all of it first, so there the space is
reserved without the length and one thread writes in order. A
stop is seen before every request: what the drive already has is finished, nothing is submitted
after it. The file can be made smaller while it is written, for the automatic size.

One exception is accepted: a crash after `mkdir` and before the marker is complete leaves a folder
`.podokes-<run id>` behind, empty or with an incomplete marker. It holds no test data.

### fio jobs

A `Job` is one fio run: the workload, the block size, the depth, the limits, the engine. Its command
line is built in one place and used both to start fio and for Copy Commands, so the copied command
is the one that ran, but for the name of the file. Every job gets `--output-format=json`, direct
I/O, `--thread`, the application's test file, `--allow_file_create=0`, no `--refill_buffers`.

- **The limits** of the jobs are those of the [table of tests](#tests-and-schedules), which is
  authoritative. The tools of the spikes are a reference only where they agree with it: they read
  for 5 s, do not limit the time of writes, and let fio create files.
- **The file is the one that was checked.** Podokes keeps the test file open from when it makes it,
  checks on that descriptor that it is a regular file which covers the whole range of the job,
  and gives it to fio as its standard input: `--filename` is `/proc/self/fd/0`. What happens to the
  name or the mount afterwards does not lead fio to another file. The check of the size is needed
  besides `--allow_file_create=0`: fio can still unlink a file that is too small and lay it out
  again.
- **Copy Commands** names the file by its path; every other argument is the same. The copied text is
  a short shell script. It starts with `TESTFILE=`, by default the path of the run, which no longer
  exists after it, and a comment: the file has to exist, be at least as large as the job, and is
  overwritten. Before fio it refuses a path that is a link, not a regular file, or too small. A `:`
  in the path is escaped for fio, which takes it as a separator, and the whole is quoted for the
  shell. When a run on Btrfs wrote in both folders, there is a second file, `TESTFILE_NORMAL`, for
  the jobs on normal files, with the same comment and the same checks. The comment of `TESTFILE`
  then adds that it needs the no-copy-on-write attribute, set with `chattr +C` while it is empty.
  The checks and the jobs run in a subshell, so a refusal does not close the terminal the text was
  pasted into.
- **Engine**: io_uring, with libaio when io_uring is refused, as hardened systems do; the engine
  used is recorded with the result ([spike 1][spike-1]). Refused
  means that fio cannot set io_uring up (`ENOSYS` or `EPERM` from `io_queue_init`, which it says on
  its standard output before the JSON). An error of a request is a failure of the job, never a
  reason for another engine.
- **fio's version** is read at start: at least 3.41, else the tests are unavailable, with that
  reason. fio's JSON is parsed for what the application uses and nothing else; unknown keys are
  ignored ([spike 2][spike-2]). It is refused when it is larger
  than 1 MiB, when it is cut short, and when its job name or one of its options is not the one that
  was asked for. A stopped fio writes a line before it, which is skipped.
- **Latency** is the whole time of a request, from when it is handed to the engine
  (`--lat_percentiles=1`). fio's default, from when it was handed over, misses the work that libaio
  does during that: on Btrfs with copy-on-write it says 1.7 µs for a request of 3.9 ms.

### The runner

One `run` thread per run owns the schedule, in `bench::runner::run`. For each step it starts the
job, reads the drive's counters four times a second for the live speed, waits for fio's JSON,
compares the bytes, records what happened and gives each `RunEvent` to a function of the caller. One
run at a time, in the application and the command line together, guarded by a lock in the data
directory. Before that, it looks at the place again: when another filesystem, device, subvolume or
mount is there than the caller read, the test is refused with `StartError::PlaceChanged`, because
the application's own files may be on it too. It then removes the folders and the empty records that
dead runs left. A test that is refused leaves no trace. The free space is read after that removal,
on Btrfs after a sync of the filesystem too, which counts the space as free only then.

- **Live values come from the counters, results from fio's JSON.** fio's own status output gives
  averages since the start only ([spike 2][spike-2]).
- **Stopping** is a state of its own: a request to the guard, which sends SIGTERM, then SIGKILL
  after 5 s. The runner never signals fio itself. fio ends a job within a fraction of a second and
  leaves its JSON; a stop during the application's own file writing ends that write. A stopped run
  keeps its finished values; the repeat that was cut is none, but the course of a sustained write is
  a result until then.
- **The limit of a run** starts with its first step. The file writer has a thread of its own, so a
  request that hangs does not hold up the clock: at the time of the limit it is told to submit
  nothing more, and fio is stopped as by the user. A job that was cut there counts when it measured
  for at least 1 s. What ends later is reported as late, and a job without its answer makes the
  count of bytes inconclusive.
- **The size of an automatic test file** is settled by the speed of the first 3 s of the first one
  (*provisional*), or of all of it when it is written sooner. The file then becomes smaller while it
  is written, and the later ones have that size.
- **A sustained write** gets a file that is as long as its limit but not written: `fallocate`, and
  on exFAT, which has none, only the length, which writes nothing. The speed of each second comes
  from the counters, from when the first bytes reach the drive; without them the test is refused.
  The runner stops it once the drop is confirmed. [A sustained write](#a-sustained-write) has the
  gaps in the counters, the reasons of its end and what is recorded of them.
- **A job that does not end** is given up 1 minute after its time (*provisional*). A guard that is
  itself killed leaves fio running until its time is over; the run fails with that reason instead of
  waiting, and the lease refuses the next run until that fio has ended.
- **An answer without a time**: a read of which fio says that it moved bytes in 0 ms has no speed.
  It is measured again, once; a second one, or a write, ends the run with that reason. Such an
  answer explains a value of 0 that was seen once, on a busy laptop.
- **Failures**: fio's exit status with an `errno` in its JSON (an unplugged drive gives error 5
  within 0.1 s), a full or read-only filesystem, a missing folder, fio not starting. Each becomes a
  failure of the run with its reason, never a panic or a dialog. After any error but a full place,
  the runner looks for up to 2 s whether the kernel still knows the drive, because the error of a
  request can come before that: then the drive was unplugged.
- **Time** comes from an injected monotonic clock and wall clock; reading the time directly is
  banned by clippy, as in GX52.

### A sustained write

The start, the recording and the format are in place since task 2 of
[M5][roadmap-m5], the page of a run since task 3 and the result
since task 4.

**The drive's counters are needed**, since the speed over time comes from them. That they can be
read is tried, not concluded from what the inventory says:

- The worker of the places tries it and gives the answer with the entry, so the main thread reads
  nothing.
- The runner tries it before it makes the schedule, which refuses with `Refusal::NoCounters`, beside
  the refusal on FAT, in the window and in `podokes run`. A refusal leaves no trace.
- The reading just before fio starts is the baseline of the job, for each attempt. Without it fio is
  not started, and the test fails with `Failure::NoCounters`, or as unplugged when the drive is
  gone. The reserved file is removed, and with nothing measured no record is kept. The other tests
  go on without counters, not verified.

**A gap** is a reading that failed, a counter that went back, or a second whose end was read more
than 250 ms late. The seconds start anew with the next good reading; none is made up or shared out.

- It is the event `Unseen`, with the time it took, told once for each second while the gap goes on,
  and once for the rest when the counters are back or the job ends. Those that follow each other are
  one gap, so a gap that never closes is in the journal as far as it got. The last one has the bytes
  of the whole gap, only if they are known: not after a counter that went back, and not where the
  counters never came back.
- A gap before the first bytes were seen counts from the start of the job.

**The request to stop** is the event `StopAsked`, with what it was asked for: a drop, the user, or
the limit of the run. The course ends there, or with the job where there was none. What fio still
finishes after it is drawn and listed, and is no part of the course. A gap before it leaves no
course, and the runner then does not end the test for a drop; a gap after it takes nothing away.

**Why the write ended** is an event of its own, with the time by the runner's clock, that needs no
report of fio. It follows from what fio and its guard say, never from the request alone. The guard's
last line says for this which signal it sent itself: none, SIGTERM or SIGKILL. In this order:

| What is known | Ending |
| --- | --- |
| fio reports an error of a request, or the drive is gone | An error: the test fails, also if a drop was certain |
| `Exited(128)` and the guard sent SIGTERM, or `Killed(9)` and the guard sent SIGKILL: the guard stopped fio | What the runner asked for, by the next three lines |
| … asked for a drop | The drop, with or without a usable report; the test has finished |
| … asked because the time of `--limit` was over | The limit of the run: `How::LimitReached`, status 3; the measurement counts if it is long enough |
| … asked by the user | A stop |
| `Exited(0)` with a report | The amount, if all was written before the time was over; the time, if it was over with less; both, if all was written and the time was over |
| `Exited(0)` with a report of less than both limits | Unknown; the test has finished, since what fio measured is whole |
| Anything else: a signal the guard did not send, another status, a guard that says nothing | Unknown: fio failed |

The drive is looked for before a drop without a report is believed. Each attempt tells its own
`Step`, with the limits it runs with; one with the number of the step before replaces it and what it
gave.

**While it runs** the window knows only what the drive counts, so the header gives the amount to the
drive and the progress is the share of the time. The limits it shows are those of the last `Step`,
which the runner may have lowered. The card with the curve, the drop and the notes comes from all
the seconds, of which there can be 14,400, so `LiveWrite` keeps it and makes it anew once a second
at most, for a `Second` or an `Unseen`: one that comes sooner waits for the next, and the end of the
job shows whatever waited. The page, which is told something four times a second, compares the card
by its address.

**Records and JSON have format 2.** The course in the results is optional: it is left out with a gap
before the request to stop, and for a value known not to come from the drive. So `result.json`,
`--json`, the text and the window agree by construction. `--json` has the reason of the end and the
gaps too, how many of the seconds came after the request to stop, and keeps what fio wrote apart
from what the drive counted.

A record of format 1 is still read, and whether it is damaged is decided by the rules of format 1.
Then:

- Several `second` events within half a second of each other are evidence of a gap: there is no
  course. Without them it is not known whether there was one, and the course is shown with a note.
  Without any second there was nothing to follow, as in a place without counters: there is no
  course. So the time up to the request is whole, with a gap, not recorded, or not followed.
- Its limits are those of the measured job. A limit that the report alone shows as reached ended it;
  every other ending, a drop included, is unknown.

**A record is damaged** when its `result.json` cannot be parsed, or when its results or its ending
differ from what the journal gives, for each kind of test. One without a `result.json` is not: the
application died just before it was written, and the journal counts.

**One function says what a test found**, `Results::finding`, from the results, how the test ended
and whether the record is damaged: nothing for a damaged record or without a course, else the course
and what ended the write. Of a test that failed it gives a drop only: that there was none until then
says nothing. The page, the dialog, the row of the history, the notification and `podokes run` all
make their sentence from it with the same words (`src/words/sustained.rs`). The numbers in it that
are the test's own, its limits, what fio wrote and its time, are `WriteFacts`
(`src/write_result.rs`).

### Starting and ending fio

- fio is the one that `PATH` finds: the Flatpak's `/app/bin/fio`, or the distribution's. A
  development build takes another one from `PODOKES_FIO`.
- **fio must not outlive the application.** Outside a sandbox, fio outlived a killed parent in
  spike 2. Cautes solved the same problem for its engines with a guard process and no `unsafe`;
  Podokes takes that solution, in every build. In the Flatpak the end of the sandbox is a second
  line, not the mechanism.
- **The guard**, `podokes-fio-guard`, is a program of its own (`bench/src/guard.rs`), installed in
  the `libexec` directory; a development build prefers the one that was built next to it. It starts
  fio with the test file as its standard input, holds the lease of the run, and reaps fio. It asks
  the kernel for a SIGHUP when the application dies. Then, as for a stop, which is a SIGTERM to the
  guard, it sends fio SIGTERM and reaps it, and only after that releases the lease and exits. After
  a stop fio gets 5 s before SIGKILL, to finish what the drive still has and give its answer; after
  the application's death only 2 s, since nobody reads the answer. The lease never decides when to
  end: it says that nothing of the run is left.
- **How fio ended** is the last line the guard writes to its standard error output: the exit status
  or the signal that killed fio, each with the last signal that the guard itself had sent (none,
  SIGTERM or SIGKILL), or why fio was not started. Without that line the job has failed.
- The kernel sends the SIGHUP when the *thread* that started the guard ends, so that thread has to
  live as long as the job. It is the `run` thread.

### Verification and analysis

Pure functions over what a job reported and what the drive counted:

- **Verified** when at least 90 % of fio's bytes appear on the drive's counters, **not from the
  drive** below that, **not verified** when no physical drive is known, when its counters could not
  be read or went back, or when the job moved nothing. What a read's warm-up put on the counters, by
  the job's speed, is taken off first: fio does not count it. More bytes than fio's prove nothing
  ([spike 3][spike-3]).
- **Other activity**: what the counters show beyond the job's own bytes, against the provisional
  threshold of ui.md. A write of a job reaches the counters one to one. A read has a warm-up, which
  the drive counts and fio does not say, so other programs' reads show only beyond twice the job's
  speed in the time that was not measured; what they write shows at once.
- **Limited by the processor**: fio's own processor time at 90 % of a core or more.
- **Results**: the median and the range of the repeats; "varied a lot" by rule 24 of ui.md.
- **Comparison**: "faster" or "slower" only when the ranges do not overlap and the medians differ by
  more than 5 %; values of different settings, of stopped runs or not from the drive are not
  comparable ([spike 4][spike-4]). That is decided from what the
  records of the two runs say, before their values are compared (`bench::analysis::Comparable`). The
  history keeps that of each run in memory, so a note on an answer reads no record.
- **Block sizes**: full speed is the smallest size reaching 90 % of the highest median. It is named
  only for a test that finished with three repeats of all 13 sizes in both directions, with no value
  known not to come from the drive, and whose record is not damaged.
- **Sustained write**: a drop is a level, the median over 10 s, below 70 % of the best level so far,
  held for 20 s ([spike 5][spike-5]). A drop too late to
  hold for that long is told apart from none. A curve is uneven when its speeds swing around the
  level by more than the provisional share of ui.md.
- **Warnings before a start**: a busy drive, a busy processor, the battery and the power saver, from
  two readings 5 s apart, with the thresholds of ui.md, of which that of the busy drive is
  provisional.
- **Estimates**: from the schedule and the speeds known for the place, refined after each step.

### Run state

`RunState` is a plain value, changed only by `RunState::apply(&RunEvent)`: the phase, the step,
every value with its repeats, trust and remarks, the live speed, the seconds of a sustained write
with their gaps and what ended it and, at the end, how the run ended: finished, stopped, at its
limit, or failed with its reason. The same function serves the runner, the window showing a
live run, and the history opening a past one by replaying its record, as in Cautes.

### The run record

Written by the runner while the test runs, so that a run records itself and a crash leaves
evidence. One directory per run in `$XDG_DATA_HOME/podokes/runs/`:

| File | Content | Written |
| --- | --- | --- |
| `run.json` | The test with its settings, the place with its folder within the filesystem and the drive snapshot (no serial number), the versions of Podokes, fio and the kernel, the start time | Once, at the start |
| `journal.jsonl` | `RunEvent`s, one per line: steps, each job's parsed result with its counters, each second of a sustained write, the gaps in its counters, the request to stop and why it ended, failures, the end | Appended; on the disk after every step |
| `trace.csv` | The drive's speed four times a second, with the step it belongs to | Appended every 5 s and after every step |
| `result.json` | How the run ended and the summary shown in History | Once, at the end |

While a run lives it holds `live.lock` in its directory. A record without an end that nobody holds
is a run that died with the application; it opens as failed, with the reason "Podokes was closed
during the test". Its journal counts up to the first line that is not whole. A run that ended before
any value is not kept, and one that died before any is removed at the next start. What History shows
of a run that ended is what `result.json` says; when the journal gives something else, it is
damaged, and the record is loaded with that remark. A record of a newer format is refused and left
as it is.

When the record is on the drive under test, or that is not known, it waits in memory during a step
and is written between two, so that it does not disturb the measurement.

The drive is in the record by its `DriveId`: the model, and a hash of the serial number with the key
of this installation, `identity.key`, which the first run makes. `is_hash_of_one_serial` says whether
the hash covers one serial number and nothing else. Notes and the baseline of each
place are kept apart from the records, in `$XDG_DATA_HOME/podokes/history.json`, so that a record is
never rewritten.

### Notes, baselines and deleting

This part is built by [M6][roadmap-m6],
task 1, and shown from task 2 on.

**`history.json`** (format 1, `bench::record::marks`) has the notes by run, and the baselines, each
with its place, its kind of test and its run. The place is the identity of the filesystem, whether
it is the application's own storage, and the folder where the portal is before it.

- A change reads the file again under `history.lock`, changes its one entry and replaces the file,
  so two processes lose nothing of each other.
- A file that is damaged, too large or of a newer version is left as it is. Results are shown
  without notes and baselines, and nothing changes them but "Clear History", which replaces the
  file.
- A missing file costs no result. Whether one was lost cannot be told, so the file says whether it
  `knows_every_baseline`: only when it was made while there was no record, or when the user chose a
  period of "Keep Results". "Keep Results" deletes only with that.
- "Keep Results" never deletes a baseline, a run that goes on, or a record that cannot be read, a
  damaged one or one of a newer format, whatever its age. A run that goes on is never deleted by
  anything else either.

**Nothing changes the history while a test runs.** Looking whether one runs leaves a moment between
the look and the write, so a lock excludes the two, `history.lock` in the data directory:

- A run takes it after `active-run.lock` and before it probes `fio.lock`, and holds it as long as it
  lives. It waits for a writer for 5 s at most; then the start is refused with a reason of its own,
  "Podokes is still saving".
- A writer holds it from before its first byte until its last is synced, and probes `fio.lock` under
  it, so the fio of a run whose parent died counts as a test too. It tries for 5 s, off the main
  thread. When either is still taken it writes nothing.
- It covers every write of the window: marks, deleting, undoing, the removal afterwards, "Clear
  History", "Keep Results" and the files that the portal gave. `podokes report` takes it too.

**Deleting is a rename** into a folder of its own, `runs/.deleted-<random>/`, which no list shows.
"Undo" renames the records back, so their bytes are the same. The folder has:

| File | Content |
| --- | --- |
| `undone` | The runs that go, written and synced before the first rename. As long as the list has this name the records come back |
| `ids` | The same list, renamed when all records are in the folder: with it the deletion is made. "Undo" renames it to `undone` before it moves a record back, which needs no space on the drive |
| `undo.lock` | Held by the window as long as its toast can undo. Whoever finds the folder leaves it alone meanwhile; the kernel gives it back when that window dies |

When the toast is gone, each step synced, go the marks of the listed runs that are not in `runs/`,
then the records, then the folder. Marks that cannot be read or written do not hold up the records:
the folder stays with its `ids` until they can. The next start of a window finishes what it finds
unlocked: with `undone` it brings the rest back, with `ids` it goes on with the removal. No command
does either. So an error or a crash in the middle of a deletion deletes nothing, and an "Undo" that
fails is tried again as long as the window has `undo.lock`, also when its toast is gone; the next
start then goes on as the name of the list says. A removal that was refused because of a test is
tried again after it and at the next start.

**"Clear History"** ends every pending Undo. `clearing.json` in the data directory is the only thing
that says that a clearing goes on. Under `history.lock`, each step synced:

1. `clearing.json` is written by an atomic replace: the IDs of all records, those that cannot be
   read too, and the names of the deletion folders. From here on the history is cleared.
2. The listed records are removed from `runs/`.
3. `history.json` is replaced by an empty one that `knows_every_baseline`.
4. The listed deletion folders are removed, whether their `undo.lock` is held or not.
5. `clearing.json` is removed, last.

A clearing that was cut off is finished first, from step 2, by the next start and by every change
that a window makes. When it cannot be finished, or `clearing.json` cannot be read, nothing is
changed and the page says why; "Clear History" can be tried again and replaces the file.

**From `clearing.json` on, the listed records are gone for every reader.** `record::list` and
`record::load` are the two ways into one `Runs`, which takes the ID of a run. After a record was
read, two looks decide, in this order: is it in a `clearing.json`, and is its directory still in
`runs/`? Only then is it given. A clearing that goes on shows in the first; one that began and ended
during the read has removed the directory, which the second finds. A clearing or a deletion that
begins after the looks does not call back what was given. With a `clearing.json` that cannot be
read, no record is given, and the reason is. Readers take no lock and finish nothing.

## Processes, threads and data flow

No tokio. The main thread runs the GLib main context; everything else is threads and `async-io`, as
in GX52 and Cautes.

| Thread | Lives | Does |
| --- | --- | --- |
| Main | always | GTK, the application state, all decisions about windows, dialogs and notifications |
| `places` | always | Reads the places, their drives and the picked folder; removes the test files that interrupted tests left, holding the lock of a run |
| `conditions` | always | Reads the counters of the drive on the page, the processor and the power supply every 5 s, for the warnings before a start; nothing while a test runs or another page is shown |
| `run` | during a run | The runner: fio, the counters four times a second, the record. It reads the places again first and starts nothing where something else is mounted than the user was shown |
| `run-events` | during a run | Takes what the runner tells and passes it on in batches, at least 250 ms apart |
| `history` | always | The one writer of the window: every change of the history and every saved file, in their order, under `history.lock`. The application holds itself until its queue is empty |
| blocking pool | on demand | `gio::spawn_blocking` to read the history and to make the support report |

- Workers send to the main thread over one `async_channel`, read in a `glib::spawn_future_local`
  loop. The main thread asks a run to stop through `bench::runner::Stop`, a shared flag, which never
  blocks it.
- Everything asynchronous carries the generation of the run it belongs to. Events of an earlier run
  are dropped.
- **The worker of the places** alone has the `Root`. It is asked for a look when a monitor reports a
  change, and when the window becomes the active one, because what is free changes without a mount;
  it waits until the changes stop for 250 ms, because one drive makes several, looks, and looks
  once more 1.5 s later for what the kernel settles afterwards. A look that finds nothing new is not
  sent.
- **The warnings before a start** come from two looks of `conditions` that are 5 s apart. What it
  saw carries the drive it is of, so that a page never warns of another drive. Whether the computer
  saves power is the desktop's to say, and the main thread hears it from `GPowerProfileMonitor`.
- The main thread reads no file in `/sys` and starts no process. The `main_thread` meta-test lists
  the sources of the application that may, with the reason of each.
- **Where the records, the locks and `pending.json` are** is decided once, in `Paths`, and handed to
  whoever needs it, so that the demo mode brings folders of its own.
- **A test runs only where it was started.** The page and the start dialog make a `Target` of the
  place they show (`src/place_entry.rs`): its key, its path, and what is mounted there, a
  `machine::places::MountKey`. The dialog keeps the one it was opened for. Each reading of the
  places and the start look that target up, the worker compares it with what it reads, and the
  runner looks again before it writes. "Run Again" makes a new target, of a place with the same
  filesystem and the same folder of it, because a drive that was plugged in again has another device
  number and mount ID.
- **The settings are one object**, which the application owns and all that reads or changes them
  uses (`src/application/saving.rs`). It is in the delayed mode of `GSettings`: a choice is in it at
  once, and `apply()` writes it, at once without a test, and once the worker has returned with one.
- **A write of the settings is followed by a drain**: `g_settings_sync`, which waits until nothing is
  on its way any more, blocks and cannot be interrupted, so it has a thread of its own. The
  application holds itself until it returns, also without a window. It gives no status, so a write
  that failed is not noticed.
- **A test starts with a drain of its own.** The worker waits for its end or for "Stop", whichever is
  first, before it makes a record, a folder, a file or a job. A test that is stopped there ends
  without a result, and a drain that ends later starts nothing. The drain is a part of `Bench`, so
  that a check can hold it.
- **What a run tells** goes from the runner through `Pacer` (`src/pacer.rs`) to the main thread: the
  first event at once, then what gathered in 250 ms as one batch, in order and complete. The end
  follows when the worker has returned, with the test files gone and the record on the disk; until
  then the application holds itself, also with its window closed.
- **Two events are of the moment** and not in the journal. `Live` comes four times a second while a
  step runs. It has the speed the drive's counters give, or none where no drive is known: then it
  only carries the time on. `Settling` has the speed of the first test file so far, which corrects
  the estimate where there is no live speed.
- **The interface must not disturb the measurement**: live values reach the widgets at most four
  times a second, nothing animates during a test, and the window does nothing that writes to the
  drive under test while a job runs.

## State in the application

`PodokesApplication` owns the state: the places and their drives, the `RunState` of the current
run, the history index with notes and baselines, the preferences.

- **The state of the window is no widget**: `Shell` holds the entries of the sidebar, what is
  selected and what the content shows, and decides what a new reading of the machine changes;
  `Closing` decides what closing the window does. Both are plain Rust, tested without a display, and
  the window shows what they say.
- **The page of a place is a value**: `PlaceView` holds its facts, hints, warnings, estimate and
  earlier results as they are said, made from the entry, the history and the settings by one pure
  function. The widgets show it and decide nothing. The estimate and the amount are those of
  `bench::schedule`: of the speed in the last finished test of the same kind on the drive, else of
  what the connection can carry.
- **The dialog before a test is a value too**: `StartView`, made of the same as the page, with the
  test that its button starts. The dialog keeps the place it was opened for and, for a sustained
  write, what was typed; it is made again with every new reading, so its button names what can be
  written now.
- **The page of a test is a value too**: `LiveRun` follows the events, with the same `RunState` that
  replays a record, and keeps how long the test takes; `RunView` says what the page shows of it,
  running or ended, and `Notification` what the desktop is told. Neither uses GTK.
- **A result is made from what a record holds**: `ResultsTable` and `Answer` are made from a
  `Measured`, which is a `Subject` (what is said of the place and its drive), the test and its
  `RunState`. A test that runs, one that has just ended and one read from a record go the same way,
  so they cannot say different things, and the words that the command line also prints are the same
  functions.
- **What a page lists is a value too**: `HistoryView` has the results by their drives and
  `ResultView` one of them, made from the records without GTK. A list changes only the widgets of
  what differs, so that the rest keeps the focus: a group of the history, or a cell of the table of
  results. The history of M6, with hundreds of results and a search, and the rows of a comparison
  are GObjects in `gio::ListStore`s, updated by a minimal splice; when a search or "Show All" brings
  many lines, the list gets 25 of them a frame, since it makes its rows for all at once. The sidebar
  is an `AdwSidebar`, which has items of its own: only those whose text changed are replaced.
- **Drawn widgets take a value**: the graph, the sparkline, the spread strip and the result card
  each have one setter that takes a plain struct and queues a redraw.
- **Widgets change state through actions and methods of the application**, never by reaching into
  each other.

## Interface

Blueprint files compiled to composite templates, one per window, page, dialog and custom widget. The
structure is the prototype's, specified in [ui.md][ui]: a navigation split view with the
places and History in the sidebar, a place page that a run replaces while it runs and when it ends,
dialogs for results, comparisons, sharing and preferences.

The elements that are not stock widgets, from the design notes:

| Element | Built as |
| --- | --- |
| Graph | One custom widget drawing with `GtkSnapshot` (`src/window/graph.rs`) what a plain value holds, whose scale and geometry are made without GTK (`src/graph.rs`, `src/graph/over_time.rs` for a speed over time, and `src/graph/overlaid.rs` for several runs over each other): series reduced to the pixels shown, bands, markers by shape, rings, drop and level lines, the box to the limit, a readout under the pointer, a legend. Used by block sizes, the sustained write and comparisons |
| Live speed and sparkline, spread strip, marks | Small custom widgets, each drawing one value |
| Result card | A custom drawing of 800 × 450, the same code on the screen and into the PNG |
| Results, block-size and comparison tables | `GtkGrid` of labels, in a scrolled window where they may be wider than the window |
| State pill, verdict words, tags, note rows | Symbolic icons and style classes on stock widgets |

A state is never told by colour alone: it is a word, a shape and a colour.

## Persistence

| What | Where | Format |
| --- | --- | --- |
| Window state and preferences (test file size, rounds, reading only, the sustained write's limits, how long results are kept, the style of a shared image, the view of a quick test) | GSettings, schema `com.leinardi.Podokes` (its own for `.Devel`) | keys |
| Runs | `$XDG_DATA_HOME/podokes/runs/`, see [The run record](#the-run-record) | JSON, JSON lines, CSV |
| Notes and baselines | `$XDG_DATA_HOME/podokes/history.json` | JSON |
| What excludes a test and a change of the history | `$XDG_DATA_HOME/podokes/history.lock`, beside `active-run.lock` and `fio.lock` | empty |
| Deleted results that can still come back | `$XDG_DATA_HOME/podokes/runs/.deleted-<random>/`, see [above](#notes-baselines-and-deleting) | records |
| A "Clear History" that goes on | `$XDG_DATA_HOME/podokes/clearing.json` | JSON |
| The key of the drives' hashes, random for each installation | `$XDG_DATA_HOME/podokes/identity.key` | 32 bytes |
| Test directories still to remove | `$XDG_STATE_HOME/podokes/pending.json` | JSON |

- Files are written by atomic replace, off the main thread, and read with a size cap.
- A file that does not parse is kept, reported once, and ignored; it is never overwritten by a
  default.
- Formats carry a version number from the first release.
- Shared results and exports are built from a run record, by the allowlist below.

### What is shared

The card, the text, JSON and CSV are made from one value (`src/share.rs`), filled field by field
from the record. None of them sees the record.

**Never in it**: the path, the label, the UUID, the server, share or dataset of the place, the
serial number or its hash, the names of the computer and of the user, the ID of the run, the release
of the kernel, the free text of a failure (its kind is there) and the time zone. **Two exceptions**
are texts of others and can hold anything: the model of the drive and the note.

A field that is allowed can still hold what is not, so the texts are checked:

- The filesystem is one of the names that `words::place::file_system` knows, else "other".
- The version of fio is made from its numbers. That of Podokes is one of the three forms that
  `meson.build` makes, `X.Y.Z`, `X.Y.Z-devel` or `X.Y.Z-` with the short hash of a commit; the last
  two are given as `X.Y.Z-devel`. Anything else is "version not recorded".
- The model is given for NVMe, SATA, USB and SD or eMMC only, with at most 64 characters and no
  control characters, and only when everything it is compared with is known. From the record: the
  label, the path and its folders, the server or dataset, the UUID, and the words of the model,
  hashed with the key of the installation, against the serial hash. From the computer: its name, the
  login and the home folder of its user, and the identifiers of the drives that are there.
  `Identity::read` and `Inventory::gather` say what they could not read; a file that does not exist
  is not missing. A record without a serial hash is incomplete, unless its drive is there and has no
  serial number. So is that of a USB drive whose hash covers more than one serial number, or does not
  say so, unless that drive is there: nothing in a model can be compared with such a hash.
- With a hit, or with something missing, the model is "Drive". The dialog says why, and the commands
  do on standard error. A name that the computer had once is not found, so nothing promises more
  than that the model is shared as the drive reports it.
- The note goes out as it was written, only with the switch of the dialog or `--note`.

**JSON** has `"format": 1` of its own and everything that was measured: the kind and the settings,
the fields `podokes` and `fio` with the versions that measured (null when not known), the start in
UTC, each repeat with its job, counters and check, the seconds, the gaps and the end. Amounts are in
bytes, and a time is an object with `secs` and `nanos`, as in what `podokes run` prints. `note` is
there only when it is asked for.

**CSV** is in English, with fixed columns, decimal points and the quotes of RFC 4180. Its columns
include `podokes_version` and `fio_version`. What is said of the whole test comes first and is the
same in every line. Then a quick test and block sizes have a line for each repeat, and a sustained
write one for each second and each gap. Its `drive_wrote_bytes` is what the drive had written since
the start; it is empty from the first gap on whose bytes are not known. A sustained write without a
second has one line. The note, when it is asked for, is the last column. A note or a model that a
spreadsheet would take for a formula gets an apostrophe before it.

## Desktop integration

- **Single instance** through `GApplication`; a second start presents the window.
- **During a run** the application holds itself and inhibits suspend and idle through GTK, which
  uses the Inhibit portal. There is no background mode: closing the window asks first and stops the
  test.
- **Notifications**: `gio::Notification` when a run ends while the window is not in front, with the
  drive and the main result or the failure, and a default action that shows the result.
- **Power saver**: `GPowerProfileMonitor`, through its portal, for the warning before a start; the
  power source comes from `machine`.
- **Files**: saving an image, text or export goes through the file chooser portal; "Another Folder…"
  goes through the folder portal and is marked as reached indirectly.

## Untrusted input

fio's output, a file in the data directory, a `/sys` file and a mount table entry are all input that
can be wrong.

- Parsers are strict about what they use and ignore what they do not know. Sizes are capped. No
  parser panics; the lints deny `unwrap` and `expect` outside tests.
- fio's JSON is trusted for its numbers only after its job name and options match the job that was
  started.
- Mount points, model names and labels are shown as text, never as markup, and escaped in paths and
  file names.

## Errors and logging

- `thiserror` enums in every crate; no `anyhow`.
- `tracing` to standard error, filter from `RUST_LOG`, logged once where an error is handled.
- **The diagnostic log** (`src/log.rs`) is a ring in memory of the last events since the start, and
  the only log that a support report has. `diagnostic!` adds an event with a name and fields. A field
  takes a type of the sealed trait `Safe` only: a count, a flag, a version or one of a few kinds. A
  text does not compile, so no path, name or message of an error can get there. Nothing else that is
  logged enters it.
- What reaches the user: a toast for something that happened, a banner for a condition that lasts, a
  dialog when a decision is needed, a status page when a page has nothing to show and can say why.
- A problem during a test is a result of the run (failed, with the reason), not an error dialog.

### The support report

"Save Support Report…" and `podokes report` make one archive in English (`src/report.rs`),
`podokes-report-<date>.tar.gz`, for whoever reads the issue, as in Cautes:

- `README.txt` begins with the summary, which "Show the Report" shows: the versions of Podokes, fio,
  the runtime, Flatpak and the kernel, the distribution, the architecture, the places and drives
  without serial numbers or place names, and the last results. Then it says what each file is and
  what was left out.
- `recording/` is what Podokes reads of the machine, by `machine::capture`, which is read back from
  the archive's files and checks itself. Unlike the recordings of the test data it has no names of
  places either: `Source::without_place_names` replaces the folders and the labels of the places.
  Names of logical volumes stay.
- `log.txt` is [the diagnostic log](#errors-and-logging) of the session. A test that could not start
  is no record, so only this has it.
- `results/result-<n>.json` are the last five results, the last test first, with their settings,
  their values and how they ended, as [what is shared](#what-is-shared), without notes. fio's own
  output is not kept, so it is not there.

**Before the archive is made** every file and its name are searched for what identifies the
computer: the serial numbers and the other identifiers of its drives, and the home folders. The
names of the computer and of its user can be ordinary words, which a kernel file may have by
chance. They are looked for as whole words in every text that others wrote, and in the recording
by the check of `machine::capture`. `README.txt` says so, and counts only what every file was
searched for. A hit refuses the report, and so does a name of the computer or
the user that is not known. An archive above 20 MiB is refused too, since it could not be attached
to an issue.

It is made on the blocking pool, never while a test runs, and saved by the history's worker. A demo
has no recording, because its computer is made up.

## Sandbox, distributions and architectures

- **Permissions**, these and no others: `--share=ipc`, `--socket=fallback-x11` and
  `--socket=wayland` for the display; `--filesystem=/media`, `--filesystem=/run/media` and
  `--filesystem=/mnt` for the drives; `--filesystem=/run/udev:ro` for the UUIDs and partition types
  that `/sys` does not have, and later for the labels of ZFS; `--filesystem=/sys/fs/btrfs:ro` for
  the devices of a Btrfs filesystem, because the sandbox has no `/sys/fs`. No network, no devices,
  no session or system bus names beyond the portals
  ([spike 1][spike-1]). The `permissions` meta-test holds both
  manifests to this list; the Devel one adds variables of the environment.
- **Btrfs loaded late**: Flatpak leaves out a folder that does not exist when the application
  starts. If the kernel's Btrfs module is loaded after that, the drive behind a Btrfs place stays
  unknown, "Cannot be verified", until Podokes is started again.
- **Modules**: libaio, fio 3.43 built with only the engines needed (io_uring, libaio, psync), then
  the application. The licences of both are installed with them. fio's is the GPL, version 2 only,
  and libaio's the LGPL, version 2.1; fio runs as a program of its own, so the application's licence
  is not affected. `scripts/fio-check.sh` proves that the bundled fio runs a direct job with
  io_uring or libaio, in `meson test` of the Devel build and, through `make smoke-test`, in the
  installed application. `meson test` also gives it every job of the three tests, through the guard.
- **Distributions**: the same program with the distribution's fio (at least 3.41) and no other
  runtime dependency; the folder restrictions of the sandbox do not apply there, so the places are
  those of the [native rule](#which-mounts-are-places).
- **Architectures**: x86-64 and aarch64, both built and tested in CI on native runners, which run a
  short fio job on the runner's disk in the Flatpak. Before the first CI run, on 2026-12-25, aarch64
  was built on the development machine under emulation. qemu has neither io_uring nor libaio, so
  `fio-jobs` of `meson test`, the jobs through the guard, cannot pass there: it fails, it is not
  skipped.

## Testing

| What | How |
| --- | --- |
| `machine` | Recorded trees of the setups the research measured (the encrypted and plain NVMe, the SATA SSD, the USB SSD with NTFS and Btrfs, the stick, the hard disk, both laptops, a network share, ZFS on castor) as fixtures; every reader runs against each. A capture tool records a tree and strips serial numbers |
| Schedules, verification, analysis | Unit tests of pure functions; the recorded runs and curves of spikes 2, 4 and 5 as test data |
| Runner | A fake fio: a small test program that follows a script (results, an error, a crash, a hang, ignoring SIGTERM), run by the real runner with a fake clock |
| Real fio | Every job of the three tests, shortened, with io_uring and libaio, on a file in the build directory (`bench/tests/real_fio.rs`): in `meson test` of the Devel Flatpak on both architectures, and by hand with `PODOKES_FIO=/usr/bin/fio cargo test -p bench --test real_fio -- --ignored` |
| Run records | Replay of recorded journals; a record cut off at every line loads as a failed run and never fails to load |
| Application logic | Tests without a display: GSettings with the memory backend, list models |
| The application on its window | `src/window/check.rs`, run by `scripts/demo-check.sh` with a fake fio and a computer that is made up; those of when the settings are written with the keyfile backend, each in directories of its own |
| Interface | A development-only demo mode: the drives A to H of the brief, recorded or built by hand, and scripted runs behind the real interface. It is what the review controls of the prototype are, and it makes the screenshots |
| The repository | The `meta` workspace |

Two development-only entry points run before GTK starts, as in GX52 and Cautes: the demo mode, and a
harness that runs a test from the command line and prints its events. So far the harness has
`podokes harness test-file --place PATH --size N [--keep]`, which writes a test file in the folder
of a run and leaves it there with `--keep`; `podokes harness jobs --place PATH [--engine NAME]`,
which runs each job of the quick test once on files of 64 MiB, with the installed fio and guard;
`podokes harness run`, which takes the options of `podokes run` and prints every event as it is;
`podokes harness warnings --place PATH`, which prints what a test there would warn of before its
start; `podokes harness replay RUN`, which reads the record of a run and prints as JSON what it
gives; and `podokes harness clean`, which removes what earlier runs left.

### The demo mode

`GSETTINGS_BACKEND=memory podokes demo [--machine ID] [--place ID] [--state ID]`, in development
builds only, opens the real window on a computer that is made up. The IDs are those of the tables in
the roadmap, for [M3][roadmap-m3] and
[M4][roadmap-m4]; a state that needs another place goes there. The section
"Demo" of the primary menu holds the review controls of the prototype.

- **The computers** (`src/demo/hardware.rs`) are trees of `machine::synthetic`, seen from inside the
  Flatpak. The places worker reads them as it reads a real one, and plugging a drive in or out
  changes the tree and asks for a look.
- **The runs** (`script.rs`, `player.rs`) are the events the runner would tell: the steps are those
  of the real `Schedule`, the verdicts those of `Check::of`, the speeds the prototype's. Everything
  is computed in whole numbers, so two runs of a drive are equal.
- **The files** are in a temporary directory that goes with the demo: the records, which
  `bench::record::Recorder` writes as those of a real run, the locks and `pending.json`. A test that
  ends in the demo gets a record too, off the main thread and with an ID that no other had, so it can
  be marked, noted and deleted. The next state makes its history anew when anything of it was
  changed. Without the settings in memory the demo refuses to start, and it runs beside an
  application that is open.
- Its words are translated like all others; the IDs are not.

`podokes demo --capture DIR` (`src/demo/capture.rs`) takes a picture of every pair of state and
place in its manifest, as `<state>-<place>-<width>-<style>.png`, and quits. Every pair is taken wide
and light. One of each state is taken narrow and dark too, and so are the few whose page is built in
another way (`ALSO_WHOLE`): stock widgets look the same in every place, so more pictures would show
the same again. A driver without GTK keeps the order: put the state up, look until it is ready, wait
for the frames that draw it, look again, save. A picture is ready when the text on the screen is
that of its state: its own page, the name of the place, the model of its drive, the places and the
number of results in the sidebar, and the row that is selected there. What stands there is read from
the widgets and compared with what the demo knows of its computers, never with the state the window
was given. A state whose page the capture does not know is never ready, and a picture that is not
ready in 20 s ends the capture with an error that names it and what was missing. `--never-ready`
adds one, to see that; `--list-shots` prints the names of the files. With `--store` it takes the
six screenshots of the store listing instead (`STORE` in `src/demo/capture/manifest.rs`), in a
window of 1000 × 700, under names of their own and without the stripes of a development build; the
two with a graph are scrolled until it is whole. `--store-dark` takes the same six in the dark
style, for the site and the README. A test compares the manifest with the tables of the roadmap, up
to the last task whose pairs are due.

`make demo-capture` installs the Devel Flatpak and runs that in it on a headless compositor, in a
D-Bus session, a runtime directory and an environment of its own, with the fonts, the scale and the
renderer fixed, so two captures of the same build are equal byte for byte. `make screenshots` does
the same with `--store` and `--store-dark` ([release.md][release-screenshots]).

`make demo-check` (`src/demo/stage/check.rs`) starts the application of the Meson build in a test,
on a headless compositor, and works the controls by the actions of the menu: another computer brings
its places and its history, the last of several quick choices counts, the window gets narrow and
dark, a test that starts takes the place of the one before, and a run follows the switches for other
programs and for the memory and ends when its drive is unplugged. A test is started from the page of
a place, which gives way to that of the test, and the others offer it in a banner; and the page
follows the settings and the conditions. It looks with the rules of the capture. While a test runs
it counts the frames the window draws: only a new value may cause one. Every result of a history
with a damaged record and one that died is opened from its row. `src/demo/stage/check/history.rs`
reads and searches 1,000 results and measures how long the window does not answer, and deletes
results in every way that the page allows. `src/demo/stage/check/results.rs` types notes, with the
lock of the history free and held, marks a baseline from the page and from the dialog, and runs
tests again from their results.

The tests of `src/window/check.rs` open the application itself. One starts a test without a fio,
which writes nothing, and finds the reason in the answer. The others work on a made-up computer
whose files are in a temporary directory, with the real runner and guard and a fio that follows a
script: they stop a test, take its drive away, and close the window with a value measured and
without one. The dialog of a sustained write is opened there too: what is typed stays, and no more
is started than the place has room for. The one of the graph (`src/window/check/graph.rs`) draws it
wide and narrow, light and dark, in both directions of the text and in both contrasts, moves the
pointer over it, and counts its drawings: `DEMO_CHECK_PICTURES=DIR scripts/demo-check.sh _build`
keeps its pictures. A row of the table opens and gives its commands to the clipboard. One runs
`podokes run` on the same files, and opens what it wrote from the history.

`src/demo/stage/check/grid.rs` clicks the switch of a quick test that has ended, and finds the choice
in an open dialog and after the next test, no switch where there is no grid, and every answer shown
from its top. It measures the bars in what is drawn, mirrored too.

Three more look at every state of the demo, or at the main ones, as people use them
(`src/demo/stage/check/`):

- `layout.rs` reads where each text is, in the usual, the large and the mirrored window, wide and
  narrow: none is cut off, lies over another or leaves the window. `DEMO_CHECK_PICTURES` keeps a
  picture of each.
- `keyboard.rs` presses real keys. Tab reaches everything that can be pressed, and is neither lost nor
  trapped; the arrows go through the lists; at each stop a screen reader has a name for the focus. The
  shortcuts do what [ui.md][ui] says, and nothing over a dialog. A test is started,
  watched, read and shared, and two results are compared, without a pointer.
- `reader.rs` reads the tree that assistive technology gets, over the accessibility bus as a screen
  reader does: what takes the focus has a name of its own, a value is one sentence, a picture that
  says nothing is not there, and a graph has its summary.

The last two need an X server, on which `scripts/demo-desktop.py` presses the keys, and an
accessibility bus. The script starts both for itself, in the session of the check.
`DEMO_CHECK_ONLY=keyboard scripts/demo-check.sh _build` runs one check alone.

The target runs the check of the controls, that of the grid and these three again with faults planted
in them: another page over that of a state, a text without room, a button that keeps the focus and
one without a name, and one in each part of what is checked of the grid, its switch by the keyboard
and its tiles for a screen reader included. Each has to fail for its fault.

### The command line

`podokes <command>` is taken before the harness, the demo and GTK, in every build, as in Cautes.
With Flatpak the command is `flatpak run com.leinardi.Podokes <command>`. Text is translated, JSON
is not.

- `podokes run TEST [OPTIONS]` runs a test as the window does, records it in the history, and prints
  its progress and results. TEST is `quick`, `block-sizes` or `sustained-write`.
- `podokes help [COMMAND]` and `--help` print the options.
- The others use what the window uses, need no display and change nothing in the history:
  - `podokes places [--json]` lists the places with their drives and, for each test, whether it can
    run there with the usual settings or why not, in the words of the window. As there, no test runs
    in a place without room for the quick test. In the JSON the reason is in English. No serial
    number is in it.
  - `podokes history [--json]` lists the results with their notes, each with as many digits of its ID
    as name it; `podokes history <id> [--note]` prints one as the text for forums, with a line end
    after it.
  - `podokes export <id> [--csv] [--note]` prints the bytes of its JSON or CSV file to standard
    output, which works from the Flatpak too.
  - `podokes report [-o FILE]` saves the support report, without `-o` in the current directory, and
    in the Flatpak in the directory of the history, whose path is the same outside of the sandbox.
    It prints where. There it replaces nothing: a second one of the day gets a number. FILE is
    replaced if it is there. In the Flatpak it has to be below `/media`, `/run/media`, `/mnt` or the
    directory of the history. Any other folder, such as the `/tmp` of the sandbox, would be gone
    with it, so it is refused with status 1. It holds `history.lock`, so no test starts meanwhile;
    while one runs it ends with status 4 and writes nothing.
  - The help of `history` and `export` says "The drive’s model is shared as the drive reports it",
    and that of `--note` "The note is shared as you wrote it". That a model is left out, and why, is
    said on standard error, as is a note that was asked for and is not there. When the notes cannot
    be read, `--note` prints nothing and ends with status 1.
  - An ID can be shortened to 8 or more digits as long as only one result has it. One that fits two
    names both, and ends with status 1, as one that is not found does. What a "Clear History" that
    was cut off removes is not found either.
  - The JSON of `places` and of the list of `history` have `"format": 1` of their own.

| Option of `run` | For | Meaning |
| --- | --- | --- |
| `--place PATH` | every test | One of the places `machine` lists; the application's own storage without |
| `--limit SIZE,TIME` | every test | The most the whole run writes and the longest it takes, as `4GiB,30s`: see [the runner](#the-runner) |
| `--json` | every test | Lines of JSON instead of text |
| `--file-size SIZE` | `quick` | `automatic` (the default), `64MiB`, `256MiB`, `1GiB` or `4GiB` |
| `--rounds N` | `quick` | 1 to 9, 5 without |
| `--reading-only` | `quick` | Writing is not measured |
| `--workload NAME` | `quick` | One of `large-many`, `large-one`, `small-many` and `small-one` |
| `--time TIME` | `sustained-write` | `1m` to `4h`, 2 minutes without |
| `--amount SIZE` | `sustained-write` | A size, or a share of the capacity as `10%`, which is the default |

Sizes are whole MiB or GiB, times whole seconds, minutes or hours.

- **Exit statuses**: 0 every step ran; 1 something went wrong; 2 the test failed; 3 it was stopped,
  or reached its limit before its last step; 4 it was refused, because another test runs, because
  Podokes is still saving a change of the history, or because it cannot run in that place; 5 its
  results were not recorded; 64 the command line is wrong.
- **The warnings before a start** are those of the battery and of the power saver, in the words of the
  window, on standard error, so that neither the text nor the JSON on standard output changes. Those
  of a busy drive and a busy processor need two looks 5 s apart, which the command line does not wait
  for; what other programs did during the test is told with the result. The desktop has 0.2 s to
  say that it saves power, and a test waits 1 s at most for one that hangs.
- **Ctrl+C** stops the test and keeps what was measured, as SIGINT and SIGTERM do. On a terminal it
  is read as a key (`bench::terminal`): under `flatpak run` a signal would end the wrapper of the
  sandbox too, and the shell would have the terminal back before the test has ended.
- **JSON**: a line `{"format": 2, "event": …}` for each `RunEvent` but those of the moment, then
  `{"format": 2, "end": …}` with the description of the run, the directory of its record, how it
  ended, the results, and how many lines were left out. A test that does not begin gives one line
  with `refused` or `error`; a command line that is wrong gives text only.
- **What comes from outside**, such as the path of a place, is written with its control and
  direction characters as escapes in the text (`words::format::printable`), so a name cannot change
  what is said around it.
- **A value with fewer repeats** than the heading of the table says, as a stop in the middle of a
  round leaves it, is named below the table with its own count.
- **The output never holds up the test**: a thread of its own prints from a bounded queue
  (`src/cli/printer.rs`). What standard output is too slow for is left out and counted.
- The run's own count of what it wrote is told apart from what the drive counted for all programs.

## Decided during implementation

Left open on purpose, each settled by the first task that needs it:

- The exact provisional thresholds of ui.md, checked on real drives.

[prototype]: https://github.com/leinardi/podokes/tree/main/art/prototype
[reference]: https://github.com/leinardi/podokes/blob/main/docs/internal/research/02-reference.md
[release-screenshots]: https://github.com/leinardi/podokes/blob/main/docs/internal/release.md#screenshots
[research]: https://github.com/leinardi/podokes/blob/main/docs/internal/research/README.md
[research-tests]: https://github.com/leinardi/podokes/blob/main/docs/internal/research/README.md#the-tests
[roadmap-m3]: https://github.com/leinardi/podokes/blob/main/docs/internal/roadmap.md#m3-the-window-and-the-quick-test
[roadmap-m4]: https://github.com/leinardi/podokes/blob/main/docs/internal/roadmap.md#m4-block-sizes
[roadmap-m5]: https://github.com/leinardi/podokes/blob/main/docs/internal/roadmap.md#m5-the-sustained-write
[roadmap-m6]: https://github.com/leinardi/podokes/blob/main/docs/internal/roadmap.md#m6-comparison-sharing-and-the-rest-of-history
[spike-1]: https://github.com/leinardi/podokes/blob/main/docs/internal/research/spikes/01-fio-flatpak.md
[spike-2]: https://github.com/leinardi/podokes/blob/main/docs/internal/research/spikes/02-fio-control.md
[spike-3]: https://github.com/leinardi/podokes/blob/main/docs/internal/research/spikes/03-drive-behind-folder.md
[spike-4]: https://github.com/leinardi/podokes/blob/main/docs/internal/research/spikes/04-repeatability.md
[spike-5]: https://github.com/leinardi/podokes/blob/main/docs/internal/research/spikes/05-sustained-write.md
[ui]: https://github.com/leinardi/podokes/blob/main/docs/internal/ui.md
