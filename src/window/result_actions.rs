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

//! What the window does with a result: it opens it, keeps its dialog as the history is, and does what its menu and the
//! buttons of an answer say (ui.md, "Result dialog" and "Baselines").

use adw::{prelude::*, subclass::prelude::*};
use bench::{file::RunId, state::Direction};
use gtk::glib::{self, clone};

use super::{
    Window, comparison_dialog::ComparisonDialog, imp, result_dialog::ResultDialog,
    share_dialog::ShareDialog,
};
use crate::{
    application::{Application, results::Again},
    history_worker::Changed,
    shell::Content,
    words::{comparison, history as words, share},
};

/// The actions on the test that has just ended.
pub(super) fn install_actions(class: &mut <imp::Window as ObjectSubclass>::Class) {
    class.install_action_async("win.mark-baseline", None, |window, _, _| async move {
        let id = window.app().and_then(|app| app.shown_record());
        if let Some(id) = id.filter(|_| !window.has_dialog()) {
            let said = window.mark_baseline(id).await;
            window.toast(&said, None);
        }
    });
    class.install_action_async("win.compare-baseline", None, |window, _, _| async move {
        if let Some(app) = window.app()
            && let Some(id) = app.shown_record()
        {
            window.compare_with_baseline(&app, &id).await;
        }
    });
    // The button of the answer, which is insensitive without a record.
    class.install_action_async("win.share-test", None, |window, _, _| async move {
        let id = window.app().and_then(|app| app.record_to_share());
        if let Some(id) = id.filter(|_| !window.has_dialog()) {
            window.share(id).await;
        }
    });
    // The shortcut, for the result that is open and else for the test that has ended.
    class.install_action("win.share", None, |window, _, _| {
        let is_shown = |dialog: &ResultDialog| {
            window.visible_dialog().as_ref() == Some(dialog.upcast_ref::<adw::Dialog>())
        };
        if let Some(dialog) = window.open_result().filter(is_shown) {
            // Nothing happens where its button is insensitive.
            let _ = dialog.activate_action("result.share", None);
        } else if window
            .app()
            .is_some_and(|app| *app.shell().content() == Content::Test)
        {
            let _ = WidgetExt::activate_action(window, "win.share-test", None);
        }
    });
}

impl Window {
    /// Opens the result of the record `id`, which is read again: it has more than the history keeps in memory.
    pub(crate) async fn show_result(&self, id: RunId) {
        let Some(app) = self.app() else {
            return;
        };
        // A shortcut acts only while no dialog is open (ui.md, rule 6), and so does a second click.
        if self.has_dialog() {
            return;
        }
        let view = app.result(id.clone()).await;
        let Some((view, beside)) = view.zip(app.beside(&id)) else {
            self.toast(&words::cannot_open(), None);
            return app.load_history().await;
        };
        if !self.has_dialog() {
            let dialog = ResultDialog::new(id, view, &beside, app.settings());
            self.imp().result.set(Some(&dialog));
            dialog.present(Some(self));
            self.update_result(&app);
        }
    }

    /// The dialog of a result, while it is open. One that was told to close is still on the screen for a moment, but not
    /// among the dialogs of the window.
    pub(crate) fn open_result(&self) -> Option<ResultDialog> {
        let result = self.imp().result.upgrade()?;
        let is_open = self
            .dialogs()
            .iter::<adw::Dialog>()
            .flatten()
            .any(|dialog| dialog == *result.upcast_ref::<adw::Dialog>());
        is_open.then_some(result)
    }

    /// Shows in the buttons of the page and in the open result what the history has now.
    pub(super) fn update_result(&self, app: &Application) {
        let shown = app.shown_record();
        let beside = shown.as_ref().and_then(|id| app.beside(id));
        let can_mark = beside.is_some_and(|beside| beside.can_mark());
        self.action_set_enabled("win.mark-baseline", can_mark);
        let can_compare = shown.is_some_and(|id| app.with_baseline(&id).is_some());
        self.action_set_enabled("win.compare-baseline", can_compare);
        self.action_set_enabled("win.share-test", app.record_to_share().is_some());
        self.update_share(app);
        if let Some(comparison) = self
            .imp()
            .comparison
            .upgrade()
            .filter(|_| app.knows_history())
        {
            comparison.follow(|compared| app.marks_of(&compared.run.id));
        }
        let Some(dialog) = self.open_result() else {
            return;
        };
        let Some(id) = dialog.id().filter(|_| app.knows_history()) else {
            return;
        };
        if let Some(beside) = app.beside(&id) {
            dialog.show(
                &beside,
                app.can_repeat(&id),
                app.with_baseline(&id).is_some(),
            );
        } else if !dialog.outlive_result() {
            self.toast(&words::was_deleted(), None);
        }
    }

    /// Closes the result that is open, whatever was typed there, what is shared of it, and the comparison.
    pub(crate) fn drop_result(&self) {
        self.drop_share();
        if let Some(dialog) = self.imp().result.upgrade() {
            dialog.drop_now();
        }
        self.drop_comparison();
    }

