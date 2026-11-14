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

//! `PodokesPreferences`: the dialog with the settings of the tests (ui.md, "Preferences dialog"). Every
//! change is in the settings at once, and the page of the place follows those.

use adw::{prelude::*, subclass::prelude::*};
use gettextrs::gettext;
use gtk::{
    gio,
    glib::{self, clone},
};

use crate::{
    settings::{FILE_SIZE, FILE_SIZES, READING_ONLY, REPEATS, TEST_KEYS, TestSettings},
    words::preferences as words,
};

mod imp {
    use std::cell::OnceCell;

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
        pub settings: OnceCell<gio::Settings>,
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

impl Preferences {
    /// The dialog of `settings`, an object of its own: its handlers end with the dialog.
    pub(super) fn new(settings: gio::Settings) -> Self {
        let dialog: Self = glib::Object::new();
        let imp = dialog.imp();
        let names: Vec<String> = FILE_SIZES
            .iter()
            .map(|(_, size)| words::file_size(*size))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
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
        settings.connect_changed(
            None,
            clone!(
                #[weak]
                dialog,
                move |settings, _| dialog.describe(settings)
            ),
        );
        dialog.describe(&settings);
        imp.reset.connect_activated(clone!(
            #[weak]
            dialog,
            move |_| dialog.reset()
        ));
        imp.settings.get_or_init(|| settings);
        dialog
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
        self.add_toast(adw::Toast::new(&gettext("Test settings reset")));
    }
}
