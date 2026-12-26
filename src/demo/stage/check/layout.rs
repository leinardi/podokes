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

//! The usual window, large text and a window that is mirrored, wide and narrow, in every state: no text is cut off, none lies over another,
//! and none leaves the window. `DEMO_CHECK_PICTURES` keeps a picture of each.

use std::{env, path::Path};

use adw::prelude::*;
use gtk::{graphene, pango};

use super::{Demo, check, desktop::is_planted, until};
use crate::demo::{
    capture,
    hardware::PlaceId,
    scene::{State, Target},
};

/// The directory of the pictures.
const PICTURES: &str = "PODOKES_TEST_PICTURES";

/// A text on the screen.
#[derive(Clone, Debug)]
struct Text {
    words: String,
    /// Its place in the window, also where it is scrolled out of sight.
    bounds: graphene::Rect,
    /// Whether the end of it is missing.
    is_cut: bool,
    /// Whether it leaves the window at a side, where it cannot be scrolled to.
    is_outside: bool,
    /// What it is a part of: texts of a page and of the dialog over it may lie over each other.
    layer: usize,
}

/// What is wrong with `texts`.
fn complaints(texts: &[Text]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, text) in texts.iter().enumerate() {
        if text.is_cut {
            found.push(format!("“{}” is cut off", text.words));
        }
        if text.is_outside {
            found.push(format!("“{}” leaves the window", text.words));
        }
        for other in &texts[..index] {
            let shared = text.bounds.intersection(&other.bounds);
            // Lines that touch are no fault.
            let is_over =
                shared.is_some_and(|shared| shared.width() > 2.0 && shared.height() > 2.0);
            if is_over && other.layer == text.layer {
                found.push(format!("“{}” lies over “{}”", text.words, other.words));
            }
        }
    }
    found
}

/// Where the texts of a widget can be.
#[derive(Clone, Copy)]
struct Room {
    /// The left and the right edge of what is seen.
    sides: (f32, f32),
    /// Whether what is past an edge can be scrolled to.
    can_scroll_sideways: bool,
    layer: usize,
}

impl Room {
    /// Within the edges of `bounds` too.
    fn within(self, bounds: &graphene::Rect) -> Self {
        let (left, right) = self.sides;
        Self {
            sides: (left.max(bounds.x()), right.min(bounds.x() + bounds.width())),
            ..self
        }
    }

    /// Whether a part of `bounds`, or all of it, is past an edge where nobody can scroll to.
    fn is_left_by(self, bounds: &graphene::Rect) -> bool {
        let (left, right) = self.sides;
        !self.can_scroll_sideways
            && (bounds.x() < left - 1.0 || bounds.x() + bounds.width() > right + 1.0)
    }
}

/// The texts below `widget`, with those that are scrolled out of sight, up or down.
fn texts(
    widget: &gtk::Widget,
    window: &gtk::Widget,
    room: Room,
    layers: &mut usize,
    found: &mut Vec<Text>,
) {
    if !widget.is_mapped() || !widget.is_child_visible() || widget.opacity() <= 0.0 {
        return;
    }
    let Some(bounds) = widget.compute_bounds(window) else {
        return;
    };
    let mut room = room;
    let view = widget.downcast_ref::<gtk::ScrolledWindow>();
    if view.is_some() || widget.overflow() == gtk::Overflow::Hidden {
        room = room.within(&bounds);
    }
    if let Some(view) = view {
        room.can_scroll_sideways |= view.hscrollbar_policy() != gtk::PolicyType::Never;
    }
    // What is scrolled goes below what is around it.
    if view.is_some() || widget.is::<adw::Dialog>() || widget.type_().name() == "AdwToastWidget" {
        *layers += 1;
        room.layer = *layers;
    }
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        let words = label.text();
        if words.is_empty() {
            return;
        }
        let layout = label.layout();
        let (_, height) = layout.pixel_size();
        let is_cut = layout.is_ellipsized() || height > widget.height() + 1;
        found.push(Text {
            words: words.into(),
            bounds,
            is_cut: is_cut && may_not_be_cut(label),
            is_outside: room.is_left_by(&bounds),
            layer: room.layer,
        });
        return;
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        texts(&next, window, room, layers, found);
        child = next.next_sibling();
    }
}

/// The texts of `window`.
fn texts_of(window: &gtk::Widget) -> Vec<Text> {
    let bounds = window.compute_bounds(window).expect("a window");
    let room = Room {
        sides: (bounds.x(), bounds.x() + bounds.width()),
        can_scroll_sideways: false,
        layer: 0,
    };
    let mut found = Vec::new();
    texts(window, window, room, &mut 0, &mut found);
    found
}

/// Whether the end of `label` has to be seen. That of the run that others are compared with is cut by design, with its
/// whole name in the list that it opens (ui.md, "Controls").
fn may_not_be_cut(label: &gtk::Label) -> bool {
    let holder = std::iter::successors(label.parent(), WidgetExt::parent)
        .find(gtk::prelude::ObjectExt::is::<gtk::DropDown>);
    holder.is_none() || label.ellipsize() == pango::EllipsizeMode::None
}

