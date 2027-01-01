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

use std::collections::BTreeSet;

use super::*;

const ROADMAP: &str = include_str!("../../../../docs/internal/roadmap.md");

const HEADING: &str = "| State | ID | Places or machines |";

/// A row of a table of the roadmap.
#[derive(Clone, Debug)]
struct Row {
    /// The ID of its state, which the demo need not have before the row is due.
    state: String,
    /// The IDs of its places or computers.
    on: Vec<String>,
    task: Task,
    /// Where any other place goes: an ID, or "by its machine".
    other: String,
}

/// The words between backticks.
fn ids(cell: &str) -> Vec<String> {
    cell.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// The places or computers of a cell: "`testable` but `f-share`", or a list.
fn places(cell: &str) -> Vec<String> {
    let (listed, left_out) = cell.split_once(" but ").unwrap_or((cell, ""));
    let left_out = ids(left_out);
    ids(listed)
        .into_iter()
        .flat_map(|id| {
            if id == "testable" {
                PlaceId::ALL
                    .into_iter()
                    .filter(|place| place.is_testable())
                    .map(|place| place.id().to_owned())
                    .collect()
            } else {
                vec![id]
            }
        })
        .filter(|id| !left_out.contains(id))
        .collect()
}

/// "M3.8".
fn task(cell: &str) -> Option<Task> {
    let (milestone, number) = cell.strip_prefix('M')?.split_once('.')?;
    Some(Task {
        milestone: milestone.parse().ok()?,
        number: number.parse().ok()?,
    })
}

/// The rows of every table of pairs, in the order of the milestones.
fn table(roadmap: &str) -> Vec<Row> {
    let lines: Vec<&str> = roadmap.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter(|(_, line)| line.starts_with(HEADING))
        .flat_map(|(heading, _)| {
            lines
                .iter()
                .skip(heading + 2)
                .take_while(|line| line.starts_with('|'))
        })
        .map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let [_, state, on, due, other] = cells.as_slice() else {
                panic!("a row of another form: {line}");
            };
            Row {
                state: ids(state).concat(),
                on: places(on),
                task: task(due).unwrap_or_else(|| panic!("no task: {line}")),
                other: ids(other).pop().unwrap_or_else(|| (*other).to_owned()),
            }
        })
        .collect()
}

/// What is wrong with `manifest` when the pairs of `table` up to `task` are due.
fn problems(manifest: &[Entry], table: &[Row], task: Task) -> Vec<String> {
    let mut problems = Vec::new();
    let mut taken = BTreeSet::new();
    for entry in manifest {
        let state = entry.state.id();
        let row = table.iter().find(|row| row.state == state);
        for on in entry.on {
            let id = on.id();
            match row {
                None => problems.push(format!("{state} is not in the table")),
                Some(row) if !row.on.iter().any(|listed| listed == id) => {
                    problems.push(format!("{state} on {id} goes to {}", row.other));
                }
                Some(row) if row.task > task => {
                    problems.push(format!("{state} on {id} is not due"));
                }
                Some(_) => {}
            }
            if entry.state.target(on.target()) != on.target() {
                problems.push(format!("the demo shows {state} not on {id}"));
            }
            if !taken.insert((state, id)) {
                problems.push(format!("{state} on {id} is taken twice"));
            }
        }
    }
    for row in table.iter().filter(|row| row.task <= task) {
        let state = row.state.as_str();
        if State::from_id(state).is_none() {
            problems.push(format!("the demo has no state {state}"));
        }
        for id in &row.on {
            if !taken.contains(&(state, id.as_str())) {
                problems.push(format!("{state} on {id} is missing"));
            }
        }
    }
    problems
}

#[test]
fn the_manifest_has_every_pair_that_is_due_and_no_other() {
    assert_eq!(
        problems(MANIFEST, &table(ROADMAP), CURRENT_TASK),
        Vec::<String>::new()
    );
}

