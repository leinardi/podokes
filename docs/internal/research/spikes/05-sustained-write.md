# Spike 5: sustained write

**In progress.** Two USB drives were measured on 2026-09-22, 8 GiB each, one sample a second from
the drive's counters. The machine was in use. Tools: `spikes/05-sustained-write`.

## So far

| Drive | Start | After that | Length |
| --- | --- | --- | ---: |
| USB 2.0 stick, exFAT | 20 MB/s for 9 s, about 180 MB | About 7.5 MB/s to the end | 19 min |
| USB SSD, NTFS | 159, then 313 MB/s for the first 3 s | 465 MB/s, no drop within 8 GiB | 20 s |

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
- For spike 4: a write test of a fixed size can end inside the stick's fast phase or the SSD's slow
  start, and takes minutes on a slow stick. Write rows need a time limit, and the curve decides how
  long is long enough.

## Still to do

The SATA SSD up to 100 GB, a USB hard disk, and the rule itself on all curves.
