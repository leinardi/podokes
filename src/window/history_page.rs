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

//! `PodokesHistoryPage`: the tests of the past by their drives (ui.md, "History view"), with a search, a filter and
//! the selection. It shows a [`HistoryView`] and knows nothing of where that comes from; a row opens its result by
//! an action of the window.

use std::{cell::Cell, rc::Rc};

use adw::{prelude::*, subclass::prelude::*};
use bench::file::RunId;
use gtk::{
    gdk,
    glib::{self, clone},
};

use super::{
    history_item::{Choice, HistoryItem, Line},
    history_row::{HistoryHeading, HistoryRow},
    notes,
};
use crate::{
    history::OfWhat,
    history_view::{Filter, HistoryView, LISTED},
    words::history as words,
};

/// How many lines the list gets at once.
const AT_ONCE: usize = 25;

mod imp {
    use std::{
        cell::{Cell, OnceCell, RefCell},
        sync::OnceLock,
    };

    use adw::{prelude::*, subclass::prelude::*};
    use bench::file::RunId;
    use gtk::glib::{self, subclass::Signal};

    use super::super::history_item::Groups;
    use crate::history_view::{Filter, HistoryView};

    /// Told when something else is looked for or selected, so that the page has to be shown anew.
    pub(super) const CHANGED: &str = "changed";

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(resource = "/com/leinardi/Podokes/ui/history_page.ui")]
    #[properties(wrapper_type = super::HistoryPage)]
    pub struct HistoryPage {
        #[template_child]
        pub look: TemplateChild<gtk::Box>,
        #[template_child]
        pub search: TemplateChild<gtk::SearchEntry>,
        #[template_child]
        pub drive: TemplateChild<gtk::DropDown>,
        #[template_child]
        pub count: TemplateChild<gtk::Label>,
        #[template_child]
        pub notes: TemplateChild<gtk::Box>,
        #[template_child]
        pub pages: TemplateChild<gtk::Stack>,
        #[template_child]
        pub list: TemplateChild<gtk::ListView>,
        /// Whether the search and the filter are below each other.
        #[property(get, set = Self::set_narrow)]
        pub narrow: Cell<bool>,
        /// What is shown.
        pub(super) view: RefCell<Option<HistoryView>>,
        pub(super) groups: RefCell<Groups>,
        /// The lines that the list has so far: it makes the widgets of 200 at once, which would hold the window up.
        pub(super) slice: OnceCell<gtk::SliceListModel>,
        /// Whether it gets the others, a few at a time.
        pub(super) is_growing: Cell<bool>,
        /// What is looked for.
        pub(super) filter: RefCell<Filter>,
        /// The results that are selected, in the order in which they were; None while none can be.
        pub(super) selected: RefCell<Option<Vec<RunId>>>,
        /// Whether the search and the filter follow the page, and are not changed by the user.
        pub(super) is_following: Cell<bool>,
    }

    impl HistoryPage {
        fn set_narrow(&self, narrow: bool) {
            self.narrow.set(narrow);
            self.look.set_orientation(if narrow {
                gtk::Orientation::Vertical
            } else {
                gtk::Orientation::Horizontal
            });
        }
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

    #[glib::derived_properties]
    impl ObjectImpl for HistoryPage {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(|| vec![Signal::builder(CHANGED).build()])
        }

        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.set_up_list();
            obj.follow_controls();
        }
    }

    impl WidgetImpl for HistoryPage {}
    impl BinImpl for HistoryPage {}
}

