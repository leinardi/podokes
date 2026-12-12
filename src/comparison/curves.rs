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

//! The curves of block sizes and of sustained writes over each other, with their values as text (ui.md, "Block sizes and
//! sustained writes: overlaid curves"). They are compared by eye: nothing here calls one of them faster.

use bench::{
    analysis::Summary,
    schedule::block_sizes,
    state::{Direction, ValueResult},
    test::Kind,
    verify::Trust,
};

use super::{Column, Compared, Names, about, names, reference};
use crate::{
    graph::{Graph, Look, overlaid::Amounts},
    history::{Ending, PastRun},
    note::{Glyph, Note, Tint},
    results_table::{Mark, rounds},
    words::{
        comparison as words,
        format::{NOTHING, binary_size, round_amount, speed},
        graph::with_unit,
        place::main_result,
        result, sustained,
    },
};

/// How many rows the list of a write has at most.
const MOST_ROWS: u64 = 30;
/// The least step of its rows.
const LEAST_STEP: u64 = 10_000_000;

/// Several runs over each other.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Curves {
    /// What stands above them.
    pub(crate) text: String,
    /// The direction that is shown. A sustained write has only one.
    pub(crate) direction: Option<Direction>,
    pub(crate) graph: Graph,
    /// What each run has shown.
    pub(crate) lines: Vec<RunLine>,
    /// Why a run is not drawn, or not to its end.
    pub(crate) notes: Vec<Note>,
    pub(crate) list: List,
    pub(crate) caption: String,
}

/// The line on a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RunLine {
    pub(crate) look: Look,
    pub(crate) lead: String,
    pub(crate) text: String,
}

/// The values as text: a column for each run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct List {
    /// What the rows are.
    pub(crate) first: String,
    pub(crate) columns: Vec<Column>,
    pub(crate) rows: Vec<ListRow>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ListRow {
    pub(crate) name: String,
    pub(crate) cells: Vec<ListCell>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ListCell {
    /// With its unit, or a dash.
    pub(crate) value: String,
    /// What there is to know of it besides.
    pub(crate) lines: Vec<String>,
    /// All of it, for who does not see it.
    pub(crate) sentence: String,
}

impl ListCell {
    fn of(label: &str, row: &str, value: Option<u64>, lines: Vec<String>) -> Self {
        let value = value.map(with_unit);
        let mut parts = vec![
            value
                .clone()
                .unwrap_or_else(words::not_measured_in_sentence),
        ];
        parts.extend(lines.iter().cloned());
        Self {
            value: value.unwrap_or_else(|| NOTHING.to_owned()),
            sentence: words::listed_sentence(label, row, &parts.join(", ")),
            lines,
        }
    }
}

/// A run that is drawn.
struct Drawn<'runs> {
    compared: &'runs Compared,
    names: &'runs Names,
}

impl Curves {
    /// The curves of `runs`, which are of one kind and not quick tests, in the order of their time.
    pub(super) fn of(runs: &[Compared], direction: Direction, now_ms: u64) -> Self {
        let names = names(runs, now_ms);
        let comparable = runs
            .get(reference(runs, None))
            .map(|compared| &compared.run.comparable);
        let (mut drawn, mut notes) = (Vec::new(), Vec::new());
        for (compared, names) in runs.iter().zip(&names) {
            let other = &compared.run.comparable;
            match comparable.and_then(|comparable| comparable.other_folder(other)) {
                Some(reason) => notes.push(note(names, words::not_drawn(reason))),
                None => drawn.push(Drawn { compared, names }),
            }
        }
        let lines = Look::OF_RUNS.into_iter().zip(&drawn);
        let lines = lines
            .map(|(look, Drawn { compared, names })| RunLine {
                look,
                lead: words::lead(&names.label),
                text: shown_by(&compared.run),
            })
            .collect();
        let columns = drawn.iter().map(|Drawn { compared, names }| Column {
            day: names.day.clone(),
            line: words::label(&names.below_day(compared)),
            is_reference: false,
        });
        let columns = columns.collect();
        let text = words::overlaid(drawn.len());
        let is_of_block_sizes = runs
            .iter()
            .any(|compared| compared.run.test.kind == Kind::BlockSizes);
        let parts = if is_of_block_sizes {
            of_block_sizes(&drawn, direction)
        } else {
            of_writes(&drawn)
        };
        notes.extend(parts.notes);
        Self {
            text,
            direction: is_of_block_sizes.then_some(direction),
            graph: parts.graph,
            lines,
            notes,
            list: List {
                first: parts.first,
                columns,
                rows: parts.rows,
            },
            caption: parts.caption,
        }
    }
}

fn note(names: &Names, text: String) -> Note {
    Note::led(
        Glyph::Question,
        Tint::Neutral,
        words::lead(&names.label),
        text,
    )
}

