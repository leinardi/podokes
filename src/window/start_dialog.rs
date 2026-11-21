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

//! `PodokesStartDialog`: what a test does, before it is started (ui.md, "Start dialogs"). It shows a [`StartView`]
//! and keeps the target it was opened for; its button is an action of the window.

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

use super::notes;
use crate::{place_entry::Target, start_view::StartView};

mod imp {
    use std::cell::{OnceCell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::glib;

    use crate::{place_entry::Target, start_view::StartView};

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/start_dialog.ui")]
    pub struct StartDialog {
        #[template_child]
        pub text: TemplateChild<gtk::Label>,
        #[template_child]
        pub notes: TemplateChild<gtk::Box>,
        #[template_child]
        pub caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub start: TemplateChild<gtk::Button>,
        /// Where the test is to run, which nothing changes.
        pub(super) target: OnceCell<Target>,
        /// What is shown.
        pub(super) view: RefCell<Option<StartView>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for StartDialog {
        const NAME: &'static str = "PodokesStartDialog";
        type Type = super::StartDialog;
        type ParentType = adw::Dialog;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for StartDialog {}
    impl WidgetImpl for StartDialog {}
    impl AdwDialogImpl for StartDialog {}
}

glib::wrapper! {
    /// The dialog.
    pub struct StartDialog(ObjectSubclass<imp::StartDialog>)
        @extends adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}

impl StartDialog {
    /// The dialog before a test at `target`.
    pub(super) fn new(target: Target, view: StartView) -> Self {
        let dialog: Self = glib::Object::new();
        dialog.imp().target.get_or_init(|| target);
        dialog.show(view);
        dialog
    }

    /// Where the test is to run.
    pub(super) fn target(&self) -> Option<&Target> {
        self.imp().target.get()
    }

    /// How much room is below its button, in pixels: none when it is not on the screen as a whole.
    #[cfg(test)]
    pub(super) fn room_below(&self) -> Option<f32> {
        let root = self.root()?;
        let bounds = self.imp().start.compute_bounds(&root)?;
        let sheet = self.child()?.compute_bounds(&root)?;
        Some(sheet.y() + sheet.height() - bounds.y() - bounds.height())
    }

    /// Shows `view`. What is shown already keeps its widgets.
    pub(super) fn show(&self, view: StartView) {
        let imp = self.imp();
        if imp.view.borrow().as_ref() == Some(&view) {
            return;
        }
        self.set_title(&view.title);
        imp.text.set_label(&view.text);
        notes::fill(&imp.notes, view.notes.iter());
        imp.caption.set_label(&view.caption);
        imp.start.set_label(&view.button);
        imp.view.replace(Some(view));
    }
}
