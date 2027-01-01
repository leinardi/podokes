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
//! shows a [`ResultView`] and what the history has beside it. Its note is written while it is typed, and nothing that
//! closes the dialog drops it silently; what its menu does is done by the window.

use std::{rc::Rc, time::Duration};

use adw::{prelude::*, subclass::prelude::*};
use bench::{file::RunId, record::ChangeError};
use gtk::{
    gio,
    glib::{self, clone},
};

use super::Window;
use crate::{
    beside::Beside, draft::Next, history_view::Obstacle, result_view::ResultView,
    words::history as words,
};

/// How long nothing is typed before the note is written.
const REST: Duration = Duration::from_millis(500);

/// The answers to "The Note Is Not Saved".
const KEEP: &str = "keep";
const AGAIN: &str = "again";
const DISCARD: &str = "discard";

/// What is done once the dialog is closed.
type Then = Box<dyn FnOnce()>;

mod imp {
    use std::cell::{Cell, OnceCell, RefCell};

    use adw::{prelude::*, subclass::prelude::*};
    use bench::{file::RunId, record::ChangeError};
    use gtk::{
        gdk, gio,
        glib::{self, clone},
    };

    use super::{
        super::{
            answer_card::AnswerCard, block_sizes::BlockSizes, results_table::ResultsTable,
            write_curve::WriteCurve,
        },
        Then,
    };
    use crate::{draft::Draft, result_view::ResultView};

    #[derive(Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(resource = "/com/leinardi/Podokes/ui/result_dialog.ui")]
    #[properties(wrapper_type = super::ResultDialog)]
    pub struct ResultDialog {
        #[template_child]
        pub toasts: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub menu: TemplateChild<gtk::MenuButton>,
        #[template_child]
        pub menu_of_result: TemplateChild<gio::Menu>,
        #[template_child]
        pub menu_of_baseline: TemplateChild<gio::Menu>,
        #[template_child]
        pub deleted: TemplateChild<adw::Banner>,
        #[template_child]
        pub scroller: TemplateChild<gtk::ScrolledWindow>,
        #[template_child]
        pub note: TemplateChild<adw::EntryRow>,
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
        /// The record of the test.
        pub(super) id: OnceCell<RunId>,
        /// What is shown, without what the history has beside it.
        pub(super) view: OnceCell<ResultView>,
        pub(super) draft: RefCell<Draft>,
        /// Whether the field follows the history, and is not typed in.
        pub(super) is_following: Cell<bool>,
        /// Whether the history lets the note be changed.
        pub(super) can_write: Cell<bool>,
        /// What writes the note when nothing is typed for a while.
        pub(super) rest: RefCell<Option<glib::SourceId>>,
        /// Why the note could not be written.
        pub(super) error: RefCell<Option<ChangeError>>,
        /// The question about that, while it is open.
        pub(super) question: glib::WeakRef<adw::AlertDialog>,
        /// What is done once the dialog is closed.
        pub(super) then: RefCell<Option<Then>>,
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
            super::install_actions(klass);
            // The window behind a dialog gets no key, so it cannot answer this one.
            klass.add_binding_action(
                gdk::Key::s,
                gdk::ModifierType::SHIFT_MASK | gdk::ModifierType::CONTROL_MASK,
                "result.share",
            );
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for ResultDialog {
        fn constructed(&self) {
            self.parent_constructed();
            self.answer.be_in_dialog();
            let obj = self.obj();
            self.answer.connect_shows_grid_notify(clone!(
                #[weak]
                obj,
                move |_| obj.show_table()
            ));
            self.note.connect_changed(clone!(
                #[weak]
                obj,
                move |note| obj.typed(&note.text())
            ));
            // Escape, the close button, or that of the window, while something is not written: a window with a dialog
            // closes that first, and stays.
            obj.connect_close_attempt(|dialog| dialog.leave(None));
        }

        fn dispose(&self) {
            if let Some(rest) = self.rest.take() {
                rest.remove();
            }
        }
    }

