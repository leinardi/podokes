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

use std::time::Duration;

use bench::{
    analysis::{Drop, Summary},
    schedule::{BLOCK_SIZE_DEPTH, Folder},
    test::Shape,
    verify::Unverified,
};

use super::*;

const MB: u64 = 1_000_000;

fn value(size: u64, direction: Direction, median: u64) -> ValueResult {
    ValueResult {
        id: ValueId {
            folder: Folder::Drive,
            shape: Shape::sequential(size, BLOCK_SIZE_DEPTH),
            direction,
        },
        summary: Summary {
            median,
            lowest: median,
            highest: median,
            repeats: 3,
        },
        trust: Trust::Verified,
        varied_a_lot: false,
        other_activity: false,
        limited_by_processor: false,
    }
}

fn both() -> Vec<ValueResult> {
    let of = |direction, top: u64| {
        (1_u64..)
            .zip(block_sizes())
            .map(move |(number, size)| value(size, direction, top * number / 13))
    };
    of(Direction::Reading, 390 * MB)
        .chain(of(Direction::Writing, 260 * MB))
        .collect()
}

fn labels(ticks: &[Tick]) -> Vec<&str> {
    ticks.iter().map(|tick| tick.label.as_str()).collect()
}

#[test]
fn block_sizes_have_two_lines_on_one_scale() {
    let small = Small::block_sizes(&both());
    assert_eq!(labels(&small.scale), ["0", "250", "500"]);
    assert_eq!(
        labels(&small.ticks),
        ["4\u{a0}KiB", "64\u{a0}KiB", "1\u{a0}MiB", "16\u{a0}MiB"]
    );
    let [reading, writing] = small.lines.as_slice() else {
        panic!("two lines");
    };
    assert!(!reading.is_dashed && writing.is_dashed && !small.is_filled);
    let spots = &reading.pieces[0];
    assert_eq!(
        (spots.len(), spots[0].along, spots[12].along),
        (13, 0.0, 1.0)
    );
    assert!((spots[12].height - 0.78).abs() < 1e-9);
    assert!((writing.pieces[0][12].height - 0.52).abs() < 1e-9);
}

/// A line is drawn when every size has a value of the drive; one that is only not verified is one.
#[test]
fn a_direction_with_a_hole_has_no_line() {
    let is_dashed = |values: &[ValueResult]| -> Vec<bool> {
        let lines = Small::block_sizes(values).lines;
        lines.iter().map(|line| line.is_dashed).collect()
    };
    let mut values = both();
    values[3].trust = Trust::NotFromDrive;
    assert_eq!(is_dashed(&values), [true]);
    values[3].trust = Trust::NotVerified(Unverified::NoDrive);
    assert_eq!(is_dashed(&values), [false, true]);
    values.remove(3);
    assert_eq!(is_dashed(&values), [true]);
    values.pop();
    assert_eq!(is_dashed(&values), Vec::<bool>::new());
}

#[test]
fn a_write_has_pieces_between_its_gaps_and_the_place_of_its_drop() {
    let mut stretches = vec![Stretch::Second(200 * MB); 60];
    stretches.push(Stretch::Gap {
        time: Duration::from_secs(10),
        bytes: None,
    });
    stretches.extend([Stretch::Second(50 * MB); 50]);
    let drop = Drop {
        after: Duration::from_mins(1),
        written: 12_000 * MB,
        level_before: 200 * MB,
        speed_after: 50 * MB,
    };
    let small = Small::over_time(&stretches, Some(&drop));
    assert!(small.is_filled);
    assert_eq!(small.fall, Some(0.5));
    let [line] = small.lines.as_slice() else {
        panic!("one line");
    };
    assert_eq!(line.pieces.len(), 2);
    assert!(small.ticks.len() <= MOST_LABELS && small.ticks.len() > 1);
    assert_eq!(Small::over_time(&stretches, None).fall, None);
    // Hours have as few labels.
    let long = vec![Stretch::Second(MB); 4 * 3600];
    let small = Small::over_time(&long, None);
    assert!(small.ticks.len() <= MOST_LABELS && small.ticks.len() > 1);
}
