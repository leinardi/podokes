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

//! The history in the window: how it is read, searched and changed (ui.md, "History view").

use std::{fs, path::Path, time::Duration};

use adw::prelude::*;
use bench::{
    file::RunId,
    lock::HistoryLock,
    record::{Changes, Runs},
};
use gtk::glib;

use super::{Demo, check, says, until, window_action};
use crate::{
    application::Application,
    demo::{
        capture::manifest::On,
        hardware::{Computer, PlaceId},
        scene::State,
    },
    history_worker::Change,
    words::history as words,
};

/// How many results are read and searched.
const COUNT: usize = 1_000;
/// How long the window may not answer.
const HELD_UP: Duration = Duration::from_millis(50);

pub(super) fn the_history_is_changed(demo: &Demo) {
    many_results_do_not_hold_the_window_up(demo);
    what_comes_and_goes_leaves_the_focus(demo);
    a_deletion_is_undone_or_finished(demo);
    a_deletion_that_is_refused_keeps_the_selection(demo);
    a_selection_loses_what_was_deleted_elsewhere(demo);
    the_results_of_a_drive_are_shown_alone(demo);
    nothing_comes_back_after_clearing(demo);
}

pub(super) fn data(demo: &Demo) -> std::path::PathBuf {
    demo.stage.session.paths().data
}

pub(super) fn ids(demo: &Demo) -> Vec<RunId> {
    let entries = Runs::new(&data(demo)).list().expect("the records");
    entries.into_iter().map(|entry| entry.id).collect()
}

/// Lets the application do `work` on its thread.
pub(super) fn spawn<Work: Future<Output = ()> + 'static>(
    demo: &Demo,
    work: impl FnOnce(Application) -> Work,
) {
    glib::spawn_future_local(work(demo.app.clone()));
}

pub(super) fn has_toast(demo: &Demo, text: &str) -> Result<(), String> {
    let toasts = demo.window.shown().toasts;
    check(
        toasts.iter().any(|toast| toast == text),
        &format!("the toast “{text}”, not {toasts:?}"),
    )
}

/// The button of the toast that is shown.
pub(super) fn undo(widget: &gtk::Widget) -> Option<gtk::Button> {
    if let Some(button) = widget.downcast_ref::<gtk::Button>()
        && button.label().as_deref() == Some("Undo")
    {
        return Some(button.clone());
    }
    let children = std::iter::successors(widget.first_child(), WidgetExt::next_sibling);
    children
        .filter(WidgetExt::is_mapped)
        .find_map(|child| undo(&child))
}

/// Copies the record `from` until there are [`COUNT`], each a day older than the one before.
fn multiply(runs: &Path, from: &RunId, there: usize) {
    let source = runs.join(from.as_str());
    let text = fs::read(source.join("run.json")).expect("its description");
    let mut info: serde_json::Value = serde_json::from_slice(&text).expect("a description");
    let started = info["started_unix_ms"].as_u64().expect("its start");
    for number in 0..COUNT - there {
        let id = format!("{:032x}", 0xf000 + number);
        let copy = runs.join(&id);
        fs::create_dir(&copy).expect("a folder");
        for file in ["journal.jsonl", "result.json", "trace.csv"] {
            fs::copy(source.join(file), copy.join(file)).expect("a copy");
        }
        info["id"] = id.into();
        info["started_unix_ms"] = (started - number as u64 * 86_400_000).into();
        fs::write(copy.join("run.json"), info.to_string()).expect("its description");
    }
}

/// Lets the application run until `condition` holds, and gives the longest time in which it did not answer.
fn longest(what: &str, condition: impl Fn() -> bool) -> Duration {
    let mut longest = 0;
    let context = glib::MainContext::default();
    let pulse = glib::timeout_add_local(Duration::from_millis(1), || glib::ControlFlow::Continue);
    let begun = glib::monotonic_time();
    // What the change leads to, the drawing among it, follows it.
    let mut left = 20;
    while left > 0 {
        let before = glib::monotonic_time();
        context.iteration(true);
        let now = glib::monotonic_time();
        longest = longest.max(now - before);
        assert!(now - begun < 20_000_000, "{what}: it never comes");
        left -= i32::from(condition());
    }
    pulse.remove();
    Duration::from_micros(u64::try_from(longest).expect("a time"))
}

