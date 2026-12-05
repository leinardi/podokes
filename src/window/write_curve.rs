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

//! The speed over time of a sustained write as a card: the graph, and the notes below it. Once the write has ended
//! there is a list of its speeds below the card, which is the text form of the graph.

use std::rc::Rc;

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

use super::notes;
use crate::{live_write as model, words::sustained as words};

mod imp {
    use std::{cell::RefCell, rc::Rc};

    use adw::{prelude::*, subclass::prelude::*};
    use gtk::glib;

    use super::super::graph::Graph;
    use crate::live_write as model;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/write_curve.ui")]
    pub struct WriteCurve {
        #[template_child]
        pub head: TemplateChild<gtk::Box>,
        #[template_child]
        pub caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub graph: TemplateChild<Graph>,
        #[template_child]
        pub notes: TemplateChild<gtk::Box>,
        #[template_child]
        pub list: TemplateChild<gtk::ListBox>,
        #[template_child]
        pub tens: TemplateChild<adw::ExpanderRow>,
        /// Its rows, which are made when it is opened first: there can be more than a thousand.
        pub(super) rows: RefCell<Vec<adw::ActionRow>>,
        /// What is shown.
        pub(super) shown: RefCell<Option<Rc<model::WriteCurve>>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for WriteCurve {
        const NAME: &'static str = "PodokesWriteCurve";
        type Type = super::WriteCurve;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            Graph::ensure_type();
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for WriteCurve {
        fn constructed(&self) {
            self.parent_constructed();
            let card = self.obj().downgrade();
            self.tens.connect_expanded_notify(move |_| {
                if let Some(card) = card.upgrade() {
                    card.fill_rows();
                }
            });
        }
    }
    impl WidgetImpl for WriteCurve {}
    impl BinImpl for WriteCurve {}
}

glib::wrapper! {
    /// The card.
    pub struct WriteCurve(ObjectSubclass<imp::WriteCurve>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl WriteCurve {
    /// Shows `curve`; without one there is nothing.
    pub(super) fn show(&self, curve: Option<&Rc<model::WriteCurve>>) {
        let imp = self.imp();
        self.set_visible(curve.is_some());
        // The card of a test that has ended is made anew for each view, with the same in it.
        let is_shown = |curve: &Rc<model::WriteCurve>| imp.shown.borrow().as_ref() == Some(curve);
        let Some(curve) = curve.filter(|curve| !is_shown(curve)) else {
            return;
        };
        let old = imp.shown.replace(Some(Rc::clone(curve)));
        imp.caption.set_label(&curve.caption);
        imp.graph.draw(curve.graph.clone());
        if old.is_none_or(|old| old.notes != curve.notes) {
            notes::fill(&imp.notes, curve.notes.iter());
        }
        imp.tens.set_expanded(false);
        for row in imp.rows.take() {
            imp.tens.remove(&row);
        }
        imp.list.set_visible(!curve.tens.is_empty());
        imp.tens.set_subtitle(&words::about_tens(curve.tens.len()));
    }

    /// Makes the rows of the list when it is open and has none.
    fn fill_rows(&self) {
        let imp = self.imp();
        if !imp.tens.is_expanded() || !imp.rows.borrow().is_empty() {
            return;
        }
        let shown = imp.shown.borrow().clone();
        let tens = shown.iter().flat_map(|curve| &curve.tens);
        let rows: Vec<adw::ActionRow> = tens
            .map(|ten| {
                let (title, speed) = words::ten(ten);
                adw::ActionRow::builder()
                    .title(title)
                    .subtitle(speed)
                    .css_classes(["property", "numeric"])
                    .subtitle_selectable(true)
                    .build()
            })
            .collect();
        for row in &rows {
            imp.tens.add_row(row);
        }
        imp.rows.replace(rows);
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

    /// Opens the list of the speeds, and gives how many rows it then has.
    #[cfg(test)]
    pub(super) fn open_list(&self) -> usize {
        self.imp().tens.set_expanded(true);
        self.imp().rows.borrow().len()
    }

    /// The graph.
    #[cfg(test)]
    pub(super) fn graph(&self) -> super::graph::Graph {
        self.imp().graph.get()
    }
}
