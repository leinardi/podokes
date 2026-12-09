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

//! What the list of the history is made of: items, each a line of a group, and the groups. They are changed in
//! place, and spliced where something comes or goes, so that the list keeps the focus and where it is scrolled to.

use std::{collections::BTreeSet, ops::Range};

use adw::{prelude::*, subclass::prelude::*};
use bench::file::RunId;
use gtk::{gio, glib};

use crate::{
    history::OfWhat,
    history_view::{GroupView, PastRow, UnreadableView},
};

/// How many places of a group are changed one by one. With more, everything between them is.
const MOST_SPLICES: usize = 40;

/// What a line stands for.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Past(RunId),
    ShowAll,
    /// Its title.
    Unreadable(String),
}

/// A line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// A test, which can be opened or selected.
    Past(PastRow),
    /// What brings the other tests of its group.
    ShowAll(String),
    /// Records that cannot be read.
    Unreadable { title: String, subtitle: String },
}

impl Line {
    fn key(&self) -> Key {
        match self {
            Self::Past(row) => Key::Past(row.id.clone()),
            Self::ShowAll(_) => Key::ShowAll,
            Self::Unreadable { title, .. } => Key::Unreadable(title.clone()),
        }
    }
}

/// Whether a line is the first or the last one of its group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Edges {
    pub(super) is_first: bool,
    pub(super) is_last: bool,
}

/// Whether tests are being selected, and a test is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Choice {
    /// None are.
    #[default]
    Off,
    NotSelected,
    Selected,
}

mod imp {
    use std::{
        cell::{Cell, OnceCell, RefCell},
        sync::OnceLock,
    };

    use adw::subclass::prelude::*;
    use gtk::{
        gio,
        glib::{self, subclass::Signal},
    };

    use super::{Choice, Edges, Line};
    use crate::history::OfWhat;

    /// Told when an item or a group says something else.
    pub(super) const CHANGED: &str = "changed";

    fn signals() -> Vec<Signal> {
        vec![Signal::builder(CHANGED).build()]
    }

    #[derive(Debug, Default)]
    pub struct HistoryItem {
        pub(super) line: RefCell<Option<Line>>,
        pub(super) edges: Cell<Edges>,
        pub(super) choice: Cell<Choice>,
        pub(super) group: glib::WeakRef<super::HistoryGroup>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for HistoryItem {
        const NAME: &'static str = "PodokesHistoryItem";
        type Type = super::HistoryItem;
    }

    impl ObjectImpl for HistoryItem {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(signals)
        }
    }

    #[derive(Debug, Default)]
    pub struct HistoryGroup {
        /// None for the records that cannot be read.
        pub(super) of_what: RefCell<Option<OfWhat>>,
        pub(super) title: RefCell<String>,
        pub(super) description: RefCell<String>,
        pub(super) items: OnceCell<gio::ListStore>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for HistoryGroup {
        const NAME: &'static str = "PodokesHistoryGroup";
        type Type = super::HistoryGroup;
    }

    impl ObjectImpl for HistoryGroup {
        fn signals() -> &'static [Signal] {
            static SIGNALS: OnceLock<Vec<Signal>> = OnceLock::new();
            SIGNALS.get_or_init(signals)
        }
    }
}

glib::wrapper! {
    /// An item of the list: a line.
    pub struct HistoryItem(ObjectSubclass<imp::HistoryItem>);
}

glib::wrapper! {
    /// The lines of a drive, or those of the records that cannot be read.
    pub struct HistoryGroup(ObjectSubclass<imp::HistoryGroup>);
}

impl HistoryItem {
    fn new(line: Line, group: &HistoryGroup) -> Self {
        let item: Self = glib::Object::new();
        item.imp().line.replace(Some(line));
        item.imp().group.set(Some(group));
        item
    }

    /// Makes it say `line`, and tells that when it is something else.
    fn update(&self, line: Line, edges: Edges, choice: Choice) {
        let imp = self.imp();
        let is_same = imp.line.borrow().as_ref() == Some(&line)
            && imp.edges.get() == edges
            && imp.choice.get() == choice;
        if !is_same {
            imp.line.replace(Some(line));
            imp.edges.set(edges);
            imp.choice.set(choice);
            self.emit_by_name::<()>(imp::CHANGED, &[]);
        }
    }

    pub(super) fn line(&self) -> Option<Line> {
        self.imp().line.borrow().clone()
    }

