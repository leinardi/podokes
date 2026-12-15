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

//! What the dialogs of the primary menu do on the real window: one is open at a time, the preferences change the page and
//! the history, "Clear History" asks first, and the support report is shown, saved and not made during a test.

use std::fs;

use adw::prelude::*;

use super::{
    Demo, check,
    history::{data, has_toast, ids},
    says, until, window_action,
};
use crate::{
    demo::{
        VERSION,
        capture::manifest::On,
        hardware::{Computer, PlaceId},
        scene::State,
    },
    settings::{
        FILE_SIZE, KEEP_RESULTS, KeepResults, REPEATS, SUSTAINED_MINUTES, SUSTAINED_SHARE,
        TEST_KEYS,
    },
    window::{preferences::Preferences, report_dialog::ReportDialog},
    words::{history as history_words, preferences as words, share},
};

pub(super) fn the_menu_opens_its_dialogs(demo: &Demo) {
    one_dialog_is_open_at_a_time(demo);
    a_setting_changes_the_page_at_once(demo);
    the_period_is_chosen_and_not_during_a_test(demo);
    a_report_is_saved(demo);
    a_report_waits_for_the_test(demo);
    clearing_asks_first(demo);
}

/// Puts up `state` on the desktop.
fn put_up(demo: &Demo, state: State) {
    demo.act("place", Some(PlaceId::Home.id()));
    demo.act("state", Some(state.id()));
    demo.wait_for_wide(state, On::Computer(Computer::Desktop));
}

/// The dialog of the menu, once it is open.
#[track_caller]
fn opened<D: IsA<adw::Dialog> + IsA<gtk::Widget>>(demo: &Demo) -> D {
    until("the dialog of the menu", || {
        check(
            demo.window.menu_dialog::<D>().is_some(),
            &format!("it is open, not {:?}", demo.window.visible_dialog()),
        )
    });
    demo.window.menu_dialog().expect("the dialog")
}

fn close(demo: &Demo) {
    demo.window.drop_menu_dialog();
    until("the window again", || {
        check(!demo.window.has_dialog(), "no dialog is open")
    });
}

/// The items and the keys of the menu open nothing over a dialog.
fn one_dialog_is_open_at_a_time(demo: &Demo) {
    let items = [
        (State::Preferences, "win.preferences"),
        (State::Report, "win.support-report"),
        (State::Shortcuts, "win.shortcuts"),
        (State::About, "win.about"),
    ];
    for (state, _) in items {
        put_up(demo, state);
        let open = demo.window.visible_dialog().expect("its dialog");
        for (_, item) in items {
            window_action(demo, item, None);
        }
        assert_eq!(demo.window.dialogs().n_items(), 1, "{}", state.id());
        assert_eq!(demo.window.visible_dialog(), Some(open), "{}", state.id());
    }
    close(demo);
}

/// Without a new start, and while the preferences are still open.
fn a_setting_changes_the_page_at_once(demo: &Demo) {
    demo.act("place", Some(PlaceId::Laptop.id()));
    demo.act("state", Some(State::Ready.id()));
    demo.wait_for_wide(State::Ready, On::Place(PlaceId::Laptop));
    window_action(demo, "win.preferences", None);
    let preferences: Preferences = opened(demo);
    let settings = demo.app.settings();
    settings.set_int(REPEATS, 3).expect("the setting");
    until("three repeats", || says(demo, "3 times each"));
    settings.reset(REPEATS);
    until("the usual repeats", || says(demo, "5 times each"));

    // The rows: each writes its own setting, and the page says what follows from it.
    let of_quick_test = || {
        let content = demo.window.shown().content;
        content.into_iter().find(|text| text.starts_with("About "))
    };
    let usual = (preferences.tests(), of_quick_test());
    assert_eq!(usual.0, (0, 2.0, 10.0));
    assert!(usual.1.is_some(), "the page says what a quick test writes");
    preferences.set_tests(4, 7.0, 30.0);
    until("the settings of the rows", || {
        check(settings.string(FILE_SIZE) == "4-gib", "the size is set")?;
        check(settings.int(SUSTAINED_MINUTES) == 7, "the time is set")?;
        check(settings.int(SUSTAINED_SHARE) == 30, "the share is set")?;
        says(demo, "Writes for 7 min")?;
        check(of_quick_test() != usual.1, "the quick test writes more")
    });
    preferences.press_reset();
    until("the defaults", || {
        for key in TEST_KEYS {
            check(
                settings.user_value(key).is_none(),
                &format!("{key} has its default"),
            )?;
        }
        says(demo, "Writes for 2 min")?;
        check(
            (preferences.tests(), of_quick_test()) == usual,
            "the rows and the page are as before",
        )
    });
    close(demo);
}

