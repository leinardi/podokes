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

//! How a drive is connected, in numbers: the kind of its connection and what the link can carry.

use machine::{
    drives::Transport,
    links::{Link, PcieGeneration},
};

/// The rate of a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rate {
    /// The generation of PCI Express that both ends can do.
    Pcie(u8),
    /// In Mb/s.
    Megabits(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Connection {
    pub(crate) transport: Transport,
    /// None when it is not known.
    pub(crate) rate: Option<Rate>,
}

impl Connection {
    /// That of a drive on `link`, if that is known.
    pub(crate) fn of(transport: Transport, link: Option<&Link>) -> Self {
        let rate = link.and_then(|link| match link {
            // The rate now may be that of an idle drive: what the two ends can do together is not.
            Link::Pcie { drive, bridges } => {
                let best = drive.maximum.value().map(|link| link.generation);
                let slot = bridges
                    .first()
                    .and_then(|slot| slot.maximum.value())
                    .map(|link| link.generation);
                let generation = best.map(|best| slot.map_or(best, |slot| best.min(slot)));
                generation.map(PcieGeneration::number).map(Rate::Pcie)
            }
            Link::Usb { speed, .. } | Link::Sata { speed, .. } => {
                speed.value().copied().map(Rate::Megabits)
            }
        });
        Self { transport, rate }
    }
}
