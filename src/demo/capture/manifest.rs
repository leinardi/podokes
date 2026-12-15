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

//! What the capture takes: the pairs of state and place of the roadmap ("The pairs of state and place that M3
//! shows" and the tables of M4 to M6) that are due. A test compares it with the tables there. Every pair is taken wide
//! and light; only one of each state, and the few of [`ALSO_WHOLE`], are taken narrow and dark too.

use super::super::{
    hardware::{Computer, PlaceId},
    scene::{State, Target},
};

/// A task of the roadmap, in the order of the work: "M3.8".
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Task {
    pub(super) milestone: u8,
    pub(super) number: u8,
}

/// The last task of the roadmap whose pairs are due. The task that delivers the next ones raises it.
#[cfg(test)]
pub(super) const CURRENT_TASK: Task = Task {
    milestone: 6,
    number: 7,
};

/// What a state is taken on: a place, or the computer where it has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::demo) enum On {
    Computer(Computer),
    Place(PlaceId),
}

impl On {
    /// Its name in the table and in the file of the shot.
    pub(super) const fn id(self) -> &'static str {
        match self {
            Self::Computer(computer) => computer.id(),
            Self::Place(place) => place.id(),
        }
    }

    pub(super) const fn target(self) -> Target {
        match self {
            Self::Computer(computer) => Target::computer(computer),
            Self::Place(place) => Target::place(place),
        }
    }
}

/// The places or computers that a state is taken on: the first one wide and narrow, light and dark, since a page is
/// built the same way on all of them.
#[derive(Debug)]
pub(super) struct Entry {
    pub(super) state: State,
    pub(super) on: &'static [On],
}

pub(super) const MANIFEST: &[Entry] = &[
    Entry {
        state: State::Window,
        on: &[
            On::Computer(Computer::Desktop),
            On::Computer(Computer::Laptop),
        ],
    },
    Entry {
        state: State::Loading,
        on: &[
            On::Computer(Computer::Desktop),
            On::Computer(Computer::Laptop),
            On::Computer(Computer::None),
        ],
    },
    Entry {
        state: State::None,
        on: &[On::Computer(Computer::None)],
    },
    Entry {
        state: State::Untestable,
        on: &[
            On::Place(PlaceId::GFull),
            On::Place(PlaceId::GReadOnly),
            On::Place(PlaceId::GNotMounted),
            On::Place(PlaceId::GNoAccess),
        ],
    },
    Entry {
        state: State::Gone,
        on: &[
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
        ],
    },
    Entry {
        state: State::First,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::Ready,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::ReadyNew,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::ReadyOther,
        on: &[On::Place(PlaceId::Steam)],
    },
    Entry {
        state: State::Warnings,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::Leftover,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::WritingFile,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::Running,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::Stopping,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::Closing,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::Finished,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::Baseline,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::NoBaseline,
        on: &[
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
        ],
    },
    Entry {
        state: State::NotFromDrive,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::Stopped,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::FailedUnplugged,
        on: &[
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
        ],
    },
    Entry {
        state: State::FailedFull,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::FailedRead,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::FailedWrite,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::FailedStart,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::Plugged,
        on: &[On::Place(PlaceId::Home)],
    },
    Entry {
        state: State::HistoryEmpty,
        on: &BOTH,
    },
    Entry {
        state: State::History,
        on: &BOTH,
    },
    Entry {
        state: State::HistoryMany,
        on: &[On::Computer(Computer::Desktop)],
    },
    Entry {
        state: State::HistorySearch,
        on: &BOTH,
    },
    Entry {
        state: State::HistorySelect,
        on: &BOTH,
    },
    Entry {
        state: State::HistoryDamaged,
        on: &BOTH,
    },
    Entry {
        state: State::HistoryResult,
        on: &BOTH,
    },
    Entry {
        state: State::CompareNothing,
        on: &[On::Place(PlaceId::Home)],
    },
    Entry {
        state: State::CompareSame,
        on: &[On::Place(PlaceId::Home)],
    },
    Entry {
        state: State::CompareMixed,
        on: &[On::Place(PlaceId::Laptop)],
    },
    Entry {
        state: State::CompareThree,
        on: &[On::Place(PlaceId::HardDisk)],
    },
    Entry {
        state: State::CompareUnlike,
        on: &[On::Place(PlaceId::Stick)],
    },
    Entry {
        state: State::CompareBlocks,
        on: &[On::Place(PlaceId::Home)],
    },
    Entry {
        state: State::CompareSustained,
        on: &[On::Place(PlaceId::Laptop)],
    },
    Entry {
        state: State::ShareQuick,
        on: &[On::Place(PlaceId::Home)],
    },
    Entry {
        state: State::ShareBlocks,
        on: &[On::Place(PlaceId::Home), On::Place(PlaceId::Laptop)],
    },
    Entry {
        state: State::ShareSustained,
        on: &[On::Place(PlaceId::Stick), On::Place(PlaceId::Laptop)],
    },
    Entry {
        state: State::ShareText,
        on: &[On::Place(PlaceId::Home)],
    },
    Entry {
        state: State::ShareNoFio,
        on: &[On::Place(PlaceId::Home)],
    },
    Entry {
        state: State::Preferences,
        on: &[On::Computer(Computer::Desktop)],
    },
    Entry {
        state: State::Report,
        on: &[On::Computer(Computer::Desktop)],
    },
    Entry {
        state: State::Shortcuts,
        on: &[On::Computer(Computer::Desktop)],
    },
    Entry {
        state: State::About,
        on: &[On::Computer(Computer::Desktop)],
    },
    Entry {
        state: State::BlocksStart,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::BlocksRunning,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::BlocksFinished,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::FPool),
            On::Place(PlaceId::FShare),
            On::Place(PlaceId::Folder),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::SustainedStart,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::SustainedLarge,
        on: &[
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::SustainedRunning,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::SustainedDrop,
        on: &[
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::Laptop),
        ],
    },
    Entry {
        state: State::SustainedSteady,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::HardDisk),
        ],
    },
    Entry {
        state: State::SustainedStopped,
        on: &[
            On::Place(PlaceId::Home),
            On::Place(PlaceId::Steam),
            On::Place(PlaceId::SataSsd),
            On::Place(PlaceId::UsbSsd),
            On::Place(PlaceId::Stick),
            On::Place(PlaceId::HardDisk),
            On::Place(PlaceId::Laptop),
        ],
    },
];

