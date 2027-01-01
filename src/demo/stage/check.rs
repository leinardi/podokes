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

//
// From src/demo/check.rs of Cautes at f5f54ab, adapted.

//! The check of the demo on the real application and window, by the actions of its menu. It needs a display,
//! the compiled schema and the resource bundle: `scripts/demo-check.sh` (`make demo-check`) runs it on a
//! private headless weston, and `cargo test` leaves it out.

use std::{cell::Cell, env, ffi::OsStr, rc::Rc, time::Duration};

use adw::prelude::*;
use bench::{
    analysis::Warning,
    event::{Failure, How},
    record::Runs,
    state::{RunState, Value},
    verify::Trust,
};
use gtk::{gio, glib};

use super::{
    super::{
        capture::{
            manifest::{On, Shot, Style, Width},
            pin_look, shows,
        },
        scene::Page,
        session,
    },
    Computer, PlaceId, Player, Stage, State, Target, usual_test,
};
use crate::{
    application::Application, settings::READING_ONLY, shell::Content, window::Window,
    words::place as sentences,
};

mod comparison;
mod desktop;
mod grid;
mod history;
mod keyboard;
mod layout;
mod menu;
mod reader;
mod results;
mod sharing;

/// Names the resource bundle of the build.
const RESOURCES: &str = "PODOKES_TEST_RESOURCES";
/// When it is set, the check opens another page than the one it looks for, and has to fail.
const PLANTED: &str = "PODOKES_DEMO_CHECK_PLANTED";
/// How long the application gets for what it is asked.
const PATIENCE: Duration = Duration::from_secs(10);

/// Lets the application run until `condition` holds, and fails with what it says is missing.
#[track_caller]
fn until(what: &str, condition: impl Fn() -> Result<(), String>) {
    let context = glib::MainContext::default();
    let is_late = Rc::new(Cell::new(false));
    let late = Rc::clone(&is_late);
    let patience = glib::timeout_add_local_once(PATIENCE, move || late.set(true));
    // Wakes the loop, whatever else happens in it.
    let pulse = glib::timeout_add_local(Duration::from_millis(10), || glib::ControlFlow::Continue);
    while let Err(missing) = condition() {
        assert!(!is_late.get(), "{what}: not met: {missing}");
        context.iteration(true);
    }
    pulse.remove();
    if !is_late.get() {
        patience.remove();
    }
}

/// The page of `state` on `target`.
fn target_page(state: State, target: Target) -> Page {
    state.scene(target).page
}

fn check(holds: bool, condition: &str) -> Result<(), String> {
    if holds {
        Ok(())
    } else {
        Err(condition.to_owned())
    }
}

/// The application, its window and its demo.
struct Demo {
    app: Application,
    window: Window,
    stage: Rc<Stage>,
}

impl Demo {
    /// The application, as `podokes demo --state window` starts it.
    fn start() -> Self {
        let resources = env::var_os(RESOURCES).expect("the resource bundle is named");
        gio::resources_register(&gio::Resource::load(resources).expect("the bundle loads"));
        let backend = env::var_os("GSETTINGS_BACKEND");
        let args = ["demo", "--state", "window"].map(str::to_owned);
        let session = session(&args, true, backend.as_deref())
            .expect("the demo is asked for")
            .expect("a demo");
        let app = Application::demo(session);
        // Runs its start: GTK, the actions and the demo.
        app.register(None::<&gio::Cancellable>)
            .expect("the application registers");
        pin_look();
        let window = Window::new(&app);
        window.present();
        let stage = Rc::clone(app.stage().expect("the demo"));
        let demo = Self { app, window, stage };
        demo.wait_for_wide(State::Window, On::Computer(Computer::Desktop));
        demo
    }

    /// Ends it, and with it its files.
    fn end(self) {
        let directory = self.stage.session.directory.clone();
        self.window.destroy();
        self.stage.end();
        assert!(!directory.exists(), "the files of the demo are removed");
    }

