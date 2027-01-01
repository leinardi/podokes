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

//! The states of the review controls (ui.md, "The states of the review controls") that the milestones so far
//! show, and what each is made of. The table of the roadmap says which places each is for.

use bench::{
    event::Failure,
    test::{Kind, Test},
};
use gettextrs::gettext;

pub(crate) use self::grid::Grid;
use super::{
    hardware::{Computer, PlaceId, Usb},
    stage::{sustained_write, usual_test},
};
use crate::{start_view::BLOCK_SIZES, window::Part};

mod grid;

/// A state of the review controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum State {
    /// The window as it opens.
    Window,
    Loading,
    /// No drive can be tested.
    None,
    Untestable,
    /// The selected drive was unplugged.
    Gone,
    First,
    #[default]
    Ready,
    ReadyNew,
    ReadyOther,
    Warnings,
    Leftover,
    WritingFile,
    Running,
    Stopping,
    Closing,
    Finished,
    Baseline,
    NoBaseline,
    NotFromDrive,
    Stopped,
    FailedUnplugged,
    FailedFull,
    FailedRead,
    FailedWrite,
    FailedStart,
    Plugged,
    HistoryEmpty,
    History,
    HistoryMany,
    HistorySearch,
    HistorySelect,
    HistoryDamaged,
    HistoryResult,
    CompareNothing,
    CompareSame,
    CompareMixed,
    CompareThree,
    CompareUnlike,
    CompareBlocks,
    CompareSustained,
    ShareQuick,
    ShareBlocks,
    ShareSustained,
    ShareText,
    ShareNoFio,
    Preferences,
    Report,
    Shortcuts,
    About,
    BlocksStart,
    BlocksRunning,
    BlocksFinished,
    SustainedStart,
    SustainedLarge,
    SustainedRunning,
    SustainedDrop,
    SustainedSteady,
    SustainedStopped,
    /// One with the grid of a quick test.
    Grid(Grid),
}

/// What a state is shown on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) computer: Computer,
    /// The selected place; `None` on the computer where none can be tested.
    pub(crate) place: Option<PlaceId>,
}

impl Target {
    pub(crate) const fn computer(computer: Computer) -> Self {
        Self {
            computer,
            place: computer.first_place(),
        }
    }

    pub(crate) const fn place(place: PlaceId) -> Self {
        Self {
            computer: place.computer(),
            place: Some(place),
        }
    }
}

impl Default for Target {
    fn default() -> Self {
        Self::computer(Computer::default())
    }
}

impl State {
    pub(crate) const ALL: [Self; 74] = [
        Self::Window,
        Self::First,
        Self::Loading,
        Self::None,
        Self::Untestable,
        Self::Ready,
        Self::ReadyNew,
        Self::ReadyOther,
        Self::Warnings,
        Self::Leftover,
        Self::WritingFile,
        Self::Running,
        Self::Stopping,
        Self::Finished,
        Self::Baseline,
        Self::NoBaseline,
        Self::NotFromDrive,
        Self::Stopped,
        Self::FailedUnplugged,
        Self::FailedFull,
        Self::FailedRead,
        Self::FailedWrite,
        Self::FailedStart,
        Self::Closing,
        Self::Gone,
        Self::Plugged,
        Self::HistoryEmpty,
        Self::History,
        Self::HistoryMany,
        Self::HistorySearch,
        Self::HistorySelect,
        Self::HistoryDamaged,
        Self::HistoryResult,
        Self::CompareNothing,
        Self::CompareSame,
        Self::CompareMixed,
        Self::CompareThree,
        Self::CompareUnlike,
        Self::CompareBlocks,
        Self::CompareSustained,
        Self::ShareQuick,
        Self::ShareBlocks,
        Self::ShareSustained,
        Self::ShareText,
        Self::ShareNoFio,
        Self::Preferences,
        Self::Report,
        Self::Shortcuts,
        Self::About,
        Self::BlocksStart,
        Self::BlocksRunning,
        Self::BlocksFinished,
        Self::SustainedStart,
        Self::SustainedLarge,
        Self::SustainedRunning,
        Self::SustainedDrop,
        Self::SustainedSteady,
        Self::SustainedStopped,
        Self::Grid(Grid::Finished),
        Self::Grid(Grid::Fast),
        Self::Grid(Grid::Slow),
        Self::Grid(Grid::History),
        Self::Grid(Grid::Baseline),
        Self::Grid(Grid::Marks),
        Self::Grid(Grid::NotFromDrive),
        Self::Grid(Grid::NotVerified),
        Self::Grid(Grid::Btrfs),
        Self::Grid(Grid::ReadingOnly),
        Self::Grid(Grid::One),
        Self::Grid(Grid::Stopped),
        Self::Grid(Grid::Early),
        Self::Grid(Grid::Failed),
        Self::Grid(Grid::Running),
        Self::Grid(Grid::Blocks),
    ];

