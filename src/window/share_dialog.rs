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

//! `PodokesShareDialog`: "Share Result" (ui.md, "Share dialog"): a result as an image, as text and as files. All of
//! them are made of one [`Shared`], and what is shown is what is copied and saved. The window tells it when the note
//! of the result changes and when files can be saved.

use std::path::PathBuf;

use adw::{prelude::*, subclass::prelude::*};
use bench::file::RunId;
use gettextrs::gettext;
use gtk::{
    gio,
    glib::{self, clone},
};

use super::{Window, notes, result_card::ImageStyle};
use crate::{
    history_worker::Change,
    note::{Glyph, Note},
    settings::IMAGE_STYLE,
    share::{Shared, card::Card, csv::csv, file_stem, json::json, text::text},
    words::{history::not_while_testing, place::quoted, share as words},
};

const LIGHT: &str = "light";
const DARK: &str = "dark";

/// The parts of the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Image,
    Text,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only the user and the check open it")
    )]
    Files,
}

impl Part {
    const fn name(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Text => "text",
            Self::Files => "files",
        }
    }
}

/// A file that a result is saved as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Png,
    Json,
    Csv,
}

impl Format {
    const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Json => "json",
            Self::Csv => "csv",
        }
    }
}

mod imp {
    use std::cell::{Cell, OnceCell, RefCell};

    use adw::{prelude::*, subclass::prelude::*};
    use bench::file::RunId;
    use gtk::{gio, glib};

