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

//! The check of the application itself on its window. First with a fio that is not there, on this computer:
//! a test that cannot begin says why on the page. Then with one that follows a script
//! (`bench/tests/testdata/fake-fio.sh`), on a computer that is made up but for a real folder that stands for
//! its USB stick: a test that is stopped, whose drive is unplugged, and whose window is closed. Nothing is
//! written but the files of the application in a directory of the check, and test files without contents.
//! `scripts/demo-check.sh` (`make demo-check`) runs each of them on its own, and `cargo test` leaves them out.

use std::{
    env,
    fs::{self, File},
    os::unix::fs::symlink,
    path::{Path, PathBuf},
    time::Duration,
};

use adw::prelude::*;
use bench::{
    file::{Progress, WriteError, Written},
    fio::Fio,
    record::Runs,
    runner::{StartError, Stop},
    state::{RunState, Value},
    test::{Amount, Kind, MIB, SustainedWrite},
};
use gtk::{gio, glib};
use machine::{Reading, Root, places::PlaceIdentity, synthetic::Machine};

mod graph;
mod settings;
mod write;

use super::{KEEP, STOP, Window, start_dialog::StartDialog};
use crate::{
    application::Application,
    cli::{Options, start_on},
    paths::Paths,
    place_entry::{PlaceEntry, PlaceKey, Reach},
    run_worker::Bench,
    shell::{Busy, Seen},
    test_machine::{computer_on, plug_in_at},
    words::{
        format::speed,
        run::{fio_missing, not_started},
    },
};

const PATIENCE: Duration = Duration::from_secs(20);

/// Lets the application run until `condition` holds.
fn until(what: &str, condition: impl Fn() -> bool) {
    until_within(PATIENCE, what, condition);
}

/// The same for what takes longer.
fn until_within(patience: Duration, what: &str, condition: impl Fn() -> bool) {
    let context = glib::MainContext::default();
    let start = glib::monotonic_time();
    let pulse = glib::timeout_add_local(Duration::from_millis(10), || glib::ControlFlow::Continue);
    while !condition() {
        let waited = u64::try_from(glib::monotonic_time() - start).unwrap_or_default();
        assert!(Duration::from_micros(waited) < patience, "never: {what}");
        context.iteration(true);
    }
    pulse.remove();
}

fn register_resources() {
    let resources = env::var_os("PODOKES_TEST_RESOURCES").expect("the resource bundle is named");
    gio::resources_register(&gio::Resource::load(resources).expect("the bundle loads"));
}

fn open(app: &Application) -> Window {
    app.register(None::<&gio::Cancellable>)
        .expect("the application registers");
    let window = Window::new(app);
    window.present();
    window
}

fn says(window: &Window, text: &str) -> bool {
    let shown = window.shown();
    shown.content.iter().any(|label| label.contains(text))
}

fn act(window: &Window, action: &str) {
    WidgetExt::activate_action(window, action, None).expect("the action");
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_test_that_cannot_begin_says_why() {
    register_resources();
    // The home of the check may be in memory, which is no place for a test.
    let directory =
        tempfile::tempdir_in(concat!(env!("CARGO_MANIFEST_DIR"), "/target")).expect("a directory");
    let data = directory.path().join("data");
    fs::create_dir(&data).expect("the directory of the data");
    let paths = Paths {
        own_storage: data.clone(),
        data,
        state: directory.path().join("state"),
    };
    let bench = Bench {
        fio: Fio {
            program: "/nowhere/fio".into(),
            guard: "/nowhere/guard".into(),
        },
        ..Bench::live()
    };
    let app = Application::with_bench(paths, bench);
    let window = open(&app);
    until("a place that can be tested", || {
        says(&window, "The quick test measures four ways of working")
    });

    act(&window, "win.start-test");
    assert!(app.is_testing(), "the test is started");
    assert!(says(&window, "Preparing the test."));
    until("the end of the test", || !app.is_testing());
    let is_flatpak = app.shell().seen().is_flatpak;
    assert!(
        says(&window, &fio_missing(is_flatpak)),
        "{:?}",
        window.shown()
    );
    assert!(says(&window, "The Test Could Not Start"));
    assert!(app.can_run_again());
    act(&window, "win.leave-test");
    // It can be tried again, and the results are what they were.
    assert!(app.place_view().is_some_and(|view| view.can_start));
    assert_eq!(app.results(), 0);
    window.destroy();
}

/// How a job of the made-up fio goes: it moves 300 MiB in 3 s, and the drive counts it.
const WORK: &str = "work 314572800 3000; exit";

/// The computer that is made up, with the application on it and the page of its stick open.
struct Bed {
    app: Application,
    window: Window,
    paths: Paths,
    directory: tempfile::TempDir,
}

/// Makes the file as long as it has to be: what is in it does not matter here.
#[expect(
    clippy::unnecessary_wraps,
    reason = "it stands for a writer that can fail"
)]
fn whole_file(file: &File, progress: &Progress) -> Result<Written, WriteError> {
    file.set_len(progress.size()).expect("a file");
    progress.add(progress.size());
    Ok(Written {
        bytes: progress.written(),
        is_complete: true,
    })
}

