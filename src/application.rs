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

use std::{cell::Ref, fmt, path::PathBuf};

use adw::{prelude::*, subclass::prelude::*};
use gettextrs::gettext;
use gtk::{gio, glib, glib::clone};

use crate::{
    closing::{Answer, Close},
    config, history,
    mount_watch::MountWatch,
    paths::Paths,
    places_worker::PlacesWorker,
    shell::{Busy, Seen, Shell},
    window::Window,
};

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
    use std::cell::{Cell, OnceCell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

    use super::Testing;
    use crate::{
        closing::Closing, config, mount_watch::MountWatch, paths::Paths,
        places_worker::PlacesWorker, shell::Shell, window::Window,
    };

    #[derive(Debug, Default)]
    pub struct Application {
        /// The directories of the application.
        pub(super) paths: OnceCell<Paths>,
        /// The places and what the window shows of them.
        pub(super) shell: RefCell<Shell>,
        /// How many results the history has.
        pub(super) results: Cell<usize>,
        /// The thread that reads the places.
        pub(super) places: OnceCell<PlacesWorker>,
        /// What asks it for another look.
        pub(super) mounts: OnceCell<MountWatch>,
        /// The test whose worker has not returned yet.
        pub(super) testing: RefCell<Option<Testing>>,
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
            obj.follow_places();
            obj.count_results();
        }

        // Runs on every launch, including a second launch of the single instance: present the
        // existing window instead of opening a new one.
        fn activate(&self) {
            self.parent_activate();
            let app = self.obj();
            let window = app.window().unwrap_or_else(|| Window::new(&app));
            window.present();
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

    fn paths(&self) -> &Paths {
        self.imp().paths.get_or_init(Paths::live)
    }

    /// The main window, once there is one.
    fn window(&self) -> Option<Window> {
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
        self.add_action_entries([quit]);

        self.set_accels_for_action("app.quit", &["<Control>q"]);
        self.set_accels_for_action("win.close", &["<Control>w"]);
        self.set_accels_for_action("win.history", &["<Control>h", "<Control>f"]);
        self.set_accels_for_action("win.another-folder", &["<Control>o"]);
    }

    /// Starts the thread that reads the places, and takes in what it sees.
    fn follow_places(&self) {
        let (worker, seen) = match PlacesWorker::live(self.paths().clone()) {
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
        self.imp().places.get_or_init(|| worker);
        glib::spawn_future_local(clone!(
            #[weak(rename_to = app)]
            self,
            async move {
                while let Ok(seen) = seen.recv().await {
                    app.places_seen(seen);
                }
            }
        ));
    }

    fn places_seen(&self, seen: Seen) {
        let imp = self.imp();
        let window = self.window();
        let busy = Busy {
            test: self.is_testing(),
            dialog: window.as_ref().is_some_and(Window::has_dialog),
        };
        let notices = imp.shell.borrow_mut().update(seen, busy);
        if let Some(window) = window {
            window.refresh();
            for notice in notices {
                window.tell(notice);
            }
        }
    }

    /// Counts the results of the history, off the main thread.
    fn count_results(&self) {
        let paths = self.paths().clone();
        glib::spawn_future_local(clone!(
            #[weak(rename_to = app)]
            self,
            async move {
                let Ok(count) = gio::spawn_blocking(move || history::count(&paths)).await else {
                    tracing::error!("Counting the results panicked");
                    return;
                };
                app.imp().results.set(count);
                if let Some(window) = app.window() {
                    window.refresh();
                }
            }
        ));
    }

    /// The state that the window shows. No signal is emitted while it is borrowed.
    pub(crate) fn shell(&self) -> Ref<'_, Shell> {
        self.imp().shell.borrow()
    }

    /// Changes the state that the window shows, which has to be refreshed after it.
    pub(crate) fn shell_mut<T>(&self, change: impl FnOnce(&mut Shell) -> T) -> T {
        change(&mut self.imp().shell.borrow_mut())
    }

    /// How many results the history has.
    pub(crate) fn results(&self) -> usize {
        self.imp().results.get()
    }

    /// Reads the places again: what is free, and what may be written, changes without a mount. Not while a
    /// test runs, which is not to be disturbed; its end is followed by a look.
    pub(crate) fn look_again(&self) {
        if let Some(places) = self.imp().places.get()
            && !self.is_testing()
        {
            places.look();
        }
    }

    /// The user picked `folder`: it is shown once it is read.
    pub(crate) fn pick_folder(&self, folder: PathBuf) {
        if let Some(places) = self.imp().places.get() {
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

    /// The question of closing during a test was answered.
    pub(crate) fn answer_close(&self, answer: Answer) {
        let imp = self.imp();
        let mut closing = imp.closing.get();
        let has_to_stop = closing.answer(answer);
        imp.closing.set(closing);
        if !has_to_stop {
            return;
        }
        if let Some(testing) = imp.testing.borrow().as_ref() {
            (testing.stop)();
        }
    }

    fn is_testing(&self) -> bool {
        self.imp().testing.borrow().is_some()
    }

    /// The worker of a test was started, and `stop` asks the test to stop. Until it returns the
    /// application stays, also with its window closed.
    #[expect(
        dead_code,
        reason = "the window starts tests from task 6 of M3 on; closing is built with the window"
    )]
    pub(crate) fn test_started(&self, stop: Box<dyn Fn()>) {
        let inhibited = self.inhibit(
            self.window().as_ref(),
            gtk::ApplicationInhibitFlags::SUSPEND | gtk::ApplicationInhibitFlags::IDLE,
            Some(&gettext("A test is running")),
        );
        self.imp().testing.replace(Some(Testing {
            _hold: self.hold(),
            inhibited,
            stop,
        }));
    }

    /// The worker of the test has returned: its test file is removed and its record is complete. A window
    /// that was waiting for that closes, which saves its state.
    #[expect(
        dead_code,
        reason = "the window starts tests from task 6 of M3 on; closing is built with the window"
    )]
    pub(crate) fn test_returned(&self) {
        let imp = self.imp();
        // Given back at the end, so that the application is still there when the window closes.
        let testing = imp.testing.take();
        if let Some(testing) = &testing
            && testing.inhibited != 0
        {
            self.uninhibit(testing.inhibited);
        }
        self.look_again();
        let mut closing = imp.closing.get();
        let closes = closing.test_ended();
        imp.closing.set(closing);
        if let Some(window) = self.window() {
            window.drop_question();
            if closes {
                window.close();
            }
        }
    }
}
