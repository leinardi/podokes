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

//! `PodokesPlacePage`: the page of a place that can be tested (ui.md, "The place page"). It shows a
//! [`PlaceView`] and knows nothing of where that comes from; its buttons are actions of the window.

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

use crate::{
    place_view::{Earlier, EarlierRow, PlaceTag, PlaceView},
    words::{
        format::unbroken,
        place::{self as words, Tag},
    },
};

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

    use crate::place_view::PlaceView;

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(resource = "/com/leinardi/Podokes/ui/place_page.ui")]
    #[properties(wrapper_type = super::PlacePage)]
    pub struct PlacePage {
        #[template_child]
        pub card: TemplateChild<gtk::Box>,
        #[template_child]
        pub icon: TemplateChild<gtk::Image>,
        #[template_child]
        pub name: TemplateChild<gtk::Label>,
        #[template_child]
        pub tag: TemplateChild<gtk::Label>,
        #[template_child]
        pub model: TemplateChild<gtk::Label>,
        #[template_child]
        pub facts: TemplateChild<gtk::Label>,
        #[template_child]
        pub hints: TemplateChild<gtk::Box>,
        #[template_child]
        pub warnings: TemplateChild<gtk::Box>,
        #[template_child]
        pub band: TemplateChild<gtk::Box>,
        #[template_child]
        pub body: TemplateChild<gtk::Label>,
        #[template_child]
        pub caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub refusal: TemplateChild<gtk::Label>,
        #[template_child]
        pub start: TemplateChild<gtk::Button>,
        #[template_child]
        pub more: TemplateChild<gtk::MenuButton>,
        #[template_child]
        pub earlier: TemplateChild<adw::PreferencesGroup>,
        /// Whether the actions are below the text.
        #[property(get, set = Self::set_narrow)]
        pub narrow: Cell<bool>,
        /// What is shown.
        pub(super) view: RefCell<Option<PlaceView>>,
        /// The rows of the earlier results.
        pub(super) rows: RefCell<Vec<gtk::Widget>>,
    }

    impl PlacePage {
        fn set_narrow(&self, narrow: bool) {
            self.narrow.set(narrow);
            self.band.set_orientation(if narrow {
                gtk::Orientation::Vertical
            } else {
                gtk::Orientation::Horizontal
            });
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PlacePage {
        const NAME: &'static str = "PodokesPlacePage";
        type Type = super::PlacePage;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for PlacePage {}
    impl WidgetImpl for PlacePage {}
    impl BinImpl for PlacePage {}
}

glib::wrapper! {
    /// The page of a place.
    pub struct PlacePage(ObjectSubclass<imp::PlacePage>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl PlacePage {
    /// Shows `view`. What is shown already keeps its widgets, and with them the focus.
    pub(super) fn show(&self, view: PlaceView) {
        let imp = self.imp();
        let old = imp.view.take();
        if old.as_ref() == Some(&view) {
            imp.view.replace(old);
            return;
        }
        imp.card
            .update_property(&[gtk::accessible::Property::Label(&view.name)]);
        imp.icon.set_icon_name(Some(view.icon));
        imp.name.set_label(&view.name);
        imp.tag.set_visible(view.tag.is_some());
        if let Some(tag) = view.tag {
            imp.tag.set_label(&tag.text());
            set_class(&*imp.tag, "warning", tag == PlaceTag::Indirect);
        }
        imp.model.set_label(&view.model);
        imp.facts.set_label(&view.facts);
        fill(
            &imp.hints,
            view.hints
                .iter()
                .map(|hint| note(hint.glyph.icon(), &hint.text, None)),
        );
        fill(
            &imp.warnings,
            view.warnings
                .iter()
                .map(|text| note("dialog-warning-symbolic", text, Some("warning"))),
        );
        imp.body.set_label(&view.body);
        imp.caption.set_label(&view.caption);
        imp.caption.set_visible(!view.caption.is_empty());
        imp.refusal.set_visible(view.refusal.is_some());
        imp.refusal
            .set_label(view.refusal.as_deref().unwrap_or_default());
        // What it starts is disabled by itself; the settings are the way out of what they prevent.
        imp.more.set_sensitive(!view.is_testing);
        if old.is_none_or(|old| old.earlier != view.earlier) {
            self.show_earlier(view.earlier.as_ref());
        }
        imp.view.replace(Some(view));
    }

    fn show_earlier(&self, earlier: Option<&Earlier>) {
        let imp = self.imp();
        for row in imp.rows.take() {
            imp.earlier.remove(&row);
        }
        imp.earlier.set_visible(earlier.is_some());
        let Some(earlier) = earlier else {
            return;
        };
        imp.earlier
            .set_description(Some(&glib::markup_escape_text(&earlier.description)));
        let mut rows: Vec<gtk::Widget> = earlier.rows.iter().map(row).collect();
        if let Some(more) = &earlier.more {
            let button = adw::ButtonRow::builder()
                .title(more)
                .end_icon_name("go-next-symbolic")
                .action_name("win.history")
                .build();
            rows.push(button.upcast());
        }
        for row in &rows {
            imp.earlier.add(row);
        }
        imp.rows.replace(rows);
    }

    /// Gives the focus to "Start Quick Test".
    pub(super) fn focus_start(&self) {
        self.imp().start.grab_focus();
    }

    /// Goes back to the top, for another place.
    pub(super) fn scroll_to_top(&self) {
        if let Some(scroller) = self.child().and_downcast::<gtk::ScrolledWindow>() {
            scroller.vadjustment().set_value(0.0);
        }
    }
}

fn set_class(widget: &impl IsA<gtk::Widget>, class: &str, is_set: bool) {
    if is_set {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

/// Makes `notes` the children of `list`, which is shown when there are any.
fn fill(list: &gtk::Box, notes: impl Iterator<Item = gtk::Box>) {
    while let Some(old) = list.first_child() {
        list.remove(&old);
    }
    for note in notes {
        list.append(&note);
    }
    list.set_visible(list.first_child().is_some());
}

/// A sentence with an icon before it, which has the colour of `class`.
fn note(icon: &str, text: &str, class: Option<&str>) -> gtk::Box {
    let image = gtk::Image::builder()
        .icon_name(icon)
        .pixel_size(16)
        .valign(gtk::Align::Start)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    if let Some(class) = class {
        image.add_css_class(class);
    }
    let label = gtk::Label::builder()
        .label(unbroken(text))
        .wrap(true)
        .xalign(0.0)
        .hexpand(true)
        .build();
    let note = gtk::Box::builder().spacing(9).build();
    note.append(&image);
    note.append(&label);
    note
}

fn row(earlier: &EarlierRow) -> gtk::Widget {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&earlier.title))
        .subtitle(glib::markup_escape_text(&unbroken(&earlier.subtitle)))
        .build();
    for tag in &earlier.tags {
        let label = gtk::Label::builder()
            .label(words::tag(*tag))
            .valign(gtk::Align::Center)
            .css_classes(["tag"])
            .build();
        match tag {
            Tag::Stopped => {}
            Tag::Indirect => label.add_css_class("warning"),
            Tag::Failed | Tag::NotFromDrive => label.add_css_class("error"),
        }
        row.add_suffix(&label);
    }
    row.upcast()
}
