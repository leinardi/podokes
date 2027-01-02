# Command line

Podokes runs its tests and reads its history from a terminal too. The commands use the same history
as the window, so a test that was run here is there as well. Without a command, Podokes opens its
window.

With Flatpak, put `flatpak run com.leinardi.Podokes` in front of a command:

```bash
flatpak run com.leinardi.Podokes places
flatpak run com.leinardi.Podokes run quick
flatpak run com.leinardi.Podokes history
```

The examples below write `podokes` for it. The gray blocks are what `podokes help` prints, and a test
of the repository keeps them so.

<div class="podokes-help" markdown>

```text
Usage: podokes [COMMAND] [OPTIONS]

Without a command, Podokes opens its window.

Commands:
  run                       Run a test in the terminal
  places                    List the places, and which tests can run there
  history                   List the results, or print one as text
  export                    Print a result as JSON or CSV
  report                    Save a support report
  help                      Show this help, or that of a command
```

</div>

## Run a test

<div class="podokes-help" markdown>

```text
Usage: podokes run TEST [OPTIONS]

Runs a test as the window does and records it in the history. Ctrl+C stops it and keeps what was measured.

Tests:
  quick                     Large files and small pieces, read and written
  block-sizes               The speed at 13 block sizes
  sustained-write           One long write, to see whether the drive slows down

Options of every test:
  --place PATH              Where to test: the folder a drive is mounted at (default: Podokes’s own storage)
  --limit SIZE,TIME         The most the whole test writes and the longest it takes, as 4GiB,30s
  --json                    Print lines of JSON instead of text

Options of quick:
  --file-size SIZE          automatic, 64MiB, 256MiB, 1GiB or 4GiB
  --rounds N                How often to measure: 1 to 9
  --reading-only            Do not measure writing
  --workload NAME           Only large-many, large-one, small-many or small-one

Options of sustained-write:
  --time TIME               The longest it writes: 1m to 4h (default: 2m)
  --amount SIZE             The most it writes: a size as 50GiB, or a share of the capacity as 10%

With Flatpak, the command is:
  flatpak run com.leinardi.Podokes run TEST [OPTIONS]
```

</div>

`podokes run quick` alone tests Podokes's own storage, which is on the drive of your home folder. For
another drive, give the folder it is mounted at, as `podokes places` lists it:

```bash
podokes run quick --place /run/media/alex/Backup
podokes run quick --rounds 3 --reading-only
podokes run sustained-write --time 10m --amount 20%
podokes run block-sizes --limit 4GiB,60s
```

- **Sizes** are whole numbers with `MiB` or `GiB`, times whole numbers with `s`, `m` or `h`.
- **`--limit`** is a budget for the whole run: its test files and what fio writes count together. The
  test ends at whichever comes first, and a limit never makes a test longer. Values that were not
  measured by then are missing.
- **The amount of a sustained write** is 10 % of the capacity unless you give another. It never uses
  more than 90 % of the free space.
- **On battery or in power-saver mode** a warning comes first, on standard error, because both can
  slow the drive and the processor down. The test starts all the same.
- **Ctrl+C** stops the test, and keeps what was measured.

[The three tests](tests.md) says what each one does, and what it writes.

## List the places

<div class="podokes-help" markdown>

```text
Usage: podokes places [--json]

Lists the places with their drives, and for each test whether it can run there with the usual settings, or why not.

Options:
  --json                    Print JSON instead of text

With Flatpak, the command is:
  flatpak run com.leinardi.Podokes places [--json]
```

</div>

## Read the history

<div class="podokes-help" markdown>

```text
Usage: podokes history [--json]
       podokes history ID [--note]

Lists the results, the newest first, with their notes; or prints one of them as the text for forums.
The drive’s model is shared as the drive reports it.

Options:
  --json                    Print the list as JSON
  --note                    Include the note. The note is shared as you wrote it.

ID is that of a result in the list. Its first 8 digits are enough, unless another result has them too.

With Flatpak, the command is:
  flatpak run com.leinardi.Podokes history [ID]
```

</div>

## Export a result

<div class="podokes-help" markdown>

```text
Usage: podokes export ID [--csv] [--note]

Prints a result as the file that “Share Result” saves.
The drive’s model is shared as the drive reports it.

Options:
  --csv                     Print CSV instead of JSON
  --note                    Include the note. The note is shared as you wrote it.

ID is that of a result in the list. Its first 8 digits are enough, unless another result has them too.

With Flatpak, the command is:
  flatpak run com.leinardi.Podokes export ID > result.json
```

</div>

The file goes to standard output, so redirect it:

```bash
podokes export 3f2a91c0 > result.json
podokes export 3f2a91c0 --csv > result.csv
```

What is in it, and what is left out, is in [Sharing a result](history.md#sharing-a-result). When the
drive's model is left out, the reason is on standard error.

## Save a support report

<div class="podokes-help" markdown>

```text
Usage: podokes report [-o FILE]

Saves a support report, which helps the developer when Podokes misbehaves. Podokes sends nothing by itself.
Left out: serial numbers, the computer’s name, your user name, folder paths and your notes.

Options:
  -o FILE                   Where to save it; a file that is there is replaced (default: the current folder)

With Flatpak, FILE has to be below /media, /run/media or /mnt, or in the folder of Podokes’s data, which is the default there. The command says where the report is.

With Flatpak, the command is:
  flatpak run com.leinardi.Podokes report
```

</div>

[The support report](history.md#the-support-report) says what it holds.

## Exit statuses

| Status | Meaning |
| --- | --- |
| 0 | Done; of a test, every step ran |
| 1 | Something went wrong |
| 2 | The test failed, for example because the drive was unplugged |
| 3 | The test was stopped, or reached its `--limit` before its last step |
| 4 | Refused: another test runs, Podokes is still saving, or the test cannot run in that place |
| 5 | The test ran, and its results could not be recorded |
| 64 | The command line is wrong |

## JSON

With `--json`, the output is for programs. Its words are English, whatever the language of the text.

- **`run`** prints a line for each event while the test runs, `{"format": 2, "event": …}`, and at the
  end one line, `{"format": 2, "end": …}`, with the results. A test that does not start prints one line
  with `refused` or `error`.
- **`places`** and **`history`** print one document with `"format": 1`.
- **`export`** prints JSON without an option, also with `"format": 1`.

Amounts are in bytes. A time that was measured is an object with `secs` and `nanos`. The number of the
format changes when a field changes its meaning or goes away, so check it.
