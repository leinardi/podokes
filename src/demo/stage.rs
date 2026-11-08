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

//! What puts the application into a state of the review controls: it changes the computer that is made up,
//! seeds the history and plays the run, and the window follows as it follows a real one.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use adw::prelude::*;
use bench::{
    event::Failure,
    schedule::Action,
    test::{Kind, MIB, Quick, Test},
};
use gtk::{gio, glib};
use machine::Root;

use super::{
    Session,
    controls::{Controls, plugged},
    hardware::{Computer, FOLDER, Hardware, PlaceId, Usb},
    player::Player,
    scene::{History, Page, RunScene, Scene, State},
    script::{AS_USUAL, Evidence},
    seed::{self, Ground, TICK},
};
use crate::{
    application::Application,
    places_worker::{PlacesWorker, Timing},
    shell::{Notice, Pick, Removed},
};

/// How long "Looking for Drives" is shown.
const LOOKING: Duration = Duration::from_millis(2_600);
/// Shorter than for real drives: a computer that is made up has settled at once.
const TIMING: Timing = Timing {
    quiet: Duration::from_millis(20),
    settle: Duration::from_millis(100),
};
/// The size of the window, wide and narrow (ui.md, "Review controls").
const WIDE: (i32, i32) = (1220, 856);
const NARROW: (i32, i32) = (400, 820);
/// GNOME's size of the text, in 1024ths of a dot per inch, and that of "Large Text".
const TEXT: i32 = 96 * 1024;
const LARGE_TEXT: i32 = 120 * 1024;

/// The demo while the application runs.
#[derive(Debug)]
pub(crate) struct Stage {
    app: glib::WeakRef<Application>,
    session: Session,
    controls: Controls,
    /// The computer that the places are read from.
    root: Arc<Mutex<Root>>,
    /// The run that is played.
    player: RefCell<Option<Player>>,
    /// Counts the states that were put up, so that what an earlier one still does ends.
    generation: Cell<u64>,
    /// Whether the controls are changed by the state that is put up, and not by the user.
    is_putting_up: Cell<bool>,
    /// What the history was seeded with last.
    seeded: Cell<Option<(Computer, History)>>,
}

impl Stage {
    /// The demo of `session` in `app`, which is starting.
    pub(crate) fn start(app: &Application, session: Session) -> Rc<Self> {
        let controls = Controls::new(session.args());
        let stage = Rc::new(Self {
            app: app.downgrade(),
            root: Arc::new(Mutex::new(Hardware::new(Computer::default()).root())),
            session,
            controls,
            player: RefCell::default(),
            generation: Cell::default(),
            is_putting_up: Cell::default(),
            seeded: Cell::default(),
        });
        stage.add_actions(app);
        stage.follow_controls();
        let ticking = Rc::downgrade(&stage);
        glib::timeout_add_local(TICK, move || {
            ticking.upgrade().map_or(glib::ControlFlow::Break, |stage| {
                stage.tick();
                glib::ControlFlow::Continue
            })
        });
        stage.put_up();
        stage
    }

    fn add_actions(self: &Rc<Self>, app: &Application) {
        for action in self.controls.actions() {
            app.add_action(&action);
        }
        let fail = gio::SimpleAction::new("demo-fail", Some(glib::VariantTy::STRING));
        let stage = Rc::downgrade(self);
        fail.connect_activate(move |_, target| {
            if let (Some(stage), Some(id)) = (stage.upgrade(), target.and_then(glib::Variant::str))
            {
                stage.fail(id);
            }
        });
        app.add_action(&fail);
        let again = gio::SimpleAction::new("demo-start-again", None);
        let stage = Rc::downgrade(self);
        again.connect_activate(move |_, _| {
            if let Some(stage) = stage.upgrade() {
                stage.controls.set_state(State::Loading.id());
            }
        });
        app.add_action(&again);
        let close = gio::SimpleAction::new("demo-close-window", None);
        let app_to_close = app.downgrade();
        close.connect_activate(move |_, _| {
            if let Some(window) = app_to_close.upgrade().and_then(|app| app.window()) {
                window.close();
            }
        });
        app.add_action(&close);
    }

