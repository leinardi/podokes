# Podokes: brainstorm

These are the first notes, from before anything was built, with research and measurements from
2026-09-19. Download counts, stars and issue states go stale. What was decided since is in the
[index of the research](internal/research/README.md).

## The idea

Podokes is a disk benchmark for Linux that you can trust: the simplicity of CrystalDiskMark, the
block-size curve of ATTO, and a check that each number really came from the disk.

- **Stack:** Rust, GTK 4 and libadwaita, with fio doing the measuring.
- **Distribution:** Flathub is the main channel.
- **Audience:** people checking a new SSD, USB stick or enclosure, or comparing before and after a
  change. It is a tool people open a few times a year, so expect a modest audience.
- **Positioning:** a polished companion to GtkStressTest. A plain KDiskMark clone in GTK would gain
  only native looks.

## Name

**Podokes** comes from *podōkēs* (ποδώκης),
"swift-footed", an epithet Homer uses for Achilles.

- **For:** accurate story, distinctive, and it fits next to Cautes. No GitHub repository, Flathub
  app, crate or Ubuntu package with the name turned up, and no software in a web search. This was
  not a trademark check.
- **Against:** the pronunciation is unclear (roughly "po-DOH-kess"), "pod" suggests containers or
  podcasts, Italian speakers may think of *podologo*, and nothing hints at disks.
- **Mitigation:** use a subtitle such as "Benchmark your drives", and put "disk benchmark" in the
  summary and keywords.
- **Test before committing:** say it aloud to two or three people and ask them to spell it.
- **App ID:** `com.leinardi.Podokes`.
- **Icon ideas:** a winged foot or running sandal on a drive. *Podokesaurus*, a small dinosaur named
  from the same word, could be a mascot.

Alternatives considered:

| Name | Meaning | Verdict |
| --- | --- | --- |
| Laelaps | The hound that always caught its prey | Fallback. Easier to say, a few small projects use it, no crate with that name |
| Talaria | Hermes' winged sandals | Best icon, but many projects use it, including Linux desktop apps, and the crate name is taken |
| gfio | Working name | Rejected: fio ships its own GTK GUI called `gfio` |

## Existing tools

