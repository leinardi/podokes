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
// From src/application/notify.rs of Cautes at f5f54ab, adapted.

//! A test on the main thread: its start, what its worker tells, its stop and its end, and the notification of
//! the end while the window is not in front.

use adw::{prelude::*, subclass::prelude::*};
use bench::{
    event::RunEvent,
    runner::StartError,
    test::{Test, Workloads},
};
use gettextrs::gettext;
use gtk::{
    gio,
    glib::{self, clone},
};

use super::{Application, Testing};
use crate::{
    closing::Answer,
    live_run::LiveRun,
    place_entry::{PlaceEntry, PlaceKey},
    place_view::NotStarted,
    run_view::{Card, Notification, RunView},
    run_worker::{self, Ended, Site, Told},
    settings::TestSettings,
    shell::{Content, Shell},
    words::{live as words, run},
};

/// The notification of the end of a test: a newer one takes its place.
const END: &str = "test-end";

impl Application {
    /// Starts the quick test of `workloads` in the place that is selected, when it can.
    pub(crate) fn start_test(&self, workloads: Workloads) {
        if !self.place_view().is_some_and(|view| view.can_start) {
            return;
        }
        let entry = {
            let shell = self.shell();
            match shell.content() {
                Content::Place(key) => shell.entry(key).cloned(),
                Content::Loading
                | Content::Unplugged(_)
                | Content::NoneTestable
                | Content::Test
                | Content::History => None,
            }
        };
        let Some(entry) = entry else {
            return;
        };
        let test = TestSettings::read(self.settings()).quick_test(workloads);
        self.start_in(entry, test);
    }

    /// Whether the test that has ended can be started again: its place is there and can be tested.
    pub(crate) fn can_run_again(&self) -> bool {
        !self.is_testing()
            && self.imp().run.borrow().is_some()
            && self
                .shell()
                .tested_now()
                .is_some_and(PlaceEntry::can_be_tested)
    }

    /// Starts the test that has ended again, with its own settings (ui.md, rule 20).
    pub(crate) fn run_again(&self) {
        if !self.can_run_again() {
            return;
        }
        let entry = self.shell().tested_now().cloned();
        let test = self.imp().run.borrow().as_ref().map(LiveRun::test);
        if let Some((entry, test)) = entry.zip(test) {
            self.start_in(entry, test);
        }
    }

    fn start_in(&self, entry: PlaceEntry, test: Test) {
        if let Some(stage) = self.imp().stage.get() {
            stage.start_test(self, entry, test);
        } else {
            self.start_worker(entry, test);
        }
    }

    fn start_worker(&self, entry: PlaceEntry, test: Test) {
        let Some(place) = &entry.place else {
            return;
        };
        let site = Site {
            path: place.path.clone(),
            is_folder: entry.key == PlaceKey::Folder,
        };
        match run_worker::start(self.bench().clone(), self.paths().clone(), test, site) {
            Ok((stop, told)) => {
                self.test_started(entry, test, Box::new(move || stop.ask()));
                glib::spawn_future_local(clone!(
                    #[weak(rename_to = app)]
                    self,
                    async move { app.follow_test(told).await }
                ));
            }
            Err(error) => {
                self.test_started(entry, test, Box::new(|| {}));
                self.test_ended(Err(StartError::Files(error)));
            }
        }
    }

    /// Takes in what the worker tells, until it has returned.
    async fn follow_test(&self, told: async_channel::Receiver<Told>) {
        loop {
            match told.recv().await {
                Ok(Told::Events(events)) => self.test_told(&events),
                Ok(Told::Ended(ended)) => return self.test_ended(ended),
                Err(async_channel::RecvError) => {
                    return self.test_ended(Err(StartError::Files(std::io::Error::other(
                        "the thread of the test ended by itself",
                    ))));
                }
            }
        }
    }