    /// Its name on the command line and in the table of the roadmap.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Loading => "loading",
            Self::None => "none",
            Self::Untestable => "untestable",
            Self::Gone => "gone",
            Self::First => "first",
            Self::Ready => "ready",
            Self::ReadyNew => "ready-new",
            Self::ReadyOther => "ready-other",
            Self::Warnings => "warnings",
            Self::Leftover => "leftover",
            Self::WritingFile => "writing-file",
            Self::Running => "running",
            Self::Stopping => "stopping",
            Self::Closing => "closing",
            Self::Finished => "finished",
            Self::Baseline => "baseline",
            Self::NoBaseline => "no-baseline",
            Self::NotFromDrive => "not-from-drive",
            Self::Stopped => "stopped",
            Self::FailedUnplugged => "failed-unplugged",
            Self::FailedFull => "failed-full",
            Self::FailedRead => "failed-read",
            Self::FailedWrite => "failed-write",
            Self::FailedStart => "failed-start",
            Self::Plugged => "plugged",
            Self::HistoryEmpty => "history-empty",
            Self::History => "history",
            Self::HistoryMany => "history-many",
            Self::HistorySearch => "history-search",
            Self::HistorySelect => "history-select",
            Self::HistoryDamaged => "history-damaged",
            Self::HistoryResult => "history-result",
            Self::CompareNothing => "compare-nothing",
            Self::CompareSame => "compare-same",
            Self::CompareMixed => "compare-mixed",
            Self::CompareThree => "compare-three",
            Self::CompareUnlike => "compare-unlike",
            Self::CompareBlocks => "compare-blocks",
            Self::CompareSustained => "compare-sustained",
            Self::ShareQuick => "share-quick",
            Self::ShareBlocks => "share-blocks",
            Self::ShareSustained => "share-sustained",
            Self::ShareText => "share-text",
            Self::ShareNoFio => "share-no-fio",
            Self::Preferences => "preferences",
            Self::Report => "report",
            Self::Shortcuts => "shortcuts",
            Self::About => "about",
            Self::BlocksStart => "blocks-start",
            Self::BlocksRunning => "blocks-running",
            Self::BlocksFinished => "blocks-finished",
            Self::SustainedStart => "sustained-start",
            Self::SustainedLarge => "sustained-large",
            Self::SustainedRunning => "sustained-running",
            Self::SustainedDrop => "sustained-drop",
            Self::SustainedSteady => "sustained-steady",
            Self::SustainedStopped => "sustained-stopped",
            Self::Grid(grid) => grid.id(),
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|state| state.id() == id)
    }

    /// Its item in the menu.
    pub(crate) fn title(self) -> String {
        match self {
            Self::Window => gettext("Start · The window"),
            Self::Loading => gettext("Start · Reading the drives"),
            Self::None => gettext("Start · No drive can be tested"),
            Self::Untestable => gettext("Start · A place that cannot be tested"),
            Self::First => gettext("Start · First start, nothing measured yet"),
            Self::Ready => gettext("Start · Ready, with earlier results"),
            Self::ReadyNew => gettext("Start · Ready, no earlier results for this drive"),
            Self::ReadyOther => {
                gettext("Start · Earlier results only from another place of the drive")
            }
            Self::Warnings => gettext("Start · Warnings before the start"),
            Self::Leftover => gettext("Start · A test file from last time was removed"),
            Self::WritingFile => gettext("Quick · Writing the test file"),
            Self::Running => gettext("Quick · Running"),
            Self::Stopping => gettext("Quick · Stopping"),
            Self::Finished => gettext("Quick · Finished"),
            Self::Baseline => gettext("Quick · Finished, compared with the baseline"),
            Self::NoBaseline => gettext("Quick · Finished, no baseline yet"),
            Self::NotFromDrive => gettext("Quick · Values not from the drive"),
            Self::Stopped => gettext("Quick · Stopped by the user"),
            Self::FailedUnplugged => gettext("Failure · Drive unplugged"),
            Self::FailedFull => gettext("Failure · Drive became full"),
            Self::FailedRead => gettext("Failure · Read error"),
            Self::FailedWrite => gettext("Failure · Write error"),
            Self::FailedStart => gettext("Failure · Could not start"),
            Self::Closing => gettext("Window · Closing during a test"),
            Self::Gone => gettext("Window · Drive unplugged while selected"),
            Self::Plugged => gettext("Window · Drive plugged in while a result is shown"),
            Self::HistoryEmpty => gettext("History · Empty"),
            Self::History => gettext("History · A few runs"),
            Self::HistoryMany => gettext("History · Hundreds of runs"),
            Self::HistorySearch => gettext("History · A search with no results"),
            Self::HistorySelect => gettext("History · Selecting runs to compare"),
            Self::HistoryDamaged => gettext("History · A damaged run and one that died"),
            Self::HistoryResult => gettext("History · A result opened"),
            Self::CompareNothing => gettext("Compare · Nothing to compare"),
            Self::CompareSame => gettext("Compare · No meaningful difference anywhere"),
            Self::CompareMixed => gettext("Compare · Mixed results"),
            Self::CompareThree => gettext("Compare · Three runs"),
            Self::CompareUnlike => gettext("Compare · Not comparable"),
            Self::CompareBlocks => gettext("Compare · Block sizes, overlaid"),
            Self::CompareSustained => gettext("Compare · Sustained writes, overlaid"),
            Self::ShareQuick => gettext("Share · A quick test"),
            Self::ShareBlocks => gettext("Share · Block sizes"),
            Self::ShareSustained => gettext("Share · A sustained write"),
            Self::ShareText => gettext("Share · Text for forums"),
            Self::ShareNoFio => gettext("Share · fio version missing"),
            Self::Preferences => gettext("Dialogs · Preferences"),
            Self::Report => gettext("Dialogs · Support report"),
            Self::Shortcuts => gettext("Dialogs · Keyboard shortcuts"),
            Self::About => gettext("Dialogs · About"),
            Self::BlocksStart => gettext("Block sizes · Before the start"),
            Self::BlocksRunning => gettext("Block sizes · Running"),
            Self::BlocksFinished => gettext("Block sizes · Finished"),
            Self::SustainedStart => gettext("Sustained · Before the start"),
            Self::SustainedLarge => gettext("Sustained · A very large write"),
            Self::SustainedRunning => gettext("Sustained · Running"),
            Self::SustainedDrop => gettext("Sustained · Finished, a drop found"),
            Self::SustainedSteady => gettext("Sustained · Finished, no slowdown within the limit"),
            Self::SustainedStopped => gettext("Sustained · Stopped"),
            Self::Grid(grid) => grid.title(),
        }
    }

    /// The state of the start that `target` has.
    pub(crate) fn fitting(target: Target) -> Self {
        [
            Self::Ready,
            Self::ReadyNew,
            Self::Untestable,
            Self::Grid(Grid::Fast),
        ]
        .into_iter()
        .find(|state| state.target(target) == target)
        .unwrap_or(Self::None)
    }

    /// The state in which `target` is shown after this one: this one, if it is for that place too.
    pub(crate) fn on(self, target: Target) -> Self {
        if self.target(target) == target {
            self
        } else {
            Self::fitting(target)
        }
    }

    /// What it is shown on when `asked` is asked for: another place where it needs one.
    pub(crate) fn target(self, asked: Target) -> Target {
        use PlaceId::{
            FPool, FShare, Folder, GFull, GNoAccess, GNotMounted, GReadOnly, HardDisk, Home,
            Laptop, SataSsd, Steam, Stick, UsbSsd,
        };
        // No other state has that drive.
        let asked = if asked.place == Some(PlaceId::Scratch) {
            Target::default()
        } else {
            asked
        };
        let one_of = |places: &[PlaceId], other: PlaceId| {
            Target::place(
                asked
                    .place
                    .filter(|place| places.contains(place))
                    .unwrap_or(other),
            )
        };
        match self {
            Self::Loading => asked,
            Self::Grid(grid) => grid.target(asked),
            Self::Window
            | Self::HistoryEmpty
            | Self::History
            | Self::HistoryMany
            | Self::HistorySearch
            | Self::HistorySelect
            | Self::HistoryDamaged
            | Self::HistoryResult
            | Self::Preferences
            | Self::Report
            | Self::Shortcuts
            | Self::About => {
                if asked.computer == Computer::None {
                    Target::default()
                } else {
                    asked
                }
            }
            Self::None => Target::computer(Computer::None),
            Self::Untestable => one_of(&[GFull, GReadOnly, GNotMounted, GNoAccess], GFull),
            Self::Gone | Self::FailedUnplugged => one_of(&[UsbSsd, Stick, HardDisk], Stick),
            Self::ReadyOther => Target::place(Steam),
            Self::Plugged
            | Self::CompareNothing
            | Self::CompareSame
            | Self::CompareBlocks
            | Self::ShareQuick
            | Self::ShareText
            | Self::ShareNoFio => Target::place(Home),
            // Those with such a run.
            Self::ShareBlocks => one_of(&[Home, Laptop], Home),
            Self::ShareSustained => one_of(&[Stick, Laptop], Stick),
            // The drives whose runs are like that.
            Self::CompareMixed | Self::CompareSustained => Target::place(Laptop),
            Self::CompareThree => Target::place(HardDisk),
            Self::CompareUnlike => Target::place(Stick),
            Self::Ready => one_of(
                &[
                    Home, Steam, SataSsd, UsbSsd, Stick, HardDisk, FPool, Folder, Laptop,
                ],
                Home,
            ),
            Self::Baseline => one_of(&[Home, Stick, HardDisk, Laptop], Home),
            Self::NoBaseline => one_of(&[Steam, SataSsd, UsbSsd, FPool, FShare], SataSsd),
            // Both need a drive whose counters are known.
            Self::Warnings | Self::NotFromDrive => one_of(
                &[Home, Steam, SataSsd, UsbSsd, Stick, HardDisk, Laptop],
                Home,
            ),
            // They need the counters of the drive.
            Self::SustainedStart | Self::SustainedRunning | Self::SustainedStopped => one_of(
                &[Home, Steam, SataSsd, UsbSsd, Stick, HardDisk, Laptop],
                SataSsd,
            ),
            // The amount for the home folder is reached before the drop of its drive is certain.
            Self::SustainedDrop => one_of(&[Steam, Stick, Laptop], Stick),
            Self::SustainedSteady => one_of(&[Home, SataSsd, UsbSsd, HardDisk], SataSsd),
            // Those with room for more than a tenth of the drive.
            Self::SustainedLarge => one_of(&[SataSsd, UsbSsd, Stick, HardDisk, Laptop], SataSsd),
            Self::First
            | Self::ReadyNew
            | Self::Leftover
            | Self::WritingFile
            | Self::Running
            | Self::Stopping
            | Self::Closing
            | Self::Finished
            | Self::Stopped
            | Self::FailedFull
            | Self::FailedRead
            | Self::FailedWrite
            | Self::FailedStart
            | Self::BlocksStart
            | Self::BlocksRunning
            | Self::BlocksFinished => Target::place(
                asked
                    .place
                    .filter(|place| place.is_testable())
                    .unwrap_or(Home),
            ),
        }
    }

    /// What it is made of on `asked`.
    pub(crate) fn scene(self, asked: Target) -> Scene {
        let target = self.target(asked);
        let base = Scene::on(target);
        // A target of these states has a place.
        let place = target.place.unwrap_or(PlaceId::Home);
        let with_page = |page| Scene {
            page,
            ..base.clone()
        };
        let with_run = |run| Scene {
            run: Some(run),
            ..base.clone()
        };
        let with_test = |test, run| Scene {
            test,
            ..with_run(run)
        };
        match self {
            Self::Window | Self::None | Self::Untestable | Self::Ready | Self::Warnings => base,
            Self::Loading => with_page(Page::Loading),
            Self::Gone => with_page(Page::Unplugged),
            Self::First => Scene {
                history: History::Empty,
                ..base
            },
            Self::ReadyNew => Scene {
                history: History::WithoutDrive(place),
                ..base
            },
            Self::ReadyOther => Scene {
                history: History::WithoutPlace(place),
                ..base
            },
            Self::Leftover => Scene {
                has_leftover: true,
                ..base
            },
            Self::WritingFile => with_run(RunScene::WritingFile),
            Self::Running => with_run(RunScene::Running(47)),
            Self::Stopping => with_run(RunScene::Stopping),
            Self::Closing => with_run(RunScene::Closing),
            Self::Finished | Self::Baseline => with_run(RunScene::Finished),
            Self::NoBaseline => Scene {
                history: History::WithoutPlace(place),
                ..with_run(RunScene::Finished)
            },
            Self::NotFromDrive => Scene {
                is_from_memory: true,
                ..with_run(RunScene::Finished)
            },
            Self::Stopped => with_run(RunScene::Stopped),
            Self::FailedUnplugged => with_run(RunScene::Failed(Failure::Unplugged, 32)),
            Self::FailedFull => with_run(RunScene::Failed(Failure::Full, 62)),
            Self::FailedRead => with_run(RunScene::Failed(Failure::ReadError, 41)),
            Self::FailedWrite => with_run(RunScene::Failed(Failure::WriteError, 71)),
            Self::FailedStart => with_run(RunScene::NotStarted),
            Self::Plugged => Scene {
                comes_late: Some(Usb::Ssd),
                ..with_run(RunScene::Finished)
            },
            Self::HistoryEmpty
            | Self::History
            | Self::HistoryMany
            | Self::HistorySearch
            | Self::HistorySelect
            | Self::HistoryDamaged
            | Self::HistoryResult => self.of_history(base),
            Self::CompareNothing => with_page(Page::Compare(Comparison::Nothing)),
            Self::CompareSame => with_page(Page::Compare(Comparison::Same)),
            Self::CompareMixed => with_page(Page::Compare(Comparison::Mixed)),
            Self::CompareThree => with_page(Page::Compare(Comparison::Three)),
            Self::CompareUnlike => with_page(Page::Compare(Comparison::Unlike)),
            Self::CompareBlocks => with_page(Page::Compare(Comparison::BlockSizes)),
            Self::CompareSustained => with_page(Page::Compare(Comparison::Sustained)),
            Self::ShareQuick
            | Self::ShareBlocks
            | Self::ShareSustained
            | Self::ShareText
            | Self::ShareNoFio => self.of_sharing(base),
            Self::Preferences | Self::Report | Self::Shortcuts | Self::About => self.of_menu(base),
            Self::BlocksStart => with_page(Page::Before(Before::BlockSizes)),
            Self::SustainedStart => with_page(Page::Before(Before::SustainedWrite)),
            Self::SustainedLarge => with_page(Page::Before(Before::LargeWrite)),
            Self::SustainedRunning => with_test(sustained_write(), RunScene::Running(55)),
            Self::SustainedDrop | Self::SustainedSteady => {
                with_test(sustained_write(), RunScene::Finished)
            }
            Self::SustainedStopped => with_test(sustained_write(), RunScene::StoppedAt(40)),
            Self::BlocksRunning => with_test(BLOCK_SIZES, RunScene::Running(58)),
            Self::BlocksFinished => with_test(BLOCK_SIZES, RunScene::Finished),
            Self::Grid(grid) => grid.scene(base),
        }
    }
}