/// The control of the test above: each kind of mistake is found.
#[test]
fn a_manifest_that_is_wrong_is_found_out() {
    let table = table(ROADMAP);
    let found = |state, on: &'static [On], task| -> Vec<String> {
        let others = MANIFEST.iter().filter(|entry| entry.state != state);
        let manifest: Vec<Entry> = others
            .map(|entry| Entry {
                state: entry.state,
                on: entry.on,
            })
            .chain([Entry { state, on }])
            .collect();
        problems(&manifest, &table, task)
    };
    // A pair that the table gives to another drive.
    assert_eq!(
        found(
            State::Gone,
            &[
                On::Place(PlaceId::UsbSsd),
                On::Place(PlaceId::Stick),
                On::Place(PlaceId::HardDisk),
                On::Place(PlaceId::Home),
            ],
            CURRENT_TASK
        ),
        [
            "gone on a-home goes to d",
            "the demo shows gone not on a-home"
        ]
    );
    // One that is due and not there.
    assert_eq!(
        found(
            State::Gone,
            &[On::Place(PlaceId::UsbSsd), On::Place(PlaceId::HardDisk)],
            CURRENT_TASK
        ),
        ["gone on d is missing"]
    );
    // One of a later task, whose page is not there yet.
    assert!(
        found(
            State::Plugged,
            &[On::Place(PlaceId::Home)],
            Task {
                milestone: 3,
                number: 6
            }
        )
        .contains(&"plugged on a-home is not due".to_owned())
    );
    // One that is there twice.
    assert_eq!(
        found(
            State::None,
            &[On::Computer(Computer::None), On::Computer(Computer::None)],
            CURRENT_TASK
        ),
        ["none on none is taken twice"]
    );
    // One of the last task of M3 that is missing.
    assert_eq!(
        found(
            State::HistoryResult,
            &[On::Computer(Computer::Desktop)],
            CURRENT_TASK
        ),
        ["history-result on laptop is missing"]
    );
}

/// A row that is due needs a state in the demo; a later one may lack it.
#[test]
fn only_a_row_that_is_due_needs_a_state() {
    let with = |due: Task| -> Vec<String> {
        let mut table = table(ROADMAP);
        table.push(Row {
            state: "unknown".to_owned(),
            on: vec!["a-home".to_owned()],
            task: due,
            other: "a-home".to_owned(),
        });
        problems(MANIFEST, &table, CURRENT_TASK)
    };
    assert_eq!(
        with(CURRENT_TASK),
        [
            "the demo has no state unknown",
            "unknown on a-home is missing"
        ]
    );
    let later = Task {
        milestone: CURRENT_TASK.milestone,
        number: CURRENT_TASK.number + 1,
    };
    assert_eq!(with(later), Vec::<String>::new());
}

/// A task of an earlier milestone comes before one of a later, whatever their numbers.
#[test]
fn the_tables_of_all_milestones_are_read_in_their_order() {
    let table = table(ROADMAP);
    let blocks = table.iter().find(|row| row.state == "blocks-start");
    let blocks = blocks.expect("the table of M4 is read");
    assert_eq!(task("M4.2"), Some(blocks.task));
    assert!(task("M3.8") < task("M4.2"));
    let sustained = table.iter().find(|row| row.state == "sustained-start");
    let sustained = sustained.expect("the table of M5 is read");
    assert_eq!(task("M5.2"), Some(sustained.task));
    assert!(!sustained.on.iter().any(|id| id == "f-pool"));
    assert!(task("M4.4") < task("M5.2"));
    assert_eq!(task("8"), None);
}