    impl WidgetImpl for ResultDialog {}
    impl AdwDialogImpl for ResultDialog {}
}

glib::wrapper! {
    /// The dialog.
    pub struct ResultDialog(ObjectSubclass<imp::ResultDialog>)
        @extends adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}

/// The actions of the menu and of the buttons, on the test that is shown.
fn install_actions(class: &mut <imp::ResultDialog as ObjectSubclass>::Class) {
    class.install_action("result.run-again", None, |dialog, _, _| {
        dialog.leave_for(|window, id| window.repeat_result(&id));
    });
    class.install_action_async("result.share", None, |dialog, _, _| async move {
        // A note that is still typed is shared as it is now: "Share Result" follows what is written.
        dialog.forget_rest();
        let next = dialog.imp().draft.borrow_mut().rested();
        dialog.go_on(next);
        if let Some((window, id)) = dialog.window().zip(dialog.id()) {
            window.share(id).await;
        }
    });
    class.install_action_async("result.mark-baseline", None, |dialog, _, _| async move {
        if let Some((window, id)) = dialog.window().zip(dialog.id()) {
            dialog.tell(&window.mark_baseline(id).await);
        }
    });
    class.install_action_async("result.remove-baseline", None, |dialog, _, _| async move {
        if let Some((window, id)) = dialog.window().zip(dialog.id()) {
            dialog.tell(&window.remove_baseline(id).await);
        }
    });
    class.install_action("result.compare-baseline", None, |dialog, _, _| {
        dialog.leave_for(|window, id| {
            glib::spawn_future_local(clone!(
                #[strong]
                window,
                async move {
                    if let Some(app) = window.app() {
                        window.compare_with_baseline(&app, &id).await;
                    }
                }
            ));
        });
    });
    class.install_action("result.delete", None, |dialog, _, _| {
        dialog.leave_for(|window, id| {
            glib::spawn_future_local(clone!(
                #[strong]
                window,
                async move {
                    window.delete_results(vec![id]).await;
                }
            ));
        });
    });
}

impl ResultDialog {
    /// The dialog of the record `id`, which `view` shows, with what the history has `beside` it. A quick test is shown as
    /// `settings` say.
    pub(super) fn new(
        id: RunId,
        view: ResultView,
        beside: &Beside,
        settings: &gio::Settings,
    ) -> Self {
        let dialog: Self = glib::Object::builder()
            .property("title", &view.title)
            .build();
        let imp = dialog.imp();
        imp.table.show(view.table.clone());
        imp.block_sizes.show(view.block_sizes.as_ref());
        imp.write_curve
            .show(view.write.clone().map(Rc::new).as_ref());
        dialog.action_set_enabled("result.share", view.answer.has_values);
        imp.id.get_or_init(|| id);
        imp.view.get_or_init(|| view);
        dialog.show(beside, false, false);
        imp.answer.follow(settings);
        dialog
    }

    /// Shows the table, if there is one, unless the grid is in its place. Its open rows stay open.
    fn show_table(&self) {
        let imp = self.imp();
        let has_table = imp.view.get().is_some_and(|view| view.table.is_some());
        imp.table.set_visible(has_table && !imp.answer.shows_grid());
    }

    /// Presses the toggle of `view`, and gives whether the switch is there.
    #[cfg(test)]
    pub(crate) fn press_view(&self, view: crate::settings::QuickView) -> bool {
        self.imp().answer.press_view(view)
    }

    /// The record that is shown.
    pub(crate) fn id(&self) -> Option<RunId> {
        self.imp().id.get().cloned()
    }

    fn window(&self) -> Option<Window> {
        self.root().and_downcast()
    }

