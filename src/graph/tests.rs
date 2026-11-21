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

use bench::{
    analysis::Summary,
    schedule::Folder,
    state::ValueId,
    test::{Access, Shape},
    verify::Unverified,
};

use super::*;

const MB: u64 = 1_000_000;

/// A value with these repeats, in MB/s.
pub(crate) fn value(
    direction: Direction,
    block_size: u64,
    repeats: &[u64],
    trust: Trust,
) -> ValueResult {
    let speeds: Vec<u64> = repeats.iter().map(|repeat| repeat * MB).collect();
    ValueResult {
        id: ValueId {
            folder: Folder::Drive,
            shape: Shape {
                access: Access::Sequential,
                block_size,
                depth: 8,
            },
            direction,
        },
        summary: Summary::of(&speeds).expect("a repeat"),
        trust,
        varied_a_lot: false,
        other_activity: false,
        limited_by_processor: false,
    }
}

/// All 13 sizes in both directions, three times: reading reaches 500 MB/s and writing 400.
pub(crate) fn curve() -> Vec<ValueResult> {
    let mut values = Vec::new();
    for (direction, most) in [(Direction::Reading, 500), (Direction::Writing, 400)] {
        for (step, size) in (1..).zip(block_sizes()) {
            let speed = most * step.min(8) / 8;
            let repeats = [speed - 10, speed, speed + 20];
            values.push(value(direction, size, &repeats, Trust::Verified));
        }
    }
    values
}

fn labels(ticks: &[Tick]) -> Vec<&str> {
    ticks.iter().map(|tick| tick.label.as_str()).collect()
}

fn runs(graph: &Graph, series: usize) -> Vec<usize> {
    graph.series[series].runs().map(|run| run.len()).collect()
}

#[test]
fn the_scale_ends_at_a_nice_number() {
    for (speed, top) in [
        (0, 1_000),
        (1_001, 2_000),
        (99 * MB, 100 * MB),
        (100 * MB, 100 * MB),
        (101 * MB, 200 * MB),
        (201 * MB, 250 * MB),
        (251 * MB, 500 * MB),
        (3_600 * MB, 5_000 * MB),
        (u64::MAX, u64::MAX),
    ] {
        assert_eq!(nice(speed), top, "{speed}");
    }
    assert_eq!(
        labels(&scale(5_000 * MB)),
        ["0", "1,000", "2,000", "3,000", "4,000", "5,000"]
    );
    assert_eq!(labels(&scale(25 * MB)), ["0", "5", "10", "15", "20", "25"]);
    assert_eq!(
        labels(&scale(5 * MB / 2)),
        ["0", "0.50", "1", "1.5", "2", "2.5"]
    );
}

#[test]
fn without_a_value_the_scale_is_what_the_drive_may_do() {
    let graph = Graph::over_block_sizes(&[], Some(460 * MB), &[]);
    assert_eq!(labels(&graph.scale).last(), Some(&"1,000"));
    assert_eq!((runs(&graph, 0), runs(&graph, 1)), (vec![], vec![]));
    assert_eq!(graph.rings, []);
    assert_eq!(graph.readouts.len(), 13);
    assert!(graph.readouts.iter().all(|readout| {
        readout.rows
            == [
                ("Reading".into(), "—".into()),
                ("Writing".into(), "—".into()),
            ]
    }));
    // Nothing is known of the drive either.
    let graph = Graph::over_block_sizes(&[], None, &[]);
    assert_eq!(graph.scale.len(), 6);
}

#[test]
fn one_size_is_a_marker_alone() {
    let values = [value(Direction::Reading, 4 << 10, &[100], Trust::Verified)];
    let graph = Graph::over_block_sizes(&values, Some(9_000 * MB), &[]);
    // The scale is that of the values now: 108 MB/s fit below 200.
    assert_eq!(labels(&graph.scale).last(), Some(&"200"));
    assert_eq!((runs(&graph, 0), runs(&graph, 1)), (vec![1], vec![]));
    let point = graph.series[0].points[0].expect("a value");
    // One repeat has no range.
    assert_eq!((point.lowest, point.highest), (point.height, point.height));
    assert!((point.height - 0.5).abs() < 1e-9 && point.along.abs() < 1e-9);
    assert_eq!(graph.readouts[0].title, "4\u{a0}KiB");
    assert_eq!(
        graph.readouts[0].rows,
        [
            ("Reading".to_owned(), "100 MB/s".to_owned()),
            ("Writing".to_owned(), "—".to_owned())
        ]
    );
}

