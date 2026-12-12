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

use super::{super::tests::value, *};

fn seconds(speeds: &[u64]) -> Vec<Stretch> {
    speeds
        .iter()
        .map(|speed| Stretch::Second(speed * MB))
        .collect()
}

const fn gap(bytes: Option<u64>) -> Stretch {
    Stretch::Gap {
        time: Duration::from_secs(4),
        bytes,
    }
}

fn labels(ticks: &[Tick]) -> Vec<&str> {
    ticks.iter().map(|tick| &*tick.label).collect()
}

fn writes(runs: &[&Amounts]) -> Graph {
    let named: Vec<(String, &Amounts)> =
        runs.iter().map(|run| ("A run".to_owned(), *run)).collect();
    Graph::overlaid_writes(&named)
}

/// How many spots each piece of the overlay `index` has.
fn pieces(graph: &Graph, index: usize) -> Vec<usize> {
    graph.overlays[index].pieces.iter().map(Vec::len).collect()
}

/// Four writes that fall after 10, 20, 30 and 40 GB.
pub(crate) fn four_writes() -> Graph {
    let runs = [20, 40, 60, 80].map(|before| {
        let mut speeds = vec![500; before];
        speeds.extend(vec![100 + before as u64; 100]);
        Amounts::of(&seconds(&speeds))
    });
    writes(&runs.each_ref())
}

/// Four runs of block sizes, each slower than the one before.
pub(crate) fn four_block_sizes() -> Graph {
    let runs: Vec<Vec<ValueResult>> = [500, 420, 340, 260]
        .map(|most| {
            let sizes = (1..).zip(block_sizes());
            let values = sizes.map(|(step, size): (u64, u64)| {
                value(
                    Direction::Reading,
                    size,
                    &[most * step.min(8) / 8],
                    Trust::Verified,
                )
            });
            values.collect()
        })
        .into();
    let runs: Vec<(String, &[ValueResult])> = (1..)
        .zip(&runs)
        .map(|(number, run): (u32, _)| (format!("Run {number}"), &**run))
        .collect();
    Graph::overlaid_block_sizes(&runs, Direction::Reading)
}

/// Two runs whose notes are as long as they can be.
pub(crate) fn long_labels() -> Graph {
    let amounts = Amounts::of(&seconds(&[500; 20]));
    let named =
        ["First", "Second"].map(|name| (format!("{name} {}", "note ".repeat(100)), &amounts));
    Graph::overlaid_writes(&named)
}

#[test]
fn a_size_without_a_value_is_left_out_of_its_run_alone() {
    let mut whole: Vec<ValueResult> = block_sizes()
        .iter()
        .map(|size| value(Direction::Reading, *size, &[300], Trust::Verified))
        .collect();
    whole.push(value(Direction::Writing, 4 << 10, &[900], Trust::Verified));
    let mut other = whole.clone();
    // It was never measured, and the other one is of the memory.
    other.remove(2);
    other[6].trust = Trust::NotFromDrive;
    other[6].summary.median = 9_000 * MB;
    let runs = [("One".to_owned(), &*whole), ("Other".to_owned(), &*other)];
    let graph = Graph::overlaid_block_sizes(&runs, Direction::Reading);
    assert_eq!(pieces(&graph, 0), [13]);
    assert_eq!(pieces(&graph, 1), [2, 4, 5]);
    assert_eq!(
        (
            graph.overlays[0].markers.len(),
            graph.overlays[1].markers.len()
        ),
        (13, 11)
    );
    // Neither that value nor one of the other direction makes the scale.
    assert_eq!(labels(&graph.scale).last(), Some(&"500"));
    assert_eq!(graph.summary, "Block-size curves of 2 runs, reading.");
    assert_eq!(graph.axis, "Block size");
    let alone = Graph::overlaid_block_sizes(&runs[..1], Direction::Reading);
    assert_eq!(alone.overlays[0], graph.overlays[0]);
    let writing = Graph::overlaid_block_sizes(&runs, Direction::Writing);
    assert_eq!(
        (pieces(&writing, 0), pieces(&writing, 1)),
        (vec![1], vec![1])
    );
    assert_eq!(writing.summary, "Block-size curves of 2 runs, writing.");
}

#[test]
fn the_axis_ends_at_the_step_after_the_most_that_was_written() {
    for (gigabytes_in_tenths, ticks, axis) in [
        (
            510,
            vec!["0", "10", "20", "30", "40", "50", "60"],
            "The drive wrote, GB",
        ),
        (13, vec!["0", "0.5", "1", "1.5"], "The drive wrote, GB"),
        (
            6,
            vec!["0", "0.1", "0.2", "0.3", "0.4", "0.5", "0.6"],
            "The drive wrote, GB",
        ),
        (
            2,
            vec!["0", "50", "100", "150", "200"],
            "The drive wrote, MB",
        ),
        (
            70_000,
            vec!["0", "2,000", "4,000", "6,000", "8,000"],
            "The drive wrote, GB",
        ),
    ] {
        let graph = writes(&[&Amounts::of(&[Stretch::Second(
            gigabytes_in_tenths * 100 * MB,
        )])]);
        assert_eq!((labels(&graph.ticks), &*graph.axis), (ticks, axis));
    }
    // Without a byte there is still an axis.
    assert_eq!(labels(&writes(&[&Amounts::of(&[])]).ticks), ["0", "1"]);
}

