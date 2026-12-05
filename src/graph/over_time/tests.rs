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

use bench::analysis::{Course, course};

use super::*;

const MB: u64 = 1_000_000;
const TWO_MINUTES: Duration = Duration::from_mins(2);

fn seconds(speeds: &[u64]) -> Vec<Stretch> {
    speeds
        .iter()
        .map(|speed| Stretch::Second(speed * MB))
        .collect()
}

fn found(speeds: &[u64]) -> Option<Drop> {
    let speeds: Vec<u64> = speeds.iter().map(|speed| speed * MB).collect();
    match course(&speeds) {
        Course::Dropped(drop) => Some(drop),
        Course::NoDrop | Course::TooLate | Course::TooShort => None,
    }
}

fn ended(speeds: &[u64]) -> Graph {
    let progress = Progress::Ended {
        sentence: "What it says.",
    };
    Graph::over_time(&seconds(speeds), found(speeds), progress)
}

const fn limits(bytes: u64) -> Progress<'static> {
    Progress::Running {
        time: TWO_MINUTES,
        bytes,
        expected: Some(460 * MB),
    }
}

/// A write that falls from 500 to 200 MB/s after `before` seconds and goes on for `after` more.
pub(crate) fn dropped(before: usize, after: usize) -> Graph {
    let mut speeds = vec![500; before];
    speeds.extend(vec![200; after]);
    let graph = ended(&speeds);
    assert!(graph.curve.as_ref().expect("a curve").fall.is_some());
    graph
}

/// One of 12 s.
pub(crate) fn short() -> Graph {
    ended(&[500, 450, 480, 510, 300, 490, 500, 20, 480, 500, 510, 470])
}

/// One that runs: 30 s with a gap in it.
pub(crate) fn running() -> Graph {
    let mut stretches = seconds(&[450; 12]);
    stretches.push(Stretch::Gap {
        time: Duration::from_millis(5_400),
        bytes: Some(2_000 * MB),
    });
    stretches.extend(seconds(&[480; 12]));
    Graph::over_time(&stretches, None, limits(103_000 * MB))
}

fn curve(graph: &Graph) -> &Curve {
    graph.curve.as_ref().expect("a curve")
}

fn labels(ticks: &[Tick]) -> Vec<String> {
    ticks
        .iter()
        .map(|tick| tick.label.replace('\u{a0}', " "))
        .collect()
}

fn is_near(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-9
}

/// Gaps stand where they were: before the first second, between two and after the last.
#[test]
fn a_write_is_its_seconds_and_the_gaps_between_them() {
    let gap = |after, bytes| Gap {
        after,
        time: Duration::from_millis(700),
        bytes,
    };
    let as_gap = |bytes| Stretch::Gap {
        time: Duration::from_millis(700),
        bytes,
    };
    let known = [gap(0, Some(1)), gap(2, Some(2)), gap(3, Some(3))];
    let all = stretches(&[10, 20, 30], &known);
    assert_eq!(
        all,
        [
            as_gap(Some(1)),
            Stretch::Second(10),
            Stretch::Second(20),
            as_gap(Some(2)),
            Stretch::Second(30),
            as_gap(Some(3)),
        ]
    );
    assert_eq!(written(&all), Some(66));
    let all = stretches(&[10, 20], &[gap(1, None)]);
    assert_eq!(
        all,
        [Stretch::Second(10), as_gap(None), Stretch::Second(20)]
    );
    assert_eq!(written(&all), None);
    assert_eq!(stretches(&[], &[]), []);
    assert_eq!(written(&[]), Some(0));
}

#[test]
fn without_a_second_there_is_the_box_alone() {
    let graph = Graph::over_time(&[], None, limits(100_000 * MB));
    let drawn = curve(&graph);
    assert_eq!(drawn.lines(820.0), Vec::<Vec<Spot>>::new());
    assert!(is_near(drawn.now, 0.0) && drawn.limit.is_some());
    assert_eq!(graph.nearest(0.5), None);
    // The scale has room for what is expected.
    assert_eq!(labels(&graph.scale).last().expect("a scale"), "1,000");
    assert_eq!(
        labels(&graph.ticks),
        ["0 s", "30 s", "1 min", "1½ min", "2 min"]
    );
    // One that ended without a second is no division by zero.
    let nothing = ended(&[]);
    assert_eq!(labels(&nothing.ticks), ["0 s"]);
    assert_eq!(curve(&nothing).limit, None);
}

