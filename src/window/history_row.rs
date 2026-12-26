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

//! The widgets of the list of the history: `PodokesHistoryRow` for a line, and `PodokesHistoryHeading` for the title
//! of a group. Each follows the item that it shows.

use adw::{prelude::*, subclass::prelude::*};
use bench::file::RunId;
use gettextrs::gettext;
use gtk::glib::{self, clone};

use super::{
    history_item::{Choice, HistoryGroup, HistoryItem, Line},
    past_row::label_of,
    set_class,
};
use crate::{
    history_view::PastRow,
    words::{format::unbroken, place},
};

mod imp {
    use std::cell::{Cell, OnceCell, RefCell};

    use adw::{prelude::*, subclass::prelude::*};
    use gettextrs::gettext;
    use gtk::glib;

    use super::super::history_item::{HistoryGroup, HistoryItem};

    /// What a widget shows, with the handler that follows it.
    pub(super) type Bound<T> = RefCell<Option<(T, glib::SignalHandlerId)>>;

    #[derive(Debug)]
    pub struct HistoryRow {
        /// A test, or records that cannot be read. An `AdwActionRow` has three times as many widgets.
        pub(super) row: gtk::Box,
        pub(super) title: gtk::Label,
        pub(super) subtitle: gtk::Label,
        pub(super) check: gtk::CheckButton,
        pub(super) tags: gtk::Box,
        pub(super) arrow: gtk::Image,
        /// "Show All", once it was one.
        pub(super) button: OnceCell<gtk::Label>,
        /// The item of the list that it is the widget of, which has its name for a screen reader.
        pub(super) list_item: glib::WeakRef<gtk::ListItem>,
        pub(super) bound: Bound<HistoryItem>,
        /// Whether the check follows its item, and is not pressed.
        pub(super) is_following: Cell<bool>,
    }

    /// A text that wraps, as those of a row do.
    fn label() -> gtk::Label {
        gtk::Label::builder()
            .xalign(0.0)
            .wrap(true)
            .wrap_mode(gtk::pango::WrapMode::WordChar)
            .build()
    }

