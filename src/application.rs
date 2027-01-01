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
// Adapted from gtk-rs-skills/skills/gtk-rs-new-app/assets/template/src/application.rs at 16b5462ea6e4,
// originally MIT-licensed, Copyright (c) 2026 Roberto Leinardi

//! `PodokesApplication`: the single-instance application object, its actions, and the state that the window
//! shows.

use std::{cell::Ref, fmt, mem::discriminant, path::PathBuf, sync::Arc};

use adw::{prelude::*, subclass::prelude::*};
use bench::{
    file::RunId,
    record::{ChangeError, Retention},
    test::Kind,
    time::{Clock as _, SystemClock},
};
use gtk::{gio, glib, glib::clone};

use crate::{
    closing::Close,
    conditions::{ConditionsWorker, Observed, Watched},
    config,
    demo::Session,
    history::{self, History, OfWhat, PastRun},
    history_view::{Filter, HistoryView, SelectionView},
    history_worker::{Answer, Change, Changed, HistoryWorker, is_busy},
    live_run::LiveRun,
    log::{NotChanged, diagnostic},
    mount_watch::MountWatch,
    paths::Paths,
    place_entry::{PlaceEntry, Target},
    place_view::{Ground, PlaceView},
    places_worker::PlacesWorker,
    result_view::ResultView,
    run_worker::Bench,
    settings::{TEST_KEYS, TestSettings},
    shell::{Busy, Content, Seen, Shell},
    start_view::{Setup, StartView},
    window::Window,
};

pub(crate) mod reporting;
pub(crate) mod results;
mod saving;
mod testing;

/// What is kept while the worker of a test has not returned: the application stays, and the computer does
/// not go to sleep.
pub(crate) struct Testing {
    _hold: gio::ApplicationHoldGuard,
    inhibited: u32,
    /// Asks the test to stop.
    stop: Box<dyn Fn()>,
}

impl fmt::Debug for Testing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Testing")
            .field("inhibited", &self.inhibited)
            .finish_non_exhaustive()
    }
}

mod imp {
    use std::{
        cell::{Cell, OnceCell, RefCell},
        rc::Rc,
        sync::Arc,
    };

    use adw::subclass::prelude::*;
    use gtk::{gio, glib, prelude::*};

    use super::Testing;
    use crate::{
        closing::Closing,
        conditions::{ConditionsWorker, Observed, Watched},
        config,
        demo::{Session, Stage},
        history::History,
        history_worker::HistoryWorker,
        live_run::LiveRun,
        mount_watch::MountWatch,
        paths::Paths,
        place_view::NotStarted,
        places_worker::PlacesWorker,
        run_view::Notification,
        run_worker::Bench,
        settings::KeepResults,
        shell::Shell,
        window::Window,
    };

    #[derive(Debug, Default)]
    pub struct Application {
        /// The directories of the application.
        pub(super) paths: OnceCell<Paths>,
        /// The places and what the window shows of them.
        pub(super) shell: RefCell<Shell>,
        /// The tests of the past.
        pub(super) history: RefCell<Arc<History>>,
        /// Counts how often it was read.
        pub(super) history_reads: Cell<u64>,
        /// The thread that changes it, once there was a change.
        pub(super) history_worker: OnceCell<HistoryWorker>,
        /// Why a "Clear History" that was cut off could not be finished by the last change.
        pub(super) uncleared: RefCell<Option<String>>,
        pub(super) settings: OnceCell<gio::Settings>,
        /// Whether a write of them may be on its way, and whether there was another one since that was looked at.
        pub(super) is_draining: Cell<bool>,
        pub(super) has_applied: Cell<bool>,
        /// The thread that watches what may disturb a test, what it watches, and what it saw of that.
        pub(super) conditions: RefCell<Option<ConditionsWorker>>,
        pub(super) watched: RefCell<Option<Watched>>,
        pub(super) observed: RefCell<Option<Observed>>,
        /// Says whether the computer saves power.
        pub(super) profiles: OnceCell<gio::PowerProfileMonitor>,
        /// The start that was last refused.
        pub(super) not_started: RefCell<Option<NotStarted>>,
        /// The thread that reads the places.
        pub(super) places: RefCell<Option<PlacesWorker>>,
        /// Counts the workers there were, so that what an earlier one still sees is left out.
        pub(super) workers: Cell<u64>,
        /// What asks it for another look.
        pub(super) mounts: OnceCell<MountWatch>,
        /// What the demo was asked for, until the application starts.
        pub(super) session: RefCell<Option<Session>>,
        /// The demo, if this is one.
        pub(super) stage: OnceCell<Rc<Stage>>,
        /// What the tests run with.
        pub(super) bench: OnceCell<Bench>,
        /// The test that runs, or that has ended and is still shown.
        pub(super) run: RefCell<Option<LiveRun>>,
        /// What is held for the test whose worker has not returned yet.
        pub(super) testing: RefCell<Option<Testing>>,
        /// What the desktop was told of the last test.
        pub(super) notified: RefCell<Option<Notification>>,
        /// Where closing the window stands.
        pub(super) closing: Cell<Closing>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Application {
        const NAME: &'static str = "PodokesApplication";
        type Type = super::Application;
        type ParentType = adw::Application;
    }

