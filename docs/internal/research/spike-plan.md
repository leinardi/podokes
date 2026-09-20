# Spike plan

Written on 2026-09-20, for review. These spikes answer what has to be known before the interface
brief and the architecture are written. The starting point is the [brainstorm](../../brainstorm.md)
and its Flatpak test, whose results are not repeated here.

## Rules

- **Temporary files only.** Each run creates its own directory, `podokes-spike-<random>`, writes
  nowhere else and removes it at the end, after a failure too. Nothing is written to a raw device.
- **No root.** Installing a package or formatting a drive is the maintainer's step, or done after
  asking.
- **Limits.** At most 20 GB written per drive over all spikes, with two exceptions to approve: 40 GB
  on the NVMe drive, and 100 GB more on the SATA SSD for spike 5. A run does not start if it would
  leave less than 10 % of the filesystem free. The root filesystem of the development machine is 98
  % full and is never a target.
- **No benchmark next to a build.** A run records the load average and the other I/O on the drive,
  and is thrown away when the machine was busy.
- **A check has to be able to fail.** Where a spike claims to detect something, it is also shown a
  case that has it and a case that does not.
- **Records.** Tools go to `spikes/<number>-<name>/`, findings to
  `docs/internal/research/spikes/<number>-<name>.md`, raw results to `~/.cache/podokes-spike`. A
  finding says what was not shown as well as what was.

## Spike 1: fio in a real Flatpak

**Question.** Does a bundled fio measure the same as the host's, with only the permissions we plan?
The earlier test ran the host's binary in a bare runtime.

**Method.**

- A small Flatpak on the GNOME 51 SDK with fio 3.43 and libaio as modules, built offline. fio is
  configured with only the engines needed: io_uring, libaio and psync.
- Permissions: `/media`, `/run/media` and `/mnt`, and nothing else for files.
- The same fio version is built for the host. Both run the four quick-test workloads, alternating,
  on app-private storage (the encrypted home) and on a drive below `/media`.
- Access: a drive plugged in after the application started, and one that is mounted under
  `/run/media` when that directory did not exist at the start.
- What fio does when io_uring is blocked, as hardened systems do, and whether libaio then works.

**Decides.** The fio module, the engine and its fallback, and whether a newly mounted drive needs a
restart of the application.

**If it fails.** If the medians differ by more than the spread of repeated runs, find the cause
before going on. If late mounts stay invisible, the interface has to say so, which the brief must
know.

## Spike 2: fio as an engine

**Question.** Can an application drive fio reliably: live values, stop, errors and clean-up?

**Method.**

- **Live values:** JSON with `--status-interval`, against the kernel's counters read by us. Which is
  steady enough for a graph that moves every second or faster?
- **Stop:** SIGINT, SIGTERM and SIGKILL during layout, during a run and between jobs. How long does
  it take, what JSON is left, which processes and files remain?
- **Errors:** a full disk, a read-only folder, no `O_DIRECT`, a limit on open files. Pulling out a
  USB stick during a run is tested in the USB session.
- **Cost:** processor use per workload with fio's default buffers, `--refill_buffers` and several
  jobs. Is fio the bottleneck on the NVMe drive?
- **Versions:** the JSON of fio 3.43, the host's 3.41 and the oldest version in a distribution we
  want to support, to set a minimum for packagers.

**Decides.** The protocol between the application and fio, the clean-up after a crash, the minimum
fio version, and the options every job gets. The recorded outputs become test fixtures.

## Spike 3: from a folder to a drive, and is the result real

**Question.** For which setups can we name the drive behind a folder, and prove that the data came
from it?

**Method.** For every setup in the table, inside the sandbox and on the host:

- follow the folder to its filesystem, block device and physical drive; read model, link speed and
  width, also under load, since a drive may slow its link when idle;
- compare the bytes fio reports with the drive's counters for a direct read, and for a buffered read
  of a cached file. The first must pass and the second must be flagged;
- check whether direct I/O is accepted, refused or silently cached.

| Setup | Where |
| --- | --- |
| ext4 on LVM on LUKS, NVMe | this machine, `/home` |
| ext4, NVMe, no encryption | this machine, `/media/Steam` |
| ext4, SATA SSD | this machine, `/media/Dati_ext4` |
| exFAT, USB stick | USB session |
| ext4, USB hard disk | USB session |
| NTFS and Btrfs, USB SSD | USB session |
| A second machine with another NVMe drive | laptop 1 |
| ZFS | castor |
| A network share | this machine, from castor |

