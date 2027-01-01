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

//! `PodokesComparisonTable`: the values of quick tests beside each other, or those of curves (ui.md, "Comparison dialog").
//! It has nothing to press, and scrolls sideways where the results have no room.

use adw::{prelude::*, subclass::prelude::*};
use gettextrs::gettext;
use gtk::glib;

use crate::{
    comparison::{self, Cell, Column, Said, curves::List},
    words::format::NOTHING,
};

/// The least width of a result, and of the column of the ways of working.
const RUN_WIDTH: i32 = 150;
const NARROW_RUN_WIDTH: i32 = 96;
const WORKLOAD_WIDTH: i32 = 200;
/// A note or a reason is broken after this many characters, so that it does not take the room of the other results.
const HEAD_CHARS: i32 = 28;

/// The least width of a run in the list of curves, and of what its rows are.
const LISTED_RUN_WIDTH: i32 = 130;
const LISTED_WIDTH: i32 = 110;

/// What the table has.
#[derive(Clone, Debug)]
pub(super) enum Shown {
    /// The values of quick tests, with their verdicts.
    Values(comparison::ComparisonTable),
    /// Those of curves.
    List(List),
}

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::{prelude::*, subclass::prelude::*};
    use gtk::glib;

    use super::Shown;

    #[derive(Debug, Default)]
    pub struct ComparisonTable {
        pub(super) grid: gtk::Grid,
        pub(super) scroller: gtk::ScrolledWindow,
        pub(super) is_narrow: Cell<bool>,
        pub(super) shown: RefCell<Option<Shown>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ComparisonTable {
        const NAME: &'static str = "PodokesComparisonTable";
        type Type = super::ComparisonTable;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            klass.set_accessible_role(gtk::AccessibleRole::Group);
        }
    }

    impl ObjectImpl for ComparisonTable {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            // It takes the focus, and GTK gives a scrolled window a role that has no name.
            self.scroller
                .set_accessible_role(gtk::AccessibleRole::Group);
            self.scroller
                .set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Never);
            self.scroller.set_child(Some(&self.grid));
            obj.set_child(Some(&self.scroller));
            // The table is measured below.
            obj.set_layout_manager(None::<gtk::LayoutManager>);
            obj.set_overflow(gtk::Overflow::Hidden);
            obj.add_css_class("card");
        }
    }

    impl ComparisonTable {
        /// Whether the scrollbars are drawn over what they scroll, as the desktop has it.
        fn has_overlay_bars(&self) -> bool {
            self.obj().settings().is_gtk_overlay_scrolling()
        }
    }

    impl WidgetImpl for ComparisonTable {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        /// A scrolled window is as high as its content would be at its narrowest, where every text wraps. This is as high
        /// as the table is at the width that it gets.
        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            if orientation == gtk::Orientation::Horizontal {
                return self.scroller.measure(orientation, -1);
            }
            let (least, ..) = self.grid.measure(gtk::Orientation::Horizontal, -1);
            let width = if for_size < 0 {
                -1
            } else {
                for_size.max(least)
            };
            let (height, ..) = self.grid.measure(orientation, width);
            // A scrollbar that is always shown takes its room from the table.
            let has_bar = width > for_size && !self.has_overlay_bars();
            let bar = if has_bar {
                self.scroller.hscrollbar().measure(orientation, -1).0
            } else {
                0
            };
            (height + bar, height + bar, -1, -1)
        }

        fn size_allocate(&self, width: i32, height: i32, baseline: i32) {
            // GTK wants a widget measured before it gets its size.
            self.scroller.measure(gtk::Orientation::Vertical, width);
            self.scroller.allocate(width, height, baseline, None);
        }
    }
    impl BinImpl for ComparisonTable {}
}

