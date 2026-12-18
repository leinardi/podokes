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
    /// A record, or all of them, was read, and whether it is given is not decided.
    RecordRead,
    /// Whether a "Clear History" goes on was looked at, and not yet whether the record is still there.
    ClearingLookedAt,
    /// The folder of a deletion is made, and is empty.
    DeletionMade,
    /// It has the list of the records, none of which is in it.
    DeletionListed,
    /// A record is in it.
    RecordTaken,
    /// All of them are, and the deletion is made.
    DeletionDone,
    /// The deletion is to be undone, and nothing says so yet.
    UndoBegun,
    /// The folder says that it is being undone.
    UndoNoted,
    /// A record is back.
    RecordBack,
    /// The notes and baselines of the deleted records are gone.
    MarksForgotten,
    /// A deleted record is gone.
    RecordRemoved,
    /// A file of the folder is gone.
    DeletionEmptied,
    /// The folder is gone.
    DeletionRemoved,
    /// `clearing.json` is there, and nothing that it lists is gone.
    ClearingNoted,
    /// A record that it lists is gone.
    RecordCleared,
    /// The notes and baselines are gone.
    MarksCleared,
    /// The folder of a deletion is gone.
    DeletionCleared,
    /// Everything that it lists is gone.
    ClearingDone,
    /// It is gone too, and its directory is not synced.
    ClearingRemoved,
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

/// Lets a test do something at `point`, while the code that passes it waits.
#[cfg(not(any(test, feature = "test-util")))]
pub(crate) const fn pass(_point: Point) {}

#[cfg(any(test, feature = "test-util"))]
pub(crate) use self::happening::pass;
#[cfg(test)]
pub(crate) use self::tests::survive;

/// What happens in between, for the tests of this crate and of those that use it.
#[cfg(any(test, feature = "test-util"))]
pub(crate) mod happening {
    use std::cell::RefCell;

    use super::Point;

    /// What happens once at a point.
    type Happening = (Point, Box<dyn FnOnce()>);

    thread_local! {
        /// What happens once when this thread passes a point.
        static HAPPENS_AT: RefCell<Option<Happening>> = const { RefCell::new(None) };
    }

    pub(crate) fn pass(point: Point) {
        // Taken out first: what happens may pass points itself.
        let happens = HAPPENS_AT.with_borrow_mut(|at| at.take_if(|(at, _)| *at == point));
        if let Some((_, happens)) = happens {
            happens();
        }
    }

    /// What `work` gives when `happens` comes in between, at `point`.
    pub(crate) fn happening_at<T>(
        point: Point,
        happens: impl FnOnce() + 'static,
        work: impl FnOnce() -> T,
    ) -> T {
        happens_next(point, happens);
        let value = work();
        assert!(HAPPENS_AT.take().is_none(), "{point:?} was not passed");
        value
    }

    /// Lets `happens` come in between the next time that this thread passes `point`.
    pub(crate) fn happens_next(point: Point, happens: impl FnOnce() + 'static) {
        HAPPENS_AT.set(Some((point, Box::new(happens))));
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::{Cell, RefCell};

    pub(crate) use super::happening::happening_at;
    use super::{Point, happening::pass, io};

    thread_local! {
        /// Where this thread dies, and how often it passes that point before.
        static DIES_AT: Cell<Option<(Point, usize)>> = const { Cell::new(None) };
        /// Where this thread meets an error once, one after the other, and lives on.
        static FAILS_AT: RefCell<Vec<Point>> = const { RefCell::new(Vec::new()) };
        static IS_DEAD: Cell<bool> = const { Cell::new(false) };
    }

    pub(crate) fn survive(point: Point) -> io::Result<()> {
        pass(point);
        if let Some((at, passes)) = DIES_AT.get()
            && at == point
        {
            if passes == 0 {
                IS_DEAD.set(true);
            } else {
                DIES_AT.set(Some((at, passes - 1)));
            }
        }
        let has_failed = FAILS_AT.with_borrow_mut(|points| {
            let is_next = points.first() == Some(&point);
            is_next.then(|| points.remove(0))
        });
        if has_failed.is_some() {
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
        failing_at_each(&[point], work)
    }

    /// The same with an error at each of `points`, in their order.
    pub(crate) fn failing_at_each<T>(points: &[Point], work: impl FnOnce() -> T) -> T {
        FAILS_AT.set(points.to_vec());
        let value = work();
        assert_eq!(FAILS_AT.take(), [], "not every point was passed");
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
