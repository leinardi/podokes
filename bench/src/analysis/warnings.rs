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

use machine::{counters::Counters, load::CpuTimes, power::PowerSource};

use crate::speed::Speed;

/// How long to look at the computer before a start: the time between the two readings.
pub const WATCHED: Duration = Duration::from_secs(5);
/// Provisional. What the drive may move for other programs, in bytes per second.
const BUSY_DRIVE: u64 = 10_000_000;
/// The share of its time the processor may be busy. Measured on real drives: at 51 % the values moved by at most 4 %.
const BUSY_PROCESSOR: f64 = 0.5;

/// The computer at one moment; `None` stands for what cannot be read, which warns of nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Load {
    /// The counters of the drive.
    pub drive: Option<Counters>,
    /// Those of the processor.
    pub processor: Option<CpuTimes>,
}

/// How the computer is powered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Power {
    /// What it runs on, if that is known.
    pub source: Option<PowerSource>,
    /// Whether the user chose to save power.
    pub is_saving: bool,
}

/// What can make a test show less than the drive can do. It never prevents one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Warning {
    /// Other programs use the drive heavily.
    BusyDrive,
    /// Other programs keep the processor busy.
    BusyProcessor,
    /// The computer runs on its battery.
    OnBattery,
    /// The computer saves power.
    PowerSaver,
}

/// What to warn of before a start, from two readings that are `elapsed` apart, in the order in which
/// it is shown.
#[must_use]
pub fn warnings(before: Load, after: Load, elapsed: Duration, power: Power) -> Vec<Warning> {
    let is_drive_busy = before
        .drive
        .zip(after.drive)
        .and_then(|(before, after)| after.since(before))
        .and_then(|moved| {
            Speed::of(
                moved.read_bytes.saturating_add(moved.written_bytes),
                elapsed,
            )
        })
        .is_some_and(|speed| speed.bytes_per_second() > BUSY_DRIVE);
    let is_processor_busy = before
        .processor
        .zip(after.processor)
        .and_then(|(before, after)| after.busy_since(before))
        .is_some_and(|share| share > BUSY_PROCESSOR);
    [
        (is_drive_busy, Warning::BusyDrive),
        (is_processor_busy, Warning::BusyProcessor),
        (
            power.source == Some(PowerSource::Battery),
            Warning::OnBattery,
        ),
        (power.is_saving, Warning::PowerSaver),
    ]
    .into_iter()
    .filter_map(|(applies, warning)| applies.then_some(warning))
    .collect()
}
