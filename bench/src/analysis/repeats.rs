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

use crate::share::{is_at_least, is_more_than};
use serde::{Deserialize, Serialize};

/// Two medians have to differ by more than this, in percent of the reference, besides ranges that do
/// not overlap (spike 4: at most 0.8 % false alarms with five repeats).
const DIFFERENCE_PERCENT: u64 = 5;
/// The range, in percent of the median, above which the repeats varied a lot. On real drives it marks one whose writes
/// vary, and none of the steady ones.
const VARIED_PERCENT: u64 = 25;
/// Fewer repeats than this say nothing of how a value varies. A definition, not measured.
const VARIED_REPEATS: usize = 3;
/// The share of the highest median, in percent, that counts as full speed. A definition, not
/// measured.
const FULL_SPEED_PERCENT: u64 = 90;

/// The repeats of one value, in bytes per second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    /// The middle one, or the mean of the two in the middle.
    pub median: u64,
    /// The lowest.
    pub lowest: u64,
    /// The highest.
    pub highest: u64,
    /// How many there are.
    pub repeats: usize,
}

impl Summary {
    /// Of `values` in any order; `None` without any.
    #[must_use]
    pub fn of(values: &[u64]) -> Option<Self> {
        let mut sorted = values.to_vec();
        sorted.sort_unstable();
        Some(Self {
            median: median(&sorted)?,
            lowest: *sorted.first()?,
            highest: *sorted.last()?,
            repeats: sorted.len(),
        })
    }

    /// Whether the repeats lie so far apart that only very large differences can be seen.
    #[must_use]
    pub fn varied_a_lot(&self) -> bool {
        let range = self.highest.saturating_sub(self.lowest);
        self.repeats >= VARIED_REPEATS && is_more_than(range, VARIED_PERCENT, self.median)
    }
}

/// The middle of `sorted` values, or the mean of the two in the middle; `None` without any.
pub(super) fn median(sorted: &[u64]) -> Option<u64> {
    let upper = *sorted.get(sorted.len() / 2)?;
    if sorted.len() % 2 == 1 {
        return Some(upper);
    }
    let lower = *sorted.get(sorted.len() / 2 - 1)?;
    Some(lower.midpoint(upper))
}

/// What can be said of two results of the same value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Verdict {
    /// The other one is faster than the reference.
    Faster,
    /// The other one is slower than the reference.
    Slower,
    /// The difference is within what repeats vary.
    NoMeaningfulDifference,
}

/// A result against a reference.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Comparison {
    /// What can be said.
    pub verdict: Verdict,
    /// How far its median is above the reference's, in percent; negative when it is below.
    pub change: f64,
}

/// Compares `other` with `reference`: a difference counts when the ranges do not overlap and the
/// medians are more than 5 % apart. Whether the two may be compared at all, which takes the same
/// settings and values from the drive, is for the caller to know.
#[must_use]
pub fn compare(reference: &Summary, other: &Summary) -> Comparison {
    let differs = is_more_than(
        reference.median.abs_diff(other.median),
        DIFFERENCE_PERCENT,
        reference.median,
    );
    let verdict = if differs && other.lowest > reference.highest {
        Verdict::Faster
    } else if differs && other.highest < reference.lowest {
        Verdict::Slower
    } else {
        Verdict::NoMeaningfulDifference
    };
    #[expect(
        clippy::cast_precision_loss,
        reason = "a percentage that is shown, of speeds far below 2^52 bytes per second"
    )]
    let change = (other.median as f64 / reference.median.max(1) as f64 - 1.0) * 100.0;
    Comparison { verdict, change }
}

/// The full speed of a curve of block sizes, given as sizes with their medians: the smallest size
/// that reaches 90 % of the highest median. `None` without a size.
#[must_use]
pub fn full_speed(medians: &[(u64, u64)]) -> Option<u64> {
    let highest = medians.iter().map(|(_, median)| *median).max()?;
    medians
        .iter()
        .filter(|(_, median)| is_at_least(*median, FULL_SPEED_PERCENT, highest))
        .map(|(size, _)| *size)
        .min()
}
