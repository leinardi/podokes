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

//! The speed over time of a sustained write (ui.md, "Speed over time"): the seconds as they are drawn, the box up to
//! the limit, the drop with its levels, and where their labels stand.

use std::time::Duration;

use bench::{
    analysis::{Drop, Summary},
    state::Gap,
};

use super::{GAP, Graph, NARROW, Plot, Readout, Tick, nice, scale, share, with_room};
use crate::words::{
    format::{self, NOTHING},
    graph as words, result,
};

/// The room above the highest second, and above the speed that is expected, in percent.
const ABOVE_MEASURED: u64 = 112;
const ABOVE_EXPECTED: u64 = 110;
/// The most points a line is drawn with, wide and narrow.
const MOST_POINTS: usize = 600;
const MOST_POINTS_NARROW: usize = 300;
/// The steps of the axis in seconds, and how many there are at most.
const STEPS: [u64; 13] = [1, 2, 5, 10, 15, 30, 60, 120, 180, 300, 600, 900, 1_800];
const LONGEST_STEP: u64 = 3_600;
const MOST_STEPS: u64 = 6;
/// Up to where a drop leaves no room for a label on its left.
const EARLY: f64 = 0.15;
/// From where on the label of a drop is on its left.
const LATE: f64 = 0.6;

/// A part of a sustained write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stretch {
    /// A second, with the bytes the drive counted in it.
    Second(u64),
    /// A time in which its counters could not be read, with what they counted until they were back, if that is known.
    Gap { time: Duration, bytes: Option<u64> },
}

impl Stretch {
    /// How long it is.
    pub(crate) const fn time(self) -> Duration {
        match self {
            Self::Second(_) => Duration::from_secs(1),
            Self::Gap { time, .. } => time,
        }
    }

    fn milliseconds(self) -> u64 {
        match self {
            Self::Second(_) => 1_000,
            Self::Gap { time, .. } => u64::try_from(time.as_millis()).unwrap_or(u64::MAX),
        }
    }

    pub(super) const fn bytes(self) -> Option<u64> {
        match self {
            Self::Second(bytes) => Some(bytes),
            Self::Gap { bytes, .. } => bytes,
        }
    }
}

/// The `seconds` of a write with the `gaps` between them.
pub(crate) fn stretches(seconds: &[u64], gaps: &[Gap]) -> Vec<Stretch> {
    let mut stretches = Vec::with_capacity(seconds.len() + gaps.len());
    let mut counted = 0;
    for gap in gaps {
        let before = seconds.get(counted..gap.after).unwrap_or_default();
        counted += before.len();
        stretches.extend(before.iter().copied().map(Stretch::Second));
        stretches.push(Stretch::Gap {
            time: gap.time,
            bytes: gap.bytes,
        });
    }
    let rest = seconds.get(counted..).unwrap_or_default();
    stretches.extend(rest.iter().copied().map(Stretch::Second));
    stretches
}

/// What the drive counted in all of `stretches`, if that is known.
pub(crate) fn written(stretches: &[Stretch]) -> Option<u64> {
    stretches.iter().try_fold(0, |sum, stretch| {
        stretch.bytes().map(|bytes| u64::saturating_add(sum, bytes))
    })
}

/// Ten seconds of a write, or what is left of it at its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ten {
    /// The time that it ends at.
    pub(crate) until: Duration,
    /// The median speed of its seconds; none when a gap is in it.
    pub(crate) speed: Option<u64>,
    /// What the drive had written by then, if that is known.
    pub(crate) written: Option<u64>,
}

