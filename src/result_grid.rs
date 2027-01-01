// Copyright 2027 Roberto Leinardi.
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
//! The grid of a quick test (ui.md, "The grid of a quick test"), made without GTK: the second view of a result. It has
//! no value of its own; what it says of one is what the cell of the table says.

use bench::{
    analysis::Tally,
    event::End,
    schedule::Folder,
    state::{Direction, ValueResult},
    test::{Kind, Workload},
    verify::Trust,
};

use crate::{
    answer::{about_limit, trust},
    note::{Glyph, Note, Tint},
    results_table::{Cell, Mark, Measured, NormalFiles},
    words::{
        comparison,
        format::NOTHING,
        result::{self as words, Repeats},
        share::code,
    },
};

/// The bytes per second at which a bar begins: 0.1 MB/s.
const SCALE_START: f64 = 100_000.0;
/// How many times ten times the speed a full bar is: up to 100,000 MB/s.
const SCALE_DECADES: f64 = 6.0;

/// How much of its tile the bar of `bytes_per_second` fills, from 0 to 1. The scale is the same for every drive.
#[expect(
    clippy::cast_precision_loss,
    reason = "a speed is far below 2^52 bytes per second, and the bar is some hundred pixels long"
)]
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the widget of the next task but one draws it")
)]
pub(crate) fn fill(bytes_per_second: u64) -> f64 {
    let speed = bytes_per_second as f64 / SCALE_START;
    (speed.max(1.0).log10() / SCALE_DECADES).min(1.0)
}

/// Some words below a number, with the glyph of a mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Remark {
    pub(crate) mark: Option<Mark>,
    pub(crate) text: String,
}

/// What ordinary files get on Btrfs, below what the drive can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SecondValue {
    pub(crate) text: String,
    /// Whether it did not come from the drive.
    pub(crate) is_struck: bool,
    pub(crate) remarks: Vec<Remark>,
}

/// One value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Tile {
    /// The speed without its unit, or a dash.
    pub(crate) number: String,
    /// The speed that its bar shows, in bytes per second; none where there is no value of the drive.
    pub(crate) bar: Option<u64>,
    /// Whether the number did not come from the drive.
    pub(crate) is_struck: bool,
    /// Whether nobody knows if it did.
    pub(crate) is_not_verified: bool,
    pub(crate) second: Option<SecondValue>,
    pub(crate) remarks: Vec<Remark>,
    /// All of it, for who does not see it: what the cell of the table says.
    pub(crate) sentence: String,
}

/// The two values of a workload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    /// What those who know the terms call it, such as SEQ1M Q8T1.
    pub(crate) code: String,
    pub(crate) name: String,
    pub(crate) tooltip: String,
    /// What it is, for who does not see it.
    pub(crate) sentence: String,
    pub(crate) reading: Tile,
    pub(crate) writing: Tile,
}

/// The grid and what is said below it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResultGrid {
    /// The heads of the columns: how often was measured, reading and writing.
    pub(crate) heads: [String; 3],
    pub(crate) rows: Vec<Row>,
    /// What the damage of the record means.
    damaged: Option<Note>,
    /// Whether the values can be trusted.
    trust: Vec<Note>,
    not_saved: Option<Note>,
    /// How to read it, and what its remarks mean.
    reading: Vec<Note>,
    /// What changed since the baseline.
    baseline: Option<Note>,
}

impl ResultGrid {
    /// The grid of `measured`, which is over; `end` is missing where what did the test has broken off. None for another
    /// kind of test, and for one without a value.
    pub(crate) fn of(measured: Measured<'_>, end: Option<&End>) -> Option<Self> {
        if !matches!(measured.test.kind, Kind::Quick(_)) || !measured.state.has_values() {
            return None;
        }
        let values = measured.state.results().values;
        let repeats = repeats(measured.rounds(), &values);
        Some(Self {
            heads: [
                words::grid_head(repeats),
                words::grid_column(Direction::Reading),
                words::grid_column(Direction::Writing),
            ],
            rows: Workload::ALL.map(|workload| row(measured, workload)).into(),
            damaged: None,
            trust: about_trust(measured, &values),
            not_saved: None,
            reading: about_reading(measured, end, &values, repeats),
            baseline: None,
        })
    }

    /// Says with `note` that a part of the record is missing.
    pub(crate) fn tell_damaged(&mut self, note: Note) {
        self.damaged = Some(note);
    }

    /// Says with `note` that the history does not have the result.
    pub(crate) fn tell_not_saved(&mut self, note: Note) {
        self.not_saved = Some(note);
    }

    /// Says what came of the comparison with the baseline, if anything is faster or slower.
    pub(crate) fn compare(&mut self, tally: Option<Tally>) {
        let changed = tally.filter(|tally| tally.faster + tally.slower > 0);
        self.baseline = changed.map(|tally| {
            Note::led(
                Glyph::Comparison,
                Tint::Neutral,
                comparison::against_the_baseline(),
                comparison::summary(tally),
            )
        });
    }

    /// What stands below the grid, in its order.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the widget of the next task but one shows them")
    )]
    pub(crate) fn notes(&self) -> Vec<Note> {
        let first = self
            .damaged
            .iter()
            .chain(&self.trust)
            .chain(&self.not_saved);
        let all = first.chain(&self.reading).chain(&self.baseline);
        all.cloned().collect()
    }
}

/// How often `values` were measured, in a test with so many `rounds`.
fn repeats(rounds: usize, values: &[ValueResult]) -> Repeats {
    if rounds == 1 {
        Repeats::Once
    } else if values.iter().all(|value| value.summary.repeats >= rounds) {
        Repeats::All(rounds)
    } else {
        Repeats::Finished
    }
}

