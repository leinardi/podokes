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

//! What a graph shows (ui.md, "The Graph component") and where its parts are, without GTK: a value that is made
//! from what was measured, and the geometry that the widget draws it with.

use bench::{
    schedule::block_sizes,
    state::{Direction, ValueResult},
    verify::Trust,
};

use crate::words::{
    format::{self, NOTHING},
    graph as words, result,
};

pub(crate) mod over_time;
pub(crate) mod overlaid;
pub(crate) mod small;

pub(crate) use over_time::{Curve, Label, apart, beside_fall, between};
pub(crate) use overlaid::Overlay;

/// The parts of the scale: a line is drawn at each end of one.
const PARTS: u64 = 5;
/// The room above the highest repeat, and above the speed that is expected, in percent.
const ABOVE_MEASURED: u64 = 108;
const ABOVE_EXPECTED: u64 = 110;

/// How a line is drawn. They differ without their colour too.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// A solid line with filled circles.
    First,
    /// A dashed line with hollow squares.
    Second,
    /// Those of the second, the third and the fourth of several runs, which have colours of their own.
    Dashed,
    Dotted,
    DashDotted,
}

impl Look {
    /// Those of several runs, in the order of their time. There are no more.
    pub(crate) const OF_RUNS: [Self; 4] =
        [Self::First, Self::Dashed, Self::Dotted, Self::DashDotted];

    /// The lengths of the dashes and of the gaps between them; none for a solid line.
    pub(crate) const fn dash(self) -> &'static [f32] {
        match self {
            Self::First => &[],
            Self::Second => &[7.0, 4.0],
            Self::Dashed => &[8.0, 4.0],
            Self::Dotted => &[1.5, 3.5],
            Self::DashDotted => &[9.0, 3.0, 2.0, 3.0],
        }
    }

    pub(crate) const fn marker(self) -> Marker {
        match self {
            Self::First => Marker::FilledCircle,
            Self::Second => Marker::HollowSquare,
            Self::Dashed => Marker::FilledSquare,
            Self::Dotted => Marker::HollowTriangle,
            Self::DashDotted => Marker::FilledDiamond,
        }
    }

    /// How opaque the band around the line is. Those of several runs have none.
    pub(crate) const fn band(self) -> f32 {
        match self {
            Self::First => 0.18,
            Self::Second => 0.09,
            Self::Dashed | Self::Dotted | Self::DashDotted => 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Marker {
    FilledCircle,
    HollowSquare,
    FilledSquare,
    HollowTriangle,
    FilledDiamond,
}

impl Marker {
    /// Whether what is behind it is seen in it: the line stops before it.
    pub(crate) const fn is_hollow(self) -> bool {
        match self {
            Self::HollowSquare | Self::HollowTriangle => true,
            Self::FilledCircle | Self::FilledSquare | Self::FilledDiamond => false,
        }
    }
}

/// A value: where it is along the axis and how high, both between 0 and 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Point {
    pub(crate) along: f64,
    pub(crate) height: f64,
    /// The lowest and the highest of its repeats.
    pub(crate) lowest: f64,
    pub(crate) highest: f64,
}

/// The values of a line in their order. One that is missing is a gap.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Series {
    pub(crate) look: Look,
    pub(crate) points: Vec<Option<Point>>,
}

impl Series {
    /// The values between the gaps: a line and a band are drawn through those that are not alone.
    pub(crate) fn runs(&self) -> impl Iterator<Item = Vec<Point>> {
        self.points
            .split(Option::is_none)
            .map(|run| run.iter().copied().flatten().collect::<Vec<Point>>())
            .filter(|run| !run.is_empty())
    }
}

/// A label of an axis, and where it stands between 0 and 1.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tick {
    pub(crate) at: f64,
    pub(crate) label: String,
}

/// What the legend explains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sample {
    Line(Look),
    Ring,
    Band,
}

/// The values at a point of the axis.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Readout {
    pub(crate) at: f64,
    pub(crate) title: String,
    /// Names and values.
    pub(crate) rows: Vec<(String, String)>,
}

/// What a graph shows.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Graph {
    /// All of it in a sentence, for who does not see it.
    pub(crate) summary: String,
    /// The unit of the scale, and what the other axis is.
    pub(crate) unit: String,
    pub(crate) axis: String,
    pub(crate) scale: Vec<Tick>,
    pub(crate) ticks: Vec<Tick>,
    pub(crate) series: Vec<Series>,
    pub(crate) rings: Vec<Point>,
    pub(crate) legend: Vec<(Sample, String)>,
    /// Those of a curve are made when they are shown.
    pub(crate) readouts: Vec<Readout>,
    /// The speed over time, which has no series.
    pub(crate) curve: Option<Curve>,
    /// Several runs over each other, which have neither series nor a curve.
    pub(crate) overlays: Vec<Overlay>,
}