    /// Puts `state` up, on the place that it is shown on when `asked` is asked for, and gives that.
    fn put_up(&self, state: State, asked: Target) -> Target {
        let target = state.target(asked);
        self.stage.choose(state, target);
        // The time of a run stands still, so that what is looked at stays the same.
        self.stage.controls.set_speed(0);
        until(&format!("{} is put up", state.id()), || {
            check(
                self.stage.shown() == Some((state, target)),
                "the demo has put up the state on its place",
            )?;
            let has_dialog = matches!(state, State::Closing)
                || matches!(
                    target_page(state, target),
                    Page::Result
                        | Page::Compare(_)
                        | Page::ShareTest(_)
                        | Page::ShareNewest(_)
                        | Page::Before(_)
                        | Page::Menu(_)
                );
            check(
                self.window.has_dialog() == has_dialog,
                "the dialog of the state is open, or none",
            )
        });
        desktop::pass(Duration::from_millis(100));
        target
    }

    /// Adds `widget` to the header bar of the content, as a fault that a check has to find.
    fn add_to_header(&self, widget: &impl IsA<gtk::Widget>) {
        fn bar(widget: &gtk::Widget) -> Option<adw::HeaderBar> {
            if !widget.is_mapped() {
                return None;
            }
            if let Some(bar) = widget.downcast_ref::<adw::HeaderBar>() {
                return Some(bar.clone());
            }
            let mut child = widget.last_child();
            while let Some(widget) = child {
                if let Some(bar) = bar(&widget) {
                    return Some(bar);
                }
                child = widget.prev_sibling();
            }
            None
        }
        bar(self.window.upcast_ref())
            .expect("a header bar")
            .pack_start(widget);
    }

    fn act(&self, control: &str, value: Option<&str>) {
        let value = value.map(ToVariant::to_variant);
        self.app
            .activate_action(&format!("demo-{control}"), value.as_ref());
    }

    fn wait_for(&self, state: State, on: On, width: Width, style: Style) {
        let shot = Shot {
            state,
            on,
            width,
            style,
        };
        until(&shot.name(), || {
            check(
                self.stage.shown() == Some((state, shot.target())),
                "the demo has put up the state on its place",
            )?;
            check(
                self.window.width() == width.size().0,
                "the window has the width",
            )?;
            check(
                adw::StyleManager::default().is_dark() == (style == Style::Dark),
                "the window has the style",
            )?;
            shows(shot, &self.window.shown()).map_err(str::to_owned)
        });
    }

    fn wait_for_wide(&self, state: State, on: On) {
        self.wait_for(state, on, Width::Wide, Style::Light);
    }

    fn records(&self) -> usize {
        Runs::new(&self.stage.session.paths().data)
            .list()
            .expect("the records are listed")
            .len()
    }

    /// The run that is played, as it would end if nothing else happened.
    fn end_of_run(&self) -> Option<RunState> {
        let mut player: Player = self.stage.player.borrow().clone()?;
        player.finish();
        Some(player.state().clone())
    }