#[test]
fn a_short_write_has_its_seconds_on_the_axis() {
    let graph = ended(&[100, 200, 150]);
    assert_eq!(labels(&graph.ticks), ["0 s", "1 s", "2 s", "3 s"]);
    let lines = curve(&graph).lines(820.0);
    // The line begins where the first second does.
    let along: Vec<f64> = lines[0].iter().map(|spot| spot.along).collect();
    for (along, expected) in along.iter().zip([0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]) {
        assert!(is_near(*along, expected), "{along}");
    }
    assert!(is_near(lines[0][0].height, lines[0][1].height));
    // 224 MB/s fit below 250.
    assert!(is_near(lines[0][2].height, 200.0 / 250.0));
    let one = ended(&[100]);
    assert_eq!(curve(&one).lines(820.0)[0].len(), 2, "a line, not a dot");
    assert_eq!(
        graph.summary,
        "Speed over time of the sustained write, 3 s. The drive wrote 450 MB. What it says. The speed every 10 seconds is listed below the graph."
    );
}

#[test]
fn the_axis_has_at_most_six_steps() {
    for end in (1..=14_400).step_by(7).chain([14_400]) {
        let ticks = ticks(end * 1_000);
        assert!((2..=7).contains(&ticks.len()), "{end}: {}", ticks.len());
        assert!(ticks.iter().all(|tick| tick.at <= 1.0));
    }
    assert_eq!(
        labels(&ticks(14_400_000)),
        ["0 s", "60 min", "120 min", "180 min", "240 min"]
    );
    assert_eq!(
        labels(&ticks(80_000)),
        ["0 s", "15 s", "30 s", "45 s", "1 min", "1 min 15 s"]
    );
}

/// Four hours with a dip and a peak of one second each.
#[test]
fn a_long_write_is_thinned_and_loses_no_dip_and_no_peak() {
    let mut speeds = vec![400; 14_400];
    speeds[5_003] = 20;
    speeds[9_998] = 900;
    let graph = ended(&speeds);
    let height = |speed: u64| share(speed, 2_000);
    assert_eq!(labels(&graph.scale).last().expect("a scale"), "2,000");
    for (width, most) in [(820.0, 600), (599.0, 300)] {
        let lines = curve(&graph).lines(width);
        let [line] = lines.as_slice() else {
            panic!("one line")
        };
        assert!(line.len() <= most, "{}", line.len());
        assert!(line.is_sorted_by(|one, next| one.along < next.along));
        for (index, speed) in [(5_003, 20), (9_998, 900)] {
            let spot = Spot {
                along: share(index + 1, 14_400),
                height: height(speed),
            };
            assert!(line.contains(&spot), "{speed} at {width}");
        }
        assert!(is_near(line[0].along, 0.0) && is_near(line[line.len() - 1].along, 1.0));
    }
    // With speeds that all differ it has as many points as it may, and no more.
    let varied: Vec<u64> = (0..14_400)
        .map(|second| 300 + second * 7_919 % 200)
        .collect();
    let graph = ended(&varied);
    let count = |width| curve(&graph).lines(width)[0].len();
    assert!((500..=600).contains(&count(820.0)), "{}", count(820.0));
    assert!((250..=300).contains(&count(400.0)), "{}", count(400.0));
    // The control: 599 seconds are drawn as they are.
    assert_eq!(curve(&ended(&varied[..599])).lines(820.0)[0].len(), 600);
}

