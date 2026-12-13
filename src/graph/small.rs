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

//! The small graph of a result card (ui.md, "Result card"), without GTK: three lines of the scale, a few labels of the
//! axis, and the values between them.

use bench::{
    analysis::Drop,
    schedule::block_sizes,
    state::{Direction, ValueId, ValueResult},
    verify::Trust,
};

use super::{
    ABOVE_EXPECTED, Tick, nice,
    over_time::{Spot, Stretch, ticks, whole},
    share, size_label, with_room,
};
use crate::words::format;

/// How wide it is drawn.
pub(crate) const WIDTH: f32 = 728.0;
/// The most labels below the graph of a sustained write.
const MOST_LABELS: usize = 5;
/// Which of the block sizes have a label: every fourth.
const LABELLED: usize = 4;

/// A line, with its pieces between the gaps.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Line {
    pub(crate) is_dashed: bool,
    pub(crate) pieces: Vec<Vec<Spot>>,
}

/// The graph.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Small {
    /// Nothing, the half and the top.
    pub(crate) scale: [Tick; 3],
    pub(crate) ticks: Vec<Tick>,
    pub(crate) lines: Vec<Line>,
    /// Whether what is below the lines is filled.
    pub(crate) is_filled: bool,
    /// Where the speed fell.
    pub(crate) fall: Option<f64>,
}

fn scale(top: u64) -> [Tick; 3] {
    [0, 1, 2].map(|half| {
        let label = format::speed(top / 2 * half);
        Tick {
            at: share(half, 2),
            label: label.strip_suffix(".0").unwrap_or(&label).to_owned(),
        }
    })
}

impl Small {
    /// The median speeds of `values` over the size of the blocks. A direction is drawn when it has a value of every size
    /// that came from the drive.
    pub(crate) fn block_sizes(values: &[ValueResult]) -> Self {
        let sizes = block_sizes();
        let medians = |direction| -> Option<Vec<u64>> {
            let median = |size: &u64| {
                let is_it = |id: ValueId| id.direction == direction && id.shape.block_size == *size;
                let value = values.iter().find(|value| is_it(value.id))?;
                (value.trust != Trust::NotFromDrive).then_some(value.summary.median)
            };
            sizes.iter().map(median).collect()
        };
        let (reading, writing) = (medians(Direction::Reading), medians(Direction::Writing));
        let highest = reading.iter().chain(&writing).flatten().max();
        let top = nice(with_room(highest.copied().unwrap_or(0), ABOVE_EXPECTED));
        let count = |count: usize| u64::try_from(count).unwrap_or(u64::MAX);
        let along = |index: usize| share(count(index), count(sizes.len() - 1));
        let line = |medians: Vec<u64>, is_dashed| Line {
            is_dashed,
            pieces: vec![
                medians
                    .into_iter()
                    .enumerate()
                    .map(|(index, median)| Spot {
                        along: along(index),
                        height: share(median, top),
                    })
                    .collect(),
            ],
        };
        let labelled = sizes.iter().enumerate().step_by(LABELLED);
        Self {
            scale: scale(top),
            ticks: labelled
                .map(|(index, size)| Tick {
                    at: along(index),
                    label: size_label(*size),
                })
                .collect(),
            lines: reading
                .map(|medians| line(medians, false))
                .into_iter()
                .chain(writing.map(|medians| line(medians, true)))
                .collect(),
            is_filled: false,
            fall: None,
        }
    }

    /// The speed over time of a sustained write, and its `drop`.
    pub(crate) fn over_time(stretches: &[Stretch], drop: Option<&Drop>) -> Self {
        let highest = stretches.iter().filter_map(|stretch| match stretch {
            Stretch::Second(bytes) => Some(*bytes),
            Stretch::Gap { .. } => None,
        });
        let top = nice(with_room(highest.max().unwrap_or(0), ABOVE_EXPECTED));
        let (pieces, end) = whole(stretches, top, WIDTH);
        let ticks = ticks(end);
        let every = ticks.len().div_ceil(MOST_LABELS).max(1);
        let after = |drop: &Drop| u64::try_from(drop.after.as_millis()).unwrap_or(u64::MAX);
        Self {
            scale: scale(top),
            ticks: ticks.into_iter().step_by(every).collect(),
            lines: vec![Line {
                is_dashed: false,
                pieces,
            }],
            is_filled: true,
            fall: drop.map(|drop| share(after(drop), end)),
        }
    }
}

#[cfg(test)]
mod tests;
