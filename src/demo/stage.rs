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
    cell::{Cell, OnceCell, RefCell},
    io,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use adw::prelude::*;
use bench::{
    event::Failure,
    file::RunId,
    runner::StartError,
    schedule::{Action, Refusal},
    test::{Kind, MIB, Quick, SustainedWrite, Test},
};
use gtk::{gio, glib};
use machine::Root;

use super::{
    Session,
    capture::{
        self, Runner,
        manifest::{Shot, ShotSet, Style, Width},
    },
    controls::{Controls, plugged},
    hardware::{Computer, FOLDER, Hardware, Load, PlaceId, Usb},
    player::Player,
    scene::{Before, MenuDialog, Page, RunScene, Scene, State, Target},
    script::{AS_USUAL, Evidence, FIO},
    seed::{Ground, Seeder, TICK, compared, selected},
};
use crate::{
    application::Application,
    conditions::ConditionsWorker,
    place_entry::PlaceEntry,
    places_worker::{PlacesWorker, Timing},
    settings::QuickView,
    shell::{Notice, Pick, Removed},
    start_view::Setup,
    window::{ImageStyle, Window},
    write_limit::WriteLimit,
};

/// How long "Looking for Drives" is shown.
const LOOKING: Duration = Duration::from_millis(2_600);
/// Shorter than for real drives: a computer that is made up has settled at once.
const TIMING: Timing = Timing {
    quiet: Duration::from_millis(20),
    settle: Duration::from_millis(100),
};
/// How long the computer is watched between two looks: what other programs do shows at once.
const WATCHED: Duration = Duration::from_millis(200);
/// GNOME's size of the text, in 1024ths of a dot per inch, and that of "Large Text".
const TEXT: i32 = 96 * 1024;
const LARGE_TEXT: i32 = 120 * 1024;

/// The limits of a very large write on the drive of `entry`: 10 minutes, and 15 % of it.
fn large_write(entry: &PlaceEntry) -> Option<WriteLimit> {
    let size = *entry.storage.drive()?.size.value()?;
    let limit = WriteLimit {
        minutes: 10,
        bytes: size / 100 * 15,
    };
    Some(limit.rounded())
}

/// The demo while the application runs.
#[derive(Debug)]
pub(crate) struct Stage {
    app: glib::WeakRef<Application>,
    session: Session,
    controls: Controls,
    /// The computer that the places are read from.
    root: Arc<Mutex<Root>>,
    /// The same computer, for what other programs do to it.
    hardware: Arc<Mutex<Hardware>>,
    /// The run that is played.
    player: RefCell<Option<Player>>,
    /// The test of that run, and whether it was asked to stop before it was made.
    test: Cell<Test>,
    /// Where it is.
    tested: Cell<Option<PlaceId>>,
    is_stopping: Cell<bool>,
    /// Counts the states that were put up, so that what an earlier one still does ends.
    generation: Cell<u64>,
    /// The state that was put up last, also while it is not up yet.
    chosen: Cell<State>,
    /// Whether the controls are changed by the state that is put up, and not by the user.
    is_putting_up: Cell<bool>,
    seeder: Arc<Seeder>,
    /// The state that is up, with what it is shown on; none while it is being put up.
    shown: Cell<Option<(State, Target)>>,
    /// The capture, if the demo is for one.
    runner: OnceCell<Rc<Runner>>,
}

/// A run that was made for a state.
#[derive(Debug)]
struct Made {
    /// With the limits that its dialog offers.
    test: Test,
    /// At its start.
    player: Player,
    /// Its record, if the state shows how it has ended.
    record: Option<RunId>,
}

/// The record that was `written`, if it was.
fn added(written: io::Result<Option<RunId>>) -> Option<RunId> {
    written.unwrap_or_else(|error| {
        tracing::error!("The run of the demo is not recorded: {error}");
        None
    })
}

