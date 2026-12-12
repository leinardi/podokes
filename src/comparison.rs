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

//! What the dialog that compares results shows (ui.md, "Comparison dialog"), made without GTK. Whether one is faster is
//! said by `bench::analysis::Comparable` alone.

use std::collections::HashSet;

use bench::{
    analysis::{ComparedValue, Comparison, RunReason, Tally, ValueReason, Verdict},
    file::RunId,
    record::Loaded,
    schedule::Folder,
    state::{Direction, ValueId, ValueResult},
    test::{Kind, Workload},
    verify::Trust,
};

pub(crate) mod curves;

pub(crate) use curves::Curves;

use crate::{
    graph::{
        Look,
        over_time::{Stretch, stretches},
    },
    history::PastRun,
    note::{Glyph, Note, Tint},
    results_table::{Mark, rounds},
    subject::model_of,
    words::{
        comparison as words,
        format::speed,
        place::{day, is_same_day, when},
        result,
    },
};

/// A result that is compared.
#[derive(Clone, Debug)]
pub(crate) struct Compared {
    pub(crate) run: PastRun,
    pub(crate) note: Option<String>,
    pub(crate) is_baseline: bool,
    /// What the drive counted in a sustained write until it was asked to end, with the gaps; nothing in other tests.
    pub(crate) stretches: Vec<Stretch>,
}

impl Compared {
    /// The run of a record, without what the history says of it; None while it goes on.
    pub(crate) fn of(loaded: Loaded) -> Option<Self> {
        // What came after the request to stop is no part of the curve.
        let state = &loaded.state;
        let stretches = stretches(state.course_seconds(), &state.course_gaps());
        Some(Self {
            run: PastRun::of(loaded)?,
            note: None,
            is_baseline: false,
            stretches,
        })
    }
}

/// What the user has chosen in the dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    /// The result that the others are compared with.
    pub(crate) reference: Option<RunId>,
    pub(crate) direction: Direction,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            reference: None,
            direction: Direction::Reading,
        }
    }
}

/// The dialog.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ComparisonView {
    pub(crate) title: String,
    /// The values of quick tests. Neither this nor the curves are there when there are fewer than two results.
    pub(crate) table: Option<ComparisonTable>,
    /// The curves of block sizes and of sustained writes.
    pub(crate) curves: Option<Curves>,
}

/// The values of quick tests beside each other.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ComparisonTable {
    /// The results that can be the reference, and which one is.
    pub(crate) references: Vec<String>,
    pub(crate) reference: usize,
    pub(crate) direction: Direction,
    /// What comes of each of the others.
    pub(crate) notes: Vec<Note>,
    pub(crate) columns: Vec<Column>,
    pub(crate) rows: Vec<Row>,
    pub(crate) caption: String,
}

/// The head of a result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Column {
    pub(crate) day: String,
    pub(crate) line: String,
    pub(crate) is_reference: bool,
}

/// A way of working with the value of each result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) name: String,
    pub(crate) technical: String,
    pub(crate) cells: Vec<Cell>,
}

/// A value and what it is against the reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Cell {
    /// The speed, without its unit.
    pub(crate) speed: Option<String>,
    pub(crate) is_struck: bool,
    pub(crate) is_reference: bool,
    /// None for the reference, and where neither was measured.
    pub(crate) said: Option<Said>,
    /// What there is to know of the value besides.
    pub(crate) lines: Vec<String>,
    /// All of it, for who does not see it.
    pub(crate) sentence: String,
}

/// A verdict in its words: a shape and a word, never a colour alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub(crate) glyph: Glyph,
    pub(crate) text: String,
    pub(crate) class: &'static str,
    /// Why, where the words do not say it.
    pub(crate) tooltip: Option<String>,
}

/// What comes of one value.
type Outcome = Result<Comparison, Unlike>;

/// Why a value has no verdict.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unlike {
    Run(RunReason),
    Value(ValueReason),
}

impl Unlike {
    fn why(self) -> String {
        match self {
            Self::Run(reason) => words::run_reason(reason),
            Self::Value(reason) => words::value_reason(reason),
        }
    }
}

