// Copyright 2027 Roberto Leinardi.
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

//! The second view of a finished quick test, used with the pointer: the switch, what the choice is for, what has no grid,
//! the bars as they are drawn, and where an answer begins. Each part finds a fault that is planted in it.

use adw::prelude::*;
use gtk::{gdk, glib, graphene};

use super::{
    Demo, check,
    desktop::{pass, plants},
    until, window_action,
};
use crate::{
    demo::{
        capture::manifest::{On, Shot, Style, Width},
        hardware::PlaceId,
        scene::{Grid, State, Target},
    },
    settings::QuickView,
};

const ABOUT_GRID: &str = "Details has every repeat, and more about this drive and the test.";

/// The widgets below `widget` of the type `name`, also those that are not shown.
fn all_of(widget: &gtk::Widget, name: &str) -> Vec<gtk::Widget> {
    let mut found = Vec::new();
    if widget.type_().name() == name {
        found.push(widget.clone());
    }
    let children = std::iter::successors(widget.first_child(), WidgetExt::next_sibling);
    found.extend(children.flat_map(|child| all_of(&child, name)));
    found
}

/// The dialog that is open, or the window.
fn front(demo: &Demo) -> gtk::Widget {
    let dialog = demo.window.visible_dialog();
    dialog.map_or_else(|| demo.window.clone().upcast(), Cast::upcast)
}

/// Clicks on the toggle `text` of the switch in front: what is under its middle is pressed.
#[track_caller]
fn click(demo: &Demo, text: &str) {
    pass(std::time::Duration::from_millis(100));
    let labels = all_of(&front(demo), "AdwToggleGroup")
        .iter()
        .flat_map(|group| all_of(group, "GtkLabel"))
        .collect::<Vec<_>>();
    let label = labels
        .iter()
        .filter_map(|label| label.downcast_ref::<gtk::Label>())
        .find(|label| label.is_mapped() && label.label() == text)
        .unwrap_or_else(|| panic!("there is no toggle “{text}”"));
    let bounds = label.compute_bounds(&demo.window).expect("its place");
    let middle = bounds.center();
    let (x, y) = (f64::from(middle.x()), f64::from(middle.y()));
    let under = demo.window.pick(x, y, gtk::PickFlags::DEFAULT);
    let button = under
        .as_ref()
        .and_then(|widget| widget.ancestor(gtk::ToggleButton::static_type()))
        .and_downcast::<gtk::ToggleButton>()
        .unwrap_or_else(|| panic!("the pointer does not reach “{text}”, but {under:?}"));
    button.emit_clicked();
}

/// Waits until what is in front shows the grid, or does not.
#[track_caller]
fn until_grid(demo: &Demo, what: &str, is_expected: bool) {
    until(what, || {
        let shown = demo.window.shown();
        let texts = if demo.window.has_dialog() {
            shown.dialog
        } else {
            shown.content
        };
        let has = |text: &str| texts.iter().any(|label| label == text);
        check(
            has(ABOUT_GRID) == is_expected,
            if is_expected {
                "the grid is shown"
            } else {
                "the grid is not shown"
            },
        )
    });
}

/// Whether the page has the switch.
fn has_switch(demo: &Demo) -> bool {
    all_of(demo.window.upcast_ref(), "AdwToggleGroup")
        .iter()
        .any(WidgetExt::is_mapped)
}

/// Opens the newest quick test of the history in its dialog.
#[track_caller]
fn open_newest(demo: &Demo) {
    let id = demo.app.newest_quick().expect("a result");
    let window = demo.window.clone();
    glib::spawn_future_local(async move { window.show_result(id).await });
    until("the result", || {
        check(demo.window.has_dialog(), "its dialog is open")
    });
}

#[track_caller]
fn close_dialog(demo: &Demo) {
    demo.window
        .visible_dialog()
        .expect("a dialog")
        .force_close();
    until("the page again", || {
        check(!demo.window.has_dialog(), "no dialog is open")
    });
}

fn the_switch_answers_the_pointer(demo: &Demo) {
    demo.put_up(State::Finished, Target::place(PlaceId::Home));
    until_grid(demo, "the details at first", false);
    if plants("pointer") {
        for group in all_of(demo.window.upcast_ref(), "AdwToggleGroup") {
            group.set_can_target(false);
        }
    }
    click(demo, "Grid");
    until_grid(demo, "the grid after a click", true);
    click(demo, "Details");
    until_grid(demo, "the details after a click", false);
}

