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

//! The repeats of a value around their median, drawn small (ui.md, "Spread strip").

use gtk::{glib, prelude::*, subclass::prelude::*};

use crate::results_table::Strip;

mod imp {
    use std::cell::RefCell;

    use adw::subclass::prelude::*;
    use gtk::{gdk, glib, graphene, gsk, prelude::*};

    use crate::results_table::Strip;

    /// The size it asks for.
    const WIDTH: i32 = 92;
    const LEAST_WIDTH: i32 = 64;
    const HEIGHT: i32 = 12;
    const DOT: f32 = 2.0;
    const BAR: f32 = 6.0;
    /// How opaque the track and the bar are.
    const TRACK_ALPHA: f32 = 0.25;
    const BAR_ALPHA: f32 = 0.2;

    #[derive(Debug, Default)]
    pub struct SpreadStrip {
        pub(super) strip: RefCell<Option<Strip>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SpreadStrip {
        const NAME: &'static str = "PodokesSpreadStrip";
        type Type = super::SpreadStrip;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("spreadstrip");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for SpreadStrip {}

    impl WidgetImpl for SpreadStrip {
        fn measure(&self, orientation: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            if orientation == gtk::Orientation::Horizontal {
                (LEAST_WIDTH, WIDTH, -1, -1)
            } else {
                (HEIGHT, HEIGHT, -1, -1)
            }
        }

        #[expect(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            reason = "a hundred pixels, which an f32 holds exactly"
        )]
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let strip = self.strip.borrow();
            let Some(strip) = strip.as_ref() else {
                return;
            };
            let (width, height) = (widget.width() as f32, widget.height() as f32);
            let (centre, middle) = (width / 2.0, height / 2.0);
            let half = centre - DOT;
            // As on a scale, less is on the left in every language.
            let along = |value: f64| (value as f32).mul_add(half, centre);
            let colour = widget.color();
            let faint = |alpha| colour.with_alpha(colour.alpha() * alpha);
            let fill = |colour: &gdk::RGBA, x: f32, y: f32, width: f32, height: f32| {
                snapshot.append_color(colour, &graphene::Rect::new(x, y, width, height));
            };
            fill(&faint(TRACK_ALPHA), 0.0, middle - 0.5, width, 1.0);
            let lowest = strip.repeats.iter().copied().fold(0.0, f64::min);
            let highest = strip.repeats.iter().copied().fold(0.0, f64::max);
            let (from, to) = (along(lowest), along(highest));
            fill(&faint(BAR_ALPHA), from, middle - BAR / 2.0, to - from, BAR);
            fill(&colour, centre - 0.5, 0.0, 1.0, height);
            let new = strip
                .has_new
                .then(|| adw::StyleManager::default().accent_color_rgba());
            let last = strip.repeats.len().saturating_sub(1);
            for (index, repeat) in strip.repeats.iter().enumerate() {
                let dot = gsk::PathBuilder::new();
                dot.add_circle(&graphene::Point::new(along(*repeat), middle), DOT);
                let colour = new.filter(|_| index == last).unwrap_or(colour);
                snapshot.append_fill(&dot.to_path(), gsk::FillRule::Winding, &colour);
            }
        }
    }
}

glib::wrapper! {
    /// The strip.
    pub struct SpreadStrip(ObjectSubclass<imp::SpreadStrip>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl SpreadStrip {
    /// Draws `strip`; without one there is nothing.
    pub(super) fn draw(&self, strip: Option<Strip>) {
        self.set_visible(strip.is_some());
        self.imp().strip.replace(strip);
        self.queue_draw();
    }
}