/// `part` of `whole`, between 0 and 1.
#[expect(
    clippy::cast_precision_loss,
    reason = "a place on the screen, of speeds and counts far below 2^52"
)]
fn share(part: u64, whole: u64) -> f64 {
    (part as f64 / whole.max(1) as f64).clamp(0.0, 1.0)
}

/// The next of 1, 2, 2.5, 5 or 10 times a power of ten that is not below `speed`; at least 1 kB/s.
fn nice(speed: u64) -> u64 {
    let mut thousandths: u64 = 1;
    loop {
        for step in [1_000, 2_000, 2_500, 5_000] {
            match thousandths.checked_mul(step) {
                Some(top) if top >= speed => return top,
                Some(_) => {}
                None => return u64::MAX,
            }
        }
        let Some(next) = thousandths.checked_mul(10) else {
            return u64::MAX;
        };
        thousandths = next;
    }
}

/// `speed` with some room above it: `percent` of it.
const fn with_room(speed: u64, percent: u64) -> u64 {
    (speed / 100)
        .saturating_mul(percent)
        .saturating_add((speed % 100) * percent / 100)
}

fn scale(top: u64) -> Vec<Tick> {
    (0..=PARTS)
        .map(|part| {
            let label = format::speed(top / PARTS * part);
            Tick {
                at: share(part, PARTS),
                label: label.strip_suffix(".0").unwrap_or(&label).to_owned(),
            }
        })
        .collect()
}

/// The label of a block size, whose number and unit stay together.
fn size_label(size: u64) -> String {
    format::binary_size(size).replace(' ', "\u{a0}")
}

impl Graph {
    /// The speed over the size of the blocks, of the `values` there are: one that did not come from the drive is
    /// none. `expected` is how fast the drive may be, for the scale before any value, and `full_speeds` are the sizes
    /// that get a ring.
    pub(crate) fn over_block_sizes(
        values: &[ValueResult],
        expected: Option<u64>,
        full_speeds: &[(Direction, u64)],
    ) -> Self {
        let sizes = block_sizes();
        let from_drive = || {
            values
                .iter()
                .filter(|value| value.trust != Trust::NotFromDrive)
        };
        let of = |direction, size| {
            from_drive()
                .find(|value| value.id.direction == direction && value.id.shape.block_size == size)
        };
        let highest = from_drive().map(|value| value.summary.highest).max();
        let top = nice(highest.map_or_else(
            || with_room(expected.unwrap_or(0), ABOVE_EXPECTED),
            |highest| with_room(highest, ABOVE_MEASURED),
        ));
        let along = |index: usize| {
            let count = |count: usize| u64::try_from(count).unwrap_or(u64::MAX);
            share(count(index), count(sizes.len() - 1))
        };
        let point = |direction, index: usize, size| {
            let summary = of(direction, size)?.summary;
            Some(Point {
                along: along(index),
                height: share(summary.median, top),
                lowest: share(summary.lowest, top),
                highest: share(summary.highest, top),
            })
        };
        let directions = [
            (Direction::Reading, Look::First),
            (Direction::Writing, Look::Second),
        ];
        let rings: Vec<Point> = full_speeds
            .iter()
            .filter_map(|(direction, full)| {
                let index = sizes.iter().position(|size| size == full)?;
                point(*direction, index, *full)
            })
            .collect();
        let mut legend: Vec<(Sample, String)> = directions
            .iter()
            .map(|(direction, look)| (Sample::Line(*look), result::direction(*direction)))
            .collect();
        if !rings.is_empty() {
            legend.push((Sample::Ring, words::full_speed_reached()));
        }
        legend.push((Sample::Band, words::range_of_repeats()));
        let label = size_label;
        let sizes = || sizes.iter().copied().enumerate();
        Self {
            summary: words::block_sizes_summary(),
            unit: result::unit(),
            axis: words::block_size(),
            scale: scale(top),
            ticks: sizes()
                .map(|(index, size)| Tick {
                    at: along(index),
                    label: label(size),
                })
                .collect(),
            series: directions
                .iter()
                .map(|(direction, look)| Series {
                    look: *look,
                    points: sizes()
                        .map(|(index, size)| point(*direction, index, size))
                        .collect(),
                })
                .collect(),
            rings,
            legend,
            readouts: sizes()
                .map(|(index, size)| Readout {
                    at: along(index),
                    title: label(size),
                    rows: directions
                        .iter()
                        .map(|(direction, _)| {
                            let median = of(*direction, size).map(|value| value.summary.median);
                            (
                                result::direction(*direction),
                                median.map_or_else(|| NOTHING.to_owned(), words::with_unit),
                            )
                        })
                        .collect(),
                })
                .collect(),
            curve: None,
            overlays: Vec::new(),
        }
    }