impl Bed {
    /// With a fio that runs `script` for each job. There it can wait until the file `release` is made.
    fn new(script: &str) -> Self {
        Self::with_drain(script, gio::Settings::sync)
    }

    /// The same, where `drain` waits for the settings.
    fn with_drain(script: &str, drain: fn()) -> Self {
        register_resources();
        let directory = tempfile::tempdir().expect("a directory");
        let path = |name: &str| directory.path().join(name);
        for name in ["computer", "KINGSTON", "fio", "data"] {
            fs::create_dir(path(name)).expect("a folder");
        }
        let paths = Paths {
            data: path("data"),
            state: path("state"),
            own_storage: "/home/alex/podokes".into(),
        };
        let stick = path("KINGSTON");
        let stick = stick.to_str().expect("a path");
        let id = Root::live("/").mount_id_of(stick).expect("its mount");
        // It is the second one.
        let mut machine = Machine::new();
        machine.number_mounts_after(id - 2);
        let mut machine = computer_on(machine, &paths.own_storage);
        let without = machine.mount_table();
        plug_in_at(&mut machine, stick);
        machine.moved(2, 0, 0);
        let base = path("computer");
        let root = machine.build_in(&base).expect("the computer");

        let fio = path("fio");
        let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("bench/tests/testdata/fake-fio.sh");
        symlink(fake, fio.join("fio")).expect("fio");
        symlink(base.join("sys/block/sdc/stat"), fio.join("stat")).expect("the counters");
        fs::write(fio.join("version"), "fio-3.43\n").expect("the version");
        // What the kernel says once the stick is gone, for a script that unplugs it.
        fs::write(fio.join("without"), without).expect("the mounts");
        symlink(base.join("proc/self/mountinfo"), fio.join("mounts")).expect("the mounts");
        symlink(base.join("sys/block"), fio.join("block")).expect("the drives");
        fs::write(fio.join("script"), script).expect("the script");

        let bench = Bench {
            root,
            fio: Fio {
                program: fio.join("fio"),
                guard: env::var_os("PODOKES_TEST_GUARD")
                    .expect("the guard of fio is named")
                    .into(),
            },
            writer: whole_file,
            drain,
        };
        let app = Application::with_bench(paths.clone(), bench);
        let window = open(&app);
        let bed = Self {
            app,
            window,
            paths,
            directory,
        };
        until("the places", || bed.key("KINGSTON").is_some());
        bed.show_stick();
        bed
    }

    /// Opens the page of the stick.
    fn show_stick(&self) {
        let stick = self.key("KINGSTON").expect("the stick");
        assert!(self.app.shell_mut(|shell| shell.select(&stick)));
        self.window.refresh();
        assert!(says(&self.window, "Start Quick Test"));
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }

    fn key(&self, name: &str) -> Option<crate::place_entry::PlaceKey> {
        let shell = self.app.shell();
        let mut entries = shell.seen().entries.iter();
        entries
            .find(|entry| entry.name == name)
            .map(|entry| entry.key.clone())
    }

    /// The jobs that were started.
    fn jobs(&self) -> usize {
        fs::read_to_string(self.path("fio/calls")).map_or(0, |calls| calls.lines().count())
    }

    /// Lets the scripts that wait go on.
    fn release(&self) {
        fs::write(self.path("fio/release"), "").expect("the file");
    }

    /// Whether nothing of a test is in the place.
    fn is_clean(&self) -> bool {
        let mut left = fs::read_dir(self.path("KINGSTON")).expect("the place");
        left.next().is_none()
    }

