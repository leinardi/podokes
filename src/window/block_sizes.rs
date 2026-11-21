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

//! The results of block sizes as two cards: the graph, and the table with the same values.

use adw::{prelude::*, subclass::prelude::*};
use bench::state::Direction;
use gtk::glib;

use super::{notes, set_class};
use crate::{
    block_sizes::{self as model, Cell},
    words::result as words,
};

mod imp {
    use std::cell::RefCell;

    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

    use super::{super::graph::Graph, RowWidgets};
    use crate::{block_sizes as model, words::graph};

    #[derive(Debug, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/block_sizes.ui")]
    pub struct BlockSizes {
        #[template_child]
        pub head: TemplateChild<gtk::Box>,
        #[template_child]
        pub caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub graph: TemplateChild<Graph>,
        #[template_child]
        pub values: TemplateChild<gtk::Grid>,
        #[template_child]
        pub reading: TemplateChild<gtk::Label>,
        #[template_child]
        pub writing: TemplateChild<gtk::Label>,
        #[template_child]
        pub notes: TemplateChild<gtk::Box>,
        /// Keeps both columns of values as wide as each other.
        pub(super) columns: gtk::SizeGroup,
        pub(super) rows: RefCell<Vec<RowWidgets>>,
        /// What is shown.
        pub(super) shown: RefCell<Option<model::BlockSizes>>,
    }

    impl Default for BlockSizes {
        fn default() -> Self {
            Self {
                head: TemplateChild::default(),
                caption: TemplateChild::default(),
                graph: TemplateChild::default(),
                values: TemplateChild::default(),
                reading: TemplateChild::default(),
                writing: TemplateChild::default(),
                notes: TemplateChild::default(),
                columns: gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal),
                rows: RefCell::default(),
                shown: RefCell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for BlockSizes {
        const NAME: &'static str = "PodokesBlockSizes";
        type Type = super::BlockSizes;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            Graph::ensure_type();
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for BlockSizes {
        fn constructed(&self) {
            self.parent_constructed();
            self.caption.set_label(&graph::median_and_range());
            self.columns.add_widget(&*self.reading);
            self.columns.add_widget(&*self.writing);
        }
    }

    impl WidgetImpl for BlockSizes {}
    impl BinImpl for BlockSizes {}
}

glib::wrapper! {
    /// The cards.
    pub struct BlockSizes(ObjectSubclass<imp::BlockSizes>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// The widgets of a cell.
#[derive(Debug)]
struct CellWidgets {
    /// What has the "now" style, and says all of it to who does not see it.
    frame: gtk::Box,
    speed: gtk::Label,
    marks: gtk::Box,
    line: gtk::Label,
}

impl CellWidgets {
    fn new() -> Self {
        let label = |classes: &[&str]| {
            gtk::Label::builder()
                .xalign(0.0)
                .css_classes(classes)
                .build()
        };
        let speed = label(&["numeric"]);
        let line = label(&["caption", "numeric"]);
        let marks = gtk::Box::builder().spacing(3).visible(false).build();
        let parts = adw::WrapBox::builder()
            .child_spacing(6)
            .line_spacing(3)
            .hexpand(true)
            .build();
        parts.append(&speed);
        parts.append(&marks);
        parts.append(&line);
        parts.update_state(&[gtk::accessible::State::Hidden(true)]);
        let frame = gtk::Box::builder()
            .hexpand(true)
            .accessible_role(gtk::AccessibleRole::Group)
            .css_classes(["result-cell"])
            .build();
        frame.append(&parts);
        Self {
            frame,
            speed,
            marks,
            line,
        }
    }

    fn show(&self, direction: Direction, cell: &Cell, sentence: &str) {
        self.speed.set_label(&cell.speed);
        set_class(&self.speed, "heading", cell.is_full_speed);
        set_class(&self.speed, "struck", cell.is_struck());
        set_class(&self.speed, "dimmed", cell.is_struck() || !cell.has_value);
        notes::fill_marks(&self.marks, &cell.marks);
        self.line.set_visible(cell.line.is_some());
        self.line
            .set_label(cell.line.as_deref().unwrap_or_default());
        set_class(&self.line, "error", cell.is_struck());
        set_class(&self.line, "dimmed", !cell.is_struck());
        set_class(&self.frame, "now", cell.is_now);
        let tooltip = (!cell.marks.is_empty())
            .then(|| words::tooltip(&words::direction(direction), &cell.marks));
        self.frame.set_tooltip_text(tooltip.as_deref());
        self.frame
            .update_property(&[gtk::accessible::Property::Label(sentence)]);
    }
}

/// The widgets of a row.
#[derive(Debug)]
struct RowWidgets {
    size: gtk::Label,
    reading: CellWidgets,
    writing: CellWidgets,
}

impl BlockSizes {
    /// Shows `blocks`; without them there is nothing.
    pub(super) fn show(&self, blocks: Option<&model::BlockSizes>) {
        let imp = self.imp();
        self.set_visible(blocks.is_some());
        let Some(blocks) = blocks.filter(|blocks| imp.shown.borrow().as_ref() != Some(*blocks))
        else {
            return;
        };
        let old = imp.shown.take();
        imp.graph.draw(blocks.graph.clone());
        let mut rows = imp.rows.borrow_mut();
        while rows.len() < blocks.rows.len() {
            let row = self.add_row(rows.len());
            rows.push(row);
        }
        for (index, (widgets, row)) in rows.iter().zip(&blocks.rows).enumerate() {
            let old = old.as_ref().and_then(|old| old.rows.get(index));
            if old == Some(row) {
                continue;
            }
            widgets.size.set_label(&row.size);
            if old.map(|old| &old.reading) != Some(&row.reading) {
                let sentence = row.sentence(Direction::Reading);
                widgets
                    .reading
                    .show(Direction::Reading, &row.reading, &sentence);
            }
            if old.map(|old| &old.writing) != Some(&row.writing) {
                let sentence = row.sentence(Direction::Writing);
                widgets
                    .writing
                    .show(Direction::Writing, &row.writing, &sentence);
            }
        }
        if old.is_none_or(|old| old.notes != blocks.notes) {
            notes::fill(&imp.notes, blocks.notes.iter());
        }
        imp.shown.replace(Some(blocks.clone()));
    }

    /// Adds the row `index`, below the head of the table.
    fn add_row(&self, index: usize) -> RowWidgets {
        let imp = self.imp();
        let row = RowWidgets {
            size: gtk::Label::builder()
                .xalign(0.0)
                .css_classes(["numeric"])
                .build(),
            reading: CellWidgets::new(),
            writing: CellWidgets::new(),
        };
        let line = i32::try_from(index).unwrap_or(i32::MAX - 1) + 1;
        imp.values.attach(&row.size, 0, line, 1, 1);
        for (column, cell) in [(1, &row.reading), (2, &row.writing)] {
            imp.values.attach(&cell.frame, column, line, 1, 1);
            imp.columns.add_widget(&cell.frame);
        }
        row
    }

    /// Whether the pointer shows the values of the graph below it.
    pub(super) fn set_reads_out(&self, reads_out: bool) {
        self.imp().graph.set_reads_out(reads_out);
    }

    pub(super) fn set_narrow(&self, narrow: bool) {
        self.imp().head.set_orientation(if narrow {
            gtk::Orientation::Vertical
        } else {
            gtk::Orientation::Horizontal
        });
    }

    /// The graph.
    #[cfg(test)]
    pub(super) fn graph(&self) -> super::graph::Graph {
        self.imp().graph.get()
    }
}