/// Gaps cut the line in pieces, each with its own ends.
#[test]
fn a_long_write_with_gaps_has_no_more_points() {
    for piece in [17, 300, 448, 449, 7_000] {
        let gap = Stretch::Gap {
            time: Duration::from_secs(1),
            bytes: Some(0),
        };
        let stretches: Vec<Stretch> = (0..14_400_u64)
            .map(|second| match second % piece {
                0 => gap,
                rest => Stretch::Second((300 + rest * 7_919 % 200) * MB),
            })
            .collect();
        let graph = Graph::over_time(&stretches, None, Progress::Ended { sentence: "" });
        let pieces = curve(&graph).runs.len();
        for (width, most) in [(820.0, 600), (400.0, 300)] {
            let lines = curve(&graph).lines(width);
            assert_eq!(lines.len(), pieces, "no piece is lost");
            let count: usize = lines.iter().map(Vec::len).sum();
            let most = if pieces < 50 { most } else { most + 4 * pieces };
            assert!(count <= most, "{count}: {piece}, {width}");
        }
    }
}

/// A hundred seconds alone between gaps, and then hours without one.
#[test]
fn many_short_pieces_leave_a_long_one_its_shape() {
    let gap = Stretch::Gap {
        time: Duration::from_secs(1),
        bytes: Some(0),
    };
    let mut stretches = Vec::new();
    for second in seconds(&[400; 200]) {
        stretches.extend([second, gap]);
    }
    let mut speeds: Vec<u64> = (0..14_000)
        .map(|second| 300 + second * 7_919 % 200)
        .collect();
    speeds[5_003] = 20;
    speeds[9_998] = 900;
    stretches.extend(seconds(&speeds));
    let graph = Graph::over_time(&stretches, None, Progress::Ended { sentence: "" });
    let end = 14_400;
    for (width, least) in [(820.0, 280), (400.0, 140)] {
        let lines = curve(&graph).lines(width);
        assert_eq!(lines.len(), 201);
        let long = lines.last().expect("the long one");
        assert!(long.len() >= least, "{} at {width}", long.len());
        for (index, speed) in [(5_003, 20), (9_998, 900)] {
            let along = share(400 + index + 1, end);
            let height = share(speed, 2_000);
            assert!(long.contains(&Spot { along, height }), "{speed} at {width}");
        }
    }
}

#[test]
fn a_gap_is_open_in_the_line_and_says_nothing() {
    let graph = running();
    let drawn = curve(&graph);
    let lines = drawn.lines(820.0);
    assert_eq!(lines.iter().map(Vec::len).collect::<Vec<_>>(), [13, 13]);
    let end = 120_000;
    assert!(is_near(lines[0][12].along, share(12_000, end)));
    assert!(is_near(lines[1][0].along, share(17_400, end)));
    let readout = |milliseconds| {
        let index = graph.nearest(share(milliseconds, end)).expect("a second");
        graph.readout(index).expect("a readout")
    };
    let rows = |milliseconds| -> Vec<String> {
        let rows = readout(milliseconds).rows;
        rows.into_iter().map(|(_, value)| value).collect()
    };
    assert_eq!(rows(12_000), ["450 MB/s", "5.4 GB"]);
    assert_eq!(rows(15_000), ["—", "7.4 GB"]);
    assert_eq!(readout(15_000).title, "\u{2066}12 s–17 s\u{2069}");
    assert_eq!(rows(18_400), ["480 MB/s", "7.9 GB"]);
    // After a gap whose bytes are not known, nobody knows how much the drive wrote.
    let mut stretches = seconds(&[100; 3]);
    stretches.push(Stretch::Gap {
        time: Duration::from_secs(2),
        bytes: None,
    });
    stretches.extend(seconds(&[100; 3]));
    let graph = Graph::over_time(&stretches, None, limits(500 * MB));
    let last = graph.readout(graph.nearest(1.0).expect("a second"));
    let last = last.expect("a readout");
    assert_eq!(last.rows[0].1, "100 MB/s");
    assert_eq!(last.rows[1].1, "—");
    assert_eq!(
        graph.summary,
        "Speed over time of the sustained write, 8 s."
    );
    // Nor when it will have written its amount: the box ends with the time.
    assert!(is_near(curve(&graph).now, share(8, 120)));
}

#[test]
fn the_pointer_finds_the_second_that_ends_nearest() {
    let graph = ended(&[100, 200, 300, 400]);
    for (at, title) in [
        (0.0, "1 s"),
        (0.3, "1 s"),
        (0.4, "2 s"),
        (0.6, "2 s"),
        (0.9, "4 s"),
        (1.0, "4 s"),
    ] {
        let readout = graph.readout(graph.nearest(at).expect("a second"));
        assert_eq!(readout.expect("a readout").title, title, "{at}");
    }
    assert_eq!(graph.readout(4), None);
}