    impl Default for HistoryRow {
        fn default() -> Self {
            Self {
                row: gtk::Box::builder()
                    .spacing(12)
                    .css_classes(["history-line"])
                    .build(),
                title: label(),
                subtitle: label(),
                // GTK's check takes the Tab key even where it cannot get the focus, unless it is told so in this way.
                check: gtk::CheckButton::builder()
                    .can_focus(false)
                    .focusable(false)
                    .valign(gtk::Align::Center)
                    .tooltip_text(gettext("Select"))
                    .build(),
                tags: gtk::Box::builder().spacing(6).build(),
                arrow: gtk::Image::builder()
                    .icon_name("go-next-symbolic")
                    .accessible_role(gtk::AccessibleRole::Presentation)
                    .build(),
                button: OnceCell::new(),
                list_item: glib::WeakRef::new(),
                bound: RefCell::default(),
                is_following: Cell::default(),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for HistoryRow {
        const NAME: &'static str = "PodokesHistoryRow";
        type Type = super::HistoryRow;
        type ParentType = adw::Bin;
    }

    impl ObjectImpl for HistoryRow {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.add_css_class("history-row");
            for class in ["dimmed", "history-subtitle"] {
                self.subtitle.add_css_class(class);
            }
            let texts = gtk::Box::builder()
                .orientation(gtk::Orientation::Vertical)
                .spacing(3)
                .valign(gtk::Align::Center)
                .hexpand(true)
                .build();
            texts.append(&self.title);
            texts.append(&self.subtitle);
            self.row.append(&self.check);
            self.row.append(&texts);
            self.row.append(&self.tags);
            self.row.append(&self.arrow);
            let lines = gtk::Box::new(gtk::Orientation::Vertical, 0);
            lines.append(&self.row);
            obj.set_child(Some(&lines));
            obj.follow_check();
        }
    }

    impl WidgetImpl for HistoryRow {}
    impl BinImpl for HistoryRow {}

    #[derive(Debug, Default)]
    pub struct HistoryHeading {
        pub(super) title: gtk::Label,
        pub(super) description: gtk::Label,
        pub(super) bound: Bound<HistoryGroup>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for HistoryHeading {
        const NAME: &'static str = "PodokesHistoryHeading";
        type Type = super::HistoryHeading;
        type ParentType = adw::Bin;
    }

    impl ObjectImpl for HistoryHeading {
        fn constructed(&self) {
            self.parent_constructed();
            let lines = gtk::Box::new(gtk::Orientation::Vertical, 6);
            for (label, class) in [(&self.title, "heading"), (&self.description, "dimmed")] {
                label.set_xalign(0.0);
                label.set_wrap(true);
                label.set_wrap_mode(gtk::pango::WrapMode::WordChar);
                label.add_css_class(class);
                lines.append(label);
            }
            self.obj().set_child(Some(&lines));
        }
    }

    impl WidgetImpl for HistoryHeading {}
    impl BinImpl for HistoryHeading {}
}

glib::wrapper! {
    /// A line of the list.
    pub struct HistoryRow(ObjectSubclass<imp::HistoryRow>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

glib::wrapper! {
    /// The title of a group of the list, and what is said of it.
    pub struct HistoryHeading(ObjectSubclass<imp::HistoryHeading>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl HistoryRow {
    /// The widget of `list_item`.
    pub(super) fn new(list_item: &gtk::ListItem) -> Self {
        let row: Self = glib::Object::new();
        row.imp().list_item.set(Some(list_item));
        row
    }

    /// Shows `item`, and follows it.
    pub(super) fn bind(&self, item: &HistoryItem) {
        self.unbind();
        let handler = item.connect_changed(clone!(
            #[weak(rename_to = row)]
            self,
            move || row.show()
        ));
        self.imp().bound.replace(Some((item.clone(), handler)));
        self.show();
    }

    pub(super) fn unbind(&self) {
        if let Some((item, handler)) = self.imp().bound.take() {
            item.disconnect(handler);
        }
    }

    /// The test that it shows, if it does.
    pub(super) fn past(&self) -> Option<RunId> {
        self.imp().bound.borrow().as_ref()?.0.past()
    }

    /// A press on the check is one on its row.
    fn follow_check(&self) {
        self.imp().check.connect_toggled(clone!(
            #[weak(rename_to = row)]
            self,
            move |_| {
                if !row.imp().is_following.get()
                    && let Some(id) = row.past()
                {
                    let id = id.as_str().to_variant();
                    // The window has it, as long as the row is in one.
                    let _ = row.activate_action("win.toggle-result", Some(&id));
                }
            }
        ));
    }

    fn show(&self) {
        let imp = self.imp();
        let Some(item) = imp.bound.borrow().as_ref().map(|(item, _)| item.clone()) else {
            return;
        };
        let Some(line) = item.line() else {
            return;
        };
        let edges = item.edges();
        set_class(self, "first", edges.is_first);
        set_class(self, "last", edges.is_last);
        let is_button = matches!(line, Line::ShowAll(_));
        imp.row.set_visible(!is_button);
        if let Some(button) = imp.button.get() {
            button.set_visible(is_button);
        }
        let is_past = matches!(line, Line::Past(_));
        set_class(self, "pressable", is_past || is_button);
        let name = match line {
            Line::Past(past) => self.show_past(&past, item.choice()),
            Line::ShowAll(title) => {
                self.button().set_label(&title);
                title
            }
            Line::Unreadable { title, subtitle } => {
                imp.title.set_label(&title);
                imp.subtitle.set_label(&subtitle);
                imp.check.set_visible(false);
                imp.tags.set_visible(false);
                imp.arrow.set_visible(false);
                [title, subtitle].join(", ")
            }
        };
        if let Some(list_item) = imp.list_item.upgrade() {
            list_item.set_accessible_label(&name);
            list_item.set_activatable(is_past || is_button);
        }
    }

    /// The button, which most rows never need.
    fn button(&self) -> &gtk::Label {
        self.imp().button.get_or_init(|| {
            let button = gtk::Label::builder()
                .wrap(true)
                .css_classes(["heading", "history-button"])
                .build();
            if let Some(lines) = self.child().and_downcast::<gtk::Box>() {
                lines.append(&button);
            }
            button
        })
    }

    /// Shows `past`, and gives what a screen reader says of it.
    fn show_past(&self, past: &PastRow, choice: Choice) -> String {
        let imp = self.imp();
        imp.title.set_label(&past.title);
        imp.subtitle.set_label(&unbroken(&past.subtitle));
        while let Some(old) = imp.tags.first_child() {
            imp.tags.remove(&old);
        }
        for tag in &past.tags {
            imp.tags.append(&label_of(*tag));
        }
        imp.tags.set_visible(!past.tags.is_empty());
        imp.arrow.set_visible(choice == Choice::Off);
        imp.check.set_visible(choice != Choice::Off);
        imp.is_following.set(true);
        imp.check.set_active(choice == Choice::Selected);
        imp.is_following.set(false);
        let mut said = vec![past.title.clone(), past.subtitle.clone()];
        said.extend(past.tags.iter().copied().map(place::tag));
        said.extend(match choice {
            Choice::Off => None,
            // Translators: said of a result in a list where some can be selected.
            Choice::NotSelected => Some(gettext("Not selected")),
            // Translators: said of a result in a list where some can be selected.
            Choice::Selected => Some(gettext("Selected")),
        });
        said.join(", ")
    }
}

impl HistoryHeading {
    pub(super) fn new() -> Self {
        glib::Object::new()
    }

    /// Shows `group`, and follows it.
    pub(super) fn bind(&self, group: &HistoryGroup) {
        self.unbind();
        let handler = group.connect_changed(clone!(
            #[weak(rename_to = heading)]
            self,
            move || heading.show()
        ));
        self.imp().bound.replace(Some((group.clone(), handler)));
        self.show();
    }

    pub(super) fn unbind(&self) {
        if let Some((group, handler)) = self.imp().bound.take() {
            group.disconnect(handler);
        }
    }

    fn show(&self) {
        let imp = self.imp();
        if let Some((group, _)) = imp.bound.borrow().as_ref() {
            imp.title.set_label(&group.title());
            let description = group.description();
            imp.description.set_visible(!description.is_empty());
            imp.description.set_label(&description);
        }
    }
}
