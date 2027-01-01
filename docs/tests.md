# The three tests

Each test answers one question. All of them write a temporary file into the place you choose, read or
write it with [fio](https://github.com/axboe/fio), and remove it afterwards.

| Test | Question | Writes at most | Time on a fast drive |
| --- | --- | --- | --- |
| [Quick Test](#quick-test) | How fast is this drive? | 12 GB; 23 GB on Btrfs | 2 to 3 minutes |
| [Block Sizes](#block-sizes) | How large do requests have to be for full speed? | 8.5 GB | 2 to 3 minutes |
| [Sustained Write](#sustained-write) | Does it slow down during a long write? | 10 % of the drive's capacity | up to 2 minutes |

## What a test writes to the drive

- **The amount is shown before every start.** The table has the usual ones. A slow drive gets a
  smaller test file and writes less.
- **Your own files are not touched.** Everything goes into one new folder, `.podokes-` and a random
  number, at the top of the place. It is removed when the test ends, also after a stop or a failure.
- **After a crash or a pulled plug** the folder stays behind. Podokes remembers it, removes it the
  next time it sees the drive, and tells you so.
- **At least 10 % of the free space stays free**, in every test. A place without enough room is not
  tested.
- **Writing wears flash memory slightly.** One quick test writes about 1.2 % of the capacity of a
  drive of 1 TB, and twice that on Btrfs. If you test often and only need the reading speed, turn on
  "Reading Only": five test files are then the only thing written, 5.4 GB.

## Quick Test

Four ways of working, each reading and writing:

| Workload | Short label | What it stands for | Requests |
| --- | --- | --- | --- |
| Large files, many requests at once | `SEQ1M Q8T1` | Copying big files at full speed | 1 MiB in order, 8 waiting |
| Large files, one request at a time | `SEQ1M Q1T1` | Playing or loading one big file | 1 MiB in order, 1 waiting |
| Small pieces, many requests at once | `RND4K Q32T1` | Heavy parallel work | 4 KiB at random, 32 waiting |
| Small pieces, one request at a time | `RND4K Q1T1` | Starting programs, everyday responsiveness | 4 KiB at random, 1 waiting |

The short label says the same as the last column: in order (`SEQ`) or at random (`RND`), the size of
a request, how many are waiting (`Q`) and how many threads send them (`T`), which is always one.

It has five rounds. Each writes a new test file, then reads it in the four ways for 3 seconds each,
after a warm-up, and then writes in the four ways. A write ends after 512 MiB for large files, 128
MiB for many small pieces, 32 MiB for single small pieces, or after 5 seconds. The value you see is
the median of the five, with the lowest and the highest beside it.

**The size of the test file** follows the drive: 1 GiB, 256 MiB or 64 MiB, whichever takes at most
about 15 seconds to write. In the Preferences you can fix it to one of these or to 4 GiB, set 1 to 9
repeats, or measure reading only. "Run Only", in the menu beside the start button, measures one of
the four ways.

**On Btrfs** writing is measured twice: in a folder without copy-on-write, which shows what the drive
can do, and with normal files, which cost more there. That writes up to 23 GB.

### The two views of a result

The switch at the top of a finished quick test changes how it is shown, not what was measured.
Podokes remembers your choice for every quick test.

- **Details** is the answer in words, and a table with every repeat, every remark and what is known
  about the drive.
- **Grid** is all values at a glance, in large numbers. Trust stays visible: a value that is in doubt
  says so in its tile, and the line below the grid says whether the drive confirmed them.

![The grid of a quick test: four workloads, reading and writing, each number on its bar](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/quick-test-grid.png)

**How to read the bar.** It has one scale for every drive, for reading and for writing, so you can
compare any two bars. Each sixth of the tile is ten times the speed:

| The bar ends at | Speed |
| --- | --- |
| Half of the tile | 100 MB/s |
| Two thirds | 1,000 MB/s |
| Five sixths | 10,000 MB/s |

So a bar that is only a little longer can mean a much faster drive. Look at the number for how much.

**Why the number can be lower than elsewhere.** Podokes shows the median of the repeats, which is
what the drive does usually, and not the best repeat. The best one is in Details, as the highest
value beside the median. How many requests wait and how many threads send them changes the number too,
so compare only values with the same short label.

## Block Sizes

Some programs let you choose the size of their blocks or buffers. This test shows from which size on
a larger one no longer helps: it reads and writes at 13 sizes from 4 KiB to 16 MiB, with 8 requests
waiting, three times each.

![The speed at 13 block sizes, with the size that reaches full speed marked](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/block-sizes.png)

**Full speed** is the smallest size that reaches 90 % of the highest speed. It is named only when the
test finished and every value counts.

## Sustained Write

Many drives write into a fast cache first, and slow down when it is full. A short test never sees
that. This one writes one long stream and shows its speed second by second.

![A sustained write that fell from 3,390 to 1,550 MB/s after about 101 GB](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/sustained-write.png)

It writes for 2 minutes, at most 10 % of the drive's capacity, and never uses more than 90 % of what
is free. You can raise the limits before the start, up to 4 hours and 90 % of the capacity. **It ends
earlier as soon as a slowdown is certain**, since more writing would only wear the drive.

A slowdown is a speed that stays below 70 % of the best level for 20 seconds. The answer is one of
these:

- "After about 101 GB the speed fell from 3,390 to 1,550 MB/s."
- "No slowdown within 2 minutes (55 GB)." The drive may still slow down later:
  the answer holds for what was written. If the speed fell in the last seconds, a note says so: that
  is too short to tell a slowdown from a pause.
- "The test was too short to see a slowdown."

This test needs the drive's own counters, so it cannot run on a network share or a ZFS pool. It
cannot run on FAT either, where Linux would first fill the whole file with zeros. exFAT is fine.

## When a test does not start

Nothing was written then. The message says why:

| It says | What to do |
| --- | --- |
| A test is already running | One test runs at a time, in the window and in the terminal together. Wait for it or stop it |
| The previous test is still ending, or Podokes is still saving | Try again in a moment |
| The place has less free than the test needs | Free the amount it names, or choose a smaller test file in the Preferences |
| The filesystem takes no file larger than 4 GiB | This is FAT with a test file of 4 GiB. Choose a smaller one |
| What is mounted at the place has changed | Another drive is there now. Check the place and start again |
| Podokes could not find fio | In the Flatpak, install Podokes again. Otherwise install fio 3.41 or later |

## When a test does not finish

| What happened | What you keep |
| --- | --- |
| You stopped it | The values of the repeats that had ended. They are marked and not compared |
| The drive was unplugged | The same. The temporary folder is removed when the drive is back |
| The drive became full or read-only | The same, with the reason |
| The drive reported a read or a write error | The same. Drives report errors rarely: if it holds files you need, copy them elsewhere |

Podokes measures speed. It does not check the health of a drive, and it cannot tell the cause of an
error.