#[test]
fn a_write_is_drawn_against_what_the_drive_wrote() {
    let short = Amounts::of(&seconds(&[100, 100]));
    let long = Amounts::of(&seconds(&[400, 0, 400]));
    let graph = writes(&[&short, &long]);
    assert_eq!(
        graph.summary,
        "Speed against what the drive wrote, for 2 sustained writes."
    );
    let along = |index: usize| -> Vec<f64> {
        let piece = &graph.overlays[index].pieces[0];
        piece
            .iter()
            .map(|spot| (spot.along * 1_000.0).round() / 1_000.0)
            .collect()
    };
    // The axis ends at 800 MB. A second without a byte goes down at its place.
    assert_eq!(along(0), [0.0, 0.125, 0.25]);
    assert_eq!(along(1), [0.0, 0.5, 0.5, 1.0]);
    assert_eq!(graph.overlays[0].markers, [graph.overlays[0].pieces[0][2]]);
    assert_eq!(
        graph
            .legend
            .iter()
            .map(|(sample, _)| *sample)
            .collect::<Vec<_>>(),
        [Sample::Line(Look::First), Sample::Line(Look::Dashed)]
    );
}

#[test]
fn the_gap_of_one_run_changes_nothing_of_another() {
    let whole = Amounts::of(&seconds(&[500; 20]));
    let mut open = seconds(&[500; 8]);
    open.push(gap(Some(2_000 * MB)));
    open.extend(seconds(&[500; 6]));
    let mut cut = open.clone();
    cut[8] = gap(None);
    let (open, cut) = (Amounts::of(&open), Amounts::of(&cut));
    assert_eq!(
        (whole.cut, open.cut, cut.cut),
        (None, None, Some(Cut::GoesOn))
    );
    assert_eq!((open.written(), cut.written()), (9_000 * MB, 4_000 * MB));

    // Nothing is known after this one.
    let lost = Amounts::of(&[Stretch::Second(MB), gap(Some(MB)), gap(None)]);
    assert_eq!((lost.cut, lost.written()), (Some(Cut::AtTheEnd), 2 * MB));

    let alone = writes(&[&whole]);
    let graph = writes(&[&whole, &open, &cut]);
    assert_eq!(graph.overlays[0], alone.overlays[0]);
    assert_eq!(graph.ticks, alone.ticks);
    assert_eq!(
        (pieces(&graph, 1), pieces(&graph, 2)),
        (vec![9, 7], vec![9])
    );
    // What follows the gap is where it belongs, and the end of the other is at the gap.
    let first = graph.overlays[1].pieces[1][0];
    assert!((first.along - 0.6).abs() < 1e-9, "{first:?}");
    assert!((graph.overlays[2].markers[0].along - 0.4).abs() < 1e-9);
}

#[test]
fn a_part_of_a_write_has_the_speeds_of_its_seconds() {
    let mut stretches = seconds(&[300, 300, 0, 100]);
    let whole = Amounts::of(&stretches);
    let speeds = |amounts: &Amounts, from: u64, to: u64| {
        let speeds = amounts.speeds(from * MB, to * MB)?;
        Some(speeds.iter().map(|speed| speed / MB).collect::<Vec<u64>>())
    };
    // A second that is in two parts counts in both, and one without a byte where the write stood.
    assert_eq!(speeds(&whole, 0, 250), Some(vec![300]));
    assert_eq!(speeds(&whole, 250, 500), Some(vec![300, 300]));
    assert_eq!(speeds(&whole, 500, 750), Some(vec![300, 0, 100]));
    assert_eq!(speeds(&whole, 750, 1_000), None);
    assert_eq!(speeds(&whole, 600, 700), Some(vec![100]));
    stretches.insert(1, gap(Some(100 * MB)));
    let open = Amounts::of(&stretches);
    assert_eq!(speeds(&open, 0, 300), Some(vec![300]));
    assert_eq!(speeds(&open, 300, 600), None);
    assert_eq!(speeds(&open, 400, 600), Some(vec![300]));
}

#[test]
fn a_long_write_is_thinned_and_keeps_its_ends() {
    let graph = writes(&[&Amounts::of(&seconds(&vec![500; 5_000]))]);
    let lines = graph.overlays[0].lines(820.0);
    assert!(lines[0].len() <= 600, "{}", lines[0].len());
    assert_eq!(lines[0].last(), graph.overlays[0].markers.first());
}

#[test]
fn four_runs_differ_by_more_than_their_colour() {
    for graph in [four_writes(), four_block_sizes()] {
        let looks: Vec<Look> = graph.overlays.iter().map(|overlay| overlay.look).collect();
        assert_eq!(looks, Look::OF_RUNS);
    }
    for (index, one) in Look::OF_RUNS.iter().enumerate() {
        for other in &Look::OF_RUNS[index + 1..] {
            assert_ne!(one.dash(), other.dash());
            assert_ne!(one.marker(), other.marker());
        }
    }
}