    /// The test that it stands for, if it is one.
    pub(super) fn past(&self) -> Option<RunId> {
        match self.imp().line.borrow().as_ref()? {
            Line::Past(row) => Some(row.id.clone()),
            Line::ShowAll(_) | Line::Unreadable { .. } => None,
        }
    }

    pub(super) fn edges(&self) -> Edges {
        self.imp().edges.get()
    }

    pub(super) fn choice(&self) -> Choice {
        self.imp().choice.get()
    }

    pub(super) fn group(&self) -> Option<HistoryGroup> {
        self.imp().group.upgrade()
    }

    pub(super) fn connect_changed(&self, tell: impl Fn() + 'static) -> glib::SignalHandlerId {
        self.connect_local(imp::CHANGED, false, move |_| {
            tell();
            None
        })
    }
}

impl HistoryGroup {
    fn new(of_what: Option<OfWhat>) -> Self {
        let group: Self = glib::Object::new();
        group.imp().of_what.replace(of_what);
        group
    }

    fn items(&self) -> &gio::ListStore {
        self.imp()
            .items
            .get_or_init(gio::ListStore::new::<HistoryItem>)
    }

    pub(super) fn of_what(&self) -> Option<OfWhat> {
        self.imp().of_what.borrow().clone()
    }

    pub(super) fn title(&self) -> String {
        self.imp().title.borrow().clone()
    }

    pub(super) fn description(&self) -> String {
        self.imp().description.borrow().clone()
    }

    pub(super) fn connect_changed(&self, tell: impl Fn() + 'static) -> glib::SignalHandlerId {
        self.connect_local(imp::CHANGED, false, move |_| {
            tell();
            None
        })
    }

    fn update(&self, view: Shown, choice: impl Fn(&RunId) -> Choice) {
        let imp = self.imp();
        if *imp.title.borrow() != view.title || *imp.description.borrow() != view.description {
            imp.title.replace(view.title);
            imp.description.replace(view.description);
            self.emit_by_name::<()>(imp::CHANGED, &[]);
        }
        let items = self.items();
        let old: Vec<Key> = lines(items).iter().map(Line::key).collect();
        let new: Vec<Key> = view.lines.iter().map(Line::key).collect();
        for splice in splices(&old, &new) {
            let added: Vec<HistoryItem> = view.lines[splice.added]
                .iter()
                .map(|line| HistoryItem::new(line.clone(), self))
                .collect();
            items.splice(position(splice.at), position(splice.removed), &added);
        }
        let last = view.lines.len().saturating_sub(1);
        for (index, line) in view.lines.into_iter().enumerate() {
            let choice = match &line {
                Line::Past(row) => choice(&row.id),
                Line::ShowAll(_) | Line::Unreadable { .. } => Choice::Off,
            };
            let edges = Edges {
                is_first: index == 0,
                is_last: index == last,
            };
            if let Some(item) = item(items, index) {
                item.update(line, edges, choice);
            }
        }
    }
}

fn position(index: usize) -> u32 {
    u32::try_from(index).unwrap_or(u32::MAX)
}

fn item(items: &gio::ListStore, index: usize) -> Option<HistoryItem> {
    items.item(position(index)).and_downcast()
}

fn lines(items: &gio::ListStore) -> Vec<Line> {
    items
        .iter::<HistoryItem>()
        .filter_map(|item| item.ok()?.line())
        .collect()
}

/// A group as it is to be shown.
struct Shown {
    title: String,
    description: String,
    lines: Vec<Line>,
}

/// What the list shows, group by group.
#[derive(Debug)]
pub(super) struct Groups {
    groups: Vec<HistoryGroup>,
    /// The lists of their items, which is what makes a section of each.
    sections: gio::ListStore,
}

impl Default for Groups {
    fn default() -> Self {
        Self {
            groups: Vec::new(),
            sections: gio::ListStore::new::<gio::ListStore>(),
        }
    }
}

impl Groups {
    /// All items, with a section for each group.
    pub(super) fn model(&self) -> gtk::FlattenListModel {
        gtk::FlattenListModel::new(Some(self.sections.clone()))
    }