/// How far two values are apart, in whole percent.
fn percent(comparison: Comparison) -> String {
    format!("{:.0}", comparison.change.abs())
}

impl Said {
    fn of(outcome: Outcome) -> Self {
        match outcome {
            Err(reason) => Self {
                glyph: Glyph::Cross,
                text: words::unlike(),
                class: "unlike",
                tooltip: Some(reason.why()),
            },
            Ok(comparison) => {
                let percent = percent(comparison);
                match comparison.verdict {
                    Verdict::Faster => Self {
                        glyph: Glyph::Up,
                        text: words::faster(&percent),
                        class: "accent",
                        tooltip: None,
                    },
                    Verdict::Slower => Self {
                        glyph: Glyph::Down,
                        text: words::slower(&percent),
                        class: "warning",
                        tooltip: None,
                    },
                    Verdict::NoMeaningfulDifference => Self {
                        glyph: Glyph::Equal,
                        text: words::same(),
                        class: "dimmed",
                        tooltip: Some(words::within_variation(&percent)),
                    },
                }
            }
        }
    }
}

/// The verdict as a sentence.
fn verdict_sentence(outcome: Outcome) -> String {
    match outcome {
        Err(reason) => words::unlike_because(&reason.why()),
        Ok(comparison) => match comparison.verdict {
            Verdict::Faster => words::faster_in_sentence(&percent(comparison)),
            Verdict::Slower => words::slower_in_sentence(&percent(comparison)),
            Verdict::NoMeaningfulDifference => words::same_in_sentence(),
        },
    }
}

/// How the results are called.
struct Names {
    /// The day, with the time where another one was on the same day.
    day: String,
    /// The model of the drive, where the results are of several.
    model: Option<String>,
    /// The place, where the rest would be the same as that of another one.
    place: Option<String>,
    /// All of it in one line, with the note.
    label: String,
}

impl Names {
    /// What stands below the day in the head of a column.
    fn below_day(&self, compared: &Compared) -> Vec<String> {
        let note = compared.note.clone();
        // Without a note the place stands there anyway.
        let place = self.place.clone().filter(|_| note.is_some());
        let first = note.unwrap_or_else(|| compared.run.place_name());
        [Some(first), self.model.clone(), place]
            .into_iter()
            .flatten()
            .collect()
    }
}

fn names(runs: &[Compared], now_ms: u64) -> Vec<Names> {
    let first = runs.first().map(|compared| compared.run.of_what());
    let is_of_several = runs
        .iter()
        .any(|compared| Some(compared.run.of_what()) != first);
    let mut names: Vec<Names> = runs
        .iter()
        .enumerate()
        .map(|(index, Compared { run, note, .. })| {
            let has_other = runs.iter().enumerate().any(|(other, compared)| {
                other != index && is_same_day(compared.run.started_ms, run.started_ms)
            });
            let day = if has_other {
                when(run.started_ms, now_ms)
            } else {
                day(run.started_ms)
            };
            let model = is_of_several.then(|| model_of(&run.place, run.drive.as_ref()));
            let parts: Vec<String> = [Some(day.clone()), note.clone(), model.clone()]
                .into_iter()
                .flatten()
                .collect();
            Names {
                day,
                model,
                place: None,
                label: words::label(&parts),
            }
        })
        .collect();
    // Two drives of one model at the same minute: their places tell them apart.
    let labels: Vec<String> = names.iter().map(|names| names.label.clone()).collect();
    let mut seen = HashSet::new();
    let twice: HashSet<&String> = labels.iter().filter(|label| !seen.insert(*label)).collect();
    for (names, compared) in names.iter_mut().zip(runs) {
        if twice.contains(&names.label) {
            let place = compared.run.place_name();
            names.label = words::label(&[names.label.clone(), place.clone()]);
            names.place = Some(place);
        }
    }
    names
}

/// The result that the others are compared with: the one that was chosen, else a baseline, else the oldest.
fn reference(runs: &[Compared], chosen: Option<&RunId>) -> usize {
    runs.iter()
        .position(|compared| Some(&compared.run.id) == chosen)
        .or_else(|| runs.iter().position(|compared| compared.is_baseline))
        .unwrap_or(0)
}