fn many_results_do_not_hold_the_window_up(demo: &Demo) {
    demo.act("state", Some(State::HistoryMany.id()));
    demo.wait_for_wide(State::HistoryMany, On::Computer(Computer::Desktop));
    let page = demo.window.history_page();
    let runs = demo.stage.session.paths().runs();
    let there = ids(demo);
    multiply(&runs, &there[0], there.len());
    let is_held_up = |what: &str, time: Duration| {
        assert!(time <= HELD_UP, "{what} holds the window up for {time:?}");
    };
    demo.app.look_at_history();
    is_held_up(
        "reading",
        longest("reading", || demo.app.results() == COUNT),
    );
    let search = |text: &str| {
        let before = glib::monotonic_time();
        demo.window.search_history(text);
        let changing = glib::monotonic_time() - before;
        let changing = Duration::from_micros(u64::try_from(changing).expect("a time"));
        longest(text, || page.has_all()).max(changing)
    };
    for text in ["q", "quick", "quick test", "2019"] {
        // Another program can hold it up too, so the best of three counts.
        let times = [(); 3].map(|()| {
            let found = search(text);
            let widgets = page.row_widgets();
            assert!(widgets < 300, "{widgets} widgets for “{text}”");
            found.max(search(""))
        });
        let time = times.into_iter().min().expect("three times");
        is_held_up(&format!("the search “{text}”"), time);
    }
    demo.window.search_history("quick");
    assert!(demo.window.listed() > 500, "every match is listed");
    demo.window.search_history("");
    // What is known is not read again: another look changes nothing.
    demo.app.look_at_history();
    is_held_up("another look", longest("another look", || true));
}

fn what_comes_and_goes_leaves_the_focus(demo: &Demo) {
    demo.window.search_history("quick");
    let page = demo.window.history_page();
    until("the whole list", || {
        check(page.has_all(), "it has every line")
    });
    let listed = page.listed();
    let (above, focused) = (listed[100].clone(), listed[104].clone());
    page.focus(&focused);
    until("the row with the focus", || {
        check(
            page.focused_at().is_some_and(|(id, _)| id == focused),
            "it has the focus",
        )
    });
    super::frames(demo, Duration::from_millis(300), || {});
    let before = page.focused_at().expect("the focus");
    let is_there = || {
        super::frames(demo, Duration::from_millis(300), || {});
        let (id, place) = page.focused_at().expect("the focus");
        assert_eq!(id, focused);
        // One row more or less above it is no jump.
        assert!(
            (place - before.1).abs() < 80.0,
            "{place} is not {}",
            before.1
        );
    };
    let ticket = std::rc::Rc::new(std::cell::Cell::new(None));
    let given = std::rc::Rc::clone(&ticket);
    spawn(demo, |app| async move {
        let answer = app.delete_results(vec![above]).await;
        let Ok(crate::history_worker::Changed::Deleted(ticket, 1)) = answer else {
            panic!("not deleted: {answer:?}");
        };
        given.set(Some(ticket));
    });
    until("a result that goes", || {
        check(demo.app.results() == COUNT - 1, "it is gone")
    });
    is_there();
    let ticket = ticket.get().expect("a deletion");
    spawn(demo, |app| async move {
        app.end_deletion(Change::Undo(ticket))
            .await
            .expect("undone");
    });
    until("a result that is undone", || {
        check(demo.app.results() == COUNT, "it is back")
    });
    is_there();
    assert_eq!(page.listed(), listed);
}

/// Opens the usual history. It is made anew, whatever was deleted before.
pub(super) fn open(demo: &Demo) {
    let computer = On::Computer(Computer::Desktop);
    demo.act("place", Some(PlaceId::Home.id()));
    demo.act("state", Some(State::HistoryEmpty.id()));
    demo.wait_for_wide(State::HistoryEmpty, computer);
    demo.act("state", Some(State::History.id()));
    demo.wait_for_wide(State::History, computer);
}

fn a_deletion_is_undone_or_finished(demo: &Demo) {
    open(demo);
    let before = ids(demo);
    let page = demo.window.history_page();
    let some = || page.listed()[..2].to_vec();
    demo.window.select_results(some());
    until("the selection", || says(demo, "2 Results Selected"));
    window_action(demo, "win.delete-selected", None);
    until("the deletion", || {
        has_toast(demo, "2 results deleted")?;
        check(demo.app.results() == before.len() - 2, "they are gone")?;
        check(!page.is_selecting(), "nothing is selected any more")
    });
    assert_eq!(ids(demo).len(), before.len() - 2);
    undo(demo.window.upcast_ref())
        .expect("“Undo”")
        .emit_clicked();
    until("the undoing", || {
        check(demo.app.results() == before.len(), "they are back")?;
        // They are the first ones, and the list was at its top.
        says(demo, &PlaceId::Home.model())
    });
    assert_eq!(ids(demo), before);

    demo.window.select_results(some());
    window_action(demo, "win.delete-selected", None);
    until("the deletion", || has_toast(demo, "2 results deleted"));
    demo.window.drop_toasts();
    until("the end of the deletion", || {
        let has_leftovers = Changes::has_leftovers(&data(demo)).expect("a look");
        check(!has_leftovers, "nothing is left of them")
    });
    assert_eq!(ids(demo).len(), before.len() - 2);
}

