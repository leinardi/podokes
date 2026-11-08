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

mod controls;
mod hardware;
mod performance;
mod player;
mod scene;
mod script;
mod seed;
mod stage;

use std::{ffi::OsStr, io};

use gettextrs::gettext;
use gtk::gio;
use tempfile::TempDir;

pub(crate) use self::stage::Stage;
use self::{
    hardware::{Computer, OWN_STORAGE, PlaceId},
    scene::{State, Target},
};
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
                "podokes demo: “{option}” is not known. It takes --machine, --place and --state.",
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
            Self::Io(error) => gettext_f(
                "The demo has no temporary directory: {error}",
                &[("error", &error.to_string())],
            ),
        }
    }
}

/// The files of the demo, which are removed with it.
#[derive(Debug)]
pub(crate) struct Session {
    root: TempDir,
    args: Args,
}

impl Session {
    pub(crate) fn paths(&self) -> Paths {
        Paths {
            data: self.root.path().join("data"),
            state: self.root.path().join("state"),
            own_storage: OWN_STORAGE.into(),
        }
    }

    const fn args(&self) -> Args {
        self.args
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
        let args = parse(options)?;
        if backend != Some(OsStr::new(MEMORY)) {
            return Err(Refusal::NotInMemory);
        }
        let root = tempfile::Builder::new()
            .prefix("podokes-demo-")
            .tempdir()
            .map_err(Refusal::Io)?;
        for directory in ["data", "state"] {
            std::fs::create_dir(root.path().join(directory)).map_err(Refusal::Io)?;
        }
        Ok(Session { root, args })
    })
}

fn parse(options: &[String]) -> Result<Args, Refusal> {
    let mut args = Args::default();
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
            _ => return Err(Refusal::Option(option.clone())),
        }
    }
    Ok(args)
}

/// The section "Demo" of the primary menu, with its title.
pub(crate) fn menu() -> (String, gio::Menu) {
    (gettext("Demo"), controls::menu())
}

#[cfg(test)]
mod tests;
