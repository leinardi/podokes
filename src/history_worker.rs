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

//! The thread that changes the history for the window, and writes the files that the user saves: one change after
//! the other, each while no test runs (docs/architecture.md, "Notes, baselines and deleting"). Taking the
//! lock can last 5 s, and every change is synced, so nothing of it is for the main thread.

use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

use bench::{
    file::RunId,
    lock::{HistoryLock, HistoryLockError},
    record::{ChangeError, Changes, Deleted, PlaceInfo, Retention},
    test::Kind,
};

/// A deletion that can be undone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Ticket(u64);

/// What is asked of the worker.
#[derive(Clone, Debug)]
pub(crate) enum Change {
    /// Finishes what was cut off or refused, and deletes the results that are older than a time, in milliseconds
    /// since 1970.
    Settle { older_than: Option<u64> },
    /// Gives a result a note, or none when it is empty.
    Note { id: RunId, text: String },
    /// Makes a result the baseline of its place.
    Mark {
        id: RunId,
        place: Box<PlaceInfo>,
        kind: Kind,
    },
    /// Makes it a result like others.
    Unmark(RunId),
    /// The user has said which results may be deleted for their age.
    KnowEveryBaseline,
    /// Deletes results, which can be undone.
    Delete(Vec<RunId>),
    /// Brings them back.
    Undo(Ticket),
    /// They cannot be undone any more.
    Forget(Ticket),
    /// Deletes everything.
    Clear,
    /// Writes a file that the user has chosen.
    Save { path: PathBuf, contents: Vec<u8> },
}

/// What came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Changed {
    /// It is done.
    Done,
    /// There was nothing to do.
    Nothing,
    /// So many results were deleted, which this undoes.
    Deleted(Ticket, usize),
    /// What became of the old results.
    Kept(Retention),
}

pub(crate) type Answer = Result<Changed, ChangeError>;

type Asked = (Change, async_channel::Sender<Answer>);

/// Asks the thread for changes. Asking never blocks. The thread ends when the last one is dropped.
#[derive(Clone, Debug)]
pub(crate) struct HistoryWorker {
    asks: mpsc::Sender<Asked>,
}

impl HistoryWorker {
    /// Starts the thread for the history in the directory `data`.
    ///
    /// # Errors
    ///
    /// The thread cannot be started.
    pub(crate) fn start(data: PathBuf) -> io::Result<Self> {
        let (asks, asked) = mpsc::channel::<Asked>();
        thread::Builder::new()
            .name("history".to_owned())
            .spawn(move || {
                let mut writer = Writer {
                    data,
                    deletions: BTreeMap::new(),
                    last: 0,
                };
                while let Ok((change, answer)) = asked.recv() {
                    // Nobody has to wait for it.
                    let _ = answer.send_blocking(writer.change(change));
                }
            })?;
        Ok(Self { asks })
    }

    /// Asks for `change`, after those that were asked for before, and waits for what comes of it.
    ///
    /// # Errors
    ///
    /// It was not made: a test runs, or what [`ChangeError`] says.
    pub(crate) async fn change(&self, change: Change) -> Answer {
        let ended = || ChangeError::Io(io::Error::other("the thread of the history has ended"));
        let (answer, answered) = async_channel::bounded(1);
        self.asks.send((change, answer)).map_err(|_| ended())?;
        answered.recv().await.unwrap_or_else(|_| Err(ended()))
    }
}

/// What the user wants of a deletion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wish {
    /// Nothing yet: it can still be undone.
    Open,
    /// It is to be undone, and that was refused or has failed.
    Undo,
    /// It is to be finished, and that was refused.
    Finish,
}

/// What the thread keeps.
struct Writer {
    data: PathBuf,
    /// The deletions of this window that are not over.
    deletions: BTreeMap<Ticket, (Deleted, Wish)>,
    last: u64,
}