    /// The answers of the question of closing, while it is open.
    fn answer(&self, response: &str) {
        let dialog = self.window.visible_dialog().expect("the question");
        let alert: adw::AlertDialog = dialog.downcast().expect("an alert");
        alert.emit_by_name::<()>("response", &[&response]);
        alert.force_close();
    }

    fn dialogs(&self) -> usize {
        usize::from(self.window.has_dialog())
    }

    /// The values that the page has now.
    fn values(&self) -> Vec<Value> {
        self.app.test_state().expect("a test").values
    }

    /// How many measurements they are of.
    fn repeats(&self) -> usize {
        self.values().iter().map(|value| value.repeats.len()).sum()
    }

    /// Starts block sizes from their dialog.
    fn start_block_sizes(&self) {
        act(&self.window, "win.block-sizes");
        until("the dialog", || asks_before_block_sizes(&self.window));
        act(&self.window, "win.begin-test");
        assert!(self.app.is_testing());
    }

    /// The runs that are kept in the history.
    fn kept(&self) -> Vec<RunState> {
        let entries = Runs::new(&self.paths.data).list().expect("the records");
        entries
            .into_iter()
            .map(|entry| entry.loaded.expect("a whole record").state)
            .collect()
    }

    /// The values of each.
    fn records(&self) -> Vec<Vec<Value>> {
        self.kept().into_iter().map(|run| run.values).collect()
    }

    /// Whether the window has left its size to the settings, as it does when it closes.
    fn has_saved(&self) -> bool {
        self.app.settings().int("window-width") == NEW_WIDTH
    }
}

/// A width that no setting has.
const NEW_WIDTH: i32 = 933;

/// Runs one job of the fio until it is asked to stop, and holds the stop up until it is released. The jobs before
/// are `done`.
fn held_after(done: usize) -> String {
    format!(
        "[[ $(wc -l <\"$here/calls\") -le {done} ]] && {{ {WORK}; }}
trap 'until [[ -e $here/release ]]; do sleep 0.01; done; exit 128' TERM
: >\"$here/ready\"
hang"
    )
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_stop_ends_the_test_and_can_be_followed_by_the_question_of_closing() {
    let bed = Bed::new(&held_after(2));
    act(&bed.window, "win.start-test");
    until("a job that goes on", || bed.path("fio/ready").exists());
    until("two values", || bed.values().len() == 2);
    act(&bed.window, "win.stop-test");
    assert!(says(
        &bed.window,
        "Stopping. The values measured so far are kept."
    ));
    // Closing while it stops asks as while it runs, and an answer that keeps testing keeps the window.
    bed.window.close();
    until("the question", || bed.window.has_dialog());
    bed.answer(KEEP);
    until("the answer", || !bed.window.has_dialog());
    assert!(bed.app.is_testing(), "the worker is held");
    bed.release();
    until("the end of the test", || !bed.app.is_testing());
    assert!(bed.window.is_visible(), "the window stays open");
    assert!(says(&bed.window, "Stopped in Round 1 of 5"));
    assert!(bed.is_clean());
    until("the result in the history", || bed.app.results() == 1);
    assert_eq!(bed.records(), [bed.values()]);
    act(&bed.window, "win.leave-test");
    assert!(says(&bed.window, "Start Quick Test"));
    // The next close is one without a question.
    bed.window.close();
    until("the window closed", || bed.app.window().is_none());
}

/// The drive goes while a job runs: fio reports an error of the drive, and the drive is gone from the computer.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_test_ends_with_its_drive() {
    let bed = Bed::new(&format!(
        "[[ $(wc -l <\"$here/calls\") -le 3 ]] && {{ {WORK}; }}
cat \"$here/without\" >\"$here/mounts\"
rm \"$here/block/sdc\"
answer 0 0 5
exit 1"
    ));
    act(&bed.window, "win.start-test");
    until("the end of the test", || !bed.app.is_testing());
    assert_eq!(bed.jobs(), 4);
    assert!(says(&bed.window, "The Drive Was Unplugged"));
    assert!(says(&bed.window, "is removed when it is back"));
    until("the place off the sidebar", || {
        bed.key("KINGSTON").is_none()
    });
    assert!(
        says(&bed.window, "The Drive Was Unplugged"),
        "the test is still shown"
    );
    until("the result in the history", || bed.app.results() == 1);
    assert_eq!(bed.records(), [bed.values()]);
    assert_eq!(bed.values().len(), 3);
    act(&bed.window, "win.leave-test");
    assert!(says(&bed.window, "is no longer connected."));
    bed.window.destroy();
}

