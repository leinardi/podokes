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
//
// Adapted from gtk-rs-skills/skills/gtk-rs-new-app/assets/template/src/window.rs at 16b5462ea6e4,
// originally MIT-licensed, Copyright (c) 2026 Roberto Leinardi

//! `PodokesWindow`: the main window (ui.md, "The window as a whole"): the places in a sidebar and what is
//! selected there beside it. It shows the state of the application and keeps its size in `GSettings`.

use std::path::PathBuf;

use adw::{prelude::*, subclass::prelude::*};
use bench::test::{Workload, Workloads};
use gettextrs::gettext;
use gtk::{gio, glib, glib::clone};

use crate::{
    application::Application,
    closing::Answer,
    demo,
    place_entry::{PlaceKey, Target},
    settings::TestSettings,
    shell::{Content, Notice},
    start_view::Setup,
    words::{
        format::NOTHING, history as history_words, places as words, share, window as window_words,
    },
};

mod answer_card;
mod block_sizes;
#[cfg(test)]
mod check;
mod comparison_dialog;
mod comparison_table;
mod graph;
mod grid_tile;
mod history_item;
mod history_page;
mod history_row;
mod history_selection;
mod line_sample;
mod menu_dialogs;
mod notes;
mod past_row;
mod place_page;
pub(crate) mod preferences;
pub(crate) mod report_dialog;
mod result_actions;
mod result_card;
mod result_cell;
mod result_dialog;
mod result_grid;
mod result_row;
mod results_table;
mod run_page;
mod share_dialog;
mod shown;
mod sidebar;
mod sparkline;
mod spread_strip;
mod start_dialog;
mod steady_size;
mod toast;
mod write_curve;

#[cfg(test)]
pub(crate) use self::share_dialog::{Format, ShareDialog};
use self::start_dialog::StartDialog;
pub(crate) use self::{result_card::ImageStyle, share_dialog::Part, shown::Shown};

