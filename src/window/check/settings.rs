// Copyright 2027 Roberto Leinardi.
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

//! No setting is written while a test runs, and none is on its way when one starts (ui.md, rule 50). With the settings
//! in a file, in directories that `scripts/demo-check.sh` makes for each of these checks.

use std::{
    process::{Child, Command, Stdio},
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::SystemTime,
};

use super::*;
use crate::window::{ImageStyle, ShareDialog, preferences::Preferences};

/// Names what the process of [`a_process_of_podokes`] does, and the file that lets its drain go.
const ROLE: &str = "PODOKES_TEST_ROLE";
const LET_GO: &str = "PODOKES_TEST_LET_GO";

/// The file without which [`held`] waits.
static RELEASE: OnceLock<PathBuf> = OnceLock::new();
/// How often it has begun.
static DRAINS: AtomicUsize = AtomicUsize::new(0);

/// Waits for the settings, and before that until it is let go.
fn held() {
    DRAINS.fetch_add(1, Ordering::SeqCst);
    let release = RELEASE.get().expect("the file is named");
    while !release.exists() {
        thread::sleep(Duration::from_millis(5));
    }
    gio::Settings::sync();
}

fn drains() -> usize {
    DRAINS.load(Ordering::SeqCst)
}

/// The file of the settings, which is not that of whoever runs the check.
fn settings_file() -> PathBuf {
    let is = |name: &str, value: &str| env::var_os(name).is_some_and(|found| found == value);
    assert!(is("GSETTINGS_BACKEND", "keyfile"), "a profile of its own");
    let runtime = env::var_os("XDG_RUNTIME_DIR").expect("the directory of the check");
    let config = glib::user_config_dir();
    assert!(config.starts_with(runtime), "a profile of its own");
    config.join("glib-2.0/settings/keyfile")
}

/// What is in it, and when it was written.
fn written() -> (String, SystemTime) {
    let file = settings_file();
    let changed = fs::metadata(&file).and_then(|found| found.modified());
    (
        fs::read_to_string(&file).expect("the settings"),
        changed.expect("a time"),
    )
}

fn is_written(line: &str) -> bool {
    fs::read_to_string(settings_file()).is_ok_and(|text| text.lines().any(|found| found == line))
}

/// Lets the application run for half a second, in which `holds` stays true.
fn stays(what: &str, holds: impl Fn() -> bool) {
    let start = glib::monotonic_time();
    until("half a second", || {
        assert!(holds(), "no longer: {what}");
        glib::monotonic_time() - start > 500_000
    });
}

fn open_preferences(window: &Window) -> Preferences {
    act(window, "win.preferences");
    until("the preferences", || {
        window.menu_dialog::<Preferences>().is_some()
    });
    window.menu_dialog().expect("the preferences")
}

fn close_preferences(window: &Window) {
    window.drop_menu_dialog();
    until("the window again", || !window.has_dialog());
}

/// Opens the only result of the history, and "Share Result" over it.
fn share_listed(bed: &Bed) -> ShareDialog {
    bed.window.press_listed(0);
    until("the result", || bed.window.open_result().is_some());
    let result = bed.window.open_result().expect("the result");
    let id = result.id().expect("its id");
    let window = bed.window.clone();
    glib::spawn_future_local(async move { window.share(id).await });
    until("the dialog", || bed.window.share_dialog().is_some());
    bed.window.share_dialog().expect("the dialog")
}

fn close_result(bed: &Bed) {
    bed.window.drop_result();
    until("no dialog", || !bed.window.has_dialog());
}

impl Bed {
    /// One whose settings are held on their way, until [`let_go`](Self::let_go).
    fn with_held_settings(script: &str) -> Self {
        let bed = Self::with_drain(script, held);
        RELEASE
            .set(bed.path("let-go"))
            .expect("one computer in each process");
        bed
    }

    fn let_go(&self) {
        fs::write(self.path("let-go"), "").expect("the file");
    }

    fn hold_again(&self) {
        fs::remove_file(self.path("let-go")).expect("the file");
    }

