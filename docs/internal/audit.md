# The audit

Made on 2026-12-26 on `m7/audit`, task 6 of M7: every rule and state of [ui.md](ui.md), and every
state of section 13 of the [brief](design/interface-brief.md), held against the application as it
is. At the wish of the maintainer it is short: a row for each rule, and one table for the states.
The rules 45 to 50 and the states of the grid came with M8, on 2027-01-01.

## What changed for users

For the maintainer to look at. Each was found by the audit and is corrected.

- In the history, Tab no longer stops at the first row while results are selected.
- Shift+Ctrl+S works in the dialog of a result. It did nothing there before.
- A screen reader is told of the number fields, tells two places of one drive apart, hears each
  value once, as one sentence, and hears what a toast says.
- Toasts, the title of the selection and the choices in the Preferences show their whole text, on
  more lines where they need them. A few texts no longer leave a mirrored window.
- Every notification names the drive, also after block sizes and a sustained write.
- The banner of a running test makes room while results are selected.
- The amounts in a comparison of sustained writes are headed "The drive wrote", not "Written", since
  they count every program.

## How it was looked at

- **The demo**: `make demo-capture` takes 457 pictures of every state, wide and narrow, light and
  dark. One of each state was looked at on this day, and every picture that differs from those of
  `0.9.0`.
- **`make demo-check`** has three new checks, each with a planted fault that it has to find: the
  room of every text, in the usual, the large and the mirrored window, wide and narrow; the keyboard
  alone; and what a screen reader is told, from the accessibility bus.
- **The code**: two readings of the 44 rules against it, with the test that shows each.
- **The grid**, on 2027-01-01: every picture of its states was looked at, and the states in high
  contrast, in large and in mirrored text too. `make demo-check` has one check more for it, and
  another sees that no setting is written during a test.
- **Real runs** are those of the records in `bench/tests/testdata/records/`, and `0.9.0` on two
  laptops on 2026-12-26. No drive was tested for the audit; the gate does that.

## The rules

