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

use std::time::Duration;

use bench::{
    event::{Failure, How},
    record::{Loaded, PORTAL},
    state::Coverage,
};

use super::{
    super::{
        Choice, ComparisonView,
        tests::{NOW_MS, compared_of, records},
    },
    *,
};
use crate::graph::over_time::Stretch;

const MB: u64 = 1_000_000;

fn view(runs: &[Compared], direction: Direction) -> Curves {
    let choice = Choice {
        reference: None,
        direction,
    };
    let view = ComparisonView::of(runs, &choice, NOW_MS);
    assert!(view.table.is_none());
    view.curves.expect("curves")
}

/// The runs of the seeded history that `is_it` by their kind and place.
fn runs(is_it: impl Fn(Kind, &str) -> bool) -> Vec<Compared> {
    let records = records().into_iter();
    records
        .filter(|(_, past)| is_it(past.run.test.kind, &past.place))
        .map(compared_of)
        .collect()
}

const fn is_write(kind: Kind) -> bool {
    matches!(kind, Kind::SustainedWrite(_))
}

/// Everything the dialog says but the line above, which says that nothing is called faster.
fn texts(curves: &Curves) -> Vec<String> {
    let mut texts = vec![
        curves.caption.clone(),
        curves.graph.summary.clone(),
        curves.graph.axis.clone(),
    ];
    texts.extend(curves.graph.legend.iter().map(|(_, text)| text.clone()));
    for line in &curves.lines {
        texts.extend([line.lead.clone(), line.text.clone()]);
    }
    for note in &curves.notes {
        texts.extend(note.lead.clone());
        texts.push(note.text.clone());
    }
    texts.push(curves.list.first.clone());
    for column in &curves.list.columns {
        texts.extend([column.day.clone(), column.line.clone()]);
    }
    for row in &curves.list.rows {
        texts.push(row.name.clone());
        for cell in &row.cells {
            texts.extend([cell.value.clone(), cell.sentence.clone()]);
            texts.extend(cell.lines.clone());
        }
    }
    texts
}

fn column(curves: &Curves, index: usize) -> Vec<&str> {
    curves
        .list
        .rows
        .iter()
        .map(|row| &*row.cells[index].value)
        .collect()
}

#[test]
fn block_sizes_are_overlaid_with_their_values() {
    let runs = runs(|kind, _| kind == Kind::BlockSizes);
    assert_eq!(runs.len(), 2);
    let curves = view(&runs, Direction::Reading);
    assert_eq!(
        curves.text,
        "2 runs, overlaid. Curves are compared by eye: Podokes doesn’t call one faster."
    );
    assert_eq!(curves.direction, Some(Direction::Reading));
    let leads: Vec<&str> = curves.lines.iter().map(|line| &*line.lead).collect();
    assert_eq!(
        leads,
        [
            "2 Nov 2025 · New drive:",
            "14 Mar 2026 · After the firmware update:"
        ]
    );
    assert!(curves.lines.iter().all(|line| {
        line.text.starts_with("Full speed from ") && line.text.ends_with(" writing.")
    }));
    assert_eq!(curves.notes, []);
    assert_eq!(
        (&*curves.list.first, curves.list.rows.len()),
        ("Block size", 13)
    );
    assert_eq!(curves.list.rows[0].name, "4 KiB");
    assert_eq!(curves.list.rows[12].name, "16 MiB");
    for (run, index) in runs.iter().zip(0..) {
        let medians: Vec<String> = block_sizes()
            .iter()
            .map(|size| {
                let mut values = run.run.results.values.iter();
                let value = values.find(|value| {
                    value.id.direction == Direction::Reading && value.id.shape.block_size == *size
                });
                with_unit(value.expect("a value").summary.median)
            })
            .collect();
        assert_eq!(column(&curves, index), medians);
    }
    assert_eq!(
        curves.caption,
        "Each line is the median of 3 repeats at each block size, reading. The table has the exact values."
    );
    let writing = view(&runs, Direction::Writing);
    assert_ne!(column(&writing, 0), column(&curves, 0));
    // The lines name both directions whatever is shown.
    assert_eq!(writing.lines, curves.lines);
}