/// `podokes run` of this build has the same files, and what it wrote is a result like any other.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_history_lists_what_podokes_run_wrote() {
    let bed = Bed::new(WORK);
    act(&bed.window, "win.history");
    assert!(says(&bed.window, "No Results Yet"));
    let stick = bed.path("KINGSTON").display().to_string();
    let arguments = ["quick", "--place", &stick, "--rounds", "1"].map(str::to_owned);
    let options = Options::parse(&arguments).expect("the options");
    let bench = bed.app.bench();
    let status = start_on(bench, &bed.paths, &options, &Stop::new(), ()).expect("a test");
    assert_eq!(status, 0);
    let written = bed.records();
    assert_eq!((written.len(), written[0].len()), (1, 8));

    assert_eq!(bed.app.results(), 0, "nothing has told the window");
    act(&bed.window, "win.history");
    until("the result in the list", || {
        says(&bed.window, "1 result, newest first")
    });
    assert!(says(&bed.window, "DataTraveler 2.0"));
    assert_eq!(bed.window.listed(), 1);
    bed.window.press_listed(0);
    let has = |text: &str| {
        let shown = bed.window.shown().dialog;
        shown.iter().any(|label| label == text)
    };
    until("the result", || has("Quick Test Finished"));
    for value in &written[0] {
        let median = value.summary().expect("a value").median;
        assert!(has(&speed(median)), "{median}");
    }
    bed.window.drop_result();
    until("the dialog closed", || !bed.window.has_dialog());

    // One that is gone since is told, and off the list.
    fs::remove_dir_all(bed.paths.runs()).expect("the records are gone");
    bed.window.press_listed(0);
    until("the list without it", || bed.app.results() == 0);
    assert!(!bed.window.has_dialog());
    let toasts = bed.window.shown().toasts;
    assert!(toasts.contains(&"This result can no longer be read".to_owned()));
    assert!(says(&bed.window, "No Results Yet"));
    bed.window.destroy();
}

fn start_quick_test(bed: &Bed) {
    act(&bed.window, "win.start-test");
}

