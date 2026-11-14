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

//! `PodokesSparkline`: the speeds of what is measured now as a filled line, from the side where a line of text
//! starts. It is drawn when it is given other speeds, and never by itself.

use adw::subclass::prelude::*;
use gtk::{glib, prelude::*};

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::{glib, graphene, gsk, prelude::*};

    /// The size it asks for.
    const WIDTH: i32 = 300;
    const LEAST_WIDTH: i32 = 80;
    const HEIGHT: i32 = 32;
    const LINE: f32 = 1.5;
    /// How opaque the area below the line is.
    const AREA: f32 = 0.2;

    #[derive(Debug, Default)]
    pub struct Sparkline {
        /// The speeds, each between 0 and 1.
        pub(super) heights: RefCell<Vec<f64>>,
        /// How many there are when they fill the width.
        pub(super) most: Cell<usize>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Sparkline {
        const NAME: &'static str = "PodokesSparkline";
        type Type = super::Sparkline;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("sparkline");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for Sparkline {}

    impl WidgetImpl for Sparkline {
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
            reason = "at most 80 points on a few thousand pixels, which an f32 holds exactly enough"
        )]
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let widget = self.obj();
            let heights = self.heights.borrow();
            let (width, height) = (widget.width() as f32, widget.height() as f32);
            let step = width / self.most.get().saturating_sub(1).max(1) as f32;
            let is_mirrored = widget.direction() == gtk::TextDirection::Rtl;
            let point = |index: usize, value: f64| {
                let along = (index as f32 * step).min(width);
                let across = if is_mirrored { width - along } else { along };
                graphene::Point::new(across, height - value as f32 * height)
            };
            let points: Vec<graphene::Point> = heights
                .iter()
                .enumerate()
                .map(|(index, value)| point(index, *value))
                .collect();
            let [first, .., last] = points.as_slice() else {
                return;
            };
            let (line, area) = (gsk::PathBuilder::new(), gsk::PathBuilder::new());
            line.move_to(first.x(), first.y());
            area.move_to(first.x(), height);
            for point in &points {
                line.line_to(point.x(), point.y());
                area.line_to(point.x(), point.y());
            }
            area.line_to(last.x(), height);
            area.close();
            let colour = widget.color();
            let faint = colour.with_alpha(colour.alpha() * AREA);
            snapshot.append_fill(&area.to_path(), gsk::FillRule::Winding, &faint);
            snapshot.append_stroke(&line.to_path(), &gsk::Stroke::new(LINE), &colour);
        }
    }
}

glib::wrapper! {
    /// The line.
    pub struct Sparkline(ObjectSubclass<imp::Sparkline>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Sparkline {
    /// Draws `heights`, which are `most` when they fill the width.
    pub(super) fn draw(&self, heights: &[f64], most: usize) {
        let imp = self.imp();
        if *imp.heights.borrow() == heights && imp.most.get() == most {
            return;
        }
        imp.heights.replace(heights.to_vec());
        imp.most.set(most);
        self.queue_draw();
    }
}