#[test]
fn all_sizes_are_a_line_with_a_band_and_a_ring() {
    let full = [
        (Direction::Reading, 512 << 10),
        (Direction::Writing, 1 << 20),
    ];
    let graph = Graph::over_block_sizes(&curve(), None, &full);
    assert_eq!((runs(&graph, 0), runs(&graph, 1)), (vec![13], vec![13]));
    assert_eq!(labels(&graph.scale).last(), Some(&"1,000"));
    assert_eq!(
        graph.rings,
        [
            graph.series[0].points[7].expect("512 KiB"),
            graph.series[1].points[8].expect("1 MiB")
        ]
    );
    for point in graph.series.iter().flat_map(|series| &series.points) {
        let point = point.expect("a value");
        assert!(point.lowest < point.height && point.height < point.highest);
    }
    let along: Vec<f64> = graph.ticks.iter().map(|tick| tick.at).collect();
    assert!(along.is_sorted() && along[0].abs() < 1e-9 && (along[12] - 1.0).abs() < 1e-9);
    let samples: Vec<Sample> = graph.legend.iter().map(|(sample, _)| *sample).collect();
    assert_eq!(
        samples,
        [
            Sample::Line(Look::First),
            Sample::Line(Look::Second),
            Sample::Ring,
            Sample::Band
        ]
    );
    // Without a full speed nothing is explained that is not there.
    let graph = Graph::over_block_sizes(&curve(), None, &[]);
    assert!(
        graph
            .legend
            .iter()
            .all(|(sample, _)| *sample != Sample::Ring)
    );
}

#[test]
fn the_lines_differ_without_their_colour() {
    assert_ne!(Look::First.dash(), Look::Second.dash());
    assert_ne!(Look::First.marker(), Look::Second.marker());
}

/// A read that the memory answered, twenty times as fast as the drive, between two that are the drive's.
#[test]
fn a_value_from_memory_is_as_if_it_were_not_there() {
    let size = 64 << 10;
    let is_it = |value: &ValueResult| {
        value.id.direction == Direction::Reading && value.id.shape.block_size == size
    };
    let without: Vec<ValueResult> = curve().into_iter().filter(|value| !is_it(value)).collect();
    let mut with = without.clone();
    with.push(value(
        Direction::Reading,
        size,
        &[10_000, 10_100, 10_200],
        Trust::NotFromDrive,
    ));
    let graph = Graph::over_block_sizes(&with, None, &[]);
    assert_eq!(graph, Graph::over_block_sizes(&without, None, &[]));
    assert_eq!(runs(&graph, 0), [4, 8], "a gap at 64 KiB");
    assert_eq!(graph.readouts[4].rows[0].1, "—");
    // The control: a value that is only not verified is drawn.
    let trust = Trust::NotVerified(Unverified::NoDrive);
    let last = with.last_mut().expect("the value");
    last.trust = trust;
    assert_ne!(graph, Graph::over_block_sizes(&with, None, &[]));
    // When all of them are from memory, it is as before the first.
    let mut all = curve();
    for value in &mut all {
        value.trust = Trust::NotFromDrive;
    }
    assert_eq!(
        Graph::over_block_sizes(&all, Some(MB), &[]),
        Graph::over_block_sizes(&[], Some(MB), &[])
    );
}

#[test]
fn a_value_between_two_gaps_is_a_marker_alone() {
    let values: Vec<ValueResult> = curve()
        .into_iter()
        .filter(|value| ![8 << 10, 32 << 10].contains(&value.id.shape.block_size))
        .collect();
    let graph = Graph::over_block_sizes(&values, None, &[]);
    assert_eq!(runs(&graph, 0), [1, 1, 9]);
}

#[test]
fn the_plot_has_room_for_its_labels() {
    let wide = Plot::of(820.0, 12.0, 30.0);
    assert_eq!(
        wide,
        Plot {
            left: 58.0,
            top: 16.0,
            right: 806.0,
            bottom: 262.0
        }
    );
    assert!((wide.end(12.0) - 300.0).abs() < 0.01);
    let narrow = Plot::of(336.0, 12.0, 30.0);
    assert!((narrow.end(12.0) - 260.0).abs() < 0.01);
    // With large text the plot stays as high, and begins later.
    let large = Plot::of(820.0, 30.0, 90.0);
    assert!(large.left > 90.0 && large.top >= 30.0);
    assert!((large.bottom - large.top - (wide.bottom - wide.top)).abs() < 0.01);
    assert!(large.end(30.0) >= large.bottom + 60.0);

    assert!((wide.x(0.0) - wide.left).abs() < 0.01 && (wide.x(1.0) - wide.right).abs() < 0.01);
    assert!((wide.y(0.0) - wide.bottom).abs() < 0.01 && (wide.y(1.0) - wide.top).abs() < 0.01);
}

