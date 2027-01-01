# Getting started

Install Podokes, run the first quick test, and read its result.

## Install

Podokes is a Flatpak for x86-64 and for 64-bit ARM (aarch64). Its bundles are on the
[releases page](https://github.com/leinardi/podokes/releases); it is not on Flathub. You need Flatpak,
and no administrator rights: not to install it, and not to test a drive.

1. Download `podokes-x86_64.flatpak`, or `podokes-aarch64.flatpak` for ARM.
2. In the folder of the download, run:

   ```bash
   flatpak remote-add --user --if-not-exists flathub \
     https://dl.flathub.org/repo/flathub.flatpakrepo
   flatpak install --user ./podokes-x86_64.flatpak
   flatpak run com.leinardi.Podokes
   ```

The first command adds Flathub, because the GNOME runtime that Podokes needs comes from there. The
program that reads and writes, [fio](https://github.com/axboe/fio), is in the bundle.

**To update**, install the bundle of a newer release in the same way: a bundle does not update
itself. Your history and settings stay.

**To remove it**, run `flatpak uninstall --user com.leinardi.Podokes`. This keeps the history; add
`--delete-data` to delete that too.

## Choose a place

A drive is tested through a *place*: a folder where it is mounted. The sidebar lists them.

| Section | What is in it |
| --- | --- |
| This Computer | Podokes's own storage, called Home, which is on the drive of your home folder, and the other internal drives |
| Plugged In | What is connected by USB: sticks, external drives, card readers |
| Other Storage | What is not one known drive, such as a ZFS pool or a network share |

The Flatpak sees the drives that are mounted below `/media`, `/run/media` and `/mnt`. For any other
folder, choose **Test Another Folder…** in the menu. Such a folder can be reached through a system
service that slows small transfers down by more than half. The result then says "Indirect" and is
not compared with direct ones.

A place that cannot be tested is listed too, and says why:

| It says | What to do |
| --- | --- |
| Not opened | Podokes cannot open drives. Open it in Files first, then come back |
| Full | Free the amount that the page names |
| Read-only | The test needs to write a file, so this place cannot be tested |
| No access | You have no permission to write there |

### If your drive is not in the list

- **You have just plugged it in**: some desktops mount a drive in a folder that did not exist when
  Podokes started. The window then says that a drive plugged in now appears only after Podokes is
  started again. Close it and open it again.
- **It is mounted somewhere else**, such as `/data`: use **Test Another Folder…**.
- **It has no partition yet, or a partition that is not mounted**: it is listed as "Not opened".
  Podokes never formats or mounts a drive, so do that in Disks or Files first.

## Run the first test

Press **Start Quick Test**, or Ctrl+Enter. The line below the button says how long it takes and how
much it writes at most, for example "About 2 min · writes up to 12 GB to a temporary file, which is
removed afterwards. Your own files are not touched."

A warning above the button says when the result may be lower than the drive can do: another program
uses the drive heavily or keeps the processor busy, the computer runs on battery, or it is in
power-saver mode. You can start anyway.

While the test runs, leave the computer alone if you can. Podokes asks the desktop not to suspend it
meanwhile. **Stop**, or Ctrl+., ends the test and keeps what was measured. Closing the window asks
first, because the test cannot go on without it.

## Read the result

The two large numbers are the speeds of reading and writing large files with many requests at once,
which is the figure drives are usually sold with. Below them is what to know about the result:

- whether it is **verified**, which [Can the result be trusted?](trust.md) explains;
- how it compares with your baseline, once you have marked one;
- what limits the drive, such as "This drive supports PCIe 4.0, but its slot only offers PCIe 3.0.
  That limits it to about 3,900 MB/s."

The table has all four ways of working. For how a computer feels, look at **small pieces, one request
at a time**: that is starting programs and everyday work, and it is far below the large numbers.
Open a row for its latency and its operations per second.

Speeds are in MB/s, millions of bytes per second. Sizes of files and blocks are in KiB, MiB and GiB.

Next: [the three tests](tests.md), or [comparing two results](history.md).