#[test]
fn the_box_ends_at_the_limit_that_comes_first() {
    let now = |bytes: u64, count: usize| {
        let graph = Graph::over_time(&seconds(&vec![100; count]), None, limits(bytes * MB));
        curve(&graph).now
    };
    // 100 MB/s for 10 s: 120 s for the time, 40 s for 4 GB.
    assert!(is_near(now(100_000, 10), 10.0 / 120.0));
    assert!(is_near(now(4_000, 10), 10.0 / 40.0));
    // One that outlives the estimate has the time again, and one that outlives the time has no box.
    assert!(is_near(now(4_000, 40), 40.0 / 120.0));
    assert!(is_near(now(100_000, 121), 1.0));
}

#[test]
fn a_drop_has_its_line_and_its_levels() {
    let graph = dropped(60, 40);
    let drawn = curve(&graph);
    let fall = drawn.fall.as_ref().expect("a drop");
    assert!(is_near(fall.at, 0.6) && !fall.is_early());
    assert_eq!(fall.label, "Fell after about 30 GB");
    assert_eq!(fall.before.label, "500 MB/s");
    assert_eq!(fall.after.label, "200 MB/s");
    assert!(is_near(fall.before.height, 0.5) && is_near(fall.after.height, 0.2));
    // In the first 15 % the level before it is named beside it.
    let early = dropped(12, 100);
    let fall = curve(&early).fall.as_ref().expect("a drop");
    assert!(fall.is_early());
    assert_eq!(fall.before.label, "Before: 500 MB/s");
    // While the write goes on, the summary names it.
    let mut speeds = vec![500; 60];
    speeds.extend([200; 40]);
    let live = Graph::over_time(&seconds(&speeds), found(&speeds), limits(100_000 * MB));
    assert_eq!(
        live.summary,
        "Speed over time of the sustained write, 1 min 40 s. The drive wrote 38 GB. The speed fell after about 30 GB."
    );
    assert!(curve(&live).limit.is_some() && curve(&graph).limit.is_none());
}

/// The labels of a drop at `at`, of these levels, as the widget wishes them, in letters `size` as large as usual.
fn wishes(plot: &Plot, at: f64, (before, after): (f64, f64), size: f32) -> Vec<Label> {
    let label = |left: f32, top: f32, width: f32| Label {
        left,
        top,
        width: width.min(plot.right - plot.left),
        height: 14.0 * size,
    };
    let (fell, level, limit) = (150.0 * size, 60.0 * size, 28.0 * size);
    let before_left = if at < EARLY {
        plot.x(at) + 2.0 * GAP
    } else {
        plot.left + GAP
    };
    vec![
        label(beside_fall(at, fell, plot), plot.top, fell),
        label(before_left, plot.y(before) - 14.0 * size, level * 1.6),
        label(plot.right - GAP - level, plot.y(after) - 14.0 * size, level),
        label(plot.right - GAP - limit, plot.bottom - 14.0 * size, limit),
    ]
}

#[test]
fn no_two_labels_touch() {
    for width in [280.0, 336.0, 820.0] {
        for size in [1.0, 1.25, 2.0] {
            let plot = Plot::of(width, 14.0 * size, 40.0 * size);
            for at in [0.02, 0.1, 0.16, 0.5, 0.61, 0.7, 0.95] {
                for levels in [(0.9, 0.6), (0.45, 0.3), (0.98, 0.02), (0.1, 0.05)] {
                    let placed = apart(&wishes(&plot, at, levels, size), &plot);
                    for (index, label) in placed.iter().enumerate() {
                        let what = format!("{index} at {at}, {levels:?}, {width}, {size}");
                        assert!(label.left >= plot.left && label.top >= plot.top, "{what}");
                        assert!(label.left + label.width <= plot.right + 0.01, "{what}");
                        assert!(label.top + label.height <= plot.bottom + 0.01, "{what}");
                        let others = &placed[..index];
                        assert!(!others.iter().any(|other| label.touches(other)), "{what}");
                    }
                }
            }
        }
    }
    // One that has room stays where it stands best.
    let plot = Plot::of(820.0, 14.0, 40.0);
    let best = wishes(&plot, 0.5, (0.5, 0.2), 1.0);
    assert_eq!(apart(&best, &plot), best);
}

