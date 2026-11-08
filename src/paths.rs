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

//! Where the application keeps its files (docs/architecture.md, "Persistence"), and the programs it
//! starts.

use std::{env, path::PathBuf};

use bench::{fio::Fio, guard, runner::RUNS};
use gtk::glib;

use crate::config;

const FIO: &str = "fio";

/// The name of the application's directories. Development builds have their own.
fn directory() -> &'static str {
    if config::is_devel() {
        "podokes-devel"
    } else {
        "podokes"
    }
}

/// The directories the application keeps its files in. They are handed to whoever uses them, so that the
/// demo mode and the tests bring their own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Paths {
    /// The records, the history and the locks.
    pub(crate) data: PathBuf,
    /// The list of the test folders that are still to remove.
    pub(crate) state: PathBuf,
    /// The place "the application's own storage": the directory `data`, but on a computer that is made up.
    pub(crate) own_storage: PathBuf,
}

impl Paths {
    /// Those of the user.
    pub(crate) fn live() -> Self {
        let data = glib::user_data_dir().join(directory());
        Self {
            own_storage: data.clone(),
            data,
            state: glib::user_state_dir().join(directory()),
        }
    }

    /// The directory of the records.
    pub(crate) fn runs(&self) -> PathBuf {
        self.data.join(RUNS)
    }
}

/// The programs that run a job: the fio that `PATH` finds, which is the bundled one in the Flatpak,
/// and the installed guard. A development build takes another fio from `PODOKES_FIO`, and the guard
/// that was built next to it when there is one, so that it runs from the build directory.
pub(crate) fn fio() -> Fio {
    let installed = PathBuf::from(config::LIBEXECDIR).join(guard::PROGRAM);
    if !config::is_devel() {
        return Fio {
            program: FIO.into(),
            guard: installed,
        };
    }
    let built = env::current_exe()
        .ok()
        .map(|program| program.with_file_name(guard::PROGRAM))
        .filter(|path| path.is_file());
    Fio {
        program: env::var_os("PODOKES_FIO").map_or_else(|| FIO.into(), PathBuf::from),
        guard: built.unwrap_or(installed),
    }
}
