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

//! What a sustained write has shown once it has ended (ui.md, "Sustained-write result"), made without GTK: the same
//! for the test that has just ended and for one of the past.

use std::time::Duration;

use bench::{
    analysis::{Course, ends_slow},
    schedule::free_space_for,
    state::{Coverage, Finding, RunState},
    test::Kind,
};

use crate::{
    graph::{
        Graph,
        over_time::{Progress, Stretch, stretches, tens, written},
    },
    live_write::{Limits, WriteCurve, asked, uneven},
    note::{Glyph, Note, Tint},
    results_table::{Measured, notes_on_the_value},
    words::{format, live, result, sustained as words},
};

/// The numbers of the test itself, which the sentence on it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WriteFacts {
    /// The limits that the runner gave it, unless it did not come to that.
    pub(crate) limits: Option<Limits>,
    /// What fio says that it wrote. Without that only the count of the drive is there, which is of every program.
    pub(crate) written: Option<u64>,
    /// How long it wrote.
    pub(crate) time: Duration,
}

impl WriteFacts {
    pub(crate) fn of(state: &RunState) -> Self {
        let report = state
            .values
            .first()
            .and_then(|value| value.repeats.first())
            .map(|repeat| &repeat.report);
        let took = || state.write_end.map(|end| end.after);
        // The record of a test that died has no more than its seconds.
        let followed = || {
            let stretches = stretches(&state.seconds, &state.gaps);
            stretches.into_iter().map(Stretch::time).sum()
        };
        Self {
            limits: state.job.as_ref().and_then(Limits::of),
            written: report.map(|report| report.bytes),
            time: report
                .map(|report| report.time)
                .or_else(took)
                .unwrap_or_else(followed),
        }
    }
}

/// What has to be known beside the sentence: why there is none, or what else its numbers are of.
pub(crate) fn remarks(state: &RunState, finding: Option<Finding>) -> Vec<Note> {
    let is_too_late = finding.is_some_and(|finding| match finding.course {
        Course::TooLate => true,
        Course::NoDrop => ends_slow(state.course_seconds()),
        Course::TooShort | Course::Dropped(_) => false,
    });
    let of_gaps = match state.coverage {
        Coverage::Whole => None,
        Coverage::WithGap => Some(Note::plain(
            Glyph::Question,
            words::gap(seconds_unseen(state)),
        )),
        Coverage::NotFollowed => Some(Note::plain(Glyph::Question, words::gap(None))),
        Coverage::NotRecorded => Some(Note::plain(Glyph::Info, words::older_version())),
    };
    let has_report = !state.values.is_empty();
    let counted = written(&stretches(&state.seconds, &state.gaps));
    [
        is_too_late.then(|| Note::plain(Glyph::Info, words::too_late())),
        of_gaps,
        (!has_report && !state.seconds.is_empty())
            .then(|| Note::plain(Glyph::Info, words::without_report(counted))),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// How long the counters could not be read before the test was asked to end, in whole seconds.
fn seconds_unseen(state: &RunState) -> Option<u64> {
    let time = state.unseen;
    let seconds = time.saturating_add(Duration::from_millis(500)).as_secs();
    (!time.is_zero()).then(|| seconds.max(1))
}

/// The card with the speed over time of `measured`, which has ended; none for another test, and without a second.
pub(crate) fn curve(measured: Measured<'_>) -> Option<WriteCurve> {
    let state = measured.state;
    if !matches!(measured.test.kind, Kind::SustainedWrite(_)) || state.seconds.is_empty() {
        return None;
    }
    let finding = measured.finding();
    let drop = finding.and_then(|finding| finding.drop());
    let sentence = finding.map(|finding| words::sentence(finding, &WriteFacts::of(state)));
    let stretches = stretches(&state.seconds, &state.gaps);
    let progress = Progress::Ended {
        sentence: sentence.as_deref().unwrap_or_default(),
    };
    Some(WriteCurve {
        caption: words::caption(drop.is_some()),
        graph: Graph::over_time(&stretches, drop, progress),
        notes: notes(measured, finding),
        tens: tens(&stretches),
    })
}

/// The notes that stand below the graph, for the answer of a sustained write that has none: without a whole second.
pub(crate) fn notes_without_curve(measured: Measured<'_>) -> Vec<Note> {
    let is_without =
        matches!(measured.test.kind, Kind::SustainedWrite(_)) && measured.state.seconds.is_empty();
    if is_without {
        notes(measured, measured.finding())
    } else {
        Vec::new()
    }
}

fn notes(measured: Measured<'_>, finding: Option<Finding>) -> Vec<Note> {
    let state = measured.state;
    // What is left of a damaged record tells neither what was missing nor how the speed went.
    let (mut notes, swings) = if measured.is_damaged {
        (Vec::new(), false)
    } else {
        let sustained = state.results().sustained;
        (
            remarks(state, finding),
            sustained.is_some_and(|sustained| sustained.swings()),
        )
    };
    if swings {
        let mut note = uneven();
        if finding.is_some_and(|finding| finding.drop().is_some()) {
            note.text = format!("{} {}", note.text, words::levels());
        }
        notes.push(note);
    }
    notes.extend(limited(measured));
    if measured.subject.is_btrfs {
        let (lead, text) = result::note_btrfs_folder();
        notes.push(Note::led(Glyph::FileSystem, Tint::Neutral, lead, text));
    }
    notes.extend(notes_on_the_value(measured));
    notes
}

/// That the free space has lowered the amount. The limit of a run can do that too, and has its own note.
fn limited(measured: Measured<'_>) -> Option<Note> {
    let limits = WriteFacts::of(measured.state).limits?;
    let is_limited = measured.test.limit.is_none()
        && asked(measured.test).is_some_and(|asked| limits.bytes < asked);
    is_limited.then(|| {
        let free = format::capacity(free_space_for(limits.bytes));
        Note::led(
            Glyph::Info,
            Tint::Neutral,
            live::limited_by_space(),
            words::less_space(&measured.subject.place, &free, limits.bytes),
        )
    })
}

#[cfg(test)]
mod tests;