/// The table and `State::target` say the same of every place and computer.
#[test]
fn the_demo_goes_where_the_table_says() {
    let table = table(ROADMAP);
    let due: Vec<(&Row, State)> = table
        .iter()
        .filter(|row| row.task <= CURRENT_TASK)
        .map(|row| {
            let state = State::from_id(&row.state);
            (row, state.unwrap_or_else(|| panic!("no state: {row:?}")))
        })
        .collect();
    let states: BTreeSet<&str> = due.iter().map(|(_, state)| state.id()).collect();
    assert_eq!(states.len(), due.len(), "a state has one row");
    assert_eq!(states, State::ALL.iter().map(|state| state.id()).collect());
    for (row, shown_state) in due {
        let state = shown_state.id();
        for place in PlaceId::ALL {
            let shown = shown_state.target(Target::place(place));
            let expected = if row.on.iter().any(|id| id == place.id()) {
                Target::place(place)
            } else if row.other == "by its machine" {
                assert_eq!(
                    shown.computer,
                    place.computer(),
                    "{state} on {}",
                    place.id()
                );
                continue;
            } else {
                PlaceId::from_id(&row.other)
                    .map_or_else(|| Target::computer(Computer::None), Target::place)
            };
            assert_eq!(shown, expected, "{state} on {}", place.id());
        }
        for computer in Computer::ALL {
            if row.other == "by its machine" {
                let shown = shown_state.target(Target::computer(computer)).computer;
                // The laptop shows it too where its picture is not taken.
                let is_listed = row.on.iter().any(|id| id == computer.id());
                let expected = if computer == Computer::None && !is_listed {
                    Computer::Desktop
                } else {
                    computer
                };
                assert_eq!(shown, expected, "{state} on {}", computer.id());
            }
        }
    }
}

#[test]
fn every_shot_has_a_name_of_its_own() {
    let shots = shots(MANIFEST);
    let names: BTreeSet<String> = shots.iter().map(|shot| shot.name()).collect();
    assert_eq!(names.len(), shots.len());
    assert!(names.contains("window-desktop-wide-light"));
    assert!(names.contains("untestable-g-full-narrow-dark"));
}

/// Every pair has its picture, and every state one in each width and style.
#[test]
fn a_state_is_taken_whole_once_and_its_other_places_wide_and_light() {
    let shots = shots(MANIFEST);
    let taken = |state: State, on: On| -> Vec<(Width, Style)> {
        let of_pair = shots
            .iter()
            .filter(|shot| shot.state == state && shot.on == on);
        of_pair.map(|shot| (shot.width, shot.style)).collect()
    };
    let whole = [
        (Width::Wide, Style::Light),
        (Width::Wide, Style::Dark),
        (Width::Narrow, Style::Light),
        (Width::Narrow, Style::Dark),
    ];
    let mut pairs = 0;
    for entry in MANIFEST {
        for (number, on) in entry.on.iter().enumerate() {
            pairs += 1;
            let is_whole = number == 0 || ALSO_WHOLE.contains(&(entry.state, *on));
            let expected = if is_whole { &whole[..] } else { &whole[..1] };
            assert_eq!(
                taken(entry.state, *on),
                expected,
                "{} on {}",
                entry.state.id(),
                on.id()
            );
        }
    }
    for (state, on) in ALSO_WHOLE {
        assert_eq!(taken(state, on), whole, "{} is not taken", state.id());
    }
    assert_eq!((pairs, MANIFEST.len(), shots.len()), (295, 74, 526));
}

/// The listing shows nothing that the review of the pictures does not, in the window of the listing, and under
/// names of its own.
#[test]
fn every_store_shot_is_a_pair_of_the_manifest() {
    let review = shots(MANIFEST);
    let mut names = BTreeSet::new();
    for store in STORE {
        let shot = store.shot(Style::Dark);
        assert_eq!((shot.width, shot.style), (Width::Listing, Style::Dark));
        assert!(
            review
                .iter()
                .any(|other| (other.state, other.on) == (shot.state, shot.on)),
            "{} is not in the manifest",
            store.name
        );
        assert!(names.insert(store.name), "{} is there twice", store.name);
    }
    assert!((3..=6).contains(&names.len()), "{names:?}");
}