impl State {
    /// What it is made of as one of the states of the dialogs of the menu, from `base`.
    fn of_menu(self, base: Scene) -> Scene {
        let dialog = if self == Self::Preferences {
            MenuDialog::Preferences
        } else if self == Self::Report {
            MenuDialog::Report
        } else if self == Self::Shortcuts {
            MenuDialog::Shortcuts
        } else {
            MenuDialog::About
        };
        Scene {
            page: Page::Menu(dialog),
            ..base
        }
    }

    /// What it is made of as one of the states of "Share Result", from `base`.
    fn of_sharing(self, base: Scene) -> Scene {
        if self == Self::ShareBlocks || self == Self::ShareSustained {
            let test = if self == Self::ShareBlocks {
                BLOCK_SIZES
            } else {
                sustained_write()
            };
            return Scene {
                page: Page::ShareNewest(test.kind),
                ..base
            };
        }
        let part = if self == Self::ShareText {
            Part::Text
        } else {
            Part::Image
        };
        Scene {
            page: Page::ShareTest(part),
            run: Some(RunScene::Finished),
            lacks_fio_version: self == Self::ShareNoFio,
            ..base
        }
    }

    /// What it is made of as one of the states of the history, from `base`.
    fn of_history(self, base: Scene) -> Scene {
        let history = if self == Self::HistoryEmpty {
            History::Empty
        } else if self == Self::HistoryMany {
            History::Many
        } else if self == Self::HistoryDamaged {
            History::Damaged
        } else {
            History::Seeded
        };
        let page = if self == Self::HistorySearch {
            Page::Search("firmware 2019")
        } else if self == Self::HistorySelect {
            Page::Select
        } else if self == Self::HistoryResult {
            Page::Result
        } else {
            Page::History
        };
        Scene {
            page,
            history,
            ..base
        }
    }
}