    /// The worker of `test` in `entry` was started, and `stop` asks the test to stop. Until it returns the
    /// application stays, also with its window closed.
    pub(crate) fn test_started(&self, entry: PlaceEntry, test: Test, stop: Box<dyn Fn()>) {
        let imp = self.imp();
        imp.not_started.take();
        self.forget_notification();
        let run = LiveRun::new(
            &entry,
            test,
            &imp.history.borrow().of(&entry).runs,
            self.now_ms(),
        );
        imp.run.replace(run);
        let inhibited = self.inhibit(
            self.window().as_ref(),
            gtk::ApplicationInhibitFlags::SUSPEND | gtk::ApplicationInhibitFlags::IDLE,
            Some(&gettext("A test is running")),
        );
        imp.testing.replace(Some(Testing {
            _hold: self.hold(),
            inhibited,
            stop,
        }));
        self.shell_mut(|shell| shell.start_test(entry));
        if let Some(window) = self.window() {
            window.begin_test();
            window.refresh();
            window.focus_test();
        }
    }

    /// The test tells what has happened, four times a second at most.
    pub(crate) fn test_told(&self, events: &[RunEvent]) {
        if let Some(run) = self.imp().run.borrow_mut().as_mut() {
            run.apply(events);
        }
        self.show_run();
    }

    /// Shows how far the test is, and touches nothing else of the window.
    fn show_run(&self) {
        if let Some(window) = self.window() {
            window.show_run();
        }
    }

    /// The page of the test that runs, or that has ended and is still shown.
    pub(crate) fn run_view(&self) -> Option<RunView> {
        let run = self.imp().run.borrow();
        let shell = self.shell();
        let mut view = RunView::of(
            run.as_ref()?,
            !self.is_testing(),
            self.now_ms(),
            shell.seen().is_flatpak,
        );
        if let Card::Over(answer) = &mut view.card
            && shell
                .tested_now()
                .is_some_and(|entry| !entry.can_be_tested())
        {
            answer.has_run_again = false;
        }
        Some(view)
    }

    /// What the desktop was told of the last test.
    #[cfg(test)]
    pub(crate) fn notification(&self) -> Option<Notification> {
        self.imp().notified.borrow().clone()
    }

    /// What the test that is shown has told so far.
    #[cfg(test)]
    pub(crate) fn test_state(&self) -> Option<bench::state::RunState> {
        self.imp()
            .run
            .borrow()
            .as_ref()
            .map(|run| run.state().clone())
    }

    /// What the pages of the other places and of the history say of the test that runs.
    pub(crate) fn test_elsewhere(&self) -> Option<String> {
        let shell = self.shell();
        let is_elsewhere = match shell.content() {
            Content::Place(_)
            | Content::Unplugged(_)
            | Content::NoneTestable
            | Content::History => self.is_testing(),
            Content::Loading | Content::Test => false,
        };
        let run = self.imp().run.borrow();
        let run = run.as_ref().filter(|_| is_elsewhere)?;
        Some(words::running_on(run.test(), &run.subject.place))
    }

    /// Whether the test that runs can still be stopped.
    pub(crate) fn can_stop_test(&self) -> bool {
        self.is_testing()
            && self
                .imp()
                .run
                .borrow()
                .as_ref()
                .is_some_and(LiveRun::can_stop)
    }

    /// Stops the test: its values are kept, and the page says so at once.
    pub(crate) fn stop_test(&self) {
        if !self.can_stop_test() {
            return;
        }
        let imp = self.imp();
        if let Some(run) = imp.run.borrow_mut().as_mut() {
            run.ask_to_stop();
        }
        if let Some(testing) = imp.testing.borrow().as_ref() {
            (testing.stop)();
        }
        self.show_run();
    }

    /// The question of closing during a test was answered.
    pub(crate) fn answer_close(&self, answer: Answer) {
        let imp = self.imp();
        let mut closing = imp.closing.get();
        let has_to_stop = closing.answer(answer);
        imp.closing.set(closing);
        if has_to_stop {
            self.stop_test();
        }
    }

    pub(crate) fn is_testing(&self) -> bool {
        self.imp().testing.borrow().is_some()
    }

