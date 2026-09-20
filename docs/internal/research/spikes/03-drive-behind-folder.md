# Spike 3: from a folder to a drive, and is the result real

**In progress.** The part that needs no other device was run on 2026-09-20 on the development
machine, inside the sandbox. Tools: `spikes/03-drive-behind-folder`.

## So far

| Folder on | Drive found | Direct read, share from the drive | Cached read, share |
| --- | --- | ---: | ---: |
| ext4, LVM, LUKS, NVMe | 990 PRO | 100 % | 4 % |
| ext4, NVMe | 990 PRO | 100 % | 4 % |
| ext4, SATA SSD | SanDisk | 100 % | 3 % |
| exFAT, NTFS, FAT32 in an image | The loop device only | 100 % of the loop device | 4 to 5 % |

- `/sys` and `/proc/self/mountinfo` are enough. UDisks2 was not needed.
- Direct I/O is accepted by ext4, exFAT, NTFS (`ntfs3`) and FAT32.
- **A loop device must not count as a drive.** Direct reads from the images gave 13 to 19 GB/s and
  passed the check, because the loop device counts data that came from the page cache.
- **The slot hint works:** the 990 PRO reports 8 GT/s of its 16, and the port above it has a maximum
  of 8, so the port is the limit. The link speed was the same idle and under load here.
- SATA model names are cut at 16 characters ("SanDisk SDSSDH32"). The full name needs another
  source, or is shown as it is.

## Rule, so far

Less than 90 % of fio's bytes on the drive's counters: not from the drive. Without a physical drive
behind the folder, loop devices included: cannot be verified. More than fio's bytes proves nothing,
since other programs use the drive too, and a run's warm-up is counted by the drive and not by fio.

## Still to do

USB stick, USB hard disk, NTFS and Btrfs on a USB SSD, a second NVMe machine, ZFS, a network share.
