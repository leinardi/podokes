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

//! `PodokesComparisonDialog`: two or more results of one kind beside each other (ui.md, "Comparison dialog"). It shows a
//! [`ComparisonView`], which is made anew when another reference or direction is chosen, and when the history changes.

use adw::{prelude::*, subclass::prelude::*};
use bench::state::Direction;
use gtk::glib::{self, clone};

use super::{comparison_table::Shown, line_sample::LineSample, notes};
use crate::{
    comparison::{Compared, ComparisonTable, ComparisonView, Curves},
    words::comparison as words,
};

const READING: &str = "reading";
const WRITING: &str = "writing";

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::{prelude::*, subclass::prelude::*};
    use gtk::glib;

    use super::super::{comparison_table::ComparisonTable, graph::Graph};
    use crate::comparison::{Choice, Compared, ComparisonView};

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(resource = "/com/leinardi/Podokes/ui/comparison_dialog.ui")]
    #[properties(wrapper_type = super::ComparisonDialog)]
    pub struct ComparisonDialog {
        #[template_child]
        pub pages: TemplateChild<gtk::Stack>,
        #[template_child]
        pub nothing: TemplateChild<adw::StatusPage>,
        #[template_child]
        pub scroller: TemplateChild<gtk::ScrolledWindow>,
        /// What stands above curves, in the place of the reference.
        #[template_child]
        pub overlaid: TemplateChild<gtk::Label>,
        #[template_child]
        pub compared_with: TemplateChild<gtk::Box>,
        #[template_child]
        pub reference: TemplateChild<gtk::DropDown>,
        #[template_child]
        pub direction: TemplateChild<adw::ToggleGroup>,
        #[template_child]
        pub notes: TemplateChild<gtk::Box>,
        /// What only curves have: the graph, the line on each run, and why one is not whole.
        #[template_child]
        pub curves: TemplateChild<gtk::Box>,
        #[template_child]
        pub graph: TemplateChild<Graph>,
        #[template_child]
        pub lines: TemplateChild<gtk::Box>,
        #[template_child]
        pub curve_notes: TemplateChild<gtk::Box>,
        #[template_child]
        pub table: TemplateChild<ComparisonTable>,
        #[template_child]
        pub caption: TemplateChild<gtk::Label>,
        /// Whether the ways of working are above their values.
        #[property(get, set = Self::set_narrow)]
        pub narrow: Cell<bool>,
        /// What is compared, in the order of time.
        pub(super) runs: RefCell<Vec<Compared>>,
        pub(super) choice: RefCell<Choice>,
        pub(super) now_ms: Cell<u64>,
        pub(super) shown: RefCell<Option<ComparisonView>>,
        /// Whether the controls follow what is shown, and nobody chooses.
        pub(super) is_following: Cell<bool>,
    }

    impl ComparisonDialog {
        fn set_narrow(&self, narrow: bool) {
            self.narrow.set(narrow);
            self.table.set_narrow(narrow);
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ComparisonDialog {
        const NAME: &'static str = "PodokesComparisonDialog";
        type Type = super::ComparisonDialog;
        type ParentType = adw::Dialog;

        fn class_init(klass: &mut Self::Class) {
            ComparisonTable::ensure_type();
            Graph::ensure_type();
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for ComparisonDialog {
        fn constructed(&self) {
            self.parent_constructed();
            self.obj().follow_controls();
        }
    }

    impl WidgetImpl for ComparisonDialog {}
    impl AdwDialogImpl for ComparisonDialog {}
}

glib::wrapper! {
    /// The dialog.
    pub struct ComparisonDialog(ObjectSubclass<imp::ComparisonDialog>)
        @extends adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}

impl ComparisonDialog {
    /// The comparison of `runs`, which are of one kind, at `now_ms`.
    pub(super) fn new(mut runs: Vec<Compared>, now_ms: u64) -> Self {
        let dialog: Self = glib::Object::new();
        let imp = dialog.imp();
        runs.sort_by_key(|compared| compared.run.started_ms);
        let (title, description) = words::nothing();
        imp.nothing.set_title(&title);
        imp.nothing.set_description(Some(&description));
        imp.runs.replace(runs);
        imp.now_ms.set(now_ms);
        dialog.show();
        if !imp.compared_with.is_visible() && !imp.direction.is_visible() {
            // Without a control the focus would go to the table, and the dialog would open there instead of at its top.
            dialog.set_focus(Some(&*imp.scroller));
        }
        dialog
    }

    fn follow_controls(&self) {
        let imp = self.imp();
        imp.reference.connect_selected_notify(clone!(
            #[weak(rename_to = dialog)]
            self,
            move |list| {
                let imp = dialog.imp();
                if imp.is_following.get() {
                    return;
                }
                let id = usize::try_from(list.selected()).ok().and_then(|index| {
                    let runs = imp.runs.borrow();
                    runs.get(index).map(|compared| compared.run.id.clone())
                });
                imp.choice.borrow_mut().reference = id;
                dialog.show();
            }
        ));
        imp.direction.connect_active_name_notify(clone!(
            #[weak(rename_to = dialog)]
            self,
            move |toggles| {
                if dialog.imp().is_following.get() {
                    return;
                }
                let is_writing = toggles.active_name().as_deref() == Some(WRITING);
                dialog.choose(if is_writing {
                    Direction::Writing
                } else {
                    Direction::Reading
                });
            }
        ));
    }

    /// Shows the values of `direction`.
    pub(super) fn choose(&self, direction: Direction) {
        self.imp().choice.borrow_mut().direction = direction;
        self.show();
    }

    /// Follows the history: `marks` gives the note of a result and whether it is a baseline, or None when it is gone.
    pub(super) fn follow(&self, marks: impl Fn(&Compared) -> Option<(Option<String>, bool)>) {
        self.imp().runs.borrow_mut().retain_mut(|compared| {
            let Some((note, is_baseline)) = marks(compared) else {
                return false;
            };
            compared.note = note;
            compared.is_baseline = is_baseline;
            true
        });
        self.show();
    }

    fn show(&self) {
        let imp = self.imp();
        let view = ComparisonView::of(&imp.runs.borrow(), &imp.choice.borrow(), imp.now_ms.get());
        if imp.shown.borrow().as_ref() == Some(&view) {
            return;
        }
        self.set_title(&view.title);
        let is_nothing = view.table.is_none() && view.curves.is_none();
        imp.pages
            .set_visible_child_name(if is_nothing { "nothing" } else { "table" });
        imp.compared_with.set_visible(view.table.is_some());
        imp.notes.set_visible(view.table.is_some());
        imp.overlaid.set_visible(view.curves.is_some());
        imp.curves.set_visible(view.curves.is_some());
        let direction = match (&view.table, &view.curves) {
            (Some(table), _) => Some(table.direction),
            (None, Some(curves)) => curves.direction,
            (None, None) => None,
        };
        imp.direction.set_visible(direction.is_some());
        imp.is_following.set(true);
        if let Some(direction) = direction {
            imp.direction.set_active_name(Some(match direction {
                Direction::Reading => READING,
                Direction::Writing => WRITING,
            }));
        }
        if let Some(table) = &view.table {
            self.show_values(table);
        }
        imp.is_following.set(false);
        if let Some(curves) = &view.curves {
            self.show_curves(curves);
        }
        imp.shown.replace(Some(view));
    }

    fn show_values(&self, table: &ComparisonTable) {
        let imp = self.imp();
        let old = imp.shown.borrow();
        let old = old.as_ref().and_then(|old| old.table.as_ref());
        if old.map(|old| &old.references) != Some(&table.references) {
            let names: Vec<&str> = table.references.iter().map(String::as_str).collect();
            imp.reference.set_model(Some(&gtk::StringList::new(&names)));
        }
        imp.reference
            .set_selected(u32::try_from(table.reference).unwrap_or(gtk::INVALID_LIST_POSITION));
        notes::fill(&imp.notes, table.notes.iter());
        imp.table.show(Shown::Values(table.clone()));
        imp.caption.set_label(&table.caption);
    }

    fn show_curves(&self, curves: &Curves) {
        let imp = self.imp();
        imp.overlaid.set_label(&curves.text);
        imp.graph.set_reads_out(false);
        imp.graph.draw(curves.graph.clone());
        while let Some(old) = imp.lines.first_child() {
            imp.lines.remove(&old);
        }
        for line in &curves.lines {
            let row = gtk::Box::builder().spacing(9).build();
            row.append(&LineSample::new(line.look));
            row.append(&notes::label(Some(&line.lead), &line.text));
            imp.lines.append(&row);
        }
        imp.curve_notes.set_visible(!curves.notes.is_empty());
        notes::fill(&imp.curve_notes, curves.notes.iter());
        imp.table.show(Shown::List(curves.list.clone()));
        imp.caption.set_label(&curves.caption);
    }

    /// Whether the table scrolls sideways, and whether a part of its height is out of sight.
    #[cfg(test)]
    pub(crate) fn scrolls(&self) -> (bool, bool) {
        self.imp().table.scrolls()
    }

    /// Gives the focus to the button of the direction that is shown.
    #[cfg(test)]
    pub(crate) fn focus_direction(&self) {
        self.imp()
            .direction
            .child_focus(gtk::DirectionType::TabForward);
    }

    /// Whether the focus is at the buttons of the direction.
    #[cfg(test)]
    pub(crate) fn has_focus_at_direction(&self) -> bool {
        let focus = self.root().and_then(|root| root.focus());
        focus.is_some_and(|focus| focus.is_ancestor(&*self.imp().direction))
    }

    /// Whether it shows its top.
    #[cfg(test)]
    pub(crate) fn is_at_top(&self) -> bool {
        self.imp().scroller.vadjustment().value() == 0.0
    }

    /// The controls as they are used: which result is the reference, and the button of the direction.
    #[cfg(test)]
    pub(crate) fn press(&self, reference: u32, direction: Direction) {
        self.imp().reference.set_selected(reference);
        self.imp().direction.set_active_name(Some(match direction {
            Direction::Reading => READING,
            Direction::Writing => WRITING,
        }));
    }
}
