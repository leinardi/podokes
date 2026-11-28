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

//! The look of the graph, which no page shows yet, in a window of the check: wide and narrow, light and dark, in both
//! directions of the text, under the pointer, and when it is drawn. `scripts/demo-check.sh` runs it once more in high
//! contrast and compares the pictures.

use std::{cell::Cell, env, path::Path, rc::Rc, time::Duration};

use adw::prelude::*;
use bench::{
    schedule::BLOCK_SIZE_ROUNDS,
    state::{Direction, ValueResult},
    verify::Trust,
};
use gtk::{gdk, glib, graphene, gsk};

use super::{super::graph::Graph, register_resources, until};
use crate::graph::{
    self as model,
    over_time::tests::{dropped, running, short},
    tests::{curve, value},
};

/// The directory that the pictures are saved in.
const PICTURES: &str = "PODOKES_TEST_PICTURES";
const WIDTHS: [(&str, i32); 2] = [("wide", 820), ("narrow", 360)];

fn full() -> model::Graph {
    let full = [
        (Direction::Reading, 512 << 10),
        (Direction::Writing, 1 << 20),
    ];
    model::Graph::over_block_sizes(&curve(), None, &full)
}

/// What `widget` draws now, on the background of its window.
fn picture(widget: &impl IsA<gtk::Widget>) -> gdk::Texture {
    let snapshot = gtk::Snapshot::new();
    let (width, height) = (f64::from(widget.width()), f64::from(widget.height()));
    gtk::WidgetPaintable::new(Some(widget)).snapshot(&snapshot, width, height);
    let node = snapshot.to_node().expect("it draws something");
    let renderer: gsk::Renderer = widget
        .native()
        .and_then(|native| native.renderer())
        .expect("it is on the screen");
    let bounds = graphene::Rect::new(0.0, 0.0, size(widget.width()), size(widget.height()));
    renderer.render_texture(node, Some(&bounds))
}

fn size(pixels: i32) -> f32 {
    f32::from(i16::try_from(pixels).expect("a size on the screen"))
}

fn pixels(texture: &gdk::Texture) -> Vec<u8> {
    let [width, height] =
        [texture.width(), texture.height()].map(|size| usize::try_from(size).expect("a size"));
    let mut pixels = vec![0; width * height * 4];
    texture.download(&mut pixels, width * 4);
    pixels
}

/// Lets everything be drawn that is to be drawn.
fn settle() {
    let is_over = Rc::new(Cell::new(false));
    let over = Rc::clone(&is_over);
    glib::timeout_add_local_once(Duration::from_millis(250), move || over.set(true));
    until("a moment", || is_over.get());
}

/// How often `graph` is drawn for what `act` does.
fn drawings(graph: &Graph, act: impl FnOnce()) -> u32 {
    settle();
    let before = graph.drawings();
    act();
    settle();
    graph.drawings() - before
}

