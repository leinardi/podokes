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

//! The dialogs of the primary menu (ui.md, "History, sharing and the dialogs"): the preferences with the question before
//! the history is cleared, the support report, the keyboard shortcuts and "About Podokes".

use adw::{prelude::*, subclass::prelude::*};
use gtk::{
    gio,
    glib::{self, clone},
};

use super::{Window, imp, preferences::Preferences, report_dialog::ReportDialog};
use crate::{
    application::Application,
    config,
    words::{history, preferences as words, window as about},
};

/// The ids of the responses of "Clear the History?", in their order.
const CANCEL: &str = "cancel";
const CLEAR: &str = "clear";

const WEBSITE: &str = "https://github.com/leinardi/podokes";
const ISSUES: &str = "https://github.com/leinardi/podokes/issues";
const AUTHOR: &str = "Roberto Leinardi";

/// The items of the menu, which open nothing while a dialog is open (ui.md, rule 6), and what the preferences ask for.
pub(super) fn install_actions(class: &mut <imp::Window as ObjectSubclass>::Class) {
    class.install_action("win.preferences", None, |window, _, _| {
        if !window.has_dialog() {
            window.show_preferences();
        }
    });
    class.install_action("win.support-report", None, |window, _, _| {
        if !window.has_dialog() {
            window.show_report();
        }
    });
    class.install_action("win.shortcuts", None, |window, _, _| {
        if !window.has_dialog() {
            window.show_shortcuts();
        }
    });
    class.install_action("win.about", None, |window, _, _| {
        if !window.has_dialog() {
            window.show_about();
        }
    });
    // Its button is in the preferences.
    class.install_action("win.clear-history", None, |window, _, _| {
        window.ask_to_clear();
    });
}

impl Window {
    /// Opens `dialog`, of which there is one at a time.
    fn open_from_menu(&self, dialog: &impl IsA<adw::Dialog>) {
        let dialog = dialog.upcast_ref();
        self.imp().menu_dialog.set(Some(dialog));
        dialog.present(Some(self));
    }

    /// The dialog of the menu that is open, if it is of this type.
    pub(crate) fn menu_dialog<D: IsA<adw::Dialog> + IsA<gtk::Widget>>(&self) -> Option<D> {
        let dialog = self.imp().menu_dialog.upgrade()?;
        dialog.downcast().ok().filter(WidgetExt::is_mapped)
    }

    /// Closes the dialog of the menu.
    pub(crate) fn drop_menu_dialog(&self) {
        let dialog = self.imp().menu_dialog.upgrade();
        self.imp().menu_dialog.set(None);
        if let Some(dialog) = dialog {
            dialog.force_close();
        }
    }

    fn show_preferences(&self) {
        let Some(app) = self.app() else {
            return;
        };
        // The dialog gets settings of its own, whose handlers end with it.
        let dialog = Preferences::new(gio::Settings::new(config::APP_ID));
        dialog.follow(app.kept());
        self.open_from_menu(&dialog);
    }

    /// Shows in the dialog of the menu what the application has now.
    pub(super) fn update_menu_dialog(&self, app: &Application) {
        // Clearing is what helps where the files of the history cannot be read, so only a test is in its way.
        self.action_set_enabled("win.clear-history", !app.is_testing());
        if let Some(dialog) = self.menu_dialog::<Preferences>() {
            dialog.follow(app.kept());
        }
        if let Some(dialog) = self.menu_dialog::<ReportDialog>() {
            dialog.follow(&app.report_overview());
        }
    }

    /// Opens "Save Support Report", which reads its summary by itself.
    fn show_report(&self) {
        let Some(app) = self.app() else {
            return;
        };
        let dialog = ReportDialog::new();
        self.open_from_menu(&dialog);
        dialog.follow(&app.report_overview());
    }

    /// "Clear the History?", in the place of the preferences.
    fn ask_to_clear(&self) {
        let Some(app) = self.app().filter(|app| !app.is_testing()) else {
            return;
        };
        self.drop_menu_dialog();
        let (heading, body) = words::clear(app.kept().has_marks);
        let alert = adw::AlertDialog::new(Some(&heading), Some(&body));
        alert.add_responses(&[(CANCEL, &words::cancel()), (CLEAR, &words::clear_history())]);
        alert.set_response_appearance(CLEAR, adw::ResponseAppearance::Destructive);
        alert.set_default_response(Some(CANCEL));
        alert.set_close_response(CANCEL);
        alert.connect_response(
            Some(CLEAR),
            clone!(
                #[weak(rename_to = window)]
                self,
                move |_, _| {
                    glib::spawn_future_local(async move { window.clear_history().await });
                }
            ),
        );
        self.open_from_menu(&alert);
    }

    async fn clear_history(&self) {
        let Some(app) = self.app() else {
            return;
        };
        // What the toasts of deletions could still undo goes too.
        self.drop_toasts();
        let said = match app.clear_history().await {
            Ok(_) => words::cleared(),
            Err(error) => {
                tracing::warn!("The history is not cleared: {error}");
                history::not_changed()
            }
        };
        self.toast(&said, None);
    }

    fn show_shortcuts(&self) {
        let builder = gtk::Builder::from_resource("/com/leinardi/Podokes/ui/shortcuts.ui");
        if let Some(dialog) = builder.object::<adw::ShortcutsDialog>("shortcuts") {
            self.open_from_menu(&dialog);
        } else {
            tracing::error!("The dialog of the shortcuts is not in the resources");
        }
    }

    fn show_about(&self) {
        let Some(app) = self.app() else {
            return;
        };
        let dialog = adw::AboutDialog::builder()
            .application_icon(config::APP_ID)
            .application_name("Podokes")
            .developer_name(AUTHOR)
            .version(app.version())
            .comments(about::about())
            .website(WEBSITE)
            .issue_url(ISSUES)
            .developers([format!("{AUTHOR} https://github.com/leinardi")])
            .copyright(format!("© 2026 {AUTHOR}"))
            .license_type(gtk::License::Gpl30)
            .build();
        dialog.add_acknowledgement_section(
            Some(&about::measures_with()),
            &[&format!("{} https://github.com/axboe/fio", about::fio())],
        );
        // Outside of the Flatpak they are not part of Podokes.
        if app.shell().seen().is_flatpak {
            dialog.add_legal_section(
                "fio",
                Some("© Jens Axboe and contributors"),
                gtk::License::Gpl20Only,
                None,
            );
            dialog.add_legal_section(
                "libaio",
                Some("© Red Hat, Inc."),
                gtk::License::Lgpl21,
                None,
            );
        }
        self.open_from_menu(&dialog);
    }

    /// Answers "Clear the History?".
    #[cfg(test)]
    pub(crate) fn answer_clear(&self, clears: bool) {
        if let Some(alert) = self.menu_dialog::<adw::AlertDialog>() {
            let answer = if clears { CLEAR } else { CANCEL };
            // The handler is that of one response, the detail of the signal.
            alert.emit_by_name_with_details::<()>(
                "response",
                glib::Quark::from_str(answer),
                &[&answer],
            );
            alert.force_close();
        }
    }
}