    /// Opens "Share Result" for the result `id`, over its dialog if that is open.
    pub(crate) async fn share(&self, id: RunId) {
        let Some(app) = self.app() else {
            return;
        };
        // A second click finds the dialog of the first.
        let is_free = |window: &Self| {
            let result = window.open_result().map(Cast::upcast::<adw::Dialog>);
            window.visible_dialog() == result
        };
        if !is_free(self) {
            return;
        }
        let Some(shared) = app.share(id.clone()).await else {
            self.toast(&share::cannot_share(), None);
            return app.load_history().await;
        };
        if is_free(self) {
            let dialog = ShareDialog::new(id, shared, app.settings().clone());
            self.imp().share.set(Some(&dialog));
            dialog.present(Some(self));
            self.update_share(&app);
        }
    }

    /// Shows the note that the shared result has now, and whether files can be saved. The note of one that is gone stays.
    fn update_share(&self, app: &Application) {
        if let Some(dialog) = self.imp().share.upgrade()
            && let Some(id) = dialog.id()
        {
            let note = match app.marks_of(id) {
                Some((note, _)) => note,
                None => dialog.note(),
            };
            dialog.follow(note, !app.is_testing());
        }
    }

    /// "Share Result", while it is open.
    pub(crate) fn share_dialog(&self) -> Option<ShareDialog> {
        self.imp().share.upgrade().filter(WidgetExt::is_mapped)
    }

    fn drop_share(&self) {
        if let Some(dialog) = self.imp().share.upgrade() {
            dialog.force_close();
        }
    }

    fn drop_comparison(&self) {
        if let Some(dialog) = self.imp().comparison.upgrade() {
            dialog.force_close();
        }
    }

    /// Opens the comparison of the results `ids`, whose records are read again.
    pub(crate) async fn compare_results(&self, ids: Vec<RunId>) {
        let Some(app) = self.app().filter(|_| !self.has_dialog()) else {
            return;
        };
        let runs = app.compare(ids).await;
        if !self.has_dialog() {
            let dialog = ComparisonDialog::new(runs, app.now_ms());
            self.imp().comparison.set(Some(&dialog));
            dialog.present(Some(self));
        }
    }

    /// Opens the comparison of the result `id` with the baseline of its place.
    pub(super) async fn compare_with_baseline(&self, app: &Application, id: &RunId) {
        if let Some(ids) = app.with_baseline(id) {
            self.compare_results(ids).await;
        }
    }

    /// Shows the values of `direction` in the comparison that is open.
    pub(crate) fn show_compared(&self, direction: Direction) {
        if let Some(dialog) = self.imp().comparison.upgrade() {
            dialog.choose(direction);
        }
    }

    /// The comparison that is open.
    #[cfg(test)]
    pub(crate) fn comparison(&self) -> Option<ComparisonDialog> {
        let dialog = self.imp().comparison.upgrade();
        dialog.filter(WidgetExt::is_mapped)
    }

    /// Closes the dialogs of results and of tests to come, and then does `then`. A note that is not written yet is
    /// written before, and when that fails the user decides.
    pub(super) fn leave_dialogs(&self, then: impl FnOnce(&Self) + 'static) {
        self.drop_start();
        self.drop_share();
        self.drop_comparison();
        self.drop_menu_dialog();
        match self.open_result() {
            Some(dialog) => dialog.leave(Some(Box::new(clone!(
                #[weak(rename_to = window)]
                self,
                move || then(&window)
            )))),
            None => then(self),
        }
    }

    /// Makes the result `id` the baseline of its place, and gives what is said of that.
    pub(super) async fn mark_baseline(&self, id: RunId) -> String {
        let Some(app) = self.app() else {
            return words::not_changed();
        };
        let result = app.kind_and_place(&id);
        match app.mark_baseline(id).await.map(|_| result) {
            Ok(Some((kind, place))) => comparison::marked(kind, &place),
            Ok(None) => words::not_changed(),
            Err(error) => {
                tracing::warn!("The baseline is not marked: {error}");
                words::not_changed()
            }
        }
    }

    /// Makes the result `id` one like others, and gives what is said of that.
    pub(super) async fn remove_baseline(&self, id: RunId) -> String {
        let Some(app) = self.app() else {
            return words::not_changed();
        };
        match app.remove_baseline(id).await {
            Ok(_) => comparison::unmarked(),
            Err(error) => {
                tracing::warn!("The baseline is not removed: {error}");
                words::not_changed()
            }
        }
    }

    /// Deletes the results `ids`, which the toast can undo. Gives whether that was done.
    pub(super) async fn delete_results(&self, ids: Vec<RunId>) -> bool {
        let Some(app) = self.app() else {
            return false;
        };
        let count = ids.len();
        match app.delete_results(ids).await {
            Ok(Changed::Deleted(ticket, count)) => {
                self.offer_undo(ticket, count);
                true
            }
            Ok(_) => true,
            Err(error) => {
                tracing::warn!("The results are not deleted: {error}");
                self.toast(&words::not_deleted(count), None);
                false
            }
        }
    }

    /// Shows the place of the result `id` and runs its test there again.
    pub(super) fn repeat_result(&self, id: &RunId) {
        let Some(app) = self.app() else {
            return;
        };
        match app.repeat(id) {
            Again::Started => {}
            Again::Asks(target, setup) => {
                self.refresh();
                self.open_start_at(*target, setup);
            }
            Again::Cannot => self.refresh(),
        }
        self.show_content();
    }
}