    /// Shows what the history has `beside` the test, which `can_repeat` or not, and `can_compare` with a baseline.
    pub(super) fn show(&self, beside: &Beside, can_repeat: bool, can_compare: bool) {
        let imp = self.imp();
        if let Some(view) = imp.view.get() {
            imp.answer.show(&view.answer_beside(beside));
        }
        if imp.draft.borrow_mut().follow(&beside.note) {
            imp.is_following.set(true);
            imp.note.set_text(&beside.note);
            imp.is_following.set(false);
        }
        imp.deleted.set_revealed(false);
        imp.can_write.set(beside.obstacle.is_none());
        let why = beside.obstacle.map(Obstacle::why);
        imp.note.set_tooltip_text(why.as_deref());
        let menu: &gio::MenuModel = if beside.is_baseline {
            imp.menu_of_baseline.upcast_ref()
        } else {
            imp.menu_of_result.upcast_ref()
        };
        // Another popover is made for each one that is set, and the one that is open is gone.
        if imp.menu.menu_model().as_ref() != Some(menu) {
            imp.menu.set_menu_model(Some(menu));
        }
        self.action_set_enabled("result.run-again", can_repeat);
        self.action_set_enabled("result.compare-baseline", can_compare);
        self.action_set_enabled("result.mark-baseline", beside.can_mark());
        self.action_set_enabled("result.remove-baseline", beside.can_unmark());
        // It needs no notes and baselines.
        let can_delete = matches!(beside.obstacle, None | Some(Obstacle::Marks));
        self.action_set_enabled("result.delete", can_delete);
        self.show_draft();
    }

    /// The test was deleted elsewhere. Gives whether the dialog stays, since its note is not written.
    pub(super) fn outlive_result(&self) -> bool {
        let imp = self.imp();
        if !imp.draft.borrow().is_unsaved() {
            self.drop_now();
            return false;
        }
        imp.deleted.set_revealed(true);
        for action in [
            "result.share",
            "result.run-again",
            "result.mark-baseline",
            "result.remove-baseline",
            "result.compare-baseline",
            "result.delete",
        ] {
            self.action_set_enabled(action, false);
        }
        self.show_draft();
        true
    }

    /// Closes the dialog, whatever was typed.
    pub(super) fn drop_now(&self) {
        if let Some(question) = self.imp().question.upgrade() {
            question.force_close();
        }
        self.imp().then.take();
        self.force_close();
    }

    /// Closes the dialog once its note is written, and does `then` after that. None is for the user who closes it, which
    /// takes back nothing that was to follow.
    pub(super) fn leave(&self, then: Option<Then>) {
        let imp = self.imp();
        if then.is_some() {
            imp.then.replace(then);
        }
        // What it would write is written now.
        self.forget_rest();
        let next = imp.draft.borrow_mut().leave();
        self.go_on(next);
    }

    /// Writes nothing by itself any more, until something is typed.
    fn forget_rest(&self) {
        if let Some(rest) = self.imp().rest.take() {
            rest.remove();
        }
    }

    /// Closes the dialog as [`Self::leave`] does, and lets its window do `then` with the test.
    fn leave_for(&self, then: impl FnOnce(&Window, RunId) + 'static) {
        if let Some((window, id)) = self.window().zip(self.id()) {
            self.leave(Some(Box::new(move || then(&window, id))));
        }
    }

    fn typed(&self, text: &str) {
        let imp = self.imp();
        if imp.is_following.get() {
            return;
        }
        self.forget_rest();
        let is_news = imp.draft.borrow_mut().typed(text);
        if is_news {
            let rest = glib::timeout_add_local_once(
                REST,
                clone!(
                    #[weak(rename_to = dialog)]
                    self,
                    move || {
                        dialog.imp().rest.take();
                        let next = dialog.imp().draft.borrow_mut().rested();
                        dialog.go_on(next);
                    }
                ),
            );
            imp.rest.replace(Some(rest));
        }
        self.show_draft();
    }

    /// Does what the note asks for.
    fn go_on(&self, next: Next) {
        match next {
            Next::Stay => {}
            Next::Write(text) => self.write(text),
            Next::Leave => {
                let then = self.imp().then.take();
                self.force_close();
                if let Some(then) = then {
                    then();
                }
                return;
            }
            Next::Ask => self.ask(),
            Next::Tell => self.tell(&words::not_changed()),
        }
        self.show_draft();
    }

    fn write(&self, text: String) {
        let app = self.window().and_then(|window| window.app());
        let Some((app, id)) = app.zip(self.id()) else {
            return;
        };
        glib::spawn_future_local(clone!(
            #[weak(rename_to = dialog)]
            self,
            async move {
                let answer = app.save_note(id, text).await;
                dialog.written(answer.err());
            }
        ));
    }