    /// Waits for the run of `state` on `place`.
    fn wait_for_run(&self, state: State, place: PlaceId) {
        until(&format!("{} on {}", state.id(), place.id()), || {
            check(
                self.stage
                    .shown()
                    .is_some_and(|(shown, target)| shown == state && target.place == Some(place)),
                "the demo has put up the state on its place",
            )?;
            check(self.app.is_testing(), "the application tests")?;
            check(self.stage.player.borrow().is_some(), "a run is played")
        });
    }
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_demo_shows_what_its_menu_says() {
    let demo = Demo::start();

    the_menu_begins_with_the_demo(&demo.window);
    a_wrong_page_is_found_out(&demo);
    a_computer_has_its_own_places_and_history(&demo);
    the_window_gets_narrow_and_dark(&demo);
    one_test_runs_at_a_time(&demo);
    a_run_follows_the_controls(&demo);
    a_test_is_started_from_the_page(&demo);
    a_test_that_does_not_start_says_why(&demo);
    the_desktop_is_told_of_an_end_that_nobody_sees(&demo);
    nothing_moves_by_itself_during_a_test(&demo);
    the_graph_is_drawn_for_a_measurement_and_nothing_else(&demo);
    the_dialog_before_a_test_warns_of_its_own_drive(&demo);
    the_page_follows_the_settings_and_the_computer(&demo);
    every_result_of_the_history_opens(&demo);
    history::the_history_is_changed(&demo);
    comparison::results_are_compared(&demo);
    sharing::results_are_shared(&demo);
    menu::the_menu_opens_its_dialogs(&demo);
    // It closes the window.
    results::what_a_result_has_is_changed(&demo);

    demo.end();
}

/// The menu buttons below `widget`.
fn menu_buttons(widget: &gtk::Widget, found: &mut Vec<gtk::MenuButton>) {
    if let Some(button) = widget.downcast_ref::<gtk::MenuButton>() {
        found.push(button.clone());
        return;
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        menu_buttons(&widget, found);
        child = widget.next_sibling();
    }
}

fn the_menu_begins_with_the_demo(window: &Window) {
    let mut buttons = Vec::new();
    menu_buttons(window.upcast_ref(), &mut buttons);
    // The page of a place has a menu of its own.
    buttons.retain(|button| button.icon_name().as_deref() == Some("open-menu-symbolic"));
    assert!(!buttons.is_empty(), "there is a menu");
    for button in buttons {
        let menu = button.menu_model().expect("the button has a menu");
        let title: Option<String> = menu
            .item_attribute_value(0, gio::MENU_ATTRIBUTE_LABEL, None)
            .and_then(|label| label.get());
        assert_eq!(title.as_deref(), Some("Demo"));
        let section = menu
            .item_link(0, gio::MENU_LINK_SECTION)
            .expect("it is a section");
        assert!(section.n_items() > 0);
    }
}

/// The control of this check: with another page planted over the one of the state, it ends here.
fn a_wrong_page_is_found_out(demo: &Demo) {
    let on = On::Place(PlaceId::Stick);
    demo.act("place", Some(PlaceId::Stick.id()));
    demo.act("state", Some(State::Gone.id()));
    demo.wait_for_wide(State::Gone, on);
    if env::var_os(PLANTED).as_deref() == Some(OsStr::new("1")) {
        WidgetExt::activate_action(&demo.window, "win.history", None).expect("the history");
    }
    demo.wait_for_wide(State::Gone, on);
}

fn a_computer_has_its_own_places_and_history(demo: &Demo) {
    demo.act("place", Some(PlaceId::Laptop.id()));
    demo.act("state", Some(State::Window.id()));
    demo.wait_for_wide(State::Window, On::Computer(Computer::Laptop));
    assert_eq!(demo.records(), 5);
    demo.act("state", Some(State::None.id()));
    demo.wait_for_wide(State::None, On::Computer(Computer::None));
    assert_eq!(demo.records(), 0);
    // Faster than any of them is there: the last one counts.
    for place in [PlaceId::Home, PlaceId::Laptop, PlaceId::Home] {
        demo.act("place", Some(place.id()));
    }
    demo.act("state", Some(State::Window.id()));
    demo.wait_for_wide(State::Window, On::Computer(Computer::Desktop));
    assert_eq!(demo.records(), 17);
}

fn the_window_gets_narrow_and_dark(demo: &Demo) {
    let on = On::Place(PlaceId::GFull);
    demo.act("state", Some(State::Untestable.id()));
    demo.wait_for_wide(State::Untestable, on);
    demo.act("narrow", None);
    demo.wait_for(State::Untestable, on, Width::Narrow, Style::Light);
    demo.act("style", Some(Style::Dark.id()));
    demo.wait_for(State::Untestable, on, Width::Narrow, Style::Dark);
    demo.act("narrow", None);
    demo.act("style", Some(Style::Light.id()));
    demo.wait_for_wide(State::Untestable, on);
}

fn one_test_runs_at_a_time(demo: &Demo) {
    demo.act("place", Some(PlaceId::Home.id()));
    demo.act("state", Some(State::Running.id()));
    demo.wait_for_run(State::Running, PlaceId::Home);
    // Another test takes its place, after the one before was given back with what it held.
    demo.stage
        .choose(State::WritingFile, Target::place(PlaceId::SataSsd));
    assert!(!demo.app.is_testing(), "the test before is over");
    assert!(demo.stage.player.borrow().is_none(), "and its run");
    demo.wait_for_run(State::WritingFile, PlaceId::SataSsd);
    demo.act("state", Some(State::Stopping.id()));
    demo.wait_for_run(State::Stopping, PlaceId::SataSsd);
    demo.stage.controls.set_speed(60);
    until("the test that is stopped", || {
        check(!demo.app.is_testing(), "the application tests no more")
    });
    let how = demo.end_of_run().and_then(|run| run.end).map(|end| end.how);
    assert_eq!(how, Some(How::Stopped));
    demo.stage.controls.set_speed(1);

    // Closing asks first, and another state takes the question away with its test.
    demo.act("state", Some(State::Closing.id()));
    demo.wait_for_run(State::Closing, PlaceId::SataSsd);
    until("the question of closing", || {
        check(demo.window.has_dialog(), "a dialog is open")
    });
    demo.act("state", Some(State::None.id()));
    demo.wait_for_wide(State::None, On::Computer(Computer::None));
    until("the state after the question", || {
        check(!demo.window.has_dialog(), "no dialog is open")?;
        check(!demo.app.is_testing(), "the application does not test")
    });
}

/// The switches "Shared" and "Memory" and the plug change the run that is played.
fn a_run_follows_the_controls(demo: &Demo) {
    let is_from_memory = |value: &Value| {
        value
            .repeats
            .iter()
            .any(|repeat| repeat.check.trust == Trust::NotFromDrive)
    };
    let ends_with = |what: &str, is_it: &dyn Fn(&RunState) -> bool| {
        until(what, || {
            check(
                demo.end_of_run().is_some_and(|run| is_it(&run)),
                "the run follows the control",
            )
        });
    };
    demo.act("place", Some(PlaceId::Stick.id()));
    demo.act("state", Some(State::Running.id()));
    demo.wait_for_run(State::Running, PlaceId::Stick);
    ends_with("a run as usual", &|run| {
        !run.values
            .iter()
            .any(|value| value.has_other_activity() || is_from_memory(value))
    });
    demo.act("shared", None);
    ends_with("a drive that others use", &|run| {
        run.values.iter().any(Value::has_other_activity)
    });
    demo.act("shared", None);
    demo.act("memory", None);
    ends_with("reads from memory", &|run| {
        run.values.iter().any(is_from_memory)
    });

    demo.act("plugged-d", None);
    until("the test of a drive that is unplugged", || {
        check(!demo.app.is_testing(), "the application tests no more")
    });
    let how = demo.end_of_run().and_then(|run| run.end).map(|end| end.how);
    assert_eq!(how, Some(How::Failed(Failure::Unplugged)));

    // The state in which the memory answered from the start.
    demo.act("state", Some(State::NotFromDrive.id()));
    until("values not from the drive", || {
        check(
            demo.stage
                .shown()
                .is_some_and(|(state, _)| state == State::NotFromDrive),
            "the demo has put up the state",
        )
    });
    ends_with("values not from the drive", &|run| {
        run.values.iter().any(is_from_memory)
    });
}

/// Whether the page says `text`.
fn says(demo: &Demo, text: &str) -> Result<(), String> {
    check(
        demo.window
            .shown()
            .content
            .iter()
            .any(|label| label.contains(text)),
        &format!("the page says “{text}”"),
    )
}

fn window_action(demo: &Demo, name: &str, target: Option<&str>) {
    let target = target.map(ToVariant::to_variant);
    WidgetExt::activate_action(&demo.window, name, target.as_ref()).expect("the action");
}

/// The button, the menu beside it and the pages of the other places while a test runs.
fn a_test_is_started_from_the_page(demo: &Demo) {
    demo.act("place", Some(PlaceId::Stick.id()));
    demo.act("state", Some(State::Ready.id()));
    let on = On::Place(PlaceId::Stick);
    demo.wait_for_wide(State::Ready, on);
    window_action(demo, "win.run-only", Some("small-one"));
    until("the test of one workload", || {
        check(demo.app.is_testing(), "the application tests")?;
        check(demo.stage.player.borrow().is_some(), "a run is played")?;
        says(demo, "Quick Test, One Workload")?;
        says(demo, "Round 1 of 5: ")
    });
    let run = demo.end_of_run().expect("the run");
    assert_eq!(run.values.len(), 2, "one workload, read and written");
    let home = demo
        .app
        .shell()
        .seen()
        .entries
        .iter()
        .find(|entry| PlaceId::Home.is(entry))
        .map(|entry| entry.key.clone())
        .expect("the home");
    demo.app.shell_mut(|shell| shell.select(&home));
    demo.window.refresh();
    until("the page of another place", || {
        says(demo, "Another test is running, on KINGSTON.")?;
        says(demo, "Quick Test, One Workload running on KINGSTON")
    });
    // Nothing starts beside it.
    demo.app.start_test(usual_test());
    assert_ne!(*demo.app.shell().content(), Content::Test);
    window_action(demo, "win.show-test", None);
    until("the test again", || {
        says(demo, "Round ")?;
        check(
            says(demo, "running on KINGSTON").is_err(),
            "there is no banner beside the test itself",
        )
    });
    demo.stage.controls.set_speed(60);
    until("the end of the test", || {
        check(!demo.app.is_testing(), "the application tests no more")?;
        says(demo, "Quick Test Finished")?;
        says(
            demo,
            "Small pieces, one request at a time: starting programs",
        )
    });
    demo.stage.controls.set_speed(1);
    a_row_opens_and_gives_its_commands(demo);
    window_action(demo, "win.leave-test", None);
    until("the page of the place", || {
        says(demo, "The quick test measures four ways of working")
    });
}

/// The first row, which is not of the workload that was tested, and the last one, which is.
fn a_row_opens_and_gives_its_commands(demo: &Demo) {
    let is_open = || says(demo, "Operations per second");
    assert!(is_open().is_err(), "every row is closed");
    demo.window.press_row(0);
    until("the opened row", is_open);
    assert!(says(demo, "Copy Commands").is_err(), "it was not measured");
    demo.window.press_row(0);
    demo.window.press_row(3);
    until("the row that was measured", || {
        says(demo, "Copy Commands")?;
        says(demo, "fio, on /")
    });
    demo.window.press_copy(3);
    until("the toast", || {
        check(
            demo.window
                .shown()
                .toasts
                .contains(&"Reading and writing commands copied".to_owned()),
            "the toast says what was copied",
        )
    });
    let clipboard = WidgetExt::display(&demo.window).clipboard();
    let copied: String = clipboard
        .content()
        .and_then(|content| content.value(glib::Type::STRING).ok())
        .and_then(|value| value.get().ok())
        .expect("a text");
    assert_eq!(copied.matches("fio --name=podokes").count(), 2, "{copied}");
}

fn a_test_that_does_not_start_says_why(demo: &Demo) {
    demo.act("start-fails", None);
    window_action(demo, "win.start-test", None);
    until("the reason", || {
        check(!demo.app.is_testing(), "the application does not test")?;
        says(demo, "The Test Could Not Start")?;
        says(demo, "Podokes could not find fio")
    });
    demo.act("start-fails", None);
    window_action(demo, "win.run-again", None);
    until("a test after it", || {
        check(demo.app.is_testing(), "the application tests")?;
        check(demo.stage.player.borrow().is_some(), "a run is played")?;
        check(
            says(demo, "Podokes could not find fio").is_err(),
            "the reason is gone",
        )
    });
}

/// The test that runs ends once with the window in front, and once without.
fn the_desktop_is_told_of_an_end_that_nobody_sees(demo: &Demo) {
    let end = || {
        demo.stage.controls.set_speed(60);
        until("the end of the test", || {
            check(!demo.app.is_testing(), "the application tests no more")
        });
        demo.stage.controls.set_speed(1);
    };
    end();
    assert_eq!(demo.app.notification(), None);
    window_action(demo, "win.leave-test", None);
    demo.act("front", None);
    window_action(demo, "win.start-test", None);
    until("a run", || {
        check(demo.stage.player.borrow().is_some(), "a run is played")
    });
    window_action(demo, "win.history", None);
    end();
    let told = demo.app.notification().expect("a notification");
    assert_eq!(told.title, "Quick Test Finished");
    assert!(
        told.body.starts_with("KINGSTON on DataTraveler 2.0: "),
        "{}",
        told.body
    );
    // A click on it shows the result.
    demo.app.activate_action("show-test", None);
    until("the result", || says(demo, "Quick Test Finished"));
    demo.act("front", None);
    window_action(demo, "win.leave-test", None);
}

/// How often the window is drawn in `time`, in which `act` happens a hundred times a second.
fn frames(demo: &Demo, time: Duration, act: impl Fn()) -> u32 {
    let clock = demo.window.frame_clock().expect("the window is drawn");
    let count = Rc::new(Cell::new(0));
    let counted = Rc::clone(&count);
    let handler = clock.connect_after_paint(move |_| counted.set(counted.get() + 1));
    let is_over = Rc::new(Cell::new(false));
    let over = Rc::clone(&is_over);
    glib::timeout_add_local_once(time, move || over.set(true));
    let is_due = Rc::new(Cell::new(false));
    let due = Rc::clone(&is_due);
    let pulse = glib::timeout_add_local(Duration::from_millis(10), move || {
        due.set(true);
        glib::ControlFlow::Continue
    });
    while !is_over.get() {
        glib::MainContext::default().iteration(true);
        if is_due.replace(false) {
            act();
        }
    }
    pulse.remove();
    clock.disconnect(handler);
    count.get()
}

/// The window is drawn when the test tells something, four times a second, and never between: with the
/// animations of the desktop on, as users have them. The spinner of "Looking for Drives" is the control.
fn nothing_moves_by_itself_during_a_test(demo: &Demo) {
    let settings = gtk::Settings::default().expect("the settings of GTK");
    settings.set_gtk_enable_animations(true);
    let time = Duration::from_secs(2);
    demo.act("place", Some(PlaceId::Home.id()));
    demo.act("state", Some(State::Loading.id()));
    until("the spinner", || says(demo, "Looking for Drives"));
    let moving = frames(demo, time, || {});
    assert!(moving > 30, "a spinner is drawn {moving} times in 2 s");

    demo.act("state", Some(State::Running.id()));
    demo.wait_for_run(State::Running, PlaceId::Home);
    // What the change of the page has started ends.
    frames(demo, time, || {});
    let during = frames(demo, time, || {});
    assert!(
        (2..=9).contains(&during),
        "the page of a test is drawn {during} times in 2 s"
    );
    settings.set_gtk_enable_animations(false);
}

/// The graph of block sizes is drawn once for a measurement that ends, and neither for the speed of the moment nor for
/// the pointer that goes over it, which the window is not drawn for either. The control is a graph that says what is
/// below the pointer.
fn the_graph_is_drawn_for_a_measurement_and_nothing_else(demo: &Demo) {
    let settings = gtk::Settings::default().expect("the settings of GTK");
    settings.set_gtk_enable_animations(true);
    // Each measurement takes longer there than the time between two looks.
    demo.act("place", Some(PlaceId::Stick.id()));
    demo.act("state", Some(State::BlocksRunning.id()));
    demo.wait_for_wide(State::BlocksRunning, On::Place(PlaceId::Stick));
    let graph = demo.window.block_graph();
    let along = Cell::new(0.0);
    let sweep = || {
        along.set((along.get() + 0.07) % 1.0);
        graph.move_pointer(Some(along.get()));
    };
    let measured = || -> usize {
        let run = demo.app.test_state().expect("a test");
        run.values.iter().map(|value| value.repeats.len()).sum()
    };
    let (moment, time) = (Duration::from_millis(500), Duration::from_secs(2));
    // While the time of the run stands still, everything that was told is drawn.
    demo.stage.controls.set_speed(0);
    frames(demo, moment, sweep);
    let (drawn, before) = (graph.drawings(), measured());
    assert_eq!(frames(demo, moment, sweep), 0, "only the pointer moves");
    demo.stage.controls.set_speed(4);
    let during = frames(demo, time, sweep);
    demo.stage.controls.set_speed(0);
    frames(demo, moment, sweep);
    let finished = u32::try_from(measured() - before).expect("a few");
    assert!((2..=6).contains(&finished), "{finished} measurements");
    assert_eq!(graph.drawings() - drawn, finished);
    // Four times a second, and once more after a step that begins or ends, which lays the page out anew.
    assert!(
        (4..=9 + 2 * finished).contains(&during),
        "the page of block sizes is drawn {during} times in 2 s, with {finished} measurements"
    );

    let drawn = graph.drawings();
    graph.set_reads_out(true);
    assert!(frames(demo, moment, sweep) > 5, "the pointer is followed");
    assert!(graph.drawings() - drawn > 5);
    demo.stage.controls.set_speed(1);
    settings.set_gtk_enable_animations(false);

    // The answer has the readout, and names the full speeds.
    demo.act("state", Some(State::BlocksFinished.id()));
    demo.wait_for_wide(State::BlocksFinished, On::Place(PlaceId::Stick));
    frames(demo, moment, || {});
    let drawn = graph.drawings();
    graph.move_pointer(Some(0.5));
    frames(demo, moment, || {});
    assert_eq!(graph.drawings() - drawn, 1, "the values below the pointer");
}

/// The warnings come up in the dialog that is open and leave it, also when the page behind it is of another drive.
fn the_dialog_before_a_test_warns_of_its_own_drive(demo: &Demo) {
    demo.act("place", Some(PlaceId::Stick.id()));
    demo.act("state", Some(State::BlocksStart.id()));
    demo.wait_for_wide(State::BlocksStart, On::Place(PlaceId::Stick));
    let warning = sentences::warning(Warning::BusyDrive);
    let warns = |is_there: bool| {
        until("the warnings of the dialog", || {
            let dialog = demo.window.shown().dialog;
            check(!dialog.is_empty(), "the dialog is open")?;
            check(
                dialog.contains(&warning) == is_there,
                "the dialog warns while the drive is busy",
            )
        });
    };
    let home = demo
        .app
        .shell()
        .seen()
        .entries
        .iter()
        .find(|entry| PlaceId::Home.is(entry))
        .map(|entry| entry.key.clone())
        .expect("the home");
    for is_behind_another in [false, true] {
        if is_behind_another {
            demo.app.shell_mut(|shell| shell.select(&home));
            demo.window.refresh();
        }
        warns(false);
        demo.act("shared", None);
        warns(true);
        demo.act("shared", None);
        warns(false);
    }
    // The page is warned again once the dialog is closed.
    let dialog = demo.window.visible_dialog().expect("the dialog");
    dialog.force_close();
    demo.act("shared", None);
    until("the warning of the page", || says(demo, &warning));
    demo.act("shared", None);
}

/// Those that are listed at once and those behind "Show All", a damaged one and one that died too. Another state takes
/// the open result away.
fn every_result_of_the_history_opens(demo: &Demo) {
    let on = On::Computer(Computer::Desktop);
    demo.act("place", Some(PlaceId::Home.id()));
    demo.act("state", Some(State::HistoryDamaged.id()));
    demo.wait_for_wide(State::HistoryDamaged, on);
    let listed = demo.window.listed();
    demo.window.press_show_all();
    assert_eq!(listed + 1, demo.window.listed());
    assert_eq!(demo.window.listed(), demo.records());
    let mut of_block_sizes = 0;
    for index in 0..demo.window.listed() {
        demo.window.press_listed(index);
        until("the result", || {
            check(
                !demo.window.shown().dialog.is_empty(),
                "a dialog is on the screen",
            )
        });
        let shown = demo.window.shown().dialog;
        let has = |what: &str| shown.iter().any(|text| text == what);
        assert!(!has("Run Again"), "{shown:?}");
        // Those of block sizes have their graph and their values.
        // One with a note is titled with that, and says its kind below.
        let is_of_block_sizes = has("Block Sizes Finished")
            || shown.iter().any(|text| text.starts_with("Block sizes · "));
        assert_eq!(has("Speed by Block Size"), is_of_block_sizes, "{shown:?}");
        assert_eq!(has("16 MiB"), is_of_block_sizes);
        of_block_sizes += usize::from(is_of_block_sizes);
        demo.window.drop_result();
        until("the list again", || {
            check(!demo.window.has_dialog(), "no dialog is open")
        });
    }
    assert_eq!(of_block_sizes, 2);
    demo.act("state", Some(State::HistoryResult.id()));
    demo.wait_for_wide(State::HistoryResult, on);
    demo.act("state", Some(State::HistoryEmpty.id()));
    demo.wait_for_wide(State::HistoryEmpty, on);
}

/// A setting changes the page at once, and so does what other programs do.
fn the_page_follows_the_settings_and_the_computer(demo: &Demo) {
    demo.act("state", Some(State::Ready.id()));
    demo.act("place", Some(PlaceId::Laptop.id()));
    demo.wait_for_wide(State::Ready, On::Place(PlaceId::Laptop));
    let settings = demo.app.settings();
    settings
        .set_boolean(READING_ONLY, true)
        .expect("the setting");
    until("reading only", || says(demo, "times each, reading only."));
    window_action(demo, "win.preferences", None);
    until("the preferences", || {
        check(demo.window.has_dialog(), "a dialog is open")
    });
    demo.window
        .visible_dialog()
        .expect("the preferences")
        .force_close();
    settings.reset(READING_ONLY);
    until("reading and writing", || says(demo, "5 times each."));

    demo.act("processor", None);
    demo.act("battery", None);
    until("the warnings", || {
        for warning in [
            Warning::BusyProcessor,
            Warning::OnBattery,
            Warning::PowerSaver,
        ] {
            says(demo, &sentences::warning(warning))?;
        }
        Ok(())
    });
    demo.act("processor", None);
    demo.act("battery", None);
    until("no warning", || {
        check(
            says(demo, &sentences::warning(Warning::BusyProcessor)).is_err()
                && says(demo, &sentences::warning(Warning::OnBattery)).is_err(),
            "the warnings are gone",
        )
    });
}
