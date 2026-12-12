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

//! What a result has beside its values, in its dialog and on the page of the test (ui.md, "Result dialog" and
//! "Baselines"): its note, its mark, and its menu.

use std::{fs, time::Duration};

use adw::prelude::*;
use bench::{
    file::RunId,
    lock::HistoryLock,
    record::{Changes, Marks},
    test::{FileSize, FileSizeSetting, Kind},
};

use super::{
    Demo, check,
    history::{data, has_toast, ids, open, spawn},
    says, until, window_action,
};
use crate::{
    demo::{capture::manifest::On, hardware::PlaceId, scene::State},
    shell::Content,
    window::Window,
    words::{comparison, history as words},
};

pub(super) fn what_a_result_has_is_changed(demo: &Demo) {
    a_note_is_written_while_it_is_typed(demo);
    a_draft_is_lost_only_when_the_user_says_so(demo);
    a_note_that_fails_at_once_is_asked_about_once(demo);
    a_result_that_is_deleted_elsewhere_closes_unless_it_has_a_draft(demo);
    a_test_runs_again_from_its_result(demo);
    a_mark_is_the_same_from_the_page_and_from_the_dialog(demo);
    a_result_is_deleted_from_its_menu(demo);
    // It closes the window, so it is the last.
    the_window_closes_with_its_note_written(demo);
}

/// The result of the history that `is_it`, listed or not.
pub(super) fn find(demo: &Demo, is_it: impl Fn(Kind, &str, &str) -> bool) -> RunId {
    let found = ids(demo).into_iter().find(|id| {
        let (kind, place) = demo.app.kind_and_place(id).expect("it is there");
        let beside = demo.app.beside(id).expect("it is there");
        is_it(kind, &place, &beside.note)
    });
    found.expect("the result")
}

/// Opens the result `id`.
pub(super) fn show(demo: &Demo, id: &RunId) {
    let (window, shown) = (demo.window.clone(), id.clone());
    spawn(demo, |_| async move { window.show_result(shown).await });
    until("the result", || {
        let dialog = demo.window.open_result();
        check(
            dialog.is_some_and(|dialog| dialog.id().as_ref() == Some(id) && dialog.is_mapped()),
            "its dialog is open",
        )
    });
}

pub(super) fn dialog_action(demo: &Demo, name: &str) {
    let dialog = demo.window.open_result().expect("the dialog");
    WidgetExt::activate_action(&dialog, name, None).expect("the action");
}

pub(super) fn is_closed(window: &Window) -> Result<(), String> {
    check(!window.has_dialog(), "no dialog is open")
}

pub(super) fn says_in_dialog(demo: &Demo, text: &str) -> Result<(), String> {
    let shown = demo.window.shown().dialog;
    check(
        shown.iter().any(|label| label.contains(text)),
        &format!("the dialog says “{text}”, not {shown:?}"),
    )
}

fn note(demo: &Demo, id: &RunId) -> Option<String> {
    let marks = Marks::read(&data(demo)).expect("the notes")?;
    marks.note(id).map(str::to_owned)
}

fn type_note(demo: &Demo, text: &str) {
    demo.window
        .open_result()
        .expect("the dialog")
        .type_note(text);
}

/// Waits for "The Note Is Not Saved", behind which the text stays.
fn wait_for_question(demo: &Demo, text: &str) {
    until("the question about the note", || {
        says_in_dialog(demo, "The Note Is Not Saved")
    });
    let dialog = demo.window.open_result().expect("the dialog");
    assert_eq!(dialog.note().1, text);
}

fn answer(demo: &Demo, response: &str) {
    let dialog = demo.window.open_result().expect("the dialog");
    assert!(dialog.answer_question(response), "the question is open");
}

fn a_note_is_written_while_it_is_typed(demo: &Demo) {
    open(demo);
    let id = demo.window.history_page().listed()[0].clone();
    show(demo, &id);
    let menu = demo.window.open_result().expect("the dialog").menu();
    type_note(demo, "On the front port");
    until("the note", || {
        check(
            note(demo, &id).as_deref() == Some("On the front port"),
            "it is in the file",
        )?;
        // It is the title of the answer then.
        says_in_dialog(demo, "“On the front port”")
    });
    // An open menu stays open, since it is not made again.
    assert!(menu.is_some());
    assert_eq!(demo.window.open_result().expect("the dialog").menu(), menu);
    // What was typed last is written before the dialog is gone.
    type_note(demo, "On the back port");
    demo.window.open_result().expect("the dialog").close();
    until("the dialog that closes", || is_closed(&demo.window));
    assert_eq!(note(demo, &id).as_deref(), Some("On the back port"));
    until("the history with the note", || {
        says(demo, "“On the back port”")
    });
    show(demo, &id);
    type_note(demo, "");
    until("no note", || check(note(demo, &id).is_none(), "it is gone"));
    demo.window.open_result().expect("the dialog").close();
    until("the dialog that closes", || is_closed(&demo.window));
}