/// The ids of the responses of "Stop the Test?", in their order.
const KEEP: &str = "keep";
const STOP: &str = "stop";

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::{prelude::*, subclass::prelude::*};
    use bench::test::Workloads;
    use gtk::{gio, glib};

    use super::{
        comparison_dialog::ComparisonDialog, history_page::HistoryPage, place_page::PlacePage,
        result_dialog::ResultDialog, run_only, run_page::RunPage, share_dialog::ShareDialog,
        sidebar::Rows, start_dialog::StartDialog,
    };
    use crate::{
        closing::Close, config, place_entry::PlaceKey, start_view::Setup, words::result as results,
    };

    #[derive(Debug, Default, gtk::CompositeTemplate, glib::Properties)]
    #[template(resource = "/com/leinardi/Podokes/ui/window.ui")]
    #[properties(wrapper_type = super::Window)]
    pub struct Window {
        #[template_child]
        pub toasts: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub pages: TemplateChild<gtk::Stack>,
        #[template_child]
        pub loading: TemplateChild<adw::StatusPage>,
        #[template_child]
        pub split: TemplateChild<adw::NavigationSplitView>,
        #[template_child]
        pub sidebar: TemplateChild<adw::Sidebar>,
        #[template_child]
        pub restart_note: TemplateChild<gtk::Label>,
        #[template_child]
        pub content_page: TemplateChild<adw::NavigationPage>,
        #[template_child]
        pub content_bar: TemplateChild<adw::HeaderBar>,
        #[template_child]
        pub select_results: TemplateChild<gtk::Button>,
        /// The header bar while results of the history are selected.
        #[template_child]
        pub selection_bar: TemplateChild<adw::HeaderBar>,
        #[template_child]
        pub selection_title: TemplateChild<gtk::Label>,
        #[template_child]
        pub compare_selected: TemplateChild<gtk::Button>,
        #[template_child]
        pub delete_selected: TemplateChild<gtk::Button>,
        #[template_child]
        pub mixed_kinds: TemplateChild<adw::Banner>,
        #[template_child]
        pub leave_history: TemplateChild<gtk::Button>,
        #[template_child]
        pub content_menu: TemplateChild<gtk::MenuButton>,
        #[template_child]
        pub primary_menu: TemplateChild<gio::Menu>,
        #[template_child]
        pub banner: TemplateChild<adw::Banner>,
        #[template_child]
        pub content_pages: TemplateChild<gtk::Stack>,
        #[template_child]
        pub place: TemplateChild<PlacePage>,
        #[template_child]
        pub history: TemplateChild<HistoryPage>,
        #[template_child]
        pub run: TemplateChild<RunPage>,
        #[template_child]
        pub status: TemplateChild<adw::StatusPage>,
        #[template_child]
        pub status_button: TemplateChild<gtk::Button>,
        /// Whether the window is too narrow for the sidebar and the content beside each other.
        #[property(get, set = Self::set_narrow)]
        pub narrow: Cell<bool>,
        /// What the sidebar shows.
        pub(super) rows: RefCell<Rows>,
        /// "Stop the Test?" while it is open.
        pub(super) question: RefCell<Option<adw::AlertDialog>>,
        /// The result that was opened last, while it is open.
        pub(super) result: glib::WeakRef<ResultDialog>,
        /// The comparison that was opened last, while it is open.
        pub(super) comparison: glib::WeakRef<ComparisonDialog>,
        /// "Share Result" as it was opened last, while it is open.
        pub(super) share: glib::WeakRef<ShareDialog>,
        /// The dialog before a test, while it is open.
        pub(super) start: glib::WeakRef<StartDialog>,
        /// The dialog of the primary menu that was opened last, while it is open.
        pub(super) menu_dialog: glib::WeakRef<adw::Dialog>,
        /// The place whose page was shown last.
        pub(super) shown_place: RefCell<Option<PlaceKey>>,
    }

    impl Window {
        fn set_narrow(&self, narrow: bool) {
            self.narrow.set(narrow);
            let window = self.obj();
            // The page gets another parent when the sidebar folds. GTK would then move the focus on by itself, and the
            // page would go there.
            let focus = GtkWindowExt::focus(&*window);
            window.update_layout();
            // One of the two is out of sight then, and nothing in it gets the focus.
            let split = &self.split;
            let hidden = if !split.is_collapsed() {
                None
            } else if split.shows_content() {
                split.sidebar()
            } else {
                split.content()
            };
            let is_shown = |widget: &gtk::Widget| {
                widget.is_visible() && !hidden.is_some_and(|page| widget.is_ancestor(&page))
            };
            if let Some(widget) = focus.filter(is_shown) {
                GtkWindowExt::set_focus(&*window, Some(&widget));
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Window {
        const NAME: &'static str = "PodokesWindow";
        type Type = super::Window;
        type ParentType = adw::ApplicationWindow;

        fn class_init(klass: &mut Self::Class) {
            HistoryPage::ensure_type();
            PlacePage::ensure_type();
            RunPage::ensure_type();
            klass.bind_template();
            // A shortcut acts only while no dialog is open (ui.md, rule 6).
            klass.install_action("win.close", None, |window, _, _| {
                if !window.has_dialog() {
                    window.close();
                }
            });
            super::history_selection::install_actions(klass);
            super::result_actions::install_actions(klass);
            klass.install_action_async(
                "win.show-result",
                Some(glib::VariantTy::STRING),
                |window, _, id| async move {
                    let id = id.as_ref().and_then(glib::Variant::str);
                    if let Some(id) = id.and_then(|id| id.parse().ok()) {
                        window.show_result(id).await;
                    }
                },
            );
            klass.install_action_async("win.another-folder", None, |window, _, _| async move {
                if !window.has_dialog() {
                    window.pick_folder().await;
                }
            });
            super::menu_dialogs::install_actions(klass);
            klass.install_action("win.start-test", None, |window, _, _| {
                window.start_quick_test(Workloads::All);
            });
            klass.install_action("win.block-sizes", None, |window, _, _| {
                window.open_start(Setup::BlockSizes);
            });
            klass.install_action("win.sustained-write", None, |window, _, _| {
                window.open_start(Setup::SustainedWrite(None));
            });
            klass.install_action("win.begin-test", None, |window, _, _| {
                window.begin_from_dialog();
            });
            klass.install_action(
                "win.run-only",
                Some(glib::VariantTy::STRING),
                |window, _, target| {
                    if let Some(workload) = target.and_then(glib::Variant::str).and_then(run_only) {
                        window.start_quick_test(Workloads::One(workload));
                    }
                },
            );
            klass.install_action("win.stop-test", None, |window, _, _| {
                // A shortcut acts only while no dialog is open (ui.md, rule 6).
                if !window.has_dialog()
                    && let Some(app) = window.app()
                {
                    app.stop_test();
                }
            });
            klass.install_action("win.show-test", None, |window, _, _| {
                if let Some(app) = window.app() {
                    app.show_test();
                }
            });
            klass.install_action("win.leave-test", None, |window, _, _| {
                if let Some(app) = window.app() {
                    app.leave_test();
                }
            });
            klass.install_action("win.run-again", None, |window, _, _| {
                // A shortcut acts only while no dialog is open (ui.md, rule 6).
                if !window.has_dialog()
                    && let Some(app) = window.app()
                {
                    if !app.asks_before_again() {
                        app.run_again();
                    } else if let Some((target, setup)) = app.setup_again() {
                        window.open_start_at(target, setup);
                    } else {
                        // The page of the place says why.
                        app.leave_test();
                    }
                }
            });
            klass.install_action(
                "win.commands-copied",
                Some(glib::VariantTy::UINT32),
                |window, _, count| {
                    let count = count.and_then(glib::Variant::get::<u32>).unwrap_or(1);
                    let count = usize::try_from(count).unwrap_or(usize::MAX);
                    window.toast(&results::commands_copied(count), None);
                },
            );
            klass.install_action_async("win.open-files", None, |window, _, _| async move {
                window.open_files().await;
            });
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    #[glib::derived_properties]
    impl ObjectImpl for Window {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            if config::is_devel() {
                obj.add_css_class("devel");
            }
            obj.follow_sidebar();
            obj.follow_history();
            // The page of a full drive asks to free space and to come back.
            obj.connect_is_active_notify(|window| {
                if window.is_active()
                    && let Some(app) = window.app()
                {
                    app.forget_notification();
                    app.look_again();
                    app.look_at_history();
                }
            });
        }
    }

    impl WidgetImpl for Window {
        fn map(&self) {
            self.parent_map();
            // The launch smoke test waits for this line (RUST_LOG=podokes=debug).
            tracing::debug!("window mapped");
        }
    }

    impl WindowImpl for Window {
        fn close_request(&self) -> glib::Propagation {
            let obj = self.obj();
            match obj.app().map(|app| app.request_close()) {
                Some(Close::Ask) => {
                    obj.ask_to_stop();
                    return glib::Propagation::Stop;
                }
                Some(Close::Wait) => return glib::Propagation::Stop,
                Some(Close::Now) | None => {}
            }
            if let Some(app) = obj.app()
                && let Err(err) = obj.save_state(app.settings())
            {
                tracing::warn!("Failed to save the window state: {err}");
            }
            self.parent_close_request()
        }
    }

    impl ApplicationWindowImpl for Window {}
    impl AdwApplicationWindowImpl for Window {}
}

glib::wrapper! {
    pub struct Window(ObjectSubclass<imp::Window>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
                    gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

/// The workload of `target` in the menu "More Ways to Test".
fn run_only(target: &str) -> Option<Workload> {
    match target {
        "large-many" => Some(Workload::LargeMany),
        "large-one" => Some(Workload::LargeOne),
        "small-many" => Some(Workload::SmallMany),
        "small-one" => Some(Workload::SmallOne),
        _ => None,
    }
}

/// How wide a value of the table of results is, where its columns stand beside each other.
const VALUE_WIDTH: i32 = 222;

/// Gives `widget` the `class`, or takes it.
fn set_class(widget: &impl IsA<gtk::Widget>, class: &str, is_set: bool) {
    if is_set {
        widget.add_css_class(class);
    } else {
        widget.remove_css_class(class);
    }
}

/// What the status page shows.
struct Page {
    title: String,
    text: words::StatusText,
    /// The button, with its action.
    button: Option<(String, &'static str)>,
}

impl Window {
    pub fn new(app: &Application) -> Self {
        let window: Self = glib::Object::builder().property("application", app).build();
        if app.is_demo() {
            let (title, menu) = demo::menu();
            window
                .imp()
                .primary_menu
                .prepend_section(Some(&title), &menu);
        }
        window.load_state(app.settings());
        window.imp().run.follow(app.settings());
        window.refresh();
        window
    }

    fn app(&self) -> Option<Application> {
        self.application().and_downcast()
    }

    /// Whether a dialog is open over the window.
    pub(crate) fn has_dialog(&self) -> bool {
        self.visible_dialog().is_some()
    }

    /// Shows the state of the application.
    pub(crate) fn refresh(&self) {
        let Some(app) = self.app() else {
            return;
        };
        let imp = self.imp();
        if *app.shell().content() == Content::Loading {
            imp.pages.set_visible_child_name("loading");
            return;
        }
        self.update_start(&app);
        self.update_result(&app);
        self.update_menu_dialog(&app);
        self.update_sidebar(&app);
        imp.restart_note
            .set_visible(app.shell().seen().needs_restart);
        app.update_watch();
        let was_loading = imp.pages.visible_child_name().as_deref() == Some("loading");
        self.update_layout();
        imp.pages.set_visible_child_name("main");
        self.action_set_enabled("win.stop-test", app.can_stop_test());
        self.action_set_enabled("win.run-again", app.can_run_again());
        let has_place_page = self.show_place_page(&app);
        if *app.shell().content() == Content::Test {
            self.show_selection(&app, false);
            self.show_run();
            imp.content_pages.set_visible_child_name("run");
            return;
        }
        if self.show_history_page(&app) {
            return;
        }
        if has_place_page {
            if was_loading {
                imp.place.focus_start();
            }
            return;
        }
        let page = Self::page(&app);
        imp.content_page.set_title(&page.title);
        imp.content_pages.set_visible_child_name("status");
        imp.status.set_icon_name(Some(page.text.icon));
        imp.status
            .set_title(&glib::markup_escape_text(&page.text.title));
        imp.status
            .set_description(Some(&glib::markup_escape_text(&page.text.description)));
        imp.status_button.set_visible(page.button.is_some());
        if let Some((label, action)) = page.button {
            imp.status_button.set_label(&label);
            imp.status_button.set_action_name(Some(action));
        }
    }

    /// Shows the page of the place that is selected, if it can be tested. Gives whether it is.
    fn show_place_page(&self, app: &Application) -> bool {
        let imp = self.imp();
        let view = app.place_view();
        let can_start = view.as_ref().is_some_and(|view| view.can_start);
        self.action_set_enabled("win.start-test", can_start);
        self.action_set_enabled("win.run-only", can_start);
        let has_block_sizes = view.as_ref().is_some_and(|view| view.block_sizes.can_start);
        self.action_set_enabled("win.block-sizes", has_block_sizes);
        let has_sustained = view
            .as_ref()
            .is_some_and(|view| view.sustained_write.can_start);
        self.action_set_enabled("win.sustained-write", has_sustained);
        let Some(view) = view else {
            imp.shown_place.take();
            return false;
        };
        imp.content_page.set_title(&view.name);
        imp.place.show(view);
        imp.content_pages.set_visible_child_name("place");
        let key = match app.shell().content() {
            Content::Place(key) => Some(key.clone()),
            Content::Loading
            | Content::Unplugged(_)
            | Content::NoneTestable
            | Content::Test
            | Content::History => None,
        };
        if *imp.shown_place.borrow() != key {
            imp.place.scroll_to_top();
            imp.shown_place.replace(key);
        }
        true
    }

    /// Shows the page of the history, if that is chosen and has a result. Gives whether it does.
    fn show_history_page(&self, app: &Application) -> bool {
        let imp = self.imp();
        let view = app.history_view(&imp.history.filter());
        self.show_selection(app, view.as_ref().is_some_and(|view| view.has_results));
        let Some(view) = view else {
            return false;
        };
        imp.content_page.set_title(&history_words::title());
        imp.history.show(view);
        imp.content_pages.set_visible_child_name("history");
        true
    }

    /// How many results the page of the history lists.
    #[cfg(test)]
    pub(crate) fn listed(&self) -> usize {
        self.imp().history.listed().len()
    }

    /// Presses the row `index` of the history.
    #[cfg(test)]
    pub(crate) fn press_listed(&self, index: usize) {
        let history = &self.imp().history;
        history.press(Some(&history.listed()[index]));
    }

    /// How far the open result is scrolled down, and how much of it is outside of its dialog.
    #[cfg(test)]
    pub(crate) fn result_scrolled(&self) -> Option<(f64, f64)> {
        self.imp().result.upgrade().map(|dialog| dialog.scrolled())
    }

    /// The page of the history.
    #[cfg(test)]
    pub(crate) fn history_page(&self) -> history_page::HistoryPage {
        self.imp().history.clone()
    }

    /// Presses the first "Show All" of the history.
    #[cfg(test)]
    pub(crate) fn press_show_all(&self) {
        self.imp().history.press(None);
    }

    /// Opens the dialog before the test of `setup` in the place whose page is shown. It keeps what is mounted there
    /// now.
    pub(crate) fn open_start(&self, setup: Setup) {
        if let Some(target) = self.app().and_then(|app| app.selected_target()) {
            self.open_start_at(target, setup);
        }
    }

    /// Opens the dialog before the test of `setup` at `target`.
    fn open_start_at(&self, target: Target, setup: Setup) {
        if self.has_dialog() {
            return;
        }
        let Some(app) = self.app() else {
            return;
        };
        if let Some(view) = app.start_view(&target, setup) {
            self.action_set_enabled("win.begin-test", view.can_start);
            let dialog = StartDialog::new(target, setup, view);
            dialog.connect_limit_changed(clone!(
                #[weak(rename_to = window)]
                self,
                move |_| {
                    if let Some(app) = window.app() {
                        window.update_start(&app);
                    }
                }
            ));
            // Closed by the user, it starts nothing any more, whoever still holds it.
            dialog.connect_closed(clone!(
                #[weak(rename_to = window)]
                self,
                move |dialog| {
                    if window.imp().start.upgrade().as_ref() == Some(dialog) {
                        window.imp().start.set(None);
                        // The drive of the page is watched again.
                        if let Some(app) = window.app() {
                            app.update_watch();
                        }
                    }
                }
            ));
            self.imp().start.set(Some(&dialog));
            dialog.present(Some(self));
        }
    }

    /// The dialog before a test follows what is known of its place, and closes when that is another one now.
    fn update_start(&self, app: &Application) {
        let Some(dialog) = self.imp().start.upgrade() else {
            return;
        };
        let view = dialog
            .target()
            .zip(dialog.setup())
            .and_then(|(target, setup)| app.start_view(target, setup));
        match view {
            Some(view) => {
                self.action_set_enabled("win.begin-test", view.can_start);
                dialog.show(view);
            }
            None => self.drop_start(),
        }
    }

    /// What the dialog before a test was opened for, while it is open.
    pub(crate) fn start_target(&self) -> Option<Target> {
        self.imp().start.upgrade()?.target().cloned()
    }

    /// Starts the test of the dialog that is open, in the place it was opened for or nowhere.
    fn begin_from_dialog(&self) {
        let Some((app, dialog)) = self.app().zip(self.imp().start.upgrade()) else {
            return;
        };
        // A number that is typed counts, also while its row has the focus.
        dialog.take_typed();
        let Some((target, setup)) = dialog.target().cloned().zip(dialog.setup()) else {
            return;
        };
        let test = app.start_view(&target, setup).map(|view| view.test);
        self.drop_start();
        if !test.is_some_and(|test| app.start_at(&target, test)) {
            self.refresh();
        }
    }

    /// The dialog before a test, while it is open.
    #[cfg(test)]
    fn start_dialog(&self) -> Option<StartDialog> {
        self.imp().start.upgrade()
    }

    /// How much room the dialog before a test has below its button, in pixels.
    #[cfg(test)]
    pub(crate) fn room_in_start(&self) -> Option<f32> {
        self.imp().start.upgrade()?.room_below()
    }

    /// Closes the dialog before a test.
    pub(crate) fn drop_start(&self) {
        let dialog = self.imp().start.upgrade();
        self.imp().start.set(None);
        if let Some(dialog) = dialog {
            dialog.force_close();
        }
    }

    /// Shows how far the test is, while its page is shown.
    pub(crate) fn show_run(&self) {
        let Some(app) = self.app() else {
            return;
        };
        self.action_set_enabled("win.stop-test", app.can_stop_test());
        let name = {
            let shell = app.shell();
            match (shell.content(), shell.tested()) {
                (Content::Test, Some(tested)) => tested.name.clone(),
                (_, _) => return,
            }
        };
        if let Some(view) = app.run_view() {
            self.imp().content_page.set_title(&name);
            self.imp().run.show(view);
        }
    }

    /// The graph of block sizes on the page of a test.
    #[cfg(test)]
    pub(crate) fn block_graph(&self) -> graph::Graph {
        self.imp().run.graph()
    }

    /// The graph of a sustained write on the page of a test.
    #[cfg(test)]
    pub(crate) fn write_graph(&self) -> graph::Graph {
        self.imp().run.write_graph()
    }

    /// Opens the list of the speeds of a sustained write on the page of a test, and gives how many rows it has.
    #[cfg(test)]
    pub(crate) fn open_speeds(&self) -> usize {
        self.imp().run.open_speeds()
    }

    /// Presses the button of the row `index` of the results.
    #[cfg(test)]
    pub(crate) fn press_row(&self, index: usize) {
        self.imp().run.table().row(index).press();
    }

    /// How far the page of the test is scrolled down.
    #[cfg(test)]
    pub(crate) fn test_scrolled(&self) -> f64 {
        self.imp().run.scrolled()
    }

    /// Shows the test that is over in `view`, by the switch. Gives whether that is there.
    #[cfg(test)]
    pub(crate) fn press_view(&self, view: crate::settings::QuickView) -> bool {
        self.imp().run.press_view(view)
    }

    /// Presses "Copy Commands" in the row `index` of the results.
    #[cfg(test)]
    pub(crate) fn press_copy(&self, index: usize) {
        self.imp().run.table().row(index).press_copy();
    }

    /// Shows the page of a test that begins from its top, with nothing of the one before it.
    pub(crate) fn begin_test(&self) {
        self.imp().run.start_over();
    }

    /// Scrolls the page of the test until its graph is whole, for a picture. Gives whether it already was.
    pub(crate) fn show_graph(&self) -> bool {
        self.imp().run.show_graph()
    }

    /// Gives the focus to the button of the test, while its page is shown and nothing is over it.
    pub(crate) fn focus_test(&self) {
        let is_shown = self
            .app()
            .is_some_and(|app| *app.shell().content() == Content::Test);
        if is_shown && !self.has_dialog() {
            self.imp().run.focus_button();
        }
    }

    /// Gives the focus to "Start Quick Test", while there is one and nothing is over it.
    pub(crate) fn focus_start(&self) {
        let is_shown = self.app().is_some_and(|app| app.place_view().is_some());
        if is_shown && !self.has_dialog() {
            self.imp().place.focus_start();
        }
    }

    /// Starts the quick test of `workloads` in the place whose page is shown.
    fn start_quick_test(&self, workloads: Workloads) {
        // A shortcut acts only while no dialog is open (ui.md, rule 6).
        if !self.has_dialog()
            && let Some(app) = self.app()
        {
            app.start_test(TestSettings::read(app.settings()).quick_test(workloads));
        }
    }

    /// What there is to show where there is no page of its own for it.
    fn page(app: &Application) -> Page {
        let shell = app.shell();
        let name_only = |title: String, icon, description| Page {
            text: words::StatusText {
                icon,
                title: title.clone(),
                description,
            },
            title,
            button: None,
        };
        match shell.content() {
            Content::Place(key) => match shell.entry(key) {
                Some(entry) => match entry.blocked {
                    Some(why) => Page {
                        title: entry.name.clone(),
                        text: words::blocked_page(entry, why, shell.seen().is_flatpak),
                        button: (entry.place.is_none() && shell.seen().mounts.is_some())
                            .then(|| (gettext("Open Files"), "win.open-files")),
                    },
                    // It has a page of its own.
                    None => name_only(entry.name.clone(), entry.icon(), words::tooltip(entry)),
                },
                None => name_only(NOTHING.to_owned(), "drive-harddisk-symbolic", String::new()),
            },
            Content::Unplugged(gone) => Page {
                title: gone.name.clone(),
                text: words::unplugged(&gone.name, &gone.model),
                button: None,
            },
            // With a result it has a page of its own.
            Content::History => {
                let (title, description) = history_words::empty();
                Page {
                    title: history_words::title(),
                    text: words::StatusText {
                        icon: "document-open-recent-symbolic",
                        title,
                        description,
                    },
                    button: None,
                }
            }
            // The test has a page of its own.
            Content::Loading | Content::NoneTestable | Content::Test => Page {
                title: gettext("Podokes"),
                text: words::none_testable(),
                button: Some((gettext("Test Another Folder…"), "win.another-folder")),
            },
        }
    }

    /// Puts the sidebar beside the content, before it, or away.
    fn update_layout(&self) {
        let imp = self.imp();
        let is_narrow = imp.narrow.get();
        let (has_one_place, is_history) = self.app().map_or((false, false), |app| {
            let shell = app.shell();
            (shell.has_one_place(), *shell.content() == Content::History)
        });
        if has_one_place {
            imp.split.set_show_content(true);
        }
        imp.split.set_collapsed(is_narrow || has_one_place);
        // Without the sidebar there is nothing to go back to.
        imp.content_page.set_can_pop(!has_one_place);
        imp.leave_history.set_visible(has_one_place && is_history);
        // F10 opens the menu that is there.
        imp.content_menu.set_visible(has_one_place);
        imp.content_menu.set_primary(has_one_place);
        imp.place.set_narrow(is_narrow);
        imp.history.set_narrow(is_narrow);
        imp.run.set_narrow(is_narrow);
        for page in [&imp.loading, &imp.status] {
            if is_narrow {
                page.add_css_class("compact");
            } else {
                page.remove_css_class("compact");
            }
        }
    }

    /// Selects the place of `key` and shows its page.
    fn show_place(&self, key: &PlaceKey) {
        let Some(app) = self.app() else {
            return;
        };
        if app.shell_mut(|shell| shell.select(key)) {
            self.refresh();
            self.imp().split.set_show_content(true);
        }
    }

    /// Shows the content, not the sidebar, where there is room for one only.
    pub(crate) fn show_content(&self) {
        self.imp().split.set_show_content(true);
    }

    /// Shows the sidebar, where there is room for one only and there is a sidebar.
    pub(crate) fn show_sidebar(&self) {
        let has_one_place = self.app().is_some_and(|app| app.shell().has_one_place());
        self.imp().split.set_show_content(has_one_place);
    }

    fn show_history(&self) {
        if let Some(app) = self.app() {
            app.shell_mut(crate::shell::Shell::show_history);
            app.look_at_history();
            self.refresh();
            self.imp().split.set_show_content(true);
        }
    }

    fn leave_history(&self) {
        if let Some(app) = self.app() {
            app.shell_mut(crate::shell::Shell::leave_history);
            self.refresh();
        }
    }

    /// Lets the user pick a folder to test, with the file chooser of the desktop.
    async fn pick_folder(&self) {
        let dialog = gtk::FileDialog::builder()
            .title(gettext("Test Another Folder"))
            .accept_label(gettext("Select"))
            .modal(true)
            .build();
        match dialog.select_folder_future(Some(self)).await {
            Ok(folder) => {
                if let Some((app, folder)) = self.app().zip(folder.path()) {
                    app.pick_folder(folder);
                    self.imp().split.set_show_content(true);
                }
            }
            Err(error) if error.matches(gtk::DialogError::Dismissed) => {}
            Err(error) => {
                tracing::warn!("The file chooser cannot be opened: {error}");
                self.toast(&window_words::no_file_chooser(), None);
            }
        }
    }

    /// Lets the user choose where a file is saved, which is called `name` if they do not name it. None when they do not
    /// want to; the error is what they have to be told.
    async fn choose_file(&self, title: &str, name: &str) -> Result<Option<PathBuf>, String> {
        let chooser = gtk::FileDialog::builder()
            .title(title)
            .accept_label(gettext("Save"))
            .initial_name(name)
            .modal(true)
            .build();
        match chooser.save_future(Some(self)).await {
            Ok(file) => match file.path() {
                Some(path) => Ok(Some(path)),
                None => Err(share::not_saved(name)),
            },
            Err(error) if error.matches(gtk::DialogError::Dismissed) => Ok(None),
            Err(error) => {
                tracing::warn!("The file chooser cannot be opened: {error}");
                Err(window_words::no_file_chooser())
            }
        }
    }

    /// Opens the file manager where the desktop mounts drives.
    async fn open_files(&self) {
        let mounts = self.app().and_then(|app| app.shell().seen().mounts.clone());
        let Some(mounts) = mounts else {
            return;
        };
        let launcher = gtk::FileLauncher::new(Some(&gio::File::for_path(mounts)));
        if let Err(error) = launcher.launch_future(Some(self)).await
            && !error.matches(gtk::DialogError::Dismissed)
        {
            tracing::warn!("The file manager cannot be opened: {error}");
            self.toast(&window_words::no_files(), None);
        }
    }

    /// Takes the toasts away.
    pub(crate) fn drop_toasts(&self) {
        self.imp().toasts.dismiss_all();
    }

    /// Tells `notice` in a toast.
    pub(crate) fn tell(&self, notice: Notice) {
        match notice {
            Notice::Connected { name, model, show } => {
                self.toast(&words::connected(&name, &model), show);
            }
            Notice::Removed(removed) => {
                self.toast(&words::removed(removed.bytes, &removed.place), None);
            }
            Notice::FolderUnreadable => self.toast(&window_words::folder_unreadable(), None),
        }
    }

    /// Shows a toast with `title`, and with "Show" when there is a place to `show`.
    fn toast(&self, title: &str, show: Option<PlaceKey>) {
        let button = show.as_ref().map(|_| gettext("Show"));
        let toast = toast::toast(title, button.as_deref(), Some(self));
        if let Some(key) = show {
            toast.connect_button_clicked(clone!(
                #[weak(rename_to = window)]
                self,
                move |_| {
                    let key = key.clone();
                    window.leave_dialogs(move |window| window.show_place(&key));
                }
            ));
        }
        self.imp().toasts.add_toast(toast);
    }

    /// "Stop the Test?": closing the window while a test runs or is stopping.
    fn ask_to_stop(&self) {
        let alert = adw::AlertDialog::new(
            Some(&window_words::stop_heading()),
            Some(&window_words::stop_body()),
        );
        alert.add_responses(&[
            (KEEP, &window_words::keep_testing()),
            (STOP, &window_words::stop_and_close()),
        ]);
        alert.set_response_appearance(STOP, adw::ResponseAppearance::Destructive);
        alert.set_default_response(Some(KEEP));
        alert.set_close_response(KEEP);
        alert.connect_response(
            None,
            clone!(
                #[weak(rename_to = window)]
                self,
                move |_, response| {
                    // Without a question the test has ended, and closed it.
                    if window.imp().question.take().is_none() {
                        return;
                    }
                    let answer = if response == STOP {
                        Answer::StopAndClose
                    } else {
                        Answer::KeepTesting
                    };
                    if let Some(app) = window.app() {
                        app.answer_close(answer);
                    }
                }
            ),
        );
        self.imp().question.replace(Some(alert.clone()));
        alert.present(Some(self));
    }

    /// Closes "Stop the Test?" when the test has ended before the answer.
    pub(crate) fn drop_question(&self) {
        let question = self.imp().question.take();
        if let Some(question) = question {
            question.force_close();
        }
    }

    fn load_state(&self, settings: &gio::Settings) {
        self.set_default_size(settings.int("window-width"), settings.int("window-height"));
        if settings.boolean("is-maximized") {
            self.maximize();
        }
    }

    fn save_state(&self, settings: &gio::Settings) -> Result<(), glib::BoolError> {
        let (width, height) = self.default_size();
        for (key, value) in [
            ("window-width", width.to_variant()),
            ("window-height", height.to_variant()),
            ("is-maximized", self.is_maximized().to_variant()),
        ] {
            // One that is locked would take what was chosen during a test with it (settings::choose).
            if settings.is_writable(key) {
                settings.set_value(key, &value)?;
            }
        }
        Ok(())
    }
}