    impl ObjectImpl for Application {}

    impl ApplicationImpl for Application {
        // Runs once per process: register actions and accelerators here.
        fn startup(&self) {
            // Chain up first: it initializes GTK and libadwaita (styles, icons, shortcuts).
            self.parent_startup();
            gtk::Window::set_default_icon_name(config::APP_ID);
            let obj = self.obj();
            obj.setup_actions();
            obj.save_choices();
            obj.follow_settings();
            if let Some(session) = self.session.take() {
                self.stage.get_or_init(|| Stage::start(&obj, session));
            } else {
                obj.follow_places();
                obj.watch_computer();
                glib::spawn_future_local(glib::clone!(
                    #[weak]
                    obj,
                    async move {
                        obj.load_history().await;
                        // Where nothing was tested yet there is nothing to delete, and no file is made for it.
                        let has_results = obj.results() > 0;
                        let keep = KeepResults::read(obj.settings());
                        let older_than = keep.older_than(obj.now_ms()).filter(|_| has_results);
                        obj.settle_history(older_than).await;
                    }
                ));
            }
        }

        fn shutdown(&self) {
            if let Some(stage) = self.stage.get() {
                self.obj().forget_places();
                stage.end();
            }
            self.parent_shutdown();
        }

        // Runs on every launch, including a second launch of the single instance: present the
        // existing window instead of opening a new one.
        fn activate(&self) {
            self.parent_activate();
            let app = self.obj();
            let window = app.window().unwrap_or_else(|| Window::new(&app));
            window.present();
            if let Some(stage) = self.stage.get() {
                stage.window_is_up(&app, &window);
            }
        }
    }