    /// The readout that is nearest to `at`, between 0 and 1.
    pub(crate) fn nearest(&self, at: f64) -> Option<usize> {
        if let Some(curve) = &self.curve {
            return curve.nearest(at);
        }
        let distance = |readout: &Readout| (readout.at - at).abs();
        self.readouts
            .iter()
            .enumerate()
            .min_by(|(_, one), (_, other)| distance(one).total_cmp(&distance(other)))
            .map(|(index, _)| index)
    }

    /// The readout that [`Self::nearest`] found.
    pub(crate) fn readout(&self, index: usize) -> Option<Readout> {
        match &self.curve {
            Some(curve) => curve.readout(index),
            None => self.readouts.get(index).cloned(),
        }
    }
}

/// The area that the values are drawn in, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Plot {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) right: f32,
    pub(crate) bottom: f32,
}

/// The least room around the plot, for its labels.
const LEFT: f32 = 58.0;
const RIGHT: f32 = 14.0;
const TOP: f32 = 16.0;
const BOTTOM: f32 = 38.0;
/// The width below which it is a narrow one, and the heights of both.
const NARROW: f32 = 600.0;
const HEIGHT: f32 = 300.0;
const NARROW_HEIGHT: f32 = 260.0;
/// The room between a label and what is beside it.
pub(crate) const GAP: f32 = 4.0;

impl Plot {
    /// The one of a graph that is `width` wide, whose labels are `line` high and whose scale is `scale` wide. Large
    /// text makes the room around it larger, and leaves the plot its height.
    pub(crate) fn of(width: f32, line: f32, scale: f32) -> Self {
        let left = LEFT.max(scale + 2.0 * GAP);
        let top = TOP.max(line + GAP);
        let height = if width < NARROW {
            NARROW_HEIGHT
        } else {
            HEIGHT
        };
        Self {
            left,
            top,
            right: (width - RIGHT).max(left + 1.0),
            bottom: top + height - TOP - BOTTOM,
        }
    }

    /// The end of the labels below it: one line of ticks and the name of the axis.
    pub(crate) fn end(&self, line: f32) -> f32 {
        self.bottom + BOTTOM.max(2.0 * line + 2.0 * GAP)
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "between 0 and 1, on a few thousand pixels"
    )]
    pub(crate) fn x(&self, along: f64) -> f32 {
        (along as f32).mul_add(self.right - self.left, self.left)
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "between 0 and 1, on a few thousand pixels"
    )]
    pub(crate) fn y(&self, height: f64) -> f32 {
        (height as f32).mul_add(self.top - self.bottom, self.bottom)
    }

    /// Where the pointer at `x` and `y` is along the axis, if it is in the plot.
    pub(crate) fn along(&self, x: f64, y: f64) -> Option<f64> {
        let [left, top, right, bottom] =
            [self.left, self.top, self.right, self.bottom].map(f64::from);
        let is_inside = (left..=right).contains(&x) && (top..=bottom).contains(&y);
        is_inside.then(|| (x - left) / (right - left))
    }

    /// The left edge of a box `width` wide that says what is at `along`: beside it on the right, or on the left in the
    /// last 40 %, and never beyond the graph.
    pub(crate) fn beside(&self, along: f64, width: f32) -> f32 {
        const DISTANCE: f32 = 10.0;
        let x = self.x(along);
        let edge = if along > 0.6 {
            x - DISTANCE - width
        } else {
            x + DISTANCE
        };
        edge.min(self.right + RIGHT - width).max(0.0)
    }
}

/// The labels of an axis that are drawn, of all with their centre and their width, and the left edge of each: every
/// one, or every second, third and so on, so that they do not touch. One that would leave the `available` width is moved
/// in. The first and the last are always among them, unless there is room for one alone.
pub(crate) fn place_labels(labels: &[(f32, f32)], available: f32) -> Vec<(usize, f32)> {
    let last = labels.len().saturating_sub(1).max(1);
    let left = |(centre, width): (f32, f32)| (centre - width / 2.0).min(available - width).max(0.0);
    for every in (1..=last).filter(|every| last.is_multiple_of(*every)) {
        let placed = || labels.iter().copied().enumerate().step_by(every);
        let touches = placed()
            .zip(placed().skip(1))
            .any(|((_, one), (_, next))| left(one) + one.1 + GAP > left(next));
        if !touches {
            return placed()
                .map(|(index, label)| (index, left(label)))
                .collect();
        }
    }
    let first = labels.first();
    first.map(|label| (0, left(*label))).into_iter().collect()
}

/// Puts items of these `widths` beside each other, `gap` apart, in as many lines as `available` asks for: the line and
/// the left edge of each.
pub(crate) fn wrap(widths: &[f32], available: f32, gap: f32) -> Vec<(usize, f32)> {
    let (mut line, mut left) = (0, 0.0);
    widths
        .iter()
        .map(|width| {
            if left > 0.0 && left + width > available {
                line += 1;
                left = 0.0;
            }
            let place = (line, left);
            left += width + gap;
            place
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests;