/// `stretches` in tens of seconds, by the time since the write began. After a gap the seconds can lie across two of
/// them: each belongs to the one it ends in.
pub(crate) fn tens(stretches: &[Stretch]) -> Vec<Ten> {
    const TEN: u64 = 10_000;
    let moments = moments(stretches);
    let Some(last) = moments.last() else {
        return Vec::new();
    };
    // Less than a second at the end is no row of its own.
    let count = last.to.saturating_sub(999).div_ceil(TEN).max(1);
    let mut rest = moments.as_slice();
    let mut written = Some(0);
    let mut is_open = false;
    (1..=count)
        .map(|number| {
            let end = if number == count {
                last.to
            } else {
                number * TEN
            };
            let (ended, later) = rest.split_at(rest.partition_point(|moment| moment.to <= end));
            rest = later;
            let was_open = is_open;
            // A gap goes on across the end of this row.
            is_open = later
                .first()
                .is_some_and(|moment| moment.speed.is_none() && moment.from < end);
            let has_gap = was_open || is_open || ended.iter().any(|moment| moment.speed.is_none());
            let speeds: Vec<u64> = ended.iter().filter_map(|moment| moment.speed).collect();
            written = ended.last().map_or(written, |moment| moment.written);
            Ten {
                until: Duration::from_millis(end),
                speed: Summary::of(&speeds)
                    .filter(|_| !has_gap)
                    .map(|summary| summary.median),
                written: written.filter(|_| !is_open),
            }
        })
        .collect()
}

/// Whether the write goes on.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Progress<'a> {
    /// It ends after `time`, or when it has written `bytes`. `expected` is how fast the drive may be, for the scale
    /// before the first second.
    Running {
        time: Duration,
        bytes: u64,
        expected: Option<u64>,
    },
    /// It has ended, and what is said of it.
    Ended { sentence: &'a str },
}

/// A place on the line, both between 0 and 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Spot {
    pub(crate) along: f64,
    pub(crate) height: f64,
}

/// A second or a gap, for the readout. The times are in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Moment {
    from: u64,
    to: u64,
    /// None in a gap.
    speed: Option<u64>,
    /// What the drive had written at its end, if that is known.
    written: Option<u64>,
}

/// A level of the speed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Level {
    pub(crate) height: f64,
    pub(crate) label: String,
}

/// A drop of the speed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fall {
    pub(crate) at: f64,
    pub(crate) label: String,
    pub(crate) before: Level,
    pub(crate) after: Level,
}

impl Fall {
    /// Whether the label of the level before it stands on its right, since there is no room on its left.
    pub(crate) fn is_early(&self) -> bool {
        self.at < EARLY
    }
}

/// The speed over time.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Curve {
    /// The line between the gaps, one spot at the end of each second.
    runs: Vec<Vec<Spot>>,
    moments: Vec<Moment>,
    /// The time that the axis ends at, in milliseconds.
    end: u64,
    /// Where the curve ends.
    pub(crate) now: f64,
    /// The label of the limit, while the write goes on: a box is drawn from now up to it.
    pub(crate) limit: Option<String>,
    pub(crate) fall: Option<Fall>,
}

impl Curve {
    /// The line between the gaps as it is drawn in a graph `width` wide. A long one is thinned: of each part of it the
    /// lowest and the highest second are left, in their order, so that no dip and no peak is lost. Each piece between
    /// two gaps keeps its ends too, so that a line with many gaps can have more points than one without.
    pub(crate) fn lines(&self, width: f32) -> Vec<Vec<Spot>> {
        drawn(&self.runs, width)
    }

    /// The second that ends nearest to `at`, or the gap that `at` is in.
    pub(super) fn nearest(&self, at: f64) -> Option<usize> {
        let end_of = |moment: &Moment| share(moment.to, self.end);
        let next = self.moments.partition_point(|moment| end_of(moment) < at);
        let index = next.min(self.moments.len().checked_sub(1)?);
        let moment = self.moments.get(index)?;
        let is_nearer = |before: &Moment| {
            before.speed.is_some() && at - end_of(before) < (end_of(moment) - at).abs()
        };
        let before = index.checked_sub(1);
        Some(
            before
                .filter(|_| moment.speed.is_some())
                .filter(|before| self.moments.get(*before).is_some_and(is_nearer))
                .unwrap_or(index),
        )
    }

