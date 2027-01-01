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

//! `PodokesPreferences`: the dialog with the settings of the tests and how long results are kept (ui.md,
//! "Preferences dialog"). Every change is in the settings at once, and the page of the place follows those.

use adw::{prelude::*, subclass::prelude::*};
use gettextrs::gettext;
use gtk::{
    gio,
    glib::{self, clone},
};

use super::{Window, toast::toast};
use crate::{
    application::results::Kept,
    history_view::Obstacle,
    settings::{
        FILE_SIZE, FILE_SIZES, KeepResults, READING_ONLY, REPEATS, SUSTAINED_MINUTES,
        SUSTAINED_SHARE, TEST_KEYS, TestSettings,
    },
    words::{
        history::{not_changed, not_while_testing},
        preferences as words,
    },
};

mod imp {
    use std::cell::{Cell, OnceCell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::{gio, glib};

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/preferences.ui")]
    pub struct Preferences {
        #[template_child]
        pub file_size: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub repeats: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub reading_only: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub written: TemplateChild<adw::ActionRow>,
        #[template_child]
        pub reset: TemplateChild<adw::ButtonRow>,
        #[template_child]
        pub minutes: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub capacity: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub history: TemplateChild<adw::PreferencesGroup>,
        #[template_child]
        pub keep: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub clear: TemplateChild<adw::ButtonRow>,
        /// Whether the row "Keep Results" follows what is kept, and nobody chooses.
        pub(super) is_following: Cell<bool>,
        pub settings: OnceCell<gio::Settings>,
        /// What follows them.
        pub(super) described: RefCell<Option<glib::SignalHandlerId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Preferences {
        const NAME: &'static str = "PodokesPreferences";
        type Type = super::Preferences;
        type ParentType = adw::PreferencesDialog;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for Preferences {}
    impl WidgetImpl for Preferences {}
    impl AdwDialogImpl for Preferences {}
    impl PreferencesDialogImpl for Preferences {}
}

glib::wrapper! {
    /// The preferences.
    pub struct Preferences(ObjectSubclass<imp::Preferences>)
        @extends adw::PreferencesDialog, adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}

/// Lets the choice of `row` have its whole text beside a long subtitle, where libadwaita's own label drops its end. The
/// list that it opens stays as it is.
fn show_choice_whole(row: &adw::ComboRow) {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_bind(|_, object| {
        let Some(item) = object.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        if let Some(choice) = item.item().and_downcast::<gtk::StringObject>() {
            let label = gtk::Label::builder().label(choice.string()).build();
            item.set_child(Some(&label));
            item.set_accessible_label(&choice.string());
        }
    });
    row.set_list_factory(row.factory().as_ref());
    row.set_factory(Some(&factory));
}

impl Preferences {
    /// The dialog of `settings`, which outlive it: it lets go of them when it closes.
    pub(super) fn new(settings: gio::Settings) -> Self {
        let dialog: Self = glib::Object::new();
        let imp = dialog.imp();
        let names: Vec<String> = FILE_SIZES
            .iter()
            .map(|(_, size)| words::file_size(*size))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        for row in [&imp.file_size, &imp.keep] {
            show_choice_whole(row);
        }
        imp.file_size.set_model(Some(&gtk::StringList::new(&names)));
        settings
            .bind(FILE_SIZE, &*imp.file_size, "selected")
            .mapping(|value, _| {
                let name = value.str()?;
                let index = FILE_SIZES.iter().position(|(found, _)| *found == name)?;
                Some(u32::try_from(index).ok()?.to_value())
            })
            .set_mapping(|value, _| {
                let index = usize::try_from(value.get::<u32>().ok()?).ok()?;
                Some(FILE_SIZES.get(index)?.0.to_variant())
            })
            .build();
        settings.bind(REPEATS, &*imp.repeats, "value").build();
        settings
            .bind(READING_ONLY, &*imp.reading_only, "active")
            .build();
        settings
            .bind(SUSTAINED_MINUTES, &*imp.minutes, "value")
            .build();
        settings
            .bind(SUSTAINED_SHARE, &*imp.capacity, "value")
            .build();
        dialog.set_up_history();
        let described = settings.connect_changed(
            None,
            clone!(
                #[weak]
                dialog,
                move |settings, _| dialog.describe(settings)
            ),
        );
        imp.described.replace(Some(described));
        dialog.connect_closed(Self::let_go);
        dialog.describe(&settings);
        imp.reset.connect_activated(clone!(
            #[weak]
            dialog,
            move |_| dialog.reset()
        ));
        imp.settings.get_or_init(|| settings);
        dialog
    }

    /// Follows the settings no longer, and writes none. A number that is still typed is taken before that.
    fn let_go(&self) {
        let imp = self.imp();
        for row in [&imp.repeats, &imp.minutes, &imp.capacity] {
            row.update();
        }
        for (row, property) in [
            (imp.file_size.upcast_ref::<gtk::Widget>(), "selected"),
            (imp.repeats.upcast_ref(), "value"),
            (imp.reading_only.upcast_ref(), "active"),
            (imp.minutes.upcast_ref(), "value"),
            (imp.capacity.upcast_ref(), "value"),
        ] {
            gio::Settings::unbind(row, property);
        }
        if let Some((settings, described)) = imp.settings.get().zip(imp.described.take()) {
            settings.disconnect(described);
        }
    }

    fn set_up_history(&self) {
        let keep = &self.imp().keep;
        let names = KeepResults::ALL.map(words::keep);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        // Before the first look nobody chooses either.
        self.imp().is_following.set(true);
        keep.set_model(Some(&gtk::StringList::new(&names)));
        keep.connect_selected_notify(clone!(
            #[weak(rename_to = dialog)]
            self,
            move |keep| {
                let chosen = usize::try_from(keep.selected()).ok();
                let chosen = chosen.and_then(|index| KeepResults::ALL.get(index));
                if let Some(period) = chosen.filter(|_| !dialog.imp().is_following.get()) {
                    glib::spawn_future_local(dialog.clone().keep_results(*period));
                }
            }
        ));
    }

    /// Follows the history: how many results it has, how long they are kept, and whether that can be changed now.
    pub(super) fn follow(&self, kept: Kept) {
        let imp = self.imp();
        imp.history.set_description(Some(&words::kept(kept.count)));
        imp.keep.set_subtitle(&if kept.is_uncertain {
            words::not_certain()
        } else {
            words::baselines_stay()
        });
        let index = KeepResults::ALL
            .iter()
            .position(|period| *period == kept.period);
        imp.is_following.set(true);
        imp.keep.set_selected(
            index
                .and_then(|index| u32::try_from(index).ok())
                .unwrap_or(0),
        );
        imp.is_following.set(false);
        let why = kept.obstacle.map(Obstacle::why);
        imp.keep.set_sensitive(why.is_none());
        imp.keep.set_tooltip_text(why.as_deref());
        // Its action says whether it is sensitive.
        let is_testing = kept.obstacle == Some(Obstacle::Test);
        imp.clear
            .set_tooltip_text(is_testing.then(not_while_testing).as_deref());
    }

    async fn keep_results(self, period: KeepResults) {
        let window = self.root().and_downcast::<Window>();
        let Some(app) = window.and_then(|window| window.app()) else {
            return;
        };
        if let Err(error) = app.keep_results(period).await {
            tracing::warn!("The results are kept as before: {error}");
            self.add_toast(toast(&not_changed(), None, None));
        }
        self.follow(app.kept());
    }

    /// Sets the rows of the tests, as the user does: the size of the file by its place in the list, the minutes and the
    /// share.
    #[cfg(test)]
    pub(crate) fn set_tests(&self, size: u32, minutes: f64, share: f64) {
        let imp = self.imp();
        imp.file_size.set_selected(size);
        imp.minutes.set_value(minutes);
        imp.capacity.set_value(share);
    }

    /// What the rows of the tests show, in the same order.
    #[cfg(test)]
    pub(crate) fn tests(&self) -> (u32, f64, f64) {
        let imp = self.imp();
        (
            imp.file_size.selected(),
            imp.minutes.value(),
            imp.capacity.value(),
        )
    }

    /// Types `text` as the minutes of a sustained write, and stays in the row.
    #[cfg(test)]
    pub(crate) fn type_minutes(&self, text: &str) {
        self.imp().minutes.set_text(text);
    }

    /// Presses "Reset to Defaults".
    #[cfg(test)]
    pub(crate) fn press_reset(&self) {
        self.reset();
    }

    /// Opens the page of the history.
    #[cfg(test)]
    pub(crate) fn open_history(&self) {
        self.set_visible_page_name("history");
    }

    /// Chooses `period` as the user does.
    #[cfg(test)]
    pub(crate) fn choose(&self, period: KeepResults) {
        let index = KeepResults::ALL.iter().position(|found| *found == period);
        let index = index.and_then(|index| u32::try_from(index).ok());
        self.imp().keep.set_selected(index.expect("a choice"));
    }

    /// The period that is shown, whether another can be chosen, and whether the history can be cleared.
    #[cfg(test)]
    pub(crate) fn kept(&self) -> (Option<KeepResults>, bool, bool) {
        let imp = self.imp();
        let index = usize::try_from(imp.keep.selected()).ok();
        let shown = index.and_then(|index| KeepResults::ALL.get(index).copied());
        (shown, imp.keep.is_sensitive(), imp.clear.is_sensitive())
    }

    /// Says what the settings mean.
    fn describe(&self, settings: &gio::Settings) {
        let imp = self.imp();
        let tests = TestSettings::read(settings);
        imp.file_size
            .set_subtitle(&words::about_file_size(tests.file_size));
        imp.written.set_subtitle(&words::written(tests));
    }

    fn reset(&self) {
        if let Some(settings) = self.imp().settings.get() {
            for key in TEST_KEYS {
                settings.reset(key);
            }
        }
        self.add_toast(toast(&gettext("Test settings reset"), None, None));
    }
}