**Decides.** When a result is "verified", "from a cache" or "cannot be verified", and whether
UDisks2 is needed at all. The `/sys` trees are recorded with the tools of the `machine` crate of
Cautes, and become the demo drives and the test fixtures.

## Spike 4: how repeatable is a result

**Question.** When may the application say "faster" or "slower", and how long must a test run?

**Method.** On the encrypted NVMe, the plain NVMe and the SATA SSD:

- ten complete quick tests each (five on the plain NVMe partition), with the write size at 512 MiB
  for the two sequential rows, 128 MiB for random writes at depth 32 and 32 MiB at depth 1 (about
  1.2 GB a test);
- **same against same:** compare runs of the unchanged drive with each other. Every "faster" or
  "slower" is a false alarm;
- **same against slower:** read tests capped by fio at 95 % and 90 % of the median. Every "no
  difference" is a miss;
- try simple rules on this data: a fixed percentage, the overlap of the ranges, and the median with
  the spread of the repeats. The simplest rule with few false alarms wins;
- shorten the recorded runs to find the shortest time that gives the same answer;
- time a block-size curve from 4 KiB to 16 MiB (13 sizes, read and write) at that length.

**Decides.** The number and length of repeats, the rule for "no meaningful difference", the default
test size and the duration shown before a start.

**Needs** about one hour with this machine otherwise idle, other agent sessions included.

## Spike 5: sustained write

**Question.** Can the drop after a drive's fast cache is full be found and explained, with a write
limit people accept?

**Method.**

- Write once, sequentially, with one sample a second from the drive's counters: the USB stick and
  the USB hard disk up to 10 GB each, and the SATA SSD on `/media/Dati_ext4` up to 100 GB.
- Stop the first time the speed has settled after a drop; otherwise at the limit.
- Try the rule that finds the drop on these curves, and on the hard disk, which has no such cache
  and must give none. Slow decline and a single short stall must not count as a drop.

**Decides.** The default write limit, the rule for the drop, what the view says when the limit comes
first, and how the graph is sampled.

**If no drive shows a drop** within its limit, the rule is tested on made-up curves only, and the
finding says so.

## Devices and writes

| When | Device | What I need | Written |
| --- | --- | --- | --- |
| First session | This machine, its mounted drives | Approval of 40 GB for the NVMe drive; one idle hour for spike 4 | Up to 40 GB on the NVMe drive, both partitions together; up to 20 GB on the SATA SSD |
| First session | The same SATA SSD, spike 5 | Approval for this one drive | Up to 100 GB more |
| USB session | A USB 3 stick | Plugged in; **it is erased** | Up to 15 GB |
| USB session | An external hard disk | Plugged in, with 20 GB free; not erased | Up to 15 GB |
| USB session | An external SSD | Plugged in; **it is erased**, for NTFS and then Btrfs | Up to 10 GB |
| Laptop session | Laptop 1 | Switched on, on mains, with SSH | Up to 2 GB |
| Server session | castor | Approval at that moment; one dataset or folder to use | One file of 1 GiB |

- The two NVMe partitions share one drive. Spike 4 runs ten quick tests on the encrypted one and
  five on the plain one, about 19 GB together; spike 1, the block-size curves and the test files
  themselves take the rest.
- `mkfs.btrfs` is not installed here: the USB session needs the package `btrfs-progs`.
- castor is in production. Nothing is installed there, and its pools, settings and services are left
  alone. Laptop 2 and pollux are not needed.

## Order

1. Spikes 1 and 2 on this machine.
2. Spike 3 on this machine, then spike 4 in an idle hour, then spike 5 on the SATA SSD.
3. The USB session: spikes 1, 2, 3 and 5 in one sitting.
4. Laptop 1, then castor. Both serve spike 3 only.

The interface brief can be written after step 3. Only the wording for ZFS and network shares waits
for step 4.

## Not covered

- **aarch64:** waits for CI.
- **Flathub's opinion on the permissions:** a submission is optional and comes later. The spikes use
  the smallest set that could be accepted.
- **RAID, multi-drive Btrfs and bcache:** shown as "cannot be verified" unless spike 3 gives a
  reason to do more.
- **Battery drain and temperature** during a run.

## Done when

Each spike has its finding and a decision, the open questions of the brainstorm are answered or
moved to the roadmap with a reason, and the research index lists the decisions.