/// What a state is made of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Scene {
    pub(crate) target: Target,
    pub(crate) page: Page,
    pub(crate) history: History,
    /// The test of `run`.
    pub(crate) test: Test,
    /// The run that goes on or has ended.
    pub(crate) run: Option<RunScene>,
    /// How the run goes.
    pub(crate) manner: Manner,
    /// Whether the small reads of the run come from memory.
    pub(crate) is_from_memory: bool,
    /// Whether the record of the run does not name the version of fio.
    pub(crate) lacks_fio_version: bool,
    /// Whether a test file of an interrupted test was removed.
    pub(crate) has_leftover: bool,
    /// The drive that is plugged in once the rest is shown.
    pub(crate) comes_late: Option<Usb>,
}

/// How a run goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Manner {
    /// As the drive does.
    Usual,
    /// Slower than the baseline in two values.
    SlowerThanBaseline,
    /// With a value that varies a lot, and with others that use the drive during the small writes.
    Marked,
}

impl Scene {
    /// The page of the place of `target`, with the history and no test.
    fn on(target: Target) -> Self {
        Self {
            target,
            page: Page::Place,
            history: History::Seeded,
            test: usual_test(),
            run: None,
            manner: Manner::Usual,
            is_from_memory: false,
            lacks_fio_version: false,
            has_leftover: false,
            comes_late: None,
        }
    }
}

