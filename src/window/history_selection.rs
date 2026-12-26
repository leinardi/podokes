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

//! What the window does with the page of the history: it opens it for a search or for one drive, lets results be
//! selected, and deletes those, which a toast can undo (ui.md, "Selecting, comparing and deleting").

use std::{cell::Cell, rc::Rc};

use adw::{prelude::*, subclass::prelude::*};
use bench::{file::RunId, record::ChangeError};
use gtk::{
    gdk,
    glib::{self, clone},
};

use super::{Window, imp};
use crate::{
    application::Application,
    history::OfWhat,
    history_worker::{Change, Ticket},
    shell::Content,
    words::history as words,
};

/// How long a deletion can be undone, in seconds.
const UNDO_SECONDS: u32 = 7;

/// The actions of the history and its header bar.
pub(super) fn install_actions(class: &mut <imp::Window as ObjectSubclass>::Class) {
    // A shortcut acts only while no dialog is open (ui.md, rule 6).
    class.install_action("win.history", None, |window, _, _| {
        if !window.has_dialog() {
            window.show_history();
        }
    });
    class.install_action("win.leave-history", None, |window, _, _| {
        window.leave_history();
    });
    class.install_action("win.search-history", None, |window, _, _| {
        if !window.has_dialog() {
            window.show_history();
            window.imp().history.focus_search();
        }
    });
    class.install_action("win.drive-history", None, |window, _, _| {
        if !window.has_dialog()
            && let Some(app) = window.app()
        {
            window.show_history_of(app.selected_of_what());
        }
    });
    class.install_action("win.select-results", None, |window, _, _| {
        window.imp().history.select(Some(Vec::new()));
        window.imp().history.focus_list();
    });
    class.install_action("win.cancel-selection", None, |window, _, _| {
        window.leave_selection();
    });
    class.install_action(
        "win.toggle-result",
        Some(glib::VariantTy::STRING),
        |window, _, id| {
            let id = id.and_then(glib::Variant::str);
            if let Some(id) = id.and_then(|id| id.parse().ok()) {
                window.imp().history.toggle(&id);
            }
        },
    );
    class.install_action_async("win.compare-selected", None, |window, _, _| async move {
        let ids = window.imp().history.selected();
        window.leave_selection();
        window.compare_results(ids).await;
    });
    class.install_action_async("win.delete-selected", None, |window, _, _| async move {
        window.delete_selected().await;
    });
}