    /// Takes what is held for the test, which no longer keeps the computer awake.
    pub(super) fn take_test(&self) -> Option<Testing> {
        let testing = self.imp().testing.take();
        if let Some(testing) = &testing
            && testing.inhibited != 0
        {
            self.uninhibit(testing.inhibited);
        }
        testing
    }

    /// The worker of the test has returned, with its end or with why there is none. Its place says that when it is
    /// about the place or another test; what is missing or broken is an answer of its own.
    pub(crate) fn test_ended(&self, ended: Ended) {
        let Err(error) = ended else {
            return self.test_returned();
        };
        tracing::warn!("The test did not begin: {error}");
        let imp = self.imp();
        if NotStarted::is_of_installation(&error)
            && let Some(run) = imp.run.borrow_mut().as_mut()
        {
            run.give_up(run::not_started(&error, self.shell().seen().is_flatpak));
        }
        let is_answer = imp
            .run
            .borrow()
            .as_ref()
            .is_some_and(|run| run.without_end().is_some());
        if is_answer {
            return self.test_returned();
        }
        self.notify_end();
        let refused = {
            let shell = self.shell();
            shell
                .tested()
                .map(|entry| NotStarted::new(entry.spot(), &error, shell.seen().is_flatpak))
        };
        let was_shown = *self.shell().content() == Content::Test;
        imp.not_started.replace(refused);
        imp.run.take();
        self.shell_mut(Shell::end_test);
        self.give_test_back();
        if was_shown && let Some(window) = self.window() {
            window.focus_start();
        }
    }

    /// The worker of the test has returned: its test file is removed and its record is complete.
    pub(crate) fn test_returned(&self) {
        self.notify_end();
        self.give_test_back();
    }

    /// No test runs any more. A window that was waiting for that closes, which saves its state.
    fn give_test_back(&self) {
        let imp = self.imp();
        // Given back at the end, so that the application is still there when the window closes.
        let _testing = self.take_test();
        self.look_again();
        let mut closing = imp.closing.get();
        let closes = closing.test_ended();
        imp.closing.set(closing);
        if let Some(window) = self.window() {
            window.drop_question();
            if closes {
                window.close();
            } else {
                window.refresh();
                window.focus_test();
            }
        }
        glib::spawn_future_local(clone!(
            #[weak(rename_to = app)]
            self,
            async move { app.load_history().await }
        ));
    }

    /// "Done": the test that has ended is no longer shown.
    pub(crate) fn leave_test(&self) {
        if self.is_testing() {
            return;
        }
        self.imp().run.take();
        self.shell_mut(Shell::end_test);
        if let Some(window) = self.window() {
            window.refresh();
            window.focus_start();
        }
    }

    /// Whether the user has the window before them.
    fn is_in_front(&self) -> bool {
        match self.imp().stage.get() {
            Some(stage) => stage.is_in_front(),
            None => self.window().is_some_and(|window| window.is_active()),
        }
    }

    /// Tells the desktop how the test ended, if the user cannot see it.
    fn notify_end(&self) {
        let notification = self.imp().run.borrow().as_ref().map(Notification::of);
        let Some(notification) = notification.filter(|_| !self.is_in_front()) else {
            return;
        };
        let sent = gio::Notification::new(&notification.title);
        sent.set_body(Some(&notification.body));
        sent.set_default_action("app.show-test");
        self.send_notification(Some(END), &sent);
        self.imp().notified.replace(Some(notification));
    }

    /// Takes the notification back: another test runs, or the window is in front.
    pub(crate) fn forget_notification(&self) {
        if self.imp().notified.take().is_some() {
            self.withdraw_notification(END);
        }
    }

    /// The notification was clicked, or "Show" in the banner: the window shows the test.
    pub(crate) fn show_test(&self) {
        if self.window().is_none() {
            // Started for the action.
            self.activate();
        }
        self.shell_mut(Shell::show_test);
        if let Some(window) = self.window() {
            window.refresh();
            window.show_content();
            window.present();
        }
    }
}
