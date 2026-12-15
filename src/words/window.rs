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

//! What the window says of itself: closing it during a test, and what the desktop did not do.

use gettextrs::gettext;

/// The question of closing the window during a test.
pub(crate) fn stop_heading() -> String {
    gettext("Stop the Test?")
}

pub(crate) fn stop_body() -> String {
    gettext("Podokes can’t keep testing with its window closed. What was measured so far is kept.")
}

pub(crate) fn keep_testing() -> String {
    gettext("Keep Testing")
}

pub(crate) fn stop_and_close() -> String {
    gettext("Stop and Close")
}

/// The toast when the desktop has no file chooser.
pub(crate) fn no_file_chooser() -> String {
    gettext("The file chooser could not be opened")
}

/// The toast when the desktop has no file manager.
pub(crate) fn no_files() -> String {
    gettext("Files could not be opened")
}

/// The toast of a folder that was picked and cannot be read.
pub(crate) fn folder_unreadable() -> String {
    gettext("The folder could not be read")
}

/// What Podokes is for, in "About Podokes".
pub(crate) fn about() -> String {
    gettext(
        "Measure how fast a drive reads and writes, and check that every number really came from the drive.",
    )
}

/// The title above who made fio.
pub(crate) fn measures_with() -> String {
    gettext("Measures With")
}

pub(crate) fn fio() -> String {
    gettext("fio, by Jens Axboe and contributors")
}
