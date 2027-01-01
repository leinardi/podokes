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
    file::RunId,
    runner::StartError,
    test::{Kind, Test},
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
    log::{End, NotStarted as NotStartedKind, diagnostic},
    place_entry::{PlaceEntry, Target},
    place_view::{NotStarted, schedule},
    run_view::{Card, Notification, RunView},
    run_worker::{self, Ended, Told},
    settings::TestSettings,
    shell::{Content, Shell},
    start_view::Setup,
    words::{live as words, run},
    write_limit::Offer,
};

/// The notification of the end of a test: a newer one takes its place.
const END: &str = "test-end";

impl Application {
    /// Starts `test` in the place whose page is shown, when it can.
    pub(crate) fn start_test(&self, test: Test) {
        if let Some(target) = self.selected_target() {
            self.start_at(&target, test);
        }
    }

    /// Starts `test` at `target`, if that is still there and takes it. Gives whether it was started.
    pub(crate) fn start_at(&self, target: &Target, test: Test) -> bool {
        if self.is_testing() {
            return false;
        }
        let entry = self.shell().target_now(target).cloned();
        let Some(entry) = entry.filter(|entry| schedule(entry, test).is_ok()) else {
            return false;
        };
        self.start_in(entry, test);
        true
    }

    /// Whether the test that has ended can be started again: its place is there with the same files, and can be
    /// tested.
    pub(crate) fn can_run_again(&self) -> bool {
        !self.is_testing()
            && self.imp().run.borrow().is_some()
            && self.shell().tested_again().is_some()
    }

    /// Starts the test that has ended again, with its own settings (ui.md, rule 20).
    pub(crate) fn run_again(&self) {
        if !self.can_run_again() {
            return;
        }
        let entry = self.shell().tested_again().cloned();
        let test = self.imp().run.borrow().as_ref().map(LiveRun::test);
        if let Some((entry, test)) = entry.zip(test) {
            self.start_in(entry, test);
        }
    }

    /// Whether the test that has ended is a sustained write, which is asked for again: its amount may be too much
    /// for today.
    pub(crate) fn asks_before_again(&self) -> bool {
        let run = self.imp().run.borrow();
        run.as_ref()
            .is_some_and(|run| matches!(run.test().kind, Kind::SustainedWrite(_)))
    }

    /// The dialog that running a sustained write again opens, and where: with its time and its amount. `None` where
    /// none can start.
    pub(crate) fn setup_again(&self) -> Option<(Target, Setup)> {
        if !self.can_run_again() {
            return None;
        }
        let Kind::SustainedWrite(write) = self.imp().run.borrow().as_ref()?.test().kind else {
            return None;
        };
        let shell = self.shell();
        let entry = shell.tested_again()?;
        let offer = Offer::of(entry, TestSettings::read(self.settings())).ok()?;
        Some((
            entry.target()?,
            Setup::SustainedWrite(Some(offer.again(write))),
        ))
    }

    pub(super) fn start_in(&self, entry: PlaceEntry, test: Test) {
        if let Some(stage) = self.imp().stage.get() {
            stage.start_test(self, entry, test);
        } else {
            self.start_worker(entry, test);
        }
    }

    fn start_worker(&self, entry: PlaceEntry, test: Test) {
        let Some(target) = entry.target() else {
            return;
        };
        match run_worker::start(self.bench().clone(), self.paths().clone(), test, target) {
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
                Ok(Told::CalledOff) => return self.test_called_off(),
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
        let run = run.as_ref()?;
        let mut view = RunView::of(
            run,
            !self.is_testing(),
            self.now_ms(),
            shell.seen().is_flatpak,
        );
        if let Card::Over(answer) = &mut view.card {
            if shell.tested_now().is_some() && shell.tested_again().is_none() {
                answer.has_run_again = false;
            }
            match run.record() {
                // It is not in the history yet when that is still read.
                Some(id) => {
                    if let Some(beside) = self.beside(id) {
                        answer.stand(&beside);
                    }
                }
                None if run.state().end.is_some() && run.state().has_values() => {
                    answer.tell_not_saved();
                }
                None => {}
            }
        }
        Some(view)
    }

    /// What the desktop was told of the last test.
    #[cfg(test)]
    pub(crate) fn notification(&self) -> Option<Notification> {
        self.imp().notified.borrow().clone()
    }

    /// The kind of the test that is shown.
    #[cfg(test)]
    pub(crate) fn test_kind(&self) -> Option<bench::test::Kind> {
        self.imp().run.borrow().as_ref().map(|run| run.test().kind)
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

    /// The test has ended, and has the `record` if one was written.
    pub(crate) fn test_finished(&self, record: Option<RunId>) {
        if let Some(run) = self.imp().run.borrow_mut().as_mut()
            && let Some(id) = record
        {
            run.recorded(id);
        }
        self.test_returned();
    }

    /// The worker of the test has returned, with its end or with why there is none. Its place says that when it is
    /// about the place or another test; what is missing or broken is an answer of its own.
    pub(crate) fn test_ended(&self, ended: Ended) {
        let error = match ended {
            Ok(finished) => {
                if let Some(end) = &finished.state.end {
                    diagnostic!(
                        "test_ended",
                        kind = finished.info.test.kind,
                        how = End::from(&end.how),
                        after = end.after,
                        is_recorded = finished.record.is_some(),
                    );
                }
                let id = finished.info.id;
                return self.test_finished(finished.record.map(|_| id));
            }
            Err(error) => error,
        };
        tracing::warn!("The test did not begin: {error}");
        diagnostic!("test_not_started", why = NotStartedKind::from(&error));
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
        imp.not_started.replace(refused);
        self.forget_test();
    }

    /// The test was asked to stop before it had begun: there is nothing of it, and nothing to say.
    fn test_called_off(&self) {
        diagnostic!("test_called_off");
        self.forget_test();
    }

    /// The worker of a test that has no answer has returned: the page of its place is back.
    fn forget_test(&self) {
        let was_shown = *self.shell().content() == Content::Test;
        self.imp().run.take();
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
        self.save_settings();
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
        self.history_after_test();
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