impl ComparisonView {
    /// The comparison of `runs`, which are of one kind and in the order of their time.
    pub(crate) fn of(runs: &[Compared], choice: &Choice, now_ms: u64) -> Self {
        let has_some = runs.len() > 1;
        let kind = runs.first().map(|compared| compared.run.test.kind);
        let is_quick = matches!(kind, Some(Kind::Quick(_)));
        Self {
            title: words::title(kind.filter(|_| has_some)),
            table: (has_some && is_quick).then(|| ComparisonTable::of(runs, choice, now_ms)),
            curves: (has_some && !is_quick).then(|| Curves::of(runs, choice.direction, now_ms)),
        }
    }
}

/// The results beside each other, before a direction is chosen.
struct Sides<'runs> {
    runs: &'runs [Compared],
    names: Vec<Names>,
    reference: usize,
    /// What comes of each against the reference.
    outcomes: Vec<Result<Vec<ComparedValue>, RunReason>>,
}

impl<'runs> Sides<'runs> {
    fn of(runs: &'runs [Compared], chosen: Option<&RunId>, now_ms: u64) -> Self {
        let reference = reference(runs, chosen);
        let comparable = &runs[reference].run.comparable;
        Self {
            runs,
            names: names(runs, now_ms),
            reference,
            outcomes: runs
                .iter()
                .map(|compared| comparable.compare(&compared.run.comparable))
                .collect(),
        }
    }

    fn references(&self) -> Vec<String> {
        let runs = self.runs.iter().zip(&self.names);
        runs.map(|(compared, names)| {
            if compared.is_baseline {
                words::with_baseline(&names.label)
            } else {
                names.label.clone()
            }
        })
        .collect()
    }

    fn notes(&self) -> Vec<Note> {
        let sides = self.names.iter().zip(&self.outcomes).enumerate();
        sides
            .filter(|(index, _)| *index != self.reference)
            .map(|(_, (names, outcome))| {
                let (glyph, text) = match outcome {
                    Err(reason) => (Glyph::Cross, words::not_comparable(*reason)),
                    Ok(values) => {
                        let tally = Tally::of(values);
                        let differs = tally.faster + tally.slower > 0;
                        let glyph = if differs { Glyph::Bars } else { Glyph::Equal };
                        (glyph, words::summary(tally))
                    }
                };
                Note::led(glyph, Tint::Neutral, words::lead(&names.label), text)
            })
            .collect()
    }

    fn columns(&self) -> Vec<Column> {
        let sides = self.runs.iter().zip(&self.names).zip(&self.outcomes);
        sides
            .enumerate()
            .map(|(index, ((compared, names), outcome))| {
                let is_reference = index == self.reference;
                let reason = outcome.as_ref().err().filter(|_| !is_reference);
                let mut parts = names.below_day(compared);
                parts.extend(
                    reason.map(|reason| words::unlike_because(&words::run_reason(*reason))),
                );
                Column {
                    day: names.day.clone(),
                    line: words::label(&parts),
                    is_reference,
                }
            })
            .collect()
    }

    fn row(&self, workload: Workload, direction: Direction) -> Row {
        let id = ValueId {
            folder: Folder::Drive,
            shape: workload.shape(),
            direction,
        };
        let sides = self.runs.iter().zip(&self.names).zip(&self.outcomes);
        let cells = sides
            .enumerate()
            .map(|(index, ((compared, names), outcome))| {
                let is_reference = index == self.reference;
                let outcome = match outcome {
                    _ if is_reference => None,
                    Err(reason) => Some(Err(Unlike::Run(*reason))),
                    Ok(values) => values
                        .iter()
                        .find(|value| value.id == id)
                        .map(|value| value.outcome.map_err(Unlike::Value)),
                };
                cell(
                    &compared.run,
                    &names.label,
                    (workload, id),
                    is_reference,
                    outcome,
                )
            });
        Row {
            name: result::workload(workload),
            technical: result::technical(workload.shape()),
            cells: cells.collect(),
        }
    }
}

