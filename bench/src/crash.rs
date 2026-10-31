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

//! The points at which a test can end the application, as a crash or a power cut would.
//!
//! The code that has to survive a crash calls [`survive`] between its steps. In a test the thread can
//! be told to "die" at one of them: that call fails, and so does every later one, so no clean-up
//! that a dead process could not do runs either. Outside tests it does nothing.

use std::io;

/// A place between two steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Point {
    /// The new contents of a file are written beside it and synced.
    TemporaryWritten,
    /// The new contents have the name of the file, but its directory is not synced.
    Renamed,
    /// The folder is on the list and not made.
    Reserved,
    /// The folder is made and has no marker.
    FolderMade,
    /// The marker is there and empty.
    MarkerMade,
    /// The marker is complete and synced; the list does not have the inode yet.
    Marked,
    /// The list says that the folder is being removed.
    RemovalNoted,
    /// The test files and the subfolder are gone.
    FilesRemoved,
    /// The marker is gone.
    MarkerRemoved,
    /// The folder is gone, and the folder above it is not synced.
    FolderRemoved,
    /// The folder above is synced; the entry is still on the list.
    RemovalSynced,
    /// The list has the inode; the subfolder of Btrfs is not made.
    Owned,
}

/// Fails if a test ended the application at `point` or before it.
#[cfg(not(test))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "in tests it fails; callers handle both the same way"
)]
pub(crate) const fn survive(_point: Point) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
pub(crate) use self::tests::survive;

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;

    use super::{Point, io};

    thread_local! {
        /// Where this thread dies, and how often it passes that point before.
        static DIES_AT: Cell<Option<(Point, usize)>> = const { Cell::new(None) };
        /// Where this thread meets an error once, and lives on.
        static FAILS_AT: Cell<Option<Point>> = const { Cell::new(None) };
        static IS_DEAD: Cell<bool> = const { Cell::new(false) };
    }

    pub(crate) fn survive(point: Point) -> io::Result<()> {
        if let Some((at, passes)) = DIES_AT.get()
            && at == point
        {
            if passes == 0 {
                IS_DEAD.set(true);
            } else {
                DIES_AT.set(Some((at, passes - 1)));
            }
        }
        if FAILS_AT.get() == Some(point) {
            FAILS_AT.set(None);
            return Err(io::Error::other(format!(
                "an error of the drive: {point:?}"
            )));
        }
        if IS_DEAD.get() {
            return Err(io::Error::other(format!("the application died: {point:?}")));
        }
        Ok(())
    }

    /// What `work` gives when the drive reports an error at `point`, once.
    pub(crate) fn failing_at<T>(point: Point, work: impl FnOnce() -> T) -> T {
        FAILS_AT.set(Some(point));
        let value = work();
        assert_eq!(FAILS_AT.take(), None, "{point:?} was not passed");
        value
    }

    /// What `work` gives when the application dies at `point`, after passing it `passes` times.
    /// Whether it died is the second value.
    pub(crate) fn dying_at<T>(point: Point, passes: usize, work: impl FnOnce() -> T) -> (T, bool) {
        DIES_AT.set(Some((point, passes)));
        let value = work();
        DIES_AT.set(None);
        (value, IS_DEAD.replace(false))
    }
}
