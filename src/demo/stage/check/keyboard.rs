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

//! The keyboard alone, with keys that are pressed on the X server below the compositor: Tab reaches everything that can
//! be pressed and is neither lost nor trapped, the shortcuts of ui.md do what they say and nothing over a dialog, and
//! a test is started, watched, read, compared and shared without a pointer.

use adw::prelude::*;
use bench::event::How;
use gtk::glib;

use super::{
    Demo, check,
    desktop::{Keyboard, is_planted, pass, plants, tree},
    says, until,
};
use crate::{
    demo::{
        hardware::PlaceId,
        scene::{State, Target},
    },
    shell::Content,
};

/// Longer than the way around any page.
const MOST_STOPS: usize = 120;

/// The children of `widget`.
fn children(widget: &gtk::Widget) -> impl Iterator<Item = gtk::Widget> + use<> {
    std::iter::successors(widget.first_child(), WidgetExt::next_sibling)
}

/// The words on `widget`, or its tooltip.
fn words(widget: &gtk::Widget) -> String {
    fn collect(widget: &gtk::Widget, found: &mut Vec<String>) {
        if let Some(label) = widget.downcast_ref::<gtk::Label>() {
            found.push(label.text().into());
        }
        for child in children(widget) {
            collect(&child, found);
        }
    }
    let mut found = Vec::new();
    collect(widget, &mut found);
    found.retain(|text| !text.is_empty());
    if found.is_empty() {
        // The button in a menu button has it from there.
        let holders = std::iter::successors(Some(widget.clone()), WidgetExt::parent).take(3);
        found.extend(
            holders
                .filter_map(|widget| widget.tooltip_text())
                .map(String::from),
        );
    }
    found.join(" · ")
}

fn say(widget: &gtk::Widget) -> String {
    format!("{} “{}”", widget.type_().name(), words(widget))
}

/// Whether an ancestor of `widget` has this type.
fn is_in(widget: &gtk::Widget, holder: &str) -> bool {
    std::iter::successors(widget.parent(), WidgetExt::parent)
        .any(|parent| parent.type_().name() == holder)
}

/// What can be pressed or typed in below `widget`, on the screen.
fn pressable(widget: &gtk::Widget, found: &mut Vec<gtk::Widget>) {
    if !widget.is_mapped() || !widget.is_sensitive() || !widget.can_focus() {
        return;
    }
    let is_row = widget
        .downcast_ref::<gtk::ListBoxRow>()
        .is_some_and(gtk::ListBoxRow::is_activatable);
    let is_control = widget.is::<gtk::Button>()
        || widget.is::<gtk::CheckButton>()
        || widget.is::<gtk::Switch>()
        || widget.is::<gtk::Text>()
        || widget.is::<gtk::TextView>()
        || widget.type_().name() == "GtkListItemWidget";
    if widget.is_focusable() && (is_row || is_control) {
        found.push(widget.clone());
    }
    for child in children(widget) {
        pressable(&child, found);
    }
}

fn focus(demo: &Demo) -> Option<gtk::Widget> {
    gtk::prelude::GtkWindowExt::focus(&demo.window)
}

/// The focus, which has to be on something that is on the screen, and in the dialog while one is open.
fn focus_now(demo: &Demo) -> Result<gtk::Widget, String> {
    let widget = focus(demo).ok_or("nothing has the focus")?;
    check(
        widget.is_mapped(),
        &format!("{} has the focus, and is not shown", say(&widget)),
    )?;
    if let Some(dialog) = demo.window.visible_dialog() {
        check(
            widget.is_ancestor(&dialog) || widget == dialog,
            &format!("{} has the focus, behind the dialog", say(&widget)),
        )?;
    }
    Ok(widget)
}

/// What of libadwaita takes the focus without a name: the text of an alert or of a status page, so that it can be
/// scrolled, and the rows of the shortcuts, whose words a screen reader then reads one by one.
fn is_nameless_by_design(widget: &gtk::Widget) -> bool {
    let is_text = widget.is::<gtk::ScrolledWindow>()
        && ["AdwAlertDialog", "AdwStatusPage"]
            .iter()
            .any(|holder| is_in(widget, holder));
    widget.type_().name() == "AdwShortcutRow" || is_text
}

