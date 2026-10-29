# Spike 3: from a folder to a drive, and is the result real

**Done** on 2026-10-29. The measurements were run on 2026-09-26 on the development machine, inside
the sandbox where nothing else is said. Tools: `spikes/03-drive-behind-folder`. What the readers of
the `machine` crate find on every computer used here was added in M1.

## Measured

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

## Network shares

Checked on 2026-10-29 with one dataset of castor, mounted below `/mnt` on the development machine,
once over NFS 4.2 and once over SMB. Nothing was written to the share and no speed was measured.

- The mount names a server and a folder, not a device, and its device number is anonymous. The
  filesystem type (`nfs4`, `cifs`) says that it is a network share, on the host and in the sandbox
  alike. That is the reason given for "cannot be verified".
- The sandbox sees the share through `--filesystem=/mnt` with the same source and type as the host.
- No counter of this computer counts the server's drives, so the check of the bytes has nothing to
  compare with, whatever fio reports.
- The name or address of the server and the shared folder are private: captures replace them in the
  source of the mount. The mount point is the user's choice and is kept, as it is for every other
  place, so a folder named after the server still says its name, as `/mnt/castor` does here.

**Decision.** A network share is shown as "cannot be verified", with the reason, as ZFS is.

## The readers on every computer

The readers of `machine` take the drive from `/sys`, udev's data and the mount table. On 2026-10-29
they were run on the development machine and both laptops, on the host and inside the Devel Flatpak,
and on castor on the host. The recorded trees are test data now, and `machine/tests/expectations`
holds what each has to give.

| Computer | Places with their drive | Host and sandbox |
| --- | --- | --- |
| Development machine | The rows of the first table, Btrfs and NTFS on the USB SSD and the hard disk included; the loop image and the share as "not one drive" | Equal, 14 places |
| Laptop 1 | LVM on LUKS on the 990 PRO 2 TB, and the stick | Equal |
| Laptop 2 | LUKS on the Micron 1100, and the stick | Equal |
| castor | None: its 109 places are ZFS datasets, all "not one drive" | Host only |

The two laptops were on the host only when their speed was measured. In the sandbox the readers find
the same drives; the share of the bytes was not measured there again.

## Rule

Less than 90 % of fio's bytes on the drive's counters: not from the drive. Without a physical drive
behind the folder, loop devices and network shares included: cannot be verified. More than fio's
bytes proves nothing, since other programs use the drive too, and a run's warm-up is counted by the
drive and not by fio.
