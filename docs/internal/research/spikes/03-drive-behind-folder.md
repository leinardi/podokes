# Spike 3: from a folder to a drive, and is the result real

**In progress.** The part that needs no other device was run on 2026-09-20 on the development
machine, inside the sandbox. Tools: `spikes/03-drive-behind-folder`.

## So far

| Folder on | Drive found | Direct read, share from the drive | Cached read, share |
| --- | --- | --: | --: |
| ext4, LVM, LUKS, NVMe | 990 PRO | 100 % | 4 % |
| ext4, NVMe | 990 PRO | 100 % | 4 % |
| ext4, SATA SSD | SanDisk | 100 % | 3 % |
| ext4, LVM, LUKS, NVMe, laptop 1, on the host | 990 PRO 2 TB | 100 % | 1 % |
| ext4, LUKS, SATA SSD, laptop 2, on the host | Micron 1100 | 100 % | 2 % |
| NTFS, USB SSD | Extreme SSD | 100 % | 4 % |
| exFAT, USB stick | DataTraveler 2.0 | 100 % | 4 % |
| ext4, USB hard disk | My Passport 0748 | 100 % | 3 % |
| Btrfs, USB SSD, with and without compression | Extreme SSD | 100 to 102 % | 4 % |
| exFAT, NTFS, FAT32 in an image | The loop device only | 100 % of the loop device | 4 to 5 % |

- `/sys` and `/proc/self/mountinfo` are enough. UDisks2 was not needed.
- Direct I/O is accepted by ext4, exFAT, NTFS (`ntfs3`) and FAT32.
- **A loop device must not count as a drive.** Direct reads from the images gave 13 to 19 GB/s and
  passed the check, because the loop device counts data that came from the page cache.
- **The slot hint works:** the 990 PRO reports 8 GT/s of its 16, and the port above it has a maximum
  of 8, so the port is the limit. The link speed was the same idle and under load here.
- **The kernel's "rotational" flag is wrong for the USB stick**, which says it is a spinning disk.
  It cannot decide what the interface calls a drive, nor which limits a test gets.
- **USB link:** the SSD runs at 5,000 Mb/s in a port that allows 10,000, the stick at 480. The
  port's maximum is readable; what the drive itself could do is not certain, so the hint states the
  link speed and does not blame the drive or the cable.
- SATA model names are cut at 16 characters ("SanDisk SDSSDH32"). The full name needs another
  source, or is shown as it is.

## Btrfs

- Its device numbers are anonymous, so the drive is found through the source named by the mount.
  That names one device only: a Btrfs of several drives has to be recognised and shown as "cannot be
  verified". Not tested. Inside the sandbox the drive of the USB SSD is found since M1, which reads
  the members of the filesystem below `/sys/fs/btrfs` (2026-10-24).
- **Copy-on-write costs a lot.** Writes on the USB SSD, six runs each in alternating order, median
  MB/s:

  | Folder | Sequential 1 MiB | Random 4 KiB, depth 32 |
  | --- | --: | --: |
  | Normal | 260 | 40 |
  | Without copy-on-write (`chattr +C`) | 463 | 178 |

- **Compression** (`compress=zstd`), share of 256 MiB that reached the drive, with and without
  direct I/O:

  | Data | File allocated first (fio's default) | Not allocated |
  | --- | --: | --: |
  | Zeros | 100 % | 3 % |
  | fio's default | 100 % | 91 to 95 % |
  | Random (`--refill_buffers`) | 100 % | 100 % |

  Allocating a file first turns compression off for it. The first version of this check only tested
  allocated files and could not have failed.

**Decisions.** The test file holds random data. On Btrfs the write rows run twice (decided by the
maintainer on 2026-09-26): in a folder without copy-on-write, which is the drive's result, and in a
normal folder, which is what the user's own files get. Both are shown. Reads run once.

## ZFS

Run on castor (TrueNAS, ZFS 2.3.9, fio 3.33) with one file of 1 GiB on the mirrored boot pool, on
the host and not in a sandbox.

| Test | fio reports | Share from the drives |
| --- | --: | --: |
| Direct write 1 MiB | 153 MB/s | 201 %, once for each side of the mirror |
| Direct read 1 MiB | 2,969 MB/s with libaio, 6,401 with io_uring | 100 % |
| Buffered read 1 MiB | 3,446 MB/s | 10 % |
| Direct read 4 KiB, after the buffered read | 567 MB/s | 0 % |

- The mount names a dataset, not a device. The drives of the pool are found through the label udev
  reads from each partition, without root. Inside the sandbox that needs
  `--filesystem=/run/udev:ro`, which Cautes also asks for; not tested here.
- **Direct I/O is not a promise on ZFS.** The 4 KiB reads asked for it and came from memory, because
  the file was already in ZFS's cache. Only the counters showed it.
- A mirror counts every write twice, so a share far above 100 % is normal there.

**Decision.** In v1 ZFS is shown as "cannot be verified", with the reason. Finding the drives
through udev is possible later without a change of design.

## Rule, so far

Less than 90 % of fio's bytes on the drive's counters: not from the drive. Without a physical drive
behind the folder, loop devices included: cannot be verified. More than fio's bytes proves nothing,
since other programs use the drive too, and a run's warm-up is counted by the drive and not by fio.

## Still to do

A network share.