/// What the content pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    /// The page of the place.
    Place,
    /// "Looking for Drives".
    Loading,
    /// The page of the place, whose drive is then unplugged.
    Unplugged,
    History,
    /// The history, with a search.
    Search(&'static str),
    /// The history, with two quick tests selected where one drive has two.
    Select,
    /// The history, with its newest quick test opened.
    Result,
    /// The history, with some of its results beside each other.
    Compare(Comparison),
    /// The test that has ended, with this part of "Share Result".
    ShareTest(Part),
    /// The history, with "Share Result" of the newest test of the drive that is of this kind.
    ShareNewest(Kind),
    /// The page of the place, with the dialog before a test.
    Before(Before),
    /// The page of the place, with a dialog of the primary menu.
    Menu(MenuDialog),
}

/// A dialog of the primary menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MenuDialog {
    Preferences,
    Report,
    Shortcuts,
    About,
}

/// The results that are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Comparison {
    /// Two, of which one was deleted.
    Nothing,
    /// Two that are the same.
    Same,
    /// Two of which each is faster somewhere.
    Mixed,
    /// Three, writing.
    Three,
    /// Two with test files of different sizes.
    Unlike,
    /// Two of block sizes.
    BlockSizes,
    /// Two sustained writes.
    Sustained,
}

/// The dialog before a test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Before {
    BlockSizes,
    /// With the limits of the settings.
    SustainedWrite,
    /// With 10 minutes and 15 % of the drive.
    LargeWrite,
}

/// What the history holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum History {
    Empty,
    /// The runs of ui.md, "Seeded history".
    Seeded,
    /// Those and hundreds more.
    Many,
    /// Those without the ones of the drive of this place.
    WithoutDrive(PlaceId),
    /// Those without the ones of this place.
    WithoutPlace(PlaceId),
    /// Those, of which one is damaged and one has no end.
    Damaged,
}

/// Where a test stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RunScene {
    /// Writing the test file of round 3.
    WritingFile,
    /// At so many percent of its time.
    Running(u32),
    /// Stopping, at 55 %.
    Stopping,
    /// At 40 %, with the question of closing.
    Closing,
    Finished,
    /// Stopped at half its time, at the start of a measurement.
    Stopped,
    /// Stopped at so many percent of its time.
    StoppedAt(u32),
    /// Failed at so many percent of its time.
    Failed(Failure, u32),
    /// Refused, because fio is missing.
    NotStarted,
}