    /// Shows `views`, and after them `unreadable`. `choice` says of each test whether it is selected.
    pub(super) fn update(
        &mut self,
        views: &[GroupView],
        unreadable: Option<&UnreadableView>,
        choice: impl Fn(&RunId) -> Choice,
    ) {
        let of_drives = views.iter().map(|view| {
            let rows = view.rows.iter().cloned().map(Line::Past);
            let shown = Shown {
                title: view.title.clone(),
                description: view.description.clone(),
                lines: rows
                    .chain(view.show_all.clone().map(Line::ShowAll))
                    .collect(),
            };
            (Some(view.of_what.clone()), shown)
        });
        let of_unreadable = unreadable.map(|view| {
            let line = |(title, subtitle): &(String, String)| Line::Unreadable {
                title: title.clone(),
                subtitle: subtitle.clone(),
            };
            let shown = Shown {
                title: view.title.clone(),
                description: String::new(),
                lines: view.rows.iter().map(line).collect(),
            };
            (None, shown)
        });
        let wanted: Vec<(Option<OfWhat>, Shown)> = of_drives.chain(of_unreadable).collect();
        self.arrange(
            &wanted
                .iter()
                .map(|(of_what, _)| of_what)
                .collect::<Vec<_>>(),
        );
        for (group, (_, shown)) in self.groups.iter().zip(wanted) {
            group.update(shown, &choice);
        }
    }

    /// Has a group for each of `wanted`, in their order. Those that stay keep their items.
    fn arrange(&mut self, wanted: &[&Option<OfWhat>]) {
        // A number for each, those that are there first.
        let old: Vec<usize> = (0..self.groups.len()).collect();
        let new: Vec<usize> = wanted
            .iter()
            .enumerate()
            .map(|(index, of_what)| {
                let mut groups = self.groups.iter();
                groups
                    .position(|group| group.of_what() == **of_what)
                    .unwrap_or(old.len() + index)
            })
            .collect();
        for splice in splices(&old, &new) {
            let added: Vec<HistoryGroup> = wanted[splice.added]
                .iter()
                .map(|of_what| HistoryGroup::new((*of_what).clone()))
                .collect();
            let lists: Vec<gio::ListStore> =
                added.iter().map(|group| group.items().clone()).collect();
            let end = splice.at + splice.removed;
            self.sections
                .splice(position(splice.at), position(splice.removed), &lists);
            self.groups.splice(splice.at..end, added);
        }
    }

    /// The items in their order.
    pub(super) fn items(&self) -> Vec<HistoryItem> {
        let items = self.groups.iter().map(HistoryGroup::items);
        items
            .flat_map(|items| items.iter::<HistoryItem>().filter_map(Result::ok))
            .collect()
    }
}

/// A change of a list: at a place, so many go and those of the new list come.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Splice {
    /// Where, once the changes before it are made.
    at: usize,
    removed: usize,
    added: Range<usize>,
}

/// What makes `new` of `old`, one change after the other. What is in both stays, where it has the same order.
fn splices<K: Ord>(old: &[K], new: &[K]) -> Vec<Splice> {
    let (is_old, is_new): (BTreeSet<&K>, BTreeSet<&K>) =
        (old.iter().collect(), new.iter().collect());
    let stays = old.iter().filter(|key| is_new.contains(key));
    if !stays.eq(new.iter().filter(|key| is_old.contains(key))) {
        return vec![middle(old, new)];
    }
    let mut splices = Vec::new();
    let (mut from, mut to) = (0, 0);
    loop {
        let goes = old[from..].iter().take_while(|key| !is_new.contains(key));
        let comes = new[to..].iter().take_while(|key| !is_old.contains(key));
        let (removed, added) = (goes.count(), comes.count());
        if removed + added > 0 {
            splices.push(Splice {
                at: to,
                removed,
                added: to..to + added,
            });
        }
        from += removed + 1;
        to += added + 1;
        if from > old.len() {
            break;
        }
    }
    if splices.len() > MOST_SPLICES {
        return vec![middle(old, new)];
    }
    splices
}

/// The one change of everything between what is the same at both ends.
fn middle<K: PartialEq>(old: &[K], new: &[K]) -> Splice {
    let before = old.iter().zip(new).take_while(|(old, new)| old == new);
    let before = before.count();
    let after = old[before..].iter().rev().zip(new[before..].iter().rev());
    let after = after.take_while(|(old, new)| old == new).count();
    Splice {
        at: before,
        removed: old.len() - before - after,
        added: before..new.len() - after,
    }
}

#[cfg(test)]
mod tests {
    use gtk::glib::clone;

    use super::*;

