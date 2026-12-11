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

use adw::subclass::prelude::*;
use bench::{
    file::RunId,
    test::{Kind, Test},
};

use super::Application;
use crate::{
    beside::Beside,
    history::PastRun,
    history_view::Obstacle,
    history_worker::{Answer, Change, Changed},
    live_run::LiveRun,
    place_entry::{PlaceEntry, Target},
    settings::TestSettings,
    start_view::Setup,
    write_limit::Offer,
};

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
        let offer = Offer::of(&entry, TestSettings::read(self.settings())).ok();
        match entry.target().zip(offer) {
            Some((target, offer)) => Again::Asks(
                Box::new(target),
                Setup::SustainedWrite(Some(offer.again(write))),
            ),
            None => Again::Cannot,
        }
    }
}
