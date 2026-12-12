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

//! The curves of several runs over each other (ui.md, "Overlaid runs in a comparison"): block sizes in one direction, and
//! sustained writes against what the drive had written, so that a cache that fills up shows at the same place in each.

use bench::{
    schedule::block_sizes,
    state::{Direction, ValueResult},
    verify::Trust,
};

use super::{
    ABOVE_EXPECTED, Graph, Look, Sample, Tick, nice,
    over_time::{Spot, Stretch, drawn},
    scale, share, size_label, with_room,
};
use crate::words::{format, graph as words, result};

/// The room above the highest value, in percent.
const ABOVE: u64 = ABOVE_EXPECTED;
/// How many steps the axis has at most.
const MOST_STEPS: u64 = 6;
const MB: u64 = 1_000_000;

/// The curve of a run.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Overlay {
    pub(crate) look: Look,
    /// The line, which is open where nothing is known.
    pieces: Vec<Vec<Spot>>,
    /// Where its markers are: at each block size, and at the end of a write.
    pub(crate) markers: Vec<Spot>,
}

impl Overlay {
    /// The line as it is drawn in a graph `width` wide.
    pub(crate) fn lines(&self, width: f32) -> Vec<Vec<Spot>> {
        drawn(&self.pieces, width)
    }
}

/// A part of a write against what the drive had written: a second, or a gap whose bytes are known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Part {
    from: u64,
    to: u64,
    /// None in a gap.
    speed: Option<u64>,
}

/// How a write is cut at a gap of which nobody knows how much was written in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cut {
    /// Seconds were counted after it, which have no place on the axis.
    GoesOn,
    /// It was the last that is known of the write.
    AtTheEnd,
}

/// A write against what the drive had written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Amounts {
    parts: Vec<Part>,
    /// Whether its end is missing.
    pub(crate) cut: Option<Cut>,
}

impl Amounts {
    /// Those of `stretches`, up to the first gap of which nobody knows what was written in it.
    pub(crate) fn of(stretches: &[Stretch]) -> Self {
        let mut written = 0_u64;
        let parts = stretches.iter().map_while(|stretch| {
            let from = written;
            written = written.saturating_add(stretch.bytes()?);
            let speed = match stretch {
                Stretch::Second(bytes) => Some(*bytes),
                Stretch::Gap { .. } => None,
            };
            Some(Part {
                from,
                to: written,
                speed,
            })
        });
        let parts: Vec<Part> = parts.collect();
        let rest = stretches.get(parts.len()..).unwrap_or_default();
        let has_second = rest
            .iter()
            .any(|stretch| matches!(stretch, Stretch::Second(_)));
        Self {
            cut: (!rest.is_empty()).then_some(if has_second {
                Cut::GoesOn
            } else {
                Cut::AtTheEnd
            }),
            parts,
        }
    }

    /// What the drive had written at its end, or where it is cut.
    pub(crate) fn written(&self) -> u64 {
        self.parts.last().map_or(0, |part| part.to)
    }

    /// The speeds of the seconds in which something of the bytes after `from` and up to `to` was written. None where a
    /// gap is among them, and where the write had ended.
    pub(crate) fn speeds(&self, from: u64, to: u64) -> Option<Vec<u64>> {
        let is_in = |part: &&Part| {
            if part.from == part.to {
                // A second without a byte is where the write stood.
                part.to <= to && (part.to > from || from == 0)
            } else {
                part.from < to && part.to > from
            }
        };
        let speeds: Option<Vec<u64>> = self
            .parts
            .iter()
            .filter(is_in)
            .map(|part| part.speed)
            .collect();
        speeds.filter(|speeds| !speeds.is_empty())
    }

    /// The line on an axis up to `end` with a scale up to `top`.
    fn overlay(&self, look: Look, end: u64, top: u64) -> Overlay {
        let pieces: Vec<Vec<Spot>> = self
            .parts
            .split(|part| part.speed.is_none())
            .filter_map(|run| {
                let spot = |at, part: &Part| Spot {
                    along: share(at, end),
                    height: share(part.speed.unwrap_or(0), top),
                };
                // It begins where its first second does.
                let first = run.first()?;
                let ends = run.iter().map(|part| spot(part.to, part));
                Some([spot(first.from, first)].into_iter().chain(ends).collect())
            })
            .collect();
        let last = pieces.last().and_then(|piece| piece.last()).copied();
        Overlay {
            look,
            markers: last.into_iter().collect(),
            pieces,
        }
    }
}

