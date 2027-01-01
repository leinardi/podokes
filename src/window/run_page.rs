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

//! `PodokesRunPage`: the page of a test, while it runs and when it has ended (ui.md, "The run view while a quick
//! test runs"). It shows a [`RunView`] and knows nothing of where that comes from. Nothing on it moves by itself:
//! a test is not to be disturbed (ui.md, rule 7).

use adw::{prelude::*, subclass::prelude::*};
use gtk::{gio, glib};

#[cfg(test)]
use super::results_table::ResultsTable;
use super::set_class;
use crate::{
    run_view::{Card, Progress, RunView},
    words::{
        format::{NOTHING, unbroken},
        result as result_words,
    },
};

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::{
        glib::{self, clone},
        prelude::*,
    };

    use super::super::{
        answer_card::AnswerCard, block_sizes::BlockSizes, results_table::ResultsTable,
        sparkline::Sparkline, write_curve::WriteCurve,
    };
    use crate::run_view::RunView;

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(resource = "/com/leinardi/Podokes/ui/run_page.ui")]
    #[properties(wrapper_type = super::RunPage)]
    pub struct RunPage {
        #[template_child]
        pub running: TemplateChild<gtk::Box>,
        #[template_child]
        pub header: TemplateChild<gtk::Box>,
        #[template_child]
        pub title: TemplateChild<gtk::Label>,
        #[template_child]
        pub pill: TemplateChild<gtk::Box>,
        #[template_child]
        pub pill_icon: TemplateChild<gtk::Image>,
        #[template_child]
        pub pill_text: TemplateChild<gtk::Label>,
        #[template_child]
        pub caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub sentence: TemplateChild<gtk::Label>,
        #[template_child]
        pub stop: TemplateChild<gtk::Button>,
        #[template_child]
        pub elapsed: TemplateChild<gtk::Label>,
        #[template_child]
        pub left: TemplateChild<gtk::Label>,
        #[template_child]
        pub progress: TemplateChild<gtk::ProgressBar>,
        #[template_child]
        pub live: TemplateChild<gtk::Box>,
        #[template_child]
        pub live_speed: TemplateChild<gtk::Box>,
        #[template_child]
        pub now: TemplateChild<gtk::Label>,
        #[template_child]
        pub speed: TemplateChild<gtk::Label>,
        #[template_child]
        pub unit: TemplateChild<gtk::Label>,
        #[template_child]
        pub spark: TemplateChild<gtk::Box>,
        #[template_child]
        pub spark_caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub sparkline: TemplateChild<Sparkline>,
        #[template_child]
        pub limited: TemplateChild<gtk::Label>,
        #[template_child]
        pub note: TemplateChild<gtk::Box>,
        #[template_child]
        pub note_text: TemplateChild<gtk::Label>,
        #[template_child]
        pub answer: TemplateChild<AnswerCard>,
        #[template_child]
        pub table: TemplateChild<ResultsTable>,
        #[template_child]
        pub block_sizes: TemplateChild<BlockSizes>,
        #[template_child]
        pub write_curve: TemplateChild<WriteCurve>,
        /// Whether what is beside each other goes below each other.
        #[property(get, set = Self::set_narrow)]
        pub narrow: Cell<bool>,
        /// What is shown.
        pub(super) view: RefCell<Option<RunView>>,
    }

    impl RunPage {
        fn set_narrow(&self, narrow: bool) {
            self.narrow.set(narrow);
            for group in [&self.header, &self.live] {
                group.set_orientation(if narrow {
                    gtk::Orientation::Vertical
                } else {
                    gtk::Orientation::Horizontal
                });
            }
            // At the end of the row, or below the speed.
            self.limited.set_xalign(if narrow { 0.0 } else { 1.0 });
            self.answer.set_narrow(narrow);
            self.table.set_narrow(narrow);
            self.block_sizes.set_narrow(narrow);
            self.write_curve.set_narrow(narrow);
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for RunPage {
        const NAME: &'static str = "PodokesRunPage";
        type Type = super::RunPage;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            AnswerCard::ensure_type();
            BlockSizes::ensure_type();
            ResultsTable::ensure_type();
            Sparkline::ensure_type();
            WriteCurve::ensure_type();
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for RunPage {
        fn constructed(&self) {
            self.parent_constructed();
            self.answer.connect_shows_grid_notify(clone!(
                #[weak(rename_to = page)]
                self.obj(),
                move |_| page.show_table()
            ));
        }
    }

    impl WidgetImpl for RunPage {}
    impl BinImpl for RunPage {}
}

glib::wrapper! {
    /// The page of a test.
    pub struct RunPage(ObjectSubclass<imp::RunPage>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl RunPage {
    /// Shows `view`. The widgets stay, so the button that has the focus keeps it.
    pub(super) fn show(&self, view: RunView) {
        let imp = self.imp();
        if imp.view.borrow().as_ref() == Some(&view) {
            return;
        }
        let is_running = matches!(view.card, Card::Running(_));
        imp.running.set_visible(is_running);
        imp.answer.set_visible(!is_running);
        match &view.card {
            Card::Running(progress) => self.show_progress(progress),
            Card::Over(answer) => imp.answer.show(answer),
        }
        imp.table.show(view.table.clone());
        // While a test runs the pointer must not make the window draw.
        imp.block_sizes.set_reads_out(!is_running);
        imp.block_sizes.show(view.block_sizes.as_ref());
        imp.write_curve.set_reads_out(!is_running);
        imp.write_curve.show(view.write.as_ref());
        imp.view.replace(Some(view));
        self.show_table();
    }

    /// Follows the view of a finished quick test that is chosen in `settings`.
    pub(super) fn follow(&self, settings: &gio::Settings) {
        self.imp().answer.follow(settings);
    }

    /// Shows the table, if there is one, unless the grid is in its place. Its open rows stay open.
    fn show_table(&self) {
        let imp = self.imp();
        let has_table = imp.view.borrow().as_ref().is_some_and(|view| {
            let has_grid = matches!(view.card, Card::Over(_)) && imp.answer.shows_grid();
            view.table.is_some() && !has_grid
        });
        imp.table.set_visible(has_table);
    }

    fn show_progress(&self, progress: &Progress) {
        let imp = self.imp();
        imp.title.set_label(&progress.title);
        imp.pill_icon.set_icon_name(Some(progress.doing.icon()));
        imp.pill_text.set_label(&progress.doing.text());
        set_class(&*imp.pill, "accent", progress.doing.is_accented());
        imp.caption.set_label(&progress.caption);
        imp.sentence.set_label(&progress.sentence);
        imp.stop.set_label(&progress.stop);
        imp.elapsed.set_label(&progress.elapsed);
        imp.left.set_label(&progress.left);
        imp.progress.set_fraction(progress.fraction);
        imp.now.set_label(&progress.now);
        imp.speed
            .set_label(progress.speed.as_deref().unwrap_or(NOTHING));
        imp.unit.set_visible(progress.speed.is_some());
        let speed = progress.speed.as_deref();
        let speed = speed.map_or_else(|| NOTHING.to_owned(), result_words::with_unit);
        imp.live_speed
            .update_property(&[gtk::accessible::Property::Label(
                &result_words::figure_sentence(&progress.now, &speed, &[]),
            )]);
        imp.spark.set_visible(progress.has_sparkline);
        // It keeps its room, so that nothing jumps from one measurement to the next.
        imp.spark
            .set_opacity(if progress.spark.is_some() { 1.0 } else { 0.0 });
        if let Some(spark) = &progress.spark {
            imp.spark_caption.set_label(&unbroken(&spark.caption));
            imp.sparkline.draw(&spark.heights, spark.most);
        }
        imp.limited.set_visible(progress.limited.is_some());
        imp.limited
            .set_label(progress.limited.as_deref().unwrap_or_default());
        imp.note.set_visible(progress.note.is_some());
        if let Some(note) = &progress.note {
            imp.note_text.set_label(note);
        }
    }

    /// Goes back to the top with every row closed, for another test.
    pub(super) fn start_over(&self) {
        self.imp().table.close_rows();
        self.scroll_to_top();
    }

    /// Scrolls until the graph of the test is whole at the lower edge, for a picture. Gives whether it already was.
    pub(super) fn show_graph(&self) -> bool {
        /// What stays free below it.
        const ROOM: f64 = 18.0;
        let imp = self.imp();
        let graph = if imp.write_curve.is_visible() {
            imp.write_curve.graph()
        } else {
            imp.block_sizes.graph()
        };
        let Some(scroller) = self.child().and_downcast::<gtk::ScrolledWindow>() else {
            return false;
        };
        let Some(bounds) = graph.compute_bounds(&scroller) else {
            return false;
        };
        let place = scroller.vadjustment();
        let below = f64::from(bounds.y() + bounds.height()) + ROOM - place.page_size();
        let wanted = (place.value() + below).clamp(0.0, place.upper() - place.page_size());
        // Half a pixel is none.
        let is_there = (wanted - place.value()).abs() < 0.5;
        place.set_value(wanted.round());
        is_there && graph.is_mapped()
    }

    /// The graph of block sizes.
    #[cfg(test)]
    pub(super) fn graph(&self) -> super::graph::Graph {
        self.imp().block_sizes.graph()
    }

    /// The graph of a sustained write.
    #[cfg(test)]
    pub(super) fn write_graph(&self) -> super::graph::Graph {
        self.imp().write_curve.graph()
    }

    /// Opens the list of the speeds of a sustained write, and gives how many rows it has.
    #[cfg(test)]
    pub(super) fn open_speeds(&self) -> usize {
        self.imp().write_curve.open_list()
    }

    /// How far the page is scrolled down.
    #[cfg(test)]
    pub(super) fn scrolled(&self) -> f64 {
        let scroller = self.child().and_downcast::<gtk::ScrolledWindow>();
        scroller.map_or(0.0, |scroller| scroller.vadjustment().value())
    }

    /// Presses the toggle of `view`, and gives whether the switch is there.
    #[cfg(test)]
    pub(super) fn press_view(&self, view: crate::settings::QuickView) -> bool {
        self.imp().answer.press_view(view)
    }

    /// The table of results.
    #[cfg(test)]
    pub(super) fn table(&self) -> &ResultsTable {
        &self.imp().table
    }

    /// Gives the focus to the button there is: "Stop", or "Done". An answer is shown from its top, however far down its
    /// button is.
    pub(super) fn focus_button(&self) {
        let imp = self.imp();
        if !imp.answer.is_visible() {
            imp.stop.grab_focus();
            return;
        }
        imp.answer.focus_done();
        // GTK has gone to where the button was in the answer before.
        self.scroll_to_top();
    }

    fn scroll_to_top(&self) {
        if let Some(scroller) = self.child().and_downcast::<gtk::ScrolledWindow>() {
            scroller.vadjustment().set_value(0.0);
        }
    }
}
