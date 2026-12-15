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

//! What the user does with a result of the history: its note, its mark as a baseline, and its test once more.

use std::io;

use adw::subclass::prelude::*;
use bench::{
    file::RunId,
    record::ChangeError,
    test::{Kind, Test},
};
use gtk::gio;

use super::Application;
use crate::{
    beside::{Beside, Offer},
    comparison::{Compared, can_compare},
    history::{self, PastRun},
    history_view::Obstacle,
    history_worker::{Answer, Change, Changed},
    live_run::LiveRun,
    place_entry::{PlaceEntry, Target},
    settings::{KeepResults, TestSettings},
    share::{Shared, model::Computer},
    start_view::Setup,
    write_limit,
};

/// What the Preferences say of the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    /// How many results there are.
    pub(crate) count: usize,
    /// How long they are kept.
    pub(crate) period: KeepResults,
    /// Whether another period was chosen, and none is deleted because not every baseline is known.
    pub(crate) is_uncertain: bool,
    /// Whether the notes and the baselines can be read.
    pub(crate) has_marks: bool,
    /// What keeps the period from being chosen now.
    pub(crate) obstacle: Option<Obstacle>,
}

/// What running a test of the past again leads to.
#[derive(Debug)]
pub(crate) enum Again {
    /// It runs.
    Started,
    /// The dialog before it opens: its amount may be too much for today.
    Asks(Box<Target>, Setup),
    /// It cannot start, and the page of its place says why.
    Cannot,
}

impl Application {
    /// What keeps the history from being changed now.
    pub(super) fn obstacle(&self) -> Option<Obstacle> {
        let imp = self.imp();
        if self.is_testing() {
            Some(Obstacle::Test)
        } else if imp.history.borrow().clearing_trouble.is_some()
            || imp.uncleared.borrow().is_some()
        {
            Some(Obstacle::Clearing)
        } else {
            None
        }
    }

    /// What the Preferences say of the history.
    pub(crate) fn kept(&self) -> Kept {
        let imp = self.imp();
        let history = imp.history.borrow();
        let has_marks = history.marks_trouble.is_none();
        let chosen = KeepResults::read(self.settings());
        let is_uncertain = chosen != KeepResults::Forever && !history.knows_every_baseline;
        Kept {
            count: history.count(),
            // Nothing is deleted then, whatever was chosen.
            period: if is_uncertain {
                KeepResults::Forever
            } else {
                chosen
            },
            is_uncertain,
            has_marks,
            obstacle: self.obstacle().or((!has_marks).then_some(Obstacle::Marks)),
        }
    }

    /// Keeps the results for `period` from the next start on. Who chooses one says with it that every result which is
    /// not a baseline may go.
    pub(crate) async fn keep_results(&self, period: KeepResults) -> Answer {
        let settings = self.settings();
        let not_written = |error| ChangeError::Io(io::Error::other(error));
        let before = KeepResults::read(settings);
        period.write(settings).map_err(not_written)?;
        if period == KeepResults::Forever {
            return Ok(Changed::Done);
        }
        // Until that is written nothing is deleted.
        let answer = self.change_and_read(Change::KnowEveryBaseline).await;
        if answer.is_err() {
            before.write(settings).map_err(not_written)?;
        }
        answer
    }

    /// What the history says of the result `id`; None when it does not have it, or not any more.
    pub(crate) fn beside(&self, id: &RunId) -> Option<Beside> {
        Beside::of(&self.imp().history.borrow(), id, self.obstacle())
    }

    /// Whether the history can be told: not while a "Clear History" that was cut off hides what is left.
    pub(crate) fn knows_history(&self) -> bool {
        self.imp().history.borrow().clearing_trouble.is_none()
    }

    /// The record of the test that has ended and is still shown.
    pub(crate) fn shown_record(&self) -> Option<RunId> {
        let run = self.imp().run.borrow();
        run.as_ref().and_then(LiveRun::record).cloned()
    }

    /// The record of the test that has ended and is still shown, if it has something to share.
    pub(crate) fn record_to_share(&self) -> Option<RunId> {
        let run = self.imp().run.borrow();
        let run = run.as_ref().filter(|_| !self.is_testing())?;
        run.record().filter(|_| run.state().has_values()).cloned()
    }

    /// What is shared of the result `id`. It and the private names of this computer are read off the main thread. None when
    /// it cannot be read any more or has no value.
    pub(crate) async fn share(&self, id: RunId) -> Option<Shared> {
        let paths = self.paths().clone();
        let root = match self.imp().stage.get() {
            Some(stage) => stage.root(),
            None => self.bench().root.clone(),
        };
        let read = move || {
            let loaded = history::load(&paths, &id)?;
            Shared::of(&loaded, &Computer::read(&root, &paths.data))
        };
        gio::spawn_blocking(read).await.unwrap_or_else(|_| {
            tracing::error!("Reading a record to share panicked");
            None
        })
    }

