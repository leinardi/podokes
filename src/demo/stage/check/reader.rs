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

//! What a screen reader is told of the main states, read from the accessibility bus as Orca reads it: what takes the
//! focus has a name of its own, a value is one sentence, a glyph beside a text is not read, and a graph has a summary.

use adw::prelude::*;

use super::{
    Demo,
    desktop::{Announcements, Node, is_planted, plants, tree},
    until,
};
use crate::{
    demo::{
        hardware::PlaceId,
        scene::{State, Target},
    },
    settings::QuickView,
};

/// The roles of what holds others, and passes the focus on to them. That none of them keeps it without a name is looked at
/// with the keyboard, at every stop of Tab (`super::keyboard`).
const HOLDERS: [&str; 5] = ["list", "scroll pane", "table", "page tab list", "panel"];
/// The roles of a picture.
const PICTURES: [&str; 2] = ["image", "icon"];

/// How the summary of the graph of a state begins, for those with one.
fn summaries(state: State) -> &'static [&'static str] {
    if matches!(state, State::BlocksRunning | State::BlocksFinished) {
        &["Reading and writing speed for 13 block sizes from 4 KiB to 16 MiB."]
    } else if matches!(
        state,
        State::SustainedRunning
            | State::SustainedDrop
            | State::SustainedSteady
            | State::SustainedStopped
    ) {
        &["Speed over time of the sustained write, "]
    } else if state == State::CompareBlocks {
        &["Block-size curves of 2 runs, reading."]
    } else if state == State::CompareSustained {
        &["Speed against what the drive wrote, for 2 sustained writes."]
    // The card is a picture of texts.
    } else if matches!(state, State::ShareQuick | State::ShareNoFio) {
        &["Quick test. "]
    } else if state == State::ShareBlocks {
        &["Block sizes. "]
    } else if state == State::ShareSustained {
        &["Sustained write. "]
    } else {
        &[]
    }
}

/// Whether `text` is a number, or its unit, without what it is of.
fn is_bare_value(text: &str) -> bool {
    let is_number = text.chars().any(|character| character.is_ascii_digit())
        && text.chars().all(|character| {
            character.is_ascii_digit() || ",.–\u{2066}\u{2069}".contains(character)
        });
    is_number || text == "MB/s"
}

/// What a screen reader would not understand of `nodes`.
fn complaints(nodes: &[Node], summaries: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        let role = node.role.as_str();
        // A row that opens holds the one with its title, and one that lets choose has the choice in it.
        let has_named_row = || {
            nodes.iter().enumerate().any(|(other_index, other)| {
                other.is_focusable
                    && other.role == node.role
                    && !other.name.is_empty()
                    && (is_below(nodes, other, index) || is_below(nodes, node, other_index))
            })
        };
        if node.is_focusable
            && node.name.trim().is_empty()
            && !HOLDERS.contains(&role)
            && !(role == "list item" && has_named_row())
        {
            found.push(format!(
                "a {role} that takes the focus has no name, in {}",
                way(nodes, node)
            ));
        }
        if PICTURES.contains(&role) && node.name.trim().is_empty() {
            found.push(format!(
                "a picture is read without a name, in {}",
                way(nodes, node)
            ));
        }
        // The words on a button are its name.
        let is_of_button = node
            .parent
            .and_then(|parent| nodes.get(parent))
            .is_some_and(|parent| parent.is_focusable && parent.name == node.name);
        if role == "label" && is_bare_value(&node.name) && !is_of_button {
            found.push(format!(
                "“{}” is read without what it is of, in {}",
                node.name,
                way(nodes, node)
            ));
        }
        let is_twin = |other: &Node| {
            other.is_focusable
                && other.parent == node.parent
                && other.role == node.role
                && other.name == node.name
        };
        if node.is_focusable && !node.name.is_empty() && nodes[..index].iter().any(is_twin) {
            found.push(format!("two of role {role} are both “{}”", node.name));
        }
    }
    for summary in summaries {
        let is_read =
            |node: &Node| PICTURES.contains(&node.role.as_str()) && node.name.starts_with(summary);
        if !nodes.iter().any(is_read) {
            let pictures = nodes
                .iter()
                .filter(|node| PICTURES.contains(&node.role.as_str()));
            let said: Vec<&str> = pictures.map(|node| node.name.as_str()).collect();
            found.push(format!("no graph says “{summary}”, but {said:?}"));
        }
    }
    found
}

/// Whether `node` is below the widget `holder`.
fn is_below(nodes: &[Node], node: &Node, holder: usize) -> bool {
    std::iter::successors(node.parent, |index| nodes.get(*index)?.parent)
        .any(|index| index == holder)
}

/// The names of what holds `node`, to find it by.
fn way(nodes: &[Node], node: &Node) -> String {
    let mut names = Vec::new();
    let mut next = node.parent;
    while let Some(holder) = next.and_then(|index| nodes.get(index)) {
        if !holder.name.is_empty() {
            names.push(format!("“{}”", holder.name));
        }
        next = holder.parent;
    }
    names.join(" in ")
}

/// The places of the cells of the row `row`, and of its head.
fn cells(nodes: &[Node], row: usize) -> Vec<usize> {
    let is_cell = |node: &Node| matches!(node.role.as_str(), "row header" | "table cell");
    (0..nodes.len())
        .filter(|index| is_cell(&nodes[*index]) && is_below(nodes, &nodes[*index], row))
        .collect()
}