/// "Stop and Close" while a job runs, or while it is stopping already, with the worker held up: the window stays until
/// it has returned. The test is the one that `start` starts.
fn stop_and_close(start: impl Fn(&Bed), done: usize, is_stopping: bool) -> Bed {
    let bed = Bed::new(&held_after(done));
    bed.window.set_default_size(NEW_WIDTH, 700);
    start(&bed);
    until("a job that goes on", || bed.path("fio/ready").exists());
    until("the values before it", || bed.repeats() == done);
    if is_stopping {
        act(&bed.window, "win.stop-test");
        assert!(says(&bed.window, "Stopping. The values"));
    }
    bed.window.close();
    until("the question", || bed.window.has_dialog());
    bed.answer(STOP);
    until("the answer", || !bed.window.has_dialog());
    assert!(says(&bed.window, "Stopping"));
    // Once more, by the button and by the shortcut: the question was answered.
    bed.window.close();
    act(&bed.window, "win.close");
    let start = glib::monotonic_time();
    until("half a second", || {
        assert_eq!(bed.dialogs(), 0, "the question is asked once");
        assert!(bed.app.is_testing() && bed.window.is_visible(), "it waits");
        assert!(!bed.has_saved(), "the size is saved at the end");
        glib::monotonic_time() - start > 500_000
    });
    assert!(!bed.is_clean(), "the test file is still there");
    bed.release();
    until("the window closed", || bed.app.window().is_none());
    assert!(!bed.app.is_testing());
    assert!(bed.has_saved() && bed.is_clean());
    bed
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_window_closes_after_the_test_and_its_values_are_kept() {
    let bed = stop_and_close(start_quick_test, 3, false);
    let kept = bed.records();
    assert_eq!(kept, [bed.values()]);
    assert_eq!(kept[0].len(), 3);
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_window_closes_after_a_test_that_was_stopping_already() {
    let bed = stop_and_close(start_quick_test, 2, true);
    let kept = bed.records();
    assert_eq!(kept, [bed.values()]);
    assert_eq!(kept[0].len(), 2);
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_window_closes_after_a_test_without_a_value_and_nothing_is_kept() {
    let bed = stop_and_close(start_quick_test, 0, false);
    assert_eq!(bed.records(), Vec::<Vec<Value>>::new());
}

/// The first round of block sizes, and five reads of the second.
const INTO_ROUND_2: usize = 26 + 5;

/// Checks that `values` are those of a test that was stopped after [`INTO_ROUND_2`].
fn assert_into_round_2(values: &[Value]) {
    let repeats = |count| {
        let with = values.iter().filter(|value| value.repeats.len() == count);
        with.count()
    };
    assert_eq!((repeats(1), repeats(2), repeats(3)), (21, 5, 0));
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn block_sizes_that_are_stopped_in_round_2_keep_their_values() {
    let bed = Bed::new(&held_after(INTO_ROUND_2));
    bed.start_block_sizes();
    until("a job that goes on", || bed.path("fio/ready").exists());
    until("the values before it", || bed.repeats() == INTO_ROUND_2);
    assert!(says(&bed.window, "Round 2 of 3: 128 KiB blocks, reading."));
    act(&bed.window, "win.stop-test");
    assert!(says(&bed.window, "Stopping. The values"));
    bed.release();
    until("the end of the test", || !bed.app.is_testing());
    assert!(says(&bed.window, "Stopped in Round 2 of 3"));
    let shown = bed.window.shown().content;
    let count = |text: &str| shown.iter().filter(|label| *label == text).count();
    assert_eq!((count("1 of 3"), count("2 of 3")), (21, 5));
    assert!(bed.is_clean());
    assert_eq!(bed.records(), [bed.values()]);
    assert_into_round_2(&bed.values());
    bed.window.destroy();
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_window_closes_after_block_sizes_and_their_values_are_kept() {
    let bed = stop_and_close(Bed::start_block_sizes, INTO_ROUND_2, false);
    let kept = bed.records();
    assert_eq!(kept, [bed.values()]);
    assert_into_round_2(&kept[0]);
}

/// Whether the dialog before block sizes is open.
fn asks_before_block_sizes(window: &Window) -> bool {
    asks_to(window, "Start Block Sizes")
}

/// Whether a dialog is open whose button says `start`, or begins with it.
fn asks_to(window: &Window, start: &str) -> bool {
    let shown = window.shown().dialog;
    shown.iter().any(|label| label.starts_with(start))
}

/// The dialogs before a test: the action that opens each, and how its button begins.
const DIALOGS: [(&str, &str); 2] = [
    ("win.block-sizes", "Start Block Sizes"),
    ("win.sustained-write", "Write for 2 min, up to "),
];

/// The row opens a dialog and starts nothing; its button starts the test, and "Run Again" starts it at once.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn block_sizes_start_from_their_dialog_and_again_without_it() {
    let bed = Bed::new(&held_after(2));
    let is_of_block_sizes = || bed.app.test_kind() == Some(Kind::BlockSizes);
    act(&bed.window, "win.block-sizes");
    until("the dialog", || asks_before_block_sizes(&bed.window));
    assert!(!bed.app.is_testing(), "nothing has started");
    // A second dialog does not open over it, and closing it starts nothing.
    act(&bed.window, "win.block-sizes");
    let dialog = bed.window.visible_dialog().expect("the dialog");
    dialog.close();
    until("the dialog closed", || !bed.window.has_dialog());
    act(&bed.window, "win.begin-test");
    assert!(!bed.app.is_testing());

    act(&bed.window, "win.block-sizes");
    until("the dialog", || asks_before_block_sizes(&bed.window));
    act(&bed.window, "win.begin-test");
    assert!(bed.app.is_testing() && is_of_block_sizes());
    until("the dialog closed", || !bed.window.has_dialog());
    until("the button of the test in focus", || {
        let focus = GtkWindowExt::focus(&bed.window);
        let button = focus.and_downcast::<gtk::Button>();
        button.is_some_and(|button| button.action_name().as_deref() == Some("win.stop-test"))
    });
    until("two values", || bed.values().len() == 2);
    act(&bed.window, "win.stop-test");
    bed.release();
    until("the end of the test", || !bed.app.is_testing());
    assert!(bed.is_clean());

    fs::remove_file(bed.path("fio/calls")).expect("the calls");
    until("a test that can run again", || bed.app.can_run_again());
    act(&bed.window, "win.run-again");
    assert!(bed.app.is_testing() && is_of_block_sizes());
    assert!(!bed.window.has_dialog(), "it starts at once");
    act(&bed.window, "win.stop-test");
    until("the end of the test", || !bed.app.is_testing());
    bed.window.destroy();
}

/// The stick has `free` bytes left, as far as the window knows.
fn with_free(app: &Application, free: u64) -> Seen {
    changed(app, "KINGSTON", |entry| {
        match entry.place.as_mut().map(|place| &mut place.mount) {
            Some(Reading::Value(mount)) => match &mut mount.space {
                Reading::Value(space) => space.available = free,
                Reading::NoValue(reason) => panic!("its space is not known: {reason}"),
            },
            found => panic!("nothing is known of the place: {found:?}"),
        }
    })
}

/// Opens the dialog before a sustained write, whose button says `amount`.
fn open_sustained(bed: &Bed, amount: &str) -> StartDialog {
    act(&bed.window, "win.sustained-write");
    let button = format!("Write for 2 min, up to {amount}");
    until("the dialog", || asks_to(&bed.window, &button));
    bed.window.start_dialog().expect("the dialog")
}

/// Checks that the test that runs is a sustained write of 2 min and `bytes`, and stops it.
fn stop_sustained(bed: &Bed, bytes: u64) {
    let write = SustainedWrite::new(Duration::from_secs(120), Amount::Bytes(bytes));
    let write = write.expect("a test");
    assert!(bed.app.is_testing());
    assert_eq!(bed.app.test_kind(), Some(Kind::SustainedWrite(write)));
    until("the job", || bed.path("fio/ready").exists());
    act(&bed.window, "win.stop-test");
    bed.release();
    until("the end of the test", || !bed.app.is_testing());
    assert!(bed.is_clean());
}

/// The size of the file of the only job, in MiB.
fn size_of_job(bed: &Bed) -> u64 {
    let calls = fs::read_to_string(bed.path("fio/calls")).expect("the job");
    let [call] = calls.lines().collect::<Vec<_>>()[..] else {
        panic!("{calls}");
    };
    let size = call.split(' ').find_map(|it| it.strip_prefix("--size="));
    let size = size.and_then(|size| size.strip_suffix('m'));
    size.expect("a size").parse().expect("a number")
}

/// What is typed stays when the places are read again, and counts when the test is started before its row has lost the
/// focus: as far as the place has room for it then. "Run Again" opens the dialog with what fits.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_sustained_write_starts_with_what_was_typed_and_fits() {
    const GB: u64 = 1_000_000_000;
    let bed = Bed::new(&held_after(0));
    let dialog = open_sustained(&bed, "1.6 GB");
    dialog.type_amount("3.47");
    bed.app.places_seen(with_free(&bed.app, 9 * GB));
    assert_eq!(dialog.shown_amount(), "3.47");
    dialog.take_typed();
    assert_eq!(dialog.shown_amount(), "3.4");
    assert!(asks_to(&bed.window, "Write for 2 min, up to 3.4 GB"));

    dialog.type_amount("4.2");
    bed.app.places_seen(with_free(&bed.app, 4 * GB));
    assert_eq!(dialog.shown_amount(), "4.2");
    assert!(asks_to(&bed.window, "Write for 2 min, up to 3.4 GB"));
    act(&bed.window, "win.begin-test");
    stop_sustained(&bed, 3_600_000_000);
    assert_eq!(size_of_job(&bed), 3_600_000_000 / MIB);

    until("a test that can run again", || bed.app.can_run_again());
    bed.app.places_seen(with_free(&bed.app, 2 * GB));
    act(&bed.window, "win.run-again");
    assert!(!bed.app.is_testing(), "it asks before");
    until("the dialog", || {
        asks_to(&bed.window, "Write for 2 min, up to 1.8 GB")
    });
    bed.window.drop_start();
    until("the dialog closed", || !bed.window.has_dialog());

    // Without room for any there is no dialog, and the page of the place says why.
    bed.app.places_seen(with_free(&bed.app, GB / 10));
    act(&bed.window, "win.run-again");
    assert!(!bed.window.has_dialog() && !bed.app.is_testing());
    assert!(says(&bed.window, "Start Quick Test"));
    assert!(says(&bed.window, "100 MB free"), "{:?}", bed.window.shown());
    bed.window.destroy();
}

/// The place has less room than the window knows of: the runner looks, and writes no more than fits.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_sustained_write_takes_no_more_than_the_runner_finds() {
    const GB: u64 = 1_000_000_000;
    let bed = Bed::new(&held_after(0));
    bed.app.places_seen(with_free(&bed.app, 14 * GB));
    let dialog = open_sustained(&bed, "1.6 GB");
    // From whole gigabytes to tenths and back, with another number half typed.
    dialog.type_amount("11");
    dialog.take_typed();
    dialog.type_amount("6");
    for (free, amount) in [(11 * GB, "9.9 GB"), (14 * GB, "11 GB")] {
        bed.app.places_seen(with_free(&bed.app, free));
        let button = format!("Write for 2 min, up to {amount}");
        assert!(asks_to(&bed.window, &button), "{amount}");
        assert_eq!(dialog.shown_amount(), "6");
    }
    // What was taken is rounded down, and the row, the button and the test say the same.
    dialog.type_amount("12.7");
    dialog.take_typed();
    assert_eq!(dialog.shown_amount(), "12");
    assert!(asks_to(&bed.window, "Write for 2 min, up to 12 GB"));
    act(&bed.window, "win.begin-test");
    stop_sustained(&bed, 12 * GB);
    // Of the 10 GB there are.
    assert_eq!(size_of_job(&bed), 9 * GB / MIB);
    bed.window.destroy();
}

/// The dialog has all of itself on the screen, also where it is a sheet at the bottom of a narrow window. In the
/// smallest window it scrolls, and GTK has nothing to complain about.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_dialog_before_a_test_has_room_for_its_button() {
    let bed = Bed::new(WORK);
    gtk::Settings::default()
        .expect("the settings of GTK")
        .set_gtk_enable_animations(false);
    let sizes = [(NEW_WIDTH, 820, true), (400, 820, true), (360, 294, false)];
    let each = sizes.map(|size| DIALOGS.map(|dialog| (size, dialog)));
    for ((width, height, has_room), (open, button)) in each.into_iter().flatten() {
        bed.window.set_default_size(width, height);
        until("the window in its size", || {
            bed.window.width() == width && bed.window.height() == height
        });
        act(&bed.window, open);
        until("the dialog", || asks_to(&bed.window, button));
        let clock = bed.window.frame_clock().expect("a window on the screen");
        let first = clock.frame_counter();
        until("some frames", || {
            bed.window.queue_draw();
            clock.frame_counter() > first + 5
        });
        // The margin below the button.
        let room = bed.window.room_in_start().expect("the dialog is open");
        assert_eq!(
            room >= 24.0,
            has_room,
            "{open}: {room} pixels at {width} × {height}"
        );
        bed.window.drop_start();
        until("the dialog closed", || !bed.window.has_dialog());
    }
    bed.window.destroy();
}

/// What the window reads when `change` was done to the entry called `name`.
fn changed(app: &Application, name: &str, change: impl Fn(&mut PlaceEntry)) -> Seen {
    let mut seen = app.shell().seen().clone();
    let entry = seen.entries.iter_mut().find(|entry| entry.name == name);
    change(entry.expect("the entry"));
    seen
}

/// Another filesystem is mounted where `entry` is.
fn replace(entry: &mut PlaceEntry) {
    let other = PlaceIdentity::FileSystem("another".to_owned());
    if let PlaceKey::Mount { identity, .. } = &mut entry.key {
        *identity = other.clone();
    }
    match entry.place.as_mut().map(|place| &mut place.mount) {
        Some(Reading::Value(mount)) => mount.identity = other,
        found => panic!("nothing is known of the place: {found:?}"),
    }
}

/// The dialog is of the place it was opened for. Once that is another one or gone, it closes, and its button would
/// start nothing even if it had not.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_dialog_starts_nothing_in_another_place() {
    let bed = Bed::new(WORK);
    // The stick, a folder of it that was picked, and the application's own storage.
    let mut first = bed.app.shell().seen().clone();
    let stick = first.entries.iter().find(|entry| entry.name == "KINGSTON");
    let mut folder = stick.expect("the stick").clone();
    let folder_at = |entry: &mut PlaceEntry, name: &str| {
        entry.key = PlaceKey::Folder;
        entry.name = name.to_owned();
        entry.folder = Some(Reach::Direct);
        if let Some(place) = &mut entry.place {
            place.path = bed.path("KINGSTON").join(name).display().to_string();
        }
    };
    folder_at(&mut folder, "Projects");
    first.entries.push(folder);
    let without_stick = |seen: &mut Seen| seen.entries.retain(|entry| entry.name != "KINGSTON");

    let mut cases: Vec<(&str, Seen)> = Vec::new();
    bed.app.places_seen(first.clone());
    for name in ["KINGSTON", "Projects", "Home"] {
        cases.push((name, changed(&bed.app, name, replace)));
    }
    cases.push((
        "Projects",
        changed(&bed.app, "Projects", |entry| folder_at(entry, "Music")),
    ));
    let mut unplugged = first.clone();
    without_stick(&mut unplugged);
    cases.push(("KINGSTON", unplugged));

    for (name, then) in cases {
        for (is_refreshed, (open, button)) in [
            (true, DIALOGS[0]),
            (false, DIALOGS[0]),
            (true, DIALOGS[1]),
            (false, DIALOGS[1]),
        ] {
            bed.app.places_seen(first.clone());
            let key = bed.key(name).expect("the place");
            assert!(bed.app.shell_mut(|shell| shell.select(&key)));
            bed.window.refresh();
            act(&bed.window, open);
            until("the dialog", || asks_to(&bed.window, button));
            // What changes nothing about the place leaves the dialog open.
            bed.app.places_seen(first.clone());
            assert!(asks_to(&bed.window, button));

            if is_refreshed {
                bed.app.places_seen(then.clone());
            } else {
                let busy = Busy {
                    test: false,
                    dialog: true,
                };
                bed.app.shell_mut(|shell| shell.update(then.clone(), busy));
                assert!(asks_to(&bed.window, button));
            }
            act(&bed.window, "win.begin-test");
            assert!(!bed.app.is_testing(), "{name}");
            until("the dialog closed", || !bed.window.has_dialog());
        }
    }
    assert_eq!(bed.jobs(), 0);
    assert!(!bed.paths.runs().exists());
    bed.window.destroy();
}

