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

use super::*;

/// The grids on "Home" of the desktop, which a capture has to tell from each other.
const ON_HOME: [Grid; 8] = [
    Grid::Finished,
    Grid::Baseline,
    Grid::Marks,
    Grid::NotFromDrive,
    Grid::ReadingOnly,
    Grid::One,
    Grid::Stopped,
    Grid::Early,
];

/// What the answer on "Home" says as in `grid`.
fn answered(grid: Grid) -> Shown {
    let is_over_early = matches!(grid, Grid::Stopped | Grid::Early);
    let title = if grid == Grid::Stopped {
        "Stopped in Round 3 of 5"
    } else if grid == Grid::Early {
        "Stopped in Round 1 of 5"
    } else {
        "Quick Test Finished"
    };
    let mut content = vec![
        "Home",
        "Home · Samsung SSD 990 PRO 4TB · Today, 12:20",
        title,
        "Details",
        "Grid",
        "Reading, MB/s",
        "Writing, MB/s",
        "SEQ1M Q8T1",
        "SEQ1M Q1T1",
        "RND4K Q32T1",
        "RND4K Q1T1",
        "Details has every repeat, and more about this drive and the test.",
        "Done",
        "Run Again",
    ];
    content.push(if grid == Grid::NotFromDrive {
        "2 values did not come from the drive. They came mostly from memory."
    } else {
        "Verified. The drive’s own counters confirm it."
    });
    content.push(if is_over_early {
        "The median of the finished repeats, not the best one. The bar has the same scale."
    } else {
        "The median of 5 repeats, not the best one. The bar has the same scale."
    });
    if !is_over_early {
        content.push("Compare With Baseline");
    }
    let remarks: [(Grid, &[&str]); 5] = [
        (
            Grid::Baseline,
            &["Compared with the baseline: slower in 2 of 8 values."],
        ),
        (
            Grid::Marks,
            &[
                "Where the repeats varied a lot, only very large differences can be seen.",
                "Values measured while other programs used the drive are probably too low.",
            ],
        ),
        (Grid::ReadingOnly, &["—", "Reading only"]),
        (Grid::One, &["—", "Not part of this test"]),
        (Grid::Early, &["—", "Not measured"]),
    ];
    for (_, texts) in remarks.iter().filter(|(of, _)| *of == grid) {
        content.extend(*texts);
    }
    let mut content: Vec<String> = content.into_iter().map(str::to_owned).collect();
    content.extend(Workload::ALL.map(results::workload));
    Shown {
        content,
        dialog: Vec::new(),
        sidebar: Vec::new(),
        toasts: Vec::new(),
        highlighted: Vec::new(),
        selected: Some("Home: Samsung SSD 990 PRO 4TB, 4 TB".to_owned()),
    }
}

#[test]
fn the_grids_are_told_apart() {
    for grid in ON_HOME {
        for shown in ON_HOME {
            let readiness = page_of_grid(grid, PlaceId::Home, &answered(shown));
            assert_eq!(
                readiness.is_ok(),
                shown == grid,
                "{grid:?} while {shown:?} is shown: {readiness:?}"
            );
        }
        // Every part but the other toggle and the reason of a dash in the first round is looked for.
        for part in 0..answered(grid).content.len() {
            let mut without = answered(grid);
            let text = without.content.remove(part);
            let is_found = page_of_grid(grid, PlaceId::Home, &without)
                .and_then(|()| has_grid(&without.content, true))
                .is_err();
            let is_free = ["Details", "Not measured"].contains(&text.as_str());
            assert_eq!(is_found, !is_free, "{grid:?} without “{text}”");
        }
    }
}

/// A result that is shown as the grid is no picture of Details, nor the other way round.
#[test]
fn a_grid_is_shown_only_where_it_is_chosen() {
    let grid = answered(Grid::Finished).content;
    assert_eq!(has_grid(&grid, true), Ok(()));
    assert!(has_grid(&grid, false).is_err() && has_grid(&[], true).is_err());
    assert!(shows_grid(State::Grid(Grid::History)));
    for state in [
        State::Finished,
        State::HistoryResult,
        State::Grid(Grid::Running),
        State::Grid(Grid::Blocks),
    ] {
        assert!(!shows_grid(state), "{}", state.id());
    }
}
