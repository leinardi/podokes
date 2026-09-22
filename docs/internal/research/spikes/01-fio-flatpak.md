# Spike 1: fio in a real Flatpak

Run on 2026-09-20 on the development machine (Ryzen 9 5950X, kernel 7.0, Flatpak 1.16.6, GNOME 51
runtime). Tools: `spikes/01-fio-flatpak`. The machine was in light use (load up to 6 of 32).

## Answer

A bundled fio measures the same as the host's. The module is fio 3.43 and libaio 0.3.113, 1.9 MB
installed, with `--filesystem=/media`, `/run/media` and `/mnt` as the only permissions.

## Sandbox against host

The same binary in and out of the sandbox, and the distribution's fio 3.41, alternating on one file.
Median MB/s and range; five runs for reads, three for writes; app-private storage on ext4, LVM and
LUKS, Samsung 990 PRO.

| Workload | Host | Flatpak | Distribution |
| --- | ---: | ---: | ---: |
| Sequential read 1 MiB, depth 8 | 3341 (3232 to 3750) | 3325 (3093 to 3762) | 3333 (3239 to 3764) |
| Sequential read 1 MiB, depth 1 | 2097 (2062 to 2456) | 2096 (2042 to 2464) | 2098 (1989 to 2457) |
| Random read 4 KiB, depth 32 | 684.8 (682.7 to 693.9) | 668.9 (664.8 to 679.4) | 686.0 (682.4 to 694.1) |
| Random read 4 KiB, depth 1 | 70.6 (60.1 to 71.1) | 70.3 (60.0 to 70.9) | 70.7 (60.2 to 71.3) |
| Sequential write 1 MiB, depth 8 | 3532 (3532 to 3555) | 3532 (3509 to 3532) | |
| Sequential write 1 MiB, depth 1 | 2294 (2256 to 2408) | 2344 (2334 to 2463) | |
| Random write 4 KiB, depth 32 | 310.0 (307.8 to 316.6) | 303.0 (296.9 to 346.8) | |
| Random write 4 KiB, depth 1 | 162.9 (159.8 to 168.6) | 158.3 (157.5 to 164.5) | |

On the SATA SSD (`/media/Dati_ext4`, reads only, three runs) the three variants overlap in every
row.

On a USB SSD (NTFS, reads only, two runs, machine under load) every row overlaps too, but two runs
and a load of up to 22 make this a weak check.

**The one row outside the spread** is random read at depth 32, 2.3 % lower. A second experiment with
six runs gave 679.4 outside, 675.6 with a system call filter alone, and 672.6 in the Flatpak, with
overlapping ranges. fio used a whole processor core in all three, so any cost per call shows here
first. The filter may explain part of it; the difference is about 1 to 2 % and is accepted.

## Access

- A drive mounted after the application started is visible and writable, when `/run/media` existed
  at the start.
- A permitted path that does **not** exist at the start stays invisible after it is created. Shown
  with a folder in the home directory, not with `/run/media` itself. So on a system where
  `/run/media` first appears with the first drive, the application would have to be restarted.

## io_uring blocked

With `io_uring_setup` refused, fio ends the job with error 1 (`Operation not permitted`). libaio and
psync work.

## Decisions

- The sandbox is no reason to mark a result.
- io_uring is the engine, libaio the fallback. The choice is made by a short trial before a test,
  and recorded.
- If `/run/media` is missing at the start, the interface says that a drive plugged in later needs a
  restart.

## Not shown

- Hard disks (USB session), aarch64 (CI), an offline build.