/// The step of the axis up to `most` bytes.
fn step(most: u64) -> u64 {
    let steps = (0..).map_while(|power| 10_u64.checked_pow(power)?.checked_mul(MB));
    steps
        .flat_map(|power| [1, 2, 5].map(|step| power.saturating_mul(step)))
        .find(|step| most <= step.saturating_mul(MOST_STEPS))
        .unwrap_or(u64::MAX / MOST_STEPS)
}

impl Graph {
    /// The medians of `runs` in `direction` over the size of the blocks. A value that did not come from the drive is none.
    pub(crate) fn overlaid_block_sizes(
        runs: &[(String, &[ValueResult])],
        direction: Direction,
    ) -> Self {
        let sizes = block_sizes();
        let of = |values: &[ValueResult], size: u64| {
            let its = values.iter().find(|value| {
                value.id.direction == direction
                    && value.id.shape.block_size == size
                    && value.trust != Trust::NotFromDrive
            });
            its.map(|value| value.summary.median)
        };
        let medians: Vec<Vec<Option<u64>>> = runs
            .iter()
            .map(|(_, values)| sizes.iter().map(|size| of(values, *size)).collect())
            .collect();
        let highest = medians.iter().flatten().flatten().max().copied();
        let top = nice(with_room(highest.unwrap_or(0), ABOVE));
        let along = |index: usize| {
            let count = |count: usize| u64::try_from(count).unwrap_or(u64::MAX);
            share(count(index), count(sizes.len() - 1))
        };
        let overlays = Look::OF_RUNS.into_iter().zip(&medians);
        Self {
            axis: words::block_size(),
            ticks: sizes
                .iter()
                .enumerate()
                .map(|(index, size)| Tick {
                    at: along(index),
                    label: size_label(*size),
                })
                .collect(),
            overlays: overlays
                .map(|(look, medians)| {
                    let spots: Vec<Option<Spot>> = medians
                        .iter()
                        .enumerate()
                        .map(|(index, median)| {
                            median.map(|median| Spot {
                                along: along(index),
                                height: share(median, top),
                            })
                        })
                        .collect();
                    Overlay {
                        look,
                        pieces: spots
                            .split(Option::is_none)
                            .map(|piece| piece.iter().copied().flatten().collect())
                            .filter(|piece: &Vec<Spot>| !piece.is_empty())
                            .collect(),
                        markers: spots.into_iter().flatten().collect(),
                    }
                })
                .collect(),
            ..Self::overlaid(
                words::overlaid_block_sizes(runs.len(), direction),
                runs.iter().map(|(label, _)| label),
                top,
            )
        }
    }

    /// The speeds of `runs` against what the drive had written.
    pub(crate) fn overlaid_writes(runs: &[(String, &Amounts)]) -> Self {
        let parts = runs.iter().flat_map(|(_, amounts)| &amounts.parts);
        let highest = parts.filter_map(|part| part.speed).max();
        let top = nice(with_room(highest.unwrap_or(0), ABOVE));
        let most = runs.iter().map(|(_, amounts)| amounts.written()).max();
        let most = most.unwrap_or(0).max(1);
        let step = step(most);
        let steps = most.div_ceil(step);
        let end = steps.saturating_mul(step);
        let is_in_gb = step >= 100 * MB;
        let overlays = Look::OF_RUNS.into_iter().zip(runs);
        Self {
            axis: words::the_drive_wrote_in(is_in_gb),
            ticks: (0..=steps)
                .map(|index| Tick {
                    at: share(index, steps),
                    label: format::count_of(index.saturating_mul(step), is_in_gb),
                })
                .collect(),
            overlays: overlays
                .map(|(look, (_, amounts))| amounts.overlay(look, end, top))
                .collect(),
            ..Self::overlaid(
                words::overlaid_writes(runs.len()),
                runs.iter().map(|(label, _)| label),
                top,
            )
        }
    }

    /// What both have: the scale up to `top` and a legend with the `labels` of the runs.
    fn overlaid<'run>(
        summary: String,
        labels: impl Iterator<Item = &'run String>,
        top: u64,
    ) -> Self {
        Self {
            summary,
            unit: result::unit(),
            axis: String::new(),
            scale: scale(top),
            ticks: Vec::new(),
            series: Vec::new(),
            rings: Vec::new(),
            legend: Look::OF_RUNS
                .into_iter()
                .zip(labels)
                .map(|(look, label)| (Sample::Line(look), label.clone()))
                .collect(),
            readouts: Vec::new(),
            curve: None,
            overlays: Vec::new(),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