    /// What stands beside the pointer. It is made when it is shown, since there can be thousands.
    pub(super) fn readout(&self, index: usize) -> Option<Readout> {
        let moment = self.moments.get(index)?;
        let time = |milliseconds| format::duration(Duration::from_millis(milliseconds));
        let (at, title) = if moment.speed.is_some() {
            (moment.to, time(moment.to))
        } else {
            let range = format!("{}–{}", time(moment.from), time(moment.to));
            (
                u64::midpoint(moment.from, moment.to),
                format::left_to_right(&range),
            )
        };
        let nothing = || NOTHING.to_owned();
        Some(Readout {
            at: share(at, self.end),
            title,
            rows: vec![
                (
                    words::speed(),
                    moment.speed.map_or_else(nothing, words::with_unit),
                ),
                (
                    words::the_drive_wrote(),
                    moment.written.map_or_else(nothing, format::amount),
                ),
            ],
        })
    }
}

/// The pieces `runs` of a line as [`Curve::lines`] has them.
pub(super) fn drawn(runs: &[Vec<Spot>], width: f32) -> Vec<Vec<Spot>> {
    let most = if width < NARROW {
        MOST_POINTS_NARROW
    } else {
        MOST_POINTS
    };
    let count: usize = runs.iter().map(Vec::len).sum();
    if count <= most {
        return runs.to_vec();
    }
    // The lowest and the highest of each part, and the two ends of each line.
    let points = |part: usize| -> usize {
        let lengths = runs.iter().map(Vec::len);
        lengths
            .map(|length| length.min(2 * length.div_ceil(part) + 2))
            .sum()
    };
    let part = count.div_ceil(most / 2 - 1);
    // Many pieces make the parts at most twice as long, so that none loses its shape for the others.
    let part = (part..2 * part)
        .find(|part| points(*part) <= most)
        .unwrap_or(2 * part);
    runs.iter().map(|run| thinned(run, part)).collect()
}

/// The ends of `run`, and between them the lowest and the highest of each `part` spots.
fn thinned(run: &[Spot], part: usize) -> Vec<Spot> {
    let extremes = run.chunks(part).flat_map(|chunk| {
        let by_height =
            |one: &(usize, &Spot), other: &(usize, &Spot)| one.1.height.total_cmp(&other.1.height);
        let lowest = chunk.iter().enumerate().min_by(by_height);
        let highest = chunk.iter().enumerate().max_by(by_height);
        let mut both: Vec<(usize, &Spot)> = lowest.into_iter().chain(highest).collect();
        both.sort_by_key(|(index, _)| *index);
        both.into_iter().map(|(_, spot)| *spot)
    });
    let mut spots: Vec<Spot> = run.first().copied().into_iter().collect();
    spots.extend(extremes);
    spots.extend(run.last());
    spots.dedup();
    spots
}

/// The smallest step of the axis that gives few enough of them up to `end` milliseconds, in seconds.
fn step(end: u64) -> u64 {
    let is_enough = |step: &u64| end <= step * 1_000 * MOST_STEPS;
    STEPS.into_iter().find(is_enough).unwrap_or(LONGEST_STEP)
}

pub(super) fn ticks(end: u64) -> Vec<Tick> {
    let step = step(end);
    (0..=end / (step * 1_000))
        .map(|index| {
            let seconds = index * step;
            let label = if step == 30 && seconds > 60 && seconds % 60 == 30 {
                words::and_a_half_minutes(seconds / 60)
            } else {
                format::duration(Duration::from_secs(seconds))
            };
            Tick {
                at: share(seconds * 1_000, end),
                label: label.replace(' ', "\u{a0}"),
            }
        })
        .collect()
}

/// When a write that has written `written` in `now` milliseconds ends: at the `time` of its limit, or when its
/// `bytes` will be written, if that comes first. One that outlives the estimate has the time again.
fn end_of(time: Duration, bytes: u64, now: u64, written: Option<u64>) -> u64 {
    let time = u64::try_from(time.as_millis()).unwrap_or(u64::MAX);
    let estimated = written
        .and_then(|written| (u128::from(bytes) * u128::from(now)).checked_div(u128::from(written)))
        .and_then(|end| u64::try_from(end).ok())
        .filter(|end| *end > now);
    estimated.map_or(time, |end| end.min(time)).max(now)
}