fn a_deletion_that_is_refused_keeps_the_selection(demo: &Demo) {
    let page = demo.window.history_page();
    let chosen = page.listed()[..1].to_vec();
    let count = demo.app.results();
    let lock = HistoryLock::acquire(&data(demo)).expect("the lock");
    demo.window.select_results(chosen.clone());
    window_action(demo, "win.delete-selected", None);
    until("the refusal", || {
        has_toast(demo, "The result could not be deleted")?;
        check(page.selected() == chosen, "it is selected again")
    });
    drop(lock);
    assert_eq!(demo.app.results(), count);
    window_action(demo, "win.cancel-selection", None);

    // While a test runs nothing is deleted, and the button says why.
    demo.act("state", Some(State::Running.id()));
    demo.wait_for_run(State::Running, PlaceId::Home);
    window_action(demo, "win.history", None);
    until("the banner of the test", || {
        says(demo, "Quick Test running on Home")
    });
    demo.window.select_results(chosen);
    until("the selection during a test", || {
        says(demo, "1 Result Selected")?;
        check(
            says(demo, "Quick Test running on Home").is_err(),
            "the banner of the test makes room for the selection",
        )
    });
    assert_eq!(
        demo.window.delete_button(),
        (false, Some(words::not_while_testing()))
    );
    window_action(demo, "win.cancel-selection", None);
}

fn a_selection_loses_what_was_deleted_elsewhere(demo: &Demo) {
    open(demo);
    let page = demo.window.history_page();
    let chosen = page.listed()[..3].to_vec();
    demo.window.select_results(chosen.clone());
    until("the selection", || says(demo, "3 Results Selected"));
    let changes = Changes::begin(&data(demo)).expect("the right to change it");
    let deleted = changes.delete(&chosen[..1]).expect("deleted");
    changes.finish(&deleted).expect("finished");
    drop(changes);
    demo.app.look_at_history();
    until("the look", || {
        says(demo, "2 Results Selected")?;
        check(page.selected() == chosen[1..], "the others are selected")
    });
    window_action(demo, "win.cancel-selection", None);
    until("the end of the selection", || says(demo, "Select"));
}

fn the_results_of_a_drive_are_shown_alone(demo: &Demo) {
    open(demo);
    demo.act("state", Some(State::Ready.id()));
    demo.act("place", Some(PlaceId::Home.id()));
    demo.wait_for_wide(State::Ready, On::Place(PlaceId::Home));
    window_action(demo, "win.drive-history", None);
    until("the results of one drive", || {
        says(demo, " of 1")?;
        says(demo, &PlaceId::Home.model())?;
        check(
            says(demo, &PlaceId::Stick.model()).is_err(),
            "no other drive is there",
        )
    });
    window_action(demo, "win.search-history", None);
    until("the search", || {
        let focus = gtk::prelude::GtkWindowExt::focus(&demo.window);
        check(
            focus.is_some_and(|focus| focus.ancestor(gtk::SearchEntry::static_type()).is_some()),
            "it has the focus",
        )
    });
}

fn nothing_comes_back_after_clearing(demo: &Demo) {
    open(demo);
    demo.window
        .select_results(demo.window.history_page().listed()[..1].to_vec());
    window_action(demo, "win.delete-selected", None);
    until("the deletion", || has_toast(demo, "Result deleted"));
    spawn(demo, |app| async move {
        app.clear_history().await.expect("it is cleared");
    });
    until("an empty history", || {
        says(demo, &words::empty().0)?;
        check(demo.app.results() == 0, "it has no results")
    });
    undo(demo.window.upcast_ref())
        .expect("“Undo”")
        .emit_clicked();
    until("an undo too late", || {
        has_toast(demo, "The history was cleared")
    });
    assert_eq!(ids(demo), []);
}
