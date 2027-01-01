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
// From src/demo/mod.rs of Cautes at f5f54ab, adapted.

//! The demo mode of development builds, `podokes demo [--machine ID] [--place ID] [--state ID]`: the real
//! window on the computers of ui.md ("The drives and places of the prototype"), which are made up, with a
//! seeded history and runs that are played, in a temporary directory and with the settings in memory
//! (docs/architecture.md, "The demo mode").

mod capture;
mod controls;
pub(crate) mod hardware;
mod performance;
mod player;
mod scene;
mod script;
mod seed;
mod stage;

use std::{cell::RefCell, ffi::OsStr, fs, io, path::PathBuf};

use gettextrs::gettext;
use gtk::gio;
use tempfile::TempDir;

use self::{
    capture::{
        Capture,
        manifest::{ShotSet, Style},
    },
    hardware::{Computer, OWN_STORAGE, PlaceId},
    scene::{State, Target},
};
pub(crate) use self::{script::FIO, seed::NOW_MS, stage::Stage};

/// The version that Podokes has in the demo.
pub(crate) const VERSION: &str = "0.1.0";

/// The same with hundreds of runs.
#[cfg(test)]
pub(crate) fn seed_many(paths: &Paths) {
    seed::seed(paths, Computer::Desktop, scene::History::Many).expect("the history");
}

/// Writes the history of the desktop into `paths`.
#[cfg(test)]
pub(crate) fn seed_desktop(paths: &Paths) {
    seed::seed(paths, Computer::Desktop, scene::History::Seeded).expect("the history");
}
use crate::{i18n::gettext_f, paths::Paths};

/// The first argument that asks for the demo.
const COMMAND: &str = "demo";
/// The only value of `GSETTINGS_BACKEND` with which the settings of the user are left alone.
const MEMORY: &str = "memory";

/// What the demo starts with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Args {
    /// The state that was asked for.
    state: Option<State>,
    target: Target,
}

impl Args {
    /// The state it starts with.
    fn state(self) -> State {
        self.state.unwrap_or_else(|| State::fitting(self.target))
    }
}

/// Why there is no demo.
#[derive(Debug)]
pub(crate) enum Refusal {
    /// This is no development build.
    Release,
    /// The settings would be those of the user.
    NotInMemory,
    /// An option that is not known.
    Option(String),
    /// A value that is not known, with the option and the values it has.
    Value(&'static str, String, Vec<&'static str>),
    /// The options of the capture do not go together.
    Capture,
    /// The folder of the pictures cannot be made.
    Folder(PathBuf, io::Error),
    /// There is no temporary directory.
    Io(io::Error),
}

impl Refusal {
    /// What is said of it.
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Release => gettext("The demo is in development builds only."),
            Self::NotInMemory => gettext(
                "The demo needs GSETTINGS_BACKEND=memory, so that it does not change your settings.",
            ),
            Self::Option(option) => gettext_f(
                "podokes demo: “{option}” is not known. It takes --machine, --place, --state and --capture.",
                &[("option", option)],
            ),
            Self::Value(option, value, values) => gettext_f(
                "podokes demo: {option} cannot be “{value}”. It is one of: {values}.",
                &[
                    ("option", option),
                    ("value", value),
                    ("values", &values.join(", ")),
                ],
            ),
            Self::Capture => gettext(
                "podokes demo: --capture takes a folder, and nothing goes with it but --store, --store-dark and --never-ready.",
            ),
            Self::Folder(folder, error) => gettext_f(
                "The folder {folder} cannot be made: {error}",
                &[
                    ("folder", &folder.to_string_lossy()),
                    ("error", &error.to_string()),
                ],
            ),
            Self::Io(error) => gettext_f(
                "The demo has no temporary directory: {error}",
                &[("error", &error.to_string())],
            ),
        }
    }
}

/// The files of the demo, which are removed at its end.
#[derive(Debug)]
pub(crate) struct Session {
    directory: PathBuf,
    root: RefCell<Option<TempDir>>,
    args: Args,
    /// The pictures to take, if it is for them.
    capture: Option<Capture>,
}

impl Session {
    pub(crate) fn paths(&self) -> Paths {
        Paths {
            data: self.directory.join("data"),
            state: self.directory.join("state"),
            own_storage: OWN_STORAGE.into(),
        }
    }