/// What is chosen on the page is chosen in a dialog, and the other way round, and for the next test.
fn the_choice_is_that_of_every_result(demo: &Demo) {
    demo.put_up(State::Finished, Target::place(PlaceId::Home));
    click(demo, "Grid");
    until_grid(demo, "the grid on the page", true);
    if plants("choice") {
        QuickView::Details
            .write(demo.app.settings())
            .expect("a choice");
    }
    open_newest(demo);
    until_grid(demo, "the grid in a dialog", true);
    click(demo, "Details");
    until_grid(demo, "the details in a dialog", false);
    close_dialog(demo);
    until_grid(demo, "the details on the page", false);
    click(demo, "Grid");

    window_action(demo, "win.run-again", None);
    until("another test", || {
        check(demo.app.is_testing(), "the application tests")?;
        check(demo.stage.player.borrow().is_some(), "a run is played")
    });
    if plants("running") {
        for card in all_of(demo.window.upcast_ref(), "PodokesAnswerCard") {
            card.set_visible(true);
        }
        pass(std::time::Duration::from_millis(100));
    }
    assert!(!has_switch(demo), "a test that runs has no switch");
    until_grid(demo, "the page of the test", false);
    // An older result has its views meanwhile.
    open_newest(demo);
    until_grid(demo, "the grid of an older result", true);
    click(demo, "Details");
    until_grid(demo, "the details of an older result", false);
    click(demo, "Grid");
    close_dialog(demo);
    assert!(demo.app.is_testing(), "the test still runs");
    demo.stage.controls.set_speed(60);
    until("the end of the test", || {
        check(!demo.app.is_testing(), "the application tests no more")
    });
    demo.stage.controls.set_speed(1);
    until_grid(demo, "the grid of the next test", true);
}

fn the_other_tests_have_no_grid(demo: &Demo) {
    for state in [State::BlocksFinished, State::SustainedSteady] {
        demo.put_up(state, Target::place(PlaceId::Home));
        QuickView::Grid
            .write(demo.app.settings())
            .expect("a choice");
        pass(std::time::Duration::from_millis(100));
        assert!(!has_switch(demo), "{} has no switch", state.id());
        until_grid(demo, state.id(), false);
    }
}

/// How much of `tile` its bar fills, from the edge at which a line of text begins, as it is drawn.
fn drawn_bar(tile: &gtk::Widget, is_mirrored: bool) -> f64 {
    /// More than the round corners, and less than what is below the lowest text.
    const CORNER: usize = 14;
    const ABOVE_EDGE: usize = 3;
    let bounds = tile.compute_bounds(tile).expect("its size");
    let snapshot = gtk::Snapshot::new();
    let size = (f64::from(tile.width()), f64::from(tile.height()));
    gtk::WidgetPaintable::new(Some(tile)).snapshot(&snapshot, size.0, size.1);
    let node = snapshot.to_node().expect("it draws something");
    let native = tile.native().expect("it is on the screen");
    let renderer = native.renderer().expect("a renderer");
    let area = graphene::Rect::new(0.0, 0.0, bounds.width(), bounds.height());
    let texture: gdk::Texture = renderer.render_texture(node, Some(&area));
    let [width, height] =
        [texture.width(), texture.height()].map(|length| usize::try_from(length).expect("a size"));
    let mut pixels = vec![0; width * height * 4];
    texture.download(&mut pixels, width * 4);
    let row = (height - ABOVE_EDGE) * width;
    let mut line: Vec<&[u8]> = pixels[row * 4..(row + width) * 4].chunks(4).collect();
    if is_mirrored {
        line.reverse();
    }
    let bar = line[CORNER];
    let end = (CORNER..width).take_while(|x| line[*x] == bar).count() + CORNER;
    let [end, width] = [end, width].map(|length| f64::from(u32::try_from(length).expect("a size")));
    end / width
}

/// Every bar is as long as its speed on the one scale: six times ten times the speed, from 0.1 MB/s on.
fn the_bars_are_as_long_as_the_speeds(demo: &Demo) {
    const SPEEDS: [f64; 8] = [
        14_722.0, 13_408.0, 9_870.0, 10_940.0, 1_184.0, 967.0, 86.9, 230.0,
    ];
    for is_mirrored in [false, true] {
        demo.stage.controls.set_right_to_left(is_mirrored);
        demo.put_up(State::Grid(Grid::Fast), Target::default());
        until_grid(demo, "the grid of a fast drive", true);
        let tiles = all_of(demo.window.upcast_ref(), "PodokesGridTile");
        if plants("bars") {
            for tile in &tiles {
                // The bar begins at the other edge.
                tile.set_direction(gtk::TextDirection::Rtl);
            }
        }
        pass(std::time::Duration::from_millis(100));
        assert_eq!(tiles.len(), SPEEDS.len());
        for (tile, speed) in tiles.iter().zip(SPEEDS) {
            let (drawn, expected) = (drawn_bar(tile, is_mirrored), (speed * 10.0).log10() / 6.0);
            assert!(
                (drawn - expected).abs() < 0.01,
                "the bar of {speed} MB/s fills {drawn:.3} of its tile, not {expected:.3} (mirrored: {is_mirrored})"
            );
        }
    }
    demo.stage.controls.set_right_to_left(false);
}