fn row(measured: Measured<'_>, workload: Workload) -> Row {
    let shape = workload.shape();
    let (code, name) = (code(shape), words::workload(workload));
    let [reading, writing] = measured
        .cells(shape)
        .map(|cell| Tile::of(cell, measured.rounds()));
    Row {
        sentence: words::grid_row(&name, &code, shape),
        code,
        name,
        tooltip: words::grid_tooltip(workload),
        reading,
        writing,
    }
}

impl Tile {
    /// The tile of `cell`, in a test with so many `rounds`.
    fn of(cell: Cell, rounds: usize) -> Self {
        let Some(number) = cell.speed else {
            let reason = Remark {
                mark: None,
                text: cell.line,
            };
            return Self {
                number: NOTHING.to_owned(),
                bar: None,
                is_struck: false,
                is_not_verified: false,
                second: None,
                remarks: vec![reason],
                sentence: cell.sentence,
            };
        };
        let varied = cell.wide_range.as_deref().map(words::varied_from);
        // The question mark stands beside the number.
        let marks = cell.marks.iter().filter(|mark| **mark != Mark::NotVerified);
        let remarks = marks.map(|mark| Remark {
            mark: Some(*mark),
            text: match (mark, &varied) {
                (Mark::Varied, Some(varied)) => varied.clone(),
                _ => words::mark(*mark),
            },
        });
        Self {
            number,
            bar: cell.bytes_per_second.filter(|_| !cell.is_struck),
            is_struck: cell.is_struck,
            is_not_verified: cell.marks.contains(&Mark::NotVerified),
            second: cell
                .normal_files
                .map(|normal| SecondValue::of(&normal, cell.repeats, rounds)),
            remarks: remarks.chain(fewer(cell.repeats, rounds)).collect(),
            sentence: cell.sentence,
        }
    }
}

impl SecondValue {
    /// `normal`, below a value with so many `repeats`.
    fn of(normal: &NormalFiles, repeats: usize, rounds: usize) -> Self {
        let doubt = normal.doubt().map(|mark| Remark {
            mark: Some(mark),
            text: words::mark(mark),
        });
        let fewer = fewer(normal.repeats, rounds).filter(|_| normal.repeats < repeats);
        Self {
            text: words::normal_files(&normal.speed),
            is_struck: normal.is_struck(),
            remarks: doubt.into_iter().chain(fewer).collect(),
        }
    }
}

/// That a value has fewer `repeats` than the test has `rounds`.
fn fewer(repeats: usize, rounds: usize) -> Option<Remark> {
    (repeats < rounds).then(|| Remark {
        mark: None,
        text: words::fewer(repeats, rounds),
    })
}

/// Whether `values` can be trusted: what the answer says, but that it does not send to the table for those from memory.
/// Of a damaged record nothing is said to be confirmed.
fn about_trust(measured: Measured<'_>, values: &[ValueResult]) -> Vec<Note> {
    let from_memory = count(values, |value| value.trust == Trust::NotFromDrive);
    let verified = count(values, |value| value.trust == Trust::Verified);
    let has_others = verified > 0 && from_memory + verified == values.len();
    let confirmed = (has_others && !measured.is_damaged).then_some(verified);
    let mut notes = trust(measured, values);
    notes.retain(|note| !(measured.is_damaged && note.glyph == Glyph::Check));
    for note in &mut notes {
        if note.glyph == Glyph::Cross {
            let (lead, text) = words::mostly_from_memory(from_memory, confirmed);
            *note = Note::led(note.glyph, note.tint, lead, text);
        }
    }
    notes
}

fn count(values: &[ValueResult], is_meant: fn(&ValueResult) -> bool) -> usize {
    values.iter().filter(|value| is_meant(value)).count()
}

/// How to read the grid, then a line for each kind of remark. What is said of a value from memory stands in its tile
/// only.
fn about_reading(
    measured: Measured<'_>,
    end: Option<&End>,
    values: &[ValueResult],
    repeats: Repeats,
) -> Vec<Note> {
    let (lead, text) = words::reading_the_grid(repeats);
    let has = |is_meant: fn(&ValueResult) -> bool| {
        let mut of_drive = values
            .iter()
            .filter(|value| value.trust != Trust::NotFromDrive);
        of_drive.any(is_meant)
    };
    let note = |is_meant: bool, glyph, tint, text: fn() -> String| {
        is_meant.then(|| Note {
            tint,
            ..Note::plain(glyph, text())
        })
    };
    let has_normal_files = values
        .iter()
        .any(|value| value.id.folder == Folder::NormalFiles);
    [
        Some(Note::led(Glyph::Info, Tint::Neutral, lead, text)),
        end.and_then(|end| about_limit(measured, end)),
        note(
            measured.subject.is_indirect,
            Glyph::Indirect,
            Tint::Warning,
            words::grid_indirect,
        ),
        note(
            has(|value| value.limited_by_processor),
            Glyph::Processor,
            Tint::Neutral,
            words::grid_processor,
        ),
        note(
            has(|value| value.varied_a_lot),
            Glyph::Varied,
            Tint::Warning,
            words::grid_varied,
        ),
        note(
            has(|value| value.other_activity),
            Glyph::Activity,
            Tint::Warning,
            words::grid_activity,
        ),
        note(
            has_normal_files,
            Glyph::FileSystem,
            Tint::Neutral,
            words::grid_btrfs,
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
mod tests;