| Tool | Strengths | What it leaves open |
| --- | --- | --- |
| [KDiskMark](https://github.com/JonMagon/KDiskMark) (C++/Qt, fio) | Familiar CrystalDiskMark grid, presets, reports, TUI since 3.3.0. Active, 1,753 stars, 4,033 Flathub installs in the last month and 239,322 in total | No graphs, history or comparison |
| [pkgshed/diskbench](https://github.com/pkgshed/diskbench) (Go, fio) | Closest on analysis: cache-cliff detection, block-size and queue-depth scaling, percentiles, temperature, up to eight runs compared with a baseline, plain-language readings | CLI with a browser report, not a desktop app |
| [JDiskMark](https://github.com/JDiskMark/jdm-java) (Java) | Graphs, saved benchmarks, drive model detection, CLI | Not a native GNOME app |
| GNOME Disks | Preinstalled on many desktops, transfer-rate and access-time graph | Writes that look low on fast drives and a graph without labels, see below |
| [fio-plot](https://github.com/louwrentius/fio-plot) | Charts from fio output | Command line only |
| [f3](https://github.com/AltraMayor/f3) and its front ends | Fake-capacity detection | Different job |

No native GTK app combining these features turned up. That is a search result, not proof.

### What to borrow from Windows

This table was not checked against the tools.

| Tool | Worth borrowing |
| --- | --- |
| CrystalDiskMark | One-click read/write grid: 1 MiB sequential at QD8 and QD1, 4 KiB random at QD32 and QD1. Choice of target, size and run count. MB/s, IOPS and latency |
| ATTO Disk Benchmark | Throughput by block size |
| AS SSD | Copy profiles (few large files, many small files, mixed), effect of compressibility |
| HD Tune Pro | Whole-disk transfer graph. Belongs in a diagnostics tool |
| PCMark 10 / 3DMark Storage | Tests that answer a concrete question, such as copying a folder of photos |
| Microsoft DiskSpd | Reproducible parameters, machine-readable reports, p99 latency |

## Product

Pick a drive in the sidebar, then use one of four views.

1. **Quick test.** The CrystalDiskMark grid with one Start button, or run a single row. Read and
   write MB/s up front, IOPS and latency in the details. Each row has a plain name, such as "Small
   files, one at a time".
2. **Block sizes.** ATTO-style read and write curves from 4 KiB to 16 MiB, marking where speed
   levels off.
3. **Sustained write.** A live graph with an explicit write limit. It shows when speed drops and
   what remains, for example 900 MB/s falling to 150 MB/s. If the limit is reached before the cache
   fills, say so instead of implying the drive never slows down.
4. **History.** Every run is saved. Pin a baseline, overlay runs, and see "faster", "slower" or "no
   meaningful difference".

### What sets it apart

- **Verified results.** Compare the bytes fio reports with the kernel's disk counters and flag
  results that came from a cache.
- **Noise-aware comparison.** Repeat runs, show the spread, and don't report a change that is within
  it.
- **Bottleneck hints.** "This PCIe 4.0 SSD is in a 3.0 slot", or "USB drive linked at 480 Mb/s".
- **Shareable result card.** An image with the drive, link and filesystem, plus text and JSON or CSV
  export.

### Record with every run

- Workload settings, fio version, I/O engine, cache mode, and the exact fio command.
- Target path, how it was accessed (direct or portal), filesystem, mount options and encryption.
- Drive model, link speed and width, free space, kernel version.
- Every repeat, not only the median, and whether the result was verified.

### Safety and trust

- Never ask for root.
- Show the target, estimated time and data to be written before starting, and check free space.
- Say "creates a temporary file; your files aren't touched". Use a unique file name and clean up
  after completion, cancellation or a crash.

## Lessons from issue trackers

KDiskMark has the richest tracker. The most useful recurring complaint is impossible results, not
missing features.

| Complaint | Issues | Response |
| --- | --- | --- |
| Reads faster than the drive can go: USB, NTFS, ZFS | [#188](https://github.com/JonMagon/KDiskMark/issues/188), [#154](https://github.com/JonMagon/KDiskMark/issues/154), [#122](https://github.com/JonMagon/KDiskMark/issues/122), [#148](https://github.com/JonMagon/KDiskMark/issues/148), [#103](https://github.com/JonMagon/KDiskMark/issues/103) | Verify against disk counters, flag cached results |
| Root or polkit prompts, and failures in the privileged helper | [#181](https://github.com/JonMagon/KDiskMark/issues/181), [#157](https://github.com/JonMagon/KDiskMark/issues/157), [#169](https://github.com/JonMagon/KDiskMark/issues/169), [#151](https://github.com/JonMagon/KDiskMark/issues/151) | Run as the user, no helper |
| Settings are cryptic and inaccessible | [#178](https://github.com/JonMagon/KDiskMark/issues/178) | Plain labels, explanations, screen reader support |
| CPU limits fast writes because of `--refill_buffers` | [#175](https://github.com/JonMagon/KDiskMark/issues/175) | Don't refill by default, warn when the CPU is the bottleneck |
| One core pinned, low random results | [#50](https://github.com/JonMagon/KDiskMark/issues/50) | Report CPU use, choose job counts with care |
| Multi-job results halved | [#137](https://github.com/JonMagon/KDiskMark/issues/137), [#182](https://github.com/JonMagon/KDiskMark/issues/182) | Use `--group_reporting` and test the parser against known output |
| Btrfs compression skews results | [#136](https://github.com/JonMagon/KDiskMark/issues/136) | Incompressible data, show the filesystem |
| Copy-on-write filesystems | [#141](https://github.com/JonMagon/KDiskMark/issues/141) | Consider a no-CoW test file, and record the choice |
| Large test size has no effect, because the time limit ends the run first | [#149](https://github.com/JonMagon/KDiskMark/issues/149) | Show what will really be written, and keep sustained write separate |
| "Destroys data" prompt is frightening | [#94](https://github.com/JonMagon/KDiskMark/issues/94) | Friendlier wording, see above |
| Filesystem without `O_DIRECT` | [#108](https://github.com/JonMagon/KDiskMark/issues/108) | Fall back automatically and label the result |
| Which fio command ran? | [#130](https://github.com/JonMagon/KDiskMark/issues/130), [#58](https://github.com/JonMagon/KDiskMark/issues/58) | "Copy fio command" |
| Drives or folders missing from the list | [#177](https://github.com/JonMagon/KDiskMark/issues/177), [#139](https://github.com/JonMagon/KDiskMark/issues/139), [#92](https://github.com/JonMagon/KDiskMark/issues/92) | Explain unmounted drives, allow any folder |
| Samba shares fail or crash the app | [#160](https://github.com/JonMagon/KDiskMark/issues/160) | Handle network paths gracefully, marked unverified |
| Slow startup when an NFS server is offline | [#180](https://github.com/JonMagon/KDiskMark/issues/180) | Query mounts asynchronously, with timeouts |
| HDD tests take hours | [#60](https://github.com/JonMagon/KDiskMark/issues/60) | Time limits and an estimate up front |
| Comparing and sharing results | [#161](https://github.com/JonMagon/KDiskMark/issues/161), [#174](https://github.com/JonMagon/KDiskMark/issues/174) | Local history and result cards |
| Results differ from GNOME Disks on LUKS | [#143](https://github.com/JonMagon/KDiskMark/issues/143) | Show that the target is encrypted |
| Running without a desktop | [#159](https://github.com/JonMagon/KDiskMark/issues/159), [#152](https://github.com/JonMagon/KDiskMark/issues/152) | Keep the measurement core separate from the UI, so a CLI stays possible |

The cause of #188 is not established. It is specific to the Flatpak build, so reproduce it before
assuming that Podokes avoids it.

GNOME Disks:

- [#458](https://gitlab.gnome.org/GNOME/gnome-disk-utility/-/issues/458): writes look far too low on
  fast NVMe drives. The reporter blames a flush after every sample.
- [#466](https://gitlab.gnome.org/GNOME/gnome-disk-utility/-/issues/466): limits too low for modern
  drives, whose caches swallow small transfers.
- [#220](https://gitlab.gnome.org/GNOME/gnome-disk-utility/-/issues/220): the graph has no labels or
  legend.
- [#99](https://gitlab.gnome.org/GNOME/gnome-disk-utility/-/issues/99) and
  [#96](https://gitlab.gnome.org/GNOME/gnome-disk-utility/-/issues/96): requests for random I/O
  tests, latency distribution and saved results.

## Flatpak test

**Question:** does a Flatpak benchmark measure the disk, or the sandbox?

**Answer:** the sandbox costs almost nothing. The folder portal makes most NVMe results wrong.
Podokes is viable on Flathub only with direct filesystem access.

### Setup

- Samsung SSD 990 PRO 4TB, ext4 on LVM on LUKS. These are not the raw speeds of the drive.
- 32 CPU threads, 60 GiB RAM, Ubuntu, kernel 7.0, Flatpak 1.16.6, xdg-desktop-portal 1.21.1, host
  fio 3.41, runtime `org.freedesktop.Platform//25.08`.
- The SSD ran at PCIe 3.0 x4 although it supports 4.0: the port on the ROG Crosshair VII Hero tops
  out at 8 GT/s. This probably explains the read ceiling of about 3.8 GB/s.
- The same 2 GiB file, `direct=1` and the same host fio binary in all three cases. Reads ran for 5 s
  after a 1 s ramp, three times. Writes were limited by size (1 GiB, 128 MiB and 32 MiB), twice. The
  order rotated between repeats. The engine was io_uring unless noted.

### Results

Median MB/s:

| Test | Native | Flatpak, direct | Flatpak, portal | Direct vs native | Portal vs native |
| --- | --: | --: | --: | --: | --: |
| Seq read 1M Q8 | 3761 | 3762 | 3420 | 0% | -9% |
| Seq read 1M Q1 | 2229 | 2246 | 1003 | +1% | -55% |
| Random read 4K Q32 | 649 | 640 | 225 | -1% | -65% |
| Random read 4K Q32 (libaio) | 606 | 584 | 226 | -4% | -63% |
| Random read 4K Q1 | 57.2 | 57.7 | 40.4 | +1% | -29% |
| Seq write 1M Q8 | 3504 | 3441 | 3544 | -2% | +1% |
| Random write 4K Q32 | 340 | 327 | 209 | -4% | -39% |
| Random write 4K Q1 | 148 | 149 | 68.4 | 0% | -54% |

Details:

| Test | Path | Runs (MB/s) | IOPS | Mean latency (µs) | p99 latency (µs) |
| --- | --- | --- | --: | --: | --: |
| Seq read 1M Q8 | native | 3764, 3761, 3247 | 3585 | 2145.3 | 2375.7 |
| Seq read 1M Q8 | flatpak, direct | 3762, 3762, 3388 | 3586 | 2152.4 | 2441.2 |
| Seq read 1M Q8 | flatpak, portal | 3420, 3546, 3304 | 3260 | 2321.8 | 3260.4 |
| Seq read 1M Q1 | native | 2383, 2229, 2146 | 2126 | 392.6 | 522.2 |
| Seq read 1M Q1 | flatpak, direct | 2395, 2246, 1738 | 2142 | 395.0 | 522.2 |
| Seq read 1M Q1 | flatpak, portal | 1086, 1003, 888 | 957 | 996.4 | 1237.0 |
| Random read 4K Q32 | native | 666, 649, 626 | 158544 | 195.7 | 272.4 |
| Random read 4K Q32 | flatpak, direct | 653, 635, 640 | 156350 | 198.4 | 272.4 |
| Random read 4K Q32 | flatpak, portal | 241, 225, 79.2 | 54863 | 565.1 | 766.0 |
| Random read 4K Q32 (libaio) | native | 591, 613, 606 | 147930 | 210.5 | 313.3 |
| Random read 4K Q32 (libaio) | flatpak, direct | 584, 566, 600 | 142618 | 218.4 | 317.4 |
| Random read 4K Q32 (libaio) | flatpak, portal | 220, 226, 232 | 55114 | 563.3 | 749.6 |
| Random read 4K Q1 | native | 57.2, 22.7, 58.6 | 13968 | 64.8 | 152.6 |
| Random read 4K Q1 | flatpak, direct | 57.7, 64.9, 43.6 | 14078 | 64.3 | 80.4 |
| Random read 4K Q1 | flatpak, portal | 39.3, 40.4, 46.0 | 9875 | 80.3 | 112.1 |
| Seq write 1M Q8 | native | 3555, 3453 | 3342 | 2346.9 | 3293.2 |
| Seq write 1M Q8 | flatpak, direct | 3441, 3441 | 3282 | 2384.3 | 4079.6 |
| Seq write 1M Q8 | flatpak, portal | 3555, 3532 | 3380 | 2288.2 | 2818.0 |
| Random write 4K Q32 | native | 329, 350 | 82935 | 380.7 | 442.4 |
| Random write 4K Q32 | flatpak, direct | 315, 339 | 79834 | 395.7 | 617.5 |
| Random write 4K Q32 | flatpak, portal | 213, 205 | 50979 | 607.2 | 819.2 |
| Random write 4K Q1 | native | 150, 145 | 36099 | 22.7 | 31.2 |
| Random write 4K Q1 | flatpak, direct | 146, 151 | 36259 | 22.4 | 31.2 |
| Random write 4K Q1 | flatpak, portal | 69.5, 67.2 | 16689 | 40.0 | 59.4 |

### Reading the results

- Sandboxed direct access is close to native. The small differences are within the noise of this
  test.
- The portal hurts most where latency matters: random I/O and low queue depth. It stayed around
  55,000 random read IOPS.
- Large sequential transfers at QD8 hide the problem, so a sequential-only check would have passed
  the portal.
- One native 4K Q1 read run gave 23 MB/s against 57 and 59 for the others, and one portal 4K Q32 run
  gave 79 against 225 and 241. This is why comparison has to handle noise.
- Disk counters showed the I/O reaching the SSD on every path, so even portal reads were not served
  from the page cache.
- The portal's [FUSE source][portal-fuse] shows why: there is no kernel passthrough, so each request
  goes through a userspace daemon. It does pass `O_DIRECT` on to the real file.

[portal-fuse]: https://github.com/flatpak/xdg-desktop-portal/blob/main/document-portal/document-portal-fuse.c

### What the sandbox allows

| Capability | Result |
| --- | --- |
| `O_DIRECT` with psync, libaio and io_uring | Works, with direct access and through the portal |
| `fallocate` | Works on both |
| Drive model, PCIe link speed, USB bus speed from `/sys` | Readable with no extra permission |
| Filesystem type and source device | Visible with direct access. The portal reports only `fuse` |
| Real host path of a portal folder | Available from the `user.document-portal.host-path` extended attribute |
| `/dev/nvme*` and `/dev/sd*` | Not present |
| UDisks2 | Unreachable by default, needs `--system-talk-name=org.freedesktop.UDisks2` |

### Not tested

- USB drives, SATA SSDs, hard disks and an unencrypted NVMe partition. The portal may be good enough
  for slow drives.
- App-private storage, which should behave like direct access.
- A real Flatpak build with bundled fio. The test ran the host binary inside a runtime.
- Reading disk counters from inside the sandbox. The test read them on the host.

The scripts and raw data are in [`spikes/00-portal-test`](../spikes/00-portal-test/). To repeat the
run, with `DIR` an empty directory that has over 2 GiB free:

```sh
DOC=$(flatpak document-export -t -r -w -d --app=org.freedesktop.Platform "$DIR")
python3 spikes/00-portal-test/bench.py "$DIR" /path/for/results "$DOC"
flatpak document-unexport "$DIR"
```

It writes about 9 GB in total, saves `res.json` in the results directory, and leaves `b.dat` in
`DIR` for you to delete. The disk name `nvme0n1` is hard-coded in the script.

## Technical direction

- **Run fio as a subprocess with JSON output.** Don't write an I/O engine. Bundle fio and libaio in
  the Flatpak, as KDiskMark does.
- **Verify with kernel counters.** Compare sectors before and after each job with the bytes fio
  reports. Other activity on the drive adds to the counters, so far too few bytes proves caching,
  while extra bytes prove nothing.
- **Map the folder to a drive.** Follow the mount to its block device, then through LVM and LUKS to
  the physical drive. ZFS, Btrfs RAID and network shares don't map cleanly and should say
  "unverified".
- **Filesystem access.** Request `/media`, `/run/media` and `/mnt`, and use app-private storage for
  the home drive. Keep the portal as a fallback, label its results, and never compare them with
  direct ones.
- **Link hints.** Compare current and maximum speed for the drive and for its upstream port. Drives
  may lower the link speed when idle, so read it under load.

## Flathub

- Static permissions must be kept to a minimum, and portals are mandatory where they fit. The
  results above are the case for an exception.
- [The linter page](https://docs.flathub.org/docs/for-app-authors/linter) lists no rule against
  `/media`, `/run/media` or `/mnt`. Subpaths of `/run/media` are never allowed. Reviewers still
  decide.
- KDiskMark and Baobab ship with `--filesystem=host`, but older apps are weak precedent.
- The author of f3-gui says Flathub rejected it for needing raw `/dev` access.

## Scope

**v1:** quick test, block sizes, sustained write, history with comparison, verified results,
bottleneck hints, result card and export.

**Maybe later:**

- Mixed read/write, and copy profiles with large or many small files. Label copies separately,
  because caching differs.
- File-based fake-capacity test for USB sticks and SD cards.
- Temperature during a run, a CLI.

**Out:** SMART and drive health, raw devices, surface scans, system-wide cache flushing, an online
leaderboard.

## Build order

1. Measurement core: run fio, parse results, verify against disk counters.
2. Quick test and history. Save every run from day one.
3. Block-size curve.
4. Sustained write, then the first release.

## Open questions

- Will Flathub accept the mount permissions? Ask before building the UI. This is the biggest risk.
- Is the name final?
- Can disk counters be read inside the sandbox for every common setup?
- How many repeats, and which rule, decide "no meaningful difference"?
- What are the default test size and write limit, given SSD wear and slow USB sticks?
- Should the defaults match CrystalDiskMark closely enough to compare scores?
- Is UDisks2 access worth requesting, or are `/sys` and the mount table enough?