/// The way around a page.
struct Tour<'keys> {
    demo: &'keys Demo,
    keyboard: &'keys mut Keyboard,
    /// Every widget that had the focus.
    visited: Vec<gtk::Widget>,
    /// What is wrong.
    found: Vec<String>,
}

impl Tour<'_> {
    /// Goes around the page of the window, or the dialog over it, with Tab. With `is_thorough` it goes through the lists
    /// with the arrows too, and asks at every stop what a screen reader calls it.
    fn go(mut self, is_thorough: bool) -> Vec<String> {
        let scope = self
            .demo
            .window
            .visible_dialog()
            .map_or_else(|| self.demo.window.clone().upcast(), gtk::Widget::from);
        let mut wanted = Vec::new();
        pressable(&scope, &mut wanted);
        let mut stops: Vec<gtk::Widget> = Vec::new();
        let mut lists: Vec<String> = Vec::new();
        self.keyboard.press("Tab");
        loop {
            let widget = match focus_now(self.demo) {
                Ok(widget) => widget,
                Err(fault) => return vec![format!("after {} stops, {fault}", stops.len())],
            };
            if stops.contains(&widget) {
                // With one control there is nowhere else to go.
                if stops.last() == Some(&widget) && wanted.len() > 1 {
                    return vec![format!("the focus does not leave {}", say(&widget))];
                }
                if stops.first() != Some(&widget) {
                    let way: Vec<String> = stops.iter().map(say).collect();
                    return vec![format!(
                        "the focus comes back to {} without having been everywhere: {way:?}",
                        say(&widget)
                    )];
                }
                break;
            }
            stops.push(widget.clone());
            self.visited.push(widget.clone());
            if is_thorough && !is_nameless_by_design(&widget) {
                self.ask_name(&widget);
            }
            // Tab enters the sidebar at one row, and the arrows go through it.
            let list = ["AdwSidebar", "GtkListView"]
                .into_iter()
                .find(|list| is_in(&widget, list));
            if let Some(list) = list
                && is_thorough
                && !lists.iter().any(|known| known == list)
            {
                lists.push(list.to_owned());
                self.go_through(&widget, list);
            }
            self.keyboard.press("Tab");
        }
        let out_of_reach: Vec<String> = wanted
            .iter()
            .filter(|widget| !self.is_reached(widget, is_thorough))
            .map(|widget| format!("Tab does not reach {}", say(widget)))
            .collect();
        self.found.extend(out_of_reach);
        self.found
    }

    /// Whether the focus was on `widget`, or in it, or can go there with the arrows.
    fn is_reached(&self, widget: &gtk::Widget, is_thorough: bool) -> bool {
        // The arrows go through the toggles of a group, and through the pages of the preferences.
        let mut groups = vec!["AdwToggleGroup", "AdwViewSwitcher", "AdwInlineViewSwitcher"];
        if !is_thorough {
            groups.push("AdwSidebar");
        }
        !widget.is_mapped()
            || self.visited.iter().any(|visited| {
                visited == widget
                    || visited.is_ancestor(widget)
                    || groups
                        .iter()
                        .any(|group| is_in(widget, group) && is_in(visited, group))
            })
    }

    /// What a screen reader says when the focus comes to `widget`.
    fn ask_name(&mut self, widget: &gtk::Widget) {
        let nodes = tree();
        let named = nodes.iter().rfind(|node| node.has_focus);
        if named.is_none_or(|node| node.name.trim().is_empty()) {
            self.found.push(format!(
                "a screen reader has no name for {}, the focus is on {:?}",
                say(widget),
                named.map(|node| &node.role)
            ));
        }
    }

    /// Goes to both ends of the list of `widget` with the arrows, and back to it.
    fn go_through(&mut self, widget: &gtk::Widget, list: &str) {
        for key in ["Down", "Up"] {
            for _ in 0..MOST_STOPS {
                let before = focus(self.demo);
                self.keyboard.press(key);
                match focus_now(self.demo) {
                    // Past its end the arrows leave the list.
                    Ok(next) if !is_in(&next, list) => break,
                    Ok(next) if Some(&next) != before.as_ref() => self.visited.push(next),
                    Ok(_) => break,
                    Err(fault) => {
                        self.found.push(format!("in a list, {fault}"));
                        return;
                    }
                }
            }
            widget.grab_focus();
            pass(std::time::Duration::from_millis(50));
        }
    }
}

