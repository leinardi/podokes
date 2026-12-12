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

//! Rows of a glyph and a sentence, as the pages and the results have them, and the glyphs beside a value.

use gtk::{pango, prelude::*};

use crate::{note::Note, results_table::Mark, words::format::unbroken};

/// Makes `notes` the children of `list`, which is shown when there are any.
pub(super) fn fill<'notes>(list: &gtk::Box, notes: impl Iterator<Item = &'notes Note>) {
    while let Some(old) = list.first_child() {
        list.remove(&old);
    }
    for note in notes {
        list.append(&row(note));
    }
    list.set_visible(list.first_child().is_some());
}

/// Makes the glyphs of `marks` the children of `list`, which is shown when there are any.
pub(super) fn fill_marks(list: &gtk::Box, marks: &[Mark]) {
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

/// `note` as a row: its glyph, and its sentence with the words it starts with in bold.
fn row(note: &Note) -> gtk::Box {
    let image = gtk::Image::builder()
        .icon_name(note.glyph.icon())
        .pixel_size(16)
        .valign(gtk::Align::Start)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    if let Some(class) = note.tint.class() {
        image.add_css_class(class);
    }
    let row = gtk::Box::builder().spacing(9).build();
    row.append(&image);
    row.append(&label(note.lead.as_deref(), &note.text));
    row
}

/// `text` after its `lead`, which is bold.
pub(super) fn label(lead: Option<&str>, text: &str) -> gtk::Label {
    let label = gtk::Label::builder()
        .wrap(true)
        .xalign(0.0)
        .hexpand(true)
        .build();
    let text = unbroken(text);
    if let Some(lead) = lead {
        label.set_label(&format!("{lead} {text}"));
        let mut bold = pango::AttrInt::new_weight(pango::Weight::Bold);
        bold.set_end_index(u32::try_from(lead.len()).unwrap_or(u32::MAX));
        let attributes = pango::AttrList::new();
        attributes.insert(bold);
        label.set_attributes(Some(&attributes));
    } else {
        label.set_label(&text);
    }
    label
}
