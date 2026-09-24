# Spike 2: fio as an engine

Run on 2026-09-20 on the development machine with fio 3.43. Tools: `spikes/02-fio-control`.

## Answer

fio can be driven reliably, if the application writes the test file itself, takes live values from
the kernel, and checks every result against the drive's counters.

## Wrong results from a healthy fio

| Test file | fio reports | The drive read | Share |
| --- | ---: | ---: | ---: |
| Allocated, never written | 26,312 MB/s | 59 of 78,963 MB | 0 % |
| Sparse | 26,507 MB/s | 42 of 79,548 MB | 0 % |
| Written | 3,763 MB/s | all | 100 % |
| Written, read from the page cache | 3,852 MB/s | 1,075 of 11,561 MB | 9 % |

- fio accepts any existing file of the right size. A file that was only allocated, as after a killed
  preparation, gives results no drive can reach. This happened by accident first: killing fio 0.15 s
  into its preparation left a file of 4 GiB that then "read" at 24 GB/s.
- The cached read is close to the real speed of this drive, so a limit on plausible speed would miss
  it. The counters do not.
- **A missing folder is created** and the run succeeds. If a USB drive disappears, its mount point
  would be created on the system drive and that drive measured instead.

## Live values

- `--status-interval=1` gives a JSON document a second, but its speeds are averages since the start,
  so a drop is smoothed away. fio's manual says the same.
- The drive's counters read four times a second follow the real speed, between 2,168 and 3,771 MB/s
  during one run.

## Stopping

| Moment | Signal | Ends after | Left behind |
| --- | --- | --- | --- |
| During a run | SIGINT or SIGTERM | about 0.15 s, exit 128, JSON complete | The test file |
| During a run | SIGKILL | at once, no JSON | The test file |
| fio preparing a 2 GiB file, SATA SSD | SIGINT | 4.0 s | Nothing |
| The same | SIGTERM | 4.5 s | The test file |
| The same | SIGKILL | 3.8 s | The test file |

The preparation is slow to stop because fio writes the file through the page cache. When its parent
is killed outside a sandbox, fio keeps running to the end of its job.

## Errors

| Case | fio |
| --- | --- |
| Read-only folder, full disk, file size limit | Exit 1, the error number in the job's JSON (13, 28, 27) |
| Too few open files | Aborts, no JSON |
| Unknown option | Exit 1, text only, no JSON |

Plain text lines can come before the JSON on standard output.

## The drive is pulled out

The USB stick was pulled out about 0.4 s into a write, in the sandbox. fio ended by itself within
0.1 s with exit 1 and error 5 (`Input/output error`) in the job's JSON. The mount and the folder
were gone at once. The same job started again failed, because a user may not create folders below
`/run/media/<user>`; a mount point in a place the user can write to is still open to the trap above.
Only one pull was made, and early in the run.

## Cost

| Workload | MB/s | Processor, of one core |
| --- | ---: | ---: |
| Sequential write, default buffers | 3,411 | 16 % |
| Sequential write, `--refill_buffers` | 3,283 | 58 % |
| Random read 4 KiB, depth 32, 1 job | 665 | 100 % |
| The same, 2 jobs | 1,265 | 100 % each |
| The same, 4 jobs | 2,279 | 96 % each |
| The same, 8 jobs | 3,155 | 79 % each |

**The familiar random row with one job measures the processor on a fast drive**, not the drive: with
four jobs the same drive is 3.4 times as fast.

## Versions

The JSON of 3.41 and 3.43 differs by two added keys, neither of which is needed. Older versions were
not tested.

## Decisions

- The application writes the test file itself, with direct writes and data that does not compress,
  syncs it, and uses it for one test only. fio never creates it.
- The folder is checked before every job: it exists and is still on the same device.
- Live values come from the counters, results from fio's JSON.
- Stop is SIGTERM, then SIGKILL after two seconds. fio has to end with the application outside a
  sandbox too; Cautes's engine guard does this.
- No `--refill_buffers`. A row that used 90 % of a core or more is marked as limited by the
  processor.
- Minimum fio version for packagers: 3.41 for now, the oldest tested.

## Not shown

- A filesystem that refuses direct I/O: none was at hand.
- Controllers that compress. fio's default data is slightly compressible: with Btrfs compression 91
  % of it reached the drive ([spike 3](03-drive-behind-folder.md)).