#[test]
fn the_label_of_a_drop_is_on_the_side_with_room() {
    let plot = Plot::of(820.0, 14.0, 40.0);
    assert!(beside_fall(0.5, 150.0, &plot) > plot.x(0.5));
    assert!(beside_fall(0.61, 150.0, &plot) + 150.0 < plot.x(0.61));
    // Where the other side alone has room, it is there.
    let narrow = Plot::of(306.0, 14.0, 40.0);
    assert!(beside_fall(0.6, 130.0, &narrow) + 130.0 < narrow.x(0.6));
    assert!(
        beside_fall(0.62, 200.0, &narrow) > narrow.x(0.62),
        "neither"
    );
}

#[test]
fn the_line_of_a_drop_does_not_go_through_a_label() {
    let plot = Plot::of(820.0, 14.0, 40.0);
    let label = |left, top| Label {
        left,
        top,
        width: 100.0,
        height: 14.0,
    };
    let whole = vec![(plot.top, plot.bottom)];
    assert_eq!(between(400.0, &[], &plot), whole);
    assert_eq!(between(400.0, &[label(410.0, 50.0)], &plot), whole);
    let labels = [label(350.0, 100.0), label(380.0, plot.top)];
    assert_eq!(
        between(400.0, &labels, &plot),
        [(plot.top + 14.0, 100.0), (114.0, plot.bottom)]
    );
}

/// The median of each 10 s, and a last row for what is left.
#[test]
fn the_list_has_a_row_for_every_ten_seconds() {
    let row = |until, speed, written| Ten {
        until: Duration::from_secs(until),
        speed: Some(speed * MB),
        written: Some(written * MB),
    };
    let speeds = [[10; 6].as_slice(), &[0; 4], &[20; 10], &[30, 50, 70]].concat();
    assert_eq!(
        tens(&seconds(&speeds)),
        [row(10, 10, 60), row(20, 20, 260), row(23, 50, 410)]
    );
    assert_eq!(tens(&seconds(&[7])), [row(1, 7, 7)]);
    assert_eq!(tens(&[]), []);
    assert_eq!(tens(&seconds(&vec![1; 14_400])).len(), 1_440);
}

/// A row that a gap touches has no speed, and an amount only where all of it is known.
#[test]
fn a_gap_takes_the_speeds_of_the_rows_it_is_in() {
    let with_gap = |bytes| {
        let mut parts = seconds(&[10; 8]);
        parts.push(Stretch::Gap {
            time: Duration::from_millis(5_400),
            bytes,
        });
        parts.extend(seconds(&[10; 20]));
        let rows = tens(&parts);
        assert_eq!(rows.last().expect("a row").until.as_millis(), 33_400);
        let speeds: Vec<bool> = rows.iter().map(|row| row.speed.is_some()).collect();
        assert_eq!(speeds, [false, false, true, true]);
        rows.iter()
            .map(|row| row.written.map(|bytes| bytes / MB))
            .collect::<Vec<_>>()
    };
    // The first row ends within the gap. The third ends within a second, which counts in the next.
    assert_eq!(
        with_gap(Some(54 * MB)),
        [
            None,
            Some(80 + 54 + 60),
            Some(80 + 54 + 160),
            Some(80 + 54 + 200)
        ]
    );
    assert_eq!(with_gap(None), [None; 4]);

    // Less than a second is no row of its own.
    let mut parts = seconds(&[10; 20]);
    parts.push(Stretch::Gap {
        time: Duration::from_millis(400),
        bytes: Some(MB),
    });
    let rows = tens(&parts);
    let ends: Vec<u128> = rows.iter().map(|row| row.until.as_millis()).collect();
    assert_eq!(ends, [10_000, 20_400]);
    assert_eq!((rows[1].speed, rows[1].written), (None, Some(201 * MB)));
}
