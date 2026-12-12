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

//! `PodokesLineSample`: a short line in the look of a run, beside what is said of it below the curves of a comparison. The
//! text beside it names the run, so it says nothing to who does not see it.

use adw::subclass::prelude::*;
use gtk::{glib, prelude::*};

use super::graph::{SAMPLE, draw_line_sample};
use crate::graph::Look;

mod imp {
    use std::cell::Cell;

    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

    use super::{Look, SAMPLE, draw_line_sample, pixels};

    #[derive(Debug, Default)]
    pub struct LineSample {
        pub(super) look: Cell<Option<Look>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for LineSample {
        const NAME: &'static str = "PodokesLineSample";
        type Type = super::LineSample;
        type ParentType = gtk::Widget;

        fn class_init(klass: &mut Self::Class) {
            klass.set_css_name("line-sample");
            klass.set_accessible_role(gtk::AccessibleRole::Presentation);
        }
    }

    impl ObjectImpl for LineSample {}

    impl WidgetImpl for LineSample {
        fn measure(&self, orientation: gtk::Orientation, _for_size: i32) -> (i32, i32, i32, i32) {
            let size = if orientation == gtk::Orientation::Horizontal {
                pixels(SAMPLE.0)
            } else {
                pixels(SAMPLE.1)
            };
            (size, size, -1, -1)
        }

        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            if let Some(look) = self.look.get() {
                let colour = self.obj().color();
                draw_line_sample(snapshot, look, 0.0, SAMPLE.1 / 2.0, &colour);
            }
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the size of a sample, a whole number"
)]
fn pixels(size: f32) -> i32 {
    size.ceil() as i32
}

glib::wrapper! {
    /// The sample.
    pub struct LineSample(ObjectSubclass<imp::LineSample>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl LineSample {
    pub(super) fn new(look: Look) -> Self {
        let sample: Self = glib::Object::new();
        sample.imp().look.set(Some(look));
        sample.add_css_class(match look {
            Look::First | Look::Second => "graph-accent",
            Look::Dashed => "graph-orange",
            Look::Dotted => "graph-purple",
            Look::DashDotted => "graph-green",
        });
        // Beside the first line of the text.
        sample.set_valign(gtk::Align::Start);
        sample.set_margin_top(4);
        sample
    }
}