    /// What can be compared of the results `ids`, read off the main thread. One that cannot be read any more is left out.
    pub(crate) async fn compare(&self, ids: Vec<RunId>) -> Vec<Compared> {
        let paths = self.paths().clone();
        let read = move || -> Vec<Compared> {
            let loaded = ids.iter().filter_map(|id| history::load(&paths, id));
            loaded.filter_map(Compared::of).collect()
        };
        let runs = gio::spawn_blocking(read).await.unwrap_or_else(|_| {
            tracing::error!("Reading the records to compare panicked");
            Vec::new()
        });
        let compared = runs.into_iter().filter_map(|compared| {
            let (note, is_baseline) = self.marks_of(&compared.run.id)?;
            Some(Compared {
                note,
                is_baseline,
                ..compared
            })
        });
        compared.collect()
    }

    /// The note of the result `id`, and whether it is a baseline. None when the history does not have it.
    pub(crate) fn marks_of(&self, id: &RunId) -> Option<(Option<String>, bool)> {
        let history = self.imp().history.borrow();
        let past = history.get(id)?;
        Some((past.note.clone(), past.is_baseline))
    }

    /// The baseline that the result `id` can be compared with, and it.
    pub(crate) fn with_baseline(&self, id: &RunId) -> Option<Vec<RunId>> {
        let Some(Offer::Compare(baseline)) = self.beside(id)?.offer else {
            return None;
        };
        let (kind, _) = self.kind_and_place(id)?;
        can_compare(kind, 2).then(|| vec![baseline, id.clone()])
    }

    /// Writes the note of the result `id`.
    pub(crate) async fn save_note(&self, id: RunId, text: String) -> Answer {
        self.change_and_read(Change::Note { id, text }).await
    }

    /// Makes the result `id` the baseline of its place.
    pub(crate) async fn mark_baseline(&self, id: RunId) -> Answer {
        let run = self.past(&id, |run| (run.place.clone(), run.test.kind));
        let Some((place, kind)) = run else {
            return Ok(Changed::Nothing);
        };
        self.change_and_read(Change::Mark {
            id,
            place: Box::new(place),
            kind,
        })
        .await
    }

    /// Makes the result `id` one like others.
    pub(crate) async fn remove_baseline(&self, id: RunId) -> Answer {
        self.change_and_read(Change::Unmark(id)).await
    }

    async fn change_and_read(&self, change: Change) -> Answer {
        let answer = self.change_history(change).await;
        if !self.is_testing() {
            self.load_history().await;
        }
        answer
    }

    /// The kind of the result `id` and the name of its place.
    pub(crate) fn kind_and_place(&self, id: &RunId) -> Option<(Kind, String)> {
        self.past(id, |run| (run.test.kind, run.place_name()))
    }

    fn past<T>(&self, id: &RunId, of: impl FnOnce(&PastRun) -> T) -> Option<T> {
        let history = self.imp().history.borrow();
        history.get(id).map(|past| of(&past.run))
    }

    /// The place of the result `id` as it is now, if it is there and can be tested, and its test.
    fn again(&self, id: &RunId) -> Option<(PlaceEntry, Test)> {
        if self.is_testing() {
            return None;
        }
        self.past(id, |run| {
            let shell = self.shell();
            let entry = run.place_now(&shell.seen().entries)?;
            entry.can_be_tested().then(|| (entry.clone(), run.test))
        })
        .flatten()
    }

    /// Whether the test of the result `id` can run again.
    pub(crate) fn can_repeat(&self, id: &RunId) -> bool {
        self.again(id).is_some()
    }

    /// Selects the place of the result `id` and runs its test there once more, with its own settings (ui.md, rule 20).
    pub(crate) fn repeat(&self, id: &RunId) -> Again {
        let Some((entry, test)) = self.again(id) else {
            return Again::Cannot;
        };
        self.shell_mut(|shell| shell.select(&entry.key));
        let Kind::SustainedWrite(write) = test.kind else {
            self.start_in(entry, test);
            return Again::Started;
        };
        let offer = write_limit::Offer::of(&entry, TestSettings::read(self.settings())).ok();
        match entry.target().zip(offer) {
            Some((target, offer)) => Again::Asks(
                Box::new(target),
                Setup::SustainedWrite(Some(offer.again(write))),
            ),
            None => Again::Cannot,
        }
    }
}