"Decided otherwise" is explained in [ui.md](ui.md#what-was-decided-otherwise).

| Rule | About | Seen in | Result |
| --- | --- | --- | --- |
| 1 | Application ID | `the_release_configuration_names_this_application` | as asked |
| 2 | Counts | `a_singular_has_one_plural` | as asked |
| 3 | Units | `a_speed_has_the_digits_that_say_something`, `limits_are_rounded_down_to_what_the_rows_show` | decided otherwise |
| 4 | Durations and dates | `a_time_is_rounded_to_seconds`, `results_are_told_apart_by_their_time_and_their_drive` | as asked |
| 5 | Titles and sentences | `every_end_is_said` | as asked |
| 6 | Shortcuts and focus | keyboard check | corrected, decided otherwise |
| 7 | Nothing animates | `nothing_moves_by_itself_during_a_test`; high contrast by the graph check | as asked |
| 8 | Window size | the schema and `window.blp` | as asked |
| 9 | Toasts | `a_removed_test_file_is_told`, screen-reader check | corrected, decided otherwise |
| 10 | One place only | `one_place_alone_has_no_sidebar_and_a_way_back_from_the_history` | as asked |
| 11 | Place at the start | `the_start_shows_the_first_place_of_this_computer` | as asked |
| 12 | Listed places | `the_flatpak_lists_the_mounts_below_its_folders`, `the_permissions_are_the_documented_ones` | as asked |
| 13 | A picked folder | `a_picked_folder_says_how_it_is_reached` | decided otherwise |
| 14 | Not testable | `a_place_says_why_it_cannot_be_tested` | decided otherwise |
| 15 | Closing, banner | `stop_and_close_waits_for_the_worker`; the banner by `history.rs` of the demo check | corrected |
| 16 | Notifications | `every_end_is_said`, `finished_block_sizes_name_the_full_speeds` | corrected |
| 17 | Schedule | `the_quick_test_has_five_rounds_with_random_writes_last`, `the_quick_test_writes_in_both_folders_of_btrfs` | decided otherwise |
| 18 | Copy Commands | `only_the_name_of_the_file_differs_between_running_and_showing` | as asked |
| 19 | Amount and estimates | `the_caption_says_how_long_the_test_takes_and_what_it_writes` | as asked |
| 20 | Run Again | `a_test_runs_again_from_its_result` | as asked |
| 21 | Stopped runs | `a_run_without_values_is_not_kept` | decided otherwise |
| 22 | Baselines | `a_mark_is_the_same_from_the_page_and_from_the_dialog` | decided otherwise |
| 23 | The opened row | `the_table_says_what_each_value_is` | decided otherwise |
| 24 | Remarks and warnings | `three_repeats_more_than_a_quarter_apart_varied_a_lot`, `a_busy_computer_is_warned_of_before_a_start` | as asked |
| 25 | Could not start | `every_failure_has_its_title_and_says_what_became_of_the_test_file` | decided otherwise |
| 26 | Titles of a quick test | `every_end_is_said` | as asked |
| 27 | Block sizes | `block_sizes_have_three_rounds_in_one_folder`, `full_speeds_are_named_only_when_every_value_counts` | as asked |
| 28 | Trust in every test | `the_figures_are_those_of_the_test` | as asked |
| 29 | The dashed box | `the_box_ends_at_the_limit_that_comes_first` | as asked |
| 30 | A late drop | `a_drop_is_below_70_percent_for_20_levels` | as asked |
| 31 | Uneven drives, list | `the_curves_of_the_stick_and_the_hard_disk_are_uneven`, `the_list_has_a_row_for_every_ten_seconds` | decided otherwise |
| 32 | Comparisons | `every_seeded_pair_is_told_as_the_one_function_has_it` | as asked |
| 33 | Undo | `a_deletion_that_is_undone_gives_the_same_bytes`, `another_baseline_that_was_marked_meanwhile_wins` | as asked |
| 34 | Sharing | `a_value_from_memory_is_never_given_as_one_of_the_drive`, `the_columns_of_the_text_are_even` | decided otherwise |
| 35 | History | `drives_of_one_model_are_told_apart`, `old_results_go_only_when_every_baseline_is_known` | as asked |
| 36 | Preferences | `a_setting_changes_the_page_at_once` | decided otherwise |
| 37 | Report and About | `no_private_name_is_in_a_file_of_the_report` | as asked |
| 38 | Stale texts of the demo | read in `src/demo/`; the pictures | as asked |
| 39 | No sustained write | `a_filesystem_that_fills_files_with_zeros_takes_no_sustained_write`, `a_sustained_write_needs_the_counters_of_the_drive` | as asked |
| 40 | Three ends | `every_ending_has_its_sentence_everywhere` | as asked |
| 41 | Gaps | `nothing_is_concluded_without_the_evidence` | as asked |
| 42 | Whose amount | `the_header_gives_what_was_counted_to_the_drive` | corrected |
| 43 | Older versions | `an_old_record_without_a_second_says_why_nothing_is_known` | as asked |
| 44 | Nothing changes during a test | `nothing_is_saved_while_a_test_runs`, `what_was_refused_for_a_test_is_done_after_it` | decided otherwise |
| 45 | Two views of a quick test | `the_grid_is_a_second_view_of_a_quick_test`, `only_a_quick_test_with_a_value_has_a_grid` | as asked |
| 46 | No value of its own | `the_grid_says_what_the_table_says` | as asked |
| 47 | The scale of the bar | `the_bar_has_one_scale`; drawn, by the grid check | as asked |
| 48 | Trust in the grid | `values_from_memory_are_counted_and_the_others_are_confirmed_only_if_they_are`, `each_value_of_btrfs_has_its_own_doubt` | as asked |
| 49 | Short labels | `a_row_has_its_short_label_and_what_it_means` | as asked |
| 50 | No setting is written during a test | `what_is_chosen_during_a_test_is_written_after_it`, `a_test_waits_for_the_settings_on_their_way`, `a_stop_does_not_wait_for_the_settings` | as asked |

## The states

Every state below was seen in its picture, and is as asked. Of the three new checks, the one of the
texts visits every state on Home and those a USB drive can have on Backup, the one of the screen
reader every state on one place, and the one of the keyboard 24 main states. The other places, such
as `f-pool`, `f-share` and `folder`, were seen in pictures alone.

The IDs are those of the tables in the [roadmap](roadmap.md), which name each state of ui.md.
`window`, `untestable` and `history-damaged` are none of its states, but what the application shows.

| Of the brief | States of the demo |
| --- | --- |
| 1, 2, 3: first start, reading, nothing to test | `first`, `loading`, `none` |
| 4, 5: ready, warnings | `window`, `ready`, `ready-new`, `ready-other`, `warnings`, `blocks-start`, `sustained-start`, `sustained-large` |
| 6, 7, 8: writing the file, running, stopping | `writing-file`, `running`, `blocks-running`, `sustained-running`, `stopping` |
| 9: finished | `finished`, `baseline`, `no-baseline`, `blocks-finished`, `sustained-drop`, `sustained-steady` |
| 10: stopped | `stopped`, `sustained-stopped` |
| 11: failed | `failed-unplugged`, `failed-full`, `failed-read`, `failed-write`, `failed-start` |
| 12, 13: a leftover file, closing | `leftover`, `closing` |
| 14: the history | `history-empty`, `history`, `history-many`, `history-search`, `history-select`, `history-damaged`, `history-result` |
| 15, and the comparisons of the data | `compare-nothing`, `compare-same`, `compare-mixed`, `compare-three`, `compare-unlike`, `compare-blocks`, `compare-sustained` |
| Data: not from the drive, not testable, unplugged | `not-from-drive`, `untestable`, `gone`, `plugged` |
| Data: not verified, reached through the intermediary | `finished` in the places `f-pool`, `f-share` and `folder` |
| Data: a value with a remark | `finished` in the place `e`: "Varied a lot" |
| Data: the ends of a sustained write | a slowdown: `sustained-drop` in `a-steam`, `d` and `h`; the amount: `sustained-steady` in `a-home`; the time: `sustained-steady` in `b`, `c` and `e` |
| The grid of M8, which the brief does not have | `grid-finished`, `grid-fast`, `grid-slow`, `grid-history`, `grid-baseline`, `grid-marks`, `grid-not-from-drive`, `grid-not-verified`, `grid-btrfs`, `grid-reading-only`, `grid-one`, `grid-stopped`, `grid-early`, `grid-failed`, `grid-running`, `grid-blocks` |
| Dialogs, which the brief has elsewhere | `share-quick`, `share-blocks`, `share-sustained`, `share-text`, `share-no-fio`, `preferences`, `report`, `shortcuts`, `about` |

Two things in the pictures are the demo's alone: About names a fixed version, so that the pictures
stay equal, and the last second of a steady sustained write is only partly filled, so its curve
falls at the very end.

## Provisional values

| Value | Evidence | Result |
| --- | --- | --- |
| "Varied a lot" above 25 % | M2: marks the drive whose writes vary, and none of the steady ones | settled |
| Busy processor above 50 % | M2: at 51 % the values moved by at most 4 %, at 100 % by up to 38 % | settled |
| Other activity above 10 % of the bytes | M2: right each time on SSDs; a hard disk loses 5 to 7 % without it | on SSDs settled by the gate: none of 400 measurements on a quiet one has the mark; stays for hard disks |
| Other programs above 10 MB/s before a start | the same measurements | stays, for hard disks |
| Uneven above 20 % | spike 5: 36 % and 25 % on uneven drives, 10 % and 2 % on SSDs; M2: 16 % and 6 % | stays: no uneven drive is at hand |
| Nothing is said of swings before 30 s | none of its own | stays |
| A warm-up up to 2 times faster | spike 4: at most 1.9 times | stays |
| The size of the test file after 3 s | none of its own | stays |
| A job is given up 1 minute after its time | M2: a slow stick needed 1.65 s to end | stays, as a wide limit |
| Estimates from 72 MB/s to 7 GB/s for an unknown drive | the largest automatic file in the time it may take | stays: a range, not a claim |

## What could not be checked

- **A real screen reader.** What Orca is given was read from the accessibility bus; nobody listened.
  The maintainer skipped it for `1.0.0`, on 2027-01-02.
- **Libadwaita's own parts**: the rows of the keyboard shortcuts and the text of an alert or of a
  status page take the focus without a name of their own.
- **A mirrored window narrower than 400 pixels**: the sentence above the image in "Share Result" can
  leave it there, by a fault of libadwaita's wrap box.
- **Translations**: there is none yet, so longer words were only tried with large text.
