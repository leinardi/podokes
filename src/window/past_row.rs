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

//! The row of a test of the past, on the page of its place and in the history (ui.md, "A row"). It opens its result.

use adw::prelude::*;
use gtk::glib;

use crate::{
    history_view::PastRow,
    words::{
        format::unbroken,
        place::{self as words, Tag},
    },
};

/// `tag` as the pill that stands at the end of a row.
pub(super) fn label_of(tag: Tag) -> gtk::Label {
    let label = gtk::Label::builder()
        .label(words::tag(tag))
        .valign(gtk::Align::Center)
        .css_classes(["tag"])
        .build();
    match tag {
        Tag::Stopped => {}
        Tag::Baseline => label.add_css_class("accent"),
        Tag::Indirect | Tag::Damaged => label.add_css_class("warning"),
        Tag::Failed | Tag::NotFromDrive => label.add_css_class("error"),
    }
    label
}

pub(super) fn past_row(past: &PastRow) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(glib::markup_escape_text(&past.title))
        .subtitle(glib::markup_escape_text(&unbroken(&past.subtitle)))
        .activatable(true)
        .action_name("win.show-result")
        .action_target(&past.id.as_str().to_variant())
        .build();
    for tag in &past.tags {
        row.add_suffix(&label_of(*tag));
    }
    let arrow = gtk::Image::builder()
        .icon_name("go-next-symbolic")
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    row.add_suffix(&arrow);
    row
}