/// The control of the grid: a tile below `widget` has a text that is read beside its sentence. Gives whether there was one.
fn add_to_a_tile(widget: &gtk::Widget) -> bool {
    if widget.type_().name() == "PodokesGridTile" {
        let tile = widget.downcast_ref::<gtk::Box>().expect("a box");
        tile.append(&gtk::Label::new(Some("3,325")));
        return true;
    }
    let mut children = std::iter::successors(widget.first_child(), WidgetExt::next_sibling);
    children.any(|child| add_to_a_tile(&child))
}

/// The grid is a table, whose cells are the sentences of the table of Details, and nothing in it is read twice.
fn the_grid_is_a_table(demo: &Demo) {
    demo.put_up(State::Finished, Target::place(PlaceId::Home));
    let details = tree();
    assert!(demo.window.press_view(QuickView::Grid), "it has the switch");
    if plants("tile") {
        add_to_a_tile(demo.window.upcast_ref());
    }
    let nodes = tree();
    assert!(demo.window.press_view(QuickView::Details));
    let table = nodes
        .iter()
        .position(|node| node.role == "table" && node.name == "Results in MB/s")
        .expect("the table");
    let rows: Vec<Vec<usize>> = (0..nodes.len())
        .filter(|index| nodes[*index].role == "table row" && nodes[*index].parent == Some(table))
        .map(|row| cells(&nodes, row))
        .collect();
    let told = |row: &[usize]| -> Vec<&str> {
        let cells = row.iter().map(|cell| nodes[*cell].name.as_str());
        cells.collect()
    };
    assert_eq!(rows.len(), 5);
    assert_eq!(
        told(&rows[0]),
        ["Median of 5 repeats", "Reading, MB/s", "Writing, MB/s"]
    );
    assert_eq!(
        told(&rows[1])[0],
        "Large files, many requests at once. SEQ1M Q8T1: sequential, 1 MiB, queue depth 8, 1 thread."
    );
    for row in &rows {
        assert_eq!(row.len(), 3);
        for cell in row {
            let inside = nodes.iter().find(|node| is_below(&nodes, node, *cell));
            assert_eq!(inside, None, "a cell is read once");
        }
    }
    for sentence in rows[1..].iter().flat_map(|row| told(row).split_off(1)) {
        assert!(sentence.contains(" MB/s, median of 5 repeats, from "));
        let is_told = details.iter().any(|node| node.name == sentence);
        assert!(is_told, "Details says it too: {sentence}");
    }
}

#[test]
#[ignore = "needs an X server and the accessibility bus: scripts/demo-check.sh runs it"]
fn a_screen_reader_is_told_what_is_shown() {
    let demo = Demo::start();
    if is_planted() {
        demo.add_to_header(&gtk::Button::from_icon_name("list-add-symbolic"));
    }
    if plants("tile") {
        the_grid_is_a_table(&demo);
    }
    let mut found = Vec::new();
    for state in State::ALL {
        demo.put_up(state, Target::default());
        let nodes = tree();
        assert!(nodes.len() > 10, "{}: {} widgets", state.id(), nodes.len());
        for complaint in complaints(&nodes, summaries(state)) {
            // The rows of the shortcuts are libadwaita's: their words are read one by one.
            if state == State::Shortcuts && complaint.starts_with("a list item") {
                continue;
            }
            let complaint = format!("{}: {complaint}", state.id());
            if !found.contains(&complaint) {
                found.push(complaint);
            }
        }
    }
    the_grid_is_a_table(&demo);
    let announcements = Announcements::new();
    demo.put_up(State::Ready, Target::default());
    demo.put_up(State::Leftover, Target::default());
    until("the words of a toast", || {
        super::check(
            announcements.has("Removed a 1 GiB test file that an interrupted test left on Home"),
            "they are announced",
        )
    });
    until("the end of the tests", || {
        demo.act("state", Some(State::Ready.id()));
        super::check(!demo.app.is_testing(), "no test runs")
    });
    demo.end();
    assert!(
        found.is_empty(),
        "a screen reader is not told enough:\n{}",
        found.join("\n")
    );
}

/// The controls of the rules: each finds what it is for, and nothing else.
#[test]
fn what_a_screen_reader_does_not_understand_is_found() {
    let node = |parent, role: &str, name: &str, is_focusable| Node {
        parent,
        role: role.to_owned(),
        name: name.to_owned(),
        is_focusable,
        is_sensitive: true,
        ..Node::default()
    };
    let good = vec![
        node(None, "frame", "Podokes", false),
        node(Some(0), "list", "", true),
        node(Some(1), "list item", "Home", true),
        node(Some(1), "list item", "Steam", true),
        node(Some(0), "button", "Start Quick Test", true),
        node(Some(0), "image", "Speed over time", false),
        node(Some(0), "label", "17 results", false),
    ];
    assert_eq!(complaints(&good, &["Speed over"]), Vec::<String>::new());
    let with = |bad: Node| {
        let mut nodes = good.clone();
        nodes.push(bad);
        complaints(&nodes, &[])
    };
    for (bad, complaint) in [
        (
            node(Some(0), "button", "", true),
            "a button that takes the focus has no name, in “Podokes”",
        ),
        (
            node(Some(1), "list item", "Home", true),
            "two of role list item are both “Home”",
        ),
        (
            node(Some(0), "image", "", false),
            "a picture is read without a name, in “Podokes”",
        ),
        (
            node(Some(0), "label", "3,325", false),
            "“3,325” is read without what it is of, in “Podokes”",
        ),
        (
            node(Some(0), "label", "MB/s", false),
            "“MB/s” is read without what it is of, in “Podokes”",
        ),
    ] {
        assert_eq!(with(bad), [complaint]);
    }
    assert_eq!(
        complaints(&good, &["Block-size curves"]),
        ["no graph says “Block-size curves”, but [\"Speed over time\"]"]
    );
}
