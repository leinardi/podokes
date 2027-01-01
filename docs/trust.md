# Can the result be trusted?

A program that measures a drive can easily measure something else. Linux keeps files in memory, so
"reading" can mean copying from memory, many times faster than any drive. Podokes asks for transfers
that go around that memory, and then checks that they did.

## Verified

The Linux kernel counts the bytes that go to and come from each drive. Podokes reads these counters
before and after every measurement and compares them with what fio says it moved.

| The result says | What it means |
| --- | --- |
| **Verified** | The drive counted at least 90 % of the bytes. The value came from the drive |
| **Not from the drive** | The drive counted less, so data came from memory. The value is struck through and never compared |
| **Not verified** | Podokes could not check. The value may be right |

In the grid of a quick test a question mark before the number stands for "Not verified".

The gap between the first two is wide: when this was tried on seven drives, from a USB stick
to NVMe, direct reads showed 100 % of their bytes on the counters, and reads from memory 1 to 4 %.

### When a result is not verified

- **A network share**: the drive is in another computer, and the network is part of the speed.
- **A ZFS pool, or Btrfs on several drives**: Podokes cannot tell which drive the data went to.
- **A file that acts as a drive**, such as a disk image.
- **A folder whose drive is not known.**

A quick test and block sizes still work there; only the check is missing. A sustained write needs the
counters and is not offered.

### What verified does not mean

- It does not mean that the drive is healthy.
- It does not mean that every program reaches this speed. Most programs send one request at a time,
  and use the memory that the test goes around.
- It does not mean that nothing disturbed the test. That is said by the remarks.
- For a drive that has a cache of its own, "from the drive" can mean from that cache.

## Remarks

A verified value can still be lower than the drive can do. The remarks say when there is a reason:

| Remark | When | What to do |
| --- | --- | --- |
| Varied a lot | There are at least three repeats, and the lowest and the highest are more than 25 % of the median apart | Normal for some drives. Only large differences mean something |
| Other programs used the drive | The drive counted over 10 % more than the test moved | Close what uses the drive and run the test again |
| Limited by the processor | fio used 90 % of a processor core or more | The drive could probably do more |
| Smaller test file | The drive writes slowly, so 1 GiB would take too long | Compare only with results of the same file size, as Podokes does |
| Reached indirectly | The folder is behind a system service | Mount the drive below `/media`, `/run/media` or `/mnt` |

Hints about the computer are beside them: a slot or a port that is slower than the drive, a USB 2.0
connection, and encryption, whose cost is in the result.

## Slower than the number on the box?

The number on the box is usually that of large files with many requests at once: compare it with the
two large figures, or with the first row of the grid, and not with the other values. Podokes shows the
[median, not the best repeat](tests.md#the-two-views-of-a-result), which takes a little off. If those
two are much lower too, look for the reason in this order:

1. **The connection.** The result says when a slot, a port or USB 2.0 limits the drive. USB 2.0 alone
   ends at about 40 MB/s, whatever the drive can do.
2. **The computer.** Battery, power-saver mode and a busy processor slow fast drives down.
3. **Encryption.** Its cost is in every value, and Podokes cannot measure without it.
4. **Another program** that uses the drive, which gets a remark.
5. **A full cache.** Many drives slow down during a long write. The
   [sustained write](tests.md#sustained-write) shows when yours does.

Podokes does not know what your drive was sold with, so it never calls a result good or bad.

## Noise from other programs

Podokes measures the drive as it is at that moment, with everything else that uses it. In our
measurements:

- another program that wrote 10 MB/s cost a SATA SSD about 3 %, and one that wrote 50 MB/s cost it 7
  to 20 %. All values were marked in the second case, only some in the first;
- on a hard disk 5 MB/s were enough to cost 5 to 7 %, because its heads have to move. **That is below
  what gets a remark**, so on a hard disk close other programs yourself;
- with every processor core busy, small reads were 17 % slower and small writes 38 % slower;
- on battery, a laptop read large files 7 % slower, and one request at a time 32 % slower.

Before a start, Podokes warns when other programs move more than 10 MB/s on the drive, when the
processor is more than half busy, on battery and in power-saver mode.

The limits of 10 % and 10 MB/s are provisional: they fit the SSDs they were tried on, and may change
for hard disks.

## Good habits

1. Close programs that copy, download, update or index files.
2. Plug the laptop in, and leave the power-saver mode.
3. Run the test twice. If the two agree, the result is a property of the drive.
4. Compare on the same place, with the same file size and the same number of repeats.
