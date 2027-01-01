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

//! `PodokesAnswerCard`: the card with what a test has shown (ui.md, "The answer when the test ends"). It shows an
//! [`Answer`]; its buttons are actions of the window.

use adw::{prelude::*, subclass::prelude::*};
use gtk::{
    gio,
    glib::{self, clone},
};

use super::{notes, set_class};
use crate::{
    answer::{Answer, EndGlyph, Figure},
    beside::Offer,
    history_view::Obstacle,
    settings::{QUICK_RESULT_VIEW, QuickView},
    words::{format::unbroken, result as words},
};

mod imp {
    use std::cell::{Cell, OnceCell, RefCell};

    use adw::{prelude::*, subclass::prelude::*};
    use gtk::{
        gio,
        glib::{self, clone},
    };

    use super::super::result_grid::ResultGrid;
    use crate::{answer::Answer, settings::QuickView};

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(resource = "/com/leinardi/Podokes/ui/answer_card.ui")]
    #[properties(wrapper_type = super::AnswerCard)]
    pub struct AnswerCard {
        #[template_child]
        pub head: TemplateChild<gtk::Box>,
        #[template_child]
        pub badge: TemplateChild<gtk::Image>,
        #[template_child]
        pub caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub title: TemplateChild<gtk::Label>,
        #[template_child]
        pub view: TemplateChild<adw::ToggleGroup>,
        #[template_child]
        pub sentence: TemplateChild<gtk::Label>,
        #[template_child]
        pub body: TemplateChild<gtk::Label>,
        #[template_child]
        pub measured: TemplateChild<gtk::Box>,
        #[template_child]
        pub figures: TemplateChild<gtk::Box>,
        #[template_child]
        pub about_figures: TemplateChild<gtk::Label>,
        #[template_child]
        pub grid: TemplateChild<ResultGrid>,
        #[template_child]
        pub notes: TemplateChild<gtk::Box>,
        #[template_child]
        pub about_grid: TemplateChild<gtk::Label>,
        #[template_child]
        pub actions: TemplateChild<adw::WrapBox>,
        #[template_child]
        pub done: TemplateChild<gtk::Button>,
        #[template_child]
        pub run_again: TemplateChild<gtk::Button>,
        #[template_child]
        pub report: TemplateChild<gtk::Button>,
        #[template_child]
        pub share: TemplateChild<gtk::Button>,
        #[template_child]
        pub mark: TemplateChild<gtk::Button>,
        #[template_child]
        pub compare: TemplateChild<gtk::Button>,
        /// Whether it is in the dialog of a test of the past.
        pub(super) is_in_dialog: Cell<bool>,
        /// Whether the grid is shown, which takes the place of the table of results too.
        #[property(get)]
        pub(super) shows_grid: Cell<bool>,
        /// The view that was chosen, for the results that have both.
        pub(super) chosen: Cell<QuickView>,
        /// Whether the switch follows that, and nobody chooses.
        pub(super) is_following: Cell<bool>,
        pub(super) settings: OnceCell<gio::Settings>,
        /// What follows them.
        pub(super) followed: RefCell<Option<glib::SignalHandlerId>>,
        /// What is shown.
        pub(super) shown: RefCell<Option<Answer>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AnswerCard {
        const NAME: &'static str = "PodokesAnswerCard";
        type Type = super::AnswerCard;
        type ParentType = adw::Bin;

        fn class_init(klass: &mut Self::Class) {
            ResultGrid::ensure_type();
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for AnswerCard {
        fn constructed(&self) {
            self.parent_constructed();
            self.view.connect_active_name_notify(clone!(
                #[weak(rename_to = card)]
                self.obj(),
                move |view| {
                    // It has none while it is taken down.
                    let chosen = view.active_name();
                    if let Some(chosen) = chosen.as_deref().and_then(QuickView::named)
                        && !card.imp().is_following.get()
                    {
                        card.choose(chosen);
                    }
                }
            ));
        }

        fn dispose(&self) {
            if let Some((settings, followed)) = self.settings.get().zip(self.followed.take()) {
                settings.disconnect(followed);
            }
        }
    }

    impl WidgetImpl for AnswerCard {}
    impl BinImpl for AnswerCard {}
}

glib::wrapper! {
    /// The card.
    pub struct AnswerCard(ObjectSubclass<imp::AnswerCard>)
        @extends adw::Bin, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AnswerCard {
    pub(super) fn show(&self, answer: &Answer) {
        let imp = self.imp();
        if imp.shown.borrow().as_ref() == Some(answer) {
            return;
        }
        imp.badge.set_icon_name(Some(answer.glyph.icon()));
        set_class(&*imp.badge, "error", answer.glyph.is_error());
        imp.caption.set_label(&answer.caption);
        imp.title.set_label(&answer.title);
        imp.sentence.set_visible(answer.sentence.is_some());
        imp.sentence
            .set_label(&unbroken(answer.sentence.as_deref().unwrap_or_default()));
        imp.body.set_visible(answer.body.is_some());
        imp.body
            .set_label(&unbroken(answer.body.as_deref().unwrap_or_default()));
        while let Some(old) = imp.figures.first_child() {
            imp.figures.remove(&old);
        }
        for figure in &answer.figures {
            imp.figures.append(&tile(figure));
        }
        imp.about_figures
            .set_visible(answer.about_figures.is_some());
        imp.about_figures
            .set_label(answer.about_figures.as_deref().unwrap_or_default());
        self.show_actions(answer);
        imp.shown.replace(Some(answer.clone()));
        self.show_view();
    }

    /// Follows the view that is chosen in `settings`, which outlive the card.
    pub(super) fn follow(&self, settings: &gio::Settings) {
        let imp = self.imp();
        imp.chosen.set(QuickView::read(settings));
        let followed = settings.connect_changed(
            Some(QUICK_RESULT_VIEW),
            clone!(
                #[weak(rename_to = card)]
                self,
                move |settings, _| {
                    let chosen = QuickView::read(settings);
                    if card.imp().chosen.replace(chosen) != chosen {
                        card.show_view();
                    }
                }
            ),
        );
        imp.followed.replace(Some(followed));
        imp.settings.get_or_init(|| settings.clone());
        self.show_view();
    }

    /// Shows the results in `view`, here and wherever else the settings are followed.
    fn choose(&self, view: QuickView) {
        let imp = self.imp();
        imp.chosen.set(view);
        self.show_view();
        if let Some(Err(error)) = imp.settings.get().map(|settings| view.write(settings)) {
            tracing::warn!("The view of a result is not kept: {error}");
        }
    }

    /// Shows the answer in the view that was chosen, if it has both. The switch stays, and with it its focus.
    fn show_view(&self) {
        let imp = self.imp();
        let chosen = imp.chosen.get();
        imp.is_following.set(true);
        imp.view.set_active_name(Some(chosen.name()));
        imp.is_following.set(false);
        let shown = imp.shown.borrow();
        let Some(answer) = shown.as_ref() else {
            return;
        };
        imp.view.set_visible(answer.grid.is_some());
        let grid = answer.grid.as_ref().filter(|_| chosen == QuickView::Grid);
        let shows_grid = grid.is_some();
        imp.grid.show(grid);
        imp.about_grid.set_visible(shows_grid);
        imp.measured
            .set_visible(!shows_grid && !answer.figures.is_empty());
        match grid {
            Some(grid) => notes::fill(&imp.notes, grid.notes().iter()),
            None => notes::fill(&imp.notes, answer.notes.iter()),
        }
        drop(shown);
        if imp.shows_grid.replace(shows_grid) != shows_grid {
            self.notify_shows_grid();
        }
    }

    fn show_actions(&self, answer: &Answer) {
        let imp = self.imp();
        let is_in_dialog = imp.is_in_dialog.get();
        let can_mark = matches!(answer.offer, Some(Offer::Mark));
        let can_compare = matches!(answer.offer, Some(Offer::Compare(_)));
        // The button is gone once it was pressed, and its focus with it.
        let loses_focus = imp.mark.has_focus() && !can_mark;
        imp.done.set_visible(!is_in_dialog);
        imp.run_again
            .set_visible(!is_in_dialog && answer.has_run_again);
        // Nothing is left of such a test but what the report has.
        imp.report
            .set_visible(!is_in_dialog && answer.glyph == EndGlyph::NotStarted);
        imp.share.set_visible(answer.has_values);
        imp.mark.set_visible(can_mark);
        imp.compare.set_visible(can_compare);
        let why = answer.obstacle.map(Obstacle::why);
        imp.mark.set_tooltip_text(why.as_deref());
        imp.actions
            .set_visible(!is_in_dialog || answer.has_values || can_mark || can_compare);
        if loses_focus && !is_in_dialog {
            imp.done.grab_focus();
        }
    }

    /// It is in the dialog of a test of the past, whose menu has the rest: its buttons act on that test.
    pub(super) fn be_in_dialog(&self) {
        let imp = self.imp();
        imp.is_in_dialog.set(true);
        imp.share.set_action_name(Some("result.share"));
        imp.mark.set_action_name(Some("result.mark-baseline"));
        imp.compare.set_action_name(Some("result.compare-baseline"));
    }

    pub(super) fn set_narrow(&self, narrow: bool) {
        let imp = self.imp();
        // Below each other, each is as high as it needs to be.
        imp.figures.set_homogeneous(!narrow);
        for group in [&imp.figures, &imp.head] {
            group.set_orientation(if narrow {
                gtk::Orientation::Vertical
            } else {
                gtk::Orientation::Horizontal
            });
        }
        imp.grid.set_narrow(narrow);
    }

    /// Presses the toggle of `view`, and gives whether the switch is there.
    #[cfg(test)]
    pub(super) fn press_view(&self, view: QuickView) -> bool {
        let toggles = &self.imp().view;
        if toggles.is_mapped() {
            toggles.set_active_name(Some(view.name()));
        }
        toggles.is_mapped()
    }

    /// Gives the focus to "Done".
    pub(super) fn focus_done(&self) {
        self.imp().done.grab_focus();
    }
}

/// A large figure.
fn tile(figure: &Figure) -> gtk::Box {
    let label = |text: &str, classes: &[&str]| {
        gtk::Label::builder()
            .label(text)
            .xalign(0.0)
            .wrap(true)
            .css_classes(classes)
            .build()
    };
    let value = label(&figure.number, &["title-1", "numeric"]);
    set_class(&value, "struck", figure.is_struck);
    set_class(&value, "dimmed", figure.is_struck);
    let unit = figure.unit.as_ref().map(|unit| label(unit, &["dimmed"]));
    let number = gtk::Box::builder().spacing(6).build();
    for widget in std::iter::once(&value).chain(&unit) {
        widget.set_valign(gtk::Align::BaselineFill);
        number.append(widget);
    }
    let line = label(&unbroken(&figure.line), &["caption", "numeric"]);
    set_class(&line, "error", figure.is_struck);
    set_class(&line, "dimmed", !figure.is_struck);
    // One sentence is read in their place.
    let tile = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(3)
        .hexpand(true)
        .accessible_role(gtk::AccessibleRole::Presentation)
        .build();
    tile.append(&label(&figure.label, &["caption", "dimmed"]));
    tile.append(&number);
    line.set_visible(!figure.line.is_empty());
    tile.append(&line);
    let mut below = vec![figure.line.clone()];
    if let Some(normal) = &figure.normal_files {
        below.push(words::normal_files_on_btrfs(&normal.speed));
        below.extend(normal.said_doubt().map(words::mark));
        let line = label(
            &unbroken(&words::normal_files_on_btrfs(&normal.speed)),
            &["caption", "dimmed", "numeric"],
        );
        set_class(&line, "struck", normal.is_struck());
        tile.append(&line);
        if let Some(doubt) = normal.doubt() {
            let line = label(&words::mark(doubt), &["caption"]);
            set_class(&line, "error", normal.is_struck());
            set_class(&line, "dimmed", !normal.is_struck());
            tile.append(&line);
        }
    }
    let number = match &figure.unit {
        Some(unit) => format!("{} {unit}", figure.number),
        None => figure.number.clone(),
    };
    let frame = gtk::Box::builder()
        .accessible_role(gtk::AccessibleRole::Group)
        .css_classes(["figure"])
        .build();
    frame.update_property(&[gtk::accessible::Property::Label(&words::figure_sentence(
        &figure.label,
        &number,
        &below,
    ))]);
    frame.append(&tile);
    frame
}
