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

//! A check of the application itself, not of the demo, on the computer it runs on: its home is a place, and a
//! test that cannot begin says why on the page. fio is a program that is not there, so nothing is written but
//! the locks of the application in a directory of the check. `scripts/demo-check.sh` (`make demo-check`) runs
//! it, and `cargo test` leaves it out.

use std::{env, time::Duration};

use adw::prelude::*;
use gtk::{gio, glib};

use super::Window;
use crate::{application::Application, paths::Paths, words::run::fio_missing};

const PATIENCE: Duration = Duration::from_secs(20);

/// Lets the application run until `condition` holds.
fn until(what: &str, condition: impl Fn() -> bool) {
    let context = glib::MainContext::default();
    let start = glib::monotonic_time();
    let pulse = glib::timeout_add_local(Duration::from_millis(10), || glib::ControlFlow::Continue);
    while !condition() {
        let waited = u64::try_from(glib::monotonic_time() - start).unwrap_or_default();
        assert!(Duration::from_micros(waited) < PATIENCE, "never: {what}");
        context.iteration(true);
    }
    pulse.remove();
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_test_that_cannot_begin_says_why() {
    assert_eq!(
        env::var("PODOKES_FIO").as_deref(),
        Ok("/nowhere/fio"),
        "no test may begin here"
    );
    let resources = env::var_os("PODOKES_TEST_RESOURCES").expect("the resource bundle is named");
    gio::resources_register(&gio::Resource::load(resources).expect("the bundle loads"));
    // The home of the check may be in memory, which is no place for a test.
    let directory =
        tempfile::tempdir_in(concat!(env!("CARGO_MANIFEST_DIR"), "/target")).expect("a directory");
    let data = directory.path().join("data");
    std::fs::create_dir(&data).expect("the directory of the data");
    let app = Application::new(Paths {
        own_storage: data.clone(),
        data,
        state: directory.path().join("state"),
    });
    app.set_flags(gio::ApplicationFlags::NON_UNIQUE);
    app.register(None::<&gio::Cancellable>)
        .expect("the application registers");
    let window = Window::new(&app);
    window.present();
    let says = |text: &str| {
        window
            .shown()
            .content
            .iter()
            .any(|label| label.contains(text))
    };
    until("a place that can be tested", || {
        says("The quick test measures four ways of working")
    });

    WidgetExt::activate_action(&window, "win.start-test", None).expect("the action");
    assert!(app.is_testing(), "the test is started");
    assert!(says("The quick test is running here."));
    until("the end of the test", || !app.is_testing());
    let is_flatpak = app.shell().seen().is_flatpak;
    assert!(says(&fio_missing(is_flatpak)), "{:?}", window.shown());
    // It can be tried again, and the results are what they were.
    assert!(app.place_view().is_some_and(|view| view.can_start));
    assert_eq!(app.results(), 0);
    window.destroy();
}