    /// Does what a control that was changed says.
    fn follow_controls(self: &Rc<Self>) {
        let on = |properties: &[&str], act: fn(&Rc<Self>)| {
            for property in properties {
                let stage = Rc::downgrade(self);
                self.controls
                    .connect_notify_local(Some(property), move |_, _| {
                        if let Some(stage) =
                            stage.upgrade().filter(|stage| !stage.is_putting_up.get())
                        {
                            act(&stage);
                        }
                    });
            }
        };
        on(&["state"], Self::put_up);
        on(&["place"], |stage| {
            // A state that is of another drive goes back to one of the start.
            let state = stage.controls.state_value().on(stage.controls.target());
            stage.is_putting_up.set(true);
            stage.controls.set_state(state.id());
            stage.is_putting_up.set(false);
            stage.put_up();
        });
        on(
            &[
                "plugged-c",
                "plugged-d",
                "plugged-e",
                "plugged-g",
                "needs-restart",
                "battery",
            ],
            |stage| stage.change_computer(),
        );
        on(&["shared", "memory"], Self::change_conditions);
        on(
            &["narrow", "right-to-left", "large-text", "style"],
            |stage| {
                stage.dress();
            },
        );
    }

    /// Puts the application into the state of the controls.
    fn put_up(self: &Rc<Self>) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        let Some(app) = self.app.upgrade() else {
            return;
        };
        self.player.take();
        app.forget_places();

        let chosen = self.controls.state_value();
        let scene = chosen.scene(self.controls.target());
        self.is_putting_up.set(true);
        self.controls.set_target(scene.target);
        for usb in Usb::ALL {
            let is_plugged_in = scene.comes_late != Some(usb);
            self.controls.set_property(plugged(usb), is_plugged_in);
        }
        let has_warnings = chosen == State::Warnings;
        self.controls.set_shared(has_warnings);
        self.controls
            .set_battery(has_warnings && scene.target.computer == Computer::Laptop);
        self.controls.set_memory(scene.is_from_memory);
        self.is_putting_up.set(false);
        self.set_root();