/// The parts of a write one after the other.
fn moments(stretches: &[Stretch]) -> Vec<Moment> {
    let mut now = 0_u64;
    let mut written = Some(0_u64);
    stretches
        .iter()
        .map(|stretch| {
            let from = now;
            now = now.saturating_add(stretch.milliseconds());
            written = written
                .zip(stretch.bytes())
                .map(|(before, bytes)| before.saturating_add(bytes));
            let speed = match stretch {
                Stretch::Second(bytes) => Some(*bytes),
                Stretch::Gap { .. } => None,
            };
            Moment {
                from,
                to: now,
                speed,
                written,
            }
        })
        .collect()
}

/// The lines between the gaps of `moments`, on an axis up to `end` milliseconds and a scale up to `top`.
fn runs(moments: &[Moment], end: u64, top: u64) -> Vec<Vec<Spot>> {
    moments
        .split(|moment| moment.speed.is_none())
        .filter_map(|run| {
            let spot = |time, moment: &Moment| Spot {
                along: share(time, end),
                height: share(moment.speed.unwrap_or(0), top),
            };
            // It begins where its first second does, so that a second alone is a line too.
            let first = run.first()?;
            let ends = run.iter().map(|moment| spot(moment.to, moment));
            Some([spot(first.from, first)].into_iter().chain(ends).collect())
        })
        .collect()
}

/// The lines of `stretches` on a scale up to `top`, thinned for a graph that is `width` wide, and the milliseconds that
/// their axis ends at.
pub(super) fn whole(stretches: &[Stretch], top: u64, width: f32) -> (Vec<Vec<Spot>>, u64) {
    let moments = moments(stretches);
    let end = moments.last().map_or(0, |moment| moment.to).max(1);
    (drawn(&runs(&moments, end, top), width), end)
}

impl Fall {
    /// A `drop` on an axis up to `end` milliseconds, with a scale up to `top`.
    fn of(drop: &Drop, end: u64, top: u64) -> Self {
        let after = u64::try_from(drop.after.as_millis()).unwrap_or(u64::MAX);
        let at = share(after, end);
        let before = words::with_unit(drop.level_before);
        Self {
            at,
            label: words::fell_after(&format::amount(drop.written)),
            before: Level {
                height: share(drop.level_before, top),
                label: if at < EARLY {
                    words::before(&before)
                } else {
                    before
                },
            },
            after: Level {
                height: share(drop.speed_after, top),
                label: words::with_unit(drop.speed_after),
            },
        }
    }
}

/// The whole graph in sentences.
fn summary(time: u64, written: Option<u64>, drop: Option<&Drop>, progress: Progress<'_>) -> String {
    let time = format::duration(Duration::from_millis(time));
    let mut said = vec![words::over_time_summary(&time)];
    said.extend(written.map(|bytes| words::the_drive_wrote_amount(&format::amount(bytes))));
    match progress {
        Progress::Running { .. } => {
            said.extend(
                drop.map(|drop| words::the_speed_fell_after(&format::amount(drop.written))),
            );
        }
        Progress::Ended { sentence } => {
            said.extend(Some(sentence.to_owned()).filter(|sentence| !sentence.is_empty()));
            said.push(words::seconds_are_listed());
        }
    }
    said.join(" ")
}

