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

//! `PodokesStartDialog`: what a test does, before it is started (ui.md, "Start dialogs"). It shows a [`StartView`]
//! and keeps the target it was opened for; its button is an action of the window. The rows of a sustained write keep
//! what was typed: only the window knows what comes of it, and shows that as the next view.

use adw::{prelude::*, subclass::prelude::*};
use gtk::glib;

use super::notes;
use crate::{
    place_entry::Target,
    start_view::{LimitRows, Setup, StartView},
    write_limit::{LEAST, MINUTES, WriteLimit},
};

/// The bytes of a gigabyte, as the amount is typed.
const GB: f64 = 1e9;

mod imp {
    use std::{
        cell::{Cell, OnceCell, RefCell},
        sync::LazyLock,
    };

    use adw::{prelude::*, subclass::prelude::*};
    use gtk::glib::{self, clone, subclass::Signal};

    use crate::{
        place_entry::Target,
        start_view::{Setup, StartView},
    };

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/com/leinardi/Podokes/ui/start_dialog.ui")]
    pub struct StartDialog {
        #[template_child]
        pub text: TemplateChild<gtk::Label>,
        #[template_child]
        pub limit: TemplateChild<adw::PreferencesGroup>,
        #[template_child]
        pub time: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub amount: TemplateChild<adw::SpinRow>,
        #[template_child]
        pub notes: TemplateChild<gtk::Box>,
        #[template_child]
        pub caption: TemplateChild<gtk::Label>,
        #[template_child]
        pub start: TemplateChild<gtk::Button>,
        /// Where the test is to run, which nothing changes.
        pub(super) target: OnceCell<Target>,
        /// What it was opened for.
        pub(super) setup: OnceCell<Setup>,
        /// Whether the rows have their range and what they start at.
        pub(super) has_limits: Cell<bool>,
        /// Whether the rows are changed by the dialog itself.
        pub(super) is_setting: Cell<bool>,
        /// Whether a number that was typed is being taken, so that nothing is being typed any more.
        pub(super) is_taking: Cell<bool>,
        /// What is shown.
        pub(super) view: RefCell<Option<StartView>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for StartDialog {
        const NAME: &'static str = "PodokesStartDialog";
        type Type = super::StartDialog;
        type ParentType = adw::Dialog;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for StartDialog {
        fn signals() -> &'static [Signal] {
            static SIGNALS: LazyLock<Vec<Signal>> =
                LazyLock::new(|| vec![Signal::builder("limit-changed").build()]);
            &SIGNALS
        }

        fn constructed(&self) {
            self.parent_constructed();
            for row in [&*self.time, &*self.amount] {
                row.connect_value_notify(clone!(
                    #[weak(rename_to = imp)]
                    self,
                    move |_| {
                        if imp.has_limits.get() && !imp.is_setting.get() {
                            imp.is_taking.set(true);
                            imp.obj().emit_by_name::<()>("limit-changed", &[]);
                            imp.is_taking.set(false);
                        }
                    }
                ));
            }
        }
    }
    impl WidgetImpl for StartDialog {}
    impl AdwDialogImpl for StartDialog {}
}

glib::wrapper! {
    /// The dialog.
    pub struct StartDialog(ObjectSubclass<imp::StartDialog>)
        @extends adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::ShortcutManager;
}

impl StartDialog {
    /// The dialog before the test of `setup` at `target`.
    pub(super) fn new(target: Target, setup: Setup, view: StartView) -> Self {
        let dialog: Self = glib::Object::new();
        dialog.imp().target.get_or_init(|| target);
        dialog.imp().setup.get_or_init(|| setup);
        dialog.show(view);
        dialog
    }

    /// Where the test is to run.
    pub(super) fn target(&self) -> Option<&Target> {
        self.imp().target.get()
    }

    /// What it is open for, with the limits that its rows have now.
    pub(super) fn setup(&self) -> Option<Setup> {
        let imp = self.imp();
        Some(match imp.setup.get()? {
            Setup::BlockSizes => Setup::BlockSizes,
            Setup::SustainedWrite(asked) => {
                let has_limits = imp.has_limits.get();
                Setup::SustainedWrite(if has_limits {
                    Some(self.typed())
                } else {
                    *asked
                })
            }
        })
    }

