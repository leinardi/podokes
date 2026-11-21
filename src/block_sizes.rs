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

//! What a test of block sizes has measured, as its cards show it (ui.md, "Block sizes while running" and "Block-size
//! result"): the graph, and the table with the same values.

use bench::{
    schedule::block_sizes,
    state::{Direction, ValueResult},
    verify::Trust,
};

use crate::{
    graph::Graph,
    note::Note,
    results_table::{Mark, Measured, notes},
    words::{
        format::{self, NOTHING},
        result as words,
    },
};

/// What stands for a value that is still to come.
const TO_COME: &str = "…";

/// The value of one size in one direction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cell {
    /// The median, without its unit, or what stands for it.
    pub(crate) speed: String,
    pub(crate) has_value: bool,
    /// Whether it did not come from the drive.
    pub(crate) is_struck: bool,
    /// Whether it is measured now.
    pub(crate) is_now: bool,
    pub(crate) marks: Vec<Mark>,
    /// The range of its repeats, or why there is none.
    pub(crate) line: Option<String>,
    /// All of it, for who does not see it.
    pub(crate) sentence: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) size: String,
    pub(crate) reading: Cell,
    pub(crate) writing: Cell,
}

/// The cards. They change when a measurement begins or ends, and never with the speed of the moment.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BlockSizes {
    pub(crate) graph: Graph,
    /// One for each size, whether it was measured or not.
    pub(crate) rows: Vec<Row>,
    pub(crate) notes: Vec<Note>,
}

impl BlockSizes {
    /// The cards of `measured`. `expected` is how fast the drive may be, for the scale before any value.
    pub(crate) fn of(measured: Measured<'_>, expected: Option<u64>) -> Self {
        let values = measured.state.results().values;
        let cell = |direction, size| cell(measured, &values, direction, size);
        Self {
            graph: Graph::over_block_sizes(&values, expected, &[]),
            rows: block_sizes()
                .into_iter()
                .map(|size| Row {
                    size: format::binary_size(size),
                    reading: cell(Direction::Reading, size),
                    writing: cell(Direction::Writing, size),
                })
                .collect(),
            notes: notes(measured),
        }
    }
}

/// The cell of `size` and `direction`, of the `values` that `measured` has.
fn cell(measured: Measured<'_>, values: &[ValueResult], direction: Direction, size: u64) -> Cell {
    let is_now = measured
        .job()
        .is_some_and(|job| job.shape.block_size == size && Direction::of(job.work) == direction);
    let value = values
        .iter()
        .find(|value| value.id.direction == direction && value.id.shape.block_size == size);
    let rounds = measured.rounds();
    let repeats = value.map_or(0, |value| value.summary.repeats);
    let now = is_now.then(|| words::repeat_now(repeats + 1, rounds));
    let Some(value) = value else {
        let (speed, line) = if measured.is_running {
            (TO_COME, words::waiting())
        } else {
            (NOTHING, words::not_measured())
        };
        return Cell {
            speed: speed.to_owned(),
            has_value: false,
            is_struck: false,
            is_now,
            marks: Vec::new(),
            line: None,
            sentence: words::sentence(direction, &[now.unwrap_or(line)]),
        };
    };
    let summary = value.summary;
    let is_struck = value.trust == Trust::NotFromDrive;
    let marks = Mark::of(value);
    let mut parts = words::value(summary, None, &marks);
    parts.extend(now);
    Cell {
        speed: format::speed(summary.median),
        has_value: true,
        is_struck,
        is_now,
        line: Some(if is_struck {
            words::mark(Mark::NotFromDrive)
        } else if repeats < rounds {
            words::fewer_short(repeats, rounds)
        } else {
            format::left_to_right(&words::range(summary))
        }),
        sentence: words::sentence(direction, &parts),
        marks,
    }
}