glib::wrapper! {
    /// The page of the history.
    pub struct HistoryPage(ObjectSubclass<imp::HistoryPage>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl HistoryPage {
    fn set_up_list(&self) {
        let imp = self.imp();
        let rows = gtk::SignalListItemFactory::new();
        rows.connect_setup(|_, object| {
            if let Some(item) = object.downcast_ref::<gtk::ListItem>() {
                item.set_child(Some(&HistoryRow::new(item)));
            }
        });
        rows.connect_bind(|_, object| {
            if let Some(item) = object.downcast_ref::<gtk::ListItem>()
                && let Some(row) = item.child().and_downcast::<HistoryRow>()
                && let Some(line) = item.item().and_downcast::<HistoryItem>()
            {
                row.bind(&line);
            }
        });
        rows.connect_unbind(|_, object| {
            let item = object.downcast_ref::<gtk::ListItem>();
            if let Some(row) = item
                .and_then(ListItemExt::child)
                .and_downcast::<HistoryRow>()
            {
                row.unbind();
            }
        });
        let headings = gtk::SignalListItemFactory::new();
        headings.connect_setup(|_, object| {
            if let Some(header) = object.downcast_ref::<gtk::ListHeader>() {
                header.set_child(Some(&HistoryHeading::new()));
            }
        });
        headings.connect_bind(|_, object| {
            if let Some(header) = object.downcast_ref::<gtk::ListHeader>()
                && let Some(heading) = header.child().and_downcast::<HistoryHeading>()
                && let Some(line) = header.item().and_downcast::<HistoryItem>()
                && let Some(group) = line.group()
            {
                heading.bind(&group);
            }
        });
        headings.connect_unbind(|_, object| {
            let header = object.downcast_ref::<gtk::ListHeader>();
            let heading = header.and_then(gtk::ListHeader::child);
            if let Some(heading) = heading.and_downcast::<HistoryHeading>() {
                heading.unbind();
            }
        });
        let model = imp.groups.borrow().model();
        let model = gtk::SliceListModel::new(Some(model), 0, u32::MAX);
        imp.slice.get_or_init(|| model.clone());
        imp.list.set_factory(Some(&rows));
        imp.list.set_header_factory(Some(&headings));
        imp.list
            .set_model(Some(&gtk::NoSelection::new(Some(model))));
        imp.list.connect_activate(clone!(
            #[weak(rename_to = page)]
            self,
            move |list, position| {
                let item = list.model().and_then(|model| model.item(position));
                if let Some(item) = item.and_downcast::<HistoryItem>() {
                    page.activated(&item);
                }
            }
        ));
        self.follow_width();
        // The list selects with it, and has nothing to select.
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        keys.connect_key_pressed(clone!(
            #[weak(rename_to = page)]
            self,
            #[upgrade_or]
            glib::Propagation::Proceed,
            move |_, key, _, _| {
                if key != gdk::Key::space || !page.is_selecting() {
                    return glib::Propagation::Proceed;
                }
                if let Some(id) = page.focused().and_then(|row| row.past()) {
                    page.toggle(&id);
                }
                glib::Propagation::Stop
            }
        ));
        imp.list.add_controller(keys);
    }

    /// Keeps a list that is at its top there while its width changes: the first heading gets another height then, and
    /// the list keeps the place of the line below it.
    fn follow_width(&self) {
        let list = &self.imp().list;
        let Some(place) = list.vadjustment() else {
            return;
        };
        let is_at_top = Rc::new(Cell::new(true));
        let width = Cell::new(0);
        // It is told before the change of the value that comes with it.
        place.connect_changed(clone!(
            #[weak(rename_to = page)]
            self,
            #[strong]
            is_at_top,
            move |place| {
                let new = page.imp().list.width();
                if width.replace(new) != new && is_at_top.get() && place.value() > 0.0 {
                    page.go_to_top(place.clone());
                }
            }
        ));
        place.connect_value_changed(move |place| is_at_top.set(place.value() <= 0.0));
    }

    fn follow_controls(&self) {
        let imp = self.imp();
        imp.search.connect_search_changed(clone!(
            #[weak(rename_to = page)]
            self,
            move |search| page.change_filter(|filter| filter.text = search.text().into())
        ));
        imp.search.connect_stop_search(|search| search.set_text(""));
        imp.drive.connect_selected_notify(clone!(
            #[weak(rename_to = page)]
            self,
            move |drive| {
                // The first one is "All Drives".
                let index = usize::try_from(drive.selected()).unwrap_or_default();
                let chosen = index.checked_sub(1).and_then(|index| {
                    let view = page.imp().view.borrow();
                    let (of_what, _) = view.as_ref()?.choices.get(index)?;
                    Some(of_what.clone())
                });
                page.change_filter(|filter| filter.of_what = chosen);
            }
        ));
    }

    /// Changes what is looked for, and tells when that is something else.
    fn change_filter(&self, change: impl FnOnce(&mut Filter)) {
        let imp = self.imp();
        if imp.is_following.get() {
            return;
        }
        let mut filter = self.filter();
        change(&mut filter);
        let old = imp.filter.replace(filter.clone());
        if old != filter {
            if old.whole == filter.whole {
                // The list is another one, which begins at its top.
                self.grow_from(0);
            }
            self.tell();
        }
    }

    fn tell(&self) {
        self.emit_by_name::<()>(imp::CHANGED, &[]);
    }

    /// Tells `changed` when the page has to be shown anew.
    pub(super) fn connect_changed(&self, changed: impl Fn() + 'static) {
        self.connect_local(imp::CHANGED, false, move |_| {
            changed();
            None
        });
    }

    /// Lets the list have the first lines up to the position `from` and [`AT_ONCE`] more, and the others a few at a
    /// time. It is for changes that bring many of them.
    fn grow_from(&self, from: usize) {
        let imp = self.imp();
        let Some(slice) = imp.slice.get() else {
            return;
        };
        if !self.is_mapped() {
            // Nothing is laid out, and no frame drawn.
            return;
        }
        let end = from.saturating_add(AT_ONCE);
        slice.set_size(u32::try_from(end).unwrap_or(u32::MAX));
        if !imp.is_growing.replace(true) {
            // One step for each frame: more would be laid out together.
            self.add_tick_callback(|page, _| page.grow());
        }
    }

    fn grow(&self) -> glib::ControlFlow {
        let imp = self.imp();
        let Some(slice) = imp.slice.get() else {
            return glib::ControlFlow::Break;
        };
        let has_all = slice
            .model()
            .is_none_or(|model| model.n_items() <= slice.size());
        if has_all {
            slice.set_size(u32::MAX);
            imp.is_growing.set(false);
            return glib::ControlFlow::Break;
        }
        let more = u32::try_from(AT_ONCE).unwrap_or(u32::MAX);
        slice.set_size(slice.size().saturating_add(more));
        glib::ControlFlow::Continue
    }

    /// What is looked for.
    pub(super) fn filter(&self) -> Filter {
        self.imp().filter.borrow().clone()
    }

    /// Looks for `text` in the tests of `of_what`, or of everything.
    pub(super) fn look_for(&self, text: &str, of_what: Option<OfWhat>) {
        let imp = self.imp();
        imp.is_following.set(true);
        imp.search.set_text(text);
        imp.is_following.set(false);
        self.change_filter(|filter| {
            text.clone_into(&mut filter.text);
            filter.of_what = of_what;
        });
    }

    /// Goes back to how the page opens: nothing is looked for or selected, and no group is shown whole.
    pub(super) fn start_over(&self) {
        self.look_for("", None);
        let imp = self.imp();
        imp.filter.replace(Filter::default());
        imp.selected.take();
        imp.view.take();
        let mut groups = imp.groups.borrow_mut();
        groups.update(&[], None, |_| Choice::Off);
    }

    /// Shows `view`. A line that did not change keeps its item, and with it the focus.
    pub(super) fn show(&self, view: HistoryView) {
        let imp = self.imp();
        let old = imp.view.replace(None);
        let is_same = old.as_ref() == Some(&view);
        if !is_same {
            imp.count.set_label(&view.count);
            imp.count.set_visible(view.has_results);
            imp.look.set_visible(view.has_results);
            if old.as_ref().is_none_or(|old| old.notes != view.notes) {
                notes::fill(&imp.notes, view.notes.iter());
            }
            let choices = |view: &HistoryView| -> Vec<String> {
                let names = view.choices.iter().map(|(_, name)| name.clone());
                std::iter::once(words::all_drives()).chain(names).collect()
            };
            imp.pages.set_visible_child_name(if view.has_no_match() {
                "nothing"
            } else {
                "list"
            });
            imp.is_following.set(true);
            let names = choices(&view);
            if old.is_none_or(|old| choices(&old) != names) {
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                imp.drive.set_model(Some(&gtk::StringList::new(&names)));
            }
            imp.is_following.set(false);
        }
        self.follow_filter(&view);
        imp.view.replace(Some(view));
        if !is_same {
            self.show_lines();
        }
    }

    /// Selects in the filter what is looked for; everything, when the last test of that is gone.
    fn follow_filter(&self, view: &HistoryView) {
        let imp = self.imp();
        let mut filter = imp.filter.borrow_mut();
        let chosen = filter.of_what.as_ref().and_then(|chosen| {
            let mut choices = view.choices.iter();
            choices.position(|(of_what, _)| of_what == chosen)
        });
        if chosen.is_none() {
            filter.of_what = None;
        }
        drop(filter);
        let index = chosen.map_or(0, |index| u32::try_from(index + 1).unwrap_or_default());
        imp.is_following.set(true);
        imp.drive.set_selected(index);
        imp.is_following.set(false);
    }

    fn show_lines(&self) {
        let imp = self.imp();
        let view = imp.view.borrow();
        let Some(view) = view.as_ref() else {
            return;
        };
        let selected = imp.selected.borrow().clone();
        let choice = |id: &RunId| match &selected {
            None => Choice::Off,
            Some(selected) if selected.contains(id) => Choice::Selected,
            Some(_) => Choice::NotSelected,
        };
        // The list asks the page for nothing while it is spliced.
        let mut groups = imp.groups.borrow_mut();
        let first = groups.items().first().cloned();
        groups.update(&view.groups, view.unreadable.as_ref(), choice);
        if first != groups.items().first().cloned() {
            self.stay_at_top();
        }
    }

    /// Scrolls to the top once the lines are laid out, if the list is there now. It keeps the place of its first line,
    /// also when others come above it, and those would be out of sight.
    fn stay_at_top(&self) {
        let list = &self.imp().list;
        let Some(place) = list.vadjustment() else {
            return;
        };
        if place.value() <= 0.0 {
            self.go_to_top(place);
        }
    }

    /// Scrolls to the top in the frame after the next one.
    fn go_to_top(&self, place: gtk::Adjustment) {
        let list = &self.imp().list;
        let is_laid_out = Cell::new(false);
        list.add_tick_callback(move |_, _| {
            // The first frame lays them out after this.
            if !is_laid_out.replace(true) {
                return glib::ControlFlow::Continue;
            }
            place.set_value(0.0);
            glib::ControlFlow::Break
        });
    }

    fn activated(&self, item: &HistoryItem) {
        match item.line() {
            Some(Line::Past(past)) => {
                if self.is_selecting() {
                    self.toggle(&past.id);
                } else {
                    let id = past.id.as_str().to_variant();
                    // The window has it, as long as the page is in one.
                    let _ = self.activate_action("win.show-result", Some(&id));
                }
            }
            Some(Line::ShowAll(_)) => {
                if let Some(of_what) = item.group().and_then(|group| group.of_what()) {
                    self.show_all(of_what);
                }
            }
            Some(Line::Unreadable { .. }) | None => {}
        }
    }

    /// Shows every row of the group of `of_what`, for as long as the window is open.
    fn show_all(&self, of_what: OfWhat) {
        let imp = self.imp();
        let is_its = |item: &HistoryItem| {
            let group = item.group();
            group.is_some_and(|group| group.of_what().as_ref() == Some(&of_what))
        };
        let first = imp.groups.borrow().items().iter().position(is_its);
        self.grow_from(first.unwrap_or_default() + LISTED);
        self.change_filter(|filter| filter.whole.push(of_what));
        // The button is gone, and its first row has its place.
        if let Some(first) = first {
            self.focus_line(first + LISTED);
        }
    }

    /// Scrolls to the line `index`, and gives it the focus.
    fn focus_line(&self, index: usize) {
        let list = &self.imp().list;
        let count = list.model().map_or(0, |model| model.n_items());
        if let Some(index) = u32::try_from(index).ok().filter(|index| *index < count) {
            list.scroll_to(index, gtk::ListScrollFlags::FOCUS, None);
            // It gives the focus to that line only when another one has it.
            if list.focus_child().is_none() {
                list.grab_focus();
            }
        }
    }

    /// The row that has the focus.
    fn focused(&self) -> Option<HistoryRow> {
        self.imp().list.focus_child()?.first_child().and_downcast()
    }

    pub(crate) fn focus_search(&self) {
        self.imp().search.grab_focus();
    }

    /// Gives the focus to the list.
    pub(super) fn focus_list(&self) {
        self.imp().list.grab_focus();
    }

    pub(crate) fn is_selecting(&self) -> bool {
        self.imp().selected.borrow().is_some()
    }

    /// The results that are selected.
    pub(crate) fn selected(&self) -> Vec<RunId> {
        self.imp().selected.borrow().clone().unwrap_or_default()
    }

    /// Lets results be selected, with those of `selected` as the first ones; or no more with None.
    pub(crate) fn select(&self, selected: Option<Vec<RunId>>) {
        if *self.imp().selected.borrow() != selected {
            self.imp().selected.replace(selected);
            self.show_lines();
            self.tell();
        }
    }

    /// Selects the result `id`, or does no more.
    pub(crate) fn toggle(&self, id: &RunId) {
        let Some(mut selected) = self.imp().selected.borrow().clone() else {
            return;
        };
        match selected.iter().position(|other| other == id) {
            Some(index) => {
                selected.remove(index);
            }
            None => selected.push(id.clone()),
        }
        self.select(Some(selected));
    }

    /// The tests that the list has, in their order.
    #[cfg(test)]
    pub(crate) fn listed(&self) -> Vec<RunId> {
        let items = self.imp().groups.borrow().items();
        items.iter().filter_map(HistoryItem::past).collect()
    }

    /// Activates the line of the test `id`, or the first "Show All" with None.
    #[cfg(test)]
    pub(super) fn press(&self, id: Option<&RunId>) {
        let items = self.imp().groups.borrow().items();
        let item = items.into_iter().find(|item| match item.line() {
            Some(Line::Past(past)) => Some(&past.id) == id,
            Some(Line::ShowAll(_)) => id.is_none(),
            Some(Line::Unreadable { .. }) | None => false,
        });
        self.activated(&item.expect("the line"));
    }

    /// Whether the list has every line that it is to have.
    #[cfg(test)]
    pub(crate) fn has_all(&self) -> bool {
        !self.imp().is_growing.get()
    }

    /// How many widgets the list has for its lines.
    #[cfg(test)]
    pub(crate) fn row_widgets(&self) -> usize {
        let children =
            std::iter::successors(self.imp().list.first_child(), WidgetExt::next_sibling);
        let rows =
            children.filter(|child| child.first_child().and_downcast::<HistoryRow>().is_some());
        rows.count()
    }

    /// Scrolls to the test `id`, and gives it the focus.
    #[cfg(test)]
    pub(crate) fn focus(&self, id: &RunId) {
        let items = self.imp().groups.borrow().items();
        let index = items
            .iter()
            .position(|item| item.past().as_ref() == Some(id));
        self.focus_line(index.expect("its line"));
    }

    /// The test whose line has the focus, and how far down in the window it is.
    #[cfg(test)]
    pub(crate) fn focused_at(&self) -> Option<(RunId, f32)> {
        let row = self.focused()?;
        let place = row.compute_bounds(self)?;
        Some((row.past()?, place.y()))
    }
}
