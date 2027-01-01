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

//! When the settings are written (ui.md, rule 50): at once, but never while a test runs, since their file can be on the
//! drive that is measured.

use adw::{prelude::*, subclass::prelude::*};
use gtk::{
    gio,
    glib::{self, clone},
};

use super::Application;
use crate::{config, run_worker};

impl Application {
    /// The settings, the one object of them that everything reads and changes. What is chosen is in it at once, and
    /// written by [`save_settings`](Self::save_settings).
    pub(crate) fn settings(&self) -> &gio::Settings {
        self.imp().settings.get_or_init(|| {
            let settings = gio::Settings::new(config::APP_ID);
            settings.delay();
            settings
        })
    }

    /// Writes every choice from now on, when it may be.
    pub(super) fn save_choices(&self) {
        self.settings().connect_changed(
            None,
            clone!(
                #[weak(rename_to = app)]
                self,
                move |_, _| app.save_settings()
            ),
        );
    }

    /// Writes what was chosen, unless a test runs: then it is done once the worker of that has returned. The application
    /// stays until the write is no longer on its way, also without a window. Whether it worked nobody says.
    pub(super) fn save_settings(&self) {
        let settings = self.settings();
        if self.is_testing() || !settings.has_unapplied() {
            return;
        }
        settings.apply();
        let imp = self.imp();
        // Once more for what came meanwhile.
        imp.has_applied.set(true);
        if imp.is_draining.replace(true) {
            return;
        }
        let hold = self.hold();
        glib::spawn_future_local(clone!(
            #[weak(rename_to = app)]
            self,
            async move {
                while app.imp().has_applied.take() {
                    app.drain_settings().await;
                }
                app.imp().is_draining.set(false);
                drop(hold);
            }
        ));
    }

    /// Waits until what was applied is no longer on its way.
    async fn drain_settings(&self) {
        let (sender, drained) = async_channel::bounded(1);
        let tell = move || {
            let _ = sender.send_blocking(());
        };
        match run_worker::drain(self.bench().drain, tell) {
            Ok(()) => {
                let _ = drained.recv().await;
            }
            Err(error) => tracing::warn!("Nothing waits for the settings: {error}"),
        }
    }
}
