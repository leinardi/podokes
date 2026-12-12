// Copyright 2026 Roberto Leinardi.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Quick tests beside each other, from the three places that open them (ui.md, "Comparison dialog").

use std::time::Duration;

use bench::{file::RunId, record::Changes, state::Direction, test::Kind};

use super::{
    Demo, check,
    history::{data, ids, open, spawn},
    results::{dialog_action, find, is_closed, says_in_dialog, show},
    says, until, window_action,
};
use crate::{
    demo::{capture::manifest::On, hardware::PlaceId, scene::State},
    words::comparison,
};

pub(super) fn results_are_compared(demo: &Demo) {
    open(demo);
    let [first, second] = ["New drive", "After the firmware update"].map(|note| {
        find(demo, |kind, place, its| {
            matches!(kind, Kind::Quick(_)) && place == "Home" && its == note
        })
    });
    a_selection_is_compared(demo, &first, &second);
    the_comparison_follows_its_controls_and_the_history(demo, &second);
    many_results_are_whole_with_any_scrollbar(demo);
    curves_are_overlaid(demo);
    a_result_is_compared_with_its_baseline(demo);
    the_page_compares_with_the_baseline(demo);
}

/// Waits for the comparison, with `others` beside the reference.
fn wait_for_comparison(demo: &Demo, others: &[&str]) {
    until("the comparison", || {
        check(demo.window.comparison().is_some(), "its dialog is open")?;
        says_in_dialog(demo, "Compare Quick Tests")?;
        others
            .iter()
            .try_for_each(|other| says_in_dialog(demo, &format!("{other}:")))
    });
}

fn close(demo: &Demo) {
    demo.window.drop_result();
    until("no dialog", || is_closed(&demo.window));
}

fn a_selection_is_compared(demo: &Demo, first: &RunId, second: &RunId) {
    // As they are listed, which is the newest first.
    demo.window
        .select_results(vec![second.clone(), first.clone()]);
    until("the selection", || says(demo, "2 Results Selected"));
    window_action(demo, "win.compare-selected", None);
    wait_for_comparison(demo, &["14 Mar 2026 · After the firmware update"]);
    let page = demo.window.history_page();
    assert!(!page.is_selecting(), "the selection is over");
    says_in_dialog(demo, "2 Nov 2025 · New drive (baseline)").expect("the reference");
}

fn the_comparison_follows_its_controls_and_the_history(demo: &Demo, second: &RunId) {
    let dialog = demo.window.comparison().expect("the comparison");
    // The first value of each when reading, and then when writing.
    says_in_dialog(demo, "3,292").expect("a value of reading");
    dialog.focus_direction();
    dialog.press(1, Direction::Writing);
    until("the other reference", || {
        says_in_dialog(demo, "2 Nov 2025 · New drive:")?;
        check(
            says_in_dialog(demo, "3,292").is_err(),
            "the values are those of writing",
        )
    });
    assert!(dialog.has_focus_at_direction(), "the focus stays");
    dialog.press(0, Direction::Reading);
    until("the first reference", || says_in_dialog(demo, "3,292"));

    let id = second.clone();
    spawn(demo, |app| async move {
        app.save_note(id, "In the other slot".to_owned())
            .await
            .expect("the note");
    });
    until("the new note", || {
        says_in_dialog(demo, "14 Mar 2026 · In the other slot:")
    });
    assert!(dialog.has_focus_at_direction(), "the focus stays");
    let changes = Changes::begin(&data(demo)).expect("the right to change it");
    let deleted = changes
        .delete(std::slice::from_ref(second))
        .expect("deleted");
    changes.finish(&deleted).expect("finished");
    drop(changes);
    demo.app.look_at_history();
    until("a comparison without its other result", || {
        says_in_dialog(demo, &comparison::nothing().0)
    });
    close(demo);
}

