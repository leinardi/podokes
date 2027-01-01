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

//! The grid of a quick test (ui.md, "The grid of a quick test"). It shows a [`ResultGrid`](crate::result_grid::ResultGrid)
//! and knows nothing of where that comes from. Nothing in it takes the focus.

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

use super::{
    grid_tile::GridTile,
    steady_size::{SteadySize, Wish},
};
use crate::result_grid;

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::glib;

    use super::Row;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/result_grid.ui")]
    pub struct ResultGrid {
        #[template_child]
        pub table: TemplateChild<gtk::Box>,
        #[template_child]
        pub head: TemplateChild<gtk::Box>,
        #[template_child]
        pub repeats: TemplateChild<gtk::Label>,
        #[template_child]
        pub reading: TemplateChild<gtk::Label>,
        #[template_child]
        pub writing: TemplateChild<gtk::Label>,
        /// Gives the first column one width, and with it the others.
        #[template_child]
        pub first_column: TemplateChild<gtk::SizeGroup>,
        /// The same for the two columns of values together.
        #[template_child]
        pub values: TemplateChild<gtk::SizeGroup>,
        pub(super) is_narrow: Cell<bool>,
        pub(super) rows: RefCell<Vec<Row>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ResultGrid {
        const NAME: &'static str = "PodokesResultGrid";
        type Type = super::ResultGrid;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for ResultGrid {}
    impl WidgetImpl for ResultGrid {}
    impl BinImpl for ResultGrid {}
}

glib::wrapper! {
    /// The grid.
    pub struct ResultGrid(ObjectSubclass<imp::ResultGrid>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// The widgets of a workload: its name and its two values.
#[derive(Clone, Debug)]
pub struct Row {
    line: gtk::Box,
    workload: SteadySize,
    values: SteadySize,
    code: gtk::Label,
    name: gtk::Label,
    tiles: [GridTile; 2],
}

impl Row {
    fn new() -> Self {
        let label = |class: &str| {
            gtk::Label::builder()
                .xalign(0.0)
                .wrap(true)
                .css_classes([class])
                .build()
        };
        let (code, name) = (label("grid-code"), label("grid-name"));
        code.add_css_class("monospace");
        // One sentence is read in their place.
        let names = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .valign(gtk::Align::Center)
            .spacing(2)
            .accessible_role(gtk::AccessibleRole::Presentation)
            .build();
        names.append(&code);
        names.append(&name);
        let workload = SteadySize::new(&names, Wish::Usual, gtk::AccessibleRole::RowHeader);
        let tiles = [GridTile::default(), GridTile::default()];
        let values = gtk::Box::builder()
            .spacing(8)
            .homogeneous(true)
            .hexpand(true)
            .build();
        for tile in &tiles {
            values.append(tile);
        }
        // A long remark wraps before the name does.
        let values = SteadySize::new(&values, Wish::Least, gtk::AccessibleRole::Generic);
        let line = gtk::Box::builder().spacing(8).build();
        line.append(&workload);
        line.append(&values);
        Self {
            line,
            workload,
            values,
            code,
            name,
            tiles,
        }
    }

    fn show(&self, row: &result_grid::Row) {
        self.code.set_label(&row.code);
        self.name.set_label(&row.name);
        self.workload.set_tooltip_text(Some(&row.tooltip));
        self.workload
            .update_property(&[gtk::accessible::Property::Label(&row.sentence)]);
        for (tile, value) in self.tiles.iter().zip([&row.reading, &row.writing]) {
            tile.show(value);
        }
    }
}

impl ResultGrid {
    /// Shows `grid`; without one there is nothing.
    pub(super) fn show(&self, grid: Option<&result_grid::ResultGrid>) {
        let imp = self.imp();
        self.set_visible(grid.is_some());
        let Some(grid) = grid else {
            return;
        };
        for (label, head) in [&imp.repeats, &imp.reading, &imp.writing]
            .into_iter()
            .zip(&grid.heads)
        {
            label.set_label(head);
        }
        let mut rows = imp.rows.borrow_mut();
        while rows.len() < grid.rows.len() {
            let row = Row::new();
            imp.first_column.add_widget(&row.workload);
            imp.values.add_widget(&row.values);
            // The row is as high as its texts are.
            imp.table.append(&SteadySize::new(
                &row.line,
                Wish::Usual,
                gtk::AccessibleRole::Row,
            ));
            rows.push(row);
        }
        for (widgets, row) in rows.iter().zip(&grid.rows) {
            widgets.show(row);
        }
        drop(rows);
        self.set_narrow(imp.is_narrow.get());
    }

    pub(super) fn set_narrow(&self, narrow: bool) {
        let imp = self.imp();
        imp.is_narrow.set(narrow);
        let (orientation, mode) = if narrow {
            (gtk::Orientation::Vertical, gtk::SizeGroupMode::None)
        } else {
            (gtk::Orientation::Horizontal, gtk::SizeGroupMode::Horizontal)
        };
        imp.first_column.set_mode(mode);
        imp.values.set_mode(mode);
        super::set_class(self, "narrow", narrow);
        imp.head.set_orientation(orientation);
        for row in imp.rows.borrow().iter() {
            row.line.set_orientation(orientation);
        }
    }
}