    /// Removes the files.
    fn remove(&self) {
        if let Some(Err(error)) = self.root.take().map(TempDir::close) {
            tracing::warn!("The files of the demo cannot be removed: {error}");
        }
    }

    const fn args(&self) -> Args {
        self.args
    }

    const fn capture(&self) -> Option<&Capture> {
        self.capture.as_ref()
    }
}

/// The demo that the command line `args`, without the name of the program, asks for, if it does. `backend`
/// is the value of `GSETTINGS_BACKEND`.
pub(crate) fn session(
    args: &[String],
    is_devel: bool,
    backend: Option<&OsStr>,
) -> Option<Result<Session, Refusal>> {
    let (command, options) = args.split_first()?;
    (command == COMMAND).then(|| {
        if !is_devel {
            return Err(Refusal::Release);
        }
        let (args, capture) = parse(options)?;
        if backend != Some(OsStr::new(MEMORY)) {
            return Err(Refusal::NotInMemory);
        }
        let root = tempfile::Builder::new()
            .prefix("podokes-demo-")
            .tempdir()
            .map_err(Refusal::Io)?;
        for directory in ["data", "state"] {
            fs::create_dir(root.path().join(directory)).map_err(Refusal::Io)?;
        }
        if let Some(Capture { directory, .. }) = &capture {
            fs::create_dir_all(directory)
                .map_err(|error| Refusal::Folder(directory.clone(), error))?;
        }
        Ok(Session {
            directory: root.path().to_owned(),
            root: RefCell::new(Some(root)),
            args,
            capture,
        })
    })
}

/// What `podokes demo --list-shots` prints: the files that a capture makes.
pub(crate) fn list_shots(args: &[String], is_devel: bool) -> Option<String> {
    let (command, options) = args.split_first()?;
    let set = match options {
        [list] if list == "--list-shots" => ShotSet::Review,
        [list, store] if list == "--list-shots" && store == "--store" => {
            ShotSet::Store(Style::Light)
        }
        [list, store] if list == "--list-shots" && store == "--store-dark" => {
            ShotSet::Store(Style::Dark)
        }
        _ => return None,
    };
    (is_devel && command == COMMAND).then(|| capture::list(set))
}

fn parse(options: &[String]) -> Result<(Args, Option<Capture>), Refusal> {
    let mut args = Args::default();
    let mut directory: Option<PathBuf> = None;
    let mut set = ShotSet::default();
    let mut has_never_ready = false;
    let mut options = options.iter();
    while let Some(option) = options.next() {
        let mut value = || options.next().cloned().unwrap_or_default();
        match option.as_str() {
            "--machine" => {
                let value = value();
                let computer = Computer::from_id(&value).ok_or_else(|| {
                    Refusal::Value("--machine", value, Computer::ALL.map(Computer::id).into())
                })?;
                args.target = Target::computer(computer);
            }
            "--place" => {
                let value = value();
                let place = PlaceId::from_id(&value).ok_or_else(|| {
                    Refusal::Value("--place", value, PlaceId::ALL.map(PlaceId::id).into())
                })?;
                args.target = Target::place(place);
            }
            "--state" => {
                let value = value();
                let state = State::from_id(&value).ok_or_else(|| {
                    Refusal::Value("--state", value, State::ALL.map(State::id).into())
                })?;
                args.state = Some(state);
            }
            // Another option is no folder.
            "--capture" => {
                directory = Some(value())
                    .filter(|value| !value.starts_with("--"))
                    .map(PathBuf::from);
                if directory.is_none() {
                    return Err(Refusal::Capture);
                }
            }
            "--store" => set = ShotSet::Store(Style::Light),
            "--store-dark" => set = ShotSet::Store(Style::Dark),
            "--never-ready" => has_never_ready = true,
            _ => return Err(Refusal::Option(option.clone())),
        }
    }
    let capture = directory.map(|directory| Capture {
        directory,
        set,
        has_never_ready,
    });
    let is_understood = match &capture {
        Some(capture) => !capture.directory.as_os_str().is_empty() && args == Args::default(),
        None => !has_never_ready && set == ShotSet::default(),
    };
    if is_understood {
        Ok((args, capture))
    } else {
        Err(Refusal::Capture)
    }
}

/// The section "Demo" of the primary menu, with its title.
pub(crate) fn menu() -> (String, gio::Menu) {
    (gettext("Demo"), controls::menu())
}

#[cfg(test)]
mod tests;
