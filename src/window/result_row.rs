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

//! `PodokesResultRow`: one way of working in the table of results, whose values open to what else fio says of them
//! (ui.md, "Head and rows" and "The opened row").

use adw::{prelude::*, subclass::prelude::*};
use bench::state::Direction;
use gtk::glib;

use super::set_class;
use crate::{
    results_table::{Detail, Row},
    words::result as words,
};

/// How wide a value of the opened row is where there is little room.
const NARROW_VALUE: i32 = 84;

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::{
        glib::{self, clone},
        prelude::*,
    };

    use super::super::result_cell::ResultCell;
    use crate::results_table::Row;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/result_row.ui")]
    pub struct ResultRow {
        #[template_child]
        pub top: TemplateChild<gtk::Box>,
        #[template_child]
        pub toggle: TemplateChild<gtk::Button>,
        #[template_child]
        pub chevron: TemplateChild<gtk::Image>,
        #[template_child]
        pub name: TemplateChild<gtk::Label>,
        #[template_child]
        pub technical: TemplateChild<gtk::Label>,
        #[template_child]
        pub reading: TemplateChild<ResultCell>,
        #[template_child]
        pub writing: TemplateChild<ResultCell>,
        #[template_child]
        pub details: TemplateChild<gtk::Box>,
        #[template_child]
        pub meaning: TemplateChild<gtk::Label>,
        #[template_child]
        pub lines: TemplateChild<gtk::Box>,
        #[template_child]
        pub commands: TemplateChild<adw::WrapBox>,
        #[template_child]
        pub copy: TemplateChild<gtk::Button>,
        #[template_child]
        pub copy_content: TemplateChild<adw::ButtonContent>,
        #[template_child]
        pub place: TemplateChild<gtk::Label>,
        pub(super) is_narrow: Cell<bool>,
        pub(super) is_open: Cell<bool>,
        /// What is shown.
        pub(super) shown: RefCell<Option<Row>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ResultRow {
        const NAME: &'static str = "PodokesResultRow";
        type Type = super::ResultRow;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            ResultCell::ensure_type();
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for ResultRow {
        fn constructed(&self) {
            self.parent_constructed();
            let row = self.obj();
            self.toggle.connect_clicked(clone!(
                #[weak]
                row,
                move |_| row.set_open(!row.imp().is_open.get())
            ));
            self.copy.connect_clicked(clone!(
                #[weak]
                row,
                move |_| row.copy_commands()
            ));
        }
    }
    impl WidgetImpl for ResultRow {}
    impl BinImpl for ResultRow {}
}

glib::wrapper! {
    /// The row.
    pub struct ResultRow(ObjectSubclass<imp::ResultRow>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl ResultRow {
    pub(super) fn new() -> Self {
        let row: Self = glib::Object::new();
        let imp = row.imp();
        imp.reading
            .set_direction(&words::direction(Direction::Reading));
        imp.writing
            .set_direction(&words::direction(Direction::Writing));
        row
    }

    pub(super) fn set_narrow(&self, narrow: bool) {
        let imp = self.imp();
        imp.is_narrow.set(narrow);
        imp.top.set_orientation(if narrow {
            gtk::Orientation::Vertical
        } else {
            gtk::Orientation::Horizontal
        });
        imp.reading.set_narrow(narrow);
        imp.writing.set_narrow(narrow);
        if let Some(row) = imp.shown.borrow().as_ref() {
            self.show_details(&row.details);
        }
    }

    pub(super) fn show(&self, row: &Row) {
        let imp = self.imp();
        if imp.shown.borrow().as_ref() == Some(row) {
            return;
        }
        imp.name.set_label(&row.name);
        imp.technical.set_label(&row.technical);
        imp.reading.show(&row.reading);
        imp.writing.show(&row.writing);
        imp.meaning.set_visible(row.meaning.is_some());
        imp.meaning
            .set_label(row.meaning.as_deref().unwrap_or_default());
        if imp.shown.borrow().as_ref().map(|old| &old.details) != Some(&row.details) {
            self.show_details(&row.details);
        }
        imp.commands.set_visible(row.commands.is_some());
        if let Some(commands) = &row.commands {
            imp.copy_content
                .set_label(&words::copy_commands(commands.count));
            imp.place.set_label(&commands.place);
        }
        imp.details
            .update_property(&[gtk::accessible::Property::Label(&words::details_of(
                &row.name,
            ))]);
        imp.shown.replace(Some(row.clone()));
        self.name_toggle();
    }

    /// Opens the row, or closes it.
    pub(super) fn set_open(&self, is_open: bool) {
        let imp = self.imp();
        imp.is_open.set(is_open);
        imp.details.set_visible(is_open);
        imp.chevron.set_icon_name(Some(if is_open {
            "pan-down-symbolic"
        } else {
            "pan-end-symbolic"
        }));
        imp.toggle
            .update_state(&[gtk::accessible::State::Expanded(Some(is_open))]);
        self.name_toggle();
    }

    fn name_toggle(&self) {
        let imp = self.imp();
        if let Some(row) = imp.shown.borrow().as_ref() {
            let label = if imp.is_open.get() {
                words::hide_details(&row.name, &row.technical)
            } else {
                words::show_details(&row.name, &row.technical)
            };
            imp.toggle
                .update_property(&[gtk::accessible::Property::Label(&label)]);
        }
    }

    fn show_details(&self, details: &[Detail]) {
        let imp = self.imp();
        while let Some(old) = imp.lines.first_child() {
            imp.lines.remove(&old);
        }
        let width = if imp.is_narrow.get() {
            NARROW_VALUE
        } else {
            super::VALUE_WIDTH
        };
        for detail in details {
            let name = gtk::Label::builder()
                .label(&detail.name)
                .xalign(0.0)
                .hexpand(true)
                .wrap(true)
                .css_classes(["dimmed"])
                .build();
            let line = gtk::Box::builder().spacing(12).build();
            line.append(&name);
            for (direction, value) in [
                (Direction::Reading, &detail.reading),
                (Direction::Writing, &detail.writing),
            ] {
                let label = gtk::Label::builder()
                    .label(value)
                    .xalign(0.0)
                    .wrap(true)
                    .width_request(width)
                    .max_width_chars(1)
                    .css_classes(["numeric"])
                    .build();
                set_class(
                    &label,
                    "error",
                    detail.is_doubt && value != crate::words::format::NOTHING,
                );
                label.update_property(&[gtk::accessible::Property::Label(&words::sentence(
                    direction,
                    std::slice::from_ref(value),
                ))]);
                line.append(&label);
            }
            imp.lines.append(&line);
        }
    }

    #[cfg(test)]
    pub(super) fn press(&self) {
        self.imp().toggle.emit_clicked();
    }

    #[cfg(test)]
    pub(super) fn press_copy(&self) {
        self.imp().copy.emit_clicked();
    }

    /// Copies the commands that measured the values.
    fn copy_commands(&self) {
        let shown = self.imp().shown.borrow();
        let Some(commands) = shown.as_ref().and_then(|row| row.commands.as_ref()) else {
            return;
        };
        self.clipboard().set_text(&commands.text);
        let count = u32::try_from(commands.count).unwrap_or(u32::MAX);
        if let Err(error) = self.activate_action("win.commands-copied", Some(&count.to_variant())) {
            tracing::warn!("The copy of the commands cannot be told: {error}");
        }
    }
}
