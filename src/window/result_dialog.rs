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

//! `PodokesResultDialog`: a test of the past (ui.md, "Result dialog"), with the widgets of the page of a test. It
//! shows a [`ResultView`].

use std::rc::Rc;

#[cfg(test)]
use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::glib;

use crate::result_view::ResultView;

mod imp {
    use std::cell::Cell;

    use adw::{prelude::*, subclass::prelude::*};
    use gtk::glib;

    use super::super::{
        answer_card::AnswerCard, block_sizes::BlockSizes, results_table::ResultsTable,
        write_curve::WriteCurve,
    };

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(resource = "/com/leinardi/Podokes/ui/result_dialog.ui")]
    #[properties(wrapper_type = super::ResultDialog)]
    pub struct ResultDialog {
        #[template_child]
        pub scroller: TemplateChild<gtk::ScrolledWindow>,
        #[template_child]
        pub answer: TemplateChild<AnswerCard>,
        #[template_child]
        pub table: TemplateChild<ResultsTable>,
        #[template_child]
        pub block_sizes: TemplateChild<BlockSizes>,
        #[template_child]
        pub write_curve: TemplateChild<WriteCurve>,
        /// Whether what is beside each other goes below each other.
        #[property(get, set = Self::set_narrow)]
        pub narrow: Cell<bool>,
    }

    impl ResultDialog {
        fn set_narrow(&self, narrow: bool) {
            self.narrow.set(narrow);
            self.answer.set_narrow(narrow);
            self.table.set_narrow(narrow);
            self.block_sizes.set_narrow(narrow);
            self.write_curve.set_narrow(narrow);
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ResultDialog {
        const NAME: &'static str = "PodokesResultDialog";
        type Type = super::ResultDialog;
        type ParentType = adw::Dialog;

        fn class_init(klass: &mut Self::Class) {
            AnswerCard::ensure_type();
            BlockSizes::ensure_type();
            ResultsTable::ensure_type();
            WriteCurve::ensure_type();
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for ResultDialog {}
    impl WidgetImpl for ResultDialog {}
    impl AdwDialogImpl for ResultDialog {}
}

glib::wrapper! {
    /// The dialog.
    pub struct ResultDialog(ObjectSubclass<imp::ResultDialog>)
        @extends adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}

impl ResultDialog {
    pub(super) fn new(view: ResultView) -> Self {
        let dialog: Self = glib::Object::builder()
            .property("title", view.title)
            .build();
        let imp = dialog.imp();
        imp.answer.hide_actions();
        imp.answer.show(&view.answer);
        imp.table.show(view.table);
        imp.block_sizes.show(view.block_sizes.as_ref());
        imp.write_curve.show(view.write.map(Rc::new).as_ref());
        dialog
    }

    /// How far it is scrolled down, and how much of it is outside.
    #[cfg(test)]
    pub(super) fn scrolled(&self) -> (f64, f64) {
        let place = self.imp().scroller.vadjustment();
        (place.value(), place.upper() - place.page_size())
    }
}