glib::wrapper! {
    /// The table.
    pub struct ComparisonTable(ObjectSubclass<imp::ComparisonTable>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl ComparisonTable {
    pub(super) fn show(&self, shown: Shown) {
        let label = match &shown {
            Shown::Values(_) => gettext("Comparison, one value per workload and run"),
            Shown::List(_) => gettext("Values of each run, row by row"),
        };
        let label = gtk::accessible::Property::Label(&label);
        // What scrolls takes the focus, so that the arrows can do that.
        self.imp()
            .scroller
            .update_property(std::slice::from_ref(&label));
        self.update_property(&[label]);
        self.imp().shown.replace(Some(shown));
        self.fill();
    }

    pub(super) fn set_narrow(&self, narrow: bool) {
        self.imp().is_narrow.set(narrow);
        self.fill();
    }

    /// Whether it scrolls sideways, and whether a part of its height is out of sight.
    #[cfg(test)]
    pub(super) fn scrolls(&self) -> (bool, bool) {
        let scroller = &self.imp().scroller;
        let [sideways, down] = [scroller.hadjustment(), scroller.vadjustment()]
            .map(|adjustment| adjustment.upper() > adjustment.page_size());
        (sideways, down)
    }

    fn fill(&self) {
        let imp = self.imp();
        let grid = &imp.grid;
        while let Some(old) = grid.first_child() {
            grid.remove(&old);
        }
        match imp.shown.borrow().as_ref() {
            Some(Shown::Values(table)) => self.fill_values(table),
            Some(Shown::List(list)) => self.fill_list(list),
            None => {}
        }
    }

    /// A row for each block size or amount. There is room for it in a narrow window too, since it scrolls sideways.
    fn fill_list(&self, list: &List) {
        let imp = self.imp();
        let grid = &imp.grid;
        let first = texts(-1, &[(&list.first, &["dimmed"])]);
        first.add_css_class("comparison-cell");
        first.set_width_request(LISTED_WIDTH);
        grid.attach(&first, 0, 0, 1, 1);
        for (column, index) in list.columns.iter().zip(1..) {
            let head = head(column);
            head.set_width_request(LISTED_RUN_WIDTH);
            grid.attach(&head, index, 0, 1, 1);
        }
        for (row, line) in list.rows.iter().zip(1..) {
            let name = texts(-1, &[(&row.name, &["numeric"])]);
            name.add_css_class("comparison-cell");
            name.add_css_class("below");
            grid.attach(&name, 0, line, 1, 1);
            for (cell, index) in row.cells.iter().zip(1..) {
                let mut parts: Vec<(&str, &[&str])> = vec![(&cell.value, &["numeric"])];
                parts.extend(
                    cell.lines
                        .iter()
                        .map(|text| (&**text, &["caption", "dimmed"][..])),
                );
                let value = in_sentence(&texts(-1, &parts), &cell.sentence);
                value.add_css_class("below");
                grid.attach(&value, index, line, 1, 1);
            }
        }
    }

    fn fill_values(&self, table: &comparison::ComparisonTable) {
        let imp = self.imp();
        let grid = &imp.grid;
        let is_narrow = imp.is_narrow.get();
        // A narrow one has the ways of working above their values.
        let first = i32::from(!is_narrow);
        if !is_narrow {
            let head = texts(
                -1,
                &[(&crate::words::comparison::workload_column(), &["dimmed"])],
            );
            head.add_css_class("comparison-cell");
            head.set_width_request(WORKLOAD_WIDTH);
            grid.attach(&head, 0, 0, 1, 1);
        }
        for (column, index) in table.columns.iter().zip(first..) {
            let head = head(column);
            head.set_width_request(if is_narrow {
                NARROW_RUN_WIDTH
            } else {
                RUN_WIDTH
            });
            grid.attach(&head, index, 0, 1, 1);
        }
        let count = i32::try_from(table.columns.len()).unwrap_or(i32::MAX);
        let mut line = 1;
        for row in &table.rows {
            let name = texts(
                -1,
                &[
                    (&row.name, &["heading"]),
                    (&row.technical, &["monospace", "caption", "dimmed"]),
                ],
            );
            name.add_css_class("comparison-cell");
            name.add_css_class("below");
            if is_narrow {
                name.add_css_class("workload");
                grid.attach(&name, 0, line, count, 1);
                line += 1;
            } else {
                grid.attach(&name, 0, line, 1, 1);
            }
            for (cell, index) in row.cells.iter().zip(first..) {
                let value = value(cell);
                if !is_narrow {
                    value.add_css_class("below");
                }
                grid.attach(&value, index, line, 1, 1);
            }
            line += 1;
        }
    }
}

/// The `parts` below each other, each with its style classes. They ask for no more than `widest` characters, or for all
/// that they have with −1.
fn texts(widest: i32, parts: &[(&str, &[&str])]) -> gtk::Box {
    let list = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(3)
        .build();
    for (text, classes) in parts {
        let label = gtk::Label::builder()
            .label(*text)
            .xalign(0.0)
            .wrap(true)
            .max_width_chars(widest)
            .css_classes(*classes)
            .build();
        list.append(&label);
    }
    list
}

fn head(column: &Column) -> gtk::Box {
    let head = texts(
        HEAD_CHARS,
        &[
            (&column.day, &["heading"]),
            (&column.line, &["caption", "dimmed"]),
        ],
    );
    head.set_hexpand(true);
    head.add_css_class("comparison-cell");
    if column.is_reference {
        head.add_css_class("reference");
        let tag = gtk::Label::builder()
            .label(crate::words::comparison::reference())
            .halign(gtk::Align::Start)
            .css_classes(["tag", "accent"])
            .build();
        head.append(&tag);
    }
    head
}

/// A value, of which a screen reader hears one sentence.
fn value(cell: &Cell) -> gtk::Box {
    let speed = gtk::Label::builder()
        .label(cell.speed.as_deref().unwrap_or(NOTHING))
        .css_classes(["heading", "numeric"])
        .build();
    if cell.is_struck {
        speed.add_css_class("struck");
    }
    if cell.is_struck || cell.speed.is_none() {
        speed.add_css_class("dimmed");
    }
    let figure = gtk::Box::builder().spacing(6).build();
    figure.append(&speed);
    if cell.speed.is_some() {
        let unit = gtk::Label::builder()
            .label(crate::words::result::unit())
            .css_classes(["caption", "dimmed"])
            .build();
        figure.append(&unit);
    }
    let parts = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(3)
        .build();
    parts.append(&figure);
    if let Some(said) = &cell.said {
        parts.append(&verdict(said));
    }
    for line in &cell.lines {
        let label = gtk::Label::builder()
            .label(line)
            .xalign(0.0)
            .wrap(true)
            .css_classes(["caption", if cell.is_struck { "error" } else { "dimmed" }])
            .build();
        parts.append(&label);
    }
    let value = in_sentence(&parts, &cell.sentence);
    if cell.is_reference {
        value.add_css_class("reference");
    }
    value
}

/// A cell with `parts`, of which a screen reader hears `sentence` alone. What holds them has the role of a presentation,
/// since GTK takes the state "hidden" back when a widget is shown.
fn in_sentence(parts: &gtk::Box, sentence: &str) -> gtk::Box {
    let value = gtk::Box::builder()
        .accessible_role(gtk::AccessibleRole::Group)
        .hexpand(true)
        .css_classes(["comparison-cell"])
        .build();
    value.update_property(&[gtk::accessible::Property::Label(sentence)]);
    let unread = gtk::Box::builder()
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    unread.append(parts);
    value.append(&unread);
    value
}

fn verdict(said: &Said) -> gtk::Box {
    let image = gtk::Image::builder()
        .icon_name(said.glyph.icon())
        .pixel_size(12)
        .valign(gtk::Align::Start)
        .margin_top(2)
        .build();
    let label = gtk::Label::builder()
        .label(&said.text)
        .xalign(0.0)
        .wrap(true)
        .build();
    let row = gtk::Box::builder()
        .spacing(6)
        .css_classes(["comparison-verdict", said.class])
        .build();
    row.set_tooltip_text(said.tooltip.as_deref());
    row.append(&image);
    row.append(&label);
    row
}