/// The controls of what the walk finds: a text below the fold that is cut, and texts that leave the pane beside a
/// sidebar, in part and as a whole.
fn what_is_out_of_sight_is_found() {
    let text = |words: &str| gtk::Label::builder().label(words).xalign(0.0).build();
    let page = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let fixed = gtk::Fixed::new();
    fixed.put(&text("in part"), -20.0, 0.0);
    fixed.put(&text("as a whole"), -190.0, 30.0);
    fixed.put(&text("inside"), 20.0, 60.0);
    page.append(&fixed);
    page.append(&gtk::Box::builder().height_request(2000).build());
    let below = text(&"below the fold ".repeat(20));
    below.set_ellipsize(pango::EllipsizeMode::End);
    page.append(&below);
    let view = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .hexpand(true)
        .child(&page)
        .build();
    let panes = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    panes.append(&gtk::Box::builder().width_request(200).build());
    panes.append(&view);
    let window = gtk::Window::builder()
        .default_width(500)
        .default_height(300)
        .child(&panes)
        .build();
    window.present();
    until("the window of the controls", || {
        check(below.width() > 0, "it is laid out")
    });
    let mut found = complaints(&texts_of(window.upcast_ref()));
    for complaint in &mut found {
        // The words that are repeated.
        if let Some((start, _)) = complaint.split_once("fold ") {
            *complaint = format!("{start}fold");
        }
    }
    assert_eq!(
        found,
        [
            "“in part” leaves the window",
            "“as a whole” leaves the window",
            "“below the fold"
        ]
    );
    window.destroy();
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn large_and_mirrored_text_has_its_room() {
    let demo = Demo::start();
    what_is_out_of_sight_is_found();
    if is_planted() {
        let text =
            "A text that is far too long for the header bar of a window of any size, ".repeat(4);
        let label = gtk::Label::builder()
            .label(text)
            .ellipsize(pango::EllipsizeMode::End)
            .build();
        demo.add_to_header(&label);
    }
    let pictures = env::var_os(PICTURES);
    // The planted text is in every state.
    let states = if is_planted() {
        &State::ALL[..1]
    } else {
        &State::ALL[..]
    };
    let mut found = Vec::new();
    for (look, is_large, is_mirrored) in [
        ("usual", false, false),
        ("large", true, false),
        ("mirrored", false, true),
        ("large-mirrored", true, true),
    ] {
        for (width, is_narrow) in [("wide", false), ("narrow", true)] {
            for &state in states {
                // The home, and the place with the most to say of itself.
                for asked in [PlaceId::Home, PlaceId::UsbSsd] {
                    let target = state.target(Target::place(asked));
                    if asked == PlaceId::UsbSsd && target.place != Some(asked) {
                        continue;
                    }
                    demo.stage.controls.set_large_text(is_large);
                    demo.stage.controls.set_right_to_left(is_mirrored);
                    demo.stage.controls.set_narrow(is_narrow);
                    demo.put_up(state, target);
                    let window = demo.window.upcast_ref::<gtk::Widget>();
                    let name = format!(
                        "{}-{}-{width}-{look}",
                        state.id(),
                        target.place.map_or("none", PlaceId::id)
                    );
                    let seen = texts_of(window);
                    assert!(!seen.is_empty(), "{name} has no text");
                    for complaint in complaints(&seen) {
                        found.push(format!("{name}: {complaint}"));
                    }
                    if let Some(pictures) = &pictures {
                        capture::save(&demo.window, Path::new(pictures), &name).expect("a picture");
                    }
                }
            }
        }
    }
    demo.end();
    assert!(
        found.is_empty(),
        "texts have no room ({}):\n{}",
        found.len(),
        found.join("\n")
    );
}

/// The controls of the rules.
#[test]
fn a_text_without_its_room_is_found() {
    let text = |words: &str, x: f32, width: f32| Text {
        words: words.to_owned(),
        bounds: graphene::Rect::new(x, 0.0, width, 20.0),
        is_cut: false,
        is_outside: false,
        layer: 0,
    };
    let (one, two) = (text("one", 0.0, 50.0), text("two", 50.0, 50.0));
    assert_eq!(
        complaints(&[one.clone(), two.clone()]),
        Vec::<String>::new()
    );
    let over = text("three", 40.0, 5.0);
    assert_eq!(
        complaints(&[one.clone(), over.clone()]),
        ["“three” lies over “one”"]
    );
    let in_dialog = Text { layer: 1, ..over };
    assert_eq!(complaints(&[one.clone(), in_dialog]), Vec::<String>::new());
    let cut = Text {
        is_cut: true,
        ..two.clone()
    };
    assert_eq!(complaints(&[one.clone(), cut]), ["“two” is cut off"]);
    let outside = Text {
        is_outside: true,
        ..two
    };
    assert_eq!(complaints(&[one, outside]), ["“two” leaves the window"]);
}

/// The pane beside a sidebar, from 200 to 500.
#[test]
fn a_text_past_an_edge_leaves_its_room() {
    let window = Room {
        sides: (0.0, 500.0),
        can_scroll_sideways: false,
        layer: 0,
    };
    let pane = window.within(&graphene::Rect::new(200.0, 0.0, 400.0, 300.0));
    let at = |x: f32, width: f32| graphene::Rect::new(x, 900.0, width, 20.0);
    for (x, width, is_outside) in [
        (200.0, 300.0, false),
        (180.0, 100.0, true),
        (50.0, 100.0, true),
        (450.0, 100.0, true),
        (520.0, 100.0, true),
    ] {
        assert_eq!(pane.is_left_by(&at(x, width)), is_outside, "{x}");
        let scrolls = Room {
            can_scroll_sideways: true,
            ..pane
        };
        assert!(!scrolls.is_left_by(&at(x, width)), "{x}");
    }
}