fn a_draft_is_lost_only_when_the_user_says_so(demo: &Demo) {
    let id = demo.window.history_page().listed()[0].clone();
    show(demo, &id);
    let lock = HistoryLock::acquire(&data(demo)).expect("the lock");
    type_note(demo, "A draft");
    demo.window.open_result().expect("the dialog").close();
    wait_for_question(demo, "A draft");
    answer(demo, "keep");
    until("the note that is typed on", || {
        let (title, text, can_type) = demo.window.open_result().expect("the dialog").note();
        check(
            (title.as_str(), text.as_str(), can_type) == ("Note", "A draft", true),
            "the field can be typed in",
        )
    });
    // Nor does the application quit, as any shortcut waits for a dialog (ui.md, rule 6).
    demo.app.activate_action("quit", None);
    super::frames(demo, Duration::from_millis(300), || {});
    assert!(demo.window.is_visible());
    let dialog = demo.window.open_result().expect("the dialog");
    assert_eq!(dialog.note().1, "A draft");
    // The window does not close over it either.
    demo.window.close();
    wait_for_question(demo, "A draft");
    answer(demo, "keep");
    assert!(demo.window.is_visible());
    demo.window.open_result().expect("the dialog").close();
    wait_for_question(demo, "A draft");
    assert_eq!(note(demo, &id), None);
    drop(lock);
    answer(demo, "again");
    until("the note at the second try", || is_closed(&demo.window));
    assert_eq!(note(demo, &id).as_deref(), Some("A draft"));

    let lock = HistoryLock::acquire(&data(demo)).expect("the lock");
    show(demo, &id);
    type_note(demo, "Another draft");
    demo.window.open_result().expect("the dialog").close();
    wait_for_question(demo, "Another draft");
    answer(demo, "discard");
    until("the draft that is given up", || is_closed(&demo.window));
    drop(lock);
    assert_eq!(note(demo, &id).as_deref(), Some("A draft"));
}

/// Closed right after a key, with a history that refuses at once: the user is asked once, and the answer counts.
fn a_note_that_fails_at_once_is_asked_about_once(demo: &Demo) {
    let id = demo.window.history_page().listed()[0].clone();
    let file = data(demo).join("history.json");
    let marks = fs::read(&file).expect("the marks");
    show(demo, &id);
    type_note(demo, "A last draft");
    fs::write(&file, "{").expect("it is damaged");
    demo.window.open_result().expect("the dialog").close();
    wait_for_question(demo, "A last draft");
    // Longer than nothing is typed before a note is written by itself.
    super::frames(demo, Duration::from_millis(900), || {});
    let questions = demo.window.dialogs().n_items();
    assert_eq!(questions, 2, "the result and one question");
    answer(demo, "discard");
    until("the draft that is given up", || is_closed(&demo.window));
    fs::write(&file, marks).expect("it is whole again");
    demo.app.look_at_history();
    until("the notes again", || says(demo, "“A draft”"));
}

fn a_result_that_is_deleted_elsewhere_closes_unless_it_has_a_draft(demo: &Demo) {
    let ids = demo.window.history_page().listed()[..2].to_vec();
    let delete = |id: &RunId| {
        let changes = Changes::begin(&data(demo)).expect("the right to change it");
        let deleted = changes.delete(std::slice::from_ref(id)).expect("deleted");
        changes.finish(&deleted).expect("finished");
    };
    show(demo, &ids[0]);
    delete(&ids[0]);
    demo.app.look_at_history();
    until("the result that is gone", || {
        is_closed(&demo.window)?;
        has_toast(demo, &words::was_deleted())
    });
    demo.window.drop_toasts();

    show(demo, &ids[1]);
    delete(&ids[1]);
    type_note(demo, "A draft");
    demo.app.look_at_history();
    until("the draft of a result that is gone", || {
        says_in_dialog(demo, "Its note can still be copied.")
    });
    let (_, text, can_type) = demo.window.open_result().expect("the dialog").note();
    assert_eq!((text.as_str(), can_type), ("A draft", false));
    demo.window.open_result().expect("the dialog").close();
    wait_for_question(demo, "A draft");
    answer(demo, "discard");
    until("the draft that is given up", || is_closed(&demo.window));
}