#[test]
fn a_value_that_is_missing_or_incomplete_says_so() {
    let mut runs = runs(|kind, _| kind == Kind::BlockSizes);
    let values = &mut runs[1].run.results.values;
    let of = |size: u64| {
        move |value: &ValueResult| {
            value.id.direction == Direction::Reading && value.id.shape.block_size == size
        }
    };
    let from_memory = values.iter().position(of(4 << 10)).expect("a value");
    values[from_memory].trust = Trust::NotFromDrive;
    let short = values.iter().position(of(8 << 10)).expect("a value");
    values[short].summary.repeats = 1;
    let gone = values.iter().position(of(16 << 10)).expect("a value");
    values.remove(gone);
    let curves = view(&runs, Direction::Reading);
    let cell = |row: usize| &curves.list.rows[row].cells[1];
    assert_eq!(
        (&*cell(0).value, &cell(0).lines),
        ("—", &vec!["Not from the drive".to_owned()])
    );
    assert_eq!(cell(1).lines, ["1 of 3 repeats"]);
    assert_eq!((&*cell(2).value, cell(2).lines.len()), ("—", 0));
    assert!(
        cell(2).sentence.ends_with(", 16 KiB: not measured."),
        "{}",
        cell(2).sentence
    );
    assert!(curves.caption.ends_with(
        "A dash means that the size was not measured, or that its value is not from the drive."
    ));
    // The other run is as it was.
    assert!(curves.list.rows.iter().all(|row| row.cells[0].value != "—"));
}

#[test]
fn writes_are_overlaid_against_what_the_drive_wrote() {
    let runs = runs(|kind, place| is_write(kind) && place != "Steam");
    assert_eq!(runs.len(), 2);
    let curves = view(&runs, Direction::Reading);
    assert_eq!(curves.direction, None);
    assert!(
        curves.lines[0].text.ends_with(" MB/s."),
        "{}",
        curves.lines[0].text
    );
    assert!(curves.lines[0].text.contains(". Average "));
    // B wrote 55 GB and the stick less than 2.
    assert_eq!(
        (&*curves.list.first, curves.list.rows.len()),
        ("The drive wrote", 23)
    );
    assert_eq!(curves.list.rows[0].name, "2.5 GB");
    assert_eq!(curves.list.rows[1].name, "5 GB");
    let short = (0..2)
        .find(|index| column(&curves, *index)[1] == "—")
        .expect("the stick");
    let shown = |index| {
        column(&curves, index)
            .iter()
            .filter(|value| **value != "—")
            .count()
    };
    assert_eq!((shown(short), shown(1 - short)), (1, 23));
    assert_eq!(
        curves.caption,
        "Drawn and listed against what the drive wrote, so that a cache that fills up shows at the same place for every run. Each value is the median speed over the last 2.5 GB; a dash means that run had already ended, or that its course is not known there."
    );
}

#[test]
fn a_curve_that_is_lost_ends_and_says_why() {
    let mut runs = runs(|kind, place| is_write(kind) && place == "Dati_ext4");
    runs.push(runs[0].clone());
    let whole = view(&runs, Direction::Reading);
    assert_eq!(whole.notes, []);
    let gap = |bytes| Stretch::Gap {
        time: Duration::from_secs(5),
        bytes,
    };
    runs[1].stretches[10] = gap(None);
    let curves = view(&runs, Direction::Reading);
    assert_eq!(curves.notes.len(), 1);
    assert_eq!(
        curves.notes[0].text,
        "the counters could not be read for a while, so where its curve goes on is not known."
    );
    assert_eq!(curves.graph.overlays[0], whole.graph.overlays[0]);
    assert_eq!(column(&curves, 0), column(&whole, 0));
    // Ten seconds of 465 MB/s are 4.65 GB.
    let known: Vec<bool> = column(&curves, 1)
        .iter()
        .map(|value| *value != "—")
        .collect();
    assert_eq!(known.iter().filter(|is_known| **is_known).count(), 2);
    assert_eq!(known[..2], [true, true]);

    // One whose bytes are known is open there, and goes on.
    runs[1].stretches[10] = gap(Some(5 * 465 * MB));
    let curves = view(&runs, Direction::Reading);
    assert_eq!(curves.notes, []);
    let missing = column(&curves, 1)
        .iter()
        .filter(|value| **value == "—")
        .count();
    assert_eq!(missing, 2);
}