/// The labels of the 13 sizes, each `widest` wide or less, in a graph of `width`.
fn placed(width: f32, widest: f32) -> Vec<usize> {
    let plot = Plot::of(width, 12.0, 30.0);
    let labels: Vec<(f32, f32)> = Graph::over_block_sizes(&[], None, &[])
        .ticks
        .iter()
        .map(|tick| {
            // About as wide as its letters.
            let letters = u8::try_from(tick.label.chars().count()).expect("a few letters");
            (plot.x(tick.at), widest * f32::from(letters) / 7.0)
        })
        .collect();
    let places = place_labels(&labels, width);
    for (index, left) in &places {
        let right = left + labels[*index].1;
        assert!(*left >= 0.0 && right <= width, "{index} leaves the graph");
    }
    for pair in places.windows(2) {
        let right = pair[0].1 + labels[pair[0].0].1;
        assert!(
            right + GAP <= pair[1].1,
            "{pair:?} touch: {width}, {widest}"
        );
    }
    places.iter().map(|(index, _)| *index).collect()
}

#[test]
fn labels_are_left_out_when_they_would_touch() {
    assert_eq!(placed(820.0, 42.0).len(), 13);
    assert_eq!(placed(336.0, 38.0), [0, 2, 4, 6, 8, 10, 12]);
    // With large text the last one is moved in, and takes room from the one before it.
    assert_eq!(placed(336.0, 86.0), [0, 6, 12]);
    assert_eq!(placed(820.0, 120.0), [0, 3, 6, 9, 12]);
    assert_eq!(placed(336.0, 250.0), [0]);
    for width in [280.0, 336.0, 500.0, 820.0, 1200.0] {
        for widest in (20..240).step_by(5) {
            placed(width, f32::from(u8::try_from(widest).expect("small")));
        }
    }
    assert_eq!(place_labels(&[], 100.0), []);
    assert_eq!(place_labels(&[(5.0, 20.0)], 100.0), [(0, 0.0)]);
}

#[test]
fn the_pointer_finds_the_nearest_value_and_the_box_the_side_with_room() {
    let graph = Graph::over_block_sizes(&curve(), None, &[]);
    let plot = Plot::of(820.0, 12.0, 30.0);
    let nearest = |x: f64| graph.nearest(plot.along(x, 100.0)?);
    assert_eq!(nearest(58.0), Some(0));
    assert_eq!(nearest(58.0 + 748.0 / 12.0 * 0.4), Some(0));
    assert_eq!(nearest(58.0 + 748.0 / 12.0 * 0.6), Some(1));
    assert_eq!(nearest(806.0), Some(12));
    for (x, y) in [(57.0, 100.0), (807.0, 100.0), (400.0, 10.0), (400.0, 263.0)] {
        assert_eq!(plot.along(x, y), None, "{x}, {y}");
    }
    assert!(plot.beside(0.5, 120.0) > plot.x(0.5));
    assert!(plot.beside(0.7, 120.0) + 120.0 < plot.x(0.7));
    // In a narrow one with a wide box nothing leaves the graph.
    let narrow = Plot::of(280.0, 12.0, 30.0);
    for along in [0.0, 0.3, 0.6, 0.61, 1.0] {
        let left = narrow.beside(along, 200.0);
        assert!((0.0..=80.0).contains(&left), "{along}: {left}");
    }
}

#[test]
fn the_legend_wraps() {
    let widths = [100.0, 100.0, 150.0, 90.0];
    let lines = |available| -> Vec<usize> {
        let places = wrap(&widths, available, 20.0);
        places.iter().map(|(line, _)| *line).collect()
    };
    assert_eq!(lines(800.0), [0, 0, 0, 0]);
    assert_eq!(lines(300.0), [0, 0, 1, 1]);
    assert_eq!(lines(50.0), [0, 1, 2, 3]);
    assert_eq!(wrap(&[], 100.0, 20.0), []);
}