impl Window {
    /// Shows the page of the history anew when something else is looked for or selected.
    pub(super) fn follow_history(&self) {
        let imp = self.imp();
        imp.history.connect_changed(clone!(
            #[weak(rename_to = window)]
            self,
            move || {
                if let Some(app) = window.app() {
                    window.show_history_page(&app);
                }
            }
        ));
        let keys = gtk::EventControllerKey::new();
        keys.connect_key_pressed(clone!(
            #[weak(rename_to = window)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| {
                if key == gdk::Key::Escape && window.imp().selection_bar.is_visible() {
                    window.leave_selection();
                    return glib::Propagation::Stop;
                }
                glib::Propagation::Proceed
            }
        ));
        imp.content_page.add_controller(keys);
    }

    /// Shows the results of `of_what` alone, with nothing in the search.
    fn show_history_of(&self, of_what: Option<OfWhat>) {
        let history = &self.imp().history;
        history.select(None);
        history.look_for("", of_what);
        self.show_history();
    }

    /// Looks for `text` in the history.
    pub(crate) fn search_history(&self, text: &str) {
        self.imp().history.look_for(text, None);
    }

    /// Lets results of the history be selected, with `selected` as the first ones.
    pub(crate) fn select_results(&self, selected: Vec<RunId>) {
        self.imp().history.select(Some(selected));
    }

    /// Makes the page of the history as it opens.
    pub(crate) fn drop_history(&self) {
        self.imp().history.start_over();
    }

    /// Whether the button that deletes can be pressed, and its tooltip.
    #[cfg(test)]
    pub(crate) fn delete_button(&self) -> (bool, Option<String>) {
        let button = &self.imp().delete_selected;
        (button.is_sensitive(), button.tooltip_text().map(Into::into))
    }

    fn leave_selection(&self) {
        let imp = self.imp();
        imp.history.select(None);
        if imp.select_results.is_visible() {
            imp.select_results.grab_focus();
        }
    }

    /// Shows the header bar of the page: that of the selection while there is one, and otherwise the usual one, on
    /// the history with "Select". `has_results` is whether the history is shown and has a result.
    pub(super) fn show_selection(&self, app: &Application, has_results: bool) {
        let imp = self.imp();
        if !has_results && *app.shell().content() == Content::History {
            // The last one is gone.
            imp.history.select(None);
        }
        let is_selecting = has_results && imp.history.is_selecting();
        if is_selecting {
            // What was deleted elsewhere is not selected any more.
            let there = app.still_there(&imp.history.selected());
            let view = app.selection_view(&there);
            imp.history.select(Some(there));
            imp.selection_title.set_label(&view.title);
            let compare = Some(view.compare_tooltip.as_str());
            imp.compare_selected.set_tooltip_text(compare);
            let delete = Some(view.delete_tooltip.as_str());
            imp.delete_selected.set_tooltip_text(delete);
            self.action_set_enabled("win.delete-selected", view.can_delete);
            self.action_set_enabled("win.compare-selected", view.can_compare);
            imp.mixed_kinds.set_revealed(view.is_mixed);
        } else {
            self.action_set_enabled("win.delete-selected", false);
            self.action_set_enabled("win.compare-selected", false);
            imp.mixed_kinds.set_revealed(false);
        }
        imp.content_bar.set_visible(!is_selecting);
        imp.selection_bar.set_visible(is_selecting);
        imp.select_results.set_visible(has_results && !is_selecting);
        // The selection has the buttons that matter while it is open, so the banner of a test makes room (ui.md,
        // rule 15).
        let elsewhere = app.test_elsewhere().filter(|_| !is_selecting);
        imp.banner.set_revealed(elsewhere.is_some());
        if let Some(title) = elsewhere {
            imp.banner.set_title(&title);
        }
    }

    /// Deletes the results that are selected. When that is refused they are selected again.
    async fn delete_selected(&self) {
        let history = &self.imp().history;
        let ids = history.selected();
        let Some(app) = self.app().filter(|_| !ids.is_empty()) else {
            return;
        };
        history.select(None);
        history.focus_list();
        if !self.delete_results(ids.clone()).await && !history.is_selecting() {
            history.select(Some(app.still_there(&ids)));
        }
    }

    /// The toast of a deletion. As long as it is there the deletion can be undone.
    pub(super) fn offer_undo(&self, ticket: Ticket, count: usize) {
        let toast = super::toast::toast(&words::deleted(count), Some(&words::undo()), Some(self));
        toast.set_timeout(UNDO_SECONDS);
        let is_undone = Rc::new(Cell::new(false));
        toast.connect_button_clicked(clone!(
            #[weak(rename_to = window)]
            self,
            #[strong]
            is_undone,
            move |_| {
                is_undone.set(true);
                window.end_deletion(Change::Undo(ticket));
            }
        ));
        // Its button takes the toast away too.
        toast.connect_dismissed(clone!(
            #[weak(rename_to = window)]
            self,
            move |_| {
                if !is_undone.get() {
                    window.end_deletion(Change::Forget(ticket));
                }
            }
        ));
        self.imp().toasts.add_toast(toast);
    }

    /// Undoes a deletion or lets go of it, and says when an undo has brought nothing back.
    fn end_deletion(&self, end: Change) {
        let Some(app) = self.app() else {
            return;
        };
        let is_undo = matches!(end, Change::Undo(_));
        glib::spawn_future_local(clone!(
            #[weak(rename_to = window)]
            self,
            async move {
                let Err(error) = app.end_deletion(end).await else {
                    return;
                };
                tracing::warn!("A deletion is not undone or finished yet: {error}");
                // What was not removed goes later, and nobody needs to know.
                if is_undo {
                    window.toast(
                        &if matches!(error, ChangeError::Cleared) {
                            words::was_cleared()
                        } else {
                            words::not_changed()
                        },
                        None,
                    );
                }
            }
        ));
    }
}