fn the_period_is_chosen_and_not_during_a_test(demo: &Demo) {
    put_up(demo, State::Preferences);
    let preferences: Preferences = opened(demo);
    preferences.open_history();
    let count = ids(demo).len();
    assert_eq!(preferences.kept(), (Some(KeepResults::Forever), true, true));
    let settings = demo.app.settings();
    preferences.choose(KeepResults::Year);
    until("the period", || {
        check(
            KeepResults::read(settings) == KeepResults::Year,
            "the setting is written",
        )?;
        check(
            preferences.kept() == (Some(KeepResults::Year), true, true),
            "the row shows it",
        )
    });
    // Results go at a start only.
    assert_eq!(ids(demo).len(), count);
    settings.reset(KEEP_RESULTS);

    demo.act("place", Some(PlaceId::Home.id()));
    demo.act("state", Some(State::Running.id()));
    demo.wait_for_run(State::Running, PlaceId::Home);
    window_action(demo, "win.preferences", None);
    let preferences: Preferences = opened(demo);
    until("the rows of the history during a test", || {
        let (_, chooses, clears) = preferences.kept();
        check(!chooses && !clears, "nothing can be changed")
    });
    close(demo);
}

/// Its summary is that of the demo's computer, and the file is where it was asked for.
fn a_report_is_saved(demo: &Demo) {
    put_up(demo, State::Report);
    let dialog: ReportDialog = opened(demo);
    assert_eq!(dialog.saves(), (true, None));
    let summary = dialog.open_preview();
    assert!(summary.contains(VERSION), "{summary}");
    assert!(summary.contains("Fedora Linux 44"), "{summary}");
    let path = data(demo).join("a report.tar.gz");
    let to = path.clone();
    gtk::glib::spawn_future_local(async move {
        let report = dialog.make().await.expect("a report");
        dialog.save_to(to, report).await;
    });
    until("the saved report", || {
        check(!demo.window.has_dialog(), "the dialog is closed")?;
        has_toast(demo, &share::saved("a report.tar.gz"))
    });
    let bytes = fs::read(&path).expect("the report");
    assert_eq!(bytes.get(..2), Some(&[0x1f, 0x8b][..]), "it is compressed");
    fs::remove_file(path).expect("it is removed");
}

/// Nothing is read of the computer during a test, and the summary comes when that has ended.
fn a_report_waits_for_the_test(demo: &Demo) {
    demo.act("state", Some(State::Running.id()));
    demo.wait_for_run(State::Running, PlaceId::Home);
    window_action(demo, "win.support-report", None);
    let dialog: ReportDialog = opened(demo);
    assert_eq!(
        dialog.saves(),
        (false, Some(history_words::not_while_testing()))
    );
    assert_eq!(dialog.open_preview(), "");
    demo.stage.controls.set_speed(60);
    until("the end of the test", || {
        check(!demo.app.is_testing(), "the application tests no more")?;
        check(dialog.saves() == (true, None), "the report can be saved")?;
        check(!dialog.open_preview().is_empty(), "the summary is there")
    });
    demo.stage.controls.set_speed(1);
    close(demo);
}

fn clearing_asks_first(demo: &Demo) {
    put_up(demo, State::Preferences);
    let before = ids(demo);
    assert_ne!(before, []);
    let ask = || {
        window_action(demo, "win.clear-history", None);
        let _: adw::AlertDialog = opened(demo);
        let (heading, body) = words::clear(true);
        until("the question", || {
            let shown = demo.window.shown().dialog;
            check(
                shown.contains(&heading) && shown.contains(&body),
                &format!("it asks, not {shown:?}"),
            )
        });
    };
    ask();
    demo.window.answer_clear(false);
    until("the window after “Cancel”", || {
        check(!demo.window.has_dialog(), "no dialog is open")
    });
    assert_eq!(ids(demo), before);
    ask();
    demo.window.answer_clear(true);
    until("the cleared history", || {
        has_toast(demo, &words::cleared())?;
        check(demo.app.results() == 0, "it has no results")
    });
    assert_eq!(ids(demo), []);
}
