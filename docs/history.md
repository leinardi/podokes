# History, comparing and sharing

Every test is kept with everything it measured. Only a test that ended before its first value leaves
nothing.

![The history, with the results of each drive](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/history.png)

## The history

**History** in the sidebar, or Ctrl+H, lists the results by drive, the newest first. The search
(Ctrl+F) looks in notes, drives and dates. Open a result to see all of it, and to

- write a **note**, up to 500 characters, such as "After the firmware update";
- **mark it as the baseline** of its place;
- run the same test again, share it, or delete it.

A quick test opens in the [view](tests.md#the-two-views-of-a-result) you chose last, Details or Grid.

**Select** lets you choose several results to compare or to delete. After a deletion you have 7
seconds for **Undo**.

"Keep Results" in the Preferences deletes results after 3 months or a year; without it they are kept
forever. It never deletes a baseline. "Clear History…" deletes everything at once, notes and baselines
included, and cannot be undone.

### Messages about old results

| It says | What it means |
| --- | --- |
| Damaged | Part of what the test recorded cannot be read. What is left is shown, and not compared |
| A result of a newer version | A newer Podokes recorded it. Update Podokes to see it again |
| Notes and baselines cannot be read | Results are shown without them, and nothing in the history can be changed. Only "Clear History…" replaces their file |
| Nothing is deleted: Podokes does not know every baseline | "Keep Results" waits, because it could delete a baseline. Choose the period again if that is fine |

## Comparing

A **baseline** is the result you compare others with, one for each place and kind of test. Mark one
when the drive is new or before you change something. A later quick test then says at once how it
differs. **Compare With Baseline** shows the two side by side, and **Select** compares any others of
the same kind: as many quick tests as you like, and up to four block-size tests or sustained writes.

![Two quick tests compared, before and after a firmware update](https://raw.githubusercontent.com/leinardi/podokes/main/data/screenshots/comparison.png)

No drive gives the same number twice, so for quick tests "Faster" and "Slower" need both of these:

- the medians differ by more than 5 %, and
- the repeats of the two values do not overlap.

Anything else is "No meaningful difference". Block sizes and sustained writes are shown as curves
over each other, without such a verdict.

Values are "Not comparable" when they were not measured in the same way: another file size, another
number of repeats, a test that was stopped or failed, a folder that was reached indirectly, or a
value that did not come from the drive.

## Sharing a result

**Share…** on a result, or Shift+Ctrl+S, offers:

| Form | What it is |
| --- | --- |
| Image | A card of 800 × 450, light or dark, for a forum or a chat |
| Text | A table that keeps its columns in the code block of a forum. A quick test has the short labels of its workloads, such as `SEQ1M Q8T1` |
| JSON | Everything the test measured, for other programs |
| CSV | One line for each repeat, or for each second of a sustained write, for a spreadsheet |

The view changes nothing here: the image and the text are the same for Details and Grid.

**What is in it**: the kind of test and its settings, the values with their repeats and remarks, the
drive's model and connection, the filesystem, the date, and the versions of Podokes and fio.

**What is left out**: the serial number, the name of the computer, your user name, the paths of
folders, and the names of the place and of a server.

**Two texts can hold anything**, because others wrote them:

- **The drive's model**, which is shared as the drive reports it. Podokes leaves it out when it finds
  a private name in it, or when it cannot check that.
- **Your note.** It stays out unless you turn on "Include the Note", and is then shared as you wrote
  it.

Look at the image or the text before you post it. Podokes sends nothing by itself: it has no access
to the network.

## The support report

When Podokes misbehaves, **Save Support Report…** in the menu makes one file,
`podokes-report-<date>.tar.gz`, to attach to an [issue](https://github.com/leinardi/podokes/issues).
**Show the Report** in the dialog shows its summary first.

It holds:

- the versions of Podokes, fio, the runtime, Flatpak and the kernel, and your distribution;
- your drives and places: model, connection, filesystem and free space, with the files of the system
  that Podokes reads about them;
- the last five results, and what Podokes logged since it started.

Left out are serial numbers, the computer's name, your user name, folder paths and your notes.
Before the report is saved, Podokes searches it for the serial numbers, your home folder, and the
names of the computer and of you. With a hit it makes no report. **The drive's model stays in it, as
the drive reports it, and so do the names of logical volumes**: look there if you gave them private
names. A report is a public file once it is attached to an issue.

## Where it is stored

With Flatpak, the history is in `~/.var/app/com.leinardi.Podokes/data/podokes/`. Each result is a
folder in `runs/`, with JSON and CSV files; notes and baselines are in `history.json`.