/// The tiles of a column stand below each other, also where a long remark needs much room.
fn the_columns_line_up(demo: &Demo) {
    demo.stage.controls.set_large_text(true);
    demo.put_up(State::Grid(Grid::Marks), Target::place(PlaceId::Home));
    let tiles = all_of(demo.window.upcast_ref(), "PodokesGridTile");
    if plants("columns") {
        tiles[4].set_margin_start(20);
    }
    pass(std::time::Duration::from_millis(100));
    let place = |tile: &gtk::Widget| {
        let bounds = tile.compute_bounds(&demo.window).expect("its place");
        (bounds.x(), bounds.width())
    };
    for (index, tile) in tiles.iter().enumerate() {
        assert_eq!(
            place(tile),
            place(&tiles[index % 2]),
            "the tile {index} is out of its column"
        );
    }
    demo.stage.controls.set_large_text(false);
}

/// Where "Done" was in the answer before is not where the next one begins.
fn an_answer_begins_at_its_top(demo: &Demo) {
    for is_narrow in [false, true] {
        demo.stage.controls.set_narrow(is_narrow);
        for state in [
            State::Grid(Grid::Marks),
            State::Grid(Grid::Stopped),
            State::Grid(Grid::Blocks),
            State::Grid(Grid::Finished),
        ] {
            demo.put_up(state, Target::place(PlaceId::Home));
            if plants("top") {
                window_scroll(demo);
            }
            is_at_its_top(demo, state.id());
        }
    }
    // Nor is where it was in the other width, when the focus comes back to the page.
    for (state, place) in [
        (State::Stopped, PlaceId::Steam),
        (State::Grid(Grid::Finished), PlaceId::Folder),
    ] {
        for (width, style, place) in [
            (Width::Wide, Style::Light, PlaceId::Home),
            (Width::Wide, Style::Dark, PlaceId::Home),
            (Width::Narrow, Style::Light, PlaceId::Home),
            (Width::Narrow, Style::Dark, PlaceId::Home),
            (Width::Wide, Style::Dark, PlaceId::Home),
            (Width::Narrow, Style::Light, PlaceId::Home),
            (Width::Narrow, Style::Dark, PlaceId::Home),
            (Width::Wide, Style::Light, place),
        ] {
            let on = On::Place(place);
            demo.stage.put_up_shot(Shot {
                state,
                on,
                width,
                style,
            });
            demo.wait_for(state, on, width, style);
            pass(std::time::Duration::from_millis(100));
            is_at_its_top(demo, state.id());
            let focus = gtk::prelude::GtkWindowExt::focus(&demo.window);
            let focus = focus.and_downcast::<gtk::Button>();
            let button = focus.and_then(|button| button.label());
            assert_eq!(button.as_deref(), Some("Done"), "{}", state.id());
        }
    }
    the_focus_leaves_what_folds(demo);
    demo.stage.controls.set_narrow(true);
    // Nor is where the page was while the test ran.
    demo.put_up(State::Grid(Grid::Running), Target::place(PlaceId::Home));
    window_scroll(demo);
    assert!(demo.window.test_scrolled() > 0.0, "a narrow page scrolls");
    demo.stage.controls.set_speed(60);
    until_grid(demo, "the end of the test", true);
    demo.stage.controls.set_speed(1);
    pass(std::time::Duration::from_millis(100));
    is_at_its_top(demo, "a test that ends");
    demo.stage.controls.set_narrow(false);
}

/// The sidebar is out of sight in a narrow window, and the focus is not in it then.
fn the_focus_leaves_what_folds(demo: &Demo) {
    demo.stage.controls.set_narrow(false);
    demo.put_up(State::Grid(Grid::Finished), Target::place(PlaceId::Home));
    let sidebars = all_of(demo.window.upcast_ref(), "AdwSidebar");
    let [sidebar] = &sidebars[..] else {
        panic!("{} sidebars", sidebars.len());
    };
    let has_focus = || {
        let focus = gtk::prelude::GtkWindowExt::focus(&demo.window);
        focus.is_some_and(|widget| widget.is_ancestor(sidebar))
    };
    sidebar.child_focus(gtk::DirectionType::TabForward);
    assert!(has_focus(), "the sidebar takes the focus");
    demo.stage.controls.set_narrow(true);
    pass(std::time::Duration::from_millis(400));
    assert!(!has_focus(), "the focus is in a sidebar out of sight");
}

#[track_caller]
fn is_at_its_top(demo: &Demo, what: &str) {
    let scrolled = demo.window.test_scrolled();
    assert!(scrolled < 0.5, "{what} is scrolled down by {scrolled}");
}

/// Scrolls every page down.
fn window_scroll(demo: &Demo) {
    for scroller in all_of(demo.window.upcast_ref(), "GtkScrolledWindow") {
        if let Some(scroller) = scroller.downcast_ref::<gtk::ScrolledWindow>() {
            scroller.vadjustment().set_value(40.0);
        }
    }
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_grid_is_a_second_view_of_a_quick_test() {
    let demo = Demo::start();
    the_switch_answers_the_pointer(&demo);
    the_choice_is_that_of_every_result(&demo);
    the_other_tests_have_no_grid(&demo);
    the_bars_are_as_long_as_the_speeds(&demo);
    the_columns_line_up(&demo);
    an_answer_begins_at_its_top(&demo);
    demo.end();
}