/// What a control was changed to.
#[derive(Clone, Copy, Debug)]
enum Choice {
    State(State),
    /// The item of "Drive".
    Target(Target),
    /// What the computer has.
    Computer,
    /// What other programs and the memory do.
    Conditions,
    /// The window's own look.
    Look,
}

impl Stage {
    /// The demo of `session` in `app`, which is starting.
    pub(crate) fn start(app: &Application, session: Session) -> Rc<Self> {
        let controls = Controls::new(session.args());
        let stage = Rc::new(Self {
            app: app.downgrade(),
            root: Arc::new(Mutex::new(Hardware::new(Computer::default()).root())),
            hardware: Arc::new(Mutex::new(Hardware::new(Computer::default()))),
            session,
            controls,
            player: RefCell::default(),
            test: Cell::new(usual_test()),
            tested: Cell::default(),
            is_stopping: Cell::default(),
            generation: Cell::default(),
            chosen: Cell::default(),
            is_putting_up: Cell::default(),
            seeder: Arc::default(),
            shown: Cell::default(),
            runner: OnceCell::new(),
        });
        if stage.session.capture().is_some() {
            capture::pin_look();
        }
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

    /// Does what a control that was changed says. That is after the change was told and not while it is: what
    /// is changed then is told only at the end, when nobody knows any more who changed it.
    fn follow_controls(self: &Rc<Self>) {
        let on = |properties: &[&str], choice: fn(&Controls) -> Choice| {
            for property in properties {
                let stage = Rc::downgrade(self);
                self.controls
                    .connect_notify_local(Some(property), move |controls, _| {
                        let choice = choice(controls);
                        let Some(stage) =
                            stage.upgrade().filter(|stage| !stage.is_putting_up.get())
                        else {
                            return;
                        };
                        let stage = Rc::downgrade(&stage);
                        glib::spawn_future_local(async move {
                            if let Some(stage) = stage.upgrade() {
                                stage.follow(choice);
                            }
                        });
                    });
            }
        };
        on(&["state"], |controls| Choice::State(controls.state_value()));
        on(&["place"], |controls| Choice::Target(controls.target()));
        on(
            &[
                "plugged-c",
                "plugged-d",
                "plugged-e",
                "plugged-g",
                "needs-restart",
                "battery",
            ],
            |_| Choice::Computer,
        );
        on(&["shared", "processor", "memory"], |_| Choice::Conditions);
        on(&["narrow", "right-to-left", "large-text", "style"], |_| {
            Choice::Look
        });
    }

    /// Does what was chosen.
    fn follow(self: &Rc<Self>, choice: Choice) {
        match choice {
            Choice::State(state) => {
                self.choose(state, self.controls.target());
            }
            // A state that is of another drive goes back to one of the start.
            Choice::Target(target) => self.choose(self.chosen.get().on(target), target),
            Choice::Computer => self.change_computer(),
            Choice::Conditions => self.change_conditions(),
            Choice::Look => self.dress(),
        }
    }

    /// Puts `state` up on `target`, or on the place it needs.
    fn choose(self: &Rc<Self>, state: State, target: Target) {
        self.is_putting_up.set(true);
        self.controls.set_target(target);
        self.controls.set_state(state.id());
        self.is_putting_up.set(false);
        self.put_up();
    }

    /// Puts the application into the state of the controls.
    fn put_up(self: &Rc<Self>) {
        let generation = self.generation.get() + 1;
        self.generation.set(generation);
        self.shown.set(None);
        let Some(app) = self.app.upgrade() else {
            return;
        };
        self.player.take();
        app.forget_places();

        let chosen = self.controls.state_value();
        self.chosen.set(chosen);
        let scene = chosen.scene(self.controls.target());
        self.test.set(scene.test);
        self.is_putting_up.set(true);
        self.controls.set_target(scene.target);
        for usb in Usb::ALL {
            let is_plugged_in = scene.comes_late != Some(usb);
            self.controls.set_property(plugged(usb), is_plugged_in);
        }
        let has_warnings = chosen == State::Warnings;
        self.controls.set_shared(has_warnings);
        self.controls.set_processor(false);
        self.controls
            .set_battery(has_warnings && scene.target.computer == Computer::Laptop);
        self.controls.set_memory(scene.is_from_memory);
        self.controls.set_start_fails(false);
        self.is_putting_up.set(false);
        self.set_root();
        // Whatever the user has chosen meanwhile.
        let view = if matches!(chosen, State::Grid(_)) {
            QuickView::Grid
        } else {
            QuickView::Details
        };
        if let Err(error) = view.write(app.settings()) {
            tracing::error!("The view of the state cannot be chosen: {error}");
        }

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
        let made = self.prepare(&scene, generation).await;
        if !self.is_current(generation) {
            return;
        }
        let run = made.map(|made| {
            self.test.set(made.test);
            (made.player, made.record)
        });
        app.load_history().await;
        if !self.is_current(generation) {
            return;
        }
        self.dress();
        if scene.page == Page::Loading {
            self.has_shown(&scene);
            if self.session.capture().is_some() {
                // The picture is taken of it, so it stays.
                return;
            }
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
        self.watch(app);
        self.show(app, &scene, run);
        self.has_shown(&scene);
    }

    /// Lets `app` watch what other programs do on the computer of the demo.
    fn watch(&self, app: &Application) {
        let hardware = Arc::clone(&self.hardware);
        let machine = Box::new(move || {
            let mut hardware = hardware.lock().unwrap_or_else(PoisonError::into_inner);
            hardware.load.looks += 1;
            hardware.root()
        });
        match ConditionsWorker::start(machine, WATCHED) {
            Ok((worker, seen)) => app.follow_conditions(worker, seen),
            Err(error) => tracing::error!("The computer of the demo cannot be watched: {error}"),
        }
    }

    /// The computer that is made up, as it is now.
    pub(crate) fn root(&self) -> Root {
        self.root
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn is_on_battery(&self) -> bool {
        self.controls.battery()
    }

    /// Whether the user has the window before them.
    pub(crate) fn is_in_front(&self) -> bool {
        self.controls.front()
    }

    /// Plays `test` in `entry`, the place that is selected.
    pub(crate) fn start_test(self: &Rc<Self>, app: &Application, entry: PlaceEntry, test: Test) {
        let Some(id) = PlaceId::of(&entry).filter(|id| self.has(*id)) else {
            return;
        };
        self.test.set(test);
        self.tested.set(Some(id));
        self.play_test(app, entry, test);
        if self.controls.start_fails() {
            app.test_ended(Err(StartError::Refused(Refusal::FioMissing)));
            return;
        }
        let evidence = self.evidence();
        let generation = self.generation.get();
        let stage = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let run = gio::spawn_blocking(move || run_of(id, test, evidence)).await;
            let Some(stage) = stage.upgrade().filter(|stage| stage.is_current(generation)) else {
                return;
            };
            if let Ok(Some(mut player)) = run {
                if stage.is_stopping.get() {
                    player.stop();
                }
                stage.player.replace(Some(player));
            } else {
                tracing::error!("The run of the demo cannot be made");
                if let Some(app) = stage.app.upgrade() {
                    app.test_ended(Err(StartError::PlaceUnknown));
                }
            }
        });
    }

    /// Whether `place` is on the computer that is shown. A folder can be picked on every one.
    fn has(&self, place: PlaceId) -> bool {
        place == PlaceId::Folder || place.computer() == self.controls.target().computer
    }

    /// Tells `app` that `test` runs in `entry`. The run that is played stops when it is asked to.
    fn play_test(self: &Rc<Self>, app: &Application, entry: PlaceEntry, test: Test) {
        self.is_stopping.set(false);
        let stage = Rc::downgrade(self);
        app.test_started(
            entry,
            test,
            Box::new(move || {
                let Some(stage) = stage.upgrade() else {
                    return;
                };
                stage.is_stopping.set(true);
                if let Some(player) = stage.player.borrow_mut().as_mut() {
                    player.stop();
                }
            }),
        );
    }

    /// Seeds the history and makes the run, off the main thread.
    async fn prepare(&self, scene: &Scene, generation: u64) -> Option<Made> {
        let paths = self.session.paths();
        let (computer, history) = (scene.target.computer, scene.history);
        let maker = Arc::clone(&self.seeder);
        let run_at = scene.target.place.zip(scene.run.clone());
        let test = scene.test;
        let (evidence, manner) = (self.evidence(), scene.manner);
        let version = (!scene.lacks_fio_version).then_some(FIO);
        let made = gio::spawn_blocking(move || {
            let seeded = maker.seed(&paths, generation, computer, history);
            let run = run_at.and_then(|(place, run)| {
                let ground = Ground::of(&Hardware::with(place).root());
                let test = ground.asked(place, test)?;
                let player = ground.run_like(manner, place, test, evidence)?;
                let mut ending = player.clone();
                begin(&run, &mut ending);
                let record = ending
                    .is_over()
                    .then(|| added(maker.add(&paths, generation, (place, test), version, ending)))
                    .flatten();
                Some(Made {
                    test,
                    player,
                    record,
                })
            });
            (seeded, run)
        })
        .await;
        let Ok((seeded, run)) = made else {
            tracing::error!("Making the state of the demo panicked");
            return None;
        };
        if let Err(error) = seeded {
            tracing::error!("The history of the demo cannot be written: {error}");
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
    fn show(
        self: &Rc<Self>,
        app: &Application,
        scene: &Scene,
        run: Option<(Player, Option<RunId>)>,
    ) {
        let place = scene.target.place;
        let entry = app
            .shell()
            .seen()
            .entries
            .iter()
            .find(|entry| place.is_some_and(|place| place.is(entry)))
            .cloned();
        if let Some(entry) = &entry {
            app.shell_mut(|shell| shell.select(&entry.key));
        }
        if matches!(
            scene.page,
            Page::History
                | Page::Search(_)
                | Page::Select
                | Page::Result
                | Page::Compare(_)
                | Page::ShareNewest(_)
        ) {
            app.shell_mut(crate::shell::Shell::show_history);
        }
        if let (Some(run), Some((player, record)), Some(entry)) = (&scene.run, run, &entry) {
            self.tested.set(place);
            self.show_run(app, run, player, entry.clone());
            if self.player.borrow().as_ref().is_some_and(Player::is_over) {
                app.test_finished(record);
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
        match scene.page {
            Page::Search(text) => window.search_history(text),
            Page::Select => window.select_results(selected(scene.target.computer)),
            Page::Place
            | Page::Loading
            | Page::Unplugged
            | Page::History
            | Page::Result
            | Page::Compare(_)
            | Page::ShareTest(_)
            | Page::ShareNewest(_)
            | Page::Before(_)
            | Page::Menu(_) => {}
        }
        window.refresh();
        if self.chosen.get() == State::Window {
            window.show_sidebar();
        } else {
            window.show_content();
        }
        if scene.has_leftover
            && let Some(entry) = &entry
        {
            window.tell(Notice::Removed(Removed {
                bytes: if place == Some(PlaceId::Stick) {
                    256 * MIB
                } else {
                    1_024 * MIB
                },
                place: entry.name.clone(),
            }));
        }
        if scene.run == Some(RunScene::Closing) {
            window.close();
        }
        open_dialog(app, window, scene.page, entry.as_ref());
    }

    /// Puts `player`, a run in `entry`, up as far as `run` says.
    fn show_run(
        self: &Rc<Self>,
        app: &Application,
        run: &RunScene,
        mut player: Player,
        entry: PlaceEntry,
    ) {
        self.play_test(app, entry, self.test.get());
        if *run == RunScene::NotStarted {
            app.test_ended(Err(StartError::Refused(Refusal::FioMissing)));
            return;
        }
        begin(run, &mut player);
        app.test_told(&player.news());
        self.player.replace(Some(player));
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
            has_scratch: self.controls.target().place == Some(PlaceId::Scratch),
            load: Load {
                drives: self.controls.shared(),
                processor: self.controls.processor(),
                looks: 0,
            },
        };
        *self.root.lock().unwrap_or_else(PoisonError::into_inner) = hardware.root();
        *self.hardware.lock().unwrap_or_else(PoisonError::into_inner) = hardware.clone();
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
        self.set_root();
        let goes_on = self.player.borrow().as_ref().is_some_and(Player::goes_on);
        let (Some(place), true) = (self.controls.target().place, goes_on) else {
            return;
        };
        let generation = self.generation.get();
        let (test, evidence) = (self.test.get(), self.evidence());
        let stage = Rc::downgrade(self);
        glib::spawn_future_local(async move {
            let Ok(run) = gio::spawn_blocking(move || run_of(place, test, evidence)).await else {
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
        let is_dark = self.controls.style() == Style::Dark.id();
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
            let is_listing = self
                .session
                .capture()
                .is_some_and(|capture| matches!(capture.set, ShotSet::Store(_)));
            let size = if self.controls.narrow() {
                Width::Narrow
            } else if is_listing {
                Width::Listing
            } else {
                Width::Wide
            };
            let (width, height) = size.size();
            window.set_default_size(width, height);
        }
    }

    /// The state that is up, and what it is shown on.
    pub(super) const fn shown(&self) -> Option<(State, Target)> {
        self.shown.get()
    }

    /// `scene` of the state that was chosen is up.
    fn has_shown(&self, scene: &Scene) {
        self.shown.set(Some((self.chosen.get(), scene.target)));
    }

    /// The window is on the screen: a capture can start.
    pub(crate) fn window_is_up(self: &Rc<Self>, app: &Application, window: &Window) {
        if let Some(capture) = self.session.capture() {
            self.runner
                .get_or_init(|| Runner::start(capture, self, app, window));
        }
    }

    /// The application ends, and the files of the demo go with it.
    pub(crate) fn end(&self) {
        self.seeder.end();
        self.session.remove();
    }

    /// Whether there are pictures to take, and not every one was.
    pub(crate) fn has_failed_capture(&self) -> bool {
        self.session.capture().is_some()
            && !self.runner.get().is_some_and(|runner| runner.is_done())
    }

    /// Puts up what `shot` is a picture of, as the controls would.
    pub(super) fn put_up_shot(self: &Rc<Self>, shot: Shot) {
        self.is_putting_up.set(true);
        self.controls.set_style(shot.style.id());
        self.controls.set_narrow(shot.width == Width::Narrow);
        self.is_putting_up.set(false);
        // Its toast would be gone before the last picture.
        let stays = shot.state != State::Leftover;
        if stays && self.shown() == Some((shot.state, shot.target())) {
            self.dress();
        } else {
            self.choose(shot.state, shot.target());
        }
    }

    /// Lets the time of the run go on, but for a capture, whose pictures are of one moment.
    fn tick(self: &Rc<Self>) {
        if self.session.capture().is_some() {
            return;
        }
        let speed = self.controls.speed();
        let played = self.player.borrow_mut().as_mut().and_then(|player| {
            if player.is_over() {
                return None;
            }
            player.advance(TICK * speed);
            Some((player.news(), player.is_over()))
        });
        let (Some((news, has_ended)), Some(app)) = (played, self.app.upgrade()) else {
            return;
        };
        if !news.is_empty() {
            app.test_told(&news);
        }
        if has_ended {
            glib::spawn_future_local(Rc::clone(self).end_run(app));
        }
    }

    /// Records the run that has ended, and tells `app` so.
    async fn end_run(self: Rc<Self>, app: Application) {
        let played = self.player.borrow().clone();
        let generation = self.generation.get();
        let (paths, seeder) = (self.session.paths(), Arc::clone(&self.seeder));
        let test = self.test.get();
        let record = match self.tested.get().zip(played) {
            Some((place, played)) => gio::spawn_blocking(move || {
                added(seeder.add(&paths, generation, (place, test), Some(FIO), played))
            })
            .await
            .unwrap_or_default(),
            None => None,
        };
        if self.is_current(generation) {
            app.test_finished(record);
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

/// Opens the dialog of `page` in `window`, if it has one. `entry` is the place that is selected.
fn open_dialog(app: &Application, window: Window, page: Page, entry: Option<&PlaceEntry>) {
    match page {
        Page::Result => {
            if let Some(first) = app.newest_quick() {
                glib::spawn_future_local(async move { window.show_result(first).await });
            }
        }
        Page::Compare(comparison) => {
            let (ids, direction) = compared(comparison);
            glib::spawn_future_local(async move {
                window.compare_results(ids).await;
                window.show_compared(direction);
            });
        }
        Page::ShareTest(part) => {
            if let Some(id) = app.record_to_share() {
                glib::spawn_future_local(async move {
                    window.share(id).await;
                    if let Some(dialog) = window.share_dialog() {
                        dialog.open_part(part);
                    }
                });
            }
        }
        Page::ShareNewest(kind) => {
            if let Some(id) = entry.and_then(|entry| app.newest_on_drive(entry, kind)) {
                glib::spawn_future_local(async move {
                    window.share(id).await;
                    if matches!(kind, Kind::SustainedWrite(_))
                        && let Some(dialog) = window.share_dialog()
                    {
                        dialog.show_style(ImageStyle::Dark);
                    }
                });
            }
        }
        Page::Before(before) => window.open_start(match before {
            Before::BlockSizes => Setup::BlockSizes,
            Before::SustainedWrite => Setup::SustainedWrite(None),
            Before::LargeWrite => Setup::SustainedWrite(entry.and_then(large_write)),
        }),
        Page::Menu(dialog) => {
            let item = match dialog {
                MenuDialog::Preferences => "win.preferences",
                MenuDialog::Report => "win.support-report",
                MenuDialog::Shortcuts => "win.shortcuts",
                MenuDialog::About => "win.about",
            };
            if let Err(error) = WidgetExt::activate_action(&window, item, None) {
                tracing::error!("The menu has no such item: {error}");
            }
        }
        Page::Place
        | Page::Loading
        | Page::Unplugged
        | Page::History
        | Page::Search(_)
        | Page::Select => {}
    }
}

/// The quick test with its usual settings.
pub(super) fn usual_test() -> Test {
    Test {
        kind: Kind::Quick(Quick::default()),
        limit: None,
    }
}

/// The sustained write with its usual limits.
pub(super) fn sustained_write() -> Test {
    Test {
        kind: Kind::SustainedWrite(SustainedWrite::default()),
        limit: None,
    }
}

/// The run of `test` in `place`, at its start. It reads the computer that is made up, and is slow
/// enough for a thread of its own.
pub(super) fn run_of(place: PlaceId, test: Test, evidence: Evidence) -> Option<Player> {
    Ground::of(&Hardware::with(place).root()).run(place, test, evidence, AS_USUAL)
}

/// Brings `player` to where `run` stands.
pub(super) fn begin(run: &RunScene, player: &mut Player) {
    match run {
        RunScene::WritingFile => {
            player.go_to_step(0, |round, action| {
                round == 3 && matches!(action, Action::WriteFile { .. })
            });
        }
        RunScene::Running(percent) => {
            player.go_to(*percent);
            player.go_to_live();
        }
        RunScene::Stopping => {
            player.go_to(55);
            player.stop();
        }
        RunScene::Closing => {
            player.go_to(40);
            player.go_to_live();
        }
        RunScene::Finished => player.finish(),
        RunScene::Stopped => {
            player.go_to_step(50, |_, action| matches!(action, Action::Run(_)));
            player.stop();
            player.finish();
        }
        RunScene::StoppedAt(percent) => {
            player.go_to(*percent);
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

#[cfg(test)]
mod check;
