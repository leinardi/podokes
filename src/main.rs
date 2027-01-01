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
// Adapted from gtk-rs-skills/skills/gtk-rs-new-app/assets/template/src/main.rs at 42eb5e9,
// originally MIT-licensed, Copyright (c) 2026 Roberto Leinardi

//! Podokes: how fast a drive is, and whether the result can be trusted.

mod answer;
mod application;
mod beside;
mod block_sizes;
mod cli;
mod closing;
mod comparison;
mod conditions;
mod config;
mod connection;
mod demo;
mod draft;
mod expected;
mod graph;
mod harness;
mod history;
mod history_view;
mod history_worker;
mod i18n;
mod live_run;
mod live_write;
mod log;
mod mount_watch;
mod note;
mod pacer;
mod paths;
mod place_entry;
mod place_view;
mod places_worker;
mod report;
mod result_grid;
mod result_view;
mod results_table;
mod run_view;
mod run_worker;
mod settings;
mod share;
mod shell;
mod start_view;
mod subject;
#[cfg(test)]
mod test_machine;
#[cfg(test)]
mod test_records;
mod window;
mod words;
mod write_limit;
mod write_result;

use std::{
    env,
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use gtk::{gio, glib, prelude::*};
use tracing_subscriber::{
    EnvFilter, Layer as _, filter::filter_fn, layer::SubscriberExt as _,
    util::SubscriberInitExt as _,
};

use self::{
    application::Application,
    log::{DiagnosticLayer, diagnostic},
    paths::Paths,
};

/// Sets the locale of the process from the environment (`LANG`, `LC_ALL`, `LC_MESSAGES`...), so that
/// gettext translates what is said before GTK starts, the words of the commands above all.
#[expect(
    unsafe_code,
    reason = "setlocale(3) changes process-wide state without synchronisation, and no safe API sets the locale before GTK does"
)]
fn set_locale() {
    // SAFETY: `main` calls this first, before the tracing subscriber, GLib or any thread exists and
    // before any signal handler is installed, so nothing can read the locale or the environment while
    // it changes. A failure leaves the C locale.
    let _ = unsafe { gettextrs::setlocale(gettextrs::LocaleCategory::LcAll, "") };
}

fn main() -> glib::ExitCode {
    // First of all, while this is the process's only thread.
    set_locale();
    // INFO for this crate and WARN for everything else; override with RUST_LOG.
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new(concat!(env!("CARGO_CRATE_NAME"), "=info,warn")));
    let written = tracing_subscriber::fmt::layer().with_writer(io::stderr);
    let kept = DiagnosticLayer::new().with_filter(filter_fn(log::is_diagnostic));
    tracing_subscriber::registry()
        .with(written.with_filter(filter))
        .with(kept)
        .init();

    init_i18n(Path::new(config::LOCALEDIR));

    diagnostic!("started", version = log::Version::APP);
    if let Some(status) = cli::run(env::args_os().skip(1)) {
        return glib::ExitCode::from(status);
    }
    // Not for a command, whose standard error is for its own words.
    tracing::info!("Podokes {} ({})", config::VERSION, config::APP_ID);
    if config::is_devel()
        && let Some(status) = harness::run(env::args_os().skip(1))
    {
        return status;
    }

    let args: Vec<String> = env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if let Some(shots) = demo::list_shots(&args, config::is_devel()) {
        return match io::stdout().write_all(shots.as_bytes()) {
            Ok(()) => glib::ExitCode::SUCCESS,
            Err(err) => {
                tracing::error!("Unable to list the shots: {err}");
                glib::ExitCode::FAILURE
            }
        };
    }
    let backend = env::var_os("GSETTINGS_BACKEND");
    let session = match demo::session(&args, config::is_devel(), backend.as_deref()).transpose() {
        Ok(session) => session,
        Err(refusal) => {
            tracing::error!("{}", refusal.text());
            return glib::ExitCode::FAILURE;
        }
    };

    let path = match resources_path() {
        Ok(path) => path,
        Err(err) => {
            tracing::error!("Unable to locate the executable: {err}");
            return glib::ExitCode::FAILURE;
        }
    };
    match gio::Resource::load(&path) {
        Ok(resources) => gio::resources_register(&resources),
        Err(err) => {
            tracing::error!(
                "Unable to load the resources from {}: {err}",
                path.display()
            );
            return glib::ExitCode::FAILURE;
        }
    }

    match session {
        // GApplication does not know the arguments of the demo.
        Some(session) => {
            let app = Application::demo(session);
            let status = app.run_with_args(&["podokes"]);
            if app.has_failed_capture() {
                glib::ExitCode::FAILURE
            } else {
                status
            }
        }
        None => Application::new(Paths::live()).run(),
    }
}

/// Selects the translation domain, in UTF-8 whatever the encoding of the locale: `gettextrs` and GTK
/// accept nothing else.
///
/// The locale itself is set by [`set_locale`], and again by GTK when the application starts.
fn init_i18n(locale_dir: &Path) {
    if let Err(err) = gettextrs::bindtextdomain(config::GETTEXT_PACKAGE, locale_dir) {
        tracing::warn!("Unable to bind the text domain: {err}");
    }
    if let Err(err) = gettextrs::bind_textdomain_codeset(config::GETTEXT_PACKAGE, "UTF-8") {
        tracing::warn!("Unable to set the encoding of the text domain: {err}");
    }
    if let Err(err) = gettextrs::textdomain(config::GETTEXT_PACKAGE) {
        tracing::warn!("Unable to switch to the text domain: {err}");
    }
}

/// The path of the compiled `GResource` bundle.
///
/// Under `meson devenv` the uninstalled bundle lives in the build directory, in the `data/`
/// directory next to the binary's `src/`; otherwise it is installed in `PKGDATADIR`.
fn resources_path() -> io::Result<PathBuf> {
    if env::var_os("MESON_DEVENV").is_some() {
        let mut path = env::current_exe()?;
        path.pop();
        path.pop();
        path.push("data/resources/resources.gresource");
        Ok(path)
    } else {
        Ok(PathBuf::from(config::PKGDATADIR).join("resources.gresource"))
    }
}
