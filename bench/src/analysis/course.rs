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

// The rule of spikes/05-sustained-write/drop.py.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::repeats::median;
use crate::share::{is_at_least, is_more_than};

/// The seconds whose median is the level (spike 5).
const WINDOW: usize = 10;
/// Below this share of the best level so far, in percent, the speed has dropped (spike 5).
const DROP_PERCENT: u64 = 70;
/// How many levels, one a second, have to stay there until the end (spike 5).
const HOLD: usize = 20;
/// Provisional. A curve is uneven when its speeds swing by more than this around the level, in
/// percent: from the lowest to the highest of 10 s, in the middle one of all such stretches. The USB
/// stick of spike 5 swings by 36 % and the hard disk by 25 %, the SATA and the USB SSD by 10 % and
/// 2 %.
const UNEVEN_PERCENT: u64 = 20;
/// How many seconds there are before a curve is said to be uneven. A fall of the speed is in up to nine
/// of the stretches of 10 s that this is judged by: with fewer of them it would pass for a swing.
/// Provisional.
pub const JUDGED_FROM: usize = 30;

/// What a sustained write shows. `Course` is told of the speeds so far, so it can change until the
/// end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Course {
    /// It is too short for a level.
    TooShort,
    /// The speed did not drop.
    NoDrop,
    /// The last levels are those of a drop, but there are too few of them to tell.
    TooLate,
    /// The speed dropped and stayed there.
    Dropped(Drop),
}

/// A drop. The speeds are in bytes per second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drop {
    /// The time until it.
    pub after: Duration,
    /// What was written until then, in bytes.
    pub written: u64,
    /// The best level before it.
    pub level_before: u64,
    /// The mean speed from then on.
    pub speed_after: u64,
}

/// The course of a sustained write, given the bytes written in each second. The level is the median
/// of 10 s. There is a drop when the level falls below 70 % of the best one so far and stays there
/// for at least 20 s, to the end.
#[must_use]
pub fn course(seconds: &[u64]) -> Course {
    let mut best = 0;
    let mut below = None;
    let mut levels = 0;
    for (start, window) in seconds.windows(WINDOW).enumerate() {
        let level = level(window);
        if is_at_least(level, DROP_PERCENT, best) {
            below = None;
        } else {
            below = below.or(Some(start));
        }
        best = best.max(level);
        levels = start + 1;
    }
    let Some(since) = below else {
        return if levels == 0 {
            Course::TooShort
        } else {
            Course::NoDrop
        };
    };
    if levels - since < HOLD {
        return Course::TooLate;
    }
    // A level is below its limit when some second in its window is.
    let at = since
        + seconds[since..]
            .iter()
            .position(|speed| !is_at_least(*speed, DROP_PERCENT, best))
            .unwrap_or_default();
    let (before, after) = seconds.split_at(at);
    Course::Dropped(Drop {
        after: before.iter().map(|_| Duration::from_secs(1)).sum(),
        written: total(before),
        level_before: best,
        speed_after: mean(after),
    })
}

/// Whether the last second was slower than 70 % of the best level, which a graph shows as a fall. One second is too short
/// for a [`Course`], and on a drive whose speed swings that much anyway it says nothing.
#[must_use]
pub fn ends_slow(seconds: &[u64]) -> bool {
    let Some(best) = seconds.windows(WINDOW).map(level).max() else {
        return false;
    };
    // Without the fall itself, which would pass for a swing in a short curve.
    let before = seconds
        .iter()
        .rposition(|speed| is_at_least(*speed, DROP_PERCENT, best))
        .map_or(0, |last| last + 1);
    before < seconds.len() && !is_uneven(&seconds[..before])
}

/// Whether the speeds swing so much around their level that the text has to say so.
#[must_use]
pub fn is_uneven(seconds: &[u64]) -> bool {
    // In millionths of the level.
    let mut swings: Vec<u64> = seconds
        .windows(WINDOW)
        .filter_map(|window| {
            let range = window.iter().max()? - window.iter().min()?;
            range.saturating_mul(1_000_000).checked_div(level(window))
        })
        .collect();
    swings.sort_unstable();
    median(&swings).is_some_and(|swing| is_more_than(swing, UNEVEN_PERCENT, 1_000_000))
}

fn level(window: &[u64]) -> u64 {
    let mut sorted = window.to_vec();
    sorted.sort_unstable();
    median(&sorted).unwrap_or_default()
}

fn mean(speeds: &[u64]) -> u64 {
    let count = u64::try_from(speeds.len()).unwrap_or(u64::MAX);
    total(speeds).checked_div(count).unwrap_or(0)
}

/// The sum, which a damaged record cannot make overflow.
pub(crate) fn total(seconds: &[u64]) -> u64 {
    seconds
        .iter()
        .fold(0, |sum, second| u64::saturating_add(sum, *second))
}
