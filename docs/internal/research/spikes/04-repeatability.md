# Spike 4: how repeatable is a result

**Done for two drives**, on 2026-10-03, on two idle laptops on mains. A first round found a fault in
the method; a second round, with a new test file for each test, answered the question. A short check
on the development machine is optional. Tools: `spikes/04-repeatability`.

## Answer

- A quick test is **five rounds, each with its own new file** and one run of every row.
- "Faster" or "slower" needs two things: **the ranges of the two results do not overlap, and their
  medians differ by more than 5 %**. Anything else is "no clear difference".
- Reads run for 3 s after 1 s of warm-up. Slow random reads vary too much for a shorter run.
- Some rows of some drives vary so much that only very large differences can be seen. The interface
  shows the range, not only the middle value.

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

**Decisions.** Every round starts with a new file. Inside a round all read rows come before the first
write row, and random writes come last. The block-size test follows the same rule: reads before
writes.

## Ten tests with a new file each

Medians of the ten tests, and the distance between the lowest and the highest, round 2. Each test
has three runs of a read row, one after the other on the same file, and one run of a write row.

| Row | Laptop 1, MB/s | Between tests | Inside a test | Laptop 2, MB/s | Between tests | Inside a test |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Read 1 MiB, depth 8 | 6,729 | 1 % | 1 % | 528 | 2 % | 5 % |
| Read 1 MiB, depth 1 | 2,899 | 22 % | 7 % | 243 | 8 % | 7 % |
| Random read 4 KiB, depth 32 | 1,216 | 2 % | 2 % | 233 | 68 % | 1 % |
| Random read 4 KiB, depth 1 | 55 | 3 % | 8 % | 19 | 59 % | 123 % |
| Write 1 MiB, depth 8 | 4,608 | 55 % | | 404 | 103 % | |
| Write 1 MiB, depth 1 | 1,236 | 49 % | | 313 | 56 % | |
| Random write 4 KiB, depth 32 | 1,329 | 19 % | | 260 | 33 % | |
| Random write 4 KiB, depth 1 | 185 | 142 % | | 68 | 9 % | |

- The fall from test to test is gone: sequential reads stay within 1 and 2 %.
- **Repeats on one file look more certain than they are.** Random reads at depth 32 on laptop 2 agree
  within 1 % inside each test, but the tests lie between 211 and 354 MB/s. Comparing the three runs of
  one test with the three of another called 37 of 45 pairs of the unchanged drive different, even
  with the rule above. The speed seems to depend on where the drive put the file.
- **Laptop 2 writes at one of two speeds**, about 255 or 515 MB/s, sometimes changing in the middle
  of a run. A middle value of such runs describes neither.

## The rule

`rounds.py` treats each recorded test as one round, splits the ten into two results in every possible
way and applies the rule. The second result is also scaled down, to stand for a slower drive.

| | Five rounds | Three rounds |
| --- | ---: | ---: |
| False alarms, worst row | 0.8 % | 10 % |
| A drive 10 % slower is seen, steady rows | 100 % | 100 % |
| A drive 30 % slower is seen, write 1 MiB at depth 8, laptop 1 | 72 % | 90 % |
| The same on laptop 2, with its two speeds | 0 % | 14 % |

- A fixed percentage alone fails: between 5 and 10 % it calls most of the varying rows different.
- **The low rate of false alarms holds only if the rounds vary by chance.** It then follows from
  the arithmetic, 2 of 252 splits for five against five. Tests on another day, with another
  temperature or a fuller drive, were not compared.
- Reads capped by fio at 90 % were always seen in the steady rows. Capped runs are steadier than a
  slower drive would be, so the scaled values above are the better guide.
- Shorter reads: the first 3 s differ from the full 5 s by at most 4 %, except for random reads at
  depth 1 on laptop 2, where the difference reaches 24 %. The range of five rounds has to cover that.

## Cost

With the test file of 1 GiB and the write sizes used here, a round writes 2.3 GB and five rounds
about 12 GB; reading only writes 5.4 GB. From the times measured here, five rounds should take 2 to
2.5 minutes on both laptops. A complete test of five rounds was not run.

## Other observations

- **Updates disturb a test.** On laptop 1 the system began to install updates around test 9, with
  300 to 400 MB written during many runs of about 6 s. Tests 9 and 10 and the capped runs there do
  not count. The drive's counters show this during a run, so the application can say that other
  programs used the drive.
- **A busier machine can look faster.** During those updates random reads at depth 1 rose from 55
  to about 88 MB/s. Processor or drive leaving a power-saving state is a possible cause, not tested.
- **Random reads at depth 1 vary most**: on laptop 2 from 11 to 20 MB/s within one test.
- A block-size curve of 13 sizes, read and write, took 36 s on laptop 1 and 44 s on laptop 2, with 2 s
  a read and at most 256 MiB a write.

## Still to do

Optional: the same test on the development machine, and two tests of one drive on different days.
