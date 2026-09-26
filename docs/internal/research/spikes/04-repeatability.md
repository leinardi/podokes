# Spike 4: how repeatable is a result

**In progress.** A first round was run on 2026-09-26 on two idle laptops on mains. It found a fault
in the method, which the application has to avoid too, so the repeatability itself is still open.
Tools: `spikes/04-repeatability`.

## Random writes slow down later reads of the same file

Ten identical quick tests on one test file. Sequential read, 1 MiB, depth 8, median MB/s:

| Laptop | Drive | Test 1 | 2 | 3 | 5 | 8 | 10 |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 990 PRO 2 TB, NVMe, LUKS and LVM | 6,719 | 5,646 | 4,719 | 3,448 | 2,446 | 2,148 |
| 2 | Micron 1100 512 GB, SATA, LUKS | 525 | 480 | 340 | 259 | 230 | 218 |

The three reads inside one test agree within about 3 %, so the speed falls from test to test and not
with time. Between two tests lie the write rows, with 160 MiB of random 4 KiB writes.

`scatter.py` checks that cause with two files of 1 GiB written the same way. One gets the random
writes, the other is never written again. Sequential read, median MB/s:

| After | Laptop 1, scattered | Control | Development machine, scattered | Control |
| --- | ---: | ---: | ---: | ---: |
| Writing both files | 6,678 | 6,669 | 3,759 | 3,757 |
| Random writes, round 1 | 5,625 | 6,692 | 3,754 | 3,756 |
| Round 2 | 4,010 | 6,698 | 3,754 | 3,761 |
| Round 3 | 3,090 | 6,662 | 3,498 | 3,611 |
| Round 4 | 2,451 | 6,651 | 3,268 | 3,751 |
| Rewriting the first file in order | 6,529 | 6,705 | 3,757 | 3,760 |

- The random writes are the cause: the control rules out heat and other load, and writing the file
  in order again brings the speed back. One series on each machine; the control was not run on
  laptop 2.
- The likely mechanism is that the drive puts each rewritten block somewhere else in its flash, so
  that a sequential read is no longer sequential for the drive. Not shown, only the effect is.
- On the development machine the slot limits the drive to about 3,760 MB/s, which hides the first
  two rounds. That machine was in use.

**Decisions.** Every test starts with a new file. Inside a test all read rows come before the first
write row, random writes come last, and reads are never repeated after them. With repeats, all
repeats of the reads come first. The block-size test follows the same rule: reads before writes.

## Other observations

- **Updates disturb a test.** On laptop 1 the system began to install updates around test 9, with
  300 to 400 MB written during many runs of about 6 s. Tests 9 and 10 and the capped runs there do
  not count. The drive's counters show this during a run, so the application can say that other
  programs used the drive.
- **A busier machine can look faster.** During those updates random reads at depth 1 rose from 55
  to about 88 MB/s. Processor or drive leaving a power-saving state is a possible cause, not tested.
- **Random reads at depth 1 vary most**: on laptop 2 from 11 to 20 MB/s within one test.
- A block-size curve of 13 sizes, read and write, took 45 s on laptop 2, with 2 s a read and at most
  256 MiB a write.

## Still to do

The ten tests again with a new file each, then the capped reads, the rule for "faster" and "slower",
and the shortest run that gives the same answer.
