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

//! The sidebar of places (ui.md, "Sidebar of places"): the history, the places by section, and "Another
//! Folder…". A row is only replaced when what it says has changed, so the others keep the focus.

use adw::{prelude::*, subclass::prelude::*};
use gettextrs::gettext;
use gtk::glib::{self, clone};

use super::Window;
use crate::{
    application::Application,
    place_entry::{PlaceEntry, PlaceKey, Section},
    shell::{Content, Shell},
    words::{history, live, places as words},
};

/// What a row stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Target {
    History,
    Place(PlaceKey),
    AnotherFolder,
}

/// A row, as it is said.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    target: Target,
    title: String,
    subtitle: Option<String>,
    icon: &'static str,
    tooltip: Option<String>,
    /// Whether a test runs there.
    is_tested: bool,
}

impl Row {
    fn history(results: usize) -> Self {
        Self {
            target: Target::History,
            title: history::title(),
            subtitle: Some(words::results(results)),
            icon: "document-open-recent-symbolic",
            tooltip: None,
            is_tested: false,
        }
    }

    fn place(entry: &PlaceEntry, is_tested: bool) -> Self {
        Self {
            target: Target::Place(entry.key.clone()),
            title: entry.name.clone(),
            subtitle: Some(words::subtitle(entry)),
            icon: entry.icon(),
            tooltip: Some(words::tooltip(entry)),
            is_tested,
        }
    }

    fn another_folder() -> Self {
        Self {
            target: Target::AnotherFolder,
            title: gettext("Another Folder…"),
            subtitle: None,
            icon: "folder-open-symbolic",
            tooltip: Some(gettext("Test a folder you choose")),
            is_tested: false,
        }
    }

    /// What a screen reader says of it. Without a name of its own a row has that of its tooltip, which is the same for
    /// every place of a drive.
    fn name(&self) -> String {
        let testing = self.is_tested.then(live::testing);
        let parts = [Some(self.title.clone()), self.subtitle.clone(), testing];
        parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
    }

    fn item(&self) -> adw::SidebarItem {
        let item = adw::SidebarItem::new(&self.title);
        item.set_icon_name(Some(self.icon));
        item.set_subtitle(self.subtitle.as_deref());
        // Unlike the title and the subtitle, the tooltip is markup.
        let tooltip = self.tooltip.as_deref().map(glib::markup_escape_text);
        item.set_tooltip(tooltip.as_deref());
        if self.is_tested {
            item.set_suffix(Some(&testing_glyph()));
        }
        item
    }
}

/// What marks the place of the test that runs. It stands still, because nothing is to move during a test
/// (ui.md, rule 7).
fn testing_glyph() -> gtk::Image {
    let label = live::testing();
    let glyph = gtk::Image::builder()
        .icon_name("media-playback-start-symbolic")
        .tooltip_text(&label)
        .accessible_role(gtk::AccessibleRole::Img)
        .css_classes(["accent"])
        .build();
    glyph.update_property(&[gtk::accessible::Property::Label(&label)]);
    glyph
}

/// A section that is shown, with its rows. The first one has no title.
#[derive(Debug)]
struct Group {
    of: Option<Section>,
    section: adw::SidebarSection,
    rows: Vec<Row>,
}

/// What the sidebar shows.
#[derive(Debug, Default)]
pub(super) struct Rows {
    groups: Vec<Group>,
}

impl Rows {
    /// Makes `sidebar` show `wanted`, whose sections are in their order.
    fn update(&mut self, sidebar: &adw::Sidebar, wanted: Vec<(Option<Section>, Vec<Row>)>) {
        self.groups.retain(|group| {
            let is_wanted = wanted.iter().any(|(of, _)| *of == group.of);
            if !is_wanted {
                sidebar.remove(&group.section);
            }
            is_wanted
        });
        for (position, (of, rows)) in wanted.into_iter().enumerate() {
            if self.groups.get(position).is_none_or(|group| group.of != of) {
                let section = adw::SidebarSection::new();
                section.set_title(of.map(words::section).as_deref());
                sidebar.insert(section.clone(), i32::try_from(position).unwrap_or(-1));
                self.groups.insert(
                    position,
                    Group {
                        of,
                        section,
                        rows: Vec::new(),
                    },
                );
            }
            if let Some(group) = self.groups.get_mut(position) {
                replace(group, rows);
            }
        }
    }

    /// What the row at `index` stands for, counted over all sections.
    fn target(&self, index: u32) -> Option<Target> {
        self.groups
            .iter()
            .flat_map(|group| &group.rows)
            .nth(usize::try_from(index).ok()?)
            .map(|row| row.target.clone())
    }

    /// Names the rows of `sidebar` for a screen reader: its items have nothing to set that with.
    fn name(&self, sidebar: &adw::Sidebar) {
        let mut widgets = Vec::new();
        rows_of(sidebar.upcast_ref(), &mut widgets);
        let rows = self.groups.iter().flat_map(|group| &group.rows);
        for (widget, row) in widgets.iter().zip(rows) {
            widget.update_property(&[gtk::accessible::Property::Label(&row.name())]);
        }
    }

