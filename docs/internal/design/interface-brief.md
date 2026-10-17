# Podokes: brief for the interface prototype

Draft of 2026-09-26. This is the complete input for designing the interface of Podokes. It is
written for a designer who has the Adwaita design system and the prototype of Cautes, and nothing
else: not the research behind it, and no source code, since none exists yet. Everything the design
has to know about the application, its data and its limits is in this document. Numbers that are
not settled yet are listed in section 17; the design must not depend on them.

## 1. What is asked for

An interactive prototype of the whole application, built with the Adwaita design system: one page
that behaves like the application, with the data of section 14, in light and dark style.

- **Fixed**: the features, the data and the limits described here.
- **Yours to decide**: the structure of the application, the navigation, the names of views and
  tests, what is grouped with what, which visualisation fits which data, the wording of labels, and
  the visual treatment. Where this brief lists things, that is an inventory, not a request for a
  list on the screen.
- The application should look good. Custom visuals are welcome where they carry information; section
  15 says what can be built and what cannot.
- If something here stands in the way of a good design, do not change a feature silently. Deliver a
  short list of questions and proposals with the prototype.
- Deliver also a list of every element that is not a stock component of the design system, so that
  each can be checked against what GTK can draw.

**The prototype of Cautes**, a stress-testing application by the same author, is available to the
designer as an artifact and is the model for how the prototype is built: an interactive main
artboard with the review controls beside the window, an artboard of design notes, one component per
complex element, and one style sheet for everything that is not a stock component. Reuse its
structure, its review tools and any of its elements that fit, so that the two applications feel
related. Its content and its look are not a model where this brief asks for something else.

The prototype needs a way to switch between the drives of section 14 and the states of section 13,
since most of the difficulty of this interface is in those two dimensions. That switcher is a tool
for reviewing the prototype, not part of the application.

## 2. The application

Podokes is a Linux desktop application that measures how fast a drive is: an internal SSD, a hard
disk, a USB stick, an external enclosure. It is new, written for GTK 4 and libadwaita in the style
of a GNOME application, and distributed as a Flatpak and by Linux distributions. The name is Greek
for "swift-footed", an epithet of Achilles. Nobody will guess that, so the interface should make
clear what the application does without relying on the name.

What sets it apart: **it checks that each number really came from the drive.** Operating systems
keep recently used data in memory, and a benchmark can end up measuring the memory instead. During
the research for this application, a common testing tool reported 26,000 MB/s for a drive that
reaches 3,800, and in another case a believable 3,850 MB/s of which the drive had delivered 9 %.
Podokes compares every result with the drive's own counters and says when they do not match. It is
equally careful with comparisons: it says "faster" only when the difference is larger than the
normal variation.

Who uses it:

- **People with a new or suspicious drive**: "Is this USB stick as fast as the box says?", "Did I
  get the SSD I paid for?" They want one button and a plain answer.
- **People comparing before and after**: another slot, another cable, another filesystem, a firmware
  update.
- **Enthusiasts and reviewers**, who want every number, the exact settings, and something to post in
  a forum.

Most people open it a few times a year, so nothing may depend on remembering how it works. The
default experience serves the first group without hiding anything from the third.

Honesty is part of the product. The application never guesses, and says why when something cannot be
known. Wording must not overclaim: it measures speed, it does not judge health or reliability, and
it has no score.

## 3. Use cases, in order of priority

1. How fast is this drive? One click, no knowledge needed.
2. Is something holding it back: the slot, the USB connection, the processor?
3. Does it slow down when I copy a lot of data to it, and when?
4. Did my change make a difference?
5. Share the result with a forum, a seller or a friend.
6. At which block size does the drive reach its full speed?
7. Look up what I measured last year.

## 4. Choosing what to test

The user chooses a **place**: a filesystem on a drive, where the application may write a temporary
file. One drive can hold several places. What is known of each:

- the drive: model name (as the drive reports it, sometimes cut off or cryptic, such as "SanDisk
  SDSSDH32"), size, how it is connected (NVMe, SATA, USB) and the speed of that connection;
- the place: its name or label, filesystem type, whether it is encrypted, total and free space;
- whether the system says it is a spinning disk. **This is unreliable**: some USB sticks claim to be
  one. The interface must not call a drive a hard disk or an SSD on this basis, and an icon can only
  tell internal from USB.

Places that exist:

- **The home drive.** Tested in the application's own storage.
- **Other mounted drives**, internal or plugged in. They appear and disappear while the application
  is open.
- **Another folder** the user picks in the system's file dialog. Depending on the system this goes
  through an intermediary that slows small transfers down a lot, by more than half in our
  measurements. Such a result is labelled, says why, and is never compared with a direct one.

Places that need an explanation instead of a test: a drive that is not mounted ("open it in Files
first"; the application cannot mount it); a read-only place; too little free space; a place the
application has no access to. On some systems a drive plugged in while the application is open only
becomes visible after a restart of the application; then there is a hint.

## 5. The tests

The names are working names. Only one test runs at a time.

### Quick test

Four workloads, each reading and writing. They are the rows people know from this kind of tool, and
they must be recognisable by their technical description. The plain name explains them to everybody
else.

| Plain name | Technical description | What it stands for |
| --- | --- | --- |
| Large files, many requests at once | Sequential, 1 MiB, queue depth 8 | Copying big files at full speed |
| Large files, one request at a time | Sequential, 1 MiB, queue depth 1 | Playing or loading one big file |
| Small pieces, many requests at once | Random, 4 KiB, queue depth 32 | Heavy parallel work |
| Small pieces, one request at a time | Random, 4 KiB, queue depth 1 | Starting programs, everyday responsiveness |

- One button runs everything. A single row can be run alone.
- Every cell is measured five times, in five rounds; the median is the result and the range is
  known. Results that vary a lot are normal for some drives and rows.
- Per cell: MB/s first. In the details: operations per second, mean latency and the latency that 99
  % of the requests stay below, every single repeat, the processor use.
- The numbers span four orders of magnitude: 3,500 MB/s and 0.6 MB/s can stand in the same column.
- **Slow drives** get a smaller test file, chosen while the first one is written, so that a quick
  test takes at most about 10 minutes even on a slow USB stick. The result names its file size, and
  only results with the same size are compared.
- Settings: size of the test file, number of repeats, reading only. The defaults are fine for nearly
  everybody. Reading only still writes a test file in every round, and says so.

### Block sizes

Reading and writing speed for 13 block sizes from 4 KiB to 16 MiB, doubling each time. The result is
a curve for reading and one for writing over a logarithmic axis of block sizes, with the point from
which the speed no longer grows much. Exact values must be readable. Three rounds give each point a
range. A comparison of two block-size runs overlays their curves and does not say "faster" or
"slower".

### Sustained write

Writes one long stream and shows the speed over time. Many drives have a fast cache and slow down
when it is full, some to a fraction. The answer the user wants is a sentence: "After about 180 MB
the speed fell from 20 to 7.5 MB/s."

- It needs an **explicit limit** that the user sees and can change: an amount of data and a time.
- It can end in three ways: a drop was found and the speed after it is known; no drop within the
  limit, worded as exactly that ("No slowdown within 100 GB", never "does not slow down"); stopped
  early.
- Real curves are not smooth. Hard disks swing by a third around their level. One stick swung
  between 5.5 and 8.5 MB/s every few seconds and stood still for a second or two each minute. The
  graph shows this; the sentence speaks of the level.

## 6. Before, during and after a run

**Before the start** the user sees the place, the estimated time, and **how much data will be
written**. Writing wears flash memory slightly, and people worry about their data, so the text is
friendly and true: the application creates a temporary file, the user's own files are not touched,
and the file is removed afterwards. There is no scary confirmation for a normal test. A very large
write is a different matter; decide whether it needs more than the visible amount.

The estimate can be wrong by a lot for an unknown drive: the same write took 20 seconds on one USB
drive and 19 minutes on another. It improves during the run and after the first one.

**Warnings before the start**, none of them blocking: other programs are using the drive or the
processor heavily; a laptop runs on battery or in power-saver mode; the place goes through the
intermediary of section 4.

**During a run**: what is being measured now, the live speed (it can change four times a second),
results so far, progress and time left. A quick test has five rounds, and each round first writes a
new test file. That is a visible phase: from a second to several minutes.

**Stopping** is always possible and takes up to a few seconds, which is a visible state. Results
that were complete are kept and the run is marked as stopped.

**Closing the window during a run** asks first: stop the test, or keep the window open. The
application does not continue in the background.

**When a run fails**: the drive was unplugged, the place became full or read-only, the drive
reported an error, the test program could not start. Each says in one sentence what happened, and
what to do if there is something to do. A drive that returns a read error is a serious finding, but
the application does not diagnose it.

**After a crash or a power cut** the next start finds the temporary file that was left behind,
removes it and mentions it briefly. If the drive is not connected, it is removed when the drive is
back.

## 7. Can the number be trusted?

Every measured value carries one of these, and the interface needs a quiet way to show the normal
case and a clear way to show the others:

| State | Meaning |
| --- | --- |
| Verified | The drive's counters confirm that the data came from the drive or went to it. The normal case |
| Not from the drive | The counters show that most of the data came from memory. The number is shown as invalid and is never compared |
| Cannot be verified | The drive behind the place is unknown: network shares, disk images, some storage systems. The number may be right. The reason is given |

Independent of that, a value can have a **remark**:

- *Limited by the processor*: one processor core was fully busy, so the drive could probably do
  more. This is common for "small pieces, many at once" on a fast internal SSD.
- *Varied a lot*: the repeats are far apart. This is not rare: one healthy drive wrote at either 255
  or 515 MB/s from one round to the next. Only very large differences can be seen in such a row.
- *Other activity*: other programs used the drive during the measurement.

## 8. What holds the drive back

Hints are facts with a short explanation, shown with the drive and with the result. Examples:

- "This drive supports PCIe 4.0, but its slot only offers PCIe 3.0. That limits it to about 3,900
  MB/s."
- "Connected at 5 Gb/s. This port supports 10 Gb/s." What the drive or the cable could do is not
  known, so neither is blamed.
- "Connected at 480 Mb/s (USB 2.0). That limits it to about 40 MB/s."
- "This drive is encrypted. The results include the cost of encryption."

Most drives have no hint, and no hint is not a message.

**Btrfs, a special case.** On this filesystem ordinary files are written in a way that costs speed.
The application therefore measures writing twice: once without that cost, which is the result of the
drive, and once for normal files, which is what the user gets. On one drive: 463 against 260 MB/s
for large files, 178 against 40 for small pieces. Both values have to be shown for each writing row,
with a short explanation, and the rest of the interface has to work for the many places that have
only one.

## 9. History and comparison

- Every run is kept: date, drive, place, kind of test, main results, state. It can be found by
  drive, opened with everything it contained, given a note ("new cable"), run again, and deleted.
- The drive in a past run may not be connected now.
- **A baseline**: the user marks a run as the reference for its drive, and later runs show the
  difference to it.
- **Comparing** two or more runs of the same kind: quick tests cell by cell, block sizes and
  sustained writes as overlaid curves. Runs of different drives can be compared too.
- **The words of a comparison** are "Faster", "Slower" and "No meaningful difference", with the
  percentage for the first two. The third is a full answer and not a failure: a good comparison of
  an unchanged drive shows it everywhere.
- **Not comparable** is a fourth case, with its reason: different settings, one value is not from
  the drive, one run went through the intermediary.

## 10. Sharing

- **A result card**: an image that is readable in a forum or a chat. Drive, connection, filesystem,
  the results, the trust state, the date, the version of the application. It is always drawn at the
  same size and in the style the user chooses, light or dark. Please design one for each kind of
  test.
- **Text** that reads well when pasted into a forum.
- **Files** for further use: JSON for everything, CSV for tables and curves.
- **The exact command** of the testing program (fio) behind a value, to copy for the user's own use.
  It holds the real folder path; it is not a shared result.
- A shared result holds no serial number, no computer name, no user name and no folder path.

## 11. Preferences and the rest

- Default settings of the quick test; the default limit of the sustained write.
- History: how long runs are kept; clearing it.

Also expected of a GNOME application: a primary menu, an About dialog, a keyboard shortcuts dialog.
The menu also offers **Save Support Report**: a file with technical details for a bug report, with a
short explanation of what it contains. It is offered as well where a test could not start.

There is a command line with the same features. It needs no design.

## 12. Notifications

One, when a run ends while the window is not in front: which drive, and the main result or the
reason for the failure. No tray icon.

## 13. States the prototype must show

For the application as a whole:

1. First start, nothing has ever been measured.
2. Reading the drives, which takes a moment.
3. No place that can be tested.
4. Ready to start, with and without a history for this drive.
5. Warnings before the start.
6. Writing the test file.
7. Running, for each of the three tests.
8. Stopping.
9. Finished, for each of the three tests; the sustained write in its three endings.
10. Stopped by the user, with some results.
11. Failed: unplugged, full, read or write error, could not start.
12. A temporary file from last time was removed.
13. The window being closed during a run.
14. History: empty, a few runs, hundreds of runs.
15. Comparing two runs, and three or more.

And for the data: a value that is not from the drive, cannot be verified, or has a remark; a place
that cannot be tested, with its reason; a drive that disappears while it is selected; a result
through the intermediary; a comparison where everything is "No meaningful difference"; one with
mixed results; one that is not possible.

## 14. The drives

Reading speeds and all values marked * were measured for this brief. The other writing speeds and
all block-size curves are to be invented, close to what the drive's other values suggest.

Quick test, MB/s, reading and writing:

| Workload | A | B | C | D | E |
| --- | --- | --- | --- | --- | --- |
| Large, many at once | 3,325 / 3,532* | 548 / 502* | 470 / 463* | 19 / 13* | 95 / 111* |
| Large, one at a time | 2,096 / 2,344* | 456 / invent | 414 / invent | invent | 111 / invent |
| Small, many at once | 669 / 303* | 367 / invent | 207 / 178* | invent | 0.6 / invent |
| Small, one at a time | 70 / 158* | 31 / invent | 25 / invent | invent | 0.6 / invent |

### A. Fast internal SSD, encrypted

"Samsung SSD 990 PRO 4TB", NVMe. Two places on one drive: the home drive (ext4, encrypted, 771 GB,
115 free) and "Steam" (ext4, not encrypted, 2.6 TB, 456 free). It runs at PCIe 3.0 in a slot that
cannot do more, although it supports 4.0. "Small, many at once" is limited by the processor: about
163,000 operations a second, mean latency 196 µs. Sustained write: invent one with a drop after
about 100 GB.

### B. Internal SATA SSD

"SanDisk SDSSDH32" (the name is cut off by the system), 2 TB, "Dati_ext4" (ext4, 762 GB, 360 free).
Connected at 6 Gb/s. No hint. **Sustained write:** 435 MB/s for the first minute, then 475 without a
drop to a limit of 100 GB, 464 on average.

### C. External USB SSD with Btrfs

"Extreme SSD", 1 TB, connected at 5 Gb/s in a port for 10. Writing normal files: 260\* and 40\*
instead of 463 and 178. **Sustained write:** 159 MB/s in the first second, 313 in the next two, then
465 without a drop to the limit of 8 GB.

### D. Slow USB stick

"DataTraveler 2.0", 16 GB, exFAT, connected at 480 Mb/s. It claims to be a spinning disk.
**Sustained write:** 20 MB/s for 9 seconds (180 MB), then 7.5 on average for 19 minutes, with the
swings and the pauses described in section 5. This is the drive that gets unplugged.

### E. External hard disk

"My Passport 0748", 1 TB, ext4, connected at 5 Gb/s. Large files: between 78 and 112 MB/s from one
repeat to the next. Small pieces: 0.6 MB/s, about 150 operations a second. **Sustained write:** 105
MB/s on average, swinging between 71 and 113, no drop within 10 GB. It really is a spinning disk,
and looks to the application just like D.

### F. Storage that cannot be verified

A ZFS pool "tank" of 8 TB on several drives. Large reads 2,970\* MB/s; small pieces 567\* MB/s. Its
drives are unknown to the application, so every value is "cannot be verified". (In the research the
small reads turned out to come from memory, but the application has no way to see that, which is
exactly why it cannot verify them.) And a network share,
"media on nas", with invented values around 110 MB/s.

### G. Places that cannot be tested

A mounted drive that is full, a read-only one, and an internal drive with several Windows partitions
that is not mounted.

### H. A laptop with nothing plugged in

One internal SSD with one place, the home drive. The most common machine of all: the application
must not look empty or ask a question with one answer.

## 15. What can be built

The application is written with GTK 4 and libadwaita. The design system reflects libadwaita: its
components, tokens, icons and fonts are all available, and using them as they are is always the
cheapest and the most consistent choice.

**Also available**, although the design system does not show them: virtualised lists, grids and
multi-column tables with sortable columns, for anything with many rows; tooltips; popovers with
arbitrary content.

**Custom drawing.** A custom element is a widget that paints itself with rectangles, rounded
rectangles, lines, curves, filled areas, gradients, text, shadows, opacity and clipping. A rough
guide to cost:

- *Cheap*: a graph over time or over block sizes with several series, markers and shaded phases; a
  bar that shows a value with its spread; a sparkline inside a row; a small pill for a state; a ring
  or arc for progress.
- *More work, and fine where it earns its place*: a readout that follows the pointer over a graph;
  overlaid curves of several runs with a legend; the result card, drawn by the same code on the
  screen and into the image; a diagram of the connection from the drive to the computer.
- *Not possible or not wanted*: blur of what lies behind an element; 3D; window decorations that
  differ from libadwaita's; embedded web content; fonts other than Adwaita Sans and Adwaita Mono;
  layouts that only work at one window size.

**Constraints that come from what the application is:**

- **It must not disturb its own measurement.** Short transitions are fine; continuous animation that
  runs for a whole test is not.
- **A state is never shown by colour alone.** It also has a shape, an icon or a word. Reading and
  writing, and the runs of a comparison, must be distinguishable without colour too.
- **Light and dark style, and high contrast**, all from the design system's tokens.
- **Window size.** The main target is a desktop window of about 900 to 1200 pixels in width. The
  application must stay usable down to 360 pixels, with libadwaita's adaptive patterns.
- **Keyboard and screen reader.** Everything can be reached by keyboard, and every graph needs its
  content as text too.
- **Text will be translated.** Labels grow by a third in some languages, and the layout is mirrored
  for right-to-left languages. Text on the result card is translated as well.
- **Numbers.** Speeds in MB/s (decimal), with grouping: whole numbers from 100 up (3,325), one
  decimal from 1 to 100 (55.3), two significant digits below 1 (0.62). The range beside a value
  shows how precise it is. Block sizes in KiB and MiB; amounts of data in GB. Figures that change
  every second must not make the layout jump: tabular figures.
- **One main window.** Dialogs and preferences use libadwaita's dialogs.

## 16. Out of scope

Not in this version, and not to be designed: drive health and SMART data; checking for fake
capacity; testing a whole drive below its filesystem; formatting, mounting or unmounting; copying
real files as a test; temperature; scores, ratings and an online ranking; scheduled tests;
continuing in the background.

## 17. Not settled yet

These numbers come from measurements that are still to be made. Use the values given here.

| Open | Use in the prototype |
| --- | --- |
| Repeats in the quick test | 5 rounds, measured |
| Size of the test file | 1 GB, new in every round; 64 or 256 MB on slow drives |
| Written by a quick test | About 12 GB, or 5 GB when only reading. On the USB stick about 2 GB. Shown before the start |
| Length of a quick test | 2 to 3 minutes on fast drives, about 6 minutes on the USB stick and 4 on the hard disk |
| Length of a block-size test | 2 to 3 minutes, about 6 GB written |
| Default limit of the sustained write | 2 minutes, at most 10 % of the drive's capacity and leaving 10 % of the free space |
| When a difference counts as meaningful | Above 5 %, and the ranges of the two results do not overlap, measured |