/// Presses Tab until something with `text` on it has the focus.
#[track_caller]
fn go_to(demo: &Demo, keyboard: &mut Keyboard, text: &str) {
    let mut passed = Vec::new();
    for _ in 0..MOST_STOPS {
        let widget =
            focus_now(demo).unwrap_or_else(|fault| panic!("on the way to “{text}”, {fault}"));
        if words(&widget).contains(text) {
            return;
        }
        passed.push(say(&widget));
        keyboard.press("Tab");
    }
    panic!("Tab does not come to “{text}”, but to {passed:?}");
}

/// Presses `key` until the row with the focus begins with `text`.
#[track_caller]
fn go_along(demo: &Demo, keyboard: &mut Keyboard, key: &str, text: &str) {
    let mut passed = Vec::new();
    for _ in 0..MOST_STOPS {
        keyboard.press(key);
        let widget =
            focus_now(demo).unwrap_or_else(|fault| panic!("on the way to “{text}”, {fault}"));
        passed.push(words(&widget));
        if words(&widget).starts_with(text) {
            return;
        }
    }
    panic!("{key} does not come to “{text}”, but to {passed:?}");
}

#[track_caller]
fn until_dialog(demo: &Demo, is_open: bool, what: &str) {
    until(what, || {
        check(
            demo.window.has_dialog() == is_open,
            if is_open {
                "a dialog is open"
            } else {
                "no dialog is open"
            },
        )
    });
    pass(std::time::Duration::from_millis(50));
    focus_now(demo).unwrap_or_else(|fault| panic!("{what}: {fault}"));
}

#[test]
#[ignore = "needs an X server and the accessibility bus: scripts/demo-check.sh runs it"]
fn everything_is_done_with_the_keyboard() {
    let demo = Demo::start();
    let mut keyboard = Keyboard::new(&demo);
    if is_planted() {
        trap_the_focus(&demo);
    }
    if plants("switch") {
        demo.put_up(State::Finished, Target::place(PlaceId::Home));
        leave_out_the_switch(demo.window.upcast_ref());
        the_view_is_switched(&demo, &mut keyboard);
    }
    nothing_is_out_of_reach(&demo, &mut keyboard);
    the_shortcuts_leave_a_dialog_alone(&demo, &mut keyboard);
    the_shortcuts_do_what_they_say(&demo, &mut keyboard);
    a_test_is_made_read_compared_and_shared(&demo, &mut keyboard);
    the_window_is_closed(demo, &mut keyboard);
}

/// The control of the switch: it can be clicked, and does not take the focus.
fn leave_out_the_switch(widget: &gtk::Widget) {
    for child in children(widget) {
        if child.type_().name() == "AdwToggleGroup" {
            child.set_can_focus(false);
        } else {
            leave_out_the_switch(&child);
        }
    }
}