impl Graph {
    /// The speed over time of a sustained write, whose parts are `stretches`. A `drop` is counted from the first of
    /// them, and there is none where a gap comes before it.
    pub(crate) fn over_time(
        stretches: &[Stretch],
        drop: Option<Drop>,
        progress: Progress<'_>,
    ) -> Self {
        let moments = moments(stretches);
        let last = moments.last();
        let now = last.map_or(0, |moment| moment.to);
        let written = last.map_or(Some(0), |moment| moment.written);
        let highest = moments.iter().filter_map(|moment| moment.speed).max();
        let (end, expected) = match progress {
            Progress::Running {
                time,
                bytes,
                expected,
            } => (end_of(time, bytes, now, written), expected),
            Progress::Ended { .. } => (now, None),
        };
        let end = end.max(1);
        let top = nice(highest.filter(|highest| *highest > 0).map_or_else(
            || with_room(expected.unwrap_or(0), ABOVE_EXPECTED),
            |highest| with_room(highest, ABOVE_MEASURED),
        ));
        let runs = runs(&moments, end, top);
        let fall = drop.map(|drop| Fall::of(&drop, end, top));
        Self {
            summary: summary(now, written, drop.as_ref(), progress),
            unit: result::unit(),
            axis: words::time(),
            scale: scale(top),
            ticks: ticks(end),
            series: Vec::new(),
            rings: Vec::new(),
            legend: Vec::new(),
            readouts: Vec::new(),
            curve: Some(Curve {
                runs,
                moments,
                end,
                now: share(now, end),
                limit: matches!(progress, Progress::Running { .. }).then(words::limit),
                fall,
            }),
            overlays: Vec::new(),
        }
    }
}

/// A label with its size, and where it would stand best.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Label {
    pub(crate) left: f32,
    pub(crate) top: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
}

impl Label {
    /// Whether the two stand closer than the room between labels.
    fn touches(&self, other: &Self) -> bool {
        self.left < other.left + other.width + GAP
            && other.left < self.left + self.width + GAP
            && self.top < other.top + other.height
            && other.top < self.top + self.height
    }
}

/// The left edge of the label of a drop, `width` wide: beside its line on the right, or on the left in the last 40 % and
/// where only that side has room.
pub(crate) fn beside_fall(at: f64, width: f32, plot: &Plot) -> f32 {
    const DISTANCE: f32 = 2.0 * GAP;
    let x = plot.x(at);
    let (left, right) = (x - DISTANCE - width, x + DISTANCE);
    let (fits_left, fits_right) = (left >= plot.left, right + width <= plot.right);
    if fits_left && (at > LATE || !fits_right) {
        left
    } else {
        right
    }
}

/// The parts of an upright line at `x` that no label stands on, from top to bottom.
pub(crate) fn between(x: f32, labels: &[Label], plot: &Plot) -> Vec<(f32, f32)> {
    let mut crossed: Vec<(f32, f32)> = labels
        .iter()
        .filter(|label| label.left - GAP < x && x < label.left + label.width + GAP)
        .map(|label| (label.top, label.top + label.height))
        .collect();
    crossed.sort_by(|one, other| one.0.total_cmp(&other.0));
    let mut parts = Vec::new();
    let mut from = plot.top;
    for (top, bottom) in crossed {
        if top > from {
            parts.push((from, top));
        }
        from = from.max(bottom);
    }
    if plot.bottom > from {
        parts.push((from, plot.bottom));
    }
    parts
}

/// Where `labels` stand: in the plot, each as near as can be to where it would stand best, above or below the ones
/// before it so that no two touch.
pub(crate) fn apart(labels: &[Label], plot: &Plot) -> Vec<Label> {
    let mut placed: Vec<Label> = Vec::with_capacity(labels.len());
    for label in labels {
        let within = |low: f32, value: f32, high: f32| value.min(high).max(low);
        let lowest = plot.bottom - label.height;
        let best = Label {
            left: within(plot.left, label.left, plot.right - label.width),
            top: within(plot.top, label.top, lowest),
            ..*label
        };
        // It is free where it stands best, or just above or below one of the others.
        let mut tops = vec![best.top];
        for other in &placed {
            tops.extend([other.top - label.height, other.top + other.height]);
        }
        tops.retain(|top| (plot.top..=lowest.max(plot.top)).contains(top));
        tops.sort_by(|one, other| {
            let distance = |top: &f32| (top - best.top).abs();
            distance(one).total_cmp(&distance(other))
        });
        let free = tops
            .into_iter()
            .map(|top| Label { top, ..best })
            .find(|label| !placed.iter().any(|other| label.touches(other)));
        placed.push(free.unwrap_or(best));
    }
    placed
}

#[cfg(test)]
pub(crate) mod tests;
