// Copyright 2027 Roberto Leinardi.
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

//! The states that have chosen the grid of a quick test. Every other state shows "Details".

use bench::{
    event::Failure,
    test::{Directions, Kind, Quick, Test, Workload, Workloads},
};
use gettextrs::gettext;

use super::{Computer, Manner, Page, PlaceId, RunScene, Scene, Target};
use crate::start_view::BLOCK_SIZES;

/// A state in which the grid is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grid {
    Finished,
    /// On the drive that only this state has.
    Fast,
    Slow,
    /// The newest quick test of the history, in its dialog.
    History,
    Baseline,
    /// Limited by the processor, varied a lot, and measured while others used the drive.
    Marks,
    NotFromDrive,
    NotVerified,
    Btrfs,
    ReadingOnly,
    /// One workload.
    One,
    Stopped,
    /// Stopped before every value was measured once.
    Early,
    Failed,
    /// A test runs, which has no grid.
    Running,
    /// Block sizes, which have none either.
    Blocks,
}

impl Grid {
    pub(super) const fn id(self) -> &'static str {
        match self {
            Self::Finished => "grid-finished",
            Self::Fast => "grid-fast",
            Self::Slow => "grid-slow",
            Self::History => "grid-history",
            Self::Baseline => "grid-baseline",
            Self::Marks => "grid-marks",
            Self::NotFromDrive => "grid-not-from-drive",
            Self::NotVerified => "grid-not-verified",
            Self::Btrfs => "grid-btrfs",
            Self::ReadingOnly => "grid-reading-only",
            Self::One => "grid-one",
            Self::Stopped => "grid-stopped",
            Self::Early => "grid-early",
            Self::Failed => "grid-failed",
            Self::Running => "grid-running",
            Self::Blocks => "grid-blocks",
        }
    }

    pub(super) fn title(self) -> String {
        match self {
            Self::Finished => gettext("Grid · Finished"),
            Self::Fast => gettext("Grid · A very fast drive"),
            Self::Slow => gettext("Grid · A slow drive, values below 1"),
            Self::History => gettext("Grid · An older result from the history"),
            Self::Baseline => gettext("Grid · Compared with the baseline"),
            Self::Marks => gettext("Grid · Marked values"),
            Self::NotFromDrive => gettext("Grid · Values not from the drive"),
            Self::NotVerified => gettext("Grid · Cannot be verified"),
            Self::Btrfs => gettext("Grid · Btrfs, a second value for writing"),
            Self::ReadingOnly => gettext("Grid · Reading only"),
            Self::One => gettext("Grid · One workload"),
            Self::Stopped => gettext("Grid · Stopped, fewer repeats"),
            Self::Early => gettext("Grid · Stopped in the first round, values missing"),
            Self::Failed => gettext("Grid · Failed, drive unplugged"),
            Self::Running => gettext("Grid · Chosen, while a test runs"),
            Self::Blocks => gettext("Grid · Chosen, a Block Sizes result"),
        }
    }

    /// What it is shown on when `asked` is asked for.
    pub(super) fn target(self, asked: Target) -> Target {
        let (places, other): (&[PlaceId], PlaceId) = match self {
            // The newest result of each computer.
            Self::History if asked.computer != Computer::None => return asked,
            Self::Finished => (&[PlaceId::Laptop, PlaceId::Folder], PlaceId::Home),
            Self::Fast => (&[], PlaceId::Scratch),
            Self::Slow | Self::Failed => (&[], PlaceId::Stick),
            Self::NotFromDrive => (&[PlaceId::UsbSsd], PlaceId::Home),
            Self::NotVerified => (&[PlaceId::FShare], PlaceId::FPool),
            Self::Btrfs => (&[], PlaceId::UsbSsd),
            Self::History
            | Self::Baseline
            | Self::Marks
            | Self::ReadingOnly
            | Self::One
            | Self::Stopped
            | Self::Early
            | Self::Running
            | Self::Blocks => (&[], PlaceId::Home),
        };
        let asked = asked.place.filter(|place| places.contains(place));
        Target::place(asked.unwrap_or(other))
    }

    /// What it is made of, from `base`.
    pub(super) fn scene(self, base: Scene) -> Scene {
        let quick = |quick| Test {
            kind: Kind::Quick(quick),
            limit: None,
        };
        let finished = Scene {
            run: Some(RunScene::Finished),
            ..base.clone()
        };
        let with_run = |run| Scene {
            run: Some(run),
            ..base.clone()
        };
        match self {
            Self::Finished | Self::Fast | Self::Slow | Self::NotVerified | Self::Btrfs => finished,
            Self::History => Scene {
                page: Page::Result,
                ..base
            },
            Self::Baseline => Scene {
                manner: Manner::SlowerThanBaseline,
                ..finished
            },
            Self::Marks => Scene {
                manner: Manner::Marked,
                ..finished
            },
            Self::NotFromDrive => Scene {
                is_from_memory: true,
                ..finished
            },
            Self::ReadingOnly => Scene {
                test: quick(Quick {
                    directions: Directions::ReadingOnly,
                    ..Quick::default()
                }),
                ..finished
            },
            Self::One => Scene {
                test: quick(Quick {
                    workloads: Workloads::One(Workload::SmallOne),
                    ..Quick::default()
                }),
                ..finished
            },
            Self::Stopped => with_run(RunScene::Stopped),
            Self::Early => with_run(RunScene::StoppedAt(13)),
            Self::Failed => with_run(RunScene::Failed(Failure::Unplugged, 32)),
            Self::Running => with_run(RunScene::Running(47)),
            Self::Blocks => Scene {
                test: BLOCK_SIZES,
                ..finished
            },
        }
    }
}