#[test]
#[ignore = "needs a display and the resources of _build: scripts/demo-check.sh runs it"]
fn the_graph_is_drawn_as_it_has_to_be() {
    register_resources();
    adw::init().expect("a display");
    gtk::Settings::default()
        .expect("the settings of GTK")
        .set_gtk_enable_animations(false);
    let display = gdk::Display::default().expect("a display");
    let css = gtk::CssProvider::new();
    css.load_from_resource("/com/leinardi/Podokes/style.css");
    gtk::style_context_add_provider_for_display(
        &display,
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    let style = adw::StyleManager::default();
    assert_eq!(
        style.is_high_contrast(),
        env::var_os("ADW_DEBUG_HIGH_CONTRAST").is_some()
    );

    let graph: Graph = glib::Object::new();
    graph.draw(full());
    assert_eq!(graph.accessible_role(), gtk::AccessibleRole::Img);
    assert!(gtk::test_accessible_has_property(
        &graph,
        gtk::AccessibleProperty::Label
    ));
    let card = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .css_classes(["card", "run-top"])
        .build();
    card.append(&graph);
    let page = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .margin_top(18)
        .margin_bottom(18)
        .margin_start(18)
        .margin_end(18)
        .valign(gtk::Align::Start)
        .build();
    page.append(&card);
    // As the pages of the window do, which are as high as they have to be.
    let view = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .child(&page)
        .build();
    let window = adw::Window::builder().content(&view).build();
    window.present();

    let save = |name: &str| {
        if let Some(directory) = env::var_os(PICTURES) {
            let path = Path::new(&directory).join(format!("graph-{name}.png"));
            picture(&window).save_to_png(path).expect("a picture");
        }
    };
    let mut seen = Vec::new();
    // Block sizes, and a drop over time.
    for ((what, value), (name, width)) in [("", full()), ("time-", dropped(60, 40))]
        .into_iter()
        .flat_map(|kind| WIDTHS.map(|width| (kind.clone(), width)))
    {
        graph.draw(value);
        let name = format!("{what}{name}");
        window.set_default_size(width, 420);
        until("the width", || window.width() == width);
        for (scheme, look) in [
            (adw::ColorScheme::ForceLight, "light"),
            (adw::ColorScheme::ForceDark, "dark"),
        ] {
            style.set_color_scheme(scheme);
            graph.set_direction(gtk::TextDirection::Ltr);
            settle();
            save(&format!("{name}-{look}"));
            let drawn = pixels(&picture(&graph));
            assert!(!seen.contains(&drawn), "{name} and {look} are of their own");
            // As on a scale, the smallest size and the start are on the left in every language.
            graph.set_direction(gtk::TextDirection::Rtl);
            settle();
            assert!(
                pixels(&picture(&graph)) == drawn,
                "{name}, {look}: mirrored"
            );
            seen.push(drawn);

            graph.set_direction(gtk::TextDirection::Ltr);
            for (side, along) in [("left", 0.3), ("right", 0.9)] {
                graph.move_pointer(Some(along));
                settle();
                save(&format!("{name}-{look}-readout-{side}"));
            }
            graph.move_pointer(None);
        }
    }
    it_is_drawn_when_something_changes(&graph, &full);
    it_is_drawn_when_something_changes(&graph, &short);
    show_the_others(&graph, &save);
    show_curves(&graph, &save);
    window.set_default_size(820, 420);
    until("the width", || window.width() == 820);
    show_curves(&graph, &|name| save(&format!("{name}-wide")));
    window.destroy();
}

/// `make` gives a graph with a value every twelfth of its width, or more far apart.
fn it_is_drawn_when_something_changes(graph: &Graph, make: &impl Fn() -> model::Graph) {
    graph.draw(make());
    assert_eq!(drawings(graph, || graph.draw(make())), 0, "the same graph");
    let point = |along| drawings(graph, || graph.move_pointer(Some(along)));
    assert_eq!(point(0.5), 1, "the pointer comes");
    assert_eq!(point(0.51), 0, "it stays at the same size");
    assert_eq!(point(0.6), 1, "it comes to another");
    let read_out = pixels(&picture(graph));
    assert_eq!(drawings(graph, || graph.set_reads_out(false)), 1);
    assert!(pixels(&picture(graph)) != read_out, "the readout is gone");
    assert_eq!(point(0.2), 0, "there is no readout");
    graph.set_reads_out(true);
    assert_eq!(point(0.2), 1, "and here it is again");
    assert_eq!(drawings(graph, || graph.move_pointer(None)), 1);
}

/// What a test that runs has: nothing, a value alone, and a gap where the memory answered.
fn show_the_others(graph: &Graph, save: &impl Fn(&str)) {
    let expected = Some(560_000_000);
    let show = |name: &str, values: &[ValueResult]| {
        let value = model::Graph::over_block_sizes(values, expected, &[]);
        assert_eq!(drawings(graph, || graph.draw(value)), 1, "{name}");
        save(name);
        pixels(&picture(graph))
    };
    let nothing = show("no-value", &[]);
    let one = value(Direction::Reading, 64 << 10, &[120], Trust::Verified);
    assert!(show("one-value", &[one]) != nothing);
    let mut memory = curve();
    memory[4].trust = Trust::NotFromDrive;
    memory[4].summary.highest *= u64::from(BLOCK_SIZE_ROUNDS) * 10;
    let gap = show("gap", &memory);
    memory.remove(4);
    let without = model::Graph::over_block_sizes(&memory, expected, &[]);
    assert_eq!(drawings(graph, || graph.draw(without)), 0, "it is no value");
    assert!(gap != nothing);
}

/// The speed over time: a write that goes on, with a gap, and drops near both ends.
fn show_curves(graph: &Graph, save: &impl Fn(&str)) {
    let mut seen = Vec::new();
    for (name, value) in [
        ("time-running", running()),
        ("time-early", dropped(12, 100)),
        ("time-late", dropped(100, 30)),
    ] {
        assert_eq!(drawings(graph, || graph.draw(value)), 1, "{name}");
        save(name);
        let drawn = pixels(&picture(graph));
        assert!(!seen.contains(&drawn), "{name}");
        seen.push(drawn);
    }
}