/// The control of this check: "Start Quick Test" keeps the Tab key for itself.
fn trap_the_focus(demo: &Demo) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let window = demo.window.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| {
        let is_on_start = window
            .upgrade()
            .and_then(|window| gtk::prelude::GtkWindowExt::focus(&window))
            .is_some_and(|widget| words(&widget) == "Start Quick Test");
        if is_on_start && key == gtk::gdk::Key::Tab {
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    demo.window.add_controller(keys);
}

fn nothing_is_out_of_reach(demo: &Demo, keyboard: &mut Keyboard) {
    // The planted fault is on the first page.
    let count = if is_planted() { 1 } else { usize::MAX };
    let mut found = Vec::new();
    for is_narrow in [false, true] {
        demo.stage.controls.set_narrow(is_narrow);
        for state in [
            State::Ready,
            State::None,
            State::Untestable,
            State::Running,
            State::Finished,
            State::NoBaseline,
            State::FailedStart,
            State::Closing,
            State::BlocksStart,
            State::BlocksFinished,
            State::SustainedStart,
            State::SustainedDrop,
            State::History,
            State::HistorySearch,
            State::HistorySelect,
            State::HistoryResult,
            State::CompareSame,
            State::CompareBlocks,
            State::ShareQuick,
            State::ShareText,
            State::Preferences,
            State::Report,
            State::Shortcuts,
            State::About,
        ]
        .into_iter()
        .take(count)
        {
            demo.put_up(state, Target::default());
            let width = if is_narrow { "narrow" } else { "wide" };
            let tour = Tour {
                demo,
                keyboard: &mut *keyboard,
                visited: Vec::new(),
                found: Vec::new(),
            };
            for fault in tour.go(!is_narrow) {
                found.push(format!("{} ({width}): {fault}", state.id()));
            }
        }
    }
    demo.stage.controls.set_narrow(false);
    assert!(
        found.is_empty(),
        "the keyboard is not enough:\n{}",
        found.join("\n")
    );
}

/// Whether the primary menu is open.
fn has_menu(demo: &Demo) -> bool {
    let mut buttons = Vec::new();
    super::menu_buttons(demo.window.upcast_ref(), &mut buttons);
    buttons
        .iter()
        .any(|button| button.is_mapped() && button.is_primary() && button.is_active())
}

/// With a dialog open the shortcuts do nothing (ui.md, rule 6), but for the one that shares the result in it.
fn the_shortcuts_leave_a_dialog_alone(demo: &Demo, keyboard: &mut Keyboard) {
    let stick = Target::place(PlaceId::Stick);
    let is_of_history = || *demo.app.shell().content() == Content::History;
    // With a result behind the dialog that could be shared.
    demo.put_up(State::Finished, stick);
    for (chord, dialog) in [
        ("Control_L+comma", "Test File Size"),
        ("Control_L+Shift_L+slash", "Start the Quick Test"),
    ] {
        keyboard.press(chord);
        until_dialog(demo, true, chord);
        until(chord, || {
            check(
                demo.window.shown().dialog.iter().any(|text| text == dialog),
                &format!("the dialog has “{dialog}”"),
            )
        });
        // None of the others does anything now.
        let open = demo.window.visible_dialog();
        for other in [
            "Control_L+Return",
            "Control_L+h",
            "Control_L+f",
            "Control_L+comma",
            "Control_L+Shift_L+slash",
            "Control_L+o",
            "Control_L+q",
            "Shift_L+Control_L+s",
            "F10",
        ] {
            keyboard.press(other);
            assert!(!has_menu(demo), "{other} over {chord}");
            assert_eq!(demo.window.visible_dialog(), open, "{other} over {chord}");
            assert_eq!(demo.window.dialogs().n_items(), 1, "{other} over {chord}");
            assert!(!demo.app.is_testing(), "{other} over {chord}");
            assert!(!is_of_history(), "{other} over {chord}");
        }
        keyboard.press("Escape");
        until_dialog(demo, false, "Escape closes the dialog");
    }

    // The result that is open in its dialog is what is shared.
    demo.put_up(State::HistoryResult, stick);
    let result = demo.window.visible_dialog();
    keyboard.press("Shift_L+Control_L+s");
    until("Shift+Ctrl+S on an open result", || {
        let texts = demo.window.shown().dialog;
        check(
            texts.iter().any(|text| text == "Share Result"),
            "the dialog is that of a shared result",
        )
    });
    keyboard.press("Escape");
    until("the result again", || {
        check(
            demo.window.visible_dialog() == result,
            "the dialog of the result is open",
        )
    });
    keyboard.press("Escape");
    until_dialog(demo, false, "Escape closes the result");

    demo.put_up(State::Running, stick);
    keyboard.press("Control_L+comma");
    until_dialog(demo, true, "the preferences during a test");
    keyboard.press("Control_L+period");
    assert!(demo.app.can_stop_test(), "Ctrl+. over a dialog");
    keyboard.press("Escape");
    until_dialog(demo, false, "Escape closes the preferences");
    demo.put_up(State::Ready, stick);
}

/// The table of ui.md, "Keyboard and focus".
fn the_shortcuts_do_what_they_say(demo: &Demo, keyboard: &mut Keyboard) {
    let stick = Target::place(PlaceId::Stick);
    demo.put_up(State::Ready, stick);
    let is_of_history = || *demo.app.shell().content() == Content::History;

    keyboard.press("F10");
    until("F10", || check(has_menu(demo), "the main menu is open"));
    keyboard.press("Escape");
    until("Escape", || {
        check(!has_menu(demo), "the main menu is closed")
    });

    keyboard.press("Control_L+h");
    until("Ctrl+H", || check(is_of_history(), "the history is shown"));
    demo.put_up(State::Ready, stick);
    keyboard.press("Control_L+f");
    until("Ctrl+F", || {
        check(is_of_history(), "the history is shown")?;
        let widget = focus_now(demo)?;
        check(
            is_in(&widget, "GtkSearchEntry"),
            &format!("the search has the focus, not {}", say(&widget)),
        )
    });

    demo.put_up(State::Ready, stick);
    let windows = || gtk::Window::list_toplevels().len();
    let before = windows();
    keyboard.press("Control_L+o");
    until("Ctrl+O", || {
        check(windows() > before, "the file chooser is open")
    });
    pass(std::time::Duration::from_millis(300));
    keyboard.press("Escape");
    until("Escape", || {
        check(windows() == before, "the file chooser is closed")?;
        check(demo.window.is_active(), "the window has the keyboard again")
    });

    keyboard.press("Control_L+Return");
    until("Ctrl+Return", || {
        check(demo.app.is_testing(), "a test runs")?;
        check(demo.stage.player.borrow().is_some(), "a run is played")
    });
    keyboard.press("Control_L+period");
    demo.stage.controls.set_speed(60);
    until("Ctrl+.", || {
        check(!demo.app.is_testing(), "the test is stopped")?;
        let end = demo.end_of_run().and_then(|run| run.end);
        check(
            end.is_some_and(|end| end.how == How::Stopped),
            "the test has ended as one that was stopped",
        )
    });
    demo.put_up(State::Finished, stick);
    keyboard.press("Shift_L+Control_L+s");
    until_dialog(demo, true, "Shift+Ctrl+S");
    until("Shift+Ctrl+S", || {
        check(
            demo.window
                .shown()
                .dialog
                .iter()
                .any(|text| text == "Share Result"),
            "the dialog is that of a shared result",
        )
    });
    keyboard.press("Escape");
    until_dialog(demo, false, "Escape closes the dialog");
}

/// The grid and back, with the focus on the switch all the time, and the opened row as it was.
fn the_view_is_switched(demo: &Demo, keyboard: &mut Keyboard) {
    const ABOUT_GRID: &str = "Details has every repeat, and more about this drive and the test.";
    let is_on = |toggle: &str| {
        let widget = focus_now(demo)?;
        check(
            words(&widget) == toggle,
            &format!("“{toggle}” has the focus, not {}", say(&widget)),
        )
    };
    go_to(demo, keyboard, "Details");
    keyboard.press("Right");
    keyboard.press("space");
    until("the grid", || {
        says(demo, ABOUT_GRID)?;
        check(
            says(demo, "Operations per second").is_err(),
            "the table is not shown",
        )?;
        is_on("Grid")
    });
    keyboard.press("Left");
    keyboard.press("space");
    until("the details again", || {
        says(demo, "Operations per second")?;
        check(says(demo, ABOUT_GRID).is_err(), "the grid is not shown")?;
        is_on("Details")
    });
}

/// The way of a user, from the button of the page on.
fn a_test_is_made_read_compared_and_shared(demo: &Demo, keyboard: &mut Keyboard) {
    demo.put_up(State::Ready, Target::place(PlaceId::Home));
    go_to(demo, keyboard, "Start Quick Test");
    keyboard.press("Return");
    until("the test", || {
        check(demo.app.is_testing(), "a test runs")?;
        check(demo.stage.player.borrow().is_some(), "a run is played")?;
        let widget = focus_now(demo)?;
        check(
            words(&widget) == "Stop",
            &format!("“Stop” has the focus, not {}", say(&widget)),
        )
    });
    demo.stage.controls.set_speed(60);
    until("the end of the test", || {
        check(!demo.app.is_testing(), "no test runs")?;
        says(demo, "Quick Test Finished")?;
        focus_now(demo).map(drop)
    });

    // Its values, one row opened.
    go_to(demo, keyboard, "Large files, many requests at once");
    keyboard.press("space");
    until("the opened row", || says(demo, "Operations per second"));
    the_view_is_switched(demo, keyboard);

    go_to(demo, keyboard, "Share…");
    keyboard.press("Return");
    until_dialog(demo, true, "“Share Result”");
    go_to(demo, keyboard, "Image");
    keyboard.press("Right");
    keyboard.press("space");
    until("the text for forums", || {
        check(
            demo.window
                .shown()
                .dialog
                .iter()
                .any(|text| text == "Copy Text"),
            "the dialog has the text",
        )
    });
    keyboard.press("Escape");
    until_dialog(demo, false, "the result again");

    go_to(demo, keyboard, "Done");
    keyboard.press("Return");
    until("the page of the place", || {
        says(demo, "The quick test measures four ways of working")?;
        focus_now(demo).map(drop)
    });

    // A result of the history, with a note.
    go_to(demo, keyboard, "Home · Samsung");
    go_along(demo, keyboard, "Up", "History");
    keyboard.press("Return");
    until("the history", || says(demo, "newest first"));
    go_to(demo, keyboard, "Quick test · Today");
    keyboard.press("Return");
    until_dialog(demo, true, "the result");
    for _ in 0..MOST_STOPS {
        if focus(demo).is_some_and(|widget| widget.is::<gtk::Text>()) {
            break;
        }
        keyboard.press("Tab");
    }
    for key in ["n", "e", "w"] {
        keyboard.press(key);
    }
    keyboard.press("Escape");
    until_dialog(demo, false, "the history again");
    until("the note", || says(demo, "“new”"));

    // Two of them compared.
    go_to(demo, keyboard, "Select");
    keyboard.press("Return");
    until("the selection", || says(demo, "Select Results"));
    go_to(demo, keyboard, "Quick test · Today");
    keyboard.press("space");
    go_along(demo, keyboard, "Down", "Quick test · ");
    keyboard.press("space");
    until("two results", || says(demo, "2 Results Selected"));
    go_to(demo, keyboard, "Compare");
    keyboard.press("Return");
    until_dialog(demo, true, "the comparison");
    until("the comparison", || {
        check(
            demo.window
                .shown()
                .dialog
                .iter()
                .any(|text| text == "Compare Quick Tests"),
            "the dialog compares two quick tests",
        )
    });
    keyboard.press("Escape");
    until_dialog(demo, false, "the history after the comparison");

    // Another place, and the dialog before a test.
    go_to(demo, keyboard, "History · ");
    go_along(demo, keyboard, "Down", "Steam");
    keyboard.press("Return");
    until("the page of another place", || {
        says(demo, "How Fast Is This Drive?")
    });
    go_to(demo, keyboard, "Block Sizes");
    keyboard.press("Return");
    until_dialog(demo, true, "the dialog before a test");
    keyboard.press("Escape");
    until_dialog(demo, false, "the page again");
}

/// While a test runs the window asks, and without one it closes.
fn the_window_is_closed(demo: Demo, keyboard: &mut Keyboard) {
    demo.put_up(State::Running, Target::place(PlaceId::Home));
    for chord in ["Control_L+w", "Control_L+q"] {
        keyboard.press(chord);
        until_dialog(&demo, true, chord);
        keyboard.press("Return");
        until_dialog(&demo, false, "“Keep Testing”, the usual answer");
        assert!(demo.app.is_testing(), "{chord}");
    }
    demo.put_up(State::Ready, Target::place(PlaceId::Home));
    keyboard.press("Control_L+q");
    until("the window closed", || {
        check(demo.app.window().is_none(), "there is no window")
    });
    demo.end();
}