impl Writer {
    fn change(&mut self, change: Change) -> Answer {
        match change {
            Change::Settle { older_than } => return self.settle(older_than),
            Change::Note { id, text } => self.begin()?.set_note(&id, &text)?,
            Change::Mark { id, place, kind } => self.begin()?.set_baseline(&id, &place, kind)?,
            Change::Unmark(id) => self.begin()?.remove_baseline(&id)?,
            Change::KnowEveryBaseline => self.begin()?.know_every_baseline()?,
            Change::Delete(ids) => {
                let deleted = self.begin()?.delete(&ids)?;
                let count = deleted.ids().len();
                self.last += 1;
                let ticket = Ticket(self.last);
                self.deletions.insert(ticket, (deleted, Wish::Open));
                return Ok(Changed::Deleted(ticket, count));
            }
            Change::Undo(ticket) => return self.end(ticket, Wish::Undo),
            Change::Forget(ticket) => return self.end(ticket, Wish::Finish),
            // The deletions stay known, so an undo of one of them is told that the history was cleared.
            Change::Clear => Changes::clear(&self.data)?,
            Change::Save { path, contents } => self.save(&path, &contents)?,
        }
        Ok(Changed::Done)
    }

    fn begin(&self) -> Result<Changes, ChangeError> {
        Changes::begin(&self.data)
    }

    /// Does what the user wishes of a deletion. Where the history cannot be changed now, that is kept for later, and
    /// so is an undo that fails: as long as the deletion is held nobody goes on with it.
    fn end(&mut self, ticket: Ticket, wish: Wish) -> Answer {
        let Some((deleted, wished)) = self.deletions.get_mut(&ticket) else {
            return Ok(Changed::Nothing);
        };
        if *wished == Wish::Undo && wish == Wish::Finish {
            // The toast is gone, but what the user has asked to have back is never deleted for that.
            return Ok(Changed::Nothing);
        }
        *wished = wish;
        let changes = Changes::begin(&self.data)?;
        let result = fulfil(&changes, deleted, wish);
        if is_over(&result, wish) {
            self.deletions.remove(&ticket);
        }
        result.map(|()| Changed::Done)
    }

    fn settle(&mut self, older_than: Option<u64>) -> Answer {
        let has_wishes = self.deletions.values().any(|(_, wish)| *wish != Wish::Open);
        // Looked at without the lock, which would make files where nothing was tested yet.
        if !has_wishes && older_than.is_none() && !Changes::has_leftovers(&self.data)? {
            return Ok(Changed::Nothing);
        }
        let changes = self.begin()?;
        self.deletions.retain(|_, (deleted, wish)| {
            let result = fulfil(&changes, deleted, *wish);
            if let Err(error) = &result {
                tracing::warn!("A deletion is not finished or undone: {error}");
            }
            !is_over(&result, *wish)
        });
        changes.recover()?;
        older_than.map_or(Ok(Changed::Done), |unix_ms| {
            Ok(Changed::Kept(changes.delete_older(unix_ms)?))
        })
    }

    /// The user has chosen the file, which can be on the drive under test.
    fn save(&self, path: &Path, contents: &[u8]) -> Result<(), ChangeError> {
        let _lock = HistoryLock::acquire(&self.data)?;
        Ok(write_file(path, contents)?)
    }
}

/// Writes `contents` into the file `path`, which the user chose, until they are on the disk.
pub(crate) fn write_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    let mut file = File::create(path)?;
    file.write_all(contents)?;
    file.sync_all()
}

fn fulfil(changes: &Changes, deleted: &Deleted, wish: Wish) -> Result<(), ChangeError> {
    match wish {
        Wish::Open => Ok(()),
        Wish::Undo => changes.undo(deleted),
        Wish::Finish => changes.finish(deleted),
    }
}

/// Whether nothing is left to do for the window. What is left of a removal that failed is for the next start.
const fn is_over(result: &Result<(), ChangeError>, wish: Wish) -> bool {
    match wish {
        Wish::Open => false,
        Wish::Undo => matches!(result, Ok(()) | Err(ChangeError::Cleared)),
        Wish::Finish => true,
    }
}

/// Whether `error` says that a test runs, or that another Podokes is still saving.
pub(crate) const fn is_busy(error: &ChangeError) -> bool {
    matches!(error, ChangeError::Locked(HistoryLockError::Busy))
}

#[cfg(test)]
mod tests;
