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

//! What stands beside the values of a result (ui.md, "Baselines" and "Result dialog"), made from the history without
//! GTK: its note, whether it is a baseline, and what it is against the one of its place.

use bench::{
    analysis::{RunReason, Tally},
    file::RunId,
    test::Kind,
};

use crate::{
    history::{History, Past},
    history_view::Obstacle,
    note::{Glyph, Note, Tint},
    words::{comparison as words, place::day},
};

/// What an answer offers to do with baselines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Offer {
    /// It becomes the first one of its place.
    Mark,
    /// It is compared with this one.
    Compare(RunId),
}

/// What the history says of a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Beside {
    /// The note of the user, or nothing.
    pub(crate) note: String,
    /// Whether everything was measured.
    pub(crate) is_complete: bool,
    pub(crate) is_baseline: bool,
    /// Whether it can become one.
    pub(crate) can_be_baseline: bool,
    /// What is said of the baseline of its place.
    pub(crate) about_baseline: Option<Note>,
    /// What came of the comparison with it, value by value, where the two can be compared.
    pub(crate) tally: Option<Tally>,
    pub(crate) offer: Option<Offer>,
    /// Why its note and its mark cannot be changed now.
    pub(crate) obstacle: Option<Obstacle>,
}

impl Beside {
    /// What `history` says of the result `id`, where `obstacle` holds up every change. None when it does not have it.
    pub(crate) fn of(history: &History, id: &RunId, obstacle: Option<Obstacle>) -> Option<Self> {
        let past = history.get(id)?;
        let run = &past.run;
        // Without the marks nobody knows whether there is a baseline.
        let has_marks = history.marks_trouble.is_none();
        let baseline = history
            .baseline_of(run)
            .filter(|baseline| baseline.run.id != run.id && run.is_complete());
        let is_first = has_marks && history.baseline_of(run).is_none() && run.can_be_baseline();
        let tally = baseline.and_then(|baseline| tally(past, baseline)?.ok());
        let (about_baseline, offer) = if let Some(baseline) = baseline {
            (
                Some(against(past, baseline)),
                Some(Offer::Compare(baseline.run.id.clone())),
            )
        } else if is_first {
            let (lead, text) = words::no_baseline(run.test.kind);
            let note = Note::led(Glyph::Flag, Tint::Neutral, lead, text);
            (Some(note), Some(Offer::Mark))
        } else {
            (None, None)
        };
        Some(Self {
            note: past.note.clone().unwrap_or_default(),
            is_complete: run.is_complete(),
            is_baseline: past.is_baseline,
            can_be_baseline: run.can_be_baseline(),
            about_baseline,
            tally,
            offer,
            obstacle: obstacle.or_else(|| (!has_marks).then_some(Obstacle::Marks)),
        })
    }

    /// Whether it can become the baseline of its place now.
    pub(crate) const fn can_mark(&self) -> bool {
        !self.is_baseline && self.can_be_baseline && self.obstacle.is_none()
    }

    /// Whether it can stop being that now.
    pub(crate) const fn can_unmark(&self) -> bool {
        self.is_baseline && self.obstacle.is_none()
    }
}

/// How many values of `past` are faster and slower than those of `baseline`, or why that cannot be said. Only values of
/// quick tests are judged.
fn tally(past: &Past, baseline: &Past) -> Option<Result<Tally, RunReason>> {
    let compared = || baseline.run.comparable.compare(&past.run.comparable);
    let is_quick = matches!(past.run.test.kind, Kind::Quick(_));
    is_quick.then(|| compared().map(|values| Tally::of(&values)))
}

/// What `past` is against `baseline`.
fn against(past: &Past, baseline: &Past) -> Note {
    let day = day(baseline.run.started_ms);
    let (lead, text) = match tally(past, baseline) {
        Some(tally) => (
            words::against_baseline(&day),
            tally.map_or_else(words::not_comparable, words::summary),
        ),
        None => (
            words::baseline_of(&day),
            words::baseline_result(&baseline.result),
        ),
    };
    Note::led(Glyph::Comparison, Tint::Neutral, lead, text)
}

/// The note of a test whose result is not in the history.
pub(crate) fn not_saved() -> Note {
    let (lead, text) = words::not_saved();
    Note::led(Glyph::Warning, Tint::Warning, lead, text)
}

#[cfg(test)]
mod tests;