    /// Takes what is typed in a row that still has the focus.
    pub(super) fn take_typed(&self) {
        let imp = self.imp();
        if imp.has_limits.get() {
            imp.time.update();
            imp.amount.update();
        }
    }

    /// Calls `changed` when the user has changed a limit.
    pub(super) fn connect_limit_changed(&self, changed: impl Fn(&Self) + 'static) {
        self.connect_closure(
            "limit-changed",
            false,
            glib::closure_local!(move |dialog: Self| changed(&dialog)),
        );
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the range of the rows is that of the limits, far from what does not fit"
    )]
    fn typed(&self) -> WriteLimit {
        let imp = self.imp();
        WriteLimit {
            minutes: imp.time.value().round() as u64,
            // A tenth has no exact form: 2.3 may be a little less.
            bytes: (imp.amount.value() * GB).round() as u64,
        }
        .rounded()
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "a tenth of a gigabyte is far more than what is lost"
    )]
    fn show_limits(&self, rows: LimitRows) {
        let imp = self.imp();
        let gigabytes = |bytes: u64| bytes as f64 / GB;
        imp.is_setting.set(true);
        let typed = (!imp.is_taking.get() && is_typing(&imp.amount))
            .then(|| (imp.amount.text(), imp.amount.position()));
        let (digits, step) = if rows.is_in_tenths {
            (1, 0.5)
        } else {
            (0, 5.0)
        };
        imp.amount.set_digits(digits);
        let amount = imp.amount.adjustment();
        amount.set_step_increment(step);
        amount.set_page_increment(step * 2.0);
        // The range stays the one there was at first: what was typed is not changed behind the user.
        if !imp.has_limits.replace(true) {
            amount.set_lower(gigabytes(LEAST));
            amount.set_upper(gigabytes(rows.most.max(rows.asked.bytes)));
            let time = imp.time.adjustment();
            time.set_lower(MINUTES.0 as f64);
            time.set_upper(MINUTES.1 as f64);
        }
        for (row, value) in [
            (&imp.time, rows.asked.minutes as f64),
            (&imp.amount, gigabytes(rows.asked.bytes)),
        ] {
            // Setting what it has would drop what is being typed.
            if (row.value() - value).abs() > f64::EPSILON * GB {
                row.set_value(value);
            }
        }
        // Other digits write the number of the row again.
        if let Some((text, position)) = typed.filter(|(text, _)| *text != imp.amount.text()) {
            imp.amount.set_text(&text);
            imp.amount.set_position(position);
        }
        imp.is_setting.set(false);
    }

    /// Types `amount` as the keyboard does: it is not taken yet, and its row has the focus.
    #[cfg(test)]
    pub(super) fn type_amount(&self, amount: &str) {
        let row = &self.imp().amount;
        row.grab_focus();
        row.set_text(amount);
    }

    /// What the row of the amount shows.
    #[cfg(test)]
    pub(super) fn shown_amount(&self) -> String {
        self.imp().amount.text().into()
    }

    /// How much room is below its button, in pixels: none when it is not on the screen as a whole.
    #[cfg(test)]
    pub(super) fn room_below(&self) -> Option<f32> {
        let root = self.root()?;
        let bounds = self.imp().start.compute_bounds(&root)?;
        let sheet = self.child()?.compute_bounds(&root)?;
        Some(sheet.y() + sheet.height() - bounds.y() - bounds.height())
    }

    /// Shows `view`. What is shown already keeps its widgets.
    pub(super) fn show(&self, view: StartView) {
        let imp = self.imp();
        // The amount may have been typed with more digits than the view has.
        if let Some(rows) = view.limits {
            self.show_limits(rows);
        }
        if imp.view.borrow().as_ref() == Some(&view) {
            return;
        }
        self.set_title(&view.title);
        imp.text.set_label(&view.text);
        imp.limit.set_visible(view.limits.is_some());
        notes::fill(&imp.notes, view.notes.iter());
        imp.caption.set_label(&view.caption);
        imp.start.set_label(&view.button);
        imp.view.replace(Some(view));
    }
}

/// Whether `row` shows something else than its number as it writes it: what is typed is taken only once the row loses
/// the focus. A number that was taken may have more digits than are shown.
fn is_typing(row: &adw::SpinRow) -> bool {
    let digits = usize::try_from(row.digits()).unwrap_or_default();
    row.text().replace(',', ".") != format!("{:.digits$}", row.value())
}