/// What `run` has shown, in sentences, and how it ended if that was not by itself.
fn shown_by(run: &PastRun) -> String {
    let result = || words::baseline_result(&main_result(run));
    let is_write = matches!(run.test.kind, Kind::SustainedWrite(_));
    let mut said = Vec::new();
    if is_write {
        let finding = run.finding();
        match run.ending {
            // The main result is why it failed.
            Ending::Failed(_) => said.push(result()),
            // What was found begins with it.
            Ending::Stopped if finding.is_none() => said.push(words::was_stopped()),
            Ending::AtLimit => said.push(words::ended_at_its_limit()),
            Ending::Finished | Ending::Stopped => {}
        }
        match finding {
            Some(finding) => said.push(sustained::sentence(finding, &run.write)),
            None if matches!(run.ending, Ending::Failed(_)) => {}
            None => said.push(result()),
        }
        if let Some(value) = run.results.values.first()
            && value.trust != Trust::NotFromDrive
        {
            let is_verified = value.trust == Trust::Verified;
            said.push(words::average(&speed(value.summary.median), is_verified));
        }
    } else {
        said.push(result());
    }
    said.extend(run.is_damaged.then(words::is_damaged));
    said.join(" ")
}

/// What differs between the two kinds.
struct Parts {
    graph: Graph,
    notes: Vec<Note>,
    first: String,
    rows: Vec<ListRow>,
    caption: String,
}

fn of_block_sizes(drawn: &[Drawn<'_>], direction: Direction) -> Parts {
    let values = |run: &PastRun, size: u64| -> Option<ValueResult> {
        let mut values = run.results.values.iter();
        values
            .find(|value| value.id.direction == direction && value.id.shape.block_size == size)
            .copied()
    };
    let rows: Vec<ListRow> = block_sizes()
        .iter()
        .map(|size| {
            let name = binary_size(*size);
            let cells = drawn.iter().map(|Drawn { compared, names }| {
                let value = values(&compared.run, *size);
                let lines = value.map_or_else(Vec::new, |value| match value.trust {
                    Trust::NotFromDrive => vec![result::mark(Mark::NotFromDrive)],
                    Trust::Verified | Trust::NotVerified(_) => about(&value, &compared.run),
                });
                let median = value
                    .filter(|value| value.trust != Trust::NotFromDrive)
                    .map(|value| value.summary.median);
                ListCell::of(&names.label, &name, median, lines)
            });
            ListRow {
                cells: cells.collect(),
                name,
            }
        })
        .collect();
    let has_dash = rows
        .iter()
        .flat_map(|row| &row.cells)
        .any(|cell| cell.value == NOTHING);
    let runs: Vec<(String, &[ValueResult])> = drawn
        .iter()
        .map(|Drawn { compared, names }| (names.label.clone(), &*compared.run.results.values))
        .collect();
    let repeats = drawn
        .first()
        .map_or(0, |Drawn { compared, .. }| rounds(compared.run.test));
    Parts {
        graph: Graph::overlaid_block_sizes(&runs, direction),
        notes: Vec::new(),
        first: words::block_size_column(),
        rows,
        caption: words::caption_of_block_sizes(usize::from(repeats), direction, has_dash),
    }
}

/// The step of the rows for writes of `most` bytes at most: the smallest of 10, 25, 50, 100 MB and so on that gives few
/// enough of them.
fn step(most: u64) -> u64 {
    let powers = (0..).map_while(|power| 10_u64.checked_pow(power)?.checked_mul(LEAST_STEP));
    powers
        .flat_map(|power| [10, 25, 50].map(|tenths| (power / 10).saturating_mul(tenths)))
        .find(|step| most <= step.saturating_mul(MOST_ROWS))
        .unwrap_or(u64::MAX / MOST_ROWS)
}

fn of_writes(drawn: &[Drawn<'_>]) -> Parts {
    let amounts: Vec<Amounts> = drawn
        .iter()
        .map(|Drawn { compared, .. }| Amounts::of(&compared.stretches))
        .collect();
    let most = amounts.iter().map(Amounts::written).max().unwrap_or(0);
    let step = step(most);
    let rows = (1..=most.div_ceil(step)).map(|number| {
        let end = number.saturating_mul(step);
        let name = round_amount(end);
        let cells = drawn.iter().zip(&amounts).map(|(run, amounts)| {
            let median = amounts
                .speeds(end - step, end)
                .and_then(|speeds| Some(Summary::of(&speeds)?.median));
            ListCell::of(&run.names.label, &name, median, Vec::new())
        });
        ListRow {
            cells: cells.collect(),
            name,
        }
    });
    let notes = drawn.iter().zip(&amounts).filter_map(|(run, amounts)| {
        let cut = amounts.cut?;
        Some(note(run.names, words::curve_ends(cut)))
    });
    let runs: Vec<(String, &Amounts)> = drawn
        .iter()
        .zip(&amounts)
        .map(|(run, amounts)| (run.names.label.clone(), amounts))
        .collect();
    Parts {
        graph: Graph::overlaid_writes(&runs),
        notes: notes.collect(),
        first: words::written_column(),
        rows: rows.collect(),
        caption: words::caption_of_writes(&round_amount(step)),
    }
}

#[cfg(test)]
mod tests;