/// Another filesystem is mounted at the stick, which the window has not read yet, when `start` is pressed: in the
/// dialog that `open` opens, or on the page. The worker sees it, nothing is written, and the page says why.
fn start_on_another_filesystem(dialog: Option<(&str, &str)>, start: &str) {
    let why = not_started(&StartError::PlaceChanged, false);
    let bed = Bed::new(WORK);
    let udev = fs::read_dir(bed.path("computer/run/udev/data")).expect("the devices");
    let stick = udev
        .map(|entry| entry.expect("a device").path())
        .find(|path| fs::read_to_string(path).is_ok_and(|text| text.contains("exfat")))
        .expect("the stick");
    fs::write(stick, "E:ID_FS_UUID=another\nE:ID_FS_TYPE=exfat\n").expect("the other one");
    if let Some((open, button)) = dialog {
        act(&bed.window, open);
        until("the dialog", || asks_to(&bed.window, button));
    }
    act(&bed.window, start);
    assert!(bed.app.is_testing(), "the worker looks");
    until("the end of the test", || !bed.app.is_testing());
    assert!(says(&bed.window, &why), "{:?}", bed.window.shown());
    // Its page is there once it is read, and still says so.
    until("the other filesystem", || {
        matches!(
            bed.key("KINGSTON"),
            Some(PlaceKey::Mount { identity: PlaceIdentity::FileSystem(uuid), .. }) if uuid == "another"
        )
    });
    assert!(says(&bed.window, &why), "{:?}", bed.window.shown());
    assert!(says(&bed.window, "Start Quick Test"));
    assert_eq!(bed.jobs(), 0);
    assert!(bed.is_clean());
    let mut data = fs::read_dir(&bed.paths.data).expect("the directory of the data");
    assert!(data.next().is_none(), "no lock and no record");
    assert!(!bed.paths.state.exists(), "no list");
    bed.window.destroy();
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn block_sizes_do_not_start_on_a_filesystem_that_was_not_shown() {
    start_on_another_filesystem(Some(DIALOGS[0]), "win.begin-test");
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_sustained_write_does_not_start_on_a_filesystem_that_was_not_shown() {
    start_on_another_filesystem(Some(DIALOGS[1]), "win.begin-test");
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_quick_test_does_not_start_on_a_filesystem_that_was_not_shown() {
    start_on_another_filesystem(None, "win.start-test");
}
