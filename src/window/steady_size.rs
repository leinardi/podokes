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

//! A widget around another one that asks for the same width whatever its height is, and for the height that its texts
//! take in the width that it gets.
//!
//! `GtkBox` measures the height of a row for one set of widths, and then gives its children others:
//! the widths that they ask for at the height of the row, where a text that can wrap asks for a whole
//! line. The columns of rows below each other would not line up, and a text would get fewer lines
//! than it takes. The least height that a row asks for is that of texts that do not wrap, also where
//! they have to: a page that scrolls gives no more, and they would lie over what is below.

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

/// How much room a widget asks for, where there is some.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Wish {
    /// What its texts take without wrapping.
    #[default]
    Usual,
    /// What it needs, so that the others get theirs first.
    Least,
}

mod imp {
    use std::cell::Cell;

    use adw::{prelude::*, subclass::prelude::*};
    use gtk::glib;

    use super::Wish;

    #[derive(Debug, Default)]
    pub struct SteadySize {
        pub(super) wish: Cell<Wish>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SteadySize {
        const NAME: &'static str = "PodokesSteadySize";
        type Type = super::SteadySize;
        type ParentType = adw::Bin;
    }

    impl ObjectImpl for SteadySize {
        fn constructed(&self) {
            self.parent_constructed();
            // Its own measures count, and not those of a layout.
            self.obj().set_layout_manager(None::<gtk::LayoutManager>);
        }
    }

    impl WidgetImpl for SteadySize {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let Some(child) = self.obj().child() else {
                return (0, 0, -1, -1);
            };
            if orientation == gtk::Orientation::Vertical {
                let (_, usual, ..) = child.measure(orientation, for_size);
                return (usual, usual, -1, -1);
            }
            let (least, usual, ..) = child.measure(orientation, -1);
            match self.wish.get() {
                Wish::Usual => (least, usual, -1, -1),
                Wish::Least => (least, least, -1, -1),
            }
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            if let Some(child) = self.obj().child() {
                child.allocate(width, height, baseline, None);
            }
        }
    }

    impl BinImpl for SteadySize {}
}

glib::wrapper! {
    /// The widget.
    pub struct SteadySize(ObjectSubclass<imp::SteadySize>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl SteadySize {
    pub(super) fn new(
        child: &impl IsA<gtk::Widget>,
        wish: Wish,
        role: gtk::AccessibleRole,
    ) -> Self {
        let holder: Self = glib::Object::builder()
            .property("accessible-role", role)
            .build();
        holder.imp().wish.set(wish);
        holder.set_child(Some(child));
        holder
    }
}