        let stage = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            if let Some(stage) = stage.upgrade() {
                stage.play(&app, scene, generation).await;
            }
        });
    }

    fn is_current(&self, generation: u64) -> bool {
        self.generation.get() == generation
    }

    /// Goes through `scene`, until another state is put up.
    async fn play(self: Rc<Self>, app: &Application, scene: Scene, generation: u64) {
        let run = self.prepare(&scene).await;
        if !self.is_current(generation) {
            return;
        }
        app.count_results();
        self.dress();
        if scene.page == Page::Loading {
            glib::timeout_future(LOOKING).await;
            if !self.is_current(generation) {
                return;
            }
        }
        let root = Arc::clone(&self.root);
        let machine = Box::new(move || root.lock().unwrap_or_else(PoisonError::into_inner).clone());
        let (worker, seen) = match PlacesWorker::start(machine, self.session.paths(), TIMING) {
            Ok(started) => started,
            Err(error) => {
                tracing::error!("The places of the demo cannot be read: {error}");
                return;
            }
        };
        let is_folder = scene
            .target
            .place
            .is_some_and(|place| place == PlaceId::Folder);
        if is_folder {
            worker.pick(FOLDER.into());
        }
        // The state is put up on what is seen first, before the application follows by itself.
        loop {
            let Ok(first) = seen.recv().await else {
                return;
            };
            if !self.is_current(generation) {
                return;
            }
            let has_all = !is_folder || first.pick == Some(Pick::Read);
            app.places_seen(first);
            if has_all {
                break;
            }
        }
        app.follow(worker, seen);
        self.show(app, &scene, run);
    }

    /// Seeds the history and makes the run, off the main thread.
    async fn prepare(&self, scene: &Scene) -> Option<Player> {
        let paths = self.session.paths();
        let (computer, history) = (scene.target.computer, scene.history);
        let is_seeded = self.seeded.get() == Some((computer, history));
        self.seeded.set(None);
        let place = scene.target.place.filter(|_| scene.run.is_some());
        let evidence = self.evidence();
        let made = gio::spawn_blocking(move || {
            let seeded = if is_seeded {
                Ok(())
            } else {
                seed::seed(&paths, computer, history)
            };
            let run = place.and_then(|place| quick_test(place, evidence));
            (seeded, run)
        })
        .await;
        let Ok((seeded, run)) = made else {
            tracing::error!("Making the state of the demo panicked");
            return None;
        };
        match seeded {
            Ok(()) => self.seeded.set(Some((computer, history))),
            Err(error) => tracing::error!("The history of the demo cannot be written: {error}"),
        }
        run
    }

    /// What the counters of the drive show in a run that starts now.
    fn evidence(&self) -> Evidence {
        if self.controls.memory() {
            Evidence::SmallReadsFromMemory
        } else if self.controls.shared() {
            Evidence::Shared
        } else {
            Evidence::Counted
        }
    }

    /// Shows `scene`, whose places are read.
    fn show(self: &Rc<Self>, app: &Application, scene: &Scene, run: Option<Player>) {
        let place = scene.target.place;
        let entry = app
            .shell()
            .seen()
            .entries
            .iter()
            .find(|entry| place.is_some_and(|place| place.is(entry)))
            .map(|entry| (entry.key.clone(), entry.name.clone()));
        if let Some((key, _)) = &entry {
            app.shell_mut(|shell| shell.select(key));
        }
        if scene.page == Page::History {
            app.shell_mut(crate::shell::Shell::show_history);
        }
        if let (Some(run), Some(mut player)) = (&scene.run, run) {
            begin(run, &mut player);
            let is_over = player.is_over();
            self.player
                .replace((*run != RunScene::NotStarted).then_some(player));
            if !is_over && *run != RunScene::NotStarted {
                let stage = Rc::downgrade(self);
                app.test_started(Box::new(move || {
                    if let Some(stage) = stage.upgrade()
                        && let Some(player) = stage.player.borrow_mut().as_mut()
                    {
                        player.stop();
                    }
                }));
            }
        }
        self.dress();
        let is_unplugged = scene.page == Page::Unplugged
            || matches!(&scene.run, Some(RunScene::Failed(Failure::Unplugged, _)));
        if let Some(usb) = place.and_then(PlaceId::usb).filter(|_| is_unplugged) {
            self.controls.set_property(plugged(usb), false);
        }
        if let Some(usb) = scene.comes_late {
            self.controls.set_property(plugged(usb), true);
        }
        let Some(window) = app.window() else {
            return;
        };
        window.refresh();
        window.show_content();
        if scene.has_leftover
            && let Some((_, name)) = entry
        {
            window.tell(Notice::Removed(Removed {
                bytes: if place == Some(PlaceId::Stick) {
                    256 * MIB
                } else {
                    1_024 * MIB
                },
                place: name,
            }));
        }
        if scene.run == Some(RunScene::Closing) {
            window.close();
        }
    }

    /// The computer is as the controls say.
    fn set_root(&self) -> Hardware {
        let hardware = Hardware {
            computer: self.controls.target().computer,
            plugged_in: Usb::ALL
                .into_iter()
                .filter(|usb| self.controls.property::<bool>(plugged(*usb)))
                .collect(),
            needs_restart: self.controls.needs_restart(),
            on_battery: self.controls.battery(),
        };
        *self.root.lock().unwrap_or_else(PoisonError::into_inner) = hardware.root();
        hardware
    }

    fn change_computer(&self) {
        let hardware = self.set_root();
        // The test of a drive that is gone fails.
        let place = self.controls.target().place;
        if place.is_some_and(|place| hardware.lacks(place))
            && let Some(player) = self.player.borrow_mut().as_mut()
        {
            player.fail(Failure::Unplugged);
        }
        if let Some(app) = self.app.upgrade() {
            app.look_now();
        }
    }

    /// The run goes on in the conditions of the controls.
    fn change_conditions(self: &Rc<Self>) {
        let goes_on = self.player.borrow().as_ref().is_some_and(Player::goes_on);
        let (Some(place), true) = (self.controls.target().place, goes_on) else {
            return;
        };
        let generation = self.generation.get();
        let evidence = self.evidence();
        let stage = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let Ok(run) = gio::spawn_blocking(move || quick_test(place, evidence)).await else {
                tracing::error!("Making the run of the demo panicked");
                return;
            };
            if let Some(stage) = stage.upgrade()
                && stage.is_current(generation)
                && let Some(run) = run
                && let Some(player) = stage.player.borrow_mut().as_mut()
            {
                player.go_on_as(run);
            }
        });
    }

    /// Gives the window its size, its style, its direction and its text.
    fn dress(&self) {
        let is_dark = self.controls.style() == "dark";
        adw::StyleManager::default().set_color_scheme(if is_dark {
            adw::ColorScheme::ForceDark
        } else {
            adw::ColorScheme::ForceLight
        });
        gtk::Widget::set_default_direction(if self.controls.right_to_left() {
            gtk::TextDirection::Rtl
        } else {
            gtk::TextDirection::Ltr
        });
        if let Some(settings) = gtk::Settings::default() {
            settings.set_gtk_xft_dpi(if self.controls.large_text() {
                LARGE_TEXT
            } else {
                TEXT
            });
        }
        if let Some(window) = self.app.upgrade().and_then(|app| app.window()) {
            let (width, height) = if self.controls.narrow() { NARROW } else { WIDE };
            window.set_default_size(width, height);
        }
    }

    /// Lets the time of the run go on.
    fn tick(&self) {
        let speed = self.controls.speed();
        let has_ended = self.player.borrow_mut().as_mut().is_some_and(|player| {
            let was_over = player.is_over();
            if !was_over {
                player.advance(TICK * speed);
            }
            !was_over && player.is_over()
        });
        if has_ended && let Some(app) = self.app.upgrade() {
            app.test_returned();
        }
    }

    /// Ends the running test with the failure `id` of the controls.
    fn fail(&self, id: &str) {
        let usb = self.controls.target().place.and_then(PlaceId::usb);
        let failure = match id {
            // Only a USB drive can be unplugged.
            "unplugged" if usb.is_some() => Failure::Unplugged,
            "full" => Failure::Full,
            "read-only" => Failure::ReadOnly,
            "read-error" => Failure::ReadError,
            "write-error" => Failure::WriteError,
            _ => return,
        };
        if failure == Failure::Unplugged {
            // The drive goes, and with it the test.
            let goes_on = self.player.borrow().as_ref().is_some_and(Player::goes_on);
            if let Some(usb) = usb.filter(|_| goes_on) {
                self.controls.set_property(plugged(usb), false);
            }
        } else if let Some(player) = self.player.borrow_mut().as_mut() {
            player.fail(failure);
        }
    }
}

/// The run of a quick test in `place`, at its start. It reads the computer that is made up, and is slow
/// enough for a thread of its own.
pub(super) fn quick_test(place: PlaceId, evidence: Evidence) -> Option<Player> {
    let test = Test {
        kind: Kind::Quick(Quick::default()),
        limit: None,
    };
    Ground::of(&Hardware::new(place.computer()).root()).run(place, test, evidence, AS_USUAL)
}

/// Brings `player` to where `run` stands.
pub(super) fn begin(run: &RunScene, player: &mut Player) {
    match run {
        RunScene::WritingFile => {
            player.go_to_step(0, |round, action| {
                round == 3 && matches!(action, Action::WriteFile { .. })
            });
        }
        RunScene::Running => player.go_to(47),
        RunScene::Stopping => {
            player.go_to(55);
            player.stop();
        }
        RunScene::Closing => player.go_to(40),
        RunScene::Finished => player.finish(),
        RunScene::Stopped => {
            player.go_to_step(50, |_, action| matches!(action, Action::Run(_)));
            player.stop();
            player.finish();
        }
        RunScene::Failed(failure, percent) => {
            player.go_to(*percent);
            player.fail(failure.clone());
            player.finish();
        }
        RunScene::NotStarted => {}
    }
}