#[test]
fn a_run_through_another_folder_is_not_drawn_over_the_others() {
    let mut records = records();
    records.retain(|(_, past)| past.run.test.kind == Kind::BlockSizes);
    // That it was stopped does not hide why it is not drawn.
    records[1].0.info.place.file_system = PORTAL.to_owned();
    records[1].0.state.end.as_mut().expect("its end").how = How::Stopped;
    let runs: Vec<Compared> = records.into_iter().map(compared_of).collect();
    let curves = view(&runs, Direction::Reading);
    assert_eq!((curves.lines.len(), curves.graph.overlays.len()), (1, 1));
    assert_eq!(curves.list.columns.len(), 1);
    assert_eq!(
        curves.notes[0].text,
        "not drawn. One run went through a folder reached indirectly."
    );
}

fn end(how: How) -> impl Fn(&mut Loaded) {
    move |loaded| loaded.state.end.as_mut().expect("its end").how = how.clone()
}

#[test]
fn the_line_on_a_run_says_how_it_ended() {
    let line = |place: &str, change: &dyn Fn(&mut Loaded)| {
        let mut records = records();
        records.retain(|(_, past)| is_write(past.run.test.kind) && past.place == place);
        let (mut loaded, past) = records.remove(0);
        change(&mut loaded);
        // What the run wrote at its end says the same as its journal.
        loaded.results = loaded.state.results();
        shown_by(&compared_of((loaded, past)).run)
    };
    let with_gap = |how: How| {
        move |loaded: &mut Loaded| {
            end(how.clone())(loaded);
            loaded.state.coverage = Coverage::WithGap;
        }
    };
    let dropped = "After about ";
    let usual = line("Steam", &|_| {});
    assert!(
        usual.starts_with(dropped) && usual.contains(" MB/s. Average "),
        "{usual}"
    );
    for (change, beginning) in [
        (
            &end(How::Failed(Failure::Unplugged)) as &dyn Fn(&mut Loaded),
            "Drive Was Unplugged. After about ",
        ),
        (
            &end(How::LimitReached),
            "The run ended at its limit. After about ",
        ),
        (&end(How::Stopped), "Stopped after "),
        (
            &with_gap(How::Failed(Failure::Closed)),
            "Podokes Was Closed. Average ",
        ),
        (
            &with_gap(How::LimitReached),
            "The run ended at its limit. Slowdown not known. ",
        ),
        (
            &with_gap(How::Stopped),
            "The run was stopped. Slowdown not known. ",
        ),
        (&with_gap(How::Finished), "Slowdown not known. Average "),
    ] {
        let said = line("Steam", change);
        assert!(said.starts_with(beginning), "{said}");
    }
}

#[test]
fn nothing_is_called_faster_or_slower() {
    let all = runs(|kind, _| !matches!(kind, Kind::Quick(_)));
    for is_of_writes in [false, true] {
        let its = all
            .iter()
            .filter(|run| is_write(run.run.test.kind) == is_of_writes);
        let its: Vec<Compared> = its.cloned().collect();
        for direction in [Direction::Reading, Direction::Writing] {
            for text in texts(&view(&its, direction)) {
                let text = text.to_lowercase();
                assert!(
                    !text.contains("faster") && !text.contains("slower"),
                    "{text}"
                );
            }
        }
    }
}

#[test]
fn the_step_gives_at_most_thirty_rows() {
    for (most, expected) in [
        (0, 10),
        (300, 10),
        (301, 25),
        (1_600, 100),
        (51_000, 2_500),
        (400_000, 25_000),
        (1_500_000, 50_000),
        (1_500_001, 100_000),
    ] {
        assert_eq!(step(most * MB), expected * MB, "{most} MB");
    }
}
