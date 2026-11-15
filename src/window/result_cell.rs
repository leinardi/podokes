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

//! `PodokesResultCell`: one value of the table of results, with its marks and its repeats (ui.md, "Value cell").

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

use super::set_class;
use crate::{
    results_table::{Cell, Mark},
    words::{
        format::{NOTHING, unbroken},
        result as words,
    },
};

mod imp {
    use std::cell::RefCell;

    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

    use super::super::spread_strip::SpreadStrip;
    use crate::results_table::Cell;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/result_cell.ui")]
    pub struct ResultCell {
        #[template_child]
        pub direction: TemplateChild<gtk::Label>,
        #[template_child]
        pub speed: TemplateChild<gtk::Label>,
        #[template_child]
        pub unit: TemplateChild<gtk::Label>,
        #[template_child]
        pub marks: TemplateChild<gtk::Box>,
        #[template_child]
        pub strip: TemplateChild<SpreadStrip>,
        #[template_child]
        pub line: TemplateChild<gtk::Label>,
        #[template_child]
        pub normal_files: TemplateChild<gtk::Label>,
        #[template_child]
        pub normal_doubt: TemplateChild<gtk::Label>,
        /// What is shown.
        pub(super) shown: RefCell<Option<Cell>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ResultCell {
        const NAME: &'static str = "PodokesResultCell";
        type Type = super::ResultCell;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            SpreadStrip::ensure_type();
            klass.bind_template();
            klass.set_accessible_role(gtk::AccessibleRole::Group);
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for ResultCell {}
    impl WidgetImpl for ResultCell {}
    impl BinImpl for ResultCell {}
}

glib::wrapper! {
    /// The cell.
    pub struct ResultCell(ObjectSubclass<imp::ResultCell>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl ResultCell {
    /// The name of the direction, which is said where the table has no head.
    pub(super) fn set_direction(&self, direction: &str) {
        self.imp().direction.set_label(direction);
    }

    pub(super) fn set_narrow(&self, narrow: bool) {
        self.imp().direction.set_visible(narrow);
        self.set_width_request(if narrow { -1 } else { super::VALUE_WIDTH });
    }

    pub(super) fn show(&self, cell: &Cell) {
        let imp = self.imp();
        if imp.shown.borrow().as_ref() == Some(cell) {
            return;
        }
        imp.speed
            .set_label(cell.speed.as_deref().unwrap_or(NOTHING));
        set_class(&*imp.speed, "struck", cell.is_struck);
        set_class(
            &*imp.speed,
            "dimmed",
            cell.is_struck || cell.speed.is_none(),
        );
        imp.unit.set_visible(cell.speed.is_some());
        set_class(self, "now", cell.is_now);
        if imp.shown.borrow().as_ref().map(|old| &old.marks) != Some(&cell.marks) {
            self.show_marks(&cell.marks);
        }
        imp.strip.draw(cell.strip.clone());
        imp.line.set_label(&cell.line);
        set_class(&*imp.line, "error", cell.is_struck);
        set_class(&*imp.line, "dimmed", !cell.is_struck);
        imp.normal_files.set_visible(cell.normal_files.is_some());
        imp.normal_doubt.set_visible(false);
        if let Some(normal) = &cell.normal_files {
            let is_struck = normal.is_struck();
            imp.normal_files
                .set_label(&unbroken(&words::normal_files(&normal.speed)));
            set_class(&*imp.normal_files, "struck", is_struck);
            set_class(&*imp.normal_files, "dimmed", is_struck);
            imp.normal_doubt.set_visible(normal.doubt.is_some());
            imp.normal_doubt
                .set_label(&normal.doubt.map_or_default(words::mark));
            set_class(&*imp.normal_doubt, "error", is_struck);
            set_class(&*imp.normal_doubt, "dimmed", !is_struck);
        }
        self.set_tooltip_text(Some(&words::tooltip(&imp.direction.label(), &cell.marks)));
        self.update_property(&[gtk::accessible::Property::Label(&cell.sentence)]);
        imp.shown.replace(Some(cell.clone()));
    }

    fn show_marks(&self, marks: &[Mark]) {
        let list = &self.imp().marks;
        while let Some(old) = list.first_child() {
            list.remove(&old);
        }
        for mark in marks {
            let image = gtk::Image::builder()
                .icon_name(mark.glyph().icon())
                .pixel_size(12)
                .valign(gtk::Align::Center)
                .css_classes(["mark"])
                .build();
            if let Some(class) = mark.tint().class() {
                image.add_css_class(class);
            }
            list.append(&image);
        }
        list.set_visible(!marks.is_empty());
    }
}