    /// Whether a test has left nothing, not even a beginning.
    fn is_untouched(&self) -> bool {
        let mut data = fs::read_dir(&self.paths.data).expect("the directory of the data");
        self.jobs() == 0 && self.is_clean() && data.next().is_none() && !self.paths.state.exists()
    }
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn what_is_chosen_during_a_test_is_written_after_it() {
    let bed = Bed::new(WORK);
    let stick = bed.path("KINGSTON").display().to_string();
    let arguments = ["quick", "--place", &stick, "--rounds", "1"].map(str::to_owned);
    let options = Options::parse(&arguments).expect("the options");
    let status = start_on(bed.app.bench(), &bed.paths, &options, &Stop::new(), ());
    assert_eq!(status.expect("a test"), 0);
    fs::remove_file(bed.path("fio/calls")).expect("the calls");
    fs::write(bed.path("fio/script"), held_after(2)).expect("the script");
    // Without a test it is written at once.
    open_preferences(&bed.window).set_tests(0, 3.0, 20.0);
    close_preferences(&bed.window);
    until("the settings", || {
        is_written("sustained-minutes=3") && is_written("sustained-share=20")
    });

    act(&bed.window, "win.history");
    until("the older result", || bed.window.listed() == 1);
    bed.show_stick();
    act(&bed.window, "win.start-test");
    until("a job that goes on", || bed.path("fio/ready").exists());
    let before = written();
    act(&bed.window, "win.history");
    let dialog = share_listed(&bed);
    assert_eq!(dialog.style(), ImageStyle::Light);
    dialog.press_style(ImageStyle::Dark);
    close_result(&bed);
    open_preferences(&bed.window).set_tests(3, 7.0, 25.0);
    close_preferences(&bed.window);

    assert_eq!(share_listed(&bed).style(), ImageStyle::Dark);
    close_result(&bed);
    assert_eq!(open_preferences(&bed.window).tests(), (3, 7.0, 25.0));
    close_preferences(&bed.window);
    stays("the file as it was", || written() == before);
    assert!(bed.app.is_testing(), "the worker is held");

    act(&bed.window, "win.stop-test");
    stays("the file as it was", || written() == before);
    bed.release();
    until("the end of the test", || !bed.app.is_testing());
    until("the settings", || {
        [
            "image-style='dark'",
            "sustained-minutes=7",
            "sustained-share=25",
        ]
        .into_iter()
        .all(is_written)
    });
    bed.window.destroy();
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_test_waits_for_the_settings_on_their_way() {
    let bed = Bed::with_held_settings(WORK);
    let settings = bed.app.settings();
    settings.set_int("repeats", 1).expect("the setting");
    until("the settings on their way", || drains() == 1);
    act(&bed.window, "win.start-test");
    assert!(bed.app.is_testing());
    until("the drain of the test", || drains() == 2);
    stays("nothing of the test", || {
        bed.app.is_testing() && says(&bed.window, "Preparing the test.") && bed.is_untouched()
    });
    bed.let_go();
    until("the end of the test", || !bed.app.is_testing());
    assert_eq!((bed.jobs(), bed.records().len()), (8, 1));

    // Again at once, which waits again.
    bed.hold_again();
    settings
        .set_boolean("reading-only", true)
        .expect("the setting");
    act(&bed.window, "win.run-again");
    assert!(bed.app.is_testing());
    stays("nothing of the second test", || {
        bed.app.is_testing() && bed.jobs() == 8 && bed.records().len() == 1 && bed.is_clean()
    });
    bed.let_go();
    until("the end of the test", || !bed.app.is_testing());
    assert!(bed.jobs() > 8);
    assert_eq!(bed.records().len(), 2);
    bed.window.destroy();
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_stop_does_not_wait_for_the_settings() {
    let bed = Bed::with_held_settings(WORK);
    let settings = bed.app.settings();
    let start = |minutes| {
        let before = drains();
        settings
            .set_int("sustained-minutes", minutes)
            .expect("the setting");
        act(&bed.window, "win.start-test");
        // That of the choice, if none is on its way yet, and that of the test.
        until("the drain of the test", || drains() >= before + 2);
        assert!(bed.app.is_testing());
    };
    start(7);
    act(&bed.window, "win.stop-test");
    until("the end of the test", || !bed.app.is_testing());
    let is_back = || {
        let shown = bed.window.shown();
        says(&bed.window, "Start Quick Test")
            && !says(&bed.window, "The Test Could Not Start")
            && !bed.window.has_dialog()
            && shown.toasts.is_empty()
            && bed.app.results() == 0
            && bed.is_untouched()
    };
    assert!(is_back(), "{:?}", bed.window.shown());
    assert!(!bed.path("let-go").exists(), "it is still held");
    bed.let_go();
    stays("the page of the place", || {
        !bed.app.is_testing() && is_back()
    });

    bed.hold_again();
    start(8);
    bed.window.close();
    until("the question", || bed.window.has_dialog());
    bed.answer(STOP);
    until("the window closed", || bed.app.window().is_none());
    assert!(!bed.app.is_testing());
    assert!(!bed.path("let-go").exists(), "it is still held");
    bed.let_go();
    stays("nothing of the test", || {
        !bed.app.is_testing() && bed.is_untouched()
    });
}

/// Another process of this executable, which is `role` and is let go by the file `let_go`.
fn process(role: &str, let_go: &Path) -> Child {
    Command::new(env::current_exe().expect("this executable"))
        .args(["--ignored", "--exact", "--nocapture"])
        .arg("window::check::settings::a_process_of_podokes")
        .env(ROLE, role)
        .env(LET_GO, let_go)
        .stdin(Stdio::null())
        .spawn()
        .expect("a process")
}

fn wait_for(mut process: Child) {
    let mut ended = None;
    for _ in 0..PATIENCE.as_millis() / 10 {
        ended = process.try_wait().expect("the process");
        if ended.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    if ended.is_none() {
        process.kill().expect("the process");
        process.wait().expect("the process");
    }
    assert!(
        ended.is_some_and(|status| status.success()),
        "it did not end as it has to: {ended:?}"
    );
}

/// The file that says that the window of the first process is gone.
fn closed(let_go: &Path) -> PathBuf {
    let_go.with_file_name("closed")
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn what_was_chosen_outlives_the_window() {
    settings_file();
    let directory = tempfile::tempdir().expect("a directory");
    let let_go = directory.path().join("let-go");
    let mut first = process("first", &let_go);
    let closed = closed(&let_go);
    for _ in 0..PATIENCE.as_millis() / 10 {
        if closed.exists() || first.try_wait().expect("the process").is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(Duration::from_millis(500));
    let ended = first.try_wait().expect("the process");
    let is_closed = closed.exists();
    fs::write(&let_go, "").expect("the file");
    assert!(
        ended.is_none(),
        "it ended before the settings were written: {ended:?}"
    );
    wait_for(first);
    assert!(is_closed, "its window did not close");
    wait_for(process("second", &let_go));
}

/// What [`what_was_chosen_outlives_the_window`] starts, and nothing else: on its own it does nothing.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_process_of_podokes() {
    let Ok(role) = env::var(ROLE) else {
        return;
    };
    let let_go = PathBuf::from(env::var_os(LET_GO).expect("the file is named"));
    RELEASE.set(let_go.clone()).expect("it is set once");
    settings_file();
    if role == "second" {
        let bed = Bed::new(WORK);
        assert_eq!(open_preferences(&bed.window).tests(), (3, 7.0, 25.0));
        bed.window.destroy();
        return;
    }
    let bed = Bed::with_drain(&held_after(0), held);
    act(&bed.window, "win.start-test");
    until("the drain of the test", || drains() == 1);
    fs::write(&let_go, "").expect("the file");
    until("a job that goes on", || bed.path("fio/ready").exists());
    fs::remove_file(&let_go).expect("the file");
    open_preferences(&bed.window).set_tests(3, 7.0, 25.0);
    close_preferences(&bed.window);
    bed.window.close();
    until("the question", || bed.window.has_dialog());
    bed.answer(STOP);
    until("the answer", || !bed.window.has_dialog());
    let app = bed.app.clone();
    app.connect_window_removed(move |_, _| {
        fs::write(closed(&let_go), "").expect("the file");
    });
    // From here on the application runs as it does outside of a check, and ends by itself.
    glib::idle_add_local_once(move || bed.release());
    assert_eq!(
        app.run_with_args::<&str>(&[]),
        glib::ExitCode::SUCCESS,
        "the application"
    );
    assert!(app.window().is_none());
}
