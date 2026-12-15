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

//! `PodokesReportDialog`: "Save Support Report" (ui.md, "Support report"): what the report has, its summary, and the
//! button that makes and saves it. The window tells it what the application has now. While a test runs nothing is read and
//! nothing is saved.

use std::path::PathBuf;

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib::{self, clone};

use super::{Window, notes};
use crate::{
    application::reporting::Overview,
    history_worker::Change,
    note::{Glyph, Note},
    report::Report,
    words::{history::not_while_testing, report as words, share},
};

mod imp {
    use std::cell::Cell;

    use adw::subclass::prelude::*;
    use gtk::glib;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/report_dialog.ui")]
    pub struct ReportDialog {
        #[template_child]
        pub toasts: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub drives: TemplateChild<adw::ActionRow>,
        #[template_child]
        pub last_test: TemplateChild<adw::ActionRow>,
        #[template_child]
        pub last_results: TemplateChild<adw::ActionRow>,
        #[template_child]
        pub preview: TemplateChild<adw::ExpanderRow>,
        #[template_child]
        pub summary: TemplateChild<gtk::Label>,
        #[template_child]
        pub privacy: TemplateChild<gtk::Box>,
        #[template_child]
        pub save: TemplateChild<gtk::Button>,
        pub(super) is_testing: Cell<bool>,
        /// Whether the report is being made or saved.
        pub(super) is_saving: Cell<bool>,
        /// Whether the summary is being read.
        pub(super) is_reading: Cell<bool>,
        /// Whether the summary was read, or cannot be.
        pub(super) has_read: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ReportDialog {
        const NAME: &'static str = "PodokesReportDialog";
        type Type = super::ReportDialog;
        type ParentType = adw::Dialog;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
            klass.install_action_async("report.save", None, |dialog, _, _| async move {
                dialog.save().await;
            });
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for ReportDialog {}
    impl WidgetImpl for ReportDialog {}
    impl AdwDialogImpl for ReportDialog {}
}

glib::wrapper! {
    /// The dialog.
    pub struct ReportDialog(ObjectSubclass<imp::ReportDialog>)
        @extends adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}

impl ReportDialog {
    /// The dialog, whose summary is read when it follows the application.
    pub(super) fn new() -> Self {
        let dialog: Self = glib::Object::new();
        let left_out = Note::plain(Glyph::Private, words::left_out());
        notes::fill(&dialog.imp().privacy, std::iter::once(&left_out));
        dialog
    }

    /// Shows `summary`, or says `why` there is none.
    fn show_summary(&self, summary: Result<&str, &str>) {
        let imp = self.imp();
        imp.summary
            .set_label(summary.unwrap_or_default().trim_end());
        imp.preview.set_sensitive(summary.is_ok());
        imp.preview.set_subtitle(summary.err().unwrap_or_default());
    }

    /// Follows the application, which has `overview` now.
    pub(super) fn follow(&self, overview: &Overview) {
        let imp = self.imp();
        imp.drives.set_subtitle(&overview.drives);
        imp.last_test.set_subtitle(&overview.last_test);
        imp.last_results.set_subtitle(&overview.last_results);
        imp.is_testing.set(overview.is_testing);
        self.show_whether_it_saves();
        if imp.has_read.get() || imp.is_reading.get() {
            return;
        }
        if overview.is_testing {
            // It is read when the test has ended.
            self.show_summary(Err(&not_while_testing()));
            return;
        }
        imp.is_reading.set(true);
        self.show_summary(Err(&words::reading()));
        glib::spawn_future_local(clone!(
            #[weak(rename_to = dialog)]
            self,
            async move { dialog.read().await }
        ));
    }

    /// Reads the summary, once: one that cannot be read is not read again and again.
    async fn read(&self) {
        let Some(app) = self.window().and_then(|window| window.app()) else {
            return;
        };
        let summary = app.preview_report().await;
        let imp = self.imp();
        imp.is_reading.set(false);
        match summary {
            Some(summary) => {
                imp.has_read.set(true);
                self.show_summary(Ok(&summary));
            }
            // A test has begun meanwhile.
            None if app.is_testing() => self.show_summary(Err(&not_while_testing())),
            None => {
                imp.has_read.set(true);
                self.show_summary(Err(&words::not_made()));
            }
        }
    }

    fn show_whether_it_saves(&self) {
        let imp = self.imp();
        let is_testing = imp.is_testing.get();
        self.action_set_enabled("report.save", !is_testing && !imp.is_saving.get());
        let why = is_testing.then(not_while_testing);
        imp.save.set_tooltip_text(why.as_deref());
    }

    fn window(&self) -> Option<Window> {
        self.root().and_downcast()
    }

    /// Makes the report, lets the user choose a file, and saves it there.
    async fn save(&self) {
        let imp = self.imp();
        imp.is_saving.set(true);
        self.show_whether_it_saves();
        if let Some(report) = self.make().await
            && let Some(window) = self.window()
        {
            match window.choose_file(&words::title(), &report.name).await {
                Ok(Some(path)) => self.save_to(path, report).await,
                Ok(None) => {}
                Err(said) => self.tell(&said),
            }
        }
        imp.is_saving.set(false);
        self.show_whether_it_saves();
    }

    /// The report, or none when that is told.
    pub(crate) async fn make(&self) -> Option<Report> {
        let app = self.window().and_then(|window| window.app())?;
        match app.make_report().await {
            Ok(report) => Some(report),
            Err(error) => {
                self.tell(&words::refused(&error));
                None
            }
        }
    }

    /// Saves `report` in `path`, closes and lets the window say so.
    pub(crate) async fn save_to(&self, path: PathBuf, report: Report) {
        let window = self.window();
        let Some((window, app)) = window.and_then(|window| window.app().map(|app| (window, app)))
        else {
            return;
        };
        let name = path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        let contents = report.bytes;
        match app.change_history(Change::Save { path, contents }).await {
            Ok(_) => {
                self.close();
                window.toast(&share::saved(&name), None);
            }
            Err(error) => {
                tracing::warn!("The report is not saved: {error}");
                self.tell(&share::not_saved(&name));
            }
        }
    }

    /// Says `text` at once: what was said before is over.
    fn tell(&self, text: &str) {
        self.imp().toasts.dismiss_all();
        let toast = adw::Toast::builder().title(text).use_markup(false).build();
        self.imp().toasts.add_toast(toast);
    }

    /// Opens "Show the Report", and gives the summary.
    #[cfg(test)]
    pub(crate) fn open_preview(&self) -> String {
        self.imp().preview.set_expanded(true);
        self.imp().summary.label().into()
    }

    /// Whether the button is sensitive, and what its tooltip says.
    #[cfg(test)]
    pub(crate) fn saves(&self) -> (bool, Option<String>) {
        let save = &self.imp().save;
        (save.is_sensitive(), save.tooltip_text().map(Into::into))
    }
}
