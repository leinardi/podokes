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

//! `PodokesHistoryPage`: the tests of the past by their drives (ui.md, "History view"). It shows a [`HistoryView`]
//! and knows nothing of where that comes from; a row opens its result by an action of the window.

use adw::{prelude::*, subclass::prelude::*};
use gtk::{glib, glib::clone};

use super::past_row::past_row;
use crate::{
    history::OfWhat,
    history_view::{GroupView, HistoryView, LISTED, UnreadableView},
};

mod imp {
    use std::cell::RefCell;

    use adw::subclass::prelude::*;
    use gtk::glib;

    use super::Group;
    use crate::{history::OfWhat, history_view::HistoryView};

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/history_page.ui")]
    pub struct HistoryPage {
        #[template_child]
        pub count: TemplateChild<gtk::Label>,
        #[template_child]
        pub groups: TemplateChild<gtk::Box>,
        #[template_child]
        pub unreadable: TemplateChild<adw::PreferencesGroup>,
        /// What is shown.
        pub(super) view: RefCell<Option<HistoryView>>,
        /// The groups with their widgets, in their order.
        pub(super) shown: RefCell<Vec<Group>>,
        /// What the groups are of that show all their rows.
        pub(super) whole: RefCell<Vec<OfWhat>>,
        /// The rows of what cannot be read.
        pub(super) unreadable_rows: RefCell<Vec<adw::ActionRow>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for HistoryPage {
        const NAME: &'static str = "PodokesHistoryPage";
        type Type = super::HistoryPage;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for HistoryPage {}
    impl WidgetImpl for HistoryPage {}
    impl BinImpl for HistoryPage {}
}

glib::wrapper! {
    /// The page of the history.
    pub struct HistoryPage(ObjectSubclass<imp::HistoryPage>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// A group that is shown.
#[derive(Debug)]
pub(super) struct Group {
    view: GroupView,
    /// Whether all its rows are there.
    is_whole: bool,
    widget: adw::PreferencesGroup,
    /// The widgets of its rows, in their order.
    rows: Vec<adw::ActionRow>,
}

impl Group {
    /// The place of the row that has the focus.
    fn focused(&self) -> Option<usize> {
        self.rows.iter().position(WidgetExt::is_focus)
    }
}

impl HistoryPage {
    /// Shows `view`. A group that did not change keeps its widgets.
    pub(super) fn show(&self, view: HistoryView) {
        let imp = self.imp();
        if imp.view.borrow().as_ref() == Some(&view) {
            return;
        }
        imp.count.set_label(&view.count);
        self.show_groups(&view.groups);
        self.show_unreadable(view.unreadable.as_ref());
        imp.view.replace(Some(view));
    }

    fn show_groups(&self, views: &[GroupView]) {
        let imp = self.imp();
        let mut old = imp.shown.take();
        let whole = imp.whole.borrow().clone();
        let mut shown: Vec<Group> = Vec::new();
        let mut focus = None;
        for view in views {
            let is_whole = whole.contains(&view.of_what);
            let before = old
                .iter()
                .position(|group| group.view.of_what == view.of_what)
                .map(|index| old.remove(index));
            let group = match before {
                Some(before) if before.view == *view && before.is_whole == is_whole => before,
                before => {
                    let group = self.group(view, is_whole);
                    if let Some(before) = before {
                        if let Some(index) = before.focused() {
                            let id = before.view.rows.get(index).map(|row| &row.id);
                            let index = view.rows.iter().position(|row| Some(&row.id) == id);
                            focus = index.and_then(|index| group.rows.get(index)).cloned();
                        }
                        imp.groups.remove(&before.widget);
                    }
                    imp.groups.append(&group.widget);
                    group
                }
            };
            let above = shown.last().map(|group| &group.widget);
            imp.groups.reorder_child_after(&group.widget, above);
            shown.push(group);
        }
        for group in old {
            imp.groups.remove(&group.widget);
        }
        imp.shown.replace(shown);
        if let Some(row) = focus {
            row.grab_focus();
        }
    }

    fn group(&self, view: &GroupView, is_whole: bool) -> Group {
        let widget = adw::PreferencesGroup::builder()
            .title(glib::markup_escape_text(&view.title))
            .description(glib::markup_escape_text(&view.description))
            .build();
        let listed = if is_whole { view.rows.len() } else { LISTED };
        let rows: Vec<adw::ActionRow> = view.rows.iter().take(listed).map(past_row).collect();
        for row in &rows {
            widget.add(row);
        }
        if let Some(show_all) = view.show_all.as_ref().filter(|_| !is_whole) {
            let button = adw::ButtonRow::builder().title(show_all).build();
            let of_what = view.of_what.clone();
            button.connect_activated(clone!(
                #[weak(rename_to = page)]
                self,
                move |_| page.show_all(&of_what)
            ));
            widget.add(&button);
        }
        Group {
            view: view.clone(),
            is_whole,
            widget,
            rows,
        }
    }

    /// Shows every row of the group of `of_what`, for as long as the window is open.
    fn show_all(&self, of_what: &OfWhat) {
        let imp = self.imp();
        imp.whole.borrow_mut().push(of_what.clone());
        let views: Vec<GroupView> = imp
            .view
            .borrow()
            .as_ref()
            .map_or_else(Vec::new, |view| view.groups.clone());
        self.show_groups(&views);
        // The button is gone, and its first row has its place.
        let next = imp
            .shown
            .borrow()
            .iter()
            .find(|group| group.view.of_what == *of_what)
            .and_then(|group| group.rows.get(LISTED).cloned());
        if let Some(row) = next {
            row.grab_focus();
        }
    }

    fn show_unreadable(&self, unreadable: Option<&UnreadableView>) {
        let imp = self.imp();
        for row in imp.unreadable_rows.take() {
            imp.unreadable.remove(&row);
        }
        imp.unreadable.set_visible(unreadable.is_some());
        let Some(unreadable) = unreadable else {
            return;
        };
        imp.unreadable
            .set_title(&glib::markup_escape_text(&unreadable.title));
        let rows: Vec<adw::ActionRow> = unreadable
            .rows
            .iter()
            .map(|(title, subtitle)| {
                adw::ActionRow::builder()
                    .title(glib::markup_escape_text(title))
                    .subtitle(glib::markup_escape_text(subtitle))
                    .build()
            })
            .collect();
        for row in &rows {
            imp.unreadable.add(row);
        }
        imp.unreadable_rows.replace(rows);
    }

    /// Presses "Show All" of the first group that has it.
    #[cfg(test)]
    pub(super) fn press_show_all(&self) {
        let of_what = self
            .imp()
            .shown
            .borrow()
            .iter()
            .find(|group| !group.is_whole && group.view.show_all.is_some())
            .map(|group| group.view.of_what.clone());
        self.show_all(&of_what.expect("a group with more rows"));
    }

    /// The rows that are shown, group by group.
    #[cfg(test)]
    pub(super) fn rows(&self) -> Vec<adw::ActionRow> {
        let shown = self.imp().shown.borrow();
        shown.iter().flat_map(|group| group.rows.clone()).collect()
    }
}
