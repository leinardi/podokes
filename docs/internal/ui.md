# Podokes user interface

<!-- The decision rules below are numbered across sections and cited by number ("rule 23"), so
markdownlint's ol-prefix fix would renumber them; the groups of the states of the demo mode are bold
lead-ins, not headings; and URLs in quotes are string values, not links. -->
<!-- markdownlint-disable-file ol-prefix no-emphasis-as-heading no-bare-urls -->

The interface of Podokes: every view, page, dialog and state, with the libadwaita and GTK widgets
behind them and every string a user sees. Written on 2026-10-04 from the final prototype in
[`art/prototype`](../../art/prototype) (serve the folder and open `Main.dc.html`; its README says
how), which was designed from the [brief](design/interface-brief.md) and reviewed in three rounds.
What the review settled is recorded under "Interface" in the [research
index](research/README.md#interface), with every other decision behind it.

The parts below were extracted from the prototype's source by one agent per area and checked string
by string against it by a second; line references such as (Main 812-840) point into
`art/prototype/Main.dc.html` and its sibling files as first exported, in commit `bc1ae19`, so any
statement can be checked. Later exports moved the lines; the references were left as they are. Where
the prototype was silent, inconsistent or a sample, the rules in [Decisions on the
gaps](#decisions-on-the-gaps) apply and take precedence over the parts.

## How to read this

- **Strings** in double quotes are the English source strings, verbatim. Every one is translatable;
  where a string contains a number it is built with `ngettext` and named placeholders, whatever
  singular or plural the prototype happened to show.
- **Drives A to H** are the drives and places of the brief that the prototype simulates. Values
  given per drive are examples of the rule stated with them; the application measures them.
- **Sample data** in the prototype (earlier results, notes such as "After the firmware update", the
  folder names, the speeds of drives that were not measured) shows the format, not content to ship.
- **The prototype's own tools**, the review controls on the right, the drawn top bar with its
  notification bubbles, and the stand-in for the system's file chooser, are not part of Podokes.
  They are described because they list the states the application must reproduce, and they become
  the demo mode.
- Where two parts describe the same thing, the part named for it is the authority: closing the
  window, notifications and toasts belong to "The window and the desktop", the Preferences and the
  shortcuts to "History, comparison, sharing and the dialogs".

## Principles

- **Stock widgets first.** libadwaita and GTK widgets with their default styles. The custom pieces
  are the ones the design notes list: the state pill, the live speed and sparkline, the spread
  strip and marks, the graph, the comparison table, the result card and the application's glyphs.
- **A state is a word, a shape and a colour**, never a colour alone. Reading and writing, and the
  runs of a comparison, differ by more than colour too.
- **Say why.** A place that cannot be tested, a value that cannot be verified or compared, and a run
  that failed each say why in one sentence, and what to do if there is something to do.
- **Never claim more than was measured.** No score, no rating, no colour for good or bad. "No
  slowdown within 2 minutes (55 GB)", never "does not slow down". A value that did not come from
  the drive is struck through and never compared.
- **Nothing moves by itself during a test.** Live values change up to four times a second; there is
  no continuous animation, so the interface does not disturb its own measurement.
- **Adaptive down to 360 pixels** of width, with libadwaita's patterns.
- **Accessible from the first commit**: every interactive widget has an accessible label, every
  value and verdict reads as one sentence, every graph has a summary and its values as text, and
  decorative parts are hidden from assistive technology.

## Decisions on the gaps

The extraction found 105 places where the prototype is silent, inconsistent or shows a slip. They
are listed per part in [Gaps found in the prototype](#gaps-found-in-the-prototype), with line
references, and cited below as "W" (the window and the desktop), "Q" (the place page and the quick
test), "S" (block sizes and sustained write) and "H" (history, comparison, sharing and the dialogs)
with their number. The rules below settle them and take precedence over the parts; a gap not covered
here is settled by the task that builds it, and this document is updated in the same commit.
Thresholds marked *provisional* were not measured: the runner's milestone checks them on real drives
and records the result in the research decisions.

### General rules

1. **The application ID is `com.leinardi.Podokes`** everywhere, the home place included:
   `~/.var/app/com.leinardi.Podokes/data` (W1, Q1, H10).
2. **Counts** use `ngettext`: "1 repeat", "{n} partitions", "{n} results".
3. **Units.** Speeds in MB/s with the number rule of the research decisions; amounts written in GB,
   and TB only in sentences, never in a spin row (S17). Test files and block sizes in binary units:
   "64 MiB", "256 MiB", "1 GiB" (Q9, H18). A shown limit is rounded down, never up (S4).
4. **Durations** have a long and a short form as in Cautes: "1 min 05 s", "2 min" (S18). Dates on
   the screen may be relative; in files, shared text and file names they are absolute, and file
   names use ISO dates: "podokes-2026-03-14-quick-test.png" (H13). Two runs of one day are told
   apart by their time where their labels would be equal (H19).
5. **Sentence case and titles.** Window, dialog and button titles use header capitalisation ("Quick
   Test, 14 Mar 2026", H21); sentences, rows and notifications use sentence case, from strings of
   their own, never by changing the case of a title (W4, H20).
6. **Keyboard shortcuts act only when no dialog is open** (W11, H15). Ctrl+Return starts the quick
   test only while a place page is shown (Q25). Ctrl+F shows History and focuses its search entry
   (W12). Ctrl+Q quits through the same alert as closing the window, as "Quit" in the menu
   does.
   Initial focus is on "Start Quick Test"; the sidebar comes before the content (W13).
7. **No continuous animation during a test**: the running place's row shows a static run glyph with
   the accessible label "Testing", not a spinner (W3). High contrast comes from libadwaita, and
   custom drawing uses the theme's colours and the state shapes (W14).
8. **Window size**: opening size within 900 to 1200 pixels of width, minimum 360 by 294, one
   AdwBreakpoint that collapses the split view, as in Cautes (W8).
9. **Toasts** use libadwaita's default timeout, 5 s (W27); that of a deletion stays 7 s, since
   "Undo" needs the time (audit of M7). One toast per drive plugged in, naming its
   model and selecting its first place; its "Show" opens the place's page in a narrow window too
   (W25, W30). A leftover test file removed when its drive comes back gets the same toast as one
   removed at start (W15, Q16).

### The window and the places

10. **One place only** means exactly one place, testable or not, and no picked folder, whatever the
    machine (W9). History then has a back button to the place page (W2).
11. **The place selected at start** is the first testable place of "This Computer" (W10).
12. **Places outside the permissions are not listed.** Only mounts below `/media`, `/run/media` and
    `/mnt`, and the application's own storage, are places; a ZFS dataset or a network share is
    listed when it is mounted there and is then "Not verified". Anything else is reached through
    "Another Folder…", indirectly (W21). A build outside the Flatpak has no such permissions and
    lists every real mount, by the rule in
    [architecture.md](../architecture.md#which-mounts-are-places).
13. **A picked folder** shows its drive's model only when the drive is known; otherwise a "Folder"
    row without model (W22). One folder is kept, forgotten at quit (W23); its tooltip is "Folder on
    {model}" (W24).
14. **Places that cannot be tested**: "Full" means less free space than the next test needs, and the
    text names that amount instead of a fixed 2 GB (W17, Q14). The tooltip adds the model and size
    (W19). The partition count uses ngettext and "from Windows" appears only when detected (W18).
    After a failure the place is read again and shows its reason if one applies (W20); Run Again is
    hidden then (Q28). The "No access" strings stay, with a sample place in the demo (W16).
15. **Closing while a test is stopping** is treated like closing while it runs (W7). In History's
    selection mode the running-test banner is hidden (W26).
16. **Notifications** name the drive, "{place} on {model}", and the workload that ran; clicking one
    shows the window on the result (W5, W6).

### The quick test

17. **Schedule.** Within a round all reads come before all writes, random writes last (Q26). On
    Btrfs both writes are scheduled, counted in the time and the amount, named in the live sentence
    ("…, writing, normal files"), and the second value has its count, range and remarks (Q3).
18. **Copy Commands copies the exact jobs** the runner starts, built from the same definition,
    including warm-up, write limits, the engine actually used and both Btrfs folders (Q2). One
    argument differs: the runner gives fio the open test file, and the copied commands name a file
    by its path. fio does not create that file, and the one of the run is gone after it, so the text
    starts with a line to set the path, and a comment says that the file has to exist, how large it
    has to be, and that its contents are overwritten. With both Btrfs folders there are two such
    lines, one for each folder, and the comment says which file needs the attribute against
    copy-on-write.
19. **The amount written** is computed from the schedule, with "up to" since writes may stop at 5 s
    (Q8). **Estimates** are recomputed after the first test file and after each round (Q11); the
    slow-drive note gives the new estimate (Q12); the caption names the file size only once it is
    chosen (Q13).
20. **Run Again repeats the run's own settings**, not the current Preferences (Q4, H3).
21. **Stopped runs are not comparable as a whole**, with the reason "One run was stopped." (Q5);
    their values keep "{k} of {n} repeats" in the card and the text too (H5). A run that could not
    start, or that was stopped or failed before any value, is not kept in History; the support
    report records it (Q20, Q21).
22. **Baselines**: marking one updates the shown answer at once (Q6). A baseline needs every value
    verified or "not verified", none "not from the drive" (Q24); a run through a folder reached
    indirectly may be one, compared only with runs of that folder (H27). A one-workload run is
    compared with its baseline over the values both measured (Q7).
23. **The opened row lists every repeat** per direction, as the brief asks (Q17). In a narrow window
    the range stays under the value (Q27). A place that cannot be verified keeps its ranges: "From
    {min} to {max} in {n} repeats · not verified" (Q23). The word users see is "Not verified", in
    the place tag, the pill and every value; "cannot be verified" stays the name of the state in the
    research decisions (Q10).
24. **Remarks and warnings**: "Varied a lot" when the range exceeds 25 % of the
    median with at least 3 repeats; "Other activity" when other programs moved more than 10 % of the
    test's own bytes on the drive while a value was measured, a read's warm-up allowed for. Warnings
    before a start, three of them: the drive moved more than 10 MB/s for other programs over the
    last 5 s; the processor was more than 50 % busy over the last 5 s; the computer runs on battery
    or in power saver, each with its own sentence (Q18, Q19). `podokes run` has the last one only, in
    the same words. Checked on real drives in M2 (research
    decisions, "Thresholds on real drives"): "Varied a lot" and the busy processor are kept; the
    drive's 10 % and 10 MB/s stay provisional, because a hard disk loses 5 to 7 % to 5 MB/s of other
    writes without either.
25. **"Could not start"** has one sentence per cause: fio missing (the installation wording only for
    the Flatpak), fio older than 3.41, no usable engine, the folder check failed (Q15). Each failure
    says whether the test file was removed (Q16).
26. **Titles**: "Quick Test Finished" with the workload in the caption for a single workload (Q22).

### Block sizes and sustained write

27. **Block sizes follow the research schedule**: all reads, 2 s for each size, then all writes, 128
    MiB or 2 s for each size (S1). A size with fewer than 3 repeats reads "{n} of 3"; the sentence
    and figures appear only when all three rounds finished (S9), no value is known not to come from
    the drive, and the record is not damaged. The size measured now has the "now" style; full speed
    is bold only with the sentence (S10).
28. **Trust and other activity apply to every test**; the counters are compared per job. On Btrfs,
    block sizes and the sustained write run in the folder without copy-on-write only, the drive's
    result, and say so in a note (S15). For a sustained write the mark for other activity needs the
    report of fio; without one a note says that writes of other programs would be in the curve
    (rule 42).
29. **The dashed box** ends at the time limit, and moves to the estimated time of the amount limit,
    from what the drive has written so far, when that comes first (S2). It is an estimate: it goes
    back to the time limit when the test outlives it. A typed amount is kept within the limit, never
    rounded above it; the free-space notes stay for space that shrank after the dialog opened,
    checked again at the start (S5). The dialog's estimate uses the average speed of the drive's
    last finished sustained write whose record is not damaged and whose value is not from memory,
    and says "Up to {minutes} min" without one (S20).
30. **A drop too late to confirm** keeps "No slowdown within …" and adds the note "The speed fell in
    the last seconds, too briefly to tell." when the last level was below 70 % of the best (S6), or
    only the last whole second was, which the graph shows as a fall too. On an uneven drive (rule
    31) a single second says nothing. (maintainer, 2027-01-01)
31. **The note for uneven drives** appears when the 1-second speeds swing by more than 20 % around
    the level, *provisional*, with one general wording for every drive, and not before 30 s of the
    curve, since a fall of the speed would pass for a swing (S13).
    The swing is the distance from the lowest to the highest speed in 10 s, the middle one of all
    such stretches: 36 % on the stick and 25 % on the hard disk of spike 5, 10 % and 2 % on its two
    SSDs. In M2, 16 % on another stick and 6 % on a hard disk; no uneven drive was at hand, so the
    20 % stays provisional.
    "Speed Every 10 Seconds" ends with a row for the remainder (S14), and has "—" where the counters
    could not be read (rule 41). A failed sustained write has
    no empty sentence row, and Share and hints as a stopped run (S7). While stopping, every test's
    live caption says "Stopping" (S8). The "no baseline" note is one string per kind (S3). The wear
    note speaks of flash memory on every drive, since the kernel's flag for a spinning disk is wrong
    for some sticks (S16).

### History, comparison, sharing and the dialogs

32. **Comparisons** of quick tests have a verdict for each value, from one function; two that cannot
    be compared say why (see "In the application (M6)" of the comparison). The default reference is
    the oldest run unless a baseline is selected (H1). Curves are compared four runs at most:
    Compare is insensitive with a tooltip beyond that, and sizes without a value are left out of an
    overlay and show "—" (S11, H6, H8). The axis ends at the next multiple of its tick step (S12).
    The sustained list says "a dash means that run had already ended" (H7). "Nothing to Compare"
    appears only when a run of an open comparison disappears (H12).
33. **Undo puts back only the deleted results** (H2), with their notes and baselines; a baseline
    marked meanwhile wins over the one that comes back. Deleting the run shown on the place page
    returns the page to its ready state (H22). "Clear History" ends every Undo, also that of another
    window, since its alert says that nothing comes back.
34. **Sharing**: a failed run's card and text say so, with the failure's title (H4); "not from the
    drive" is written the same everywhere (H5). Share is insensitive for a run without values (H9).
    The image style starts with the window's style, then keeps the choice (H23). "Include the Note"
    applies to the files too (H24). The forum text is translated, its columns sized to their longest
    cell plus two spaces, without trailing spaces (H25). Saving uses the portal's file chooser with
    a suggested name and a toast naming the file written (H13). Every shared result names fio and
    its version. It has the model of a real drive, as the drive reports it, unless a private name is
    found in it or could not be looked for; the note is in it only when it was asked for.
35. **History**: two drives of one model add their capacity, or the place, in the filter and the
    group titles (H26). "Keep Results" deletes, at each start, the results older than the period,
    never a baseline, a run that goes on or a record that cannot be read (H17), and nothing at all
    while it is not certain which ones are baselines.
36. **Preferences**: test file size "Automatic" (the default), "256 MiB", "1 GiB" or "4 GiB", and
    the number of repeats as in the prototype; other settings make runs not comparable with each
    other, as the comparison already says (H18).
37. **The support report** follows the decisions (application ID, fio's minimum version). It is an
    archive, whose files the architecture lists, the rows and "Show the Report" being its summary
    (H10, H11). It has the last test's settings, its values and how it ended; fio's own output is
    not kept, so it is not in it. **About** has legal sections for fio (GPL-2.0-only) and libaio
    (LGPL-2.1) where they are bundled (H16).
38. **Stale example texts** in the review panel and the design notes (W28, S19) and the demo's
    relaunch (W29) are fixed in the demo mode, not in the application.
39. **A sustained write cannot be started on FAT**: Linux would first fill its file with zeros, so
    the drive would not be fresh (research README, "The tests"). **Nor where the drive's counters
    cannot be read**, as for a pool, a network share or a folder reached through the system service:
    the speed over time comes from them (maintainer, 2026-11-21). That is tried, not concluded from
    the kind of the place. The place page says so as for the other reasons a test cannot run; the
    quick test and block sizes run there.

44. **Nothing changes the history while a test runs.** The note, the baseline, deleting, "Clear
    History", "Keep Results" and every "Save…" are insensitive, with the tooltip "Not while a test
    runs", in a dialog that is open too, until the test has ended. Looking, searching, comparing and
    copying work.

Settled for M8 (maintainer, 2027-01-01):

50. **No setting is written while a test runs**, since the file of the settings can be on the drive
    that is measured. What is chosen meanwhile, in the Preferences or with a result that is open,
    holds at once everywhere in the window, and is written once the test has ended, also when the
    window was closed. A test that is started waits, as "Preparing", until choices made just before
    are no longer on their way, and "Stop" does not wait for that: the page of the place is back at
    once, without a result. Whether writing worked is not known, so nothing says that a choice is
    saved.

### What a sustained write can say

40. **A sustained write ends at one of three things**: a slowdown that is certain, the time, or the
    amount. More writing after a certain slowdown would only wear the drive. The dialog says so
    before the start, and the caption of the figures has a form for each, and a neutral one where it
    is not known, or where the time and the amount were reached together.
41. **Nothing is concluded across a gap.** Where the counters could not be read for a while, the
    curve is open and the list has "—". When that was before the test was asked to stop, the result
    names neither a slowdown nor its absence, on the page, in the history, in the notification and
    in `podokes run`, and a note says for how long. What comes after that request, while fio
    finishes its last requests, is drawn and listed but is no part of the conclusion, and a gap
    there takes nothing away.
42. **Every amount says whose it is.** "Average" and "Written" are the test's own, and only the
    report of fio gives them; without one they are "—". The drive counts for every program, so its
    count is never given as the test's: the readout, the list and the header while the test runs say
    "the drive wrote" or "the drive has written". The curve, its levels and the amount at a drop
    come from the same counters.
43. **A result of an older version** did not record whether the counters could be read all the time.
    It is shown with its course and a note that says so, unless its seconds themselves show a gap:
    then rule 41 holds. Which limit ended it is said only when the report shows that one alone was
    reached.

### The two views of a quick test

Settled for M8 (maintainer, 2027-01-01). What the grid shows is in [its
part](#the-grid-of-a-quick-test).

45. **Two views of one result.** A finished quick test has the views "Details", the default, and
    "Grid". The switch is in the head of the result, and the choice is remembered for every quick
    test. The view changes nothing else: what is measured, compared, shared or told by the command
    line is the same in both.
46. **The grid has no value of its own.** Its numbers, marks and sentences are those of the results
    table. The number is the median, and the grid says that it is not the best repeat.
47. **One fixed scale for the bar**: `fill = log10(MB/s × 10) / 6`, limited to 0 to 1, from the
    median. It is the same for every drive, row and direction, so that two bars can always be
    compared. The bars are in the grid only, not in Details, the shared image or the command line.
48. **Trust stays visible.** Whether the values can be trusted is said below the grid before how to
    read it, and a value that is in doubt says so in its tile. Less than in Details may be said
    there, never more.
49. **The short labels** are `SEQ1M Q8T1`, `SEQ1M Q1T1`, `RND4K Q32T1` and `RND4K Q1T1`, in the
    grid, the shared image and the text for forums. They are not translated. "T1" is true of every
    job of Podokes, which has one thread, and keeps its numbers from being compared with those of
    many threads.

### What was decided otherwise

Found by the [audit](audit.md) of M7. Where a rule above says something else, this holds.

- **Rule 3**: a limit from 1 TB on is rounded up to a tenth of a TB, since "up to" must not promise
  less than may be written. An amount below 1 GB is in MB or kB.
- **Rule 6**: Shift+Ctrl+S shares the result that is open in its dialog.
- **Rule 9**: when the drive of the page "The Drive Was Unplugged" comes back, its place is shown
  again, which needs no toast.
- **Rule 13**: a folder that is reached directly, on storage without one known drive, has the kind
  of the storage in place of "Folder", for example "ZFS pool". Its tooltip and its page say
  "Folder".
- **Rule 14**: "Full" is about the quick test with its usual settings. With a larger test file set
  in the Preferences the page says what is missing.
- **Rule 17**: the second value of Btrfs has its speed and its doubts in the table, its range in the
  file that is shared.
- **Rule 21**: the text for forums says "Only {k} of {n} measurements", for all its values at once.
- **Rule 22**: the values that only one of two runs measured are counted as not comparable.
- **Rule 23**: the opened row has the values that belong to a speed (operations, latencies, the
  processor). The repeats are the dots of the strip and their range. A value says "Not verified"
  with a glyph and its tooltip, and to a screen reader in words.
- **Rule 25**: a test that could not start made no file, so nothing is said of one.
- **Rule 31**: the note for no baseline is the same for block sizes and sustained writes.
- **Rule 34**: the card and the text say "not from drive", which has room there. On the page of an
  end without values there is no "Share…"; in the dialog it is insensitive. The model is left out
  for the kinds of drives that are not known to have one, such as virtual ones.
- **Rule 36**: "64 MiB" can be chosen too, for slow drives.
- **Rule 44**: the items of a menu are insensitive without a tooltip, which a menu does not show. A
  note that is not saved yet stays editable, and an "Undo" pressed during a test is refused and done
  after it.

## The window and the desktop

### The window as a whole

Podokes has one main window (Adw.Window in the prototype, an AdwApplicationWindow in the
application) with the title "Podokes". While the drives are read it holds a loading page; after
that its content is an AdwNavigationSplitView with a sidebar of places and a content pane.
(Main 25-34)

- **Sidebar**: an AdwNavigationPage with the title "Podokes" and the tag "sidebar", holding an
  AdwToolbarView with a header bar and an AdwSidebar (accessible label "Drives", mode "auto"). The
  sidebar is between 230 and 290 pixels wide. (Main 34-38, 1725)
- **Content**: an AdwNavigationPage with the tag "content", whose title follows the content (see
  "Header bars"), holding an AdwToolbarView with a header bar, an optional AdwBanner under it, and
  one of: the place page, a test, History, or a status page. (Main 43-153, 1629-1650)
- **Dialogs** are libadwaita dialogs attached to the window: one AdwAlertDialog reused for every
  question, AdwDialog for the sustained-write and block-size setup, a result, sharing, comparing,
  the folder chooser stand-in and the support report, AdwPreferencesDialog, AdwShortcutsDialog and
  AdwAboutDialog. They are described in their own parts. (Main 160-306)
- **Toasts** appear in an overlay over the window, centred, 24 pixels above its bottom edge.
  (Main 309-313; podokes.css 9-10)

The prototype draws the window at 1220 by 856 pixels, and at 360 by 820 pixels when the review
control "Narrow Window" is on. It defines no default size, no minimum size and no breakpoint.
The content of a view is centred with a maximum width of 880 pixels; podokes.css also defines
1040 pixels for a class "is-wide" that no view uses. (Main 1714, 343; podokes.css 31-33)

### Header bars

**Loading page.** An AdwToolbarView whose header bar has the title "Podokes" and nothing else.
(Main 28, 1723)

**Sidebar.** An AdwHeaderBar whose end holds the primary menu: a GtkMenuButton with the icon
open-menu, the tooltip "Main Menu", marked as the primary menu (so F10 opens it). Its menu has
four sections: (Main 1606-1610, 1725)

1. "History" (Ctrl+H), "Test Another Folder…" (Ctrl+O).
2. "Save Support Report…".
3. "Preferences" (Ctrl+,), "Keyboard Shortcuts" (Ctrl+?), "About Podokes".
4. "Quit" (Ctrl+Q).

"History" shows the History view; "Test Another Folder…" opens the folder chooser (see "Another
folder, reached indirectly"); the other items open the dialogs of the same names, described under
"History, sharing and the dialogs". (Main 1609-1610) "Quit" does what closing the window does. The
prototype has no such item; it came after `1.0.0`, as Cautes and GX52 have it. (maintainer,
2027-01-02)

**Content.** An AdwHeaderBar that shows the back button of the split view when it is collapsed,
except with one place only (see "One place only"), where it has no back button and the primary
menu at its end instead. (Main 1633)

The title of the content page, which the header bar shows, is: (Main 1632-1649)

- "History" on the History view;
- the place's name ("Home", "KINGSTON", the folder's name) on a place page, a running or finished
  test, and the page of a place that cannot be tested;
- the name of the unplugged place on the page "The Drive Was Unplugged";
- "Podokes" on the page "No Drive Can Be Tested".

On the History view, when it holds results, this header bar also has the button "Select"; in
selection mode it is replaced by one titled "Select Results" or "{n} Result(s) Selected", with
"Cancel", "Compare" and the delete button and no back button. They are described in the History
part. Dialogs have a plain AdwHeaderBar with only the close button, except the result dialog, whose
header bar adds the result menu and a Share button. (Main 1634-1643, 1657-1664, 1734)

### Sidebar of places

An AdwSidebar with one untitled section and up to three titled ones. Every item is an
AdwSidebarItem; a place has a title, a subtitle, an icon and a tooltip. (Main 1612-1626)

**First section, untitled**: one item, "History", icon document-open-recent, subtitle "{n} result"
or "{n} results" (ngettext), counting every finished run in the history, stopped and failed ones
included. Activating it shows the History view; the item is selected while that view is shown.
(Main 1613, 1383)

**Titled sections**, in this order, each shown only when it has at least one item: (Main 514,
1614-1626)

| Section | Holds |
| --- | --- |
| "This Computer" | places on internal drives, the home drive first |
| "Plugged In" | places on USB drives |
| "Other Storage" | storage whose drives Podokes cannot see (a ZFS pool, a network share), the folder reached indirectly, and the item "Another Folder…" as the last item |

Within a section the places keep the order in which the system lists them; a folder picked in the
file chooser comes after the other places of "Other Storage" and before "Another Folder…".
"Other Storage" is therefore always shown. When every USB drive is unplugged, "Plugged In"
disappears. (Main 497-509, 1191-1194, 1386-1389)

**A place item**: (Main 1620-1623)

| Part | Testable place | Place that cannot be tested | Folder reached indirectly |
| --- | --- | --- | --- |
| Title | the place's name or label, for example "Home", "Steam", "Dati_ext4", "KINGSTON" | the same; a drive that is not mounted is named by its model, "ST2000DM008-2FR102" | the folder's name, "Projects" |
| Subtitle | the drive's model, "Samsung SSD 990 PRO 4TB" | the reason: "Full", "Read-only", "Not opened" or "No access" | "Folder, reached indirectly" |
| Icon | drive-harddisk (internal drive), drive-removable-media (USB drive), drive-multidisk (ZFS pool), folder-remote (network share) | the drive's icon | folder |
| Tooltip | "{model}, {size}", for example "Samsung SSD 990 PRO 4TB, 4 TB"; only "{model}" when the size is unknown ("Network share") | "{reason}: {model}, {size}", for example "Not opened: ST2000DM008-2FR102, 2 TB" | "Folder on {model}", or "Folder" when the drive is not known |
| Suffix | a GtkSpinner of 16 pixels with the accessible label "Testing" while a test runs or stops on this place | none | as a testable place |

The icon tells only an internal drive from a USB drive, as the brief requires; it never says hard
disk or SSD. Two places on one drive (A's "Home" and "Steam") both show the drive's model. (Main
443-474, 1622; brief 87-89)

Beyond the prototype:

- Storage that is not one drive has for its model "ZFS pool", "Network share", "Disk image",
  "Several drives" or "Virtual drive"; "Unknown drive" when it cannot be told, and "Drive without a
  name" for a drive that does not say its model.
- A place without a label has the name of its folder; the root of a native system is "System". The
  filesystem that holds the application's own storage is "Home" and is not listed a second time.
- A picked folder that is reached directly, as in a native build, has the model of its drive as the
  subtitle.

Activating a place item selects the place and shows its page (on a narrow window it also shows
the content pane). The place item is selected while its page, or its test, is shown; nothing is
selected on the page "The Drive Was Unplugged". (Main 1377, 1384, 1621, 1627) That holds, too, when
the focus moves into the sidebar, which selects a row in GTK.

**"Another Folder…"**: the last item of "Other Storage", icon folder-open, no subtitle, tooltip
"Test a folder you choose". Activating it opens the folder chooser and selects nothing.
(Main 1619, 1382)

**Footer**: on a system where a drive plugged in while Podokes runs appears only after a restart
(review control "New Drives Need a Restart"), a dimmed caption is shown under the sidebar: "A drive
plugged in while Podokes is open appears only after Podokes is started again." It is shown on the
desktop machine only, never with one place. (Main 39, 377, 1725; podokes.css 51)

### Places that cannot be tested

A place that cannot be tested is listed with its reason and, when selected, its content is an
AdwStatusPage that explains it, compact on a narrow window. The content title is the place's
name. (Main 58-62, 516-521, 1648)

| Reason | Sidebar subtitle | Icon | Title | Description | Button |
| --- | --- | --- | --- | --- | --- |
| Too little free space | "Full" | drive-harddisk | "Not Enough Free Space" | "{place} has {free} free. The quick test needs room for its test file and a little more: free at least 2 GB and come back." | none |
| Mounted read-only | "Read-only" | changes-prevent | "This Drive Is Read-Only" | "{place} is open for reading only, so Podokes can’t write its test file there." | none |
| Not mounted | "Not opened" | drive-harddisk | "Open This Drive in Files First" | "Podokes tests a drive by writing a temporary file into it, so the drive has to be open, and Podokes can’t open drives itself. This {size} drive ({model}) has 4 partitions from Windows: open one of them in Files, then come back." | "Open Files" (pill) |
| No access | "No access" | action-unavailable | "No Access" | "Podokes isn’t allowed to write to {place}." | none |

Beyond the prototype: a place of which it cannot be read what it is on is "Unknown", with the page
"Unknown Drive": "Podokes can’t tell what {place} is on, so it can’t test it." The amount to free is
what the schedule needs, rounded up, and the sentence about a drive that is not opened names Windows
only when its partitions are of Windows, and says in the Flatpak that a drive opened elsewhere is
not seen.

Examples from the prototype: "Archive has 0.4 GB free. …"; "Photos is open for reading only, …";
"This 2 TB drive (ST2000DM008-2FR102) has 4 partitions from Windows: …". "Open Files" opens the
system's file manager; in the prototype it only shows the toast "Prototype: Files opens", which is
not part of Podokes. No place of the prototype has the reason "No access"; the demo mode adds
"Office". (Main 501-506, 517-520, 1648)

**No place can be tested.** When no place can be tested, nothing is selected and the content is an
AdwStatusPage with the icon drive-harddisk, the title "No Drive Can Be Tested", the description
"Podokes measures a drive by writing a temporary file into it and reading it back. None of the
drives here can take one now; each says why on the left." and a pill button "Test Another Folder…"
that opens the folder chooser. The content title is "Podokes". The sidebar still lists every place
with its reason, and each can be selected for its explanation. (Main 48-52, 1236, 1645)

### One place only

On a machine with exactly one place, laptop H, there is no sidebar: the split view is collapsed and
always shows the content, the content's header bar has no back button and carries the primary menu
at its end. History is reached through the primary menu and Ctrl+H, another folder through the
primary menu, Ctrl+O and the place page's menu "More Ways to Test". (Main 1605, 1633, 1651, 1724;
Notes 39)

In the prototype the rule is "one place and the laptop machine". Once a folder is picked on the
laptop, there are two places and the sidebar appears, with "Home", the folder and "Another
Folder…". (Main 1193, 1605)

### Narrow window

The prototype has one narrow layout, at 360 pixels of width, switched by the review control "Narrow
Window" ("360 px wide: the adaptive layout"). What changes at the window level: (Main 343, 1651,
1714, 1726, 1734)

- The AdwNavigationSplitView is collapsed: the sidebar and the content are two pages. Selecting a
  place, "History" (in the sidebar, the primary menu or by Ctrl+H), a picked folder, a started test
  or the banner's "Show" shows the content page; its header bar has the back button to the sidebar.
  A toast's "Show" changes the content without showing the content page (gap W30). States set by the
  review controls open on the content page. `window`, which the prototype does not have, opens on
  the sidebar. (Main 1224, 1341, 1377-1383, 1395, 1414, 1446, 1609, 1724)
- Every status page is compact. (Main 29, 49, 55, 59, 129)
- Views, and the result and comparison dialogs, get smaller margins and gaps (the class
  pk-narrow); the other dialogs keep theirs. (podokes.css 33; Main 185, 226, 1726, 1734)
- The toast overlay is as wide as the window, as in the wide window, and a toast is at most 24
  pixels narrower. (Main 1722; podokes.css 10)

How the place page, the run, the tables, the graphs and the dialogs change is described in their
parts.

### Banner on other pages while a test runs

While a test runs or stops, and the content shows anything other than that test (another place's
page, the page of a place that cannot be tested, "The Drive Was Unplugged", or History), an
AdwBanner is revealed under the content's header bar. The sidebar has no banner. (Main 1604, 1650)

- Title, pattern: "{test name} running on {place}". The test names are "Quick Test", "Quick Test,
  One Workload", "Block Sizes" and "Sustained Write". Example: "Quick Test running on Home". The
  text says "running" while the test stops too. (Main 994, 1650)
- Button: "Show". It selects the running place and shows its test. (Main 1650, 1377)

On another place's page, meanwhile, "Start Quick Test", the menu "More Ways to Test" and the rows
of "More Tests" are insensitive, the warnings are hidden, and the line under the button reads
"Another test is running, on {place}. One test runs at a time." (described in the place page's
part). (Main 1470-1471, 1481-1483)

In selection mode of History with results of mixed kinds, this banner comes under History's own
banner "Only results of the same kind of test can be compared". (Main 1642, 1650)

### Closing the window

Podokes has no background mode and no tray icon. Closing the window means the window's close
button, Ctrl+W, Ctrl+Q or "Quit" in the menu; in the prototype the drawn window's close button is
not wired, and the review control "Close the Window", Ctrl+W and Ctrl+Q stand for it. (Main 347,
1398-1402, 1444; research README 56-57)

- **No test running**: the window closes and Podokes quits. (Main 1399-1401)
- **A test running, or stopping** after "Stop" or Ctrl+.: the AdwAlertDialog opens. Closing while a
  test stops is treated like closing while it runs (rule 15); the prototype closed at once then.
  (Main 1397, 1400, 1256)

| Heading | Body | Responses, in order | Default | Close (Escape) |
| --- | --- | --- | --- | --- |
| "Stop the Test?" | "Podokes can’t keep testing with its window closed. What was measured so far is kept." | "Keep Testing"; "Stop and Close" (destructive) | "Keep Testing" | "Keep Testing" |

"Keep Testing" changes nothing: a test that was stopping goes on stopping, and the window stays open
after it. "Stop and Close" stops the test as Ctrl+. does: the window stays shown through the
stopping state, and when the test has ended as stopped, its test file is removed and its values, if
any were measured, are kept in History (rule 21), the window closes and Podokes quits. Closing again
after "Stop and Close" does nothing: the question is not asked twice. (Main 1403-1405, 1306, 1326)

**Dashed box (prototype only).** When the window is closed, the prototype draws a dashed box in
its place with the application icon, the title "Podokes Is Not Running", the text "The window was
closed. Podokes does not keep testing in the background." and the pill button "Launch Podokes".
It is not part of Podokes. "Launch Podokes" shows the window again on the state it had, without
the finished test, which is in History; it does not go through "Looking for Drives". (Main
315-322, 1408; podokes.css 11-13)

### Notification

Podokes sends one desktop notification when a test ends while the window is not in front: the
review control "Window in Front" is off ("Off: a test that ends sends a notification"), or the
window is closed. A test that ends while the window is in front sends none. (Main 346, 1318-1325;
brief 267-270)

- **Title**, pattern: "{test name} Finished", "{test name} Stopped" or "{test name} Failed", for
  example "Quick Test Finished", "Sustained Write Stopped". (Main 1324, 994)
- **Body**, by kind and ending: (Main 1319-1323)
  - Failed: "{place}: {title of the failure, its first letter in lower case}." The titles are those
    of the run's failure state ("The Drive Was Unplugged", "The Drive Became Full", "The Drive
    Became Read-Only", "The Drive Reported a Read Error", "The Drive Reported a Write Error", "The
    Test Could Not Start"), so the prototype produces "KINGSTON: the Drive Was Unplugged.".
    (Main 986-993)
  - Quick test: "{place} on {model}: large files read at {reading} MB/s, written at {writing}
    MB/s." The values are the medians of "large files, many at once"; ", written at …" is left out
    when writing was not measured; a stopped test ends with ". Stopped early." in place of the full
    stop. Example: "Home on Samsung SSD 990 PRO 4TB: large files read at 3,325 MB/s, written at
    3,532 MB/s."
  - Block sizes: "{place}: reading reaches full speed from {size} blocks." when there is an answer
    (see "Block-size result"); "{place}: stopped early." for a stopped test; and for one that
    finished without an answer "{place}: finished, but the full speed is not known."
  - Sustained write: "{place}: {the sentence of the result}", for example "KINGSTON: After about
    180 MB the speed fell from 20.0 to 7.5 MB/s." (sentences in the sustained write's part). Where
    nothing was found by the rule there: "{place}: finished, but whether the speed fell is not
    known.", and "{place}: stopped early." for a stopped test.
- The notification has no buttons. (Main 363-372)

The prototype draws notifications as bubbles under a drawn top bar, at most three, newest first,
each with the application icon, the title, the body and a dismiss button with the tooltip
"Dismiss". The bubbles, the top bar and that button are not part of Podokes. (Main 350-373, 1324,
1764)

### Toasts

A toast is an AdwToast in an AdwToastOverlay. Only one is shown at a time: a new toast replaces the
current one. In the prototype a toast disappears after 4 seconds, or 7 seconds when it has an
action button, or when dismissed. (Main 309-313, 1409-1411)

| Toast | Action | When | Where |
| --- | --- | --- | --- |
| "Removed a {size} test file that an interrupted test left on {place}" | none | at the start, a test file left by an interrupted test was found and removed; {size} is the file's size, "1 GB" or "256 MB" | Main 1243 |
| "{place} ({model}) was connected" | none | a drive was plugged in and selected | Main 1372 |
| "{place} ({model}) was connected" | "Show" | a drive was plugged in and not selected | Main 1373 |
| "The folder could not be read" | none | the folder picked in the file chooser cannot be read | not in the prototype |
| "Result deleted" | "Undo" | one result deleted | Main 1423 |
| "{n} results deleted" (ngettext) | "Undo" | several results deleted | Main 1423 |
| "The report is not saved: it still had something private in it." | none | in the dialog of the support report: a private name or number was found in one of its files | not in the prototype |
| "The report is not saved: the names that have to be left out could not be read." | none | in the same dialog: the name of the computer or of its user is not known | not in the prototype |
| "The report could not be made" | none | in the same dialog: any other reason | not in the prototype |
| "History cleared" | none | "Clear History" in the alert of Preferences | Main 1406 |
| "Marked as the {kind} baseline of {place}" | none | "Mark as Baseline"; {kind} is "quick test", "block sizes" or "sustained write" | Main 1431, 557 |
| "Baseline removed" | none | "Remove Baseline" | Main 1431 |
| "Command copied" | none | "Copy Command" of a results row | Main 961 |
| "Reading and writing commands copied" | none | "Copy Commands" of a results row | Main 961 |
| "Image copied" | none | "Copy Image" in Share | Main 1697 |
| "Text copied" | none | "Copy Text" in Share | Main 1698 |
| "Saved as {file}" | none | "Save Image…" or a "Save…" in Share, and "Save…" of the support report; {file} is the name of the file that was written | Main 1697-1700, 1737 |
| "{file} could not be saved" | none | the file could not be written | not in the prototype |
| "The history was cleared" | none | "Undo", after "Clear History" of this or another window | not in the prototype |
| "The result could not be deleted" (ngettext) | none | a deletion that was refused or failed | not in the prototype |
| "The history could not be changed" | none | any other change to it that was refused or failed | not in the prototype |
| "This result was deleted" | none | the result of an open dialog was deleted elsewhere | not in the prototype |
| "Test settings reset" | none | "Reset to Defaults" in Preferences | Main 1749 |

The suggested file names have the run's day as an ISO date (rule 4) and "quick-test", "block-sizes"
or "sustained-write", for example "podokes-2026-03-14-quick-test.png"; the support report has the
day it is made, "podokes-report-2026-03-14.tar.gz".

Actions: "Show" selects the place of the drive that was connected and shows its page; it closes an
open result, share, comparison or setup dialog and drops a finished test from the content (it
stays in History). A result dialog with a note that is not saved stays until that is settled (see
"Result dialog"). "Undo" puts back the deleted results (rule 33). (Main 1412-1416)

Two toasts are prototype only: "Prototype: on this system the drive appears after Podokes is
started again" and "Prototype: Files opens". (Main 1368, 1648)

### Plugging and unplugging drives

Drives appear and disappear while Podokes is open; the review group "Plugged In" simulates the USB
drives C, D, E and the read-only SD card. (Main 375-378, 1361-1376)

**A drive is plugged in.** Its places are added to the sidebar, in "Plugged In". Then: (Main
1367-1374)

1. When the selected place was this drive's and its page "The Drive Was Unplugged" is shown,
   nothing runs and no dialog is open, the place is selected again without a toast.
2. Otherwise, when a place page is shown (not a running or finished test, not History), nothing
   runs and no dialog is open, the new place is selected and its page shown, with the toast
   "{place} ({model}) was connected".
3. Otherwise, nothing changes and the toast "{place} ({model}) was connected" with the action
   "Show" offers it.

This is the rule of the decisions: a drive plugged in is selected only when a place is shown,
nothing runs and no dialog is open. (Main 1369; Notes 45; research README 126-127)

On a system where new drives need a restart (see the sidebar footer), nothing is added. (Main
1368)

**A drive is unplugged.** Its places leave the sidebar. Then: (Main 1364-1366, 1351-1354)

- When a test runs on it, the test ends as failed with "The Drive Was Unplugged" (the run's part
  describes that state, whose text adds "Its temporary file is removed when it is back.").
- When it was selected and no test of it is shown, the content becomes the page "The Drive Was
  Unplugged".
- When its finished test is shown, the test stays shown; "Done" then leads to the page "The Drive
  Was Unplugged".
- Otherwise it only leaves the sidebar, without a toast.

**Page "The Drive Was Unplugged"**: an AdwStatusPage, compact on a narrow window, with the icon
drive-removable-media, the title "The Drive Was Unplugged" and the description "{place} ({model})
is no longer connected. Plug it in again to test it; its earlier results are kept in History."
Example: "KINGSTON (DataTraveler 2.0) is no longer connected. …". The content title is the place's
name; nothing is selected in the sidebar. When the place is unknown the description starts with
"The drive" and has no model. (Main 54-56, 1627, 1647)

### Leftover test file

When Podokes starts and finds a test file that an interrupted test left behind, it removes it and
says so in the toast "Removed a {size} test file that an interrupted test left on {place}", for
example "Removed a 1 GB test file that an interrupted test left on Home". (Main 1243; brief
186-188)

### Keyboard and focus

The window handles these keys; the Meta key counts as Ctrl. (Main 1438-1448)

| Keys | Action |
| --- | --- |
| Ctrl+Return | Start the quick test on the selected place; nothing when no place is selected, the place cannot be tested or a test is running |
| Ctrl+. | Stop the running test; nothing while it stops |
| Ctrl+O | Open the folder chooser |
| Ctrl+H | Show History |
| Ctrl+F | Show History |
| Shift+Ctrl+S | Open Share for the result open in its dialog, or else for the finished test shown |
| Ctrl+, | Open Preferences |
| Ctrl+? (also Shift+Ctrl+/) | Open Keyboard Shortcuts |
| Ctrl+W, Ctrl+Q | Close the window, with the question while a test runs |
| F10 | Open the primary menu (GtkMenuButton:primary) |

The handler is attached to the window and does not look at whether a dialog is open. A quick test
started with Ctrl+Return from History shows the place's test. The shortcuts dialog, which lists
exactly these keys, is described with the dialogs. (Main 23, 286-304, 1331-1341, 1606; Notes 125)
While a dialog is open libadwaita gives the window no key, so the dialog of a result answers
Shift+Ctrl+S itself.

**Focus**: it stays where it is when the window crosses a width at which the page changes, but for
a focus in the pane that is then out of sight. Every action has a control that takes focus; the
pointer readout of a graph is the only thing without a keyboard form, and its values are in the
block-size table and the sustained write's 10-second list. The focus order inside the results table
and the comparison is given in their parts.
(Notes 123-124)

### Screen reader

The rules for the whole window: (Notes 123, 126; research README 167-169; Main 38, 66, 72, 81,
86, 1623)

- Every interactive widget has an accessible label: the sidebar is "Drives", the spinner of a
  running place "Testing", the place card is named by the place, the group of warnings "Before you
  start".
- Glyphs beside text (state glyphs, note icons) are decorative and hidden from assistive
  technology; a state is always a word too.
- A value, a verdict or a comparison cell reads as one sentence, while its visible parts are hidden
  from the screen reader; the sentences are given in the parts of the results table and the
  comparison.
- What is hidden has the role of a presentation, which hides all that is in it too. GTK takes the
  accessible state "hidden" back when a widget is shown, so that hides nothing.
- A row of the sidebar is named by its title and its subtitle, "Home, Samsung SSD 990 PRO 4TB",
  since two places can be on one drive; that of a running test adds "Testing". Each of the two
  figures of a finished quick test, and the live speed, is one sentence.
- What scrolls and takes the focus has a name. The number fields of libadwaita (AdwSpinRow) get the
  role of a list item: their own hides them.
- The words of a toast are announced when it appears.
- Every graph has a summary (its sentence, the duration and the amount) and points to its values as
  text.
- Changing text of a running test is announced as a status (RunView 38).

### Right-to-left and large text

**Right-to-left** (review control "Right-to-Left", "The window mirrored, as in Arabic or Hebrew"):
the window, the sidebar, cards, table columns and notes mirror. Graphs, spread strips, the card's
curve, fio commands and the forum text keep left-to-right; number ranges are isolated so that
"464–476" keeps its order; an opened row's chevron turns towards the content. English text in a
mirrored window shows its full stop on the wrong side, which disappears once it is translated.
(Main 344, 1762; podokes.css 307-313; Notes 127)

**Room for the text**: no text is cut off, lies over another or leaves the window, in the usual, the
large and the mirrored window, wide and narrow; `make demo-check` looks at that in every state. A
toast, and the title of the selection in the history, take more lines where one is too narrow, and
the choice in a row of the Preferences has its whole text.

**Large text** (review control "Large Text", "GNOME’s text scale of 1.25") scales the window's text
by 1.25 to check where labels grow. The application follows the system's text scale and has no
setting of its own. (Main 345; Notes 128)

### Light and dark style

Everything is built from the libadwaita tokens and exists in the light and the dark style. The
prototype switches with the review control "Style" ("Light", "Dark"; default "Light"); the
application has no preference and follows the system. The drawn top bar is always dark. The style
of the result card is a separate choice in Share. (Main 22, 25, 341, 355, 1761; brief 392)

### The drives and places of the prototype

These are the drives of the brief. Their values are examples of the rules stated in this document;
the application reads them from the real machine. (Main 439-515; brief 297-360)

**Drives** (Main 442-475):

| Drive | Model | Size | Connection | Icon | Automatic test file |
| --- | --- | --- | --- | --- | --- |
| A | "Samsung SSD 990 PRO 4TB" | 4 TB | "NVMe, PCIe 3.0" | drive-harddisk | 1 GB |
| B | "SanDisk SDSSDH32000G" | 2 TB | "SATA, 6 Gb/s" | drive-harddisk | 1 GB |
| C | "Extreme SSD" | 1 TB | "USB, 5 Gb/s" | drive-removable-media | 1 GB |
| D | "DataTraveler 2.0" | 16 GB | "USB 2.0, 480 Mb/s" | drive-removable-media | 256 MB |
| E | "My Passport 0748" | 1 TB | "USB, 5 Gb/s" | drive-removable-media | 1 GB |
| F | "ZFS pool on several drives" | 8 TB | "Its drives are unknown" | drive-multidisk | 1 GB |
| F (share) | "Network share" | none | "Network" | folder-remote | 1 GB |
| H | "KIOXIA KBG40ZNS512G" | 512 GB | "NVMe, PCIe 3.0" | drive-harddisk | 1 GB |
| G (full) | "WDC WD20EZAZ-00G" | 2 TB | "SATA, 6 Gb/s" | drive-harddisk | none |
| G (read-only) | "SD Card Reader" | 64 GB | "USB 2.0, 480 Mb/s" | drive-removable-media | none |
| G (not mounted) | "ST2000DM008-2FR102" | 2 TB | "SATA, 6 Gb/s" | drive-harddisk | none |

Hints are given for A (slot), C (port), D (USB 2.0), the ZFS pool and the network share; the
place page's part has their texts. The quick-test values of each drive are at Main 445-470, the
block-size curves beside them, and the sustained write finds a drop on A after about 100 GB, on D
after about 180 MB and on H after about 20 GB (28 GB in the run after the firmware update); B, C,
E, the pool and the share do not slow down. (Main 444-471, 478-494, 699-701)

**Places** (Main 497-513; the user's home folder is "/home/alex"):

| Machine | Place | Drive | Section | Filesystem | Total | Free | Special | Folder |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| desktop | "Home" | A | This Computer | ext4, encrypted | 771 GB | 115 GB | the home drive | ~/.var/app/io.github.leinardi.Podokes/data |
| desktop | "Steam" | A | This Computer | ext4 | 2.6 TB | 456 GB |  | /mnt/Steam |
| desktop | "Dati_ext4" | B | This Computer | ext4 | 762 GB | 360 GB |  | /mnt/Dati_ext4 |
| desktop | "Archive" | G (full) | This Computer | ext4 | 1.8 TB | 0.4 GB | Full |  |
| desktop | "Office" | G (full) | This Computer | ext4 | 100 GB | 40 GB | No access |  |
| desktop | "ST2000DM008-2FR102" | G (not mounted) | This Computer |  |  |  | Not opened |  |
| desktop | "Backup" | C | Plugged In | Btrfs | 1 TB | 612 GB | Btrfs | /run/media/alex/Backup |
| desktop | "KINGSTON" | D | Plugged In | exFAT | 15.5 GB | 9.8 GB |  | /run/media/alex/KINGSTON |
| desktop | "Passport" | E | Plugged In | ext4 | 1 TB | 480 GB |  | /run/media/alex/Passport |
| desktop | "Photos" | G (read-only) | Plugged In | exFAT | 64 GB | 22 GB | Read-only |  |
| desktop | "tank" | F | Other Storage | ZFS | 8 TB | 3.1 TB | cannot be verified | /tank |
| desktop | "media on nas" | F (share) | Other Storage | SMB | 12 TB | 4.2 TB | cannot be verified | /run/user/1000/gvfs/smb-share:server=nas,share=media |
| laptop | "Home" | H | This Computer | ext4 | 476 GB | 211 GB | the home drive, the only place | ~/.var/app/io.github.leinardi.Podokes/data |
| none testable | "Home" | H | This Computer | ext4 | 476 GB | 0.6 GB | Full |  |
| none testable | "ST2000DM008-2FR102", "Photos" | G | as on the desktop |  |  |  | as on the desktop |  |
| any | "Projects", "Videos" or "Games" | A on the desktop, H on the laptop | Other Storage | ext4 | as the home drive | as the home drive | reached indirectly | /run/user/1000/doc/3f1a2b7c/{folder} |

"Office" is not in the prototype: it is the sample place that rule 14 asks for, and belongs to the
demo mode. There "tank" and "media on nas" are mounted below `/mnt`, where the Flatpak sees them
(rule 12), and "Projects" has a quick test of its own in the seeded history.

**Seeded history** (Main 692-732), which the review descriptions refer to: on the desktop, A's
"Home" has two quick tests ("New drive", the baseline, and "After the firmware update") and two
block-size runs with the same notes ("New drive" again the baseline); "Steam" a sustained write and
a quick test; B a quick test and a sustained write; C a quick test stopped in round 4 ("Old cable");
D a quick test (the baseline), one with a 1 GB test file ("With a 1 GB test file") and a sustained
write; E three quick tests ("Old cable", the baseline, "New cable", "Front port"); the pool one
quick test. On the laptop, H has quick tests and sustained writes "Before the firmware update" (the
quick test the baseline) and "After the firmware update", and one block-size run. "Hundreds of runs"
adds 236 runs across the desktop's places, also on the laptop (Main 1270). These are sample data,
not content to ship.

### Another folder, reached indirectly

"Another Folder…" in the sidebar, "Test Another Folder…" in the primary menu, in the place page's
menu "More Ways to Test" and on "No Drive Can Be Tested", and Ctrl+O open the system's file chooser
to pick a folder; Podokes opens it but does not draw it (GtkFileDialog, through the file chooser
portal). (Main 50, 1382, 1472-1473, 1607, 1445)

**File chooser stand-in (prototype only).** The prototype draws an AdwDialog "Select a Folder",
440 pixels wide, with the dimmed caption "Prototype stand-in for the system’s file chooser, which
Podokes opens but does not draw." and a boxed list of three folders, each an AdwActionRow with the
icon folder: "Projects" ("~/Projects"), "Videos" ("~/Videos") and "Games" ("~/Games"). Activating
a row picks it; closing the dialog picks nothing. It is not part of Podokes. (Main 232-241, 513,
1735-1736)

**The picked folder** becomes a place in "Other Storage" and is selected and shown at once. One
folder is kept at a time: picking another replaces it. (Main 1392-1396, 1193)

- Sidebar: title the folder's name, subtitle "Folder, reached indirectly", icon folder.
  (Main 1622)
- Place page (its part has the details): icon folder, the model line "Folder on {model}", the pill
  "Indirect", the folder's path ("~/Projects") as the first fact, and the hint "Podokes reaches this
  folder through a system service that slows small transfers down by more than half. The result is
  labelled and never compared with direct results." (Main 1459, 1463, 1478, 1481)
- Its results carry the tag "Indirect" and are never compared with direct ones ("One run went
  through a folder reached indirectly."). (Main 742, 1509)

### State at the first launch of the prototype

The prototype opens on drive A, place "Home", in the state "Start · Ready, with earlier results":
light style, wide window, left-to-right, normal text, window in front, simulation speed 1×, every
USB drive plugged in, "New Drives Need a Restart" off, no condition before the start, "Starting
Fails" off, the seeded history of the desktop. It does not show "Looking for Drives" at its first
launch. The preferences start at their defaults: test file "Automatic", 5 repeats, reading only
off, sustained write 2 minutes and 10 % of the capacity, results kept "Forever". (Main 1182-1187)

**Looking for drives.** At every start the application first reads the drives. Meanwhile the
window shows an AdwStatusPage with a spinner, compact on a narrow window, the title "Looking for
Drives" and the description "Podokes is reading which drives are connected and how.", under a
header bar titled "Podokes". In the prototype it lasts 2.6 seconds. (Main 27-31, 1298, 1723)

**First start.** With nothing measured, the History item reads "0 results" and the place page adds
one sentence on what Podokes does above its button (place page's part). (Main 1234, 1613, 1468;
Notes 91)

### The states of the review controls

The review control "Show" (an AdwComboRow with a search field, in the group "State", with the
description "Puts Podokes into a state of the brief, on this drive where it can. A test then goes
on live. Comparisons use the drives that have the runs.") puts the prototype into one of 71
states, 16 of them (56 to 71) since round 7. (Main 335-336, 538-554, 1760)

Every state starts from the same base: the place page of the drive chosen under "Drive", the
seeded history of its machine, every USB drive plugged in, no test, no dialog, no toast, no
notification, the window shown, the content page shown on a narrow window, the conditions before
a test off and "Starting Fails" off. Kept are the style, the width, right-to-left, large text,
"Window in Front", "New Drives Need a Restart", the speed and the preferences. A state with a
running test then goes on live. (Main 1223-1226, 1292-1295)

Where a state needs another drive, it uses one (the "forced" drive below). A state that needs a
testable place uses A's "Home" when a G place was chosen. Changing the drive in the states "No
drive can be tested", "Drive unplugged while selected", "Drive unplugged", "Drive plugged in" and
every Compare state goes back to "Start · Ready, with earlier results". (Main 1207-1222, 1297)

**Start**

1. "Start · First start, nothing measured yet": the place page with an empty history; History
   reads "0 results". (Main 1234)
2. "Start · Reading the drives": "Looking for Drives" for 2.6 seconds, then the place page. (Main
   1235, 1298)
3. "Start · No drive can be tested": a machine with only "Home" (full, 0.6 GB free), the drive that
   is not mounted and the read-only "Photos"; "No Drive Can Be Tested". (Main 511, 1236)
4. "Start · Ready, with earlier results": the place page with the drive's earlier results. (Main
   1185)
5. "Start · Ready, no earlier results for this drive": the place page without any run of the
   drive in the history. (Main 1237)
6. "Start · Earlier results only from another place of the drive": forced to "Steam", whose drive
   has runs only in "Home". (Main 1216, 1238)
7. "Start · Warnings before the start": "Other Programs Use the Drive" on, and on the laptop also
   battery and power saver. (Main 1242)
8. "Start · A test file from last time was removed": the place page with the toast "Removed a
   {size} test file that an interrupted test left on {place}"; this toast stays until dismissed.
   (Main 1243)

**Quick**

9. "Quick · Writing the test file": a quick test in round 3, writing its test file. (Main 1244)
10. "Quick · Running": a quick test at 47 % of its time. (Main 1245)
11. "Quick · Stopping": at 55 %, in the stopping phase; it ends as stopped about 6 seconds later.
    (Main 1246, 1306)
12. "Quick · Finished": a complete quick test. (Main 1247)
13. "Quick · Finished, compared with the baseline": a complete quick test with the difference to
    the baseline; forced to A's "Home" when the drive has no quick-test baseline. (Main 1248)
14. "Quick · Finished, no baseline yet": a complete quick test; forced to B when the drive has
    a quick-test baseline (A except "Steam", D, E and H). (Main 1217, 1239)
15. "Quick · Values not from the drive": a complete quick test whose small reads came from memory.
    (Main 1249)
16. "Quick · Stopped by the user": stopped at half its time, at the start of a measurement. (Main
    1250)

**Failure**

17. "Failure · Drive unplugged": forced to D unless a USB drive other than the read-only card was
    chosen; the test failed at 32 % and the drive is unplugged. (Main 1209, 1251)
18. "Failure · Drive became full": failed at 62 %. (Main 1252)
19. "Failure · Read error": failed at 41 %. (Main 1253)
20. "Failure · Write error": failed at 71 %. (Main 1254)
21. "Failure · Could not start": the quick test failed at once because fio is missing; "Starting
    Fails" is on. (Main 1255)

**Window**

22. "Window · Closing during a test": a quick test at 40 % with the alert "Stop the Test?". (Main
    1256)
23. "Window · Drive unplugged while selected": forced to D like state 17; the page "The Drive Was
    Unplugged". (Main 1209, 1257)
24. "Window · Drive plugged in while a result is shown": always A's "Home", a complete quick test,
    with the toast "Backup (Extreme SSD) was connected" and "Show". (Main 1209-1210, 1258)

**Block sizes**

25. "Block sizes · Before the start": the setup dialog "Block Sizes". (Main 1259)
26. "Block sizes · Running": at 58 % of its time. (Main 1260)
27. "Block sizes · Finished": a complete block-size run. (Main 1261)

**Sustained**

28. "Sustained · Before the start": the setup dialog "Sustained Write" with the default limit.
    (Main 1262)
29. "Sustained · A very large write": the same dialog with 10 minutes and 15 % of the drive's
    capacity (within the free-space limit); forced to B when 15 % does not fit the free space.
    (Main 1214, 1263)
30. "Sustained · Running": at 55 % of its time; A is forced to "Steam". The prototype had 12 % on D.
    (Main 1212, 1264)
31. "Sustained · Finished, a drop found": forced to D unless the drive drops (A, D, H), A to
    "Steam". (Main 1211-1212, 1265)
32. "Sustained · Finished, no slowdown within the limit": forced to B when the drive drops. (Main
    1213, 1266)
33. "Sustained · Stopped": stopped at 40 % of its time. (Main 1267)

In the application the pool, the share and the folder of the demo refuse this test (rule 39), so
states 28, 29, 30, 32 and 33 are forced to B there, and 31 to D. A's "Home" can show 30, since it
does not need a drop. A write that drops ends when that is certain (rule 40), so 30 and 33 are at 55
% and 40 % of the time that this write takes, on D too, without the 12 % of the prototype. The table
of the [roadmap](roadmap.md#m5-the-sustained-write) has the pairs.

**History**

34. "History · Empty": the History view with no result. (Main 1268)
35. "History · A few runs": the History view with the seeded history. (Main 1269)
36. "History · Hundreds of runs": 236 runs added. (Main 1270)
37. "History · A search with no results": the search "firmware 2019". (Main 1240)
38. "History · Selecting runs to compare": selection mode with A's quick tests "New drive" and
    "After the firmware update" checked (nothing checked on the laptop). (Main 1271)
39. "History · A result opened": the newest quick test open in its dialog. (Main 1272)

**Compare**

40. "Compare · Nothing to compare": always A, a comparison of which one run was deleted. (Main
    1215, 1241)
41. "Compare · No meaningful difference anywhere": always A, quick tests "New drive" and "After the
    firmware update". (Main 1215, 1273)
42. "Compare · Mixed results": always H, quick tests before and after the firmware update. (Main
    1220, 1274)
43. "Compare · Three runs": always E, its three quick tests, writing. (Main 1218, 1275)
44. "Compare · Not comparable": always D, its two quick tests with different test files. (Main
    1219, 1276)
45. "Compare · Block sizes, overlaid": always A, its two block-size runs. (Main 1215, 1277)
46. "Compare · Sustained writes, overlaid": always H, its two sustained writes. (Main 1220, 1278)

**Share**

47. "Share · A quick test": a complete quick test with Share open on "Image". (Main 1279)
48. "Share · Block sizes": Share of the latest block-size run, on A or H, over History. (Main
    1221, 1281)
49. "Share · A sustained write": Share of the latest sustained write, on D or H, over History, with
    the dark card. (Main 1222, 1282)
50. "Share · Text for forums": as state 47, on "Text". (Main 1280)
55. "Share · fio version missing": as state 47, of a result that did not record the version of fio.
    (since round 5)

**Dialogs**

51. "Dialogs · Preferences". 52. "Dialogs · Support report". 53. "Dialogs · Keyboard shortcuts".
54. "Dialogs · About". Each opens its dialog over the place page. (Main 1283-1286)

**Grid**

Since round 7. Each has chosen [the grid](#the-grid-of-a-quick-test), and every state before these
shows Details.

56. "Grid · Finished": as state 12.
57. "Grid · A very fast drive": a complete quick test on "Scratch", a drive X that only this state
    has (Samsung SSD 9100 PRO 4TB, NVMe, PCIe 5.0), with 14,722 MB/s as its highest value.
58. "Grid · A slow drive, values below 1": a complete quick test, forced to D.
59. "Grid · An older result from the history": the latest complete quick test in its dialog, over
    History.
60. "Grid · Compared with the baseline": as state 13, with two values that are slower.
61. "Grid · Marked values": forced to A's "Home"; values limited by the processor, one that varied a
    lot, and two measured while other programs used the drive.
62. "Grid · Values not from the drive": as state 15.
63. "Grid · Cannot be verified": a complete quick test, forced to F.
64. "Grid · Btrfs, a second value for writing": a complete quick test, forced to C.
65. "Grid · Reading only": a complete quick test that only reads.
66. "Grid · One workload": a complete quick test of small pieces, one request at a time.
67. "Grid · Stopped, fewer repeats": as state 16.
68. "Grid · Stopped in the first round, values missing": stopped at 13 % of its time.
69. "Grid · Failed, drive unplugged": as state 17.
70. "Grid · Chosen, while a test runs": as state 10, where nothing differs: no switch, no grid.
71. "Grid · Chosen, a Block Sizes result": as state 27, which has no switch either.

### Review controls (prototype only, not part of Podokes)

The panel on the right (accessible label "Review controls") is headed "Prototype", "Review
Controls", "Switch drives and states, and simulate the system. Not part of Podokes." It stands for
the system around the application. In order: (Main 325-403)

- **"Drive"**: an AdwComboRow "Drive" whose description is the chosen item's line. Items and
  lines, verbatim: (Main 332-333, 523-537)
  - "A · Fast internal SSD, encrypted home": "Two places on one NVMe drive. Limited by its slot
    (PCIe 3.0); “small pieces, many at once” is limited by the processor. History: two quick tests
    (one the baseline), two block-size runs, a sustained write with a drop after 100 GB."
  - "A · Same SSD, “Steam”": "The second place on drive A: not encrypted, same drive and history."
  - "B · Internal SATA SSD": "Its name is cut off by the system. “Large files, one at a time”
    writes at either 255 or 515 MB/s: varied a lot. Sustained write: no drop within 100 GB."
  - "C · External USB SSD, Btrfs": "Btrfs: every writing value is measured twice. Connected at 5
    Gb/s in a 10 Gb/s port. History: a stopped quick test."
  - "D · Slow USB stick": "USB 2.0, about 20 MB/s at first, so a 256 MB test file. Values span four
    orders of magnitude. Sustained write: drops after about 180 MB. The drive to unplug. History:
    one run with a 1 GB file, not comparable."
  - "E · External hard disk": "Large files vary between 78 and 112 MB/s; small pieces 0.6 MB/s.
    History: three runs with different cables, mixed results."
  - "F · ZFS pool, cannot be verified": "The drives behind it are unknown: every value is “Not
    verified”."
  - "F · Network share": "Cannot be verified; includes the network."
  - "G · Full drive": "Mounted, 0.4 GB free."
  - "G · Read-only drive": "An SD card mounted for reading only."
  - "G · Drive that is not mounted": "An internal drive with Windows partitions."
  - "Another folder, reached indirectly": "Picked in the system’s file chooser. Small transfers are
    slowed down a lot; the result is labelled and never compared with direct ones." (the folder
    "Projects" on A)
  - "H · Laptop, nothing plugged in": "One internal SSD with one place: no sidebar, no question
    with one answer. History: quick tests before and after a firmware update (mixed), two
    sustained writes."
- **"State"**: the combo row "Show", described above.
- **"Window and Desktop"**: "Style" (a toggle group with the accessible label "Style": "Light",
  "Dark"); "Narrow Window" ("360 px wide: the adaptive layout"); "Right-to-Left" ("The window
  mirrored, as in Arabic or Hebrew"); "Large Text" ("GNOME’s text scale of 1.25"); "Window in
  Front" ("Off: a test that ends sends a notification"), on by default; "Close the Window" (the
  window's close button; disabled while the window is closed). (Main 339-348)
- **"Top Bar and Notifications"** ("Podokes has no tray icon"): the drawn top bar, always dark,
  with a pill at its start, the date and time as "{weekday} {day} {month}  {HH}:{MM}" (two spaces
  before the time, for example "Sun 20 Dec  12:20"), and fixed icons for the network and the
  volume; under it the notification bubbles. (Main 350-373, 1763)
- **"Plugged In"** ("Plug the USB drives in and out at any time, during a test too."): an
  AdwSwitchRow per USB drive, "C · Extreme SSD", "D · DataTraveler 2.0", "E · My Passport 0748",
  "G · SD card, read-only", all on by default; away from the desktop machine (the laptop, and the
  state "Start · No drive can be tested") they are disabled with the subtitle "On the desktop
  machine only". Then "New Drives Need a Restart" ("Some systems show a drive
  plugged in while Podokes is open only after a restart"), off by default. (Main 375-378,
  1710-1712)
- **"Before and During a Test"** ("Conditions Podokes warns about before the start, and what
  happens during a test."): "Other Programs Use the Drive" ("Marks the values measured
  meanwhile"); "Other Programs Load the Processor"; "On Battery, Power Saver" ("Laptop H only",
  disabled elsewhere); "Memory Answers Small Reads" ("The next quick test: small reads come from
  memory, not from the drive"). What they cause is described in the place page's and the run's
  parts. (Main 380-385, 1491-1497)
- **"Failures"**, with the description "Ends the running test with this failure." while a test
  runs, else "Start a test first; “Starting fails” applies to the next start.": the switch
  "Starting Fails" ("The testing program is missing"), and the buttons "Unplug the Drive" (only
  while a test runs on a USB drive; it also unplugs it), "Drive Becomes Full", "Drive Becomes
  Read-Only", "Read Error" and "Write Error" (only while a test runs, not while it stops).
  (Main 387-394, 1356-1360, 1713, 1772-1774)
- **"Simulation"** ("Simulated time can run faster. The live speed changes four times a second."):
  "Speed" (a toggle group with the accessible label "Simulation speed": "1×", "10×", "60×"; default
  "1×"), and "Start Podokes Again", which shows "Looking for Drives" and then the place page of the
  chosen drive, keeping the history. (Main 396-401, 1299, 1716, 1775)

## The place page and the quick test

This part covers the page of a place, the quick test from its start to its answer, the results
table, the trust states and remarks as they appear in this area, slow drives, reading only, a
stopped test, every failure and the test file left behind by an interrupted test. Line references
point into `art/prototype/Main.dc.html` (Main), `RunView.dc.html` (RunView), `ResultTable.dc.html`
(ResultTable), `Notes.dc.html` (Notes) and `podokes.css` (css). The sidebar, History, the result
dialog, comparisons, sharing, Preferences, notifications and the dialogs of Block Sizes and
Sustained Write are described in their own parts and only named here.

Drive names, speeds, sizes and dates below are the prototype's sample data (the drives A to H of the
brief); each stands for the rule given with it.

### Number and duration formats

These formats serve the whole area (Main 563-590):

- **Speed**: MB/s, decimal. Whole numbers with grouping from 100 up ("3,325"), one decimal from 1 to
  100 ("55.3"), two significant digits below 1 ("0.62", "0.031"). A missing value is an em dash
  "—". The unit is a separate, smaller label "MB/s" after the number. (Main 565-571)
- **Range**: "{min}–{max}" with an en dash, both in the speed format, for example "3,290–3,360". It
  is isolated for bidirectional text and kept left to right (css 312-313).
- **Latency**: "{n} µs" below 1 ms, "{x.x} ms" with one decimal below 10 ms, otherwise "{n} ms"
  (Main 572).
- **Operations per second**: a whole number with grouping, "163,000" (Main 564, 953).
- **Elapsed time**: "{s} s" below one minute, otherwise "{m} min" or "{m} min {ss} s" with two-digit
  seconds; there is no hour form (Main 573).
- **Time left**: "Less than a minute left" below 45 s; otherwise "About {m} min left", with {m}
  rounded to the nearest half minute, at least 1, and a half written as "½": "About 2½ min left"
  (Main 574).
- **Estimate of a drive measured before**: rounded to the nearest half minute; "About 1 min" up to
  one minute, "About {m} min" for a whole number, "About {lo}–{hi} min" for a half, for example
  "About 2–3 min" for 2½ (Main 575).
- **Test file size**: "{n} MB" below 1024 MB, otherwise "{n} GB", so 1024 MB is "1 GB" and 256 MB
  is "256 MB" (Main 581). See gap Q9.
- **Date and time**: "Today, {HH}:{MM}" for today, otherwise "{d} {Mon} {yyyy}, {HH}:{MM}", for
  example "14 Apr 2026, 09:12"; the day alone is "{d} {Mon} {yyyy}" (Main 576-577). The month
  abbreviations are the prototype's English ones; the application uses the locale's.
- **Counts** use `ngettext` with named placeholders: "{n} round(s)", "{n} time(s)", "{n}
  repeat(s)", "{n} value(s)", "{n} of {N} repeats" (plural chosen by {N}). The prototype's
  `plural()` only adds an "s" (Main 582).

All figures that change while a test runs use tabular figures (css 39, 96, 118, 144).

### The place page

The page of a place is the content page of the AdwNavigationSplitView: an AdwNavigationPage whose
title is the place's name, with an AdwHeaderBar that has the back button in a collapsed split view,
and, when the machine has a single place and no sidebar, the main menu at its end (Main 43-46, 1633,
1649). Its content is a clamped column (880 px at most in the prototype) of, in order (Main 64-119;
css 31):

1. The place card.
2. The group "More Tests".
3. The group "Earlier Results", when the drive has results.

While a test runs on another place, an AdwBanner at the top of the page reads "{test name} running
on {place}", for example "Quick Test running on KINGSTON", with the button "Show", which selects the
running place (Main 1650). The test names are given under "Run header card".

In the application, by the decisions above and what a real computer tells (M3, task 5):

- The tag of a place whose drives are unknown reads "Not verified" (rule 23). Storage behind several
  drives, a disk image or a virtual drive has a hint of its own: "Podokes can’t see which one drive
  holds this place, so it can’t check where the data came from. Its values are marked “Not
  verified”: they may be right."
- The generation of PCI Express is what the drive and its slot can do together, not that of the
  moment, which an idle drive lowers. A slot with fewer lanes than the drive has the hint "This
  drive uses 4 PCIe lanes, but its slot only has 2. That limits it to about 2,000 MB/s."
- The path of a folder is shown only when it is reached directly: that of the system service says
  nothing. Its filesystem is left out for the same reason.
- The battery and the power-saver mode are two warnings, each with its own sentence (rule 24): "This
  computer runs on battery, which can slow the drive and the processor down." and "This computer is
  in power-saver mode, which can slow the drive and the processor down."
- The estimate of a drive without a finished quick test ends with "from its connection" only when
  the rate of the connection is known, so never for a network share or a pool: "Estimated 1–5 min".
  Its two ends are the schedule at the speed of the connection and at that of a drive that writes 1
  GiB in 15 s, which held the time of every drive of M3's task 9 but the slow stick. The requests
  that still wait at the end of a write are counted at these speeds; that a drive is slower than
  both is not known before its first run. The amount begins with "writes up to" (rule 19).
- When the settings ask for more than the place can take, or the runner refused the last start
  because of the place, the reason stands below the caption, in the sentence of the command line.
  The menu "More Ways to Test" stays open to the settings then, and a refusal that was about the
  place ends when it is read again.
- Results of a place whose drive is unknown, or has no serial number that tells it from another of
  its model, are those of the place alone: "In this place" and "All {n} Results in This Place". A
  test of one workload is listed with the name of the workload, unless it is the first one.
- "More Tests" has "Block Sizes" since M4; "Sustained Write" comes with M5, "no baseline for {place}
  yet" with the baselines in M6. Until M6 "All {n} Results of This Drive" opens the whole History.
- Where the block sizes cannot be measured, because too little is free, their row is insensitive and
  its subtitle is the reason, in the sentence of the command line. The settings of the quick test do
  not count for it.
- When something else is mounted at the place than the page showed, nothing starts, and the page
  says so until the next start: "What is mounted at the place has changed since it was shown, so
  nothing was tested. Check the place and start again."

#### Place card

A card (a `.card` box; accessible label: the place's name) with three or four parts (Main 66-103;
Notes 134).

1. **Top**: a rounded tile with a 32 px icon, then the name as a title-2 heading, the state tag
   next to it, the drive's model and the facts (Main 67-77).
   - Icon: "folder" for a folder chosen in the file chooser, otherwise the drive's icon:
     "drive-harddisk" (internal), "drive-removable-media" (USB), "drive-multidisk" (the ZFS pool),
     "folder-remote" (the network share) (Main 443-469, 1481).
   - State tag, a small pill with a glyph (Main 1477-1479):
     - a folder reached indirectly: "Indirect", warning tint, the "indirect" glyph;
     - a place whose drives are unknown (ZFS pool, network share): "Cannot be verified", neutral
       tint, the question-mark glyph (see gap Q10);
     - otherwise no tag.
   - Model: the drive's name as it reports it, for example "SanDisk SDSSDH32000G"; for a chosen
     folder "Folder on {model}" (Main 1481).
   - Facts, dimmed and separated by "·" (Main 1458-1459; css 58-60), in order:
     1. for a chosen folder only, its path, for example "~/Projects";
     2. the connection, for example "NVMe, PCIe 3.0", "SATA, 6 Gb/s", "USB, 5 Gb/s", "USB 2.0,
        480 Mb/s", "Network";
     3. the drive's size as "{size} drive", or "{size} in all" for a place on several unknown
        drives; left out when the size is unknown (the network share);
     4. the filesystem, with ", encrypted" when it is: "ext4, encrypted";
     5. "{free} free of {total}", for example "115 GB free of 771 GB".
2. **Hints**, when there are any: one note row each, a 16 px glyph and a wrapping sentence, below
   the top and aligned with its text (Main 78-84, 1460-1463; css 62). In order:
   - the drive's own hints, each with its glyph. The rule: a fact about what holds the drive back,
     with a short explanation; most drives have none and then nothing is shown. The prototype's
     hints (Main 444, 451, 455, 462, 466):
     - "This drive supports PCIe 4.0, but its slot only offers PCIe 3.0. That limits it to about
       3,900 MB/s." (plug glyph)
     - "Connected at 5 Gb/s. This port supports 10 Gb/s." (plug glyph)
     - "Connected at 480 Mb/s (USB 2.0). That limits it to about 40 MB/s." (plug glyph)
     - "Podokes can’t see which drives hold this pool, so it can’t check where the data came from.
       Its values are marked “Not verified”: they may be right." (question-mark glyph)
     - "This is a network share. Podokes can’t check where the data came from, so its values are
       marked “Not verified”. They include the speed of the network." (question-mark glyph)
   - an encrypted place: "This drive is encrypted. The results include the cost of encryption."
     (lock glyph);
   - a Btrfs place: "This place uses Btrfs. Writing is measured twice: what the drive can do, and
     what normal files get on this filesystem." (filesystem glyph);
   - a folder reached indirectly: "Podokes reaches this folder through a system service that slows
     small transfers down by more than half. The result is labelled and never compared with direct
     results." (indirect glyph).
3. **Warnings before a start**, when any apply; see the next section (Main 85-91).
4. **"How Fast Is This Drive?"**: a band on a faint accent tint with the text on the start side and
   the actions on the end side; in a narrow window the actions move below the text, centred (Main
   92-102; css 63-72). See "Starting the quick test".

#### Warnings before a start

A group (accessible label "Before you start") of note rows, each with the icon "dialog-warning" in
the warning colour and one sentence, between the hints and the "How fast" band (Main 85-91; css 45,
66). In order, one for each condition that applies (Main 1491-1497):

| Condition | Sentence |
| --- | --- |
| Other programs are using the drive heavily | "Other programs are using this drive heavily. The results would be lower than the drive can do; the affected values will be marked." |
| Other programs keep the processor busy | "Other programs keep the processor busy. Fast drives may measure lower." |
| The machine is a laptop on battery in power-saver mode | "This laptop runs on battery in power-saver mode, which can slow the drive and the processor down." |

None of them blocks: there is no confirmation, and "Start Quick Test" starts at once (Main
1331-1342; research README, "Interface"). The group is hidden while another test runs (Main
1481). The same sentences appear in the dialogs of Block Sizes and Sustained Write (Main 1670).
What counts as "heavily" or "busy" is not defined (gap Q19). A folder reached indirectly is a hint,
not a warning.

The review controls simulate the conditions with the switches "Other Programs Use the Drive"
(subtitle "Marks the values measured meanwhile"), "Other Programs Load the Processor" and "On
Battery, Power Saver" (subtitle "Laptop H only", disabled on the other machines) in their group
"Before and During a Test" (description "Conditions Podokes warns about before the start, and what
happens during a test."); the state "Start · Warnings before the start" turns on the first, and the
third on the laptop. These controls are not part of Podokes. (Main 380-385, 540, 1242)

#### Starting the quick test

The band has a title-3 heading "How Fast Is This Drive?", a body paragraph, a dimmed caption, and
the actions (Main 93-101).

- **Body** (Main 1467-1468): "[{intro} ]The quick test measures four ways of working, {n} time(s)
  each[, reading only]." with {n} the number of repeats from Preferences, ending in "." or, with
  "Reading Only" on, ", reading only.". The introduction "Podokes measures how fast this drive reads
  and writes, and checks that every number really came from the drive." is put in front while
  History holds no result of this drive, of any kind and in any place. Example: "The quick test
  measures four ways of working, 5 times each."
- **Caption, the time and the amount** (Main 1469): "{estimate} · writes about {amount} GB to a
  temporary file, which is removed afterwards. Your own files are not touched." Example: "About 3
  min · writes about 12 GB to a temporary file, which is removed afterwards. Your own files are not
  touched."
  - {estimate} is described under "Estimates".
  - {amount}, in the prototype, is the repeats divided by 5, times 12 GB (5 GB with reading only),
    times the test file size in GB, rounded, at least 1; for a drive whose automatic test file is
    smaller than 1 GB it is the repeats divided by 5, times 2 GB, whatever the reading-only setting
    (Main 1465-1466). These are the brief's round figures, not a computation (gap Q8).
  - While a test runs on another place the caption is replaced by "Another test is running, on
    {place}. One test runs at a time." (Main 1470-1471).
- **Actions** (Main 98-101):
  - A pill GtkButton "Start Quick Test" in the suggested style. It starts the quick test of every
    workload at once, with no confirmation. It is disabled while any test runs.
  - Next to it, a circular GtkMenuButton with the icon "view-more", the tooltip "More Ways to
    Test", its popover aligned to the end, disabled while any test runs. Its menu (Main
    1472-1473):
    - section "Run Only": "Large files, many at once", "Large files, one at a time", "Small
      pieces, many at once", "Small pieces, one at a time". Each starts at once a quick test of that
      one workload, reading and writing (reading only with "Reading Only" on), titled "Quick Test,
      One Workload".
    - a second section: "Quick Test Settings…", which opens Preferences on its page "Tests", and
      "Test Another Folder…", which opens the system's file chooser.
- **Shortcut**: Ctrl+Return starts the quick test of the selected place; it does nothing when the
  place cannot be tested or a test runs (Main 288, 1331-1332, 1440). See gap Q25.

A start replaces the page with the run view (Main 1338-1342). The settings used are those of
Preferences: test file size, repeats, reading only (Main 616-618).

#### Estimates

The estimate names the length of the test (Main 1451-1455; Notes 57; research README, "The tests"):

- For a drive with a complete run of the same kind of test in History (in any of its places): the
  scheduled length in the "About" format, for example "About 3 min" or "About 5–6 min"
  (Main 1198, 1452).
- Otherwise: "Estimated {lo}–{hi} min from its connection", or "… from its network" for a network
  share, for example "Estimated 2–5 min from its connection". The prototype takes {lo} as 75 % and
  {hi} as 140 % of the scheduled length in minutes, {lo} at least 1 and {hi} at least {lo} + 1
  (Main 1453-1454); the application derives the length from facts such as the link speed (decision
  of the prototype review) and needs its own margin (gap Q11).

The same estimate is used in the subtitle of "Block Sizes" (Main 1484). The estimate is refined
during the run; see "Progress".

#### Group "More Tests"

An AdwPreferencesGroup "More Tests" with two activatable AdwActionRows with a navigation arrow, both
disabled while any test runs (Main 105-108, 1484-1486):

- "Block Sizes", icon "view-list", subtitle "At which block size the drive reaches its full speed.
  {estimate}, writes up to {amount}.", with the estimate and the amount of the schedule, as for the
  quick test. With test files of 1 GiB: "At which block size the drive reaches its full speed. About
  3–4 min, writes up to 8.5 GB."
- "Sustained Write", icon "document-save", subtitle "Whether the drive slows down when a lot is
  written, and when. Writes for {min} min, up to {amount}." with the default limit from Preferences
  for this place: the time, and the amount capped at the share of the drive's capacity and at what
  leaves 10 % of the free space, for example "Writes for 2 min, up to 1.6 GB." (Main 634-638, 1485).

Each opens the start dialog of its test, described in its own part.

#### Group "Earlier Results"

An AdwPreferencesGroup "Earlier Results", shown when History holds at least one ended run of this
drive, in any of its places (Main 110-117, 1474-1489).

- **Description**, first match wins (Main 1488):
  - every run is from another place of the drive: "Measured in {other place}, another place on
    this drive. They are not a reference for {place}, which has no results of its own yet." with
    {other place} the place of the newest run;
  - otherwise "On this drive", or "On this drive, in all its places" when more than one place of
    the drive is listed now (folders reached indirectly not counted), followed by " · no baseline
    for {place} yet" when this place has no baseline of any kind. Example: "On this drive, in all
    its places · no baseline for Steam yet".
- **Rows**: the newest four runs of the drive, newest first, each an activatable AdwActionRow with a
  navigation arrow that opens the result dialog. Title "{kind} · {date}", for example "Quick test ·
  Today, 14:05"; subtitle the run's main result, then "on {place}" when the drive has more than one
  place or the run was in another place, then the note in curly quotes, joined by " · "; tags as
  suffixes. The row format, the main results and the tags ("Baseline", "Stopped", "Failed",
  "Indirect", "Not from the drive") are those of History, which is the authority (Main 1498-1515).
- **More**: when the drive has more than four, an AdwButtonRow "All {n} Results of This Drive" with
  the end icon "go-next" opens History filtered to this drive (Main 115, 1489, 1378).

The kinds are "Quick test", "Block sizes" and "Sustained write" (Main 557).

### The run view while a quick test runs

The run view takes the place of the place page from the start until "Done"; the page title stays the
place's name (Main 121-125, 1631, 1646; Notes 41). It is a column of (RunView 28-156):

1. the run header card (while the test runs) or the answer card (when it has ended);
2. the results table (always while running; when ended, unless the test failed before any value).

Returning to the place by the sidebar while the test runs shows the run view again; on any other
page the banner under the content's header bar offers it (Main 1650).

#### Phases

A quick test is a schedule of segments; every state follows from the time (Main 611-625, 1302-1313).

- **Rounds**: as many as the repeats (5 by default). Each round first writes a new test file (the
  phase "writing the test file"), then measures each workload of the run, reading and then writing
  for each workload, in the order of the table (Main 619-622). The decision orders all reads of a
  round before its writes (research README, "The tests"); the prototype interleaves them (gap Q26).
- **Measuring**: one measurement is one workload in one direction in one round.
- **Stopping**: from "Stop" until the test program has ended (see "Stop and stopping").
- **Ended**: complete, stopped or failed. A test that ends other than complete keeps only the
  measurements that had finished; the one in progress is dropped (Main 1316).

The live values are refreshed four times a second (Main 560, 1187, 1309). The review control
"Simulation" ("Simulated time can run faster. The live speed changes four times a second.") with
"Speed" "1×", "10×", "60×" is a prototype tool (Main 396-401, 1775).

#### Run header card

A card (accessible label "Test in progress") with a top part in three blocks that wrap in a narrow
window, a live row, and an optional note (RunView 30-70; css 90-103).

1. **Title and state** (RunView 32-39):
   - Title, a title-3 heading: "Quick Test", or "Quick Test, One Workload" for a test started from
     "Run Only" (Main 994).
   - State pill next to it, a glyph and a word (Main 1001, 1013, 1021; css 75-82):
     - "Measuring": triangle glyph, accent tint;
     - "Writing test file": file glyph, accent tint;
     - "Stopping": square glyph, neutral.
   - A dimmed caption: "{place} · {model} · {n} round(s), {size} test file", for example "Home ·
     Samsung SSD 990 PRO 4TB · 5 rounds, 1 GB test file" (Main 998).
   - A status sentence, announced as a status (role "status") (Main 1012-1014):
     - stopping: "Stopping. The values measured so far are kept."
     - writing the test file: "Round {k} of {n}: writing a new {size} test file." For a slow drive,
       in the first 3 s of the first file the size reads "1 GB" (see "Slow drives").
     - measuring: "Round {k} of {n}: {workload}, {direction}." with the workload's short name
       ("large files, many at once", "large files, one at a time", "small pieces, many at once",
       "small pieces, one at a time") and "reading" or "writing" (Main 430-435). Example: "Round 2
       of 5: small pieces, many at once, writing."
2. **Progress** (RunView 40-43; Main 1015-1016):
   - A line with "{elapsed} of about {length}" on the start side, {length} being the schedule's
     length rounded to 10 s, for example "1 min 24 s of about 3 min 10 s", and on the end side
     "[Estimate: ]{time left}", for example "About 2 min left" or "Estimate: About 2½ min left".
     The prefix "Estimate: " is shown while the first test file is written for a drive that has no
     complete quick test in History (Main 1002). The end side is empty while stopping.
   - Below it a GtkProgressBar (accessible label "Progress of the test"), filled with elapsed time
     over the length.
   - The decisions require the estimate to be refined during the run; the prototype's length is
     fixed from the start (gap Q11).
3. **Action** (RunView 44-47): a pill GtkButton "Stop", shown until stopping; while stopping a
   16 px spinner (accessible label "Stopping") and a disabled pill button "Stopping…".

**Live row** (RunView 49-64; Main 1016-1024):

- A dimmed caption: "Now, reading", "Now, writing", "Writing the test file, now", or "Stopping".
- The live speed, 22 px, tabular, in the speed format with a smaller "MB/s"; "—" without a unit
  while stopping or when nothing is measured. It is not announced (aria-live off): the status
  sentence carries the state. The live speed comes from the drive's own counters, the results from
  fio's JSON (research README, "fio").
- The sparkline, hidden while stopping (Notes 42, 137):
  - Above it a dimmed caption, hidden from assistive technology: "This measurement · highest
    {speed} MB/s", for example "This measurement · highest 3,512 MB/s". Empty before the first
    sample.
  - A filled line drawing, 300 × 32 in the prototype, of the live speed since the current
    measurement began (at most the last 80 samples, 20 s), drawn from the start side and filling
    the width over the measurement's scheduled duration; its top is 110 % of the highest sample
    (Main 1018-1020).
  - It starts over at each measurement, that is each workload and direction and each test file,
    so that a change of workload never looks like the drive slowing down (Main 1310; Notes 42).
  - It disappears when the test ends; the speed traces stay in the saved run and its JSON export.

**Note on a slow drive** (RunView 65-69; Main 1026): shown during the first test file of a drive
that gets a smaller automatic test file, from the moment its size is chosen: an info row with the
icon "dialog-information": "This drive writes slowly, so Podokes uses a {size} test file: about 15
seconds of writing. The test then takes about 6 minutes." The duration is fixed text in the
prototype (gap Q12).

#### Stop and stopping

- "Stop", or Ctrl+period (listed as "Stop the Test"), enters the stopping phase at once; there is no
  confirmation (Main 289, 1350, 1441). Closing the window during a test asks first; that dialog is
  described with the window.
- Stopping changes the pill to "Stopping", the sentence to "Stopping. The values measured so far are
  kept.", empties the time left, hides the sparkline, shows "—" as the live speed and replaces
  "Stop" with the spinner and "Stopping…" (Main 1001, 1012, 1015, 1023).
- In the prototype stopping lasts about 2.2 s of real time (6 s in the state "Quick · Stopping"),
  then the test ends as stopped (Main 1246, 1306). The application stops fio with SIGTERM and
  SIGKILL after 5 s (research README, "fio").

#### In the application (M3, task 6)

- Two more pills say what the runner does outside of the rounds: "Preparing" with "Preparing the
  test." before the first test file, and "Finishing" with "Removing the test file." after the last
  measurement. Both are neutral.
- Nothing on the page moves by itself, so there is no spinner while stopping: the pill has its still
  square and the button reads "Stopping…" and is disabled. The line of the speed is drawn anew with
  each value, four times a second at most, and the bar with it.
- Where no single drive is known (a network share, a pool, a disk image, a folder reached through
  the system service) nothing counts what is moved, so the live speed is "—" and there is no line.
  The time and the bar go on.
- The length is corrected during the test: when the size of the test file is chosen, after the first
  file, and after each round. "Estimate: " stands before the time left until the first file is
  written, on a drive without a finished quick test.
- The size in the caption and in the sentence is that of the test file in use, in the units of the
  file: "5 rounds, 1 GiB test file". Before it is known the caption has the rounds alone.
- The note on a slow drive gives the length as it is estimated: "This drive writes slowly, so
  Podokes uses a 256 MiB test file. The test then takes about 6 min." It is shown only when Podokes
  chose the size, not when the settings ask for it.
- The place is marked in the sidebar by a still glyph with the accessible label "Testing" (rule 7).
  The banner on the other pages reads "Quick Test running on {place}" with "Show".
- A test that is refused before it begins because of the place, or of another test that uses the
  drive, leaves no page behind: the page of the place is back with the reason below the caption of
  the button. When what Podokes needs is missing, the answer is "The Test Could Not Start".
- The place page has no caption "The quick test is running here.", which task 5 had for the time
  without a run view: the run view stands there now.
- The titles of a failure are "The Drive Was Unplugged", "The Drive Became Full", "The Drive Became
  Read-Only", "The Drive Reported a Read Error", "The Drive Reported a Write Error" and, for what is
  not the drive's fault, "The Test Could Not Go On". Below it stands whether the temporary file was
  removed or is still there.
- A notification of a test of one workload names it: "small pieces (one at a time)". It ends with
  "Not verified." or "Not from the drive." when that is so of a value it tells, and with "Stopped
  early." after a stop. Its title is "Quick Test Finished", "Quick Test Stopped" or "Quick Test
  Failed" for such a test too, as in rule 26, also when it could not start.

### The results table

A card (accessible label "Results") with a head row, one row per workload, the opened part of a row
under it, and a footer of notes (ResultTable 28-76; Main 924-983; Notes 138). It is a grid of three
columns, the workload and two value columns of equal width (210 px in the prototype); a GtkGrid or a
GtkColumnView (css 130; Notes 138). It shows during the run, filling in as values arrive, and after
the end.

#### Head and rows

- **Head row**, hidden from assistive technology: "Workload", "Reading", and "Writing" or, on Btrfs,
  "Writing · drive / normal files" (ResultTable 29; Main 963).
- **Workload rows**, always all four, in this order (Main 429-434):

| Plain name | Technical description | Meaning (opened row) |
| --- | --- | --- |
| "Large files, many requests at once" | "Sequential · 1 MiB · queue depth 8" | "Copying big files at full speed." |
| "Large files, one request at a time" | "Sequential · 1 MiB · queue depth 1" | "Playing or loading one big file." |
| "Small pieces, many requests at once" | "Random · 4 KiB · queue depth 32" | "Heavy parallel work." |
| "Small pieces, one request at a time" | "Random · 4 KiB · queue depth 1" | "Starting programs, everyday responsiveness." |

- The workload cell is one button that opens and closes the row: a "go-next" chevron that turns a
  quarter towards the content when open (the other way in right-to-left), the plain name as a
  heading and the technical description in monospace, dimmed, kept left to right (ResultTable
  32-35; css 134-140, 308-310). Accessible label "{plain name}, {technical description}. Show
  details" or "… Hide details"; its expanded state is exposed (Main 959).
- Two value cells, reading and writing.

#### Value cell

Each cell has, top to bottom: the value in bold with "MB/s", the marks, a second line with the
spread strip and a short text, and on Btrfs a third line (ResultTable 36-55). The visible parts are
hidden from assistive technology; one sentence replaces them (see "Accessible sentence"). In a
narrow window each cell also shows its direction, "Reading" or "Writing", since the head row is
hidden (css 165-168). The cell's tooltip is "{Reading|Writing}[ · {mark}…]", for example "Reading ·
Limited by the processor" (Main 945, 947).

States, first match wins (Main 934-944):

| State | Value | Second line |
| --- | --- | --- |
| Not part of this run: the writing column with "Reading Only" on | "—" | "Reading only" |
| Not part of this run: another workload in a one-workload test | "—" | "Not part of this test" |
| Measured now, no finished repeat yet | the live speed, "MB/s" | "Repeat 1 of {N}, now" |
| No value yet, while the test runs | "—" | "Waiting" |
| No value, after the end (stopped or failed before it) | "—" | "Not measured" |
| A value not from the drive | the median, struck through and dimmed | "Not from the drive", bold, in the error colour; no strip |
| Measured now, with finished repeats | the median of the finished ones | strip, "Repeat {n+1} of {N}, now" |
| Fewer repeats than the run has (while running, or stopped) | the median | strip, "{n} of {N} repeats" |
| All repeats | the median | strip, the range "{min}–{max}" |

- The cell measured now is outlined in the accent colour on a faint accent tint (Main 947; css 142).
- In a narrow window the range text is hidden; the strip remains (css 170).
- {N} is the number of rounds of the run (5 by default); "x of 5 repeats" is the label of a value
  from a stopped or unfinished test (research README, "The tests").

#### Spread strip

A drawing of 92 × 12 px (64 px in a narrow window), kept left to right (ResultTable 44-51; Main
908-912; css 158-163, 308; Notes 140):

- a thin track across;
- a short vertical tick at the centre for the median;
- a faint thick bar from the lowest to the highest repeat;
- one dot per finished repeat. While the test runs and the value is incomplete, the newest dot is
  in the accent colour.
- The scale is relative to the median and symmetric around it: it spans the larger of ±50 % and the
  farthest repeat's deviation, so a steady value shows its dots close to the tick and a value that
  varied a lot fills the strip.

#### Marks

16 px rounded squares with a glyph drawn at 11 px after the value, each with a tooltip and an
accessible label equal to its name, in this order (Main 929-933; ResultTable 41; css 149-153):

| Mark | Glyph and style | Shown when |
| --- | --- | --- |
| "Not from the drive" | cross, error background | the value did not come from the drive |
| "Not verified" | question mark, neutral | the place's drives are unknown |
| "Limited by the processor" | chip, neutral | one processor core was fully busy (90 % of a core or more, research README) |
| "Varied a lot" | wave, warning tint | at least 3 repeats and their range above 25 % of the median (Main 918) |
| "Other programs used the drive" | two arrows, warning tint | the drive's counters showed other activity during the measurement |

A mark is shown only once the cell has a value. The thresholds for "varied a lot" and for other
activity are not decisions (gap Q18). In the prototype, other activity is marked on every
measurement that ran while the review switch "Other Programs Use the Drive" was on (Main 1308).

#### Btrfs second value

On a Btrfs place each writing cell with a value has a third line, "Normal files" and the median in
bold with "MB/s", for example "Normal files 260 MB/s": what ordinary files get on this filesystem,
while the main value is what the drive can do (ResultTable 54; Main 918, 947; research README,
"Verified results"). Reading cells have no second value. The second value has no range, count,
strip or marks (gap Q3).

#### Accessible sentence

Each value cell reads as one sentence, built as (Main 946):

"{Direction}: {value part}{remarks}."

- {Direction}: "Reading" or "Writing".
- {value part}:
  - with a value: "{median} MB/s, median of {n} repeat(s)", with ", from {min} to {max}" when there
    is more than one; while only the live speed is shown: "{speed} MB/s, measuring now";
  - without one: the second line's text, for example "Writing: Waiting.".
- then, in order: ", not from the drive, not compared"; ", normal files {median} MB/s" on Btrfs;
  each remark in lower case (", limited by the processor", ", varied a lot", ", other programs used
  the drive"); ", not verified".

Example (Notes 126): "Reading: 3,325 MB/s, median of 5 repeats, from 3,290 to 3,360, limited by the
processor."

#### The opened row

Activating the row's button shows, under the row, a compact table on the row's own columns (a
GtkGrid of labels; accessible label "Details of {plain name}") (ResultTable 58-67; Main 949-961;
Notes 53, 139):

1. The workload's meaning across the full width, dimmed, for example "Copying big files at full
   speed."
2. Four lines, each a dimmed name and the reading and writing values in their columns:
   - "Operations per second", for example "163,000";
   - "Mean latency", for example "196 µs";
   - "99 % of requests below", for example "2.1 ms";
   - "Processor use": "One core at 100 %" for a value limited by the processor, otherwise a
     percentage.
   A column with no value, or a value not from the drive, shows "—". The prototype calculates these
   from the median and uses sample percentages for the processor (Main 952-956); the application
   takes them from fio's JSON.
3. A line "Source" only when a value of the row is not from the drive: "Not from the drive", bold in
   the error colour, in its column and "—" in the other (Main 957; css 186).
4. A footer: a flat GtkButton with the icon "edit-copy", labelled "Copy Commands" when the run
   measured both directions, or "Copy Command" with reading only; beside it the dimmed caption
   "fio, on {folder}", the real folder of the test, or "fio, on the test folder" when it is unknown
   (Main 958, 961; css 188).
   - It copies the fio command of each direction, which holds the real folder path, since it is for
     the user's own use and not a shared result (Notes 53; research README, "Interface").
   - The prototype's command is "fio --name=podokes --filename={folder}/podokes-test.tmp
     --size={size} --direct=1 --ioengine=io_uring --rw={read|write|randread|randwrite}
     --bs={1M|4k} --iodepth={depth} --runtime=3 --time_based", with {size} "1G" or "{n}M" (Main
     920-923). It does not match the jobs of the decisions (gap Q2).
   - An AdwToast confirms: "Reading and writing commands copied" or "Command copied" (Main 961).

Several rows can be open at once. The focus order is each workload's button, then, when open, its
Copy Commands button, then the next workload (Notes 124). The open rows are forgotten when a new
test starts and on "Done" (Main 1341, 1352).

#### Table notes

Under the rows, a footer of note rows, each a glyph, a bold lead and a sentence; the lists name the
affected values as "{short name}, {direction}", joined by "; ", first letter capitalised (Main
965-983; ResultTable 69-75). In order, each when it applies:

1. **Not from the drive** (error glyph colour, cross): "Not from the drive:" "{values}. The drive’s
   counters show that most of this data came from memory, so this value is struck through and never
   compared." With more than one value: "… so these values are struck through and never
   compared." Example: "Small pieces, many at once, reading; small pieces, one at a time, reading.
   The drive’s counters show …"
2. **Not verified**, only while the test runs, on a place whose drives are unknown (question mark):
   "Not verified:" "Podokes can’t see where this place’s data comes from. The values may be right."
3. **Limited by the processor** (chip): "Limited by the processor:" "{values}. One processor core
   was fully busy, so the drive could probably do more."
4. **Varied a lot** (warning colour, wave): "Varied a lot:" "{values}. The repeats were far apart,
   which is normal for some drives. Only very large differences can be seen in this row." With more
   than one: "… in these rows."
5. **Other activity** (warning colour, arrows): "Other activity:" "{values}. Other programs used the
   drive meanwhile, so these values are probably lower than the drive can do."
6. **Btrfs** (filesystem glyph): "Btrfs:" "writing is measured twice. The first value is what the
   drive can do; “normal files” is what ordinary files get on this filesystem, which writes them in
   a way that costs speed."
7. **Smaller test file**, on a slow drive once the size is chosen (file glyph): "Test file of
   {size}," "about 15 seconds of writing on this drive. Only results with the same file size are
   compared."
8. **Reached indirectly** (warning colour, indirect glyph): "Reached indirectly:" "this folder goes
   through a system service that slows small transfers down by more than half. The result is
   labelled and never compared with direct results."
9. **Reading only** (info glyph): "Reading only:" "writing was not measured. Every round still wrote
   a test file to read back."
10. **Verified**, only while the test runs, when there is at least one value, none is not from the
    drive and the place's drives are known (check glyph): "Verified:" "the drive’s own counters
    confirm that every value so far came from the drive."

After the end, the trust state moves to the answer card, so the table repeats neither "Verified"
nor "Not verified".

### The answer when the test ends

When the test ends, the run header card becomes the answer card and the table stays below it; the
run is put first in History (Main 1314-1317; RunView 73-113). The answer card (accessible label
"Result") has, top to bottom: the head, a body text (stopped or failed), the figures, the notes and
the actions. The same card opens in the result dialog, with differences named under "In the result
dialog".

#### Head

A round 44 px badge with a glyph, then a dimmed caption above a title-2 heading (RunView 75-81;
Main 1029-1038; css 108-114):

| Ending | Badge | Title |
| --- | --- | --- |
| Complete | check glyph, neutral (no colour for good or bad) | "{test name} Finished": "Quick Test Finished", "Quick Test, One Workload Finished" |
| Stopped | square glyph, neutral | "Stopped in Round {k} of {n}" |
| Failed | exclamation glyph, error colour; a cross for "could not start" | the failure's title, see "Failures" |

Caption: "{place} · {model} · {date}[ · Baseline]", for example "Home · Samsung SSD 990 PRO 4TB ·
Today, 14:05"; " · Baseline" when the run is the baseline (Main 1029).

#### The two large figures

Two figures side by side (one with reading only; one column in a narrow window), each a tile with a
dimmed label, a large tabular number with a smaller "MB/s", a dimmed line and, on Btrfs, a fourth
line (RunView 84-98; Main 1040-1047; css 115-126; Notes 50, 141):

- The workload is the run's first: "Large files, many requests at once" for a full quick test, the
  chosen workload for a one-workload test (Main 1041).
- Label "Reading" or "Writing"; a direction without a value has no figure.
- Number: the median; struck through and dimmed when it is not from the drive (css 120).
- Line, first match wins: "Not from the drive"; "Not verified"; "{n} of {N} repeats"; "From {min}
  to {max} in {N} repeats", for example "From 3,290 to 3,360 in 5 repeats"; followed by ", varied a
  lot" when that remark applies (Main 1044-1045). See gap Q23.
- On Btrfs, under the writing figure: "Normal files on Btrfs: {median} MB/s" (Main 1045).
- Under the figures, a dimmed caption: for the first workload "Large files, many requests at once:
  copying big files at full speed. Drives are usually sold with this figure. All four ways are in
  the table."; for another workload "{plain name}: {meaning in lower case}.", for example "Small
  pieces, one request at a time: starting programs, everyday responsiveness." (Main 1047).

There is no score and no colour for good or bad (research README, "Interface").

#### Trust line

The first note under the figures, when the run has at least one value (Main 1048-1054; Notes 54):

- **Verified** (check glyph): "Verified." "The drive’s own counters confirm that all {n} values
  came from the drive." With one value: "… confirm that the value came from the drive." With two:
  "… confirm that both values came from the drive." A quiet line: neutral glyph, no colour.
- **Not from the drive** (cross, error colour): "{n} value(s) did not come from the drive." "They
  are struck through and never compared. The table says which." Example: "2 values did not come
  from the drive."
- **Not verified** (question mark): "Not verified." "Podokes can’t see where this place’s data comes
  from, so it can’t check it. The values may be right."

The rule behind them is the decision on verified results: verified when at least 90 % of fio's bytes
appear on the drive's counters, not from the drive below that, "cannot be verified" when no physical
drive is known, which the answer shows as "Not verified" (research README, "Verified results").

#### Other notes

After the trust line, in this order, each when it applies (Main 1076-1091):

1. **Baseline comparison**, for a complete run that is not itself the baseline when its place has a
   quick-test baseline (Main 1077-1081, 770): comparison glyph, lead "Compared with the baseline of
   {day}:" and the summary, first letter in lower case:
   - "no meaningful difference in any of the {n} values."
   - otherwise the counts that are not zero, in the order "faster in {a}", "slower in {b}", "no
     meaningful difference in {c}", "not comparable in {d}", joined by ", ", then " of {n} values."
     Example: "Compared with the baseline of 12 Sep 2025: faster in 1, slower in 1, no meaningful
     difference in 6 of 8 values."
   - when the runs cannot be compared at all: "not comparable. {reason}", with the reasons of the
     comparison part, for example "not comparable. Different test file sizes, 256 MB and 1 GB."
     (Main 735-744, 760-769).
   - The words and the rule for a difference are those of the comparison part. See gap Q7.
2. **No baseline yet**, for a complete run of every workload when its place has no quick-test
   baseline and the run is not one (Main 1083, 771): flag glyph, "No baseline for this place yet:"
   "mark a result as the baseline, and later quick tests here show how they differ from it."
3. **Fewer repeats**, for a stopped run (info glyph): "Fewer repeats:" "not compared, and can’t be a
   baseline, because a comparison needs all {n} repeats." (Main 1084)
4. **Reached indirectly**, for a folder reached indirectly (warning colour): "Reached indirectly."
   "Small transfers are much slower this way; this result is never compared with direct ones."
   (Main 1085)
5. **Hints**, unless the test failed before any value: the drive's hints, without the ones about an
   unknown drive, which the trust line covers, then "This drive is encrypted. The results include
   the cost of encryption." for an encrypted place, each with its glyph and no lead (Main
   1086-1090). The Btrfs explanation is in the table's notes.

#### Actions

A row of pill buttons (RunView 104-111; Main 1030-1037, 1080-1083):

- "Done", suggested style: returns to the place page; when the place is gone meanwhile (an unplugged
  drive), to the page "The Drive Was Unplugged" described with the sidebar (Main 1351-1355).
- "Run Again": starts the same test at once on the same place (a one-workload test with the same
  workload), with no confirmation; disabled when the place is not available; absent after the
  failure "unplugged" (Main 1037, 1343-1346). It uses the settings of Preferences (gap Q4).
- "Share…": opens the share dialog; absent after a failure without any value (Main 1030).
  Shift+Ctrl+S does the same (Main 1447).
- "Mark as Baseline": with the note "No baseline for this place yet". It marks the run as the
  quick-test baseline of its place and shows the toast "Marked as the quick test baseline of
  {place}" (Main 1083, 1425-1432). See gap Q6.
- "Compare With Baseline": with the baseline comparison note; opens the comparison of the baseline
  and this run, the baseline as reference (Main 1080).
- "Save Support Report…": only after the failure "could not start"; opens the support report dialog
  (Main 1037).

#### In the result dialog

The same card, opened from Earlier Results or History, differs (Main 1029-1032, 1654-1665): the
caption starts with the kind ("Quick test · Home · …"), a run with a note has the note in curly
quotes as its title ("“After the firmware update”"), and "Done" and "Run Again" are absent; Run
Again, the baseline, Compare With Baseline and Delete are in the dialog's menu (Main 1657-1663). The
result dialog is described in its own part.

#### In the application (M3, task 7)

- The notes of the table and of the answer are drawn in the colour of the text; only a warning and
  an error have a tint. The question mark stands for "Not verified" everywhere.
- "Not verified:" gives the reason, in the words of the command line: "Not verified: its files are
  on another computer, and the values include the speed of the network. The values may be right."
  The line below a figure keeps what is known of its repeats and adds it: "3 of 5 repeats · not
  verified".
- Every row has its button from the start of the test. "Copy Commands" is there once a value of the
  row was measured, and copies the commands as they ran, with the engine that ran them and, on
  Btrfs, that of the normal files.
- The range of the repeats stays in a narrow window, below the strip where there is no room beside
  it: it is the number the strip draws. The strip stays 92 px wide.
- "Limited by the processor" and "Varied a lot" name values, not rows: "Only very large differences
  can be seen in these values."
- The note of a smaller test file reads "Test file of 256 MiB: smaller than usual, because this
  drive writes slowly. Only results with the same file size are compared." The time it takes was a
  constant in the prototype. It is shown only when Podokes chose the size.
- The value of normal files on Btrfs is checked by itself. When it did not come from the drive it is
  struck through, in the table and on the figure, and when its counters could not be read it is "Not
  verified". Those words stand below it, "Not from the drive" or "Not verified", unless the value of
  the drive says the same. Its sentence has them too: "normal files 9,000 MB/s (not from the drive,
  not compared)".
- The tooltip of a value is that of the whole cell; the marks have none of their own, and the
  sentence of the cell names them.
- When what follows a test in the application ends by a mistake of its own, the answer is "The Test
  Could Not Go On" with the values measured before, or "The Test Could Not Start" when nothing had
  begun.
- Once the test has ended, "Reached indirectly" stands on the answer only, as the trust line does.
- The caption names the workload of a test that has only one, and the size of the test file when it
  is not 1 GiB: "KINGSTON · DataTraveler 2.0 · Today, 12:20 · 256 MiB test file". The title is
  "Quick Test Finished" for a test of one workload too.
- A test that `podokes run --limit` ended before its last round says what was written, and what the
  limit was, in the note "Limit:". The window sets no limit itself.
- The body of a stopped test leaves the baseline to the note "Fewer repeats:", which has it. That of
  a full drive asks for some space without an amount, which depends on the test. Every body says
  whether the temporary file was removed or is still there.
- "Save Support Report…" is on the page only. A test that could not start is no result, so the
  dialog of a result never has it.

### The grid of a quick test

A second view of a finished quick test, for people who know disk benchmarks as a grid of large
numbers: four rows, reading and writing (`ResultGrid.dc.html`, and "Quick test, the grid view" in
`Notes.dc.html`, of round 7). The rules are 45 to 49. Where this part says something else than the
prototype, this part holds.

#### The switch

An `AdwToggleGroup` at the end of the head of the answer, with the accessible name "View of the
result" and two toggles with an icon and a label:

- "Details" (`view-list-symbolic`), tooltip "The answer, and a table with every repeat".
- "Grid" (`view-grid-symbolic`), tooltip "All values at a glance".

It is there for a quick test that is over and has a value, also when what followed the test in the
application broke off. It is not there on the page of a running test, where an older result that is
opened meanwhile has it, nor for block sizes and a sustained write. In a narrow window it is below
the title.

- The choice is the setting `quick-result-view`, `details` or `grid`. It applies to every finished
  quick test at once, on the page and in an open dialog, and after a restart. It has no row in
  Preferences, and "Reset to Defaults" leaves it alone, since it is no setting of a test.
- Tab reaches the switch first in the result, the arrow keys move between the toggles, and the
  toggle keeps the focus when the view changes. When a test ends, "Done" has the focus in both
  views, and the page is shown from its top, also where "Done" is below its edge. The grid holds no
  controls. The switch has no shortcut.

#### What the view changes

In the grid view the grid takes the place of the two figures with their caption, of the notes of the
answer and of the results table with its notes. The head, the body of a stopped or failed test and
the actions are the same. The rows of the table that were open are still open when Details is shown
again. Below the grid and its notes is a dimmed line: "Details has every repeat, and more about this
drive and the test."

#### Rows and tiles

The head has three cells: how often was measured, "Reading, MB/s" and "Writing, MB/s". The first is

- "One measurement each" for a test with one round;
- "Median of {n} repeats" when every value that is shown has all its repeats;
- "Median of the finished repeats" otherwise.

A row has the short label, large and monospace, always from left to right; below it the plain name,
word for word that of the table; and two tiles. The tooltip of the label is "Sequential · 1 MiB ·
queue depth 8 · 1 thread. Copying big files at full speed." All four rows are always there, so that
each number keeps its place. In a narrow window the label is above its two tiles.

A tile has the number of the table's cell, without a unit, on a quiet background. Below it, each on
its own line when it applies:

1. On Btrfs, for writing: "Normal files {v} MB/s", struck through when that value came from memory.
   Below it is the doubt of that value, "Not from the drive" or "Not verified", unless the value of
   the drive says the same one, and "{k} of {n} repeats" when it has fewer than that value.
2. The marks of the value, each with its glyph: "Not from the drive", "Limited by the processor",
   "Varied a lot, {min}–{max}", "Other programs used the drive".
3. "{k} of {n} repeats", when it has fewer than the test has rounds.

- **Not verified**, whatever the reason: a question mark before the number. The bar stays.
- **Not from the drive**: the number is struck through and dimmed. The tile has an outline and no
  bar, since the value has no place on the scale.
- **No value**: an outline, a dash and the reason of the table: "Reading only", "Not part of this
  test" or "Not measured".

#### The bar

Each tile fills from its start, behind the number, by rule 47: empty at 0.1 MB/s or less, full at
100,000 MB/s, and a sixth more for every ten times the speed.

| MB/s | 0.022 | 0.1 | 19 | 70 | 669 | 3,325 | 14,722 | 100,000 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Filled | 0 % | 0 % | 38 % | 47 % | 64 % | 75 % | 86 % | 100 % |

It is at least 3 px wide, so a very slow value still has the start of its bar, and looks different
from a missing one. On Btrfs it is always the bar of the drive's value. It is the colour of the text
at 15 %, and at 28 % in high contrast, with a straight end: never the accent colour, which can be
green or red and would look like progress. It fills from the right in a mirrored window, and it is
not animated.

In high contrast every tile has an outline at 60 % of the colour of the text instead of its
background, and the remarks and the heads of the columns have the full colour of the text. A missing
value is then told by its dash and its reason, and one that did not come from the drive by its line
through the number and its words, as everywhere.

#### The notes below the grid

Only what is needed to read the numbers, in this order, each when it applies. A sentence that
Details has is the same one here.

1. **Damaged record**: the note "Damaged:" of Details, word for word. Nothing is said to be confirmed
   beyond it.
2. **Trust**:
   - all values verified, or not verified: the lines of Details;
   - values from memory: "{n} values did not come from the drive." "They came mostly from memory, so
     they say nothing about its speed." When there are other values and all of them are verified, "The
     drive’s own counters confirm the other {n}." follows. When some are not, the line of Details for
     those follows instead. For one value: "1 value did not come from the drive." "It came mostly from
     memory, so it says nothing about the drive’s speed.", and "The drive’s own counters confirm the
     other value."
3. **Not saved**: the warning "This result was not saved:" of Details.
4. **How to read it**, always: "Measured once.", "The median of {n} repeats, not the best one." or
   "The median of the finished repeats, not the best one.", chosen as the head of the first column.
   Then "The bar has the same scale for every drive: each sixth of the tile is ten times the speed,
   so a little longer can be a lot faster."
5. **Limit**: the note "Limit:", whenever Details has it, whatever the repeats and the end. A last
   job that was cut short can count as a whole repeat.
6. **Reached indirectly**: "This folder is reached indirectly, which makes small pieces much slower
   than the drive is."
7. **Remarks**, one line for each kind, whatever the number of its values:
   - "Where the processor was the limit, the drive can probably do more."
   - "Where the repeats varied a lot, only very large differences can be seen."
   - "Values measured while other programs used the drive are probably too low."
8. **Btrfs**, when a value of normal files was measured: "The large number and the bar are what the
   drive can do. Below them is what normal files get on Btrfs."
9. **Baseline**, only when a value is faster or slower: "Compared with the baseline:" and the
   summary of Details, for example "slower in 2, no meaningful difference in 6 of 8 values."

- **What is counted** is every value that was measured, those of normal files on Btrfs too, as
  Details counts: 12 for a whole test on Btrfs.
- A remark that only a value of normal files has gets its line here, as it does in the notes of the
  table. The remarks of a value from memory are in its tile only.
- Everything else is left to Details: the names of the values that a remark is about, the size of
  the test file, the hints about the drive, "Fewer repeats:", "Reading only:", and the baseline where
  there is none, where nothing differs or where it cannot be compared.

#### For a screen reader

The grid is a table named "Results in MB/s", with a header in each row. A row is "Large files, many
requests at once. SEQ1M Q8T1: sequential, 1 MiB, queue depth 8, 1 thread." A tile is the sentence of
the table's cell, unchanged. What is visible in a tile is hidden from it, so that nothing is read
twice, and the bar has no role and no value. The heads of the columns are cells of the first row: GTK
4.22 has no name on the accessibility bus for the head of a column, and would call it a filler.

### Reading only

With the preference "Reading Only" on (Main 267, 617, 934, 980; research README, "Interface"):

- the body of the "How fast" band ends with ", reading only." and the amount written uses the
  smaller rate (gap Q8);
- every round still writes its test file, so the phase "Writing test file" still appears;
- the writing column shows "—" with "Reading only"; the answer has one figure, "Reading";
- the table notes include "Reading only:";
- the opened row's button is "Copy Command", for the reading command alone;
- such a run is not comparable with one that measured writing ("One run measured reading only.",
  Main 740).

### Slow drives and the test file size

With the preference "Test File Size" on "Automatic" the size follows the drive (Main 618, 623;
research README, "Slow drives"; Notes 52):

- The first test file is started at 1 GB. While it is written, the size is set so that writing it
  takes about 15 s, rounded down to 64 MB, 256 MB or 1 GB, and every round uses that size.
- The prototype makes the switch 3 s into the first file: until then the sentence reads "Round 1 of
  {n}: writing a new 1 GB test file.", from then "… writing a new {size} test file." (Main 1013).
  The caption names the final size from the start (gap Q13).
- From the switch, the run header shows the slow-drive note and the table the note "Test file of
  {size}," (Main 978, 1026).
- The result names its file size in the caption of the run, in History ("{size} test file" in the
  main result when it is not 1 GB, Main 1500), on the result card and in the shared text, and is
  compared only with results of the same size ("Different test file sizes, {a} and {b}.").
- A fixed size from Preferences ("64 MB", "256 MB", "1 GB", "4 GB") is used on every drive without
  the note (Main 555-556).

### A stopped test

A quick test stopped by the user (Main 1033, 1084, 1316; research README, "Stopped tests"; Notes
55):

- keeps the values of finished repeats; the measurement in progress is dropped;
- title "Stopped in Round {k} of {n}", square badge, and the body text "The values of finished
  repeats are kept and say how many they have. They are never compared, and this run can’t be a
  baseline.";
- each value with fewer repeats is labelled "{n} of {N} repeats", in the table and on the figures;
  the values not reached show "—" with "Not measured";
- the note "Fewer repeats:"; no baseline notes, no "Mark as Baseline";
- "Done", "Run Again" and "Share…" remain; History tags it "Stopped". See gap Q5 and Q21.

### Failures

A failure ends the test at once; the measurement in progress is dropped, and the run is kept in
History with the tag "Failed" (Main 986-993, 1034-1038, 1314-1317, 1340). The answer card shows the
failure's title and a body text; when values had been measured, the body ends with " The values
measured before are below." and the table follows; otherwise there is no table, no figures, no
trust line and no "Share…" (Main 1036, 1055). The figures and notes of values measured before are
shown as for a stopped test, without the "Fewer repeats" note.

| Failure | Badge glyph | Title | Body |
| --- | --- | --- | --- |
| The drive was unplugged | exclamation | "The Drive Was Unplugged" | "{model} disappeared during the test, so it ended. Plug it in again to start a new test. Its temporary file is removed when it is back." |
| The place became full | exclamation | "The Drive Became Full" | "Something else filled {place} while the test was writing. Free at least 2 GB and run the test again. The temporary file was removed." |
| The place became read-only | exclamation | "The Drive Became Read-Only" | "The system switched {place} to read-only during the test, so it could not go on. The system can do this after an error on the drive; Podokes can’t tell why." |
| A read error | exclamation | "The Drive Reported a Read Error" | "The drive could not read back part of its test file. Drives report errors rarely, so take it seriously: if this drive holds files you need, copy them elsewhere. Podokes measures speed and can’t tell the cause." |
| A write error | exclamation | "The Drive Reported a Write Error" | "The drive could not write part of its test file. Drives report errors rarely, so take it seriously: if this drive holds files you need, copy them elsewhere. Podokes measures speed and can’t tell the cause." |
| The test could not start | cross | "The Test Could Not Start" | "Podokes could not find fio, the program it measures with. fio comes with Podokes, so this installation is incomplete; reinstalling Podokes should fix it. A support report helps the developer find out why." |
| The drive's counters could not be read just before a sustained write began | exclamation | "The Test Could Not Go On" | "The drive’s own counters can’t be read any more, and the speed over time comes from them. Nothing was measured. The temporary file was removed." |

- The badge has the error colour for every failure (css 112).
- "Run Again" is absent after "unplugged" and present after the others (Main 1037).
- "Save Support Report…" is offered only after "could not start" (Main 1037; Notes 56).
- "could not start" ends the run before anything was measured: no values, no table (Main 1340).
- A drive unplugged while its test runs ends the test with this failure, whatever the view (Main
  1365).
- The notification sent when a test ends with the window not in front is described with the window.

The review controls simulate the failures in their group "Failures": the switch "Starting Fails"
(subtitle "The testing program is missing") and the buttons "Unplug the Drive" (USB drives only),
"Drive Becomes Full", "Drive Becomes Read-Only", "Read Error" and "Write Error", enabled while a
test runs; the group's description is "Ends the running test with this failure." while one runs,
else "Start a test first; “Starting fails” applies to the next start." The states "Failure · Drive
unplugged", "Failure · Drive became full", "Failure · Read error", "Failure · Write error" and
"Failure · Could not start" show the answers. These are prototype tools (Main 387-394, 544,
1251-1255, 1772-1774).

### The test file left behind

After a crash or a power cut, the next start finds the test file an interrupted test left behind,
removes it and says so in an AdwToast with no action (Main 1243; brief section 6):

"Removed a {size} test file that an interrupted test left on {place}"

Example: "Removed a 1 GB test file that an interrupted test left on Home". When the drive is not
connected, the file is removed when the drive is back (the body of "The Drive Was Unplugged" says
so); the prototype shows no message for that case (gap Q16). The state "Start · A test file from
last time was removed" shows the toast; it is a prototype tool (Main 541).

### Prototype states for this area

The review control "State" ("Show") has, for this area: "Start · First start, nothing measured yet",
"Start · Ready, with earlier results", "Start · Ready, no earlier results for this drive", "Start ·
Earlier results only from another place of the drive", "Start · Warnings before the start", "Start
· A test file from last time was removed", "Quick · Writing the test file", "Quick · Running",
"Quick · Stopping", "Quick · Finished", "Quick · Finished, compared with the baseline", "Quick ·
Finished, no baseline yet", "Quick · Values not from the drive", "Quick · Stopped by the user", and
the five "Failure" states (Main 538-544, 1233-1258). The switch "Memory Answers Small Reads"
(subtitle "The next quick test: small reads come from memory, not from the drive") makes the two
small-piece reading values of the next quick test come from memory (Main 384, 595, 602). The review
controls are not part of Podokes.

## Block sizes and sustained write

The two longer tests: what their start dialogs say, how each looks while it runs, how each result
reads, the Graph component in every place it is drawn, and the values each drive of the brief gets.
Line references point into `art/prototype/Main.dc.html` (Main) and its sibling files RunView,
Graph, Compare and Notes. Values given per drive come from the prototype's own model of that drive;
they are examples of the rule stated with them.

### Where the two tests start

Both tests start from the group "More Tests" of the place page (described in its own part), one
AdwActionRow each, shown as navigation rows and insensitive while any test runs (Main 105-108):

- "Block Sizes", icon `view-list`, subtitle "At which block size the drive reaches its full speed.
  {estimate}, writes up to {amount}." The amount is the most that the schedule can write with the
  test file size of the drive: three files, and 128 MiB at each of the 13 sizes in each round, so
  8.5 GB with files of 1 GiB. The 6 GB of the prototype (Main 1484) left out what the measurements
  write.
- "Sustained Write", icon `document-save`, subtitle "Whether the drive slows down when a lot is
  written, and when. Writes for {minutes} min, up to {amount}." with the default limit of this place
  (Main 1485). Where the test cannot run the row is insensitive and its subtitle is the reason: the
  one for FAT; "A sustained write can’t be measured here: the speed over time comes from the drive’s
  own counters, and Podokes can’t read them for this place." (rule 39); or the space, where less
  than 0.1 GB may be written.

Activating a row opens the start dialog of that test; nothing starts without it. "Run Again" on a
finished block-size result starts a new block-size run at once, without the dialog; "Run Again" on
a sustained write opens the start dialog again, filled with that run's time and its amount, the
amount lowered to the free-space limit of today (Main 1343-1349, 1486). The estimate formats ("About
6 min", "Estimated 4–8 min from its connection") belong to the place page's part (Main 1451-1455).

### Start dialogs

One AdwDialog, content width 520, with an AdwToolbarView whose top bar is a plain AdwHeaderBar
carrying the dialog title (Main 162-181, 1734). It opens only when a place is selected and closes
with the header bar's close button, which drops the setup and starts nothing (Main 1668-1669,
1729). Its body, top to bottom (Main 164-179):

1. A paragraph (style .body) saying what the test answers.
2. Sustained write only: an AdwPreferencesGroup "Limit" with two AdwSpinRow.
3. A list of note rows (16 px glyph and a wrapping sentence, no bold lead), possibly empty.
4. A caption in the dimmed style: the estimate and what is written.
5. A centred pill button in the suggested style that starts the test, insensitive while a test
   runs (Main 1675, 1686).

**Warnings before the start** come first among the notes in both dialogs, each a note in the
warning style with the warning glyph, in this order, only while the condition holds (Main 1491-1497,
1670):

- "Other programs are using this drive heavily. The results would be lower than the drive can do;
  the affected values will be marked."
- "Other programs keep the processor busy. Fast drives may measure lower."
- "This laptop runs on battery in power-saver mode, which can slow the drive and the processor
  down." (laptops only)

None of them blocks the start.

#### Block Sizes

- Title "Block Sizes" (Main 1673).
- Text: "Measures reading and writing at 13 block sizes, from 4 KiB to 16 MiB, three times each, and
  shows from which size the speed stops growing. Useful for choosing settings in programs that let
  you pick a block size." (Main 1673)
- Notes: the warnings only (Main 1674).
- Caption: "{estimate} · writes up to {amount} to a temporary file, removed afterwards." with the
  amount of the row subtitle above (Main 1674).
- Button: "Start Block Sizes" (Main 1675).
- The dialog belongs to the place it was opened for: the filesystem, and the mount of it, that the
  page showed. When that is no longer there, or can no longer be tested, the dialog closes, nothing
  starts, and the page shows the place as it is now. The same is checked at the start.

In the application (M4, task 2):

- The three warnings are the four of the place page, with its sentences, and come and go with them
  while the dialog is open.
- The button has the focus when the dialog opens, and Enter presses it. A test that the runner
  refuses says why on the page of the place.

#### Sustained Write

- Title "Sustained Write" (Main 1683).
- Text: "Writes one long stream and shows the speed over time. Many drives write fast into a cache
  and slow down when it is full; the answer says when, and by how much." (Main 1683)

**Group "Limit"**, description "It writes for this long, unless it reaches the amount first or a
slowdown is certain. Preferences set the default." (Main 167-170; rule 40):

| Row | Subtitle | Range and step | Starts at |
| --- | --- | --- | --- |
| "Time" | "Minutes" | 1 to 240, step 1, whole minutes | the default time of Preferences, 2 |
| "Amount, at Most" | "GB" | 0.1 to the free-space limit; step 0.5 with one decimal when the amount in force is below 10 GB, else step 5 with no decimals | the default cap of this place |

(Main 168-169, 1262, 1486, 1683-1684.) A typed amount below 10 GB keeps one decimal, from 10 GB up
it is rounded down to a whole GB, so the maximum 103.5 GB on A's Home is 103 GB. The prototype
kept it as 104 GB, above the free-space limit (Main 1684; gap S4 and S5). Both limits are rounded
down to what their row can show.

What was typed stays when the dialog is refreshed. The range is the one at opening; when the space
shrinks below the amount asked for, note 2 below appears and the button names the lower amount. A
typed number counts also when the button is pressed before its row has lost the focus. The test
starts with exactly the amount that the button names; the runner reads the space once more and can
only lower it.

**The limit rule.** The test writes for the time, and stops earlier when the amount is reached
(Main 642). The default amount, the cap, is the share of the drive's capacity set in Preferences
(10 %), and never more than the **free-space limit**: 90 % of the place's free space, rounded down
to 0.1 GB, so that at least 10 % of the free space remains (Main 634-638). The cap is rounded down,
to 0.1 GB when the share of the capacity is below 10 GB, else to a whole GB (Main 637). The capacity
is the drive's size when known, else the place's total size (Main 634). The Preferences group
"Sustained Write" (its rows "Time", in minutes, and "Amount, at Most", in percent of the drive's
capacity) belongs to the Preferences part (Main 270-273).

**Notes**, after the warnings, in this order (Main 1678-1681):

1. Always, info glyph: "The amount is capped at {percent} % of the drive’s capacity and never leaves
   less than 10 % of the free space: {cap} here. You can raise it up to {free-space limit}."
   {percent} is the Preferences share, {cap} the default cap of this place, whatever the spin row
   now holds. The second sentence is left out when both amounts read the same.
2. When the amount asked for is above the free-space limit, info glyph: "{place} has {free} free, so
   the test writes at most {limit}, keeping 10 % of it free." ({free} as the place lists it, for
   example "9.8 GB"). See gap S5.
3. When the amount written could exceed 10.5 % of the drive's size and the drive's size is known
   (not for a network share), warning style and glyph, the wear note: "That is up to {percent} % of
   this drive’s size, written in one go. Writing wears flash memory slightly; the file is removed
   afterwards." with {percent} the share rounded to a whole number. There is no confirmation: the
   amount on the button and this note are all (Notes 71).

**Caption**: "{estimate} · writes up to {amount} to a temporary file, which is removed afterwards.
Your own files are not touched." (Main 1685). {estimate} is "Probably about {duration}, when the
amount is reached" when this drive has a finished sustained write in History and the amount would
be reached before the time, {duration} rounded to 10 s; otherwise "Up to {minutes} min" (Main 1682;
rule 29; gap S20). {amount} is the amount in
force, the smaller of the spin row and the free-space limit (Main 1677).

**Button**: "Write for {minutes} min, up to {amount}", for example "Write for 2 min, up to 1.6 GB"
on the stick (Main 1686). The same pair names the limit everywhere else: the run header's detail
line, the place line of the result card, and the figures and caption of the result (Main 998, 1125,
1069-1071).

In the application (M5, task 2):

- The dialog belongs to the place it was opened for, as that of block sizes, and closes when the
  test can no longer run there. "Run Again" does so too, and shows the page of the place, whose row
  says why.
- The amounts of the row, the notes and the button are the limit in whole or in tenths of a
  gigabyte, rounded down before it is shown, so the test never writes more than they say.
- The average for "Probably about" is that of the newest sustained write on the drive that finished,
  whose record is whole and whose value came from the drive.
- The time and the share of the capacity that the row starts with are the settings
  `sustained-minutes` and `sustained-share`, which the Preferences have too.

**Amounts** are written "{n} GB" with at most one decimal below 10 GB ("1.6 GB", "2 GB") and whole
from 10 GB up ("400 GB"), and "{n} TB" with at most one decimal from 1,000 GB ("1.2 TB", "4 TB")
(Main 579). Amounts measured
during a run use two significant digits below 1 GB ("180 MB", "980 MB"), one decimal up to 10 GB
("6.9 GB") and whole GB above (Main 578). Durations are "{s} s", "{m} min" or "{m} min {ss} s" with
the seconds on two digits (Main 573; gap S18). Every string with a count uses ngettext with named
placeholders.

### Block sizes while running

The run takes the place of the place page, as every test does; the run header card (AdwProgressBar,
"Stop", the "Stopping…" state, the live number and the sparkline) is the one of the quick test's
part, filled as follows (RunView 29-71; Main 1000-1026).

**Schedule.** Three rounds; each writes a new test file of the drive's automatic size, then measures
the 13 sizes 4, 8, 16, 32, 64, 128, 256, 512 KiB, 1, 2, 4, 8, 16 MiB, all of them reading and then
all of them writing (rule 27). The prototype read and wrote at each size in turn (Main 626-633; gap
S1).

**Header**:

- Title "Block Sizes" (Main 994, 1021).
- Detail line: "{place} · {model} · {n} rounds, {file size} test file", for example "Home · Samsung
  SSD 990 PRO 4TB · 3 rounds, 1 GB test file" (Main 998).
- State pill: "Writing test file" with the file glyph during a test file, else "Measuring" with the
  run glyph; "Stopping" with the stop glyph while stopping (Main 1001, 1013).
- Status line (role status): "Round {k} of {n}: writing a new {file size} test file." during a test
  file; "Round {k} of {n}: {size} blocks, {direction}." while measuring, {direction} "reading" or
  "writing" (for example "Round 2 of 3: 2 MiB blocks, writing."); "Stopping. The values measured so
  far are kept." while stopping (Main 1012-1014).
- Progress labels: left "{elapsed} of about {total}" (total rounded to 10 s), right "{time left}",
  prefixed "Estimate: " while the drive has no complete block-size run in History and the first
  test file is being written; empty while stopping (Main 1002, 1015). The time-left words belong
  to the quick test's part (Main 574).
- Live caption: "Writing the test file, now", "Now, {direction} {size}" (for example "Now, reading
  256 KiB"), or "Stopping" (Main 1016). The live number in MB/s, "—" while stopping.
- Sparkline with the caption "This measurement · highest {value} MB/s", starting over at each
  measurement; hidden while stopping (Main 1023-1024, 1310).

**Below the header**, during the whole run, the graph card and the values card of the result
(below), filled as the measurements finish: points, bands and table cells appear per size and
round (Main 1094-1104). In the table a value not yet measured shows "…"; the size being measured now
has the "now" style (rule 27), from the start of its step, and no size has it while a test file is
written, while stopping and at the end; a size measured once shows "1 of 3" in place of its range
(Main 1099-1101). The note under the table is not shown while running (Main 1103).

The graph and the table change when a measurement finishes, not with the live speed. The graph has
no readout while the test runs, so that the pointer cannot make the window draw at the rate of the
display; the table has the same values.

**Stopping** keeps the values of finished measurements; the one under way is dropped
(Main 1314-1316).

In the application (M4, task 3):

- Before any value the scale has room for the fastest write of the drive's last finished block
  sizes, else for what its connection carries, else for 7,000 MB/s.
- A value that will not come any more is "—" from the moment the test is asked to stop. The cards
  stay until the test has ended, and go only when it ended without a value.
- The marks of the quick test's table stand in the cells as glyphs, all five of them, and the notes
  of that table below the values say each in words and name the sizes. The tooltip and the label for
  a screen reader say them too. A value that is not from the drive has "Not from the drive" in place
  of its range.
- The caption of the graph is below its heading in a narrow window.
- The dialog before a test has the warnings of its own drive, also when a folder that was picked
  before has brought up another page behind it.

### Block-size result

A verdict card (RunView 73-113) followed by the graph card and the values card (RunView 115-132).

**Verdict card** (the parts shared by every test, the caption with place, model, date and
"Baseline", the buttons and the notes about the baseline, the drive's hints and encryption, belong
to the quick test's part):

- Title: "Block Sizes Finished" with the check glyph; in History with a note, the note in curly
  quotes, "“{note}”" (Main 1032). Stopped: "Stopped in Round {k} of {n}" with the stop glyph and the
  text "The values of finished repeats are kept and say how many they have. They are never
  compared, and this run can’t be a baseline." (Main 1033). Failed: the failure's title and text,
  followed by " The values measured before are below." when any value was measured (Main 1034-1037).
- **When there is an answer.** The sentence, the figures, the rings of the graph and the bold sizes
  come together, from one rule that `podokes run` shares: the test finished, all 13 sizes have three
  repeats in both directions, no value is known not to come from the drive, and the record is not
  damaged. A value from memory takes them away, since the full speed would rest on it; "Not
  verified" does not, and has its note.
- **Sentence** (22 px bold label, style .pk-sentence) (Main 689, 1058-1059; RunView 82):
  - same size for both: "Reading and writing reach full speed from {size} blocks."
  - else: "Reading reaches full speed from {reading size} blocks, writing from {writing size}."
  - **Full speed** is the smallest block size whose median reaches 90 % of the highest median of
    that direction (Main 689; research, "Block sizes, full speed").
- **Figures**, two side by side (one column when narrow), with the sentence (Main 1060-1061,
  1075): "Reading, at most" and "Writing, at most", each the highest median in "MB/s" (24 px
  tabular figures) with the line "Full speed from {size}".
- Caption under the figures: "“Full speed” is the smallest block size that reaches 90 % of the
  highest speed. Programs that use larger blocks don’t get faster on this drive." (Main 1063); it
  is part of the figures block and absent without figures (RunView 84-98).
- **Trust note**, when any value exists, that of the quick test ("Trust line"); the prototype had no
  case for a value from memory (Main 1064-1065):
  - "Verified." only when the counters confirm every value.
  - With values from memory: "{n} value(s) did not come from the drive." "They are struck through
    and never compared. The table says which." and, when the test finished, "No full speed is named,
    because it would rest on them."
  - With values that could not be verified: "Not verified." and the reason. The answer stays.
- **Baseline notes** (with M6): with a baseline of this place for block sizes, "Baseline:" "this
  place has one from {date}. Compare overlays the two curves." and the button "Compare With
  Baseline" (Main 1077-1080); without one, the note "No baseline for this place yet:" with "Mark as
  Baseline" (Main 1083; gap S3).

**Graph card** (GtkBox with style .card, accessible label "Speed by block size"): a row with the
heading "Speed by Block Size" and, at the far end, the caption "Median of 3 repeats; the band is
their range", then the Graph (RunView 116-118; Main 1097). Drawn as described under "Speed over
block size" below.

**Values card** (accessible label "Values at each block size"), heading "Values", then a GtkGrid
of three columns, 13 rows (RunView 120-130; Main 1098-1103):

| Column header | Cell |
| --- | --- |
| "Block size" | "4 KiB" … "512 KiB", "1 MiB" … "16 MiB" |
| "Reading, MB/s" | median, then in small dimmed text the range "{low}–{high}" |
| "Writing, MB/s" | the same for writing |

- A size with fewer than three repeats shows "{n} of 3" in place of the range; an unmeasured value
  is "—" once the test has ended (Main 1100).
- The reading and the writing cell of the full-speed size are bold (Main 1101), with the sentence
  only.
- Under the table, when there are bold sizes, one note with the info glyph: "In bold:" "where
  reading and writing reach full speed." (Main 1103).
- A cell also shows what rule 28 asks for, each with a glyph and words, not by colour alone: a value
  that did not come from the drive is struck through, one that could not be verified and one
  measured while other programs used the drive are marked.
- Nothing opens in this table, and it has no "Copy Command" and no single repeats: `podokes run`
  prints the medians, the ranges and the counts, and the journal of the record keeps every repeat.
  The opening rows that the history showed for block sizes since M3 go with it.
- Numbers are tabular; ranges are isolated left to right in a right-to-left layout
  (podokes.css 237-241, 312-313).

The table is the exact values of the graph and its text for a screen reader (Notes 64, 123).

In the application (M4, task 4):

- The page of the test and the dialog of the history have the same cards, made from the same values.
  The baseline and its notes, the note of the user and "Compare With Baseline" come with M6.
- The sentence stands between the title and the figures. "Verified." says how many values there are,
  as for the quick test.
- Where the values could not be verified, the line below each figure ends with "not verified", and
  the notification with "Not verified.", as for the quick test. The notification names the place
  alone, without its drive.
- On Btrfs the values card has the note "Btrfs: measured in a folder without copy-on-write, so the
  values are what the drive can do. Ordinary files are written in a way that costs speed on this
  filesystem." (rule 28)
- A bold value says "full speed reached" in its label for a screen reader, which names the block
  size and the direction too.
- The note of a damaged record reads "Damaged: part of what this test measured cannot be read any
  more, or does not agree with what it wrote at its end. So no full speed is named." Its last
  sentence is left out for a test that broke off, which names none anyway.
- In a result of the past that has no value from the drive left, the scale is that of the connection
  in the record, else of 7,000 MB/s.
- The table of the quick test no longer shows block sizes, so "Copy Command" and the single repeats
  of a block size are gone from the dialog of the history.

### Sustained write while running

**Header** (RunView 29-71; Main 1003-1007, 1021-1026):

- Title "Sustained Write".
- Detail line: "{place} · {model} · for {minutes} min, up to {amount}" (Main 998).
- State pill: "Preparing" while the file is reserved, which writes nothing; "Measuring" with the run
  glyph; "Stopping" with the stop glyph. There is no test-file phase.
- Status line: "Writing one long stream. The drive has written {amount} so far." followed, once the
  drop is confirmed, by " The speed fell after about {amount at the drop}."; "Stopping. What was
  written so far is kept." while stopping (Main 1005). The test ends at a drop, so that sentence
  stands there only while the last requests end.
- Progress labels: left "{elapsed}", right "Stops after {minutes} min, or at {amount}" (empty while
  stopping) (Main 1006). The limits are those the runner tells, which may have lowered the amount.
- Progress: the share of the time. Only the drive's count is known while the test runs, and with
  another program's writes in it the amount could seem reached too early (rule 42). So the test may
  end before the bar is full. The prototype took the larger of the two shares (Main 1007).
- Live caption "Now, writing", or "Stopping" (rule 31), and the live number in MB/s, "—" while
  stopping (Main 1007, 1023).
- No sparkline: the graph below shows the same (Main 1023; Notes 137).
- At the end of the live row, in caption style, only when the free space lowered the amount: "At
  most {amount}, to keep 10 % of the free space" (Main 1025; RunView 63; gap S5).

**The drop rule.** The level is the median speed over 10 s. A drop is a level below 70 % of the best
level so far that stays below for 20 s more; it is dated half a window (5 s) before the first low
level. So the header can name a drop only about 20 s after it began; shorter dips and declines of
less than 30 % appear only in the graph (Main 647-657; Notes 73; research, "Sustained write"). The
test then ends (rule 40). While the counters cannot be read, and after that, no drop is looked for,
and the test goes on to its limit (rule 41).

**Below the header**: the graph card "Speed Over Time" with the caption "The dashed box is what is
left up to the limit", drawn as under "Speed over time" below, and the notes about uneven drives and
the free space (Main 1105-1112). The graph changes once a second and has no readout while the test
runs, as that of block sizes. The list "Speed Every 10 Seconds" is not shown while running (Main
1112).

**Stopping** keeps everything written up to the stop (Main 1316).

In the application (M5, task 3):

- The times are written as durations, so that the limits of a second attempt fit too: "for 2 min, up
  to 103 GB", "Stops after 2 min, or at 103 GB". An amount that the runner has lowered has one
  decimal below 100 GB, and is never rounded down, as a limit.
- Before the first second, and as long as a gap hides what was written, the status line is "Writing
  one long stream." alone.
- A curve is uneven by the rule of `bench`: in the middle one of all stretches of 10 s, the speed
  swings by more than 20 % of its level (provisional). The live note waits for 30 s, since a fall of
  the speed in the first seconds would pass for a swing, and has one text for every drive: "An
  uneven curve: the speed swings a lot from one second to the next."
- The live note on the free space is "Limited by the free space: {place} has {free} free, so the
  test writes at most {amount}, keeping 10 % of it free.", where {free} follows from the amount.
- In the demo, "Sustained · Running" is at 55 % of the time that the write of each drive takes, on
  the stick too, and "Home" shows it with its own limit of 103 GB.

### Sustained-write result

**Verdict card** (Main 1029-1038, 1066-1075):

- Title: "Sustained Write Finished" with the check glyph, or in History with a note "“{note}”";
  stopped "Sustained Write Stopped" with the stop glyph and no text (Main 1032-1033). Failed: the
  failure's title and text, without the sentence about values below (Main 1036).
- **What a test found** comes from one rule that `podokes run`, the history and the notification
  share: nothing for a damaged record, for a value known not to come from the drive, and with a gap
  before the request to stop (rule 41); otherwise the course, and what ended the write.
- **Sentence**, by how the run ended (Main 681-686):

| Ending | Sentence |
| --- | --- |
| A drop was confirmed | "After about {amount at the drop} the speed fell from {level before} to {level after} MB/s." |
| No drop, the time ran out first | "No slowdown within {n} minute(s) ({amount written})." for example "No slowdown within 2 minutes (55 GB)." |
| No drop, the amount ran out first | "No slowdown within {amount limit} ({duration})." for example "No slowdown within 51 GB (1 min 34 s)." |
| No drop, and both ran out together, `--limit` ended it, or it is not known which limit did | "No slowdown within {duration} ({amount written})." |
| Too short for a level | "The test was too short to see a slowdown." |
| Stopped by the user | "Stopped after {duration} and {amount written}. " followed by the drop sentence when a drop was confirmed, by the one above when it was too short for a level, else by "No slowdown until then." |
| Failed | the drop sentence when a drop was confirmed, else nothing (gap S7) |
| Nothing found, by the rule above | none; the note says why |

  {duration} is the time by the report of fio, or by the clock of the runner without one.
  {level before} is the best 10-second level before the drop; {level after} the mean from the drop
  to the end of the course, as `bench` computes both. The prototype took a median from 10 s after
  the drop (Main 677-679), which leaves little of a test that ends about 20 s after it. Without a
  report of fio the sentences have no amount written: "No slowdown within 2 minutes.", "Stopped
  after 48 s. No slowdown until then." The sentence never says that a drive does not slow down
  (research, "Sustained write").

- **Figures**, three side by side (one column when narrow), 24 px (Main 1068-1070, 1075;
  podokes.css 244-246):
  - "Average", "{speed}" "MB/s", line "{before} before the drop, {after} after" when a drop was
    confirmed, else "Over the whole run".
  - "Written", "{number}" "{unit}" (for example "51" "GB"), line "Limit {amount}".
  - "Time", "{duration}" without a unit, line "Limit {minutes} min".
  - Without a report of fio "Average" and "Written" are "—", and "Time" is the one that the runner
    took (rule 42).
- Caption under the figures, complete runs only (Main 1071; rule 40): "The limit was {n} minute(s),
  up to {amount}; the slowdown was certain first.", "…; the amount came first." or "…; the time came
  first."; and "The limit was {n} minute(s), up to {amount}." where both were reached together,
  where `--limit` ended the run, which has its own note, and where it is not known. Stopped and
  failed runs have no caption.
- **Trust note**: "Verified." "The drive’s own counters confirm that the data went to the drive."
  (Main 1072-1073), or that the value did not come from the drive, or could not be verified, as in
  the quick test. A test that failed has none of its own.
- Baseline notes as for block sizes (Main 1077-1083).

**Graph card** (accessible label "Speed over time"): heading "Speed Over Time" and the caption
"Shaded after the drop" when a drop was confirmed, else "The speed as measured, with its swings";
then the Graph (RunView 135-137; Main 1111).

**"Speed Every 10 Seconds"**: an AdwExpanderRow in a boxed list, closed at first, with the title
"Speed Every 10 Seconds" and the subtitle "{n} value(s), the median of each 10 seconds"; one
AdwPropertyRow (numeric) per 10 seconds, title "{duration} · the drive wrote {amount}" (on B, "1 min
10 s · the drive wrote 31 GB"; rule 42), value "{speed} MB/s", the median of those 10 s (RunView
138-144; Main 1110-1112). The last row is the remainder, with its own time. A row that a gap touches
has "—" for its speed, and from a gap whose bytes are not known on, the titles have no amount. Shown
when a run has ended, however it ended, with at least one second. It is the text form of the graph
(Notes 75, 123).

**Notes under the graph**, live and finished (RunView 145-149; Main 1107-1108):

- On a drive whose speed swings (the stick and the hard disk), wave glyph, "An uneven curve:" and
  "the speed swings a lot from one second to the next."; when a drop was confirmed also "The
  sentence gives the level around which it moves." The prototype had a text for each of the two
  drives, and not how the application decides that a curve is uneven (rule 31).
- When the free space lowered the amount, info glyph, "Limited by the free space:" and "{place} had
  {free} free, so the test wrote at most {amount}, keeping 10 % of it free." (gap S5). The amount of
  the job is compared with the one asked for, both in whole blocks.

These too, when the test has ended:

- A drop too late to confirm: "The speed fell in the last seconds, too briefly to tell." (rule 30)
- A gap before the request to stop: "The drive’s counters could not be read for {n} second(s), so
  whether the speed fell is not known." (rule 41)
- A result of an older version: "This result is from an older version, which did not record whether
  the drive’s counters could be read all the time." (rule 43)
- Without a report of fio: "The drive counted {amount} in this time, from every program." and
  "Writes of other programs would be in the curve." With a gap whose bytes are not known the first
  is left out. (rule 42)
- On Btrfs: that the test ran in the folder without copy-on-write (rule 28).
- That other programs used the drive, or that the processor was the limit, as for the other tests.

A test that has a value but no whole second has no graph card. Its notes stand with the answer,
after the trust note: when the counters could not be read from the start on, they say why nothing
was found.

In the application (M5, task 4):

- The page of the test and the dialog of the history have the same cards, made from the same values.
  The note of the user, the baseline and its notes come with M6.
- Where the length of a gap is not recorded, as in a result of an older version, its note reads "The
  drive’s counters could not be read all the time, so whether the speed fell is not known."
- The clause of the caption that says what came first is left out where nothing was found by the
  rule above, since one of them is a slowdown.
- A value that did not come from the drive is struck through, with "Not from the drive" as its line,
  and its note says "It is struck through and never compared, and whether the speed fell is not
  known." The note of a value that could not be verified is that of the quick test, the line of
  "Average" then ends with "not verified", and the notification with "Not verified."
- A damaged record has its curve, without a drop and without the notes on gaps, on the report and on
  an uneven curve. Its note reads "Damaged: part of what this test measured cannot be read any more,
  or does not agree with what it wrote at its end. So whether the speed fell is not said." The last
  sentence is left out for a test that failed.
- `podokes run` prints the same sentence and the same notes on gaps, on the report and on a drop too
  late to confirm; of an uneven curve it says "The speed went up and down during the test."
- The rows of the list are made when it is opened, since there can be 1,440. After a gap the seconds
  can lie across two rows: each counts in the one it ends in. Less than a second at the end is no
  row of its own.
- In the demo the seconds of a drive swing, so its numbers differ a little from the examples below.

### The Graph component

One custom widget for every curve (Notes 142), `PodokesGraph`, which draws itself, the readout and
the legend with GtkSnapshot; the prototype had a GtkDrawingArea (Graph 26-65). It takes the width of
its card and is not scaled: 300 px high above its legend, and 260 px when it is less than 600 px
wide. Large text gets the room it needs around the plot (Main 796, 832, 860; podokes.css 194-195).

**Common parts** (Main 774-792; Graph 27-46):

- Frame: plot area 58 units from the left, 14 from the right, 16 from the top, 38 from the bottom;
  a bottom axis line (Main 774; Graph 43).
- Six horizontal grid lines from 0 to the top of the scale, labelled at the left with the value in
  the number format, a trailing ".0" dropped (Main 777). The top is the next "nice" value (1, 2,
  2.5, 5 or 10 times a power of ten) above the highest value times a margin (Main 589).
- Axis titles in caption size: the vertical one, "MB/s", above the plot at the left; the
  horizontal one at the bottom right (Main 778-779; Graph 34-35).
- Text in 11 px dimmed tabular figures; labels in the graph 12 px bold, or regular and dimmed
  (podokes.css 198-202).
- The drawing and its legend keep left to right in a right-to-left window (podokes.css 307-308).
- In high contrast the lines of the scale and the dimmed text are stronger.
- Accessible role image with a summary as label; the readout is hidden from assistive technology
  (Graph 27, 48).
- **Readout**: pointing at the plot draws a thin vertical line at the nearest point and a floating
  box (popover colours and shadow) at the top, right of that line, or left of it when the point is
  in the right 40 %; a bold title and rows "{name}" "{value}". It disappears when the pointer
  leaves; it has no keyboard form, since the same values are in the table or the list
  (Main 792, 1434-1437; Graph 44-52; podokes.css 226-230; Notes 123). It has no transition, and is
  switched off while a test runs.
- **Gaps**: a series can lack a value at a point. Its line and its band stop there, and a point
  between two gaps is a marker alone.
- **Legend** under the drawing, wrapping: per item a 30 × 12 sample of the line with its marker,
  and the label (Graph 53-64).

#### Speed over block size

(Main 831-857.)

- Summary: "Reading and writing speed for 13 block sizes from 4 KiB to 16 MiB. The values are in the
  table below."
- Horizontal axis "Block size": the 13 sizes evenly spaced (a logarithmic axis), labels "4 KiB" …
  "16 MiB" with a non-breaking space; in a narrow window every other or every third label, or fewer
  with large text, so that they do not touch.
- Scale: from 0 to the nice value above the highest single repeat × 1.08; before any value, above
  the drive's expected highest speed × 1.1.
- A value known not to come from the drive does not exist in the graph: a gap in its line and its
  band, no marker, "—" in the readout, and no part in the scale. With no value left, the scale is
  the one before any value. The table shows the value and why it does not count.
- Per direction: a marker at each median, from the first on; and once two neighbouring sizes have a
  value, a band between the lowest and highest repeat of each size (reading 18 %, writing 9 % of the
  accent colour) and the line through the medians. Reading: solid accent line, filled circles.
  Writing: dashed accent line (7, 4), hollow squares (podokes.css 205-219).
- **Ring**: an open circle of radius 8 in the foreground colour around the full-speed point of
  each direction, with the sentence (Main 846; podokes.css 220).
- Legend: "Reading", "Writing", "Full speed reached" (the ring alone, when there is one), "Range of
  3 repeats" (a band sample) (Main 849).
- Readout: title the size ("256 KiB"), rows "Reading" and "Writing", each "{median} MB/s" or "—"
  (Main 853).

#### Speed over time

(Main 795-829.)

- Summary: "Speed over time of the sustained write, {duration}. The drive wrote {amount}. " (without
  the amount when a gap hides it) followed, live,
  by "The speed fell after about {amount}." once a drop is confirmed, and, finished, by the
  sentence and " The speed every 10 seconds is listed below the graph." (Main 799).
- Horizontal axis "Time": live, from 0 to the time the run will end (gap S2); finished, to the end
  of the run.
  Ticks at 1, 2, 5, 10, 15, 30 s, 1, 2, 3, 5, 10, 15, 30 or 60 min, the smallest giving at most six
  steps, labelled as durations, and "{n}½ min" for steps of 30 s (Main 790-791, 797, 801). The
  prototype had no step for a test of a few seconds or of four hours.
- Scale: nice value above the highest speed so far × 1.12; before the first second, above the
  drive's expected highest speed × 1.1, as for block sizes. The prototype knew the first 10 s in
  advance (Main 797-798).
- The speed of each second as a thin accent line (1.25) over a faint accent fill, with its swings
  and pauses; thinned to at most 600 points (300 narrow) for drawing, by the lowest and the highest
  of each part, so that no dip or peak is lost, and with the ends of each piece between two gaps, of
  which many can make it a few more
  (Main 804-806). The prototype drew quarter seconds. From the seconds, the sentence, the figures
  and the list all come from the same numbers, and the graph changes once a second. The line and the
  fill are open at a gap (rule 41).
- **While running**: the rest of the time to the limit is a box with a dashed outline from now to
  the end; at its end a dashed vertical line, labelled "Limit" in dimmed text at the bottom
  (Main 803, 818-821; podokes.css 222, 225; gap S2).
- **After a confirmed drop** (Main 802, 807-817; podokes.css 221-224):
  - a faint shade from the drop to the end (or to now);
  - a dashed vertical line at the drop, labelled in bold "Fell after about {amount}" at the top,
    to its right, or to its left when the drop is in the right 40 %;
  - a dotted level line from the left edge to the drop at the level before, labelled "{speed}
    MB/s" in dimmed text above it at the left, or "Before: {speed} MB/s" right of the drop line
    when the drop is in the first 15 %;
  - a dotted level line from the drop to the end at the level after, labelled "{speed} MB/s" at
    its right end.
  - No two labels touch: one that would moves up or down. The line of the drop is broken where a
    label stands on it, in a graph too narrow for the label beside it.
- No legend.
- Readout: title the time ("1 min 10 s"), rows "Speed" "{speed} MB/s" (the mean of the last
  second) and "The drive wrote" "{amount}" (Main 822-826; rule 42). In a gap the title is its time,
  "12 s–17 s", and the speed is "—"; so is the amount from a gap whose bytes are not known on.

#### Overlaid runs in a comparison

The comparison of block sizes and of sustained writes (its dialog, header, run lines and values
list belong to the comparison part) draws one Graph of all runs, oldest first (Compare 66-67; Main
859-884, 1575):

- One line per run, each with its own colour, dash and marker shape, in this order: accent, solid,
  filled circle; orange, dashed (8, 4), filled square; purple, dotted, hollow triangle; green,
  dash-dot, filled diamond (Main 789; podokes.css 205-215). Gap S11 for more than four runs.
- Legend: per run "{date}" plus " · {note}" when it has one, plus " · {model}" when the runs are of
  different drives (Main 858, 882).
- No bands, rings, drop marks or readout (Main 859-884).
- **Block sizes**, reading or writing at a time (the comparison's AdwToggleGroup "Reading" /
  "Writing"): summary "Block-size curves of {n} runs, {direction}."; axis "Block size" as above;
  the medians with a marker at each size; scale above the highest median × 1.1 (Main 861-869).
- **Sustained writes**, against what the drive wrote so that a cache that fills up shows at the same
  place for every run: summary "Speed against what the drive wrote, for {n} sustained writes.";
  horizontal axis "The drive wrote, GB", or "MB" for small amounts, from 0 to the nice value above
  the largest amount, six labels with at most one decimal; each run's speed averaged per second,
  with its marker at its last point (the mean of its last 2 s); scale above the highest speed × 1.1
  (Main 870-879; gap S12).

The small curve on the result card is drawn by the card's own code, in the sharing part
(Main 886-905).

### Examples per drive

With the default limit (2 min, at most 10 % of the capacity, keeping 10 % of the free space), the
prototype gives these results; they show the rules above, not values to ship (Main 443-510,
478-494, 637-646, computed from the model). A write that drops ends when that is certain (rule 40),
which the prototype did not do, so the level after it is over a shorter time than here:

| Place | Capacity, free | Button | Ending | Sentence |
| --- | --- | --- | --- | --- |
| A, Home | 4 TB, 115 GB | "Write for 2 min, up to 103 GB" | amount, 32 s | "No slowdown within 103 GB (32 s)." |
| A, Steam | 4 TB, 456 GB | "Write for 2 min, up to 400 GB" | drop | "After about 101 GB the speed fell from 3,383 to 1,550 MB/s." |
| B, Dati_ext4 | 2 TB, 360 GB | "Write for 2 min, up to 200 GB" | time | "No slowdown within 2 minutes (55 GB)." |
| C, Backup | 1 TB, 612 GB | "Write for 2 min, up to 100 GB" | time | "No slowdown within 2 minutes (55 GB)." |
| D, KINGSTON | 16 GB, 9.8 GB | "Write for 2 min, up to 1.6 GB" | drop | "After about 180 MB the speed fell from 19.9 to 7.5 MB/s." |
| E, Passport | 1 TB, 480 GB | "Write for 2 min, up to 100 GB" | time | "No slowdown within 2 minutes (12 GB)." |
| F, tank | 8 TB, 3.1 TB | none | refused: no counters (rule 39) | none |
| F, media on nas | 12 TB, 4.2 TB | none | refused: no counters (rule 39) | none |
| H, Home | 512 GB, 211 GB | "Write for 2 min, up to 51 GB" | drop | "After about 20 GB the speed fell from 1,602 to 380 MB/s." |

- On A's Home the free-space limit (103 GB) ends the write before the drop at about 100 GB can be
  confirmed, so the result is "No slowdown within 103 GB", which is true; the examples with a drop
  use Steam (Main 1212; gap S6).
- The stick drops after about 9 s, which is certain, and ends the write, at about 34 s. So at 55 %
  of that time, 19 s into the run (the state "Sustained · Running"), the header still shows no drop
  ("Writing one long stream. The drive has written 250 MB so far.").
- Stopped at 40 % of the run, B reads "Stopped after 48 s and 21 GB. No slowdown until then." The
  stick's write takes only until its drop is certain, so at 40 % of it no drop is certain yet
  either.
- The uneven-curve note appears for D and E. The wear note appears in "A very large write", for
  example on B: 10 min, up to 300 GB, "That is up to 15 % of this drive’s size, written in one go.
  …" (Main 1214, 1263).
- History holds sustained writes of Steam, B and the stick, and two of the laptop, "Before the
  firmware update" (drop at about 20 GB) and "After the firmware update" (about 28 GB, from 1,604
  to 380 MB/s); compared, their values list has 2.5 GB steps (Main 700-701, 709-716, 1586-1594).

Block sizes, highest medians and full speed (Main 446-471, 689):

| Drive | Reading, at most | Writing, at most | Sentence |
| --- | --- | --- | --- |
| A | 3,320 | 3,520 | "Reading and writing reach full speed from 1 MiB blocks." |
| B | 550 | 505 | "Reading and writing reach full speed from 512 KiB blocks." |
| C | 472 | 465 | "Reading and writing reach full speed from 512 KiB blocks." |
| D | 19.5 | 13.5 | "Reading reaches full speed from 256 KiB blocks, writing from 512 KiB." |
| E | 108 | 110 | "Reading and writing reach full speed from 128 KiB blocks." |
| F, tank | 2,980 | 1,400 | "Reading and writing reach full speed from 1 MiB blocks." |
| F, nas | 112 | 108 | "Reading and writing reach full speed from 256 KiB blocks." |
| H | 2,290 | 1,650 | "Reading and writing reach full speed from 1 MiB blocks." |

History holds two block-size runs of A's Home, "New drive" (the baseline) and "After the firmware
update", which "Compare · Block sizes, overlaid" shows, and one of the laptop (Main 702, 707-708,
1277).

### Prototype states for this area (prototype only)

The review controls are not part of Podokes; they list the states to reproduce (Main 546-548,
1259-1267):

| State | What it sets |
| --- | --- |
| "Block sizes · Before the start" | the Block Sizes dialog |
| "Block sizes · Running" | a run at 58 % of its time (round 2) |
| "Block sizes · Finished" | a complete run |
| "Sustained · Before the start" | the Sustained Write dialog with the default limit |
| "Sustained · A very large write" | the dialog at 10 min and 15 % of the capacity, rounded to a whole GB and at most the free-space limit (B when that limit is below 15 % of the capacity) |
| "Sustained · Running" | a run at 55 % of its time (the prototype had the stick at 12 %); A's Home moves to Steam |
| "Sustained · Finished, a drop found" | a complete run on a drive with a drop (else the stick; A's Home moves to Steam) |
| "Sustained · Finished, no slowdown within the limit" | a complete run on a drive without a drop (else B) |
| "Sustained · Stopped" | a run stopped at 40 % |
| "Compare · Block sizes, overlaid" / "Compare · Sustained writes, overlaid" | A's two block-size runs / the laptop's two sustained writes |

The speed switch "1×", "10×", "60×" and the failure buttons (unplug, full, read-only, read error,
write error) also apply to these tests (Main 1356-1359, 1775).

## History, comparison, sharing and the dialogs

### Scope of this part

This part covers the History view, the result dialog, baselines, the comparison dialog, the share
dialog with the result card and the text for forums, the Preferences dialog, the support report, the
Keyboard Shortcuts dialog, the About dialog and the primary menu. The run view inside the result
dialog, the banner of a running test, the place page with its "Earlier Results" and the setup
dialogs belong to other parts and are named here only where this part opens them. Line references
such as (Main 1516-1538) point into `art/prototype/Main.dc.html`; (Compare 27-88),
(ResultCard 25-61), (RunView 104-111), (Graph 53-60), (Notes 80-87) and (css 173-174) point into
its sibling files and `podokes.css`.

### Shared formats used in this part

- **Date and time** (`fmtDate`, Main 576): "Today, HH:MM" for the current day, otherwise
  "D Mmm YYYY, HH:MM", for example "14 Mar 2026, 10:03". 24-hour clock with two-digit hours and
  minutes, no leading zero on the day, months "Jan" to "Dec" (Main 558). There is no "Yesterday".
- **Day** (`fmtDay`, Main 577): "D Mmm YYYY", for example "14 Mar 2026". Used in the result dialog's
  title, the group descriptions, the comparison, the result card, the text and file names.
- **Speeds** (`fmtV`, Main 566-571): whole MB/s with grouping from 100 up ("3,325"), one decimal
  from 1 to 100 ("69.3"), two significant digits below 1 ("0.62"); "—" when there is no value.
- **Amounts** (`fmtAmt`, Main 578): two significant digits below 995 MB ("180 MB"), one decimal
  below 9,950 MB ("1.6 GB"), then whole GB ("240 GB"). **Capacities** (`fmtGB`, Main 579): at
  most one decimal below 10 GB, whole GB below 1,000 GB, then TB with at most one decimal.
- **Durations** (`fmtDur`, Main 573): "M min SS s" with two-digit seconds, "M min" when the seconds
  are zero, "S s" below a minute.
- **Counts** (`plural`, Main 582) read "<n> <word>" with the singular for one: "1 result",
  "236 results", "1 Result Selected". Every string below with a number is built with `ngettext` and
  named placeholders, whatever form the prototype happened to show.
- **Kind of test** (`KIND`, Main 557) in sentence case: "Quick test", "Block sizes", "Sustained
  write"; lower-cased inside sentences ("quick test", "block sizes", "sustained write").
- **Run label** (`runLabel`, Main 858), used wherever one run of several is named: "{day}", then
  " · {note}" when the run has a note, then " · {drive model}" when the runs compared are on more
  than one drive. Example: "14 Mar 2026 · After the firmware update".
- **Note rows**: a 16 px glyph and a wrapping sentence with a bold lead (Notes 135); the glyphs are
  the twelve-pixel shapes of the application (Main 410-426).
- **Toasts** are AdwToasts, one at a time; in the prototype one with a button lasts 7 s, one
  without 4 s (Main 1409).

### Primary menu

A GtkMenuButton with the icon `open-menu` and the tooltip "Main Menu", marked as the primary menu
(F10). It sits at the end of the sidebar's AdwHeaderBar; when there is only one place and so no
sidebar (machine H), it moves to the end of the content's header bar, also in the History view
before "Select" (Main 1606-1610, 1633, 1643, 1725; Notes 39). It is not shown in History's selection
mode (Main 1639-1641). Its menu has four sections (Main 1607-1608):

1. "History" (Ctrl+H), which shows the History view; "Test Another Folder…" (Ctrl+O), which opens
   the system's folder chooser (described with the places).
2. "Save Support Report…", which opens the support report dialog.
3. "Preferences" (Ctrl+,), "Keyboard Shortcuts" (Ctrl+?), "About Podokes": each opens its dialog.
4. "Quit" (Ctrl+Q), which closes the window, during a test through the alert "Stop the Test?".

The prototype binds them to the actions `win.history`, `app.dir`, `app.report`, `app.prefs`,
`win.keys` and `app.about` (Main 1609-1610). It has no "Quit" item (gap H14); ours is `app.quit`.

### History view

The content page shown when the sidebar's first row "History" is chosen (its subtitle is "{n}
result" / "{n} results", Main 1613, 1383), with "History" in the primary menu, with Ctrl+H and
Ctrl+F (Main 1446), and from the place page's "All {n} Results of This Drive", which opens it
filtered to that drive with an empty search (Main 1378, 1489). Its AdwNavigationPage is titled
"History" (Main 1635). It lists every finished run of every place, including failed and stopped
runs; a run enters it when it ends (Main 1317, 1519). A running test's banner shows above it as on
every page but the running test's own (Main 1650; described with the run).

#### Header bar

- **Normal**, when there is at least one result: the back button (in a collapsed split view, to the
  sidebar; none with one place), and at the end the primary menu (one place only) and a GtkButton
  "Select" with the tooltip "Select results to compare or delete" (Main 1643).
- **Empty history**: the back button, or with one place the primary menu instead; no "Select"
  (Main 1633, 1643).
- **Selection mode**: see "Selecting, comparing and deleting" below.

#### Empty state

When no finished run exists, the page holds only an AdwStatusPage with the icon
`document-open-recent`, the title "No Results Yet" and the description "Every test is kept here with
everything it measured, so you can look it up later, add a note, compare it or share it." It is
compact in a narrow window (Main 128-130, 1534-1535). This is the case at the first start, after
"Clear History" and after the last result is deleted (Main 1234, 1268, 1406, 1420-1423).

#### Search, drive filter and count

At the top, in one row that wraps (the search entry grows from 240 px, css 249-250) (Main 133-136):

- An AdwSearchEntry (GtkSearchEntry) with the placeholder "Search notes, drives and dates" and the
  accessible label "Search results". It filters as one types. A run matches when the text, ignoring
  case, occurs anywhere in its note, its drive model, its place name, its kind ("Quick test") and
  its date as displayed ("Today, 10:03", "14 Mar 2026, 10:03"), joined by spaces (Main 1518-1520).
  One of today matches its date too ("14 Mar 2026"), as its dialog and what is shared give it.
- A GtkDropDown with the accessible label "Drive": "All Drives" (default), then the model of every
  drive that has runs, in the order of the places (Main 1517, 1536). Choosing a drive shows only its
  group.

Under them a dimmed caption counts the results (Main 137, 1537):

- When nothing is filtered out: "{n} result, newest first" / "{n} results, newest first", for
  example "15 results, newest first".
- Otherwise: "{shown} of {n} result" / "{shown} of {n} results", where {n} is the whole history,
  for example "3 of 15 results".

When the search and filter leave nothing (and the history is not empty), an AdwStatusPage, compact,
follows the caption: icon `edit-find`, title "No Matching Results", description "Try other words,
or all drives." (Main 138-140, 1537).

#### Groups by drive

One AdwPreferencesGroup per drive that has matching runs, in the order of the places, newest run
first within each (Main 141-148, 1521-1533):

- **Title**: the drive model, for example "Samsung SSD 990 PRO 4TB".
- **Description**: "{n} result" / "{n} results" (the matching runs of that drive), then either
  " · baselines: " followed by one entry per baseline of the drive, joined by ", ", each "{kind,
  lower case} of {day}" plus " in {place}" when the group's runs are in more than one place; or
  " · no baseline yet". Example: "4 results · baselines: quick test of 2 Nov 2025, block sizes of
  2 Nov 2025". The baselines are taken from the whole history, whatever the search hides
  (Main 1524-1525).
- **Rows**: the first five, or all of them while a search is typed or after "Show All"
  (Main 1524).
- **Show All**: when more rows exist, an AdwButtonRow "Show All {n} Results" ends the group; it
  shows every row of that group for as long as the view lives (Main 146, 1532).

#### A row

An AdwActionRow, activatable, with a navigation arrow outside selection mode (Main 144,
1504-1515, 1526-1531):

- **Title**: "{Kind} · {date and time}", for example "Quick test · 14 Mar 2026, 10:03".
- **Subtitle**: parts joined by " · ": the main result without its final full stop; "on {place}"
  when the group's runs are in more than one place; the note in curly quotes
  ("“After the firmware update”") when there is one. Example: "Reading 3,292 MB/s, writing 3,497
  MB/s · on Home · “After the firmware update”".
- **Main result** (Main 1498-1503):
  - Failed run: the failure's title without its leading "The ", for example "Drive Was Unplugged",
    "Drive Reported a Read Error" (Main 986-993).
  - Quick test: "Reading {v} MB/s" and ", writing {v} MB/s" for large files, many at once ("Writing
    {v} MB/s" when only writing has a value), then ", {size} test file" when the file was not 1 GB
    or was chosen smaller for a slow drive, for example "Reading 19.0 MB/s, writing 13.0 MB/s,
    256 MB test file"; "No values" when that workload has no value.
  - Block sizes: "Full speed from {size} reading, {size} writing" when there is an answer (see
    "Block-size result"); "Not finished" for a stopped test; and "Full speed not known" for one that
    finished without an answer, whose tag "Not from the drive" or "Damaged" says why. The note of a
    damaged test in its dialog then leaves out the result it had at its end.
  - Sustained write: its ending sentence, for example "No slowdown within 2 minutes (55 GB)"; and
    "Slowdown not known" where nothing was found by the rule of "Sustained-write result", so also
    for a damaged record. The note of a damaged one in its dialog leaves out the result it had at
    its end.
- **Tags** at the end, as small labels with style classes (Notes 149; css 173-174, 251-252), in this
  order when they apply: "Baseline" (accent tint), "Stopped" (neutral), "Failed" (error), "Indirect"
  (warning tint, a run through a folder reached indirectly), "Not from the drive" (error, a test of
  any kind with values that came from memory).
- **Activating** the row opens the result dialog; in selection mode it toggles the row's check
  button instead (Main 1530).

#### Selecting, comparing and deleting

"Select" turns on selection mode (Main 1638-1643; Notes 83-84):

- The header bar has no back button. Its title is "Select Results" while nothing is selected and
  "{n} Result Selected" / "{n} Results Selected" otherwise. At the start a GtkButton "Cancel", which
  leaves selection mode and clears the selection. At the end a GtkButton "Compare" (suggested) and a
  GtkButton with the icon `user-trash` and the tooltip "Delete the Selected Results". In a narrow
  window it has no window buttons, which would not fit beside these; "Cancel" and Escape bring them
  back.
- Every row has a GtkCheckButton as prefix, with the tooltip "Select", and loses its arrow
  (Main 1528-1529).
- "Compare" is sensitive only with two or more results selected that are all of one kind; its
  tooltip is "Compare the selected results" when sensitive and "Select two or more results of the
  same kind" otherwise. Results of different drives may be compared (Notes 102).
- While the selection mixes kinds, an AdwBanner under the header bar reads "Only results of the
  same kind of test can be compared" (no button) (Main 1642).
- "Compare" leaves selection mode and opens the comparison dialog with the selected runs; the
  reference is the selected baseline, if any (Main 1640). Without a baseline the prototype passes
  the first run selected (Main 1419), where the notes say the oldest (gap H1).
- The delete button is insensitive while nothing is selected. It deletes the selected results at
  once, without confirmation, leaves selection mode and shows the toast "Result deleted" for one,
  otherwise "{n} results deleted", with the button "Undo" (Main 1420-1424).
- "Undo" puts the history back as it was before the deletion (Main 1415, 1422; gap H2).

#### In the application (M6)

- The list makes only the rows in sight. "Show All" is an item of its group, and the focus and the
  scroll position stay when a result comes, goes or is undone; a list that is at its top stays
  there. A selection loses what was deleted elsewhere.
- Space and Enter select the row with the focus, and Escape leaves the selection. What is searched
  and filtered stays while the window is open; "All {n} Results of This Drive" starts anew.
- Two drives of one model have their size, or their place, in the filter too (rule 35).
- "Compare" is insensitive with more than four block-size tests or
  sustained writes, with the tooltip "Up to four results of this kind can be compared".
- The checks, "Compare" and the search work while a test runs; the delete button does not (rule 44).
- Above the groups there is a note when the notes and baselines cannot be read, "Notes and baselines
  cannot be read:", with the reason: the file is damaged, too large, not readable, or "of a newer
  version of Podokes". The results are shown without them, and what would change them is
  insensitive, but for "Clear History", which makes a new file.
- When a "Clear History" was cut off and cannot be finished, a note says "The history could not be
  cleared completely:" and why. Nothing else can be changed until it is finished; "Clear History"
  can be tried again.

#### Narrow window

The History view keeps one column at 360 px: the search entry and the drive filter wrap onto two
lines, the status pages are compact, and the rows wrap their subtitle (Main 128-139; css 249-250).
The header bar of selection mode keeps "Cancel", "Compare" and the delete button, and leaves out the
window buttons. Nothing else changes.

### Result dialog

An AdwDialog, content width 860, that opens a finished run: from a row of History, from a row of the
place page's "Earlier Results", and in the prototype state "History · A result opened" (Main
183-194, 1476, 1530, 1272; Notes 44). Its title is "{Kind}, {day}", for example "Quick test, 14 Mar
2026" (Main 1730). Closing it returns to where it was opened.

#### Header bar

An AdwHeaderBar with, at its end (Main 1655-1664):

- A GtkMenuButton with the icon `view-more` and the tooltip "Result Menu", its popover aligned to
  the end, with three sections:
  1. "Run Again": sensitive when the run's place is available now and no test runs.
  2. "Mark as Baseline", or "Remove Baseline" when the run is its place's baseline: sensitive for a
     baseline, or for a run that can be one (see "Baselines"); "Compare With Baseline": sensitive
     when the run finished completely and another run of its place and kind is the baseline.
  3. "Delete": always sensitive, not styled as destructive.
- A GtkButton with the icon `send-to` and the tooltip "Share", which opens the share dialog. It is
  shown for every run (gap H9).

#### Content

1. A boxed list with one AdwEntryRow titled "Note", holding the run's note. Every change is saved at
   once and appears in History and in the verdict's title (Main 187-189, 1433, 1731).
   The note can be emptied.
   In the application (M5, task 5): the focus is on the content as a whole when the dialog opens, so
   that it begins at its top. The first control in it can be the list below a graph.
2. The run view in its finished form, as described in "The run and its result", with these
   differences in this dialog (Main 1029-1033, 1077-1083; RunView 104-111):
   - The caption above the verdict starts with the kind: "{Kind} · {place} · {model} · {date and
     time}", plus " · Baseline" when the run is a baseline.
   - The verdict title of a complete run with a note is the note in curly quotes ("“New cable”")
     instead of "{test name} Finished".
   - There is no "Done" and no "Run Again" button; "Share…" shows unless the run failed without
     any value (a failed sustained write never shows it, part 3 gap H7); "Mark as Baseline" and
     "Compare With Baseline" show under the same conditions as in the Test view.

#### Actions

- **Run Again** closes the dialog, selects the run's place and shows its page (Main 1343-1349):
  a quick test starts at once, on the same single workload for a "Run Only" test, with the current
  Preferences (gap H3); a block-size test starts at once; a sustained write opens its setup dialog
  with the run's time and its amount, capped to what the free space allows now.
- **Mark as Baseline** and **Remove Baseline**: see "Baselines".
- **Compare With Baseline** closes the dialog and opens the comparison of the baseline and this run,
  the baseline as reference (Main 1080, 1663, 1419).
- **Delete** deletes the run at once, without confirmation, closes the dialog and shows the toast
  "Result deleted" with "Undo" (Main 1663, 1420-1424; research Interface: "Deleting offers Undo
  instead of asking first").
- **Share** and "Share…" open the share dialog on this run (Main 1418).

#### In the application (M3, task 8)

- A place whose drive is not known, or has no serial number that tells it from another of its model,
  has a group of its own, as on the page of a place: "tank · ZFS pool". The groups of drives and
  places that are there come in the order of the sidebar, then the others, the one with the newest
  result first.
- Drives of one model have their size in the title, and their places when the size is the same too
  (rule 35).
- The rows of Earlier Results and of History are the same, with an arrow, and open the result.
  Results that started at the same moment keep one order.
- A record that lost part of its measurements has the tag "Damaged". For a quick test its row says
  what the test wrote at its end; block sizes and a sustained write name no result there, nor in the
  note below, since theirs rests on the whole test (see "A row"). Its dialog shows the values that
  can still be read, below the note "Damaged: part of what this test measured cannot be read any
  more, and is missing here. At its end it had this result: …". The note names the values that did
  not come from the drive or were not verified, and "Verified." is then left out, since it would
  speak only of what is left. The sentence on the course of a sustained write is left out too: a
  part of it can say something else than the whole.
- The history is read again when it is opened, when the window becomes the active one and when a
  test ends, so that what `podokes run` wrote meanwhile is there. Not while a test runs in the
  window.
- A test that died with the application has the tag "Failed" and the title "Podokes Was Closed",
  with the values measured before.
- Records that cannot be read at all are counted in a last group "Results That Cannot Be Read":
  those of a newer version, with "Update Podokes to see them again.", and damaged ones, with
  "Podokes leaves their files as they are." They are not in the count of the results.
- For the note, the menu and "Share" see below. The title of the dialog is in header capitals,
  "Quick Test, 20 Nov 2026". It reads the record again, off the main thread; one that is gone since
  is told in a toast, "This result can no longer be read", and leaves the list.
- Block sizes and sustained writes open with the cards of their pages: their answer, their graph and
  their values, block sizes since M4 and sustained writes since M5.

#### In the application (M6)

- **The note** has one line of at most 500 characters, without control and direction characters. It
  is saved 500 ms after the last key. "Every change is saved at once" above means this.
- **A draft that is not saved is never dropped silently.** Whatever closes the dialog saves it
  first: Escape, the close button, "Run Again", "Compare With Baseline", "Delete", "Show" of a
  toast, and closing the window. A window with an open dialog closes only that, as libadwaita has
  it, and stays; the next click closes it. Ctrl+Q does nothing while a dialog is open (rule 6). The
  field says "Saving…" meanwhile, and the dialog closes when the note is written.
- When it could not be saved, the dialog stays with the text, and an AdwAlertDialog asks:

| Heading | Body | Responses, in order | Default | Close (Escape) |
| --- | --- | --- | --- | --- |
| "The Note Is Not Saved" | the reason, for example "A test is running, and nothing is written while it does." | "Keep Editing"; "Try Again"; "Discard" (destructive) | "Keep Editing" | "Keep Editing" |

  After "Keep Editing" nothing of what was asked for follows, such as "Run Again".

- **A result deleted elsewhere** closes its dialog with the toast "This result was deleted". With a
  draft the dialog stays and says "This result was deleted. Its note can still be copied."
- **"Run Again"** finds the place as after a drive was plugged in again: the same filesystem and the
  same folder of it. A record from before that folder was kept finds only the same path. It uses the
  settings of the run (rule 20), and opens the start dialog for a sustained write.
- While a test runs, the note, "Mark as Baseline" and "Delete" are insensitive (rule 44). While the
  notes and baselines cannot be read, the note and the marks are, with the tooltip "Not while the
  notes and baselines cannot be read"; "Delete" is not.
- What is told of a mark is a toast in the dialog, since the toasts of the window are behind it.

### Baselines

One baseline per place and kind of test, because two places on one drive can differ a lot (Main
770, 1425-1432; Notes 85-86; research Decisions, "Baselines").

- **Who can be one** (`canBase`, Main 771): a run that finished completely, with all repeats; not
  a stopped or failed run, and not a quick test of one workload ("Run Only").
- **Marking** a run, from the result menu or the verdict card's "Mark as Baseline", removes the mark
  from the place's earlier baseline of that kind without asking, and shows the toast "Marked as the
  {kind, lower case} baseline of {place}", for example "Marked as the quick test baseline of Home".
  "Remove Baseline" shows "Baseline removed" (Main 1431).
- **Where it shows**: the tag "Baseline" on History rows; the group description "baselines: …"; the
  verdict caption " · Baseline"; " (baseline)" after its label in the comparison's reference list;
  it is chosen as the reference when it is among the runs selected for a comparison (Main 1506,
  1525, 1029, 1551, 1640).
- **Use**: a later complete run of the same place and kind shows its difference to the baseline in
  a note of its verdict card and offers "Compare With Baseline" (described in "The run and its
  result"; Main 1077-1081). Without a baseline, a finished run that can be one offers "Mark as
  Baseline" (Main 1083).
- Baselines are kept whatever "Keep Results" says, and "Clear History" deletes them
  (Main 280, 1752).

#### In the application (M6)

- A baseline is a finished test with all its workloads whose record is not damaged and which has no
  value from memory. A sustained write also needs its finding: a slowdown, or that there was none.
- Its place is the filesystem, whether it is the application's own storage, and the folder where a
  folder was reached indirectly.
- The note on a later quick test is the summary of the comparison, or why there is none. On block
  sizes and sustained writes it is "The baseline of {day}: {its result}.", and nothing is called
  faster or slower.
- Without a baseline, the note for these two kinds is "mark a result as the baseline, and later
  tests of this kind here show its result beside theirs."
- A test whose values are partly from memory can be compared, which leaves those values out, but not
  marked. Without a baseline its answer says nothing of one.
- A test whose results could not be recorded cannot be a baseline: "This result was not saved:" "it
  is not in the history, and cannot be a baseline."

### Comparison dialog

An AdwDialog, content width 920, titled "Compare Quick Tests", "Compare Block Sizes" or "Compare
Sustained Writes" by the kind of the runs, and "Compare" when it has nothing to show (Main 224-230,
1544, 1573, 1584, 1595, 1733). It opens from History's "Compare", from the result menu's "Compare
With Baseline" and from the verdict card's "Compare With Baseline"; opening it closes the result
dialog (Main 1419). The runs are shown oldest first (Main 1545). Its content is the Compare
component (Compare 27-88).

#### Nothing to compare

When fewer than two of the runs still exist, the dialog shows an AdwStatusPage, compact, with the
icon `document-open-recent`, the title "Nothing to Compare" and the description "A comparison needs
two or more results of the same kind of test. One of these was deleted. Select results in History
and choose Compare." (Compare 27-29; Main 1544). The prototype reaches it only through its state
"Compare · Nothing to compare" (Main 1241; gap H12).

#### Controls

One row that wraps, its two ends apart (Compare 32-38):

- **Quick tests**: the dimmed label "Compared with" and a GtkDropDown with the accessible label
  "Reference run", listing every run by its run label, with " (baseline)" after a baseline
  (Main 1551). The label is cut with an ellipsis when it does not fit (css 320-323).
- **Curves**: instead, the dimmed sentence "{n} runs, overlaid. Curves are compared by eye: Podokes
  doesn’t call one faster." (Main 1576).
- **Reading or writing**: an AdwToggleGroup with the accessible label "Reading or writing" and the
  toggles "Reading" (default) and "Writing", for quick tests and block sizes; a sustained write has
  none (Main 1547).

#### Quick tests

First, one note row per run other than the reference (Compare 41-45; Main 1569-1572):

- Lead "{run label}:", then the summary with a lower-case first letter.
- Summary (`compareSummary`, Main 760-769), counting the eight values of both directions whatever
  the toggle shows (a direction neither run measured is left out): "No meaningful difference in any
  of the {n} values." when every value is the same; otherwise the non-zero parts in this order,
  joined by ", ": "faster in {a}", "slower in {b}", "no meaningful difference in {c}", "not
  comparable in {d}", then " of {n} values.", the first letter upper-cased. Examples: "Faster in 1,
  slower in 1, no meaningful difference in 6 of 8 values."; "No meaningful difference in any of the
  8 values." Each count needs `ngettext` on {n}.
- When the whole run is not comparable: "not comparable. {reason}", for example "{day} · With a
  1 GB test file: not comparable. Different test file sizes, 256 MB and 1 GB." (drive D).
- Glyph: a cross when the run is not comparable, a bar chart when anything is faster or slower,
  an equals sign otherwise.

Then a card with the comparison table, a GtkGrid in a GtkScrolledWindow that scrolls sideways
(Notes 144; Compare 46-62; Main 1553-1568; css 255-262). Its accessible role is a group named
"Comparison, one value per workload and run"; it holds no control:

- **Header row**: a dimmed "Workload", then one column per run: the run's day in bold, under it a
  dimmed line of its note (or its place name when it has none), " · {drive model}" when the runs are
  on several drives, and " · Not comparable: {reason}" when the run as a whole cannot be compared
  with the reference. The reference column carries the accent tag "Reference" and is shaded through
  the table.
- **Rows**: the four workloads, each with its name ("Large files, many at once") and, dimmed, its
  technical line ("Sequential · 1 MiB · queue depth 8") (Main 429-434).
- **Cells**: the median of the shown direction in bold with "MB/s", or "—" when not measured; a
  value not from the drive is struck through (css 295 for the card, `is-bad` here). Under it, for
  every run other than the reference, the verdict; and a dimmed line "{k} of {n} repeats" when the
  value has fewer repeats than its run, "Not from the drive" when it came from memory, or the reason
  when only this value cannot be compared.
- **Verdicts** (`VERD`, Main 754-759; css 262-267; Notes 145), a glyph and a word, never a colour
  alone:

| Verdict | Words | Shape | Style |
| --- | --- | --- | --- |
| faster | "Faster, +{p} %" | arrow up | accent colour, bold |
| slower | "Slower, −{p} %" | arrow down | warning colour, bold |
| same | "No meaningful difference" | equals sign | dimmed, regular |
| not comparable | "Not comparable" | cross | dimmed, italic |

{p} is the difference of the medians, (other / reference − 1) × 100, rounded to a whole number.
The verdict is "faster" or "slower" only when the difference is above 5 % and the ranges of the
two values' repeats do not overlap; otherwise "No meaningful difference" (Main 745-753; research
Decisions). Its tooltip is the reason for "Not comparable", "A difference of {p} %, within the
normal variation" for "No meaningful difference", and none for the others (Main 1562).

- **Reasons, for the whole run** (`runNC`, Main 735-744), checked in this order: "They are different
  kinds of test." (not reachable from History, which compares one kind); "Different test file
  sizes, {size} and {size}."; "Different numbers of repeats."; "One run measured reading only.";
  "One run went through a folder reached indirectly." Every cell of such a run reads "Not
  comparable" with the reason as tooltip, and its header names the reason.
- **Reasons, for one value** (Main 746-749): "One of the two was not measured."; "One value is not
  from the drive."; "One value has fewer than {n} repeats.", {n} being the reference's repeats.
- **Screen reader**: each cell reads as one sentence while its visible parts are hidden
  (Compare 54-57; Main 1557, 1563): the reference "Reference, {run label}, {workload}, {direction}:
  {v} MB/s." (or "not measured", and ", not from the drive" before the full stop); another run
  "{run label}, {workload}, {direction}: {v} MB/s. " followed by "Faster than the reference by {p}
  percent.", "Slower than the reference by {p} percent.", "No meaningful difference from the
  reference." or "Not comparable: {reason}". The workload is in lower case ("large files, many at
  once"), the direction "reading" or "writing".

Under the table a dimmed caption: "“Faster” and “Slower” mean a difference above 5 % where the
repeats of the two values do not overlap. Smaller differences are the normal variation of a drive.
A value is compared only with one measured the same way: same test file size, same number of
repeats, all of them finished, and from the drive." (Compare 63).

**Narrow window** (css 315-319; Main 1553): the table drops its workload column and its "Workload"
header; each workload becomes a full-width shaded row above its values, the run columns are at least
96 px wide (150 px in a wide window, the workload column 200 px), and verdicts may wrap. Focus moves
from the reference list to the toggle and then out of the table (Notes 124).

#### Block sizes and sustained writes: overlaid curves

A card with one graph (the graph widget of the application, Graph 26-62) overlaying every run
(Compare 66-86; Main 859-884; Notes 65, 77):

- Each run has its own line style and marker shape, so the runs differ without colour (css 205-215;
  Main 789): first run accent, solid, filled circles; second orange, dashed, filled squares; third
  purple, dotted, hollow triangles; fourth green, dash-dot, filled diamonds. There are styles for
  four runs only (gap H6).
- A legend under the graph names each run by its run label with its line and marker (Main
  881-882; Graph 53-60). The overlay has no readout under the pointer.
- **Block sizes**: the medians of the shown direction at the 13 sizes, a marker at each; the x axis
  "Block size" from "4 KiB" to "16 MiB" (every other label in a narrow window), the y axis "MB/s".
  Its accessible summary: "Block-size curves of {n} runs, {reading|writing}." (Main 861-869).
- **Sustained writes**: the speed against what the drive wrote, each point the mean of one second of
  samples, with the run's marker at its end; the x axis "The drive wrote, GB", or "MB", with six
  labels from 0, the y axis "MB/s". Accessible summary: "Speed against what the drive wrote, for {n}
  sustained writes." (Main 870-879).

Under the card, one line per run with a short line in its style and the text "{run label}." in bold
followed by its main result: for block sizes "Full speed from {size} reading, {size} writing." (both
directions, whatever the toggle); for sustained writes the ending sentence then " Average {v}
MB/s." (Main 1577; Compare 68-72).

Then the values as text, in a card that scrolls sideways (a table role named "Values of each run,
row by row", Compare 73-84):

- **Block sizes**: first column "Block size", then one column per run headed by its run label; 13
  rows, "4 KiB" to "16 MiB"; each cell "{v} MB/s", the median of the shown direction, or "—"
  (Main 1578-1582). Caption: "Each line is the median of 3 repeats at each block size,
  {reading|writing}. The table has the exact values." (Main 1583).
- **Sustained writes**: first column "The drive wrote", then one column per run. The step is the
  smallest of 10, 25, 50, 100, 250, 500 MB, 1, 2.5, 5, 10, 25, 50 GB that gives at most 30 rows for
  the run that wrote most; the rows read "{amount}" at each step ("2.5 GB", "5 GB", …; "{n} MB"
  below 1,000 MB). Each cell is the median speed of the samples written within that step, "{v}
  MB/s", or "—" when the run had ended before it (Main 1586-1593). Caption: "Drawn and listed
  against what the drive wrote, so that a cache that fills up shows at the same place for every run.
  Each value is the median speed over the last {step}; a dash means that run had already ended, or
  that its course is not known there." (Main 1594; gap H7).
  With the laptop's two runs (about 51 GB each) the step is 2.5 GB and there are 21 rows.
- Column widths: the first column at least 110 px (block sizes) or 90 px (sustained writes), run
  columns at least 130 px, or 150 px and 96 px narrow for sustained writes (Main 1581, 1593).

#### In the application (M6)

- **The reasons for the whole run** are, in this order: "They are different kinds of test."; "One
  result is damaged."; "One run was stopped.", "One run failed." or "One run ended at its limit.";
  "Different test file sizes, {size} and {size}."; "Different numbers of repeats."; "One run
  measured reading only."; "One run went through a folder reached indirectly.", or "The runs went
  through different folders reached indirectly."
- **Those for one value** are: "One of the two was not measured."; "One value is not from the
  drive."; "One value has fewer than {n} repeats."; "The two were not measured in the same way.",
  when the jobs or the engines of the repeats differ.
- A value that is not verified is compared, and its cell says "Not verified". Only the drive's
  values are compared, so there are eight on Btrfs too, and the caption adds "The values of normal
  files on Btrfs are not compared."
- Two runs of one day have their time in the label, and runs of two drives their models. Runs that
  would still have the same label have the names of their places too.
- The label of a run is the same in the list of references, in its note and in what a screen reader
  hears. A column has the day in bold, and the rest of the label below it.
- The chosen reference and direction stay while the history changes. When the reference is deleted,
  the baseline is the reference again, or else the oldest run.
- While the dialog is open it follows the history: a note or a baseline that is changed elsewhere
  changes the labels.
- The table is as high as its rows at the width that it has, and scrolls sideways only.
- The records are read again when the dialog opens. One that is gone since is left out, and with
  fewer than two there is "Nothing to Compare".
- **Overlaid sustained writes** have the axis "The drive wrote, GB", since the seconds come from the
  drive's counters (rule 42). A gap whose bytes are known is an open piece of the line. After one
  whose bytes are not known the line ends, "—" follows in the list, and a line below the graph says
  "{run label}: the counters could not be read for a while, so where its curve goes on is not
  known." The other runs are drawn whole. What came after the request to stop is left out.
- The caption of the list ends with "a dash means that run had already ended, or that its course is
  not known there." A value is the median of the seconds in which something of its step was written,
  so a second across two steps counts in both. A step with a gap in it has a dash.
- The axis of written amounts has at most six steps of 1, 2 or 5 times a power of ten, in GB, or in
  MB below that. The marker of a run is at the end of its line. The steps of the list go on after
  50 GB as they begin: 100 GB, 250 GB and so on.
- **Overlaid block sizes** leave out a value that is not from the drive, as one that was not
  measured. Its cell has "—" with "Not from the drive", and the caption then ends with "A dash means
  that the size was not measured, or that its value is not from the drive." A value with fewer
  repeats says so in its cell, and one that is not verified too.
- When the counters could not be read any more at the end of a run, the line below the graph says
  "{run label}: the counters could not be read at its end, so its curve ends before it." That holds
  too when the run was asked to stop in a gap, since what was written by then is not known.
- A label that is wider than the graph loses its end in the legend. The line on the run has all of
  it.
- **Runs that are drawn**: also one that was stopped, failed, ended at its limit or is damaged. The
  line on it says so, also when a drop was found. A run through a folder that is reached indirectly
  is not drawn over others, with the note "{run label}: not drawn. {reason}", since its speed is
  that of the way to the folder. The baseline, or else the oldest run, decides which way is that of
  the others.
- The line on a run begins with its label and a colon, as the notes of quick tests do. An average
  that is not verified says so, and one that is not from the drive is left out.
- The colours of the four runs follow the style and the contrast: each has a contrast of 3:1 or more
  to its card, and more in high contrast.

### Share dialog

An AdwDialog, content width 620, titled "Share Result", with an AdwHeaderBar (Main 196-222). It
opens from "Share…" on a verdict card, from the result dialog's "Share" button and with Shift+Ctrl+S
on an open result or a finished run (Main 1030, 1664, 1447). It always opens on "Image" with
"Include the Note" off; the image starts with the style of the window and keeps the last choice
(Main 1418, 1226; rule 34).

Content, top to bottom:

1. An AdwToggleGroup, homogeneous, centred, with the accessible label "Share as" and the toggles
   "Image", "Text", "Files" (Main 199, 1732).
2. The tab's content (below).
3. A note row with the icon `channel-secure`: "A shared result leaves out the drive’s serial number,
   the computer’s name, your user name and folder paths. The drive’s model is shared as the drive
   reports it. The note stays out, unless you include it." With "Include the Note" on, the last
   sentence is "The note is shared as you wrote it." (Main 216, with the model since M6). When the
   model was left out, another row says why, see "What a shared result leaves out".
4. A boxed list with an AdwSwitchRow "Include the Note", off, with the subtitle "“{note}”", or "This
   result has no note" and insensitive when there is none (Main 217-219, 1702). It adds the note to
   the card and the text at once.

#### Tab "Image"

- A row: the text "An image for a forum or a chat, always 800 × 450." and an AdwToggleGroup with the
  accessible label "Style of the image" and the toggles "Light", "Dark" (Main 201, 1695).
- The preview: the result card scaled to the dialog's width (572 px, 312 px in a narrow window),
  with a 1 px border and 12 px rounded corners (Main 202, 1693, 1696; css 273-274; Notes 147).
- End-aligned buttons "Save Image…" and "Copy Image" (suggested). The prototype only shows the
  toasts "Saved as {file}", for example "Saved as podokes-2026-03-14-quick-test.png", and "Image
  copied" (Main 203, 1693, 1697, there with another form of the date; gap H13, rule 34).

#### Tab "Text"

- The text "Text that keeps its columns when pasted into a forum’s code block." (Main 206).
- The text in a framed, read-only, monospace view that does not wrap and scrolls both ways beyond
  260 px of height, always left to right (GtkTextView; Main 207; css 275, 308; Notes 148).
- An end-aligned button "Copy Text" (suggested), which shows the toast "Text copied" (Main 208,
  1698).

#### Tab "Files"

A boxed list of two AdwActionRows, each with a "Save…" button as suffix (Main 210-215, 1699-1701):

- "JSON", subtitle "Everything this run measured, with its settings, for other programs". Toast:
  "Saved as {file}", suggested as "podokes-2026-03-14-{kind}.json".
- "CSV", subtitle by kind: "The table: every workload, reading and writing, with each repeat" (quick
  test); "The values at each block size, with each repeat" (block sizes); "The speed and the amount
  written, every second" (sustained write). Toast: "Saved as {file}", suggested as
  "podokes-2026-03-14-{kind}.csv".

{kind} in the file names is "quick-test", "block-sizes" or "sustained-write" (Main 1693). The
prototype shows neither a file chooser nor the content of the files (gap H13).

#### What a shared result leaves out

The drive's serial number, the computer's name, the user name and folder paths are never in the
card, the text or the files, with two exceptions, the model and the note, which are texts of others
(Main 216; research Decisions, "Sharing"; brief 10).

- **The model** is what the drive says of itself. It is given for NVMe, SATA, USB and SD or eMMC
  drives only, and only when it was compared with every private name that is known: those of the
  record (label, path, server or dataset, UUID, serial number) and those of the computer (its name,
  the user's login and home folder, the identifiers of its drives). Otherwise the drive is "Drive",
  and a row in the dialog says why: "The drive’s model is left out: a private name was found in
  it.", "The drive’s model is left out: Podokes could not read everything it has to be compared
  with." or, for a virtual drive and any other, "The drive’s model is left out: this is not a kind
  of drive whose model is known to be one." The second is also said of a USB drive that is not
  plugged in and is known by more than one serial number, such as one in an enclosure that has its
  own, or whose record is older than M6 and does not say so. Nothing else brings it back. A name
  that the computer had once, and that somebody gave to a drive, is not found: that is why the row
  on privacy says that the model is shared as the drive reports it.
- **The note** is the user's own text and goes out as it was written, only with "Include the Note".

Nor is the time zone in them, the release of the kernel, the ID of the run, or the free text of a
failure, whose kind is named. The card and the text name the drive by its model and the place by its
connection and filesystem, never by its name or mount point (Main 1123-1128, 1146-1149). The fio
command with the real folder path is not part of sharing (research Interface).

#### In the application (M6)

- "Share" of the result dialog is insensitive for a run without values and for a result that was
  deleted while its dialog is open (rule 34). A result whose record can no longer be read opens
  nothing and has the toast of History, "This result can no longer be read".
- A note that is still typed in the result dialog is saved before the share dialog opens over it,
  and a note that changes elsewhere changes in the open dialog too.
- The style of the image is the setting `image-style`: `window` until one is chosen, then `light`
  or `dark`.
- "Save Image…" and both "Save…" are insensitive while a test runs, with the tooltip "Not while a
  test runs", since the file can be on the drive that is measured. Copying works.
- A file that could not be written has the toast "{file} could not be saved". A new toast takes the
  place of the one before.
- The dialog is as high as the open part needs.

### Result card

One drawing, 800 × 450, in the light or dark style chosen in the share dialog whatever the window's
style, drawn by the same code on screen and into the PNG (ResultCard 25-61; Main 1127-1143; css
278-300; Notes 108, 146). Its graph keeps left to right in a mirrored layout (css 308). Its text is
translated (brief 15). Parts, top to bottom:

1. **Head**: the application icon (36 px), "Podokes" in heavy type and below it, dimmed at 13 px,
   "Measured with fio {version}", or "Measured with fio, version not recorded" where the result has
   no version (since round 5; fio's MORAL-LICENSE asks for it), and at the end the kind in bold,
   "{Kind}" or "{Kind}, stopped" ("Quick test", "Sustained write, stopped"), above the day, followed
   by " · “{note}”" when the note is included (Main 1128).
2. **Drive**: the model in large heavy type, and a dimmed line "{connection} · {filesystem}" plus ",
   encrypted" for an encrypted place, then " · {size} test file" for quick tests and block sizes or
   " · for {minutes} min, up to {amount}" for a sustained write, then " · reached indirectly" for a
   folder reached indirectly (`placeLine`, Main 1123-1126). Example: "NVMe, PCIe 3.0 · ext4,
   encrypted · 1 GB test file"; "USB 2.0, 480 Mb/s · exFAT · for 2 min, up to 1.6 GB".
3. **Body**, by kind:
   - **Quick test**: a grid with the headers "Median of {n} repeats, MB/s", "Reading", "Writing" and
     the four workloads, each with its short name ("Large files, many at once") and, in small
     monospace, its code ("SEQ1M Q8T1", "SEQ1M Q1T1", "RND4K Q32T1", "RND4K Q1T1"; rule 49). Each
     value in bold with tabular figures, or "—"; under it in small dimmed type "Not from the drive"
     (the value struck through and dimmed), "{k} of {n} repeats", or for writing on Btrfs "Normal
     files {v}". No ranges (Main 1130-1136; ResultCard 33-42; Main 430-433).
   - **Block sizes**: the sentence in large heavy type, "Full speed from {size} reading, {size}
     writing", or "Speed by block size" when not every size has a value; a small graph (728 × 170)
     with three grid lines labelled 0, half and the top, the sizes "4 KiB", "64 KiB", "1 MiB",
     "16 MiB", reading as a solid line and writing as a dashed one (drawn only when every size has a
     value), and at its top right the label "Reading — solid, writing — dashed"; a dimmed caption
     "Median of 3 repeats at 13 block sizes, 4 KiB to 16 MiB · reading up to {v} MB/s, writing up to
     {v} MB/s" (Main 888-894, 1139).
   - **Sustained write**: the ending sentence, for example "After about 180 MB the speed fell from
     19.9 to 7.5 MB/s."; a small graph of the speed over time with its area filled, about four time
     labels, and a dashed vertical line where the drop began; a dimmed caption "Speed over time ·
     average {v} MB/s · {amount} written in {duration}" (Main 895-903, 1140).
4. **Foot**, above a thin line: the trust glyph and line, and at the end "Podokes {version}"
   ("Podokes 0.1.0") (Main 1118-1122, 1129; ResultCard 56-60):
   - check mark: "Verified with the drive’s own counters";
   - cross: "Some values did not come from the drive; they are struck through" (a quick test with
     values from memory);
   - question mark: "Not verified: Podokes can’t see where this place’s data comes from" (a place
     with unknown drives).

A label of the graph's axis that would run over the right edge of the graph ends there instead of
being centred on its tick (since round 5).

A failed run that has values can be shared. Its card says ", failed" after the kind, and the title
of the failure (rule 34); the prototype's did not (gap H4).

In the application (M6):

- After the kind come ", stopped", ", ended at its limit" or ", failed", and ", damaged" where a
  part of the record cannot be read any more.
- The foot has four more lines. With the cross, for block sizes and a sustained write: "Some values
  did not come from the drive; they are left out". With the question mark: "Not verified: the
  drive’s counters could not always be read" and "Not verified: the test broke off before its value
  was checked". The average of a sustained write that is not from the drive is left out.
- A folder reached indirectly has no filesystem in its line, since the one that is seen is that of
  the service in between. A filesystem that Podokes does not know is "other filesystem".
- On Btrfs a value of ordinary files that came from memory is "Normal files: not from the drive",
  and one with fewer repeats has them behind it: "Normal files {v} (3 of 5)".
- Block sizes of a test that was stopped in the middle of a round are "Median of 2 to 3 repeats at
  13 block sizes", and after one round "Speeds of 1 repeat at 13 block sizes".

A long model or note is cut with an ellipsis. The versions of Podokes and fio are those that
measured, from the record; one that is not of a form that Podokes gives itself is "version not
recorded".

### Text for forums

Built by `shareText` (Main 1144-1173). Plain text, lines joined by a newline, no trailing newline;
columns are made with spaces for a monospace code block:

1. "Podokes {version} · {Kind}" plus " (stopped)" for a stopped run, " · {day}", then
   ' · "{note}"' with straight double quotes when the note is included.
2. "{model} · {connection} · {filesystem}[, encrypted] · {size} test file" (or " · for {minutes}
   min, up to {amount}", and " · reached indirectly" as on the card).
3. An empty line.
4. The body:
   - **Quick test**: "Median of {n} repeats, MB/s (range)"; a header line of 28 spaces, then
     "Reading" and "Writing", each right-aligned in 20 characters; then for each workload a line
     with its short name padded to 28 and two cells right-aligned in 20, "{median} ({min}–{max})",
     "—" when not measured, or "not from drive"; and under it "  {code}" padded to 28 and, on Btrfs,
     20 spaces and "normal files {v}" right-aligned in 20.
   - **Block sizes**: "Median of 3 repeats, MB/s"; "Block size" padded to 12, "Reading" and
     "Writing" right-aligned in 12; 13 rows of the size and the two medians (or "—"); then an empty
     line and "Full speed from {size} (reading) and {size} (writing)." when found.
   - **Sustained write**: the ending sentence; then "Average {v} MB/s · {amount} written in
     {duration}."
5. An empty line, the trust line followed by a full stop, as on the card, and as the last line how
   it was measured: "Measured with fio {version}." or "Measured with fio, version not recorded."
   (since round 5)

In the application (M6) the columns are as wide as their longest cell, with two spaces between
them, instead of the 28, 20 and 12 characters above, and no line ends with a space (rule 34). The
first line has the remarks of the card in brackets, "(stopped, damaged)", and after them the title
of a failure.
A value from memory is "not from drive" and one of ordinary files "normal files not from drive"; the
trust line is then "Some values did not come from the drive; their place says so." The amounts of a
sustained write are joined by a dot, and a table with fewer repeats than the test has rounds says so
below, as the page does.

#### Example

A quick test on drive A with its note included, in the widths of the prototype (which pads each code
line with spaces to 28 characters, left out here):

```text
Podokes 0.1.0 · Quick test · 14 Mar 2026 · "After the firmware update"
Samsung SSD 990 PRO 4TB · NVMe, PCIe 3.0 · ext4, encrypted · 1 GB test file

Median of 5 repeats, MB/s (range)
                                         Reading             Writing
Large files, many at once    3,292 (3,252–3,331) 3,497 (3,469–3,532)
  SEQ1M Q8T1
Large files, one at a time   2,075 (2,044–2,094) 2,321 (2,301–2,346)
  SEQ1M Q1T1
Small pieces, many at once         662 (649–676)       300 (293–309)
  RND4K Q32T1
Small pieces, one at a time     69.3 (67.2–70.5)       156 (154–160)
  RND4K Q1T1

Verified with the drive’s own counters.
Measured with fio 3.43.
```

A sustained write on drive B ends with:

```text
No slowdown within 2 minutes (55 GB).
Average 455 MB/s · 55 GB written in 2 min.

Verified with the drive’s own counters.
Measured with fio 3.43.
```

### Preferences dialog

An AdwPreferencesDialog with two pages, opened from the primary menu, with Ctrl+, and from the place
page's "Quick Test Settings…" (Main 262-284, 1442, 1473, 1608). Every change applies at once to the
next test and to the estimates on the place page (Main 1742-1752).

In the application the sizes are in binary units (rule 3), and "Written by a quick test" says "Up to
{amount} on a fast drive, shown before every start", computed from the schedule.

#### Page "Tests" (icon `preferences-system`)

**Group "Quick Test"**, description "The defaults suit nearly everybody." (Main 264-269):

- AdwComboRow "Test File Size": "Automatic" (default), "64 MB", "256 MB", "1 GB", "4 GB"
  (Main 555). Subtitle: with "Automatic", "About 15 seconds of writing on each drive, from 64 MB to
  1 GB"; otherwise "The same size on every drive; results are compared only with the same size"
  (Main 1743).
- AdwSpinRow "Repeats", subtitle "Each value is the median of its repeats. Results are compared only
  with the same number", 1 to 9, step 1, default 5 (Main 266, 1182).
- AdwSwitchRow "Reading Only", subtitle "Every round still writes a test file to read back", off.
- AdwPropertyRow "Written by a quick test" with the value "About {n} GB on a fast drive, shown
  before every start", {n} = repeats / 5 × (5 when reading only, else 12) × the file size in GB (1
  for "Automatic"), rounded, at least 1 (Main 268, 1717, 1750).

**Group "Sustained Write"**, description "The default limit: it writes for this long, unless the
amount is reached first or a slowdown is certain. At least 10 % of the free space always remains.
Both can be changed before each start." (Main 270-273; rule 40):

- AdwSpinRow "Time", subtitle "Minutes", 1 to 240, step 1, default 2.
- AdwSpinRow "Amount, at Most", subtitle "Percent of the drive’s capacity", 1 to 90, step 5,
  default 10.

**A group without title** with an AdwButtonRow "Reset to Defaults": sets "Automatic", 5 repeats,
"Reading Only" off, 2 minutes and 10 %, keeps "Keep Results", and shows the toast "Test settings
reset" (Main 274-276, 1749).

#### Page "History" (icon `document-open-recent`)

**Group "History"**, description "{n} result kept." / "{n} results kept." (Main 278-282, 1751):

- AdwComboRow "Keep Results", subtitle "Baselines are kept until you remove them": "Forever"
  (default), "For a year", "For 3 months" (Main 280, 1750). In the prototype it deletes nothing
  (gap H17).
- AdwButtonRow "Clear History…", destructive. It closes Preferences and opens an AdwAlertDialog with
  the heading "Clear the History?", the body "Every earlier result is deleted, with its notes and
  baselines. This can’t be undone." and the responses "Cancel" (default and close response) and
  "Clear History" (destructive). On "Clear History" every result is deleted and the toast "History
  cleared" appears, without "Undo" (Main 160, 281, 1403-1407, 1752; Notes 84).

In the application (M6):

- "Keep Results" deletes at each start what is older than 365 or 91 days, never a baseline, a run
  that goes on or a record that cannot be read, whose files stay as they are. It deletes nothing
  while it is not certain which results are baselines, because the file that has them is missing, or
  was made anew beside older results. Its subtitle then is "Nothing is deleted: Podokes does not
  know every baseline. Choose the period again to start." and choosing one settles it.
- The body of the alert is "Every earlier result is deleted, with its notes and baselines, and what
  Undo could still bring back. This can’t be undone." When the notes and baselines could not be read
  it adds "The file with them is replaced."
- The row shows "Forever" as long as it is not certain, whatever was chosen before.
- A period that is chosen deletes nothing at once: that happens at the next start.
- When the file with the baselines cannot be read, no period can be chosen, with the reason as the
  tooltip. "Clear History…" stays, since it makes a new file.
- Both rows are insensitive while a test runs (rule 44).

### Support report

An AdwDialog, content width 540, titled "Save Support Report", opened from the primary menu and from
"Save Support Report…" on the verdict of a test that could not start (Main 243-260, 1607, 1037;
Notes 117). Content:

1. "When Podokes misbehaves, this file gives its developer the facts that are hard to collect by
   hand. Save it and attach it to a bug report; Podokes sends nothing by itself."
2. AdwPreferencesGroup "Contents" with four AdwActionRows and an AdwExpanderRow (Main 247-255,
   1738-1741):
   - icon `computer`, "System": "Distribution, kernel, Podokes and fio versions, and how Podokes is
     installed".
   - icon `drive-harddisk`, "Drives": "{p} place on {d} drive" with each count in its own plural
     ("11 places on 10 drives"), then ": model, connection, filesystem and free space". The places
     counted include those that cannot be tested.
   - icon `dialog-information`, "Last Test": "{Kind} of {day}" plus ", failed: {failure title in
     lower case}" for a failed run ("…, failed: the drive was unplugged"), then ": settings, values
     and how it ended"; "No test yet" without a result. The prototype promised fio's output, which
     Podokes does not keep.
   - icon `document-open-recent`, "Last Five Results": "{k} most recent: kind, date, drive, settings
     and values, without notes" ({k} up to 5); "No results yet" without a result.
   - "Show the Report", expanding to the report's summary in monospace.
3. A note row with the icon `channel-secure`: "Left out: serial numbers, the computer’s name, your
   user name, folder paths and your notes." (Main 256).
4. An end-aligned button "Save…" (suggested), which closes the dialog and shows the toast "Saved as
   {file}" (Main 257, 1737). The report is an archive, "podokes-report-2026-03-14.tar.gz": [the
   architecture](../architecture.md#the-support-report) says what is in it. When a private value is
   found in one of its files it is not saved: "The report is not saved: it still had something
   private in it." A test that could not start is no record, so only the report of that session has
   it.

The text in the prototype (Main 1741): a first line "Podokes 0.1.0 (Flatpak, io.github.leinardi.
Podokes) · fio 3.38 · GNOME 51 · Linux 6.18 · Fedora 44"; one line per place, "{place name with
every character after the first replaced by *} · {model} · {connection} · {filesystem}", for example
"H*** · Samsung SSD 990 PRO 4TB · NVMe, PCIe 3.0 · ext4"; and one line per recent result, "{Kind} ·
{day} · {model} · {main result}". The values are samples (gap H10 and H11).

#### In the application (M6)

- The summary is in English, as the whole report is, with a line for each fact: Podokes and its
  build, fio, Flatpak and the runtime, the architecture, the kernel and the distribution. Then come
  a line for each place and one for each of the last five results:

  ```text
  - Samsung SSD 990 PRO 4TB · NVMe, PCIe 3.0 · 4000.7 GB · ext4, encrypted · 115.0 GB of 771.0 GB free
  - Quick test · 2026-03-14T10:20:00Z · Samsung SSD 990 PRO 4TB · finished
  ```

  A place has no name, not even its first character. A text of others in which a private name is
  found is "left out, a private name is in it", and a model "Drive".
- The dialog opens at once. "Show the Report" is insensitive and says "Reading the drives…" until
  the summary is there, or "The report could not be made".
- **While a test runs** the dialog opens, but nothing is read for it and nothing is saved: "Show the
  Report" and the tooltip of "Save…" say "Not while a test runs". Both follow when the test has
  ended.
- The last test is the newest result of the history. With one result the row says "without its
  note".
- What was not saved is said in a toast of the dialog, which stays open.

### Keyboard Shortcuts dialog

An AdwShortcutsDialog with three sections, opened from the primary menu and with Ctrl+? (Main
286-304; Notes 118, 125):

| Section | Title | Keys | Behaviour in the prototype (Main 1438-1448) |
| --- | --- | --- | --- |
| "Tests" | "Start the Quick Test" | Ctrl+Return | Starts the quick test of the selected place when it can be tested and nothing runs. |
| "Tests" | "Stop the Test" | Ctrl+. | Stops the running test. |
| "Tests" | "Test Another Folder" | Ctrl+O | Opens the folder chooser. |
| "Results" | "Show History" | Ctrl+H | Shows the History view. |
| "Results" | "Search History" | Ctrl+F | Shows the History view; the search entry is not focused (gap H15). |
| "Results" | "Share the Result" | Shift+Ctrl+S | Opens the share dialog on the open result, else on the finished run shown; otherwise nothing. |
| "General" | "Preferences" | Ctrl+, | Opens Preferences. |
| "General" | "Main Menu" | F10 | Opens the primary menu (stock behaviour; not handled by the prototype). |
| "General" | "Keyboard Shortcuts" | Ctrl+? | Opens this dialog. |
| "General" | "Close Window" | Ctrl+W | Closes the window; during a test, first the alert "Stop the Test?" (described with the window). |
| "General" | "Quit" | Ctrl+Q | The same as Ctrl+W in the prototype (gap H14). |

The prototype handles the keys on the window and does not check whether a dialog is open
(Main 23, 1438; gap H15). In the application the keys do nothing while a dialog is open (rule 6).
Ctrl+Enter of the keypad starts the quick test too, which the dialog does not list.

### About dialog

An AdwAboutDialog, opened with "About Podokes" (Main 306, 1754-1755):

- Application icon: the Podokes icon (a placeholder in the prototype, Notes 151, 157).
  Application name: "Podokes". Developer name: "Roberto Leinardi". Version: "0.1.0".
- Comments: "Measure how fast a drive reads and writes, and check that every number really came from
  the drive."
- Website: "https://github.com/leinardi/podokes". Issue URL:
  "https://github.com/leinardi/podokes/issues".
- Developers: "Roberto Leinardi", linked to "https://github.com/leinardi".
- Acknowledgement section "Measures With": "fio, by Jens Axboe and contributors", linked to
  "https://github.com/axboe/fio".
- Copyright: "© 2026 Roberto Leinardi". Licence: GPL-3.0-or-later.
- No release notes and no legal sections in the prototype (gap H16). The application has a legal
  section for fio (GPL-2.0-only) and one for libaio (LGPL-2.1) in the Flatpak, which brings both.

### Prototype states for this area (prototype only)

The review controls are not part of Podokes; their states list what the application must
reproduce (Main 549-553, 1240-1286). "History · Empty" (no result), "History · A few runs" (the
seeded history of the chosen machine), "History · Hundreds of runs" (236 more runs, one every 7.7
days, over all places), "History · A search with no results" (search "firmware 2019"), "History ·
Selecting runs to compare" (drive A's quick tests "New drive" and "After the firmware update"
selected), "History · A result opened" (the newest quick test); "Compare · Nothing to compare",
"Compare · No meaningful difference anywhere" (drive A, two quick tests), "Compare · Mixed results"
(laptop H before and after its firmware update), "Compare · Three runs" (drive E, "Old cable", "New
cable", "Front port", writing shown), "Compare · Not comparable" (drive D, 256 MB and 1 GB files),
"Compare · Block sizes, overlaid" (drive A), "Compare · Sustained writes, overlaid" (laptop H);
"Share · A quick test", "Share · Block sizes" (drive A or laptop H), "Share · A sustained write"
(the stick or laptop H, dark card), "Share · Text for forums"; "Dialogs · Preferences", "Dialogs ·
Support report", "Dialogs · Keyboard shortcuts", "Dialogs · About". The notes, dates and values of
the seeded runs are samples (Main 692-732).

## Gaps found in the prototype

The gaps each part found, with line references. They are settled in [Decisions on the
gaps](#decisions-on-the-gaps), which cites them by the letter of their part and their number.

### W: The window and the desktop

1. Application ID: the home drive's folder and the support report use "io.github.leinardi.Podokes"
   (Main 498, 510, 1741), while the decisions fix com.leinardi.Podokes (research README 29).
   Proposal: use com.leinardi.Podokes everywhere, so the home place is
   ~/.var/app/com.leinardi.Podokes/data.
2. One place only: on the History view the content header has no back button and there is no
   sidebar, so nothing leads back to the place page except a test start or a toast (Main 1633,
   1643, 1651). Proposal: with one place, History gets a back button to the place page.
3. The spinner on a running place turns for the whole test (Main 1623), against the brief's rule
   that no continuous animation runs during a test (brief 388-389). Proposal: a static glyph (the
   run triangle) with the accessible label "Testing".
4. The failure notification lower-cases only the first letter of a title, giving "KINGSTON: the
   Drive Was Unplugged." (Main 1320). Proposal: a sentence-case string per failure, "{place}: the
   drive was unplugged.".
5. The quick-test notification always uses "large files, many at once" (Main 1321): a run of one
   other workload reads "{place} on {model}: large files.", and one with writing only "large
   files, written at …". Proposal: name the workload that ran, and build both halves independently.
6. Notifications have no action or default action (Main 363-372, 1324), and the block-size and
   sustained-write bodies name only the place, while the brief asks for "which drive" (brief
   269-270). Proposal: clicking shows the window on the result; bodies use "{place} on {model}".
7. Closing the window while a test is stopping closes it at once and the test finishes unseen
   (Main 1400-1401). Proposal: treat stopping like running, or keep the window until the stop ends.
8. The prototype defines no default or minimum window size and no breakpoint; narrow is a switch
   at 360 pixels (Main 1714). Proposal: as Cautes, an opening size inside the brief's 900-1200
   pixels, minimum 360 by 294, and one AdwBreakpoint for the collapsed split view.
9. "One place only" depends on the laptop machine, not on the number of places (Main 1605).
   Proposal: no sidebar whenever exactly one place (testable or not) and no picked folder exist.
10. Which place is selected at start is not stated; the prototype starts on A's "Home" (Main 1185).
    Proposal: the first testable place of "This Computer", which is the home drive.
11. The keyboard handler ignores open dialogs: Ctrl+Return starts a test behind a dialog (Main
    1438-1448). Proposal: as Cautes rule 7, shortcuts act only without a dialog, except Ctrl+. .
12. Ctrl+F shows History but does not focus its search entry, unlike its name "Search History"
    (Main 294, 1446). Proposal: Ctrl+F shows History and focuses the search entry.
13. The window-level focus order (initial focus, sidebar to content) is not defined (Notes 123-124
    covers tables only). Proposal: initial focus on "Start Quick Test", sidebar before content.
14. High contrast is asked for (brief 392) but the prototype has no control for it (Main 341).
    Proposal: rely on libadwaita and theme colours in custom drawing, as Cautes rule 8.
15. The leftover file of a drive that is not connected "is removed when it is back" (brief
    186-188; Main 987), but the prototype has no toast or text for that moment. Proposal: the same
    toast when the drive is plugged in again.
16. The reason "No access" has texts (Main 520) but no place and no state shows it (brief 100-102).
    Proposal: keep the strings as given and add a sample place to the demo.
17. The "Full" threshold is not defined, while the text always asks for 2 GB (Main 517), which is
    more than a slow drive's 256 MB test file needs. Proposal: the threshold follows the test file
    size, and the text names that amount.
18. "This {size} drive ({model}) has 4 partitions from Windows" hardcodes the count and the origin
    (Main 519). Proposal: "{n} partition(s)" with ngettext, and "from Windows" only when detected.
19. A place that cannot be tested shows its reason as subtitle and tooltip, so its drive's model
    appears nowhere (Main 1622-1623). Proposal: the tooltip "{reason} · {model}, {size}".
20. After "The Drive Became Full" or "Read-Only" the place stays testable in the sidebar (Main
    1356-1360). Proposal: re-read the place after a failure and show its reason if it applies.
21. The ZFS pool at /tank and the network share under /run/user/1000/gvfs are outside the
    permitted /media, /run/media and /mnt (Main 507-508; research README 63-64). Proposal: decide
    whether they are reached through the folder portal, and label them so.
22. The picked folder always knows its drive, model and free space (Main 1393-1394), although the
    drive behind a portal folder is still being researched (spike 3). Proposal: a "Folder" row
    without model when the drive is unknown.
23. Only one picked folder is kept and whether it survives a restart is not said (Main 1193,
    1395). Proposal: one folder, forgotten at quit, as the prototype shows.
24. The tooltip of the picked folder's row names the drive ("{model}, {size}") while its page says
    "Folder on {model}" (Main 1623, 1481). Proposal: tooltip "Folder on {model}".
25. A drive with several places would give one toast per place (Main 1363, 1372-1373). Proposal:
    one toast per drive, naming its model, selecting its first place.
26. Two AdwBanners stack in History's selection mode during a test (Main 1642, 1650). Proposal:
    hide the running-test banner while selecting.
27. Toasts last 4 or 7 seconds in the prototype (Main 1409); AdwToast's default is 5. Proposal:
    libadwaita's default timeout for both.
28. The review line for B still says "Sustained write: no drop within 100 GB." (Main 526), but the
    new default limit writes about 55 GB in 2 minutes (Main 480; research README 116-121).
    Proposal: "no slowdown within 2 minutes" in the demo's text.
29. "Launch Podokes" restores the old state without "Looking for Drives" and drops the stopped test
    from the content (Main 1408). Proposal: the demo's relaunch goes through the start like
    "Start Podokes Again".
30. A toast's "Show" selects the drive that was connected but does not set the split view to its
    content, so on a narrow window the content page with the new place stays hidden behind the
    sidebar (Main 1414). Proposal: "Show" shows the content page, as the banner's "Show" does.

### Q: The place page and the quick test

1. **Application ID.** The home place is tested in
   "~/.var/app/io.github.leinardi.Podokes/data", and the support report names
   "io.github.leinardi.Podokes" (Main 498, 510, 1741); the decision is `com.leinardi.Podokes`.
   Proposal: use `com.leinardi.Podokes` in the path the copied commands show.
2. **The copied fio commands are not the jobs Podokes runs.** Every command has "--runtime=3
   --time_based", no warm-up and io_uring only (Main 920-923); the decisions read for 3 s after 1 s
   of warm-up, stop a write at its amount (512, 128 or 32 MiB) or after 5 s, and fall back to
   libaio. On Btrfs there is no command for the normal-files folder. Proposal: copy the exact job
   of each run, built from the same definition the runner uses, including both Btrfs folders.
3. **Btrfs writes are measured twice, but the prototype schedules them once.** The second write
   adds no segment, time, amount or estimate; the live sentence does not say which folder is
   written; the live file write uses the normal-files speed (Main 616-624, 668); the second value
   has no range, count, strip or remarks (Main 918, 947, 1045). Proposal: schedule both writes,
   say "…, writing, normal files" while the second runs, and give the second value its count and
   range in the opened row.
4. **Run Again uses the current Preferences**, not the settings of the run it repeats (Main 1346),
   so a repeated run can differ in file size, repeats or reading only and be not comparable.
   Proposal: repeat with the run's own settings.
5. **Values of a stopped run can be compared.** A value of a stopped run that had all its repeats
   shows a range like a complete one and passes the per-value check (Main 749, 943), and the
   run-level check ignores how a run ended (Main 735-744), against "never compared". Proposal: make
   a stopped run not comparable as a whole, with the reason "One run was stopped.".
6. **"Mark as Baseline" does not update the answer.** The answer keeps the note "No baseline for
   this place yet" and the button after marking, since the shown run is not updated (Main 1083,
   1425-1432). Proposal: after marking, the caption gains " · Baseline" and the note and the button
   go.
7. **A one-workload run is compared with the baseline over all eight values**, counting the six it
   did not measure as "not comparable" (Main 747, 763, 1077-1078). Proposal: count only the values
   both runs measured ("… of 2 values"), or leave the line out for one-workload runs.
8. **The amount written is a fixed rate**: 12 GB per five 1 GB rounds, 5 GB with reading only, and
   2 GB on a slow drive even with reading only (Main 1465-1466). Proposal: compute it from the
   schedule (each round's test file plus its write amounts) and write "up to" since writes may stop
   at 5 s.
9. **Units of the test file.** The decision's sizes are 1 GiB, 64 MiB and 256 MiB, and fio's
   "--size=1G" is GiB, while the interface writes "1 GB" and "256 MB" (Main 581, 921). Proposal:
   label test files "1 GiB", "256 MiB", like block sizes, and keep GB for amounts written.
10. **"Cannot be verified" against "Not verified".** The place tag reads "Cannot be verified" (Main
    1479; listed as a state pill in Notes 136), and the decision on verified results names the state
    "cannot be verified" (research README 87-89), while the review settled that ZFS pools and
    network shares are "Not verified" throughout (research README 156-157) and every value, note
    and hint uses "Not verified". The wording is still open (research README 174). Proposal: tag
    "Not verified", and use "cannot be verified" only in explanations.
11. **Estimates are not refined.** The unknown-drive estimate uses arbitrary margins (75 % and
    140 %, Main 1453), "known" counts runs of any place of the drive (Main 1198), and the length in
    "of about {length}" is fixed from the start (Main 1015); the decision requires refinement during
    the run. Proposal: re-estimate the length after the first test file and after each round, and
    record the margin as a decision.
12. **Fixed duration in the slow-drive note**: "The test then takes about 6 minutes." (Main 1026).
    Proposal: "The test then takes {estimate}." computed from the new schedule.
13. **Slow drive: caption and sentence disagree.** The caption names the final size ("256 MB test
    file") from the start while the sentence says "writing a new 1 GB test file" (Main 998, 1013).
    Proposal: the caption names the size only once it is chosen, until then "test file size chosen
    in round 1".
14. **"Free at least 2 GB"** is fixed in the failure "full" and on a full place (Main 517, 988),
    whatever the test file size. Proposal: compute the room needed from the file size and the
    margin.
15. **"Could not start" has one cause.** Only a missing fio has a string, and "fio comes with
    Podokes" is false for a distribution's package; a fio older than 3.41, blocked io_uring and
    libaio, or a failed folder check have no wording (Main 992). Proposal: one sentence per cause,
    with the installation wording only for the Flatpak.
16. **The leftover test file after a failure.** The texts of read-only, read error and write error
    do not say whether the file was removed, and a read-only place cannot have it removed; there is
    no message when a file is removed on a drive's return (Main 987-991, 1243). Proposal: each
    failure says whether the file is gone, and the same toast appears when a returning drive's file
    is removed.
17. **"Every single repeat" is not shown.** The brief asks for each repeat in the details; the
    opened row has none, and the strip's dots have no values as text (Main 950-957). Proposal: add
    a line "Repeats" listing each repeat's value per direction.
18. **Thresholds of the remarks are not decisions**: "varied a lot" above 25 % of the median with
    at least 3 repeats (Main 918); "other activity" has no threshold. Proposal: record both in the
    research decisions before the table is built.
19. **Warnings before a start are not defined.** "Heavily" and "busy" have no thresholds; battery
    and power saver are one condition, shown only on a laptop (Main 1491-1497), while the brief
    lists them apart. Proposal: three conditions (busy drive, busy processor, battery or power
    saver) with thresholds as decisions.
20. **A test that could not start is kept in History** with no value (Main 1340). Proposal: decide
    whether such a run is kept; the support report already records the last test.
21. **Stopping before any value** keeps an empty run that offers "Share…" and a table of "Not
    measured" (Main 1030, 1055, 1316). Proposal: no Share, and decide whether an empty run is kept.
22. **"Quick Test, One Workload Finished"** is awkward and does not name the workload (Main 994,
    1032). Proposal: title "Quick Test Finished" with the workload in the caption.
23. **The figure of a place that cannot be verified loses its range**: its line reads only "Not
    verified" (Main 1044), while the decision gives the answer its ranges. Proposal: "From {min} to
    {max} in {N} repeats · not verified".
24. **A run with values not from the drive can become a baseline** (Main 771, 1083), although those
    values are never compared. Proposal: a baseline needs every value verified or not verifiable.
25. **Ctrl+Return starts the quick test from any view**, also with History or a dialog open (Main
    1331, 1440). Proposal: only while a place page is shown and no dialog is open.
26. **Order within a round.** The decision puts all reads of a round before its writes; the
    prototype reads and writes each workload in turn (Main 621). Proposal: follow the decision; the
    status sentence is unaffected.
27. **The range disappears in a narrow window** (css 170), so a value's precision is shown only by
    the strip. Proposal: keep the range under the value in a narrow window.
28. **Run Again after "read-only"** is offered although the place has become read-only (Main 1037).
    Proposal: hide it, as after "unplugged", until the place can be tested again.

### S: Block sizes and sustained write

1. **Block-size order.** The decision says each round measures all reads (2 s per size), then all
   writes (128 MiB or 2 s per size); the prototype reads then writes at each size in turn, with the
   same time for both (Main 626-633; research, "Block sizes"). Proposal: follow the decision; the
   status line then runs through all reading sizes first.
2. **Length of the dashed box.** Live, the box and the "Limit" line end at the time the run will
   actually end, which the prototype knows in advance; the application cannot know when the amount
   will be reached (Main 797, 803, 819). Proposal: end the box at the time limit, and move it to the
   estimated time of the amount from the speed so far when that comes first.
3. **"No baseline" note for block sizes.** It is built from the kind's name plus "s": "later block
   sizess here show how they differ from it" (Main 1083). Proposal: one full string per kind,
   "later block-size tests here…", "later sustained writes here…".
4. **Raise limit rounded up.** The cap note says "You can raise it up to 104 GB" on A's Home while
   the spin row stops at 103.5 GB, because the display rounds and the limit floors (Main 579, 635,
   1679, 1683). Proposal: round amounts that are limits down when shown.
5. **Free-space states reached only by rounding.** The default cap and the spin row's maximum are
   both clamped to the free-space limit, so the dialog note "{place} has {free} free…", the
   header's "At most {amount}, to keep 10 % of the free space" and the result note "Limited by the
   free space:" show only when the typed amount is rounded above the limit: on A's Home the maximum
   103.5 GB is kept as 104 GB, and the note then says "writes at most 104 GB", the amount asked for
   (Main 169, 636-638, 1025, 1108, 1680, 1684). Proposal: keep the amount within the limit, and keep
   the states for free space that shrank after the dialog opened or before Run Again, checked again
   at the start.
6. **A drop not yet confirmed at the end.** When the limit ends the write within 20 s of a drop (A's
   Home), the result says only "No slowdown within 103 GB" (Main 653, 685; pasted design note).
   Proposal: keep the sentence, and add a note when the last level was below 70 % of the best
   ("The speed fell in the last seconds, too briefly to tell").
7. **Failed sustained write.** The sentence paragraph is shown empty when no drop was confirmed,
   Share is hidden and the drive's hints are left out although the graph and figures are kept,
   because both checks look for block or quick values (Main 683, 1030, 1067, 1086). Proposal: no
   sentence row without text; Share and hints as for a stopped run.
8. **Live caption while stopping.** A sustained write keeps "Now, writing" with "—" while stopping,
   where the other tests say "Stopping" (Main 1007, 1016). Proposal: "Stopping" for all.
9. **Stopped block sizes.** A size with two repeats shows a plain range, not "2 of 3"; the sentence,
   the figures and the notification ("reading reaches full speed from …") appear from incomplete
   rounds without saying so (Main 1058-1061, 1100, 1322). The decision labels stopped values with
   their number. Proposal: "{n} of 3" under every value with fewer than 3 repeats, and no sentence
   or figures unless all 3 rounds finished.
10. **Bold twice in the live table.** The size measured now and the full-speed cells use the same
    bold style, both visible after round 1 (Main 1099-1101). Proposal: mark the current size with a
    "now" style as in the quick-test table, and bold full speed only when finished.
11. **Overlay limits.** Only four line styles and shapes exist, but Compare accepts any number of
    runs; a stopped block-size run (a size without a median) breaks the overlay (Main 789, 867;
    podokes.css 205-215). Proposal: cap a comparison of curves at four runs, and leave out sizes
    without a value.
12. **Overlay axis in GB.** The nice-value rule makes a 51 GB maximum an axis to 100 GB, half empty
    (Main 589, 871). Proposal: allow steps of 6 and 8 as well, or end at the next multiple of the
    tick step.
13. **Uneven drives and the swing wording.** The prototype marks the stick and the hard disk by a
    fixed flag and words each swing by drive (Main 454, 458, 1107); no rule says when the
    application shows the note or which wording it picks. Proposal: show it when the 1-second
    speeds vary by more than a set share around the level, with the general wording "the speed
    swings around its level"; to settle in the architecture.
14. **Last part of "Speed Every 10 Seconds".** Only whole 10 s are listed, so up to 9.75 s at the
    end are missing (laptop: 1 min 34 s, last row 1 min 30 s) (Main 1110). Proposal: a last row for
    the remainder, titled with its own time.
15. **Trust and Btrfs for these tests.** The decisions have "not from the drive", other activity
    marked, and Btrfs write rows run twice; the prototype shows only "Verified." or "Not verified."
    for block sizes and sustained writes, no other-activity mark, and no second value on the Btrfs
    drive C (Main 1064-1065, 1072-1073; research, "Verified results", "Btrfs", "Other activity").
    Proposal: decide per test whether these apply before the architecture.
16. **Wear note on a hard disk.** The note speaks of flash memory for any drive of known size,
    including the hard disk E (Main 1681). Proposal: leave the sentence about flash memory out for
    a drive known to be a spinning disk, and keep it when the kind is unknown.
17. **Unit of the spin row.** "Amount, at Most" is always in "GB" while the button and notes switch
    to TB from 1,000 GB ("up to 1.2 TB" next to a row showing 1200) (Main 169, 579). Proposal: keep
    GB in the row and show TB only in sentences, or switch the row's unit too.
18. **Seconds on two digits.** Durations read "1 min 05 s" (Main 573), also in sentences. Proposal:
    confirm "1 min 5 s" with the number formats of the general part.
19. **Stale examples in the review texts.** The drive note for B says "no drop within 100 GB" and
    the design notes give "from 20.0 to 7.5 MB/s", "(77 GB)" and "(1 min 35 s)", where the
    prototype now computes 19.9, 55 GB and 1 min 34 s (Main 526; Notes 74). Proposal: none for the
    application; this part gives the rules.
20. **Estimate of a sustained write.** "Probably about {duration}, when the amount is reached" is
    taken from the prototype's model of the whole run, which the application does not have
    (Main 1682). Proposal: estimate from the average speed of the drive's last sustained write,
    and say "Up to {minutes} min" without one.

### H: History, comparison, sharing and the dialogs

1. **The reference of a comparison started from History.** Without a baseline among the selected
   runs, the prototype passes the first run selected as reference (Main 1640, 1419, 1550), while
   the notes say the oldest (Notes 100). Proposal: the oldest run, as the notes say.
2. **Undo after a deletion restores a snapshot of the whole history** (Main 1421-1422, 1415), so a
   run that ends, a note typed or a baseline marked during the toast's seconds is lost again.
   Proposal: Undo puts back only the deleted records.
3. **"Run Again" of a quick test uses the current Preferences** (Main 1346), not the run's file
   size, repeats and reading only, so the new run may not be comparable with the one it repeats.
   Proposal: run again with the run's own settings, as its name promises.
4. **A failed run's card and text do not say that it failed**: the card's kind adds ", stopped" and
   the text " (stopped)" only for stopped runs (Main 1128, 1148). Proposal: ", failed" and
   " (failed)" with the failure's title.
5. **The text of a stopped quick test** says "Median of 5 repeats" and gives no "{k} of {n}
   repeats" for values with fewer (Main 1153-1157), while the card does (Main 1133). It also writes
   "not from drive" where every other place says "Not from the drive" (Main 1156). Proposal: mark
   short values as the card does and use "not from the drive".
6. **Overlays have styles for four runs** (Main 789; css 205-215), but Select lets any number of
   runs be compared. Proposal: allow at most four curves, with Compare insensitive and a tooltip
   beyond that.
7. **The sustained list's caption** says "a dash means that run had stopped" (Main 1594) although
   a dash also follows a run that ended at its limit; the notes say "already ended" (Notes 77).
   Proposal: "a dash means that run had already ended".
8. **A block-size overlay with an incomplete run**: the overlay reads every size's median without
   checking that it exists (Main 862, 867-868), and a stopped or failed block-size run can be
   selected. Proposal: leave out the missing points and show "—" in the table.
9. **The result dialog's "Share" button** shows for every run (Main 1664), while "Share…" hides
   for a failed run without values (Main 1030). Proposal: make the header button insensitive in
   that case too.
10. **The application ID in the report** is `io.github.leinardi.Podokes` (Main 1741, also the home
    path, Main 498), while the decision is `com.leinardi.Podokes` (research Decisions, "Project");
    the sample also names fio 3.38, below the minimum 3.41 (research Decisions, "fio"). Proposal:
    follow the decisions.
11. **The report's text lacks what its rows promise**: free space for the drives, the last test's
    settings and fio's output (Main 249-250, 1741). Proposal: define the full text in the
    architecture, the rows as its summary.
12. **"Nothing to Compare"** is reached only by a prototype state (Main 1241); the dialog is modal,
    so no run can be deleted while it is open, and its description assumes a deletion. Proposal:
    show it only if a run of an open comparison disappears (for example deleted from the command
    line), with the description as it is.
13. **Saving files**: the prototype only shows "Saved as …" toasts, with no file chooser, no content
    of the JSON and CSV, and file names with an English month ("podokes-14-Mar-2026-quick-test.png",
    Main 1693, 1697-1700). Proposal: the portal's file chooser on a suggested name with an ISO date,
    "podokes-2026-03-14-quick-test.png", a toast naming the file written, and the formats in the
    architecture.
14. **Quit**: the shortcuts list "Quit" (Ctrl+Q, Main 302) but the primary menu has no "Quit"
    (Main 1607-1608), and Ctrl+Q only closes the window (Main 1444). Proposal: since Podokes does
    not run without its window, Ctrl+Q quits through the same alert as closing the window, keeps its
    row in the shortcuts, and gets no menu item. Since 2027-01-02 it has one. (maintainer)
15. **Keys while a dialog is open and Ctrl+F**: the keys act whatever dialog is open (Main 23,
    1438), and "Search History" does not focus the search entry (Main 1446). Proposal: window
    shortcuts only when no dialog is open; Ctrl+F shows History and focuses its search entry.
16. **About dialog**: fio is bundled in the Flatpak (research Decisions, "fio") but there is no
    legal section for it (Main 306, 1755). Proposal: a legal section "fio" with its licence,
    GPL-2.0.
17. **"Keep Results"** deletes nothing in the prototype and nothing says when or how results are
    removed (Main 280, 1750). Proposal: at each start, delete the results older than the period,
    never a baseline.
18. **Test file sizes in Preferences** read "64 MB", "256 MB", "1 GB", "4 GB" (Main 555), while the
    decision speaks of 64 MiB, 256 MiB and 1 GiB and mentions neither a chosen size nor "4 GB" nor
    a choice of repeats (research Decisions, "The tests"). Proposal: confirm these settings and
    label the sizes in MiB and GiB, or record that the labels round to MB and GB.
19. **Runs of one day cannot be told apart** in a comparison without notes: the run label has the
    day but no time (Main 858, 1554). Proposal: add the time when two labels would be equal.
20. **Row summaries**: a "Run Only" quick test of another workload reads "No values" (Main 1500),
    and a failed run reads a title in title case, "Drive Was Unplugged" (Main 1499). Proposal: the
    measured workload's values; a sentence-case reason ("The drive was unplugged").
21. **Kind in titles**: the result dialog's title is "Quick test, 14 Mar 2026" in sentence case
    (Main 1730), where GNOME titles use header capitalisation. Proposal: "Quick Test, 14 Mar 2026",
    keeping sentence case in rows and sentences.
22. **Deleting the run still shown on the place page** leaves it shown there (Main 1420-1423).
    Proposal: the place page returns to its ready state, as after "Done".
23. **The image style** starts light whatever the window's style and keeps the last choice
    (Main 1226, 1418). Proposal: start with the window's style, then keep the choice.
24. **"Include the Note" and the files**: the switch changes the card and the text; whether the JSON
    and CSV carry the note is not said (Main 1696-1702). Proposal: the same switch applies to them.
25. **The forum text**: whether it is translated is not said (the card is, brief 15), and its fixed
    20-character columns run together once a cell is longer, for example five-digit speeds
    (Main 1154-1158), with trailing spaces after each code line (Main 1158). Proposal: translate
    it, size the columns to their longest cell plus two spaces, and trim trailing spaces.
26. **Two drives of one model** look alike in the drive filter and the group titles (Main 1525,
    1536). Proposal: add the capacity, or the place, when two models are equal.
27. **A run through a folder reached indirectly can be a baseline** (Main 771), though it is never
    compared with direct results. Proposal: allow it, since the place rule already limits it to
    the runs of that folder, and record this in the decisions.
