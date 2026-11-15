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

/// A row of the table of the roadmap.
#[derive(Debug)]
struct Row {
    state: State,
    /// The IDs of its places or computers.
    on: Vec<String>,
    task: u8,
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

fn table(roadmap: &str) -> Vec<Row> {
    roadmap
        .lines()
        .skip_while(|line| !line.starts_with("| State | ID | Places or machines |"))
        .skip(2)
        .take_while(|line| line.starts_with('|'))
        .map(|line| {
            let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
            let [_, state, on, task, other] = cells.as_slice() else {
                panic!("a row of another form: {line}");
            };
            let id = ids(state).concat();
            Row {
                state: State::from_id(&id).unwrap_or_else(|| panic!("no state: {line}")),
                on: places(on),
                task: task.parse().unwrap_or_else(|_| panic!("no task: {line}")),
                other: ids(other).pop().unwrap_or_else(|| (*other).to_owned()),
            }
        })
        .collect()
}

/// What is wrong with `manifest` when the pairs of `table` up to `task` are due.
fn problems(manifest: &[Entry], table: &[Row], task: u8) -> Vec<String> {
    let mut problems = Vec::new();
    let mut taken = BTreeSet::new();
    for entry in manifest {
        let state = entry.state.id();
        let row = table.iter().find(|row| row.state == entry.state);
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
        for id in &row.on {
            if !taken.contains(&(row.state.id(), id.as_str())) {
                problems.push(format!("{} on {id} is missing", row.state.id()));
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
        found(State::Plugged, &[On::Place(PlaceId::Home)], 6)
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
    // A later task makes its pairs due.
    assert!(
        problems(&[], &table, u8::MAX).contains(&"plugged on a-home is missing".to_owned()),
        "the pairs of all tasks"
    );
}

/// The table and `State::target` say the same of every place and computer.
#[test]
fn the_demo_goes_where_the_table_says() {
    let table = table(ROADMAP);
    assert_eq!(table.len(), State::ALL.len());
    for row in &table {
        let state = row.state.id();
        for place in PlaceId::ALL {
            let shown = row.state.target(Target::place(place));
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
                let shown = row.state.target(Target::computer(computer)).computer;
                let expected = if row.on.iter().any(|id| id == computer.id()) {
                    computer
                } else {
                    Computer::Desktop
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
    assert_eq!(shots.len(), 184 * 4);
    assert!(names.contains("window-desktop-wide-light"));
    assert!(names.contains("untestable-g-full-narrow-dark"));
}