/// More results than there is room for scroll sideways, and the last row is not below a scrollbar that is always shown.
fn many_results_are_whole_with_any_scrollbar(demo: &Demo) {
    let is_quick = |id: &RunId| {
        let result = demo.app.kind_and_place(id);
        result.is_some_and(|(kind, _)| matches!(kind, Kind::Quick(_)))
    };
    let quick: Vec<RunId> = ids(demo).into_iter().filter(is_quick).collect();
    let settings = gtk::Settings::default().expect("the settings of GTK");
    let as_before = settings.is_gtk_overlay_scrolling();
    for is_overlay in [true, false] {
        settings.set_gtk_overlay_scrolling(is_overlay);
        let (window, quick) = (demo.window.clone(), quick.clone());
        spawn(demo, |_| async move { window.compare_results(quick).await });
        wait_for_comparison(demo, &[]);
        let dialog = demo.window.comparison().expect("the comparison");
        until("the whole table", || {
            check(
                dialog.scrolls() == (true, false),
                &format!("it scrolls sideways alone, with overlay scrollbars: {is_overlay}"),
            )
        });
        close(demo);
    }
    settings.set_gtk_overlay_scrolling(as_before);
}

/// Two results of block sizes, from the selection, and two sustained writes from their results.
fn curves_are_overlaid(demo: &Demo) {
    let of_blocks = |note: &str| find(demo, |kind, _, its| kind == Kind::BlockSizes && its == note);
    let blocks = [
        of_blocks("New drive"),
        of_blocks("After the firmware update"),
    ];
    demo.window.select_results(blocks.to_vec());
    until("the selection", || says(demo, "2 Results Selected"));
    window_action(demo, "win.compare-selected", None);
    let wait_for_direction = |caption: &str| {
        until("the curves", || {
            says_in_dialog(demo, "Compare Block Sizes")?;
            says_in_dialog(demo, "2 runs, overlaid.")?;
            says_in_dialog(demo, "2 Nov 2025 · New drive: Full speed from ")?;
            says_in_dialog(demo, caption)?;
            check(
                says_in_dialog(demo, "Compared with").is_err(),
                "there is no reference",
            )
        });
    };
    wait_for_direction("at each block size, reading.");
    let dialog = demo.window.comparison().expect("the comparison");
    dialog.press(0, Direction::Writing);
    wait_for_direction("at each block size, writing.");
    close(demo);

    let writes: Vec<RunId> = ids(demo)
        .into_iter()
        .filter(|id| {
            let result = demo.app.kind_and_place(id);
            result.is_some_and(|(kind, _)| matches!(kind, Kind::SustainedWrite(_)))
        })
        .collect();
    let window = demo.window.clone();
    let count = writes.len();
    spawn(
        demo,
        |_| async move { window.compare_results(writes).await },
    );
    until("the writes", || {
        says_in_dialog(demo, "Compare Sustained Writes")?;
        says_in_dialog(demo, &format!("{count} runs, overlaid."))?;
        says_in_dialog(demo, "Drawn and listed against what the drive wrote")?;
        check(
            says_in_dialog(demo, "Reading").is_err(),
            "there is one direction",
        )
    });
    super::frames(demo, Duration::from_millis(300), || {});
    let dialog = demo.window.comparison().expect("the comparison");
    assert!(dialog.is_at_top(), "it opens at its top");
    close(demo);
}

fn a_result_is_compared_with_its_baseline(demo: &Demo) {
    let id = find(demo, |kind, place, note| {
        matches!(kind, Kind::Quick(_)) && place == "Passport" && note == "Front port"
    });
    show(demo, &id);
    dialog_action(demo, "result.compare-baseline");
    wait_for_comparison(demo, &["14 Apr 2026 · Front port"]);
    says_in_dialog(demo, "20 Jan 2026 · Old cable (baseline)").expect("the reference");
    assert!(demo.window.open_result().is_none());
    close(demo);
}

fn the_page_compares_with_the_baseline(demo: &Demo) {
    let on = On::Place(PlaceId::Home);
    demo.act("place", Some(PlaceId::Home.id()));
    demo.act("state", Some(State::Baseline.id()));
    demo.wait_for_wide(State::Baseline, on);
    window_action(demo, "win.compare-baseline", None);
    wait_for_comparison(demo, &[]);
    says_in_dialog(demo, "2 Nov 2025 · New drive (baseline)").expect("the reference");
    // Another state takes it away.
    demo.act("state", Some(State::Ready.id()));
    demo.wait_for_wide(State::Ready, on);
}