    fn index_of(&self, target: &Target) -> Option<u32> {
        self.groups
            .iter()
            .flat_map(|group| &group.rows)
            .position(|row| row.target == *target)
            .and_then(|index| u32::try_from(index).ok())
    }
}

/// The rows there should be, by section. An empty section is left out.
fn wanted(shell: &Shell, results: usize, is_testing: bool) -> Vec<(Option<Section>, Vec<Row>)> {
    let tested = shell
        .tested_now()
        .filter(|_| is_testing)
        .map(|entry| &entry.key);
    let mut groups = vec![(None, vec![Row::history(results)])];
    for section in Section::ALL {
        let mut rows: Vec<Row> = shell
            .section(section)
            .map(|entry| Row::place(entry, tested == Some(&entry.key)))
            .collect();
        if section == Section::OtherStorage {
            rows.push(Row::another_folder());
        }
        if !rows.is_empty() {
            groups.push((Some(section), rows));
        }
    }
    groups
}

/// The rows below `widget`, in their order.
fn rows_of(widget: &gtk::Widget, found: &mut Vec<gtk::ListBoxRow>) {
    if let Some(row) = widget.downcast_ref::<gtk::ListBoxRow>() {
        found.push(row.clone());
        return;
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        rows_of(&widget, found);
        child = widget.next_sibling();
    }
}

/// Makes `group` say `rows`, and touches only those between what stays the same at both ends.
fn replace(group: &mut Group, rows: Vec<Row>) {
    let kept = group
        .rows
        .iter()
        .zip(&rows)
        .take_while(|(old, new)| old == new)
        .count();
    let kept_after = group.rows[kept..]
        .iter()
        .rev()
        .zip(rows[kept..].iter().rev())
        .take_while(|(old, new)| old == new)
        .count();
    let position = u32::try_from(kept).unwrap_or(u32::MAX);
    for _ in kept..group.rows.len() - kept_after {
        if let Some(item) = group.section.item(position) {
            group.section.remove(&item);
        }
    }
    for (index, row) in rows
        .iter()
        .enumerate()
        .take(rows.len() - kept_after)
        .skip(kept)
    {
        group
            .section
            .insert(row.item(), i32::try_from(index).unwrap_or(-1));
    }
    group.rows = rows;
}

impl Window {
    /// Acts on the rows that are activated.
    pub(super) fn follow_sidebar(&self) {
        // GTK moves the focus to the first row when the row that had it goes away, and selects it with that.
        self.imp().sidebar.connect_selected_notify(clone!(
            #[weak(rename_to = window)]
            self,
            move |sidebar| {
                if sidebar.selected() != gtk::INVALID_LIST_POSITION && window.has_no_selection() {
                    sidebar.set_selected(gtk::INVALID_LIST_POSITION);
                }
            }
        ));
        self.imp().sidebar.connect_activated(clone!(
            #[weak(rename_to = window)]
            self,
            move |_, index| {
                let target = window.imp().rows.borrow().target(index);
                match target {
                    Some(Target::History) => window.show_history(),
                    Some(Target::Place(key)) => window.show_place(&key),
                    Some(Target::AnotherFolder) => {
                        // It is no page: what was selected stays selected.
                        window.refresh();
                        glib::spawn_future_local(clone!(
                            #[weak]
                            window,
                            async move { window.pick_folder().await }
                        ));
                    }
                    None => {}
                }
            }
        ));
    }

    /// Whether the page that is shown is of no row.
    fn has_no_selection(&self) -> bool {
        self.app().is_some_and(|app| {
            let shell = app.shell();
            match shell.content() {
                Content::Unplugged(_) | Content::NoneTestable => true,
                Content::Test => shell.tested_now().is_none(),
                Content::Loading | Content::Place(_) | Content::History => false,
            }
        })
    }

    /// Shows the places of `app` in the sidebar, and which row is selected.
    pub(super) fn update_sidebar(&self, app: &Application) {
        let imp = self.imp();
        let (wanted, selected) = {
            let shell = app.shell();
            let selected = match shell.content() {
                Content::History => Some(Target::History),
                Content::Place(key) => Some(Target::Place(key.clone())),
                Content::Test => shell
                    .tested_now()
                    .map(|entry| Target::Place(entry.key.clone())),
                Content::Loading | Content::Unplugged(_) | Content::NoneTestable => None,
            };
            (wanted(&shell, app.results(), app.is_testing()), selected)
        };
        let mut rows = imp.rows.take();
        rows.update(&imp.sidebar, wanted);
        rows.name(&imp.sidebar);
        imp.rows.replace(rows);
        let index = selected
            .and_then(|target| imp.rows.borrow().index_of(&target))
            .unwrap_or(gtk::INVALID_LIST_POSITION);
        imp.sidebar.set_selected(index);
    }
}
