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

//! `PodokesResultsTable`: the card with the values of a test (ui.md, "The results table"). It shows a
//! [`ResultsTable`](crate::results_table::ResultsTable) and knows nothing of where that comes from.

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

use super::{notes, result_row::ResultRow};
use crate::results_table;

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::glib;

    use super::super::result_row::ResultRow;
    use crate::results_table;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/results_table.ui")]
    pub struct ResultsTable {
        #[template_child]
        pub head: TemplateChild<gtk::Box>,
        #[template_child]
        pub writing: TemplateChild<gtk::Label>,
        #[template_child]
        pub rows: TemplateChild<gtk::Box>,
        #[template_child]
        pub notes: TemplateChild<gtk::Box>,
        pub(super) is_narrow: Cell<bool>,
        /// The rows, which stay, and with them the focus and what is open.
        pub(super) kept: RefCell<Vec<ResultRow>>,
        /// What is shown.
        pub(super) shown: RefCell<Option<results_table::ResultsTable>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ResultsTable {
        const NAME: &'static str = "PodokesResultsTable";
        type Type = super::ResultsTable;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for ResultsTable {}
    impl WidgetImpl for ResultsTable {}
    impl BinImpl for ResultsTable {}
}

glib::wrapper! {
    /// The table.
    pub struct ResultsTable(ObjectSubclass<imp::ResultsTable>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl ResultsTable {
    /// Shows `table`; without one there is nothing.
    pub(super) fn show(&self, table: Option<results_table::ResultsTable>) {
        let imp = self.imp();
        self.set_visible(table.is_some());
        let Some(table) = table else {
            return;
        };
        let old = imp.shown.take();
        imp.writing.set_label(&table.writing);
        let mut kept = imp.kept.borrow_mut();
        while kept.len() > table.rows.len()
            && let Some(row) = kept.pop()
        {
            imp.rows.remove(&row);
        }
        while kept.len() < table.rows.len() {
            let row = ResultRow::new();
            row.set_narrow(imp.is_narrow.get());
            imp.rows.append(&row);
            kept.push(row);
        }
        for (widget, row) in kept.iter().zip(&table.rows) {
            widget.show(row);
        }
        if old.is_none_or(|old| old.notes != table.notes) {
            notes::fill(&imp.notes, table.notes.iter());
        }
        imp.shown.replace(Some(table));
    }

    /// Closes the rows, for another test.
    pub(super) fn close_rows(&self) {
        for row in self.imp().kept.borrow().iter() {
            row.set_open(false);
        }
    }

    /// The row `index`.
    #[cfg(test)]
    pub(super) fn row(&self, index: usize) -> ResultRow {
        self.imp().kept.borrow().get(index).cloned().expect("a row")
    }

    pub(super) fn set_narrow(&self, narrow: bool) {
        let imp = self.imp();
        imp.is_narrow.set(narrow);
        imp.head.set_visible(!narrow);
        for row in imp.kept.borrow().iter() {
            row.set_narrow(narrow);
        }
    }
}