fn a_test_runs_again_from_its_result(demo: &Demo) {
    open(demo);
    let id = find(demo, |_, _, note| note == "With a 1 GB test file");
    show(demo, &id);
    dialog_action(demo, "result.run-again");
    until("the test that runs again", || {
        is_closed(&demo.window)?;
        check(demo.app.is_testing(), "the application tests")?;
        check(demo.stage.player.borrow().is_some(), "a run is played")?;
        says(demo, "KINGSTON · DataTraveler 2.0")
    });
    // As it was, and not as the settings are now.
    let Kind::Quick(quick) = demo.stage.test.get().kind else {
        panic!("it is a quick test");
    };
    assert_eq!(quick.file_size, FileSizeSetting::Fixed(FileSize::Gib1));

    // The amount of a sustained write may be too much for today, so the user is asked.
    open(demo);
    let id = find(demo, |kind, place, _| {
        matches!(kind, Kind::SustainedWrite(_)) && place == "Steam"
    });
    show(demo, &id);
    dialog_action(demo, "result.run-again");
    until("the dialog before a sustained write", || {
        says_in_dialog(demo, "Amount, at Most")
    });
    assert!(!demo.app.is_testing());
    assert_eq!(demo.window.shown().highlighted, ["Steam"]);
    demo.window.drop_start();
    until("no dialog", || is_closed(&demo.window));
}

fn a_mark_is_the_same_from_the_page_and_from_the_dialog(demo: &Demo) {
    let on = On::Place(PlaceId::SataSsd);
    demo.act("place", Some(PlaceId::SataSsd.id()));
    demo.act("state", Some(State::NoBaseline.id()));
    demo.wait_for_wide(State::NoBaseline, on);
    let id = demo.app.shown_record().expect("the record of the test");
    let marks = || fs::read(data(demo).join("history.json")).expect("the marks");
    let is_baseline = |is_expected: bool| {
        let marks = Marks::read(&data(demo)).expect("the marks");
        check(
            marks.is_some_and(|marks| marks.is_baseline(&id)) == is_expected,
            "the file has the mark, or has not",
        )
    };
    window_action(demo, "win.mark-baseline", None);
    until("the mark of the page", || {
        is_baseline(true)?;
        has_toast(
            demo,
            &format!(
                "Marked as the quick test baseline of {}",
                PlaceId::SataSsd.name()
            ),
        )?;
        says(demo, " · Baseline")?;
        check(
            says(demo, "Mark as Baseline").is_err(),
            "it is offered no more",
        )
    });
    let from_page = marks();
    window_action(demo, "win.history", None);
    show(demo, &id);
    dialog_action(demo, "result.remove-baseline");
    until("the mark that is removed", || {
        is_baseline(false)?;
        says_in_dialog(demo, &comparison::unmarked())?;
        says_in_dialog(demo, "Mark as Baseline")
    });
    assert_ne!(marks(), from_page);
    dialog_action(demo, "result.mark-baseline");
    until("the mark of the dialog", || {
        is_baseline(true)?;
        says_in_dialog(demo, " · Baseline")
    });
    assert_eq!(marks(), from_page);
    demo.window.drop_result();
    until("no dialog", || is_closed(&demo.window));
}

fn a_result_is_deleted_from_its_menu(demo: &Demo) {
    open(demo);
    let (count, id) = (
        demo.app.results(),
        demo.window.history_page().listed()[0].clone(),
    );
    // A dialog that moves away is still there while the result goes, and does not take that for a deletion elsewhere.
    let settings = gtk::Settings::default().expect("the settings");
    settings.set_gtk_enable_animations(true);
    show(demo, &id);
    super::frames(demo, Duration::from_millis(500), || {});
    type_note(demo, "Written before it goes");
    dialog_action(demo, "result.delete");
    until("the deletion", || {
        assert_eq!(has_toast(demo, &words::was_deleted()).ok(), None);
        is_closed(&demo.window)?;
        has_toast(demo, &words::deleted(1))?;
        check(demo.app.results() == count - 1, "it is gone")
    });
    settings.set_gtk_enable_animations(false);
    super::history::undo(demo.window.upcast_ref())
        .expect("“Undo”")
        .emit_clicked();
    until("the undoing", || {
        check(demo.app.results() == count, "it is back")
    });
    assert_eq!(note(demo, &id).as_deref(), Some("Written before it goes"));
}

fn the_window_closes_with_its_note_written(demo: &Demo) {
    open(demo);
    assert_eq!(*demo.app.shell().content(), Content::History);
    let id = demo.window.history_page().listed()[0].clone();
    show(demo, &id);
    type_note(demo, "The last one");
    // With a dialog open the window closes that alone, once the note is written.
    demo.window.close();
    until("the dialog that closes", || is_closed(&demo.window));
    assert_eq!(note(demo, &id).as_deref(), Some("The last one"));
    assert!(demo.window.is_visible());
    until("the window that closes", || {
        // The dialog may still be on its way out.
        demo.window.close();
        check(!demo.window.is_visible(), "it is closed")
    });
    assert_eq!(note(demo, &id).as_deref(), Some("The last one"));
}