    use super::{
        super::result_card::{ImageStyle, ResultCard},
        Format,
    };
    use crate::share::Shared;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/share_dialog.ui")]
    pub struct ShareDialog {
        #[template_child]
        pub toasts: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub share_as: TemplateChild<adw::ToggleGroup>,
        #[template_child]
        pub pages: TemplateChild<gtk::Stack>,
        #[template_child]
        pub image_style: TemplateChild<adw::ToggleGroup>,
        #[template_child]
        pub card: TemplateChild<ResultCard>,
        #[template_child]
        pub save_image: TemplateChild<gtk::Button>,
        #[template_child]
        pub text: TemplateChild<gtk::TextView>,
        #[template_child]
        pub save_json: TemplateChild<gtk::Button>,
        #[template_child]
        pub csv: TemplateChild<adw::ActionRow>,
        #[template_child]
        pub save_csv: TemplateChild<gtk::Button>,
        #[template_child]
        pub privacy: TemplateChild<gtk::Box>,
        #[template_child]
        pub include_note: TemplateChild<adw::SwitchRow>,
        /// The record of the result.
        pub(super) id: OnceCell<RunId>,
        pub(super) shared: OnceCell<Shared>,
        pub(super) settings: OnceCell<gio::Settings>,
        /// The note that the result has.
        pub(super) note: RefCell<Option<String>>,
        /// The style of the image that the user has chosen. Without that it has the style of the window.
        pub(super) chosen: Cell<Option<ImageStyle>>,
        /// Whether a control follows what is shown, and nobody chooses.
        pub(super) is_following: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ShareDialog {
        const NAME: &'static str = "PodokesShareDialog";
        type Type = super::ShareDialog;
        type ParentType = adw::Dialog;

        fn class_init(klass: &mut Self::Class) {
            ResultCard::ensure_type();
            klass.bind_template();
            klass.install_action("share.copy-image", None, |dialog, _, _| dialog.copy_image());
            klass.install_action("share.copy-text", None, |dialog, _, _| dialog.copy_text());
            klass.install_action_async("share.save-image", None, |dialog, _, _| async move {
                dialog.save(Format::Png).await;
            });
            klass.install_action_async("share.save-json", None, |dialog, _, _| async move {
                dialog.save(Format::Json).await;
            });
            klass.install_action_async("share.save-csv", None, |dialog, _, _| async move {
                dialog.save(Format::Csv).await;
            });
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for ShareDialog {
        fn constructed(&self) {
            self.parent_constructed();
            // Its columns are made of spaces.
            self.text.set_direction(gtk::TextDirection::Ltr);
            self.obj().follow_controls();
        }
    }

    impl WidgetImpl for ShareDialog {}
    impl AdwDialogImpl for ShareDialog {}
}

glib::wrapper! {
    /// The dialog.
    pub struct ShareDialog(ObjectSubclass<imp::ShareDialog>)
        @extends adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}

impl ShareDialog {
    /// The dialog of the result `id`, which is `shared`. The image has the style that `settings` keep.
    pub(super) fn new(id: RunId, shared: Shared, settings: gio::Settings) -> Self {
        let dialog: Self = glib::Object::new();
        let imp = dialog.imp();
        imp.csv.set_subtitle(&words::about_csv(shared.test.kind));
        imp.chosen.set(match settings.string(IMAGE_STYLE).as_str() {
            LIGHT => Some(ImageStyle::Light),
            DARK => Some(ImageStyle::Dark),
            // Nothing was chosen yet.
            _ => None,
        });
        // The style manager outlives the dialog, whose handler ends with it.
        adw::StyleManager::default().connect_closure(
            "notify::dark",
            false,
            glib::closure_local!(
                #[watch]
                dialog,
                move |_: adw::StyleManager, _: glib::ParamSpec| dialog.show()
            ),
        );
        imp.id.get_or_init(|| id);
        imp.shared.get_or_init(|| shared);
        imp.settings.get_or_init(|| settings);
        dialog.show();
        dialog
    }

    /// The record of the result.
    pub(super) fn id(&self) -> Option<&RunId> {
        self.imp().id.get()
    }

    /// The note that the result has.
    pub(super) fn note(&self) -> Option<String> {
        self.imp().note.borrow().clone()
    }

    fn follow_controls(&self) {
        let imp = self.imp();
        imp.share_as
            .bind_property("active-name", &*imp.pages, "visible-child-name")
            .sync_create()
            .build();
        imp.image_style.connect_active_name_notify(clone!(
            #[weak(rename_to = dialog)]
            self,
            move |toggles| {
                let imp = dialog.imp();
                if imp.is_following.get() {
                    return;
                }
                let is_dark = toggles.active_name().as_deref() == Some(DARK);
                dialog.show_style(if is_dark {
                    ImageStyle::Dark
                } else {
                    ImageStyle::Light
                });
                let chosen = if is_dark { DARK } else { LIGHT };
                if let Some(Err(error)) = imp
                    .settings
                    .get()
                    .map(|settings| settings.set_string(IMAGE_STYLE, chosen))
                {
                    tracing::warn!("The style of the image is not kept: {error}");
                }
            }
        ));
        imp.include_note.connect_active_notify(clone!(
            #[weak(rename_to = dialog)]
            self,
            move |_| dialog.show()
        ));
    }

    /// The style of the image: the one that was chosen, or else that of the window.
    pub(crate) fn style(&self) -> ImageStyle {
        self.imp().chosen.get().unwrap_or_else(|| {
            if adw::StyleManager::default().is_dark() {
                ImageStyle::Dark
            } else {
                ImageStyle::Light
            }
        })
    }

    /// Opens `part`.
    pub(crate) fn open_part(&self, part: Part) {
        self.imp().share_as.set_active_name(Some(part.name()));
    }

    /// Shows the image in `style`, which is not kept for the next time.
    pub(crate) fn show_style(&self, style: ImageStyle) {
        self.imp().chosen.set(Some(style));
        self.show();
    }

    /// Follows the window: the `note` that the result has, and whether files can be saved, which is not so while a test
    /// runs.
    pub(super) fn follow(&self, note: Option<String>, can_save: bool) {
        let imp = self.imp();
        for action in ["share.save-image", "share.save-json", "share.save-csv"] {
            self.action_set_enabled(action, can_save);
        }
        let why = (!can_save).then(not_while_testing);
        for button in [&imp.save_image, &imp.save_json, &imp.save_csv] {
            button.set_tooltip_text(why.as_deref());
        }
        if *imp.note.borrow() != note {
            imp.note.replace(note);
            self.show();
        }
    }

    /// The note, if it is to be shared.
    fn shared_note(&self) -> Option<String> {
        let imp = self.imp();
        imp.note
            .borrow()
            .clone()
            .filter(|_| imp.include_note.is_active())
    }

    fn show(&self) {
        let imp = self.imp();
        let Some(shared) = imp.shared.get() else {
            return;
        };
        let note = self.shared_note();
        let style = self.style();
        imp.is_following.set(true);
        imp.image_style.set_active_name(Some(match style {
            ImageStyle::Light => LIGHT,
            ImageStyle::Dark => DARK,
        }));
        imp.is_following.set(false);
        imp.card.show(Card::of(shared, note.as_deref()), style);
        let written = text(shared, note.as_deref());
        let buffer = imp.text.buffer();
        if buffer.text(&buffer.start_iter(), &buffer.end_iter(), true) != written {
            buffer.set_text(&written);
        }
        let mut rows = vec![Note::plain(Glyph::Private, words::privacy(note.is_some()))];
        rows.extend(
            shared
                .model
                .left_out()
                .map(|why| Note::plain(Glyph::Info, words::left_out(why))),
        );
        notes::fill(&imp.privacy, rows.iter());
        let has_note = imp.note.borrow().is_some();
        imp.include_note.set_sensitive(has_note);
        let subtitle = imp.note.borrow().as_deref().map(quoted);
        imp.include_note
            .set_subtitle(&subtitle.unwrap_or_else(words::no_note));
    }

    fn copy_image(&self) {
        if let Some(picture) = self.imp().card.picture() {
            self.clipboard().set_texture(&picture);
            self.tell(&words::image_copied());
        } else {
            tracing::error!("The image cannot be drawn");
        }
    }

    fn copy_text(&self) {
        if let Some(shared) = self.imp().shared.get() {
            let note = self.shared_note();
            self.clipboard().set_text(&text(shared, note.as_deref()));
            self.tell(&words::text_copied());
        }
    }

    /// Lets the user choose a file, and saves the result there as `format`.
    async fn save(&self, format: Format) {
        let window = self.root().and_downcast::<Window>();
        let Some((window, shared)) = window.zip(self.imp().shared.get()) else {
            return;
        };
        let name = format!("{}.{}", file_stem(shared), format.extension());
        let chooser = gtk::FileDialog::builder()
            .title(words::save())
            .accept_label(gettext("Save"))
            .initial_name(&name)
            .modal(true)
            .build();
        match chooser.save_future(Some(&window)).await {
            Ok(file) => match file.path() {
                Some(path) => self.save_to(path, format).await,
                None => self.tell(&words::not_saved(&name)),
            },
            Err(error) if error.matches(gtk::DialogError::Dismissed) => {}
            Err(error) => {
                tracing::warn!("The file chooser cannot be opened: {error}");
                self.tell(&super::window_words::no_file_chooser());
            }
        }
    }

    /// Saves the result as `format` in `path`, and says so.
    pub(crate) async fn save_to(&self, path: PathBuf, format: Format) {
        let app = self
            .root()
            .and_downcast::<Window>()
            .and_then(|window| window.app());
        let Some(app) = app else {
            return;
        };
        let name = path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        let answer = match self.contents(format) {
            Some(contents) => app
                .change_history(Change::Save { path, contents })
                .await
                .map_err(|error| error.to_string()),
            None => Err("the image cannot be drawn".to_owned()),
        };
        self.tell(&match answer {
            Ok(_) => words::saved(&name),
            Err(error) => {
                tracing::warn!("The result is not saved: {error}");
                words::not_saved(&name)
            }
        });
    }

    /// What is written into a file of `format`.
    pub(crate) fn contents(&self, format: Format) -> Option<Vec<u8>> {
        let shared = self.imp().shared.get()?;
        let note = self.shared_note();
        Some(match format {
            Format::Png => self.imp().card.picture()?.save_to_png_bytes().to_vec(),
            Format::Json => json(shared, note.as_deref()).into_bytes(),
            Format::Csv => csv(shared, note.as_deref()).into_bytes(),
        })
    }

    /// Says `text` at once: what was said before is over.
    fn tell(&self, text: &str) {
        self.imp().toasts.dismiss_all();
        let toast = adw::Toast::builder().title(text).use_markup(false).build();
        self.imp().toasts.add_toast(toast);
    }

    /// The card.
    #[cfg(test)]
    pub(crate) fn card(&self) -> super::result_card::ResultCard {
        self.imp().card.get()
    }

    /// What it shares.
    #[cfg(test)]
    pub(crate) fn shared(&self) -> Option<&Shared> {
        self.imp().shared.get()
    }

    /// Whether the buttons that save are sensitive, and what their tooltip says.
    #[cfg(test)]
    pub(crate) fn saves(&self) -> [(bool, Option<String>); 3] {
        let imp = self.imp();
        [&imp.save_image, &imp.save_json, &imp.save_csv]
            .map(|button| (button.is_sensitive(), button.tooltip_text().map(Into::into)))
    }

    /// Switches "Include the Note", if there is one.
    #[cfg(test)]
    pub(crate) fn include_note(&self, is_included: bool) {
        self.imp().include_note.set_active(is_included);
    }

    /// Presses a button of "Style of the image".
    #[cfg(test)]
    pub(crate) fn press_style(&self, style: ImageStyle) {
        self.imp().image_style.set_active_name(Some(match style {
            ImageStyle::Light => LIGHT,
            ImageStyle::Dark => DARK,
        }));
    }

    /// The text that is shown.
    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        let buffer = self.imp().text.buffer();
        buffer
            .text(&buffer.start_iter(), &buffer.end_iter(), true)
            .into()
    }
}