    impl GtkApplicationImpl for Application {}
    impl AdwApplicationImpl for Application {}
}

glib::wrapper! {
    pub struct Application(ObjectSubclass<imp::Application>)
        @extends adw::Application, gtk::Application, gio::Application,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl Application {
    /// The application, with its files in `paths`.
    pub(crate) fn new(paths: Paths) -> Self {
        let app: Self = glib::Object::builder()
            .property("application-id", config::APP_ID)
            // Without this, a .Devel app id would make libadwaita look for its resources under
            // the wrong path.
            .property("resource-base-path", config::RESOURCE_BASE_PATH)
            .build();
        app.imp().paths.get_or_init(|| paths);
        app
    }

    /// The application on the computer and with the fio of `bench`.
    #[cfg(test)]
    pub(crate) fn with_bench(paths: Paths, bench: Bench) -> Self {
        let app = Self::new(paths);
        app.set_flags(gio::ApplicationFlags::NON_UNIQUE);
        app.imp().bench.get_or_init(|| bench);
        app
    }

    /// What the tests run on and with.
    pub(crate) fn bench(&self) -> &Bench {
        self.imp().bench.get_or_init(Bench::live)
    }

    /// The application as a demo, beside one that runs.
    pub(crate) fn demo(session: Session) -> Self {
        let app = Self::new(session.paths());
        app.set_flags(gio::ApplicationFlags::NON_UNIQUE);
        app.imp().session.replace(Some(session));
        app
    }

    /// Whether this is a demo.
    pub(crate) fn is_demo(&self) -> bool {
        self.imp().stage.get().is_some()
    }

    /// Whether this is a capture of the demo that has not saved every picture.
    pub(crate) fn has_failed_capture(&self) -> bool {
        self.imp()
            .stage
            .get()
            .is_some_and(|stage| stage.has_failed_capture())
    }

    /// The demo, if this is one.
    #[cfg(test)]
    pub(crate) fn stage(&self) -> Option<&std::rc::Rc<crate::demo::Stage>> {
        self.imp().stage.get()
    }

    fn paths(&self) -> &Paths {
        self.imp().paths.get_or_init(Paths::live)
    }

    /// The main window, once there is one.
    pub(crate) fn window(&self) -> Option<Window> {
        self.windows()
            .into_iter()
            .find_map(|window| window.downcast::<Window>().ok())
    }

    fn setup_actions(&self) {
        let quit = gio::ActionEntry::builder("quit")
            .activate(|app: &Self, _, _| {
                // A shortcut acts only while no dialog is open (ui.md, rule 6).
                if app.window().is_some_and(|window| window.has_dialog()) {
                    return;
                }
                // Close the windows instead of calling quit(): quit() skips close-request, so
                // windows could not save their state. The application exits by itself once its
                // last window is gone.
                for window in app.windows() {
                    window.close();
                }
            })
            .build();
        let show_test = gio::ActionEntry::builder("show-test")
            .activate(|app: &Self, _, _| app.show_test())
            .build();
        self.add_action_entries([quit, show_test]);

        self.set_accels_for_action("app.quit", &["<Control>q"]);
        self.set_accels_for_action("win.close", &["<Control>w"]);
        self.set_accels_for_action("win.history", &["<Control>h"]);
        self.set_accels_for_action("win.search-history", &["<Control>f"]);
        self.set_accels_for_action("win.another-folder", &["<Control>o"]);
        self.set_accels_for_action("win.preferences", &["<Control>comma"]);
        self.set_accels_for_action("win.shortcuts", &["<Control>question"]);
        self.set_accels_for_action("win.share", &["<Shift><Control>s"]);
        self.set_accels_for_action("win.start-test", &["<Control>Return", "<Control>KP_Enter"]);
        self.set_accels_for_action("win.stop-test", &["<Control>period"]);
    }

    /// Shows what the settings of the tests change on the page.
    fn follow_settings(&self) {
        for key in TEST_KEYS {
            self.settings().connect_changed(
                Some(key),
                clone!(
                    #[weak(rename_to = app)]
                    self,
                    move |_, _| app.refresh_window()
                ),
            );
        }
    }

    fn refresh_window(&self) {
        if let Some(window) = self.window() {
            window.refresh();
        }
    }

    /// Starts the thread that watches what may disturb a test, on this computer.
    fn watch_computer(&self) {
        match ConditionsWorker::live() {
            Ok((worker, seen)) => self.follow_conditions(worker, seen),
            Err(error) => tracing::error!("The computer cannot be watched: {error}"),
        }
        self.imp()
            .profiles
            .get_or_init(gio::PowerProfileMonitor::get_default)
            .connect_power_saver_enabled_notify(clone!(
                #[weak(rename_to = app)]
                self,
                move |_| app.refresh_window()
            ));
    }

    /// Takes in what `worker` sees, which ends with the next one.
    pub(crate) fn follow_conditions(
        &self,
        worker: ConditionsWorker,
        seen: async_channel::Receiver<Observed>,
    ) {
        let imp = self.imp();
        imp.conditions.replace(Some(worker));
        imp.watched.take();
        imp.observed.take();
        glib::spawn_future_local(clone!(
            #[weak(rename_to = app)]
            self,
            async move {
                while let Ok(observed) = seen.recv().await {
                    let is_wanted = app
                        .imp()
                        .watched
                        .borrow()
                        .as_ref()
                        .is_some_and(|watched| observed.is_of(watched));
                    if is_wanted {
                        app.imp().observed.replace(Some(observed));
                        app.refresh_window();
                    }
                }
            }
        ));
        self.refresh_window();
    }

    /// Watches the drive of the dialog before a test, or else of the page that is shown, and nothing while a test
    /// runs or on another page.
    pub(crate) fn update_watch(&self) {
        let imp = self.imp();
        // Another page can come up behind the dialog.
        let target = self.window().and_then(|window| window.start_target());
        let watched = if self.is_testing() {
            None
        } else {
            let shell = imp.shell.borrow();
            match &target {
                Some(target) => shell.target_now(target),
                None => selected(&shell),
            }
            .map(watched)
        };
        let conditions = imp.conditions.borrow();
        let Some(worker) = conditions.as_ref() else {
            return;
        };
        if *imp.watched.borrow() != watched {
            // What was seen of another drive says nothing of this one.
            imp.observed.take();
            imp.watched.replace(watched.clone());
            worker.watch(watched);
        }
    }

    fn is_saving_power(&self) -> bool {
        let imp = self.imp();
        match imp.stage.get() {
            Some(stage) => stage.is_on_battery(),
            None => imp
                .profiles
                .get()
                .is_some_and(PowerProfileMonitorExt::is_power_saver_enabled),
        }
    }

    /// The version of Podokes. That of the demo stays the same, as its pictures have to.
    pub(crate) fn version(&self) -> &'static str {
        if self.is_demo() {
            crate::demo::VERSION
        } else {
            config::VERSION
        }
    }

    /// The time, in milliseconds since 1970.
    pub(crate) fn now_ms(&self) -> u64 {
        self.imp()
            .stage
            .get()
            .map_or_else(|| SystemClock::new().unix_ms(), |_| crate::demo::NOW_MS)
    }

    /// The page of the place that is selected, if it can be tested.
    pub(crate) fn place_view(&self) -> Option<PlaceView> {
        let shell = self.shell();
        let entry = selected(&shell)?;
        self.follow_day();
        Some(self.on_ground(&shell, entry, PlaceView::of))
    }

    /// The place whose page is shown, as the target of a test, if it can be tested.
    pub(crate) fn selected_target(&self) -> Option<Target> {
        selected(&self.shell())?.target()
    }

    /// The dialog before the test of `setup` at `target`; `None` when that is not there any more or cannot be
    /// tested.
    pub(crate) fn start_view(&self, target: &Target, setup: Setup) -> Option<StartView> {
        let shell = self.shell();
        let entry = shell.target_now(target)?;
        self.on_ground(&shell, entry, |ground| StartView::of(ground, setup))
    }

    /// What `make` makes of everything that is known of `entry`, one of the places of `shell`.
    fn on_ground<T>(
        &self,
        shell: &Shell,
        entry: &PlaceEntry,
        make: impl FnOnce(Ground<'_>) -> T,
    ) -> T {
        let imp = self.imp();
        let running = shell
            .tested()
            .filter(|_| self.is_testing())
            .map(|tested| tested.name.as_str());
        // One drive at a time is watched.
        let watched = watched(entry);
        let warnings = imp
            .observed
            .borrow()
            .as_ref()
            .filter(|observed| observed.is_of(&watched))
            .map_or_else(Vec::new, |observed| {
                observed.warnings(self.is_saving_power())
            });
        let not_started = imp.not_started.borrow();
        let history = imp.history.borrow();
        make(Ground {
            entry,
            entries: &shell.seen().entries,
            history: &history,
            settings: TestSettings::read(self.settings()),
            warnings: &warnings,
            running,
            not_started: not_started
                .as_ref()
                .and_then(|refused| refused.in_entry(entry)),
            is_flatpak: shell.seen().is_flatpak,
        })
    }

    /// Starts the thread that reads the places, and takes in what it sees.
    fn follow_places(&self) {
        let (worker, seen) =
            match PlacesWorker::live(self.bench().root.clone(), self.paths().clone()) {
                Ok(started) => started,
                Err(error) => {
                    tracing::error!("The places cannot be read: {error}");
                    return;
                }
            };
        let asker = worker.clone();
        self.imp()
            .mounts
            .get_or_init(|| MountWatch::new(move || asker.look()));
        self.follow(worker, seen);
    }

    /// Takes in what `worker` sees, until there is another one.
    pub(crate) fn follow(&self, worker: PlacesWorker, seen: async_channel::Receiver<Seen>) {
        let number = self.imp().workers.get() + 1;
        self.imp().workers.set(number);
        self.imp().places.replace(Some(worker));
        glib::spawn_future_local(clone!(
            #[weak(rename_to = app)]
            self,
            async move {
                while let Ok(seen) = seen.recv().await {
                    if app.imp().workers.get() != number {
                        return;
                    }
                    app.places_seen(seen);
                }
            }
        ));
    }

    /// Goes back to before the first reading: no place, no test, and no worker, which ends.
    pub(crate) fn forget_places(&self) {
        let imp = self.imp();
        imp.workers.set(imp.workers.get() + 1);
        imp.places.take();
        self.take_test();
        imp.run.take();
        self.forget_notification();
        imp.closing.take();
        imp.conditions.take();
        imp.watched.take();
        imp.observed.take();
        imp.not_started.take();
        self.shell_mut(Shell::forget);
        if let Some(window) = self.window() {
            window.drop_question();
            window.drop_result();
            window.drop_start();
            window.drop_menu_dialog();
            window.drop_toasts();
            window.drop_history();
            window.refresh();
        }
    }

    pub(crate) fn places_seen(&self, seen: Seen) {
        let imp = self.imp();
        let window = self.window();
        let busy = Busy {
            test: self.is_testing(),
            dialog: window.as_ref().is_some_and(Window::has_dialog),
        };
        // The page says from what was read now whether a test can start.
        imp.not_started
            .borrow_mut()
            .take_if(|refused| !refused.outlives_reading());
        diagnostic!(
            "places_read",
            places = seen.entries.len(),
            can_be_tested = seen
                .entries
                .iter()
                .filter(|entry| entry.can_be_tested())
                .count(),
        );
        let notices = imp.shell.borrow_mut().update(seen, busy);
        if let Some(window) = window {
            window.refresh();
            for notice in notices {
                window.tell(notice);
            }
        }
    }

    /// Reads the history again, off the main thread.
    pub(crate) async fn load_history(&self) {
        let number = self.imp().history_reads.get() + 1;
        self.imp().history_reads.set(number);
        let paths = self.paths().clone();
        let before = Arc::clone(&self.imp().history.borrow());
        let now_ms = self.now_ms();
        let read = gio::spawn_blocking(move || History::read(&paths, &before, now_ms));
        let Ok(history) = read.await else {
            tracing::error!("Reading the history panicked");
            return;
        };
        // One that was asked for later has the newer history.
        if self.imp().history_reads.get() != number {
            return;
        }
        self.imp().history.replace(Arc::new(history));
        self.refresh_window();
    }

    /// Reads the history again, since `podokes run` writes into it too. Not while a test runs, which is not to be
    /// disturbed; its end is followed by a look.
    pub(crate) fn look_at_history(&self) {
        if self.is_testing() {
            return;
        }
        glib::spawn_future_local(clone!(
            #[weak(rename_to = app)]
            self,
            async move { app.load_history().await }
        ));
    }

    /// Reads the history after a test, and changes what the test did not let be changed.
    fn history_after_test(&self) {
        // An undo that was refused is known to nobody else, so the application stays for it.
        let hold = self.hold();
        glib::spawn_future_local(clone!(
            #[weak(rename_to = app)]
            self,
            async move {
                app.load_history().await;
                app.settle_history(None).await;
                drop(hold);
            }
        ));
    }

    /// Changes the history, or saves a file, on the thread that does that. Until it is done the application stays,
    /// also with its window closed.
    pub(crate) async fn change_history(&self, change: Change) -> Answer {
        let _hold = self.hold();
        let imp = self.imp();
        if imp.history_worker.get().is_none() {
            let worker =
                HistoryWorker::start(self.paths().data.clone()).map_err(ChangeError::Io)?;
            imp.history_worker.get_or_init(|| worker);
        }
        let Some(worker) = imp.history_worker.get().cloned() else {
            return Ok(Changed::Nothing);
        };
        let answer = worker.change(change).await;
        if let Err(error) = &answer {
            diagnostic!("not_changed", why = NotChanged::from(error));
        }
        match &answer {
            // Every change finishes first what was cut off.
            Ok(_) => {
                imp.uncleared.take();
            }
            Err(ChangeError::Unfinished(error)) => {
                imp.uncleared.replace(Some(error.to_string()));
            }
            Err(_) => {}
        }
        answer
    }

    /// Deletes the results `ids`, so that they can be undone. The test whose result is one of them is not shown
    /// any more.
    pub(crate) async fn delete_results(&self, ids: Vec<RunId>) -> Answer {
        let answer = self.change_history(Change::Delete(ids.clone())).await;
        if answer.is_ok() {
            let is_shown = {
                let run = self.imp().run.borrow();
                let id = run.as_ref().and_then(LiveRun::record);
                id.is_some_and(|id| ids.contains(id))
            };
            if is_shown {
                self.leave_test();
            }
        }
        self.load_history().await;
        answer
    }

    /// Brings the results of a deletion back, or lets go of them for good.
    pub(crate) async fn end_deletion(&self, end: Change) -> Answer {
        let answer = self.change_history(end).await;
        // While a test runs it is refused, and the history is read after that.
        if !self.is_testing() {
            self.load_history().await;
        }
        answer
    }

    /// Deletes the whole history, and nothing of it can be undone.
    pub(crate) async fn clear_history(&self) -> Answer {
        let answer = self.change_history(Change::Clear).await;
        if answer.is_ok() {
            self.leave_test();
        }
        self.load_history().await;
        answer
    }

    /// Finishes the changes of the history that were cut off, or refused because a test ran, and deletes what began
    /// before `older_than`.
    pub(crate) async fn settle_history(&self, older_than: Option<u64>) {
        match self.change_history(Change::Settle { older_than }).await {
            Ok(Changed::Nothing) => {}
            Ok(Changed::Kept(Retention::NotCertain)) => {
                // The Preferences say so.
                tracing::info!("No old result is deleted: not every baseline is known");
            }
            Ok(_) => self.load_history().await,
            // It is tried again after the next test and at the next start.
            Err(error) if is_busy(&error) => {
                tracing::info!("The changes of the history that were cut off wait: {error}");
            }
            Err(error) => {
                tracing::warn!("The history cannot be put in order: {error}");
                // The page of the history says so of a clearing.
                self.refresh_window();
            }
        }
    }

    /// The state that the window shows. No signal is emitted while it is borrowed.
    pub(crate) fn shell(&self) -> Ref<'_, Shell> {
        self.imp().shell.borrow()
    }

    /// Changes the state that the window shows, which has to be refreshed after it.
    pub(crate) fn shell_mut<T>(&self, change: impl FnOnce(&mut Shell) -> T) -> T {
        change(&mut self.imp().shell.borrow_mut())
    }

    /// Reads the history again on another day, since it says "Today" of what was yesterday then.
    fn follow_day(&self) {
        if !self.imp().history.borrow().is_of_today(self.now_ms()) {
            self.look_at_history();
        }
    }

    /// The page of the history with what `filter` leaves, while it is shown and has something.
    pub(crate) fn history_view(&self, filter: &Filter) -> Option<HistoryView> {
        let shell = self.shell();
        if *shell.content() != Content::History {
            return None;
        }
        let imp = self.imp();
        self.follow_day();
        let history = imp.history.borrow();
        let uncleared = imp.uncleared.borrow();
        HistoryView::of(
            &history,
            &shell.seen().entries,
            filter,
            uncleared.as_deref(),
        )
    }

    /// What the header bar says while the results `selected` are.
    pub(crate) fn selection_view(&self, selected: &[RunId]) -> SelectionView {
        let imp = self.imp();
        let history = imp.history.borrow();
        SelectionView::of(&history, selected, self.obstacle())
    }

    /// Those of `ids` that are in the history.
    pub(crate) fn still_there(&self, ids: &[RunId]) -> Vec<RunId> {
        let history = self.imp().history.borrow();
        let there = ids.iter().filter(|id| history.get(id).is_some());
        there.cloned().collect()
    }

    /// What the earlier results of the place are of whose page is shown.
    pub(crate) fn selected_of_what(&self) -> Option<OfWhat> {
        let shell = self.shell();
        let history = self.imp().history.borrow();
        history.of_what(selected(&shell)?)
    }

    /// The newest quick test of the history, which the demo opens.
    pub(crate) fn newest_quick(&self) -> Option<RunId> {
        let history = self.imp().history.borrow();
        history.newest_quick().map(|run| run.id.clone())
    }

    /// The newest test of this `kind` on the drive of `entry`, which the demo shares.
    pub(crate) fn newest_on_drive(&self, entry: &PlaceEntry, kind: Kind) -> Option<RunId> {
        let is_it = |run: &&&PastRun| discriminant(&run.test.kind) == discriminant(&kind);
        let history = self.imp().history.borrow();
        history
            .of(entry)
            .runs
            .iter()
            .find(is_it)
            .map(|run| run.id.clone())
    }

    /// What the record `id` shows, read off the main thread. None when it cannot be read.
    pub(crate) async fn result(&self, id: RunId) -> Option<ResultView> {
        let paths = self.paths().clone();
        let (now_ms, is_flatpak) = (self.now_ms(), self.shell().seen().is_flatpak);
        let read = move || ResultView::of(history::load(&paths, &id)?, now_ms, is_flatpak);
        gio::spawn_blocking(read).await.unwrap_or_else(|_| {
            tracing::error!("Reading a record panicked");
            None
        })
    }

    /// How many results the history has.
    pub(crate) fn results(&self) -> usize {
        self.imp().history.borrow().count()
    }

    /// Reads the places again: what is free, and what may be written, changes without a mount. Not while a
    /// test runs, which is not to be disturbed; its end is followed by a look.
    pub(crate) fn look_again(&self) {
        if !self.is_testing() {
            self.look_now();
        }
    }

    /// Reads the places again, whatever goes on.
    pub(crate) fn look_now(&self) {
        if let Some(places) = self.imp().places.borrow().as_ref() {
            places.look();
        }
    }

    /// The user picked `folder`: it is shown once it is read.
    pub(crate) fn pick_folder(&self, folder: PathBuf) {
        if let Some(places) = self.imp().places.borrow().as_ref() {
            places.pick(folder);
        }
    }

    /// The window was asked to close.
    pub(crate) fn request_close(&self) -> Close {
        let imp = self.imp();
        let mut closing = imp.closing.get();
        let close = closing.request(self.is_testing());
        imp.closing.set(closing);
        close
    }
}

/// What is watched before a test in `entry`.
fn watched(entry: &PlaceEntry) -> Watched {
    Watched {
        drive: entry.storage.drive().map(|drive| drive.name.clone()),
    }
}

/// The place whose page `shell` shows, if it can be tested.
fn selected(shell: &Shell) -> Option<&PlaceEntry> {
    match shell.content() {
        Content::Place(key) => shell.entry(key).filter(|entry| entry.can_be_tested()),
        Content::Loading
        | Content::Unplugged(_)
        | Content::NoneTestable
        | Content::Test
        | Content::History => None,
    }
}
