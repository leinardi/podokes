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
//
// From machine/src/load.rs of Cautes at f5f54ab, adapted.

//! The time the processor spent busy and idle (`/proc/stat`), and its use between two readings.

use serde::Serialize;

use crate::{
    reading::{Reading, Reason},
    root::{Bound, Root},
};

pub(crate) const PATH: &str = "/proc/stat";
/// The name of the row of the whole processor; those of its CPUs are `cpu0` and so on.
pub(crate) const TOTAL: &str = "cpu ";

/// The time all CPUs together spent in each state, in clock ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CpuTimes {
    /// Normal processes in user mode.
    pub user: u64,
    /// Niced processes in user mode.
    pub nice: u64,
    /// Kernel mode.
    pub system: u64,
    /// Idle.
    pub idle: u64,
    /// Waiting for a drive; idle as far as the processor goes.
    pub iowait: u64,
    /// Servicing interrupts.
    pub irq: u64,
    /// Servicing soft interrupts.
    pub softirq: u64,
    /// Taken by the hypervisor for other guests.
    pub steal: u64,
}

impl CpuTimes {
    /// The ticks spent idle.
    const fn idle_ticks(self) -> u64 {
        self.idle.saturating_add(self.iowait)
    }

    /// Every tick counted.
    const fn total_ticks(self) -> u64 {
        self.user
            .saturating_add(self.nice)
            .saturating_add(self.system)
            .saturating_add(self.idle_ticks())
            .saturating_add(self.irq)
            .saturating_add(self.softirq)
            .saturating_add(self.steal)
    }

    /// The share of time all CPUs together were busy since the reading `before`, from 0 to 1; `None`
    /// when no tick passed or a counter went back.
    #[must_use]
    pub fn busy_since(self, before: Self) -> Option<f64> {
        let total = self.total_ticks().checked_sub(before.total_ticks())?;
        let idle = self.idle_ticks().checked_sub(before.idle_ticks())?;
        if total == 0 || idle > total {
            return None;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "the ticks between two readings are far below 2^52"
        )]
        Some((total - idle) as f64 / total as f64)
    }
}

/// The counters of the processor since the computer started.
#[must_use]
pub fn read(root: &Root) -> Reading<CpuTimes> {
    let text = match root.read_text(PATH, Bound::STAT) {
        Ok(text) => text,
        Err(failure) => return Reading::NoValue(failure.into()),
    };
    text.lines()
        .find_map(|line| line.strip_prefix(TOTAL))
        .map_or(Reading::NoValue(Reason::NotListed), |row| {
            parse(row).map_or(Reading::NoValue(Reason::Malformed), Reading::Value)
        })
}

/// The counters of a row. Those of guests, at its end, are part of the first two already.
fn parse(row: &str) -> Option<CpuTimes> {
    let numbers: Vec<u64> = row
        .split_whitespace()
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let &[user, nice, system, idle, iowait, irq, softirq, steal, ..] = numbers.as_slice() else {
        return None;
    };
    Some(CpuTimes {
        user,
        nice,
        system,
        idle,
        iowait,
        irq,
        softirq,
        steal,
    })
}
