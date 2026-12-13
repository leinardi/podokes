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

//! The text of a result for a forum (ui.md, "Text for forums"): plain text whose columns are made with spaces, for a
//! block of code.

use bench::{
    schedule::{BLOCK_SIZE_DEPTH, block_sizes},
    state::Direction,
    test::{Kind, Shape, Workload},
};

use super::{
    Shared,
    card::{normal_files, of_drive, write_sentence},
};
use crate::{
    results_table::rounds,
    words::{
        format::binary_size,
        place, result, run, share as words,
        summary::{cell, fewer, full_speeds},
    },
};

/// The spaces between two columns.
const BETWEEN: usize = 2;

/// The text of `shared`, with the `note` if it is to be in it.
pub(crate) fn text(shared: &Shared, note: Option<&str>) -> String {
    let mut head = vec![
        words::podokes(shared.podokes.as_deref()),
        words::kind_in_text(shared),
    ];
    head.extend(words::failure(shared));
    head.push(place::day(shared.started_ms));
    head.extend(note.map(words::note_in_text));
    let mut lines = vec![
        place::line(&head),
        place::line(&[words::model(&shared.model), words::place(shared)]),
        String::new(),
    ];
    match (&shared.write, shared.test.kind) {
        (Some(write), _) => {
            lines.push(write_sentence(write));
            lines.push(words::amounts_in_text(shared, write));
        }
        (None, Kind::Quick(_)) => lines.extend(quick(shared)),
        (None, Kind::BlockSizes | Kind::SustainedWrite(_)) => lines.extend(blocks(shared)),
    }
    lines.extend([
        String::new(),
        words::sentence(&words::evidence_in_text(shared.evidence, shared.test.kind)),
        words::sentence(&words::measured_with(shared.fio)),
    ]);
    lines.join("\n")
}

fn head(first: String) -> [String; 3] {
    [
        first,
        result::direction(Direction::Reading),
        result::direction(Direction::Writing),
    ]
}

fn quick(shared: &Shared) -> Vec<String> {
    let rounds = usize::from(rounds(shared.test));
    let mut rows = vec![head(String::new())];
    for workload in Workload::ALL {
        let shape = workload.shape();
        let value = |direction| cell(of_drive(shared, shape, direction));
        rows.push([
            run::workload(workload),
            value(Direction::Reading),
            value(Direction::Writing),
        ]);
        let normal = normal_files(shared, shape).map(|normal| words::normal_files_in_text(&normal));
        rows.push([
            format!("  {}", words::code(shape)),
            String::new(),
            normal.unwrap_or_default(),
        ]);
    }
    let mut lines = vec![words::median_with_range(rounds)];
    lines.extend(table(&rows));
    lines.extend(fewer(shared.test.kind, &shared.results(), rounds));
    lines
}

fn blocks(shared: &Shared) -> Vec<String> {
    let rounds = usize::from(rounds(shared.test));
    let mut rows = vec![head(words::block_size())];
    rows.extend(block_sizes().map(|size| {
        let shape = Shape::sequential(size, BLOCK_SIZE_DEPTH);
        let value = |direction| words::median_in_text(of_drive(shared, shape, direction));
        [
            binary_size(size),
            value(Direction::Reading),
            value(Direction::Writing),
        ]
    }));
    let mut lines = vec![words::median(rounds)];
    lines.extend(table(&rows));
    lines.extend(fewer(shared.test.kind, &shared.results(), rounds));
    if let Some(found) = shared.full_speeds {
        lines.extend([String::new(), full_speeds(found)]);
    }
    lines
}

/// `rows` as lines: the first column from the left, the others to the right, each as wide as its longest cell. No line
/// ends with a space.
fn table(rows: &[[String; 3]]) -> Vec<String> {
    let width = |column: usize| {
        let lengths = rows.iter().map(|row| row[column].chars().count());
        lengths.max().unwrap_or(0)
    };
    let [names, reading, writing] = [width(0), width(1) + BETWEEN, width(2) + BETWEEN];
    let line = |[name, one, other]: &[String; 3]| {
        let line = format!("{name:<names$}{one:>reading$}{other:>writing$}");
        line.trim_end().to_owned()
    };
    rows.iter().map(line).collect()
}