    /// `old` after the changes, which has to be `new`, and how many of those that stay were left alone.
    fn changed(old: &[u32], new: &[u32]) -> (Vec<u32>, usize, usize) {
        let mut list = old.to_vec();
        let splices = splices(old, new);
        let mut removed = 0;
        for splice in &splices {
            removed += splice.removed;
            let end = splice.at + splice.removed;
            list.splice(splice.at..end, new[splice.added.clone()].iter().copied());
        }
        (list, old.len() - removed, splices.len())
    }

    #[test]
    fn a_list_becomes_the_other_and_what_is_in_both_stays() {
        for (old, new, stay, times) in [
            (&[][..], &[][..], 0, 0),
            (&[], &[1, 2], 0, 1),
            (&[1, 2], &[], 0, 1),
            (&[1, 2, 3], &[1, 2, 3], 3, 0),
            (&[1, 2, 3], &[0, 1, 2, 3], 3, 1),
            (&[1, 2, 3, 4, 5], &[1, 3, 5, 6], 3, 3),
            (&[1, 3, 5], &[1, 2, 3, 4, 5], 3, 2),
            (&[1, 2, 3], &[4, 2, 5], 1, 2),
            // Another order: what is between the ends that stay is new.
            (&[1, 2, 3, 4], &[1, 3, 2, 4], 2, 1),
        ] {
            assert_eq!(changed(old, new), (new.to_vec(), stay, times), "{old:?}");
        }
        let every: Vec<u32> = (0..1_000).collect();
        let second: Vec<u32> = (0..1_000).step_by(2).collect();
        let (list, _, times) = changed(&every, &second);
        assert_eq!((list, times), (second, 1));
    }

    fn group(title: &str, ids: &[u32], show_all: Option<&str>) -> GroupView {
        GroupView {
            of_what: OfWhat::Place {
                identity: machine::places::PlaceIdentity::FileSystem(title.to_owned()),
                is_own_storage: false,
                folder: None,
            },
            title: title.to_owned(),
            description: format!("{} results", ids.len()),
            rows: ids
                .iter()
                .map(|id| PastRow {
                    id: format!("{id:032x}").parse().expect("an ID"),
                    title: id.to_string(),
                    subtitle: String::new(),
                    tags: Vec::new(),
                })
                .collect(),
            show_all: show_all.map(str::to_owned),
        }
    }

    #[test]
    fn a_result_that_comes_or_goes_leaves_the_items_of_the_others() {
        let mut groups = Groups::default();
        let titles = |groups: &Groups| -> Vec<String> {
            let line = |item: HistoryItem| match item.line().expect("a line") {
                Line::Past(row) => row.title,
                Line::ShowAll(title) | Line::Unreadable { title, .. } => title,
            };
            groups.items().into_iter().map(line).collect()
        };
        let off = |_: &RunId| Choice::Off;
        groups.update(
            &[group("a", &[9, 7, 5], Some("all")), group("b", &[8], None)],
            None,
            off,
        );
        assert_eq!(titles(&groups), ["9", "7", "5", "all", "8"]);
        let before = groups.items();
        assert!(before[0].edges().is_first && !before[0].edges().is_last);
        assert!(before[3].edges().is_last && before[4].edges().is_first);
        let told = std::rc::Rc::new(std::cell::Cell::new(0));
        for item in &before {
            item.connect_changed(clone!(
                #[strong]
                told,
                move || told.set(told.get() + 1)
            ));
        }

        let unreadable = UnreadableView {
            title: "Unreadable".to_owned(),
            rows: vec![("1 damaged".to_owned(), String::new())],
        };
        let is_seven = |id: &RunId| {
            if id.as_str().ends_with('7') {
                Choice::Selected
            } else {
                Choice::Off
            }
        };
        let views = [
            group("c", &[1], None),
            group("a", &[9, 8, 7], None),
            group("b", &[8], None),
        ];
        groups.update(&views, Some(&unreadable), is_seven);
        assert_eq!(titles(&groups), ["1", "9", "8", "7", "8", "1 damaged"]);
        let after = groups.items();
        assert_eq!(
            (&after[1], &after[3], &after[4]),
            (&before[0], &before[1], &before[4])
        );
        // That one is selected and the last one now, and nothing else has changed.
        assert_eq!((told.get(), after[3].choice()), (1, Choice::Selected));
        // Each group is a list of its own, which makes a section of it.
        let sections: Vec<u32> = groups
            .sections
            .iter::<gio::ListStore>()
            .map(|section| section.expect("a list").n_items())
            .collect();
        assert_eq!(sections, [1, 3, 1, 1]);
        assert_eq!(after[2].group().expect("its group").title(), "a");
    }
}
