# Spike 5: sustained write

**Done** on 2026-10-03. One sample a second from the drive's counters: three USB drives with 8 to 10
GiB each while the machine was in use, and the internal SATA SSD with 100 GB on an idle machine.
Tools: `spikes/05-sustained-write`.

## Answer

- The rule below finds the one real drop we have, and gives none on the other three drives.
- **Only one real drive showed a drop**, the USB stick. For an SSD with a large fast cache the rule
  is tested on made-up curves only.
- Default limit: 2 minutes, at most 10 % of the drive's capacity and never leaving less than 10 %
  of the free space; the user can raise both. First set at 20 GB or 10 minutes, changed in the
  prototype review because a fast drive writes 20 GB in 6 s, too short for the rule below.

## Measured

| Drive | Start | After that | Length |
| --- | --- | --- | ---: |
| USB 2.0 stick, exFAT | 20 MB/s for 9 s, about 180 MB | About 7.5 MB/s to the end | 19 min |
| USB SSD, NTFS | 159, then 313 MB/s for the first 3 s | 465 MB/s, no drop within 8 GiB | 20 s |
| USB hard disk, ext4 | 97 to 112 MB/s | 105 MB/s on average to the end | 103 s |
| SATA SSD, ext4 | About 435 MB/s for the first 55 s | 475 MB/s, no drop within 100 GB | 216 s |

- **The hard disk gives no drop**, as it should, but averages over 2 s swing between 71 and 113
  MB/s.
- **The stick shows a clear drop**, to about 40 % of its first speed.
- **After the drop its speed is not flat.** It swings between 5.5 and 8.5 MB/s about every 9 s, and
  stops almost completely for 1 to 2 s about once a minute. A rule that looks at single samples
  would report many drops.
- **The USB SSD starts slowly.** A rule that compares with the first second would miss a drop, and a
  short write test reports too little: 256 MiB gave 208 MB/s where 465 is sustained.

## What this means already

- The drop is judged on averages over several seconds, against the best level reached and not
  against the first sample.
- The graph shows the stalls as they are. The text speaks of the level.
- The limit needs a time as well as a size: 8 GiB took 19 minutes on the stick.
- A hard disk reads random 4 KiB blocks at 0.6 MB/s, about 150 a second, so the random rows need a
  time limit too.
- For spike 4: a write test of a fixed size can end inside the stick's fast phase or the SSD's slow
  start, and takes minutes on a slow stick. Write rows need a time limit, and the curve decides how
  long is long enough.

## The rule

The level is the median over 10 s. There is a drop when the level falls below 70 % of the best level
so far and stays there for at least 20 s, to the end of the recording. The sentence names the amount
written until then, the best level before and the average after. `drop.py` holds the rule.

| Curve | Expected | Found |
| --- | --- | --- |
| USB stick | Drop | After 9 s and 175 MB, from 19.9 to 7.3 MB/s |
| USB SSD, USB hard disk, SATA SSD | None | None |
| Made up: steady, one stall of 4 s, slow decline to 76 %, hard disk with swings | None | None |
| Made up: step to 30 %, the same with strong swings, the same after a slow start | Drop | At the right second |
| Made up: a drop 10 s before the end | None, too short to tell | None |

- A decline of less than 30 % is not reported in words. The graph shows it.
- A run should go on for some time after a drop, or the speed after it is a guess: 20 s at least.

## The limit

The rule needs about 30 s after a drop: 10 s for a level, then 20 s held. A limit by amount alone
fails on fast drives: 20 GB take 47 s on the SATA SSD and about 6 s on the NVMe drive. Two minutes
reach the stick's drop at 9 s with room to spare, and write about 55 GB on the SATA SSD. A drive
whose cache is larger than the limit allows still shows no drop, and the result says "No slowdown
within 2 minutes (55 GB)". How many drives that concerns was not measured.
