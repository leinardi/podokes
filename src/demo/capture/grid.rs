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

//! What the states with the grid of a quick test show. That every other state has no grid is a part of it.

use bench::{
    event::{Failure, How},
    state::Direction,
    test::Workload,
};
use gettextrs::gettext;

use super::{
    Computer, PlaceId, Readiness, Shown, answer_of_block_sizes, check, has_baseline, model, newest,
    offers_baseline, page_of_test, selected,
};
use crate::{
    demo::scene::{Grid, State, Target},
    words::{
        comparison,
        format::NOTHING,
        history, live, place as sentences,
        result::{self as results, Repeats},
        run, share,
    },
};

/// Whether `texts` are those of a result that is shown as the grid, if it `is_expected`, and else of anything else.
pub(super) fn has_grid(texts: &[String], is_expected: bool) -> Readiness {
    let about_grid = gettext("Details has every repeat, and more about this drive and the test.");
    check(
        texts.contains(&about_grid) == is_expected,
        "the result is shown as the grid, or there is none",
    )
}

/// Whether the state shows a grid: a test that runs and block sizes have none.
pub(super) const fn shows_grid(state: State) -> bool {
    matches!(state, State::Grid(grid) if !matches!(grid, Grid::Running | Grid::Blocks))
}

/// Whether `shown` is the page of `grid` on `place`.
pub(super) fn page_of_grid(grid: Grid, place: PlaceId, shown: &Shown) -> Readiness {
    if matches!(grid, Grid::Running | Grid::Blocks) {
        if grid == Grid::Running {
            page_of_test(State::Running, place, shown)?;
        } else {
            answer_of_block_sizes(place, shown)?;
        }
        return check(
            !shown.content.contains(&gettext("Grid")),
            "the page has no switch",
        );
    }
    let is_gone = grid == Grid::Failed;
    if !is_gone {
        selected(shown, place)?;
    }
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    let starts = |text: &str| shown.content.iter().any(|label| label.starts_with(text));
    check(
        has_text(&place.name()) && starts(&sentences::line(&[place.name(), model(place)])),
        "the answer has the place and the model of the drive",
    )?;
    check(
        has_text(&gettext("Done")) && has_text(&gettext("Run Again")) != is_gone,
        "the answer has its buttons",
    )?;
    result(grid, place, &shown.content)
}

/// Whether `dialog` is that of the newest quick test on `computer`, which is shown as the grid.
pub(super) fn dialog_of_grid(computer: Computer, dialog: &[String]) -> Readiness {
    check(
        dialog.contains(&history::note()),
        "the dialog has the field of the note",
    )?;
    result(Grid::History, newest(computer).0, dialog)
}

/// Whether `texts` have the grid of `grid` on `place`, and what is said of it.
fn result(grid: Grid, place: PlaceId, texts: &[String]) -> Readiness {
    let has = |text: &str| texts.iter().any(|label| label == text);
    let starts = |text: &str| texts.iter().any(|label| label.starts_with(text));
    let titles: Vec<String> = match grid {
        Grid::History => vec![newest(place.computer()).1],
        Grid::Stopped => (2..=5).map(|round| live::stopped(round, 5)).collect(),
        Grid::Early => vec![live::stopped(1, 5)],
        Grid::Failed => vec![live::failed(&Failure::Unplugged)],
        Grid::Finished
        | Grid::Fast
        | Grid::Slow
        | Grid::Baseline
        | Grid::Marks
        | Grid::NotFromDrive
        | Grid::NotVerified
        | Grid::Btrfs
        | Grid::ReadingOnly
        | Grid::One
        | Grid::Running
        | Grid::Blocks => {
            let test = State::Grid(grid).scene(Target::place(place)).test;
            vec![run::title(test.kind, &How::Finished)]
        }
    };
    check(
        titles.iter().any(|title| has(title)),
        "the answer has the title of the end",
    )?;
    check(has(&gettext("Grid")), "the answer has the switch")?;
    check(
        [Direction::Reading, Direction::Writing]
            .into_iter()
            .all(|direction| has(&results::grid_column(direction))),
        "the grid has its columns",
    )?;
    check(
        Workload::ALL.into_iter().all(|workload| {
            has(&results::workload(workload)) && has(&share::code(workload.shape()))
        }),
        "the grid has a row for every way of working",
    )?;
    let is_over_early = matches!(grid, Grid::Stopped | Grid::Early | Grid::Failed);
    let is_known = place.is_on_known_drive();
    let from_memory = grid == Grid::NotFromDrive;
    for (is_expected, lead) in [
        (from_memory, results::mostly_from_memory(2, None).0),
        (!is_known, run::not_verified("").0),
        (is_known && !from_memory, results::verified(8).0),
        (!is_over_early, results::reading_the_grid(Repeats::All(5)).0),
        (
            is_over_early,
            results::reading_the_grid(Repeats::Finished).0,
        ),
        (
            grid == Grid::Baseline || (grid == Grid::History && place == PlaceId::Laptop),
            comparison::against_the_baseline(),
        ),
        // The fastest drive that there is in the demo.
        (grid == Grid::Fast, "14,7".to_owned()),
    ] {
        check(
            starts(&lead) == is_expected,
            "the grid says what the state is for, and nothing else",
        )?;
    }
    for (is_expected, text) in [
        (grid == Grid::Marks, results::grid_varied()),
        (grid == Grid::Marks, results::grid_activity()),
        (place == PlaceId::UsbSsd, results::grid_btrfs()),
        (grid == Grid::ReadingOnly, results::reading_only()),
        (grid == Grid::One, results::not_part()),
        (
            matches!(grid, Grid::ReadingOnly | Grid::One | Grid::Early),
            NOTHING.to_owned(),
        ),
    ] {
        check(
            has(&text) == is_expected,
            "the grid has the remarks of the state, and no others",
        )?;
    }
    let is_compared = !is_over_early && has_baseline(State::Finished, place);
    offers_baseline(
        is_compared,
        !is_over_early && !is_compared && !from_memory,
        texts,
    )
}

#[cfg(test)]
mod tests;