impl ComparisonTable {
    fn of(runs: &[Compared], choice: &Choice, now_ms: u64) -> Self {
        let sides = Sides::of(runs, choice.reference.as_ref(), now_ms);
        let has_normal_files = runs.iter().any(|compared| {
            let mut values = compared.run.results.values.iter();
            values.any(|value| value.id.folder == Folder::NormalFiles)
        });
        Self {
            references: sides.references(),
            reference: sides.reference,
            direction: choice.direction,
            notes: sides.notes(),
            columns: sides.columns(),
            rows: Workload::ALL
                .into_iter()
                .map(|workload| sides.row(workload, choice.direction))
                .collect(),
            caption: words::caption(has_normal_files),
        }
    }
}

/// The value `id` of a result, and what comes of it.
fn cell(
    run: &PastRun,
    label: &str,
    (workload, id): (Workload, ValueId),
    is_reference: bool,
    outcome: Option<Outcome>,
) -> Cell {
    let value = run.results.values.iter().find(|value| value.id == id);
    let speed = value.map(|value| speed(value.summary.median));
    let is_struck = value.is_some_and(|value| value.trust == Trust::NotFromDrive);
    let mut lines = value.map_or_else(Vec::new, |value| about(value, run));
    if let Some(Err(Unlike::Value(reason))) = outcome
        && !explains(value, run, reason)
    {
        lines.push(words::value_reason(reason));
    }
    let mut parts = vec![
        speed
            .as_deref()
            .map_or_else(words::not_measured_in_sentence, words::speed_in_sentence),
    ];
    // That it is not compared is what the sentence ends with.
    parts.extend(value.and_then(|value| match value.trust {
        Trust::Verified => None,
        Trust::NotFromDrive => Some(words::not_from_drive_in_sentence()),
        Trust::NotVerified(_) => Some(result::mark_in_sentence(Mark::NotVerified)),
    }));
    let label = if is_reference {
        words::reference_named(label)
    } else {
        label.to_owned()
    };
    let mut sentence = words::sentence(&label, workload, id.direction, &parts.join(", "));
    if let Some(outcome) = outcome {
        sentence = format!("{sentence} {}", verdict_sentence(outcome));
    }
    Cell {
        speed,
        is_struck,
        is_reference,
        said: outcome.map(Said::of),
        lines,
        sentence,
    }
}

const fn trust(trust: Trust) -> Option<Mark> {
    match trust {
        Trust::Verified => None,
        Trust::NotFromDrive => Some(Mark::NotFromDrive),
        Trust::NotVerified(_) => Some(Mark::NotVerified),
    }
}

/// What is said of `value` itself, below its verdict.
fn about(value: &ValueResult, run: &PastRun) -> Vec<String> {
    let count = usize::from(rounds(run.test));
    let repeats = value.summary.repeats;
    trust(value.trust)
        .map(result::mark)
        .into_iter()
        .chain((repeats < count).then(|| result::fewer(repeats, count)))
        .collect()
}

/// Whether what is said of `value` itself is the `reason` already: it is this one and not the reference that lacks
/// something.
fn explains(value: Option<&ValueResult>, run: &PastRun, reason: ValueReason) -> bool {
    match reason {
        // The dash says it.
        ValueReason::NotMeasured => value.is_none(),
        ValueReason::NotFromDrive => value.is_some_and(|value| value.trust == Trust::NotFromDrive),
        ValueReason::FewerRepeats(_) => {
            value.is_some_and(|value| value.summary.repeats < usize::from(rounds(run.test)))
        }
        ValueReason::OtherWay => false,
    }
}

/// Whether results of `kind` can be compared in the dialog, `count` of them.
pub(crate) const fn can_compare(kind: Kind, count: usize) -> bool {
    count > 1 && count <= most_compared(kind)
}

/// How many results of `kind` can be compared: the curves have so many looks.
pub(crate) const fn most_compared(kind: Kind) -> usize {
    match kind {
        Kind::Quick(_) => usize::MAX,
        Kind::BlockSizes | Kind::SustainedWrite(_) => Look::OF_RUNS.len(),
    }
}

#[cfg(test)]
mod tests;
