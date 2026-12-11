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

//! What the dialog of a test of the past shows (ui.md, "Result dialog"), made from its record without GTK: the same
//! answer and the same values as when the test ended.

use bench::{event::How, record::Loaded, test::Kind, verify::Trust};
use machine::Reading;

use crate::{
    answer::{Answer, Moment},
    beside::Beside,
    block_sizes::BlockSizes,
    expected::fastest_by,
    history::{Ending, PastRun},
    live_write::WriteCurve,
    note::{Glyph, Note, Tint},
    results_table::{Measured, ResultsTable},
    subject::Subject,
    words::{
        history::{self as words, DamagedResult},
        live,
        place::{day, kind, line, main_result, quoted},
        run::names,
    },
    write_result::curve,
};

/// The dialog.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResultView {
    pub(crate) title: String,
    pub(crate) answer: Answer,
    pub(crate) table: Option<ResultsTable>,
    /// The results of block sizes, which have cards of their own instead of the table.
    pub(crate) block_sizes: Option<BlockSizes>,
    /// The speed over time of a sustained write.
    pub(crate) write: Option<WriteCurve>,
}

impl ResultView {
    /// The dialog of `loaded`; None while its test goes on.
    pub(crate) fn of(loaded: Loaded, now_ms: u64, is_flatpak: bool) -> Option<Self> {
        let subject = Subject::of_record(&loaded.info);
        let measured = Measured {
            subject: &subject,
            test: loaded.info.test,
            state: &loaded.state,
            is_running: false,
            is_damaged: loaded.is_damaged,
        };
        let moment = Moment {
            started_ms: loaded.info.started_unix_ms,
            now_ms,
            is_flatpak,
        };
        let end = loaded.state.end.as_ref()?;
        let mut answer = Answer::of(measured, end, moment);
        answer.caption = line(&[kind(loaded.info.test.kind), answer.caption]);
        let table = ResultsTable::of(measured).filter(|_| loaded.state.has_values());
        let is_of_block_sizes = loaded.info.test.kind == Kind::BlockSizes;
        let block_sizes = (is_of_block_sizes && loaded.state.has_values()).then(|| {
            let link = loaded.info.drive.as_ref().map(|drive| &drive.link);
            let fastest = fastest_by(link.and_then(Reading::value));
            BlockSizes::of(measured, fastest, measured.full_speeds())
        });
        let write = curve(measured);
        let title = words::result_title(
            &live::name(loaded.info.test),
            &day(loaded.info.started_unix_ms),
        );
        let has_ended_whole = matches!(end.how, How::Finished | How::LimitReached);
        if loaded.is_damaged {
            let kind = loaded.info.test.kind;
            let run = PastRun::of(loaded)?;
            let values = &run.results.values;
            let from_memory = names(kind, values, |value| value.trust == Trust::NotFromDrive);
            let not_verified = names(kind, values, |value| {
                matches!(value.trust, Trust::NotVerified(_))
            });
            if from_memory.is_some() || not_verified.is_some() {
                // It speaks of the values that are left, and stands beside the speeds of all.
                answer.notes.retain(|note| note.glyph != Glyph::Check);
            }
            let result = main_result(&run);
            let (lead, text) = words::damaged_result(
                match kind {
                    Kind::Quick(_) => DamagedResult::Written(&result),
                    Kind::BlockSizes if has_ended_whole => DamagedResult::NoFullSpeed,
                    Kind::SustainedWrite(_) if !matches!(run.ending, Ending::Failed(_)) => {
                        DamagedResult::NoSlowdown
                    }
                    Kind::BlockSizes | Kind::SustainedWrite(_) => DamagedResult::BrokeOff,
                },
                from_memory.as_deref(),
                not_verified.as_deref(),
            );
            answer
                .notes
                .insert(0, Note::led(Glyph::Warning, Tint::Warning, lead, text));
        }
        Some(Self {
            title,
            answer,
            table,
            block_sizes,
            write,
        })
    }
}

impl ResultView {
    /// The answer with what the history has `beside` it. A test that was not cut short is called by its note.
    pub(crate) fn answer_beside(&self, beside: &Beside) -> Answer {
        let mut answer = self.answer.clone();
        answer.stand(beside);
        if beside.is_complete && !beside.note.is_empty() {
            answer.title = quoted(&beside.note);
        }
        answer
    }
}

#[cfg(test)]
mod tests;