    fn written(&self, error: Option<ChangeError>) {
        let imp = self.imp();
        if let Some(error) = &error {
            tracing::warn!("The note is not written: {error}");
        }
        let next = imp.draft.borrow_mut().written(error.is_none());
        imp.error.replace(error);
        self.go_on(next);
    }

    /// Shows whether the note is being written, and lets the dialog close by itself only when it is.
    fn show_draft(&self) {
        let imp = self.imp();
        let (is_leaving, is_unsaved) = {
            let draft = imp.draft.borrow();
            (draft.is_leaving(), draft.is_unsaved())
        };
        self.set_can_close(!is_unsaved);
        imp.note.set_title(&if is_leaving {
            words::saving()
        } else {
            words::note()
        });
        let is_deleted = imp.deleted.is_revealed();
        imp.note.set_editable(!is_deleted);
        // What was typed can still be read and copied.
        let can_write = imp.can_write.get() || is_unsaved;
        imp.note.set_sensitive(can_write && !is_leaving);
    }

    /// "The Note Is Not Saved".
    fn ask(&self) {
        let imp = self.imp();
        let Some((heading, body)) = imp.error.borrow().as_ref().map(words::note_not_saved) else {
            return;
        };
        let alert = adw::AlertDialog::new(Some(&heading), Some(&body));
        alert.add_responses(&[
            (KEEP, &words::keep_editing()),
            (AGAIN, &words::try_again()),
            (DISCARD, &words::discard()),
        ]);
        alert.set_response_appearance(DISCARD, adw::ResponseAppearance::Destructive);
        alert.set_default_response(Some(KEEP));
        alert.set_close_response(KEEP);
        alert.connect_response(
            None,
            clone!(
                #[weak(rename_to = dialog)]
                self,
                move |_, response| dialog.answered(response)
            ),
        );
        imp.question.set(Some(&alert));
        alert.present(Some(self));
    }

    fn answered(&self, response: &str) {
        let imp = self.imp();
        if imp.question.upgrade().is_none() {
            // It was answered before it closed.
            return;
        }
        imp.question.set(None);
        let next = match response {
            AGAIN => imp.draft.borrow_mut().leave(),
            DISCARD => imp.draft.borrow_mut().discard(),
            _ => {
                imp.draft.borrow_mut().keep();
                // Nothing follows any more.
                imp.then.take();
                self.show_draft();
                imp.note.grab_focus();
                return;
            }
        };
        self.go_on(next);
    }

    /// Shows `text` in a toast of the dialog, which is over those of the window.
    fn tell(&self, text: &str) {
        self.imp()
            .toasts
            .add_toast(super::toast::toast(text, None, None));
    }

    /// How far it is scrolled down, and how much of it is outside.
    #[cfg(test)]
    pub(super) fn scrolled(&self) -> (f64, f64) {
        let place = self.imp().scroller.vadjustment();
        (place.value(), place.upper() - place.page_size())
    }

    /// What the button of the menu opens.
    #[cfg(test)]
    pub(crate) fn menu(&self) -> Option<gtk::Popover> {
        self.imp().menu.popover()
    }

    /// Types `text` as the note.
    #[cfg(test)]
    pub(crate) fn type_note(&self, text: &str) {
        self.imp().note.set_text(text);
    }

    /// The field of the note: its title, its text, and whether something can be typed.
    #[cfg(test)]
    pub(crate) fn note(&self) -> (String, String, bool) {
        let note = &self.imp().note;
        (
            note.title().into(),
            note.text().into(),
            note.is_sensitive() && note.is_editable(),
        )
    }

    /// Answers the question about the note with `response`, if it is open.
    #[cfg(test)]
    pub(crate) fn answer_question(&self, response: &str) -> bool {
        let question = self.imp().question.upgrade();
        if let Some(question) = &question {
            question.emit_by_name::<()>("response", &[&response]);
            question.force_close();
        }
        question.is_some()
    }
}
