// Copyright 2027 Roberto Leinardi.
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

//! A value of the grid of a quick test (ui.md, "The grid of a quick test"): its number, what has to be known to read it,
//! and behind both a bar. It shows a [`Tile`] and knows nothing of where that comes from.

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

use super::{notes, set_class};
use crate::{
    result_grid::{Remark, SecondValue, Tile, fill},
    results_table::Mark,
    words::format::unbroken,
};

/// The least width of a bar, which is where the scale begins.
const LEAST: f32 = 3.0;

mod imp {
    use std::cell::RefCell;

    use adw::subclass::prelude::*;
    use gtk::{glib, graphene, prelude::*};

    use crate::result_grid::Tile;

    /// How opaque the bar is, and in high contrast.
    const ALPHA: f32 = 0.15;
    const STRONG_ALPHA: f32 = 0.28;

    #[derive(Debug, Default)]
    pub struct GridTile {
        /// What is over the bar.
        pub(super) content: gtk::Box,
        /// What is shown.
        pub(super) shown: RefCell<Option<Tile>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for GridTile {
        const NAME: &'static str = "PodokesGridTile";
        type Type = super::GridTile;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.set_accessible_role(gtk::AccessibleRole::Cell);
        }
    }

    impl ObjectImpl for GridTile {
        fn constructed(&self) {
            self.parent_constructed();
            let tile = self.obj();
            // The cell says all of it in one sentence: what is in a presentation is not read.
            let content = &self.content;
            content.set_accessible_role(gtk::AccessibleRole::Presentation);
            content.set_orientation(gtk::Orientation::Vertical);
            content.set_valign(gtk::Align::Center);
            content.set_hexpand(true);
            content.set_spacing(2);
            content.add_css_class("grid-content");
            tile.append(content);
            tile.add_css_class("grid-tile");
            // The bar ends where the round corners of the tile do.
            tile.set_overflow(gtk::Overflow::Hidden);
            adw::StyleManager::default().connect_closure(
                "notify::high-contrast",
                false,
                glib::closure_local!(
                    #[watch]
                    tile,
                    move |_: adw::StyleManager, _: glib::ParamSpec| tile.queue_draw()
                ),
            );
        }
    }

    impl WidgetImpl for GridTile {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let tile = self.obj();
            if let Some((from, width)) = tile.bar() {
                let alpha = if adw::StyleManager::default().is_high_contrast() {
                    STRONG_ALPHA
                } else {
                    ALPHA
                };
                let colour = tile.color();
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "some hundred pixels, which an f32 holds exactly"
                )]
                let height = tile.height() as f32;
                snapshot.append_color(
                    &colour.with_alpha(colour.alpha() * alpha),
                    &graphene::Rect::new(from, 0.0, width, height),
                );
            }
            self.parent_snapshot(snapshot);
        }
    }

    impl BoxImpl for GridTile {}
}

glib::wrapper! {
    /// The tile.
    pub struct GridTile(ObjectSubclass<imp::GridTile>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl Default for GridTile {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl GridTile {
    pub(super) fn show(&self, tile: &Tile) {
        let imp = self.imp();
        if imp.shown.borrow().as_ref() == Some(tile) {
            return;
        }
        while let Some(old) = imp.content.first_child() {
            imp.content.remove(&old);
        }
        imp.content.append(&number(tile));
        if let Some(second) = &tile.second {
            for widget in second_value(second) {
                imp.content.append(&widget);
            }
        }
        for remark in &tile.remarks {
            imp.content.append(&line(remark));
        }
        // Without a place on the scale it has an outline in place of the background.
        set_class(self, "outlined", tile.bar.is_none());
        self.update_property(&[gtk::accessible::Property::Label(&tile.sentence)]);
        imp.shown.replace(Some(tile.clone()));
        self.queue_draw();
    }

    /// Where its bar begins and how wide it is, if it has one. It fills from where a line of text begins.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        reason = "some hundred pixels, which an f32 holds exactly"
    )]
    pub(super) fn bar(&self) -> Option<(f32, f32)> {
        let speed = self.imp().shown.borrow().as_ref()?.bar?;
        let all = self.width() as f32;
        let width = (fill(speed) as f32 * all).max(LEAST);
        let is_mirrored = self.direction() == gtk::TextDirection::Rtl;
        Some((if is_mirrored { all - width } else { 0.0 }, width))
    }
}

/// The number, with a question mark before it where nobody knows whether it came from the drive.
fn number(tile: &Tile) -> gtk::Box {
    let row = gtk::Box::builder()
        .spacing(8)
        .halign(gtk::Align::End)
        .build();
    if tile.is_not_verified {
        let mark = gtk::Box::default();
        notes::fill_marks(&mark, &[Mark::NotVerified]);
        row.append(&mark);
    }
    let number = gtk::Label::builder()
        .label(&tile.number)
        .css_classes(["grid-number", "numeric"])
        .build();
    set_class(&number, "struck", tile.is_struck);
    set_class(&number, "dimmed", tile.bar.is_none());
    set_class(&number, "missing", tile.bar.is_none() && !tile.is_struck);
    row.append(&number);
    row
}

/// What ordinary files get, and what is to be known of that.
fn second_value(second: &SecondValue) -> Vec<gtk::Widget> {
    let text = words(&second.text);
    text.add_css_class("numeric");
    set_class(&text, "struck", second.is_struck);
    set_class(&text, "dimmed", second.is_struck);
    std::iter::once(text.upcast())
        .chain(second.remarks.iter().map(|remark| line(remark).upcast()))
        .collect()
}

/// The words of `remark`, after its glyph.
fn line(remark: &Remark) -> gtk::Box {
    let row = gtk::Box::builder()
        .spacing(5)
        .halign(gtk::Align::End)
        .build();
    let text = words(&remark.text);
    if let Some(mark) = remark.mark {
        let glyph = gtk::Image::builder()
            .icon_name(mark.glyph().icon())
            .pixel_size(12)
            .valign(gtk::Align::Center)
            .build();
        if let Some(class) = mark.tint().class() {
            glyph.add_css_class(class);
        }
        row.append(&glyph);
        set_class(&text, "error", mark == Mark::NotFromDrive);
        set_class(&text, "grave", mark == Mark::NotFromDrive);
    }
    row.append(&text);
    row
}

fn words(text: &str) -> gtk::Label {
    gtk::Label::builder()
        .label(unbroken(text))
        .wrap(true)
        .wrap_mode(gtk::pango::WrapMode::WordChar)
        .xalign(1.0)
        .justify(gtk::Justification::Right)
        .css_classes(["grid-words"])
        .build()
}
