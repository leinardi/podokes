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

//! The speed over time of a sustained write as a card: the graph, and the notes below it.

use std::rc::Rc;

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

use super::notes;
use crate::live_write as model;

mod imp {
    use std::{cell::RefCell, rc::Rc};

    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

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

    impl ObjectImpl for WriteCurve {}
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
        let is_shown = |curve: &Rc<model::WriteCurve>| {
            let shown = imp.shown.borrow();
            shown.as_ref().is_some_and(|shown| Rc::ptr_eq(shown, curve))
        };
        let Some(curve) = curve.filter(|curve| !is_shown(curve)) else {
            return;
        };
        let old = imp.shown.replace(Some(Rc::clone(curve)));
        imp.caption.set_label(&curve.caption);
        imp.graph.draw(curve.graph.clone());
        if old.is_none_or(|old| old.notes != curve.notes) {
            notes::fill(&imp.notes, curve.notes.iter());
        }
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