/// The other pairs that are taken wide and narrow, light and dark, since their page is built in another way: one place
/// has no sidebar, the hints of a folder are the longest, and Btrfs has two values in a cell.
const ALSO_WHOLE: [(State, On); 3] = [
    (State::Window, On::Computer(Computer::Laptop)),
    (State::First, On::Place(PlaceId::Folder)),
    (State::Finished, On::Place(PlaceId::UsbSsd)),
];

/// The computers with a history.
const BOTH: [On; 2] = [
    On::Computer(Computer::Desktop),
    On::Computer(Computer::Laptop),
];

/// The size of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::demo) enum Width {
    Wide,
    Narrow,
}

impl Width {
    const ALL: [Self; 2] = [Self::Wide, Self::Narrow];

    const fn id(self) -> &'static str {
        match self {
            Self::Wide => "wide",
            Self::Narrow => "narrow",
        }
    }

    /// The width and the height (ui.md, "Review controls").
    pub(in crate::demo) const fn size(self) -> (i32, i32) {
        match self {
            Self::Wide => (1220, 856),
            Self::Narrow => (400, 820),
        }
    }
}

/// The style of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::demo) enum Style {
    Light,
    Dark,
}

impl Style {
    const ALL: [Self; 2] = [Self::Light, Self::Dark];

    /// Its name, also that of the review control.
    pub(in crate::demo) const fn id(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }
}

/// A picture to take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::demo) struct Shot {
    pub(in crate::demo) state: State,
    pub(in crate::demo) on: On,
    pub(in crate::demo) width: Width,
    pub(in crate::demo) style: Style,
}

impl Shot {
    /// The name of its file, without the extension.
    pub(in crate::demo) fn name(self) -> String {
        format!(
            "{}-{}-{}-{}",
            self.state.id(),
            self.on.id(),
            self.width.id(),
            self.style.id()
        )
    }

    pub(in crate::demo) const fn target(self) -> Target {
        self.on.target()
    }
}

/// The shots of `manifest`, in their order.
pub(super) fn shots(manifest: &[Entry]) -> Vec<Shot> {
    let mut shots = Vec::new();
    for entry in manifest {
        for (number, on) in entry.on.iter().enumerate() {
            let shot = Shot {
                state: entry.state,
                on: *on,
                width: Width::Wide,
                style: Style::Light,
            };
            if number > 0 && !ALSO_WHOLE.contains(&(entry.state, *on)) {
                shots.push(shot);
                continue;
            }
            for width in Width::ALL {
                shots.extend(Style::ALL.map(|style| Shot {
                    width,
                    style,
                    ..shot
                }));
            }
        }
    }
    shots
}

#[cfg(test)]
mod tests;
