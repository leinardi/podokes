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

//! What stands on the card of a result (ui.md, "Result card"), without GTK. The window draws it on the screen and into
//! the picture.

use bench::{
    analysis::Course,
    schedule::{Folder, block_sizes},
    state::{Direction, ValueId, ValueResult},
    test::{Kind, Shape, Workload},
    verify::Trust,
};

use super::{Evidence, Shared, SharedWrite, model::Model};
use crate::{
    graph::{over_time::stretches, small::Small},
    results_table::rounds,
    words::{
        format::{NOTHING, speed},
        place, result, run, share as words, sustained,
    },
};

/// A value of the table.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cell {
    /// The speed, or a dash.
    pub(crate) speed: String,
    /// Whether it did not come from the drive.
    pub(crate) is_struck: bool,
    /// What is small below it.
    pub(crate) below: String,
}

/// A workload of the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) name: String,
    pub(crate) code: String,
    pub(crate) reading: Cell,
    pub(crate) writing: Cell,
}

/// What a test of a kind has shown.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Body {
    /// The heads of the columns, and the four workloads of a quick test.
    Table { head: [String; 3], rows: Vec<Row> },
    /// Block sizes and a sustained write.
    Curve {
        sentence: String,
        /// None without anything to draw.
        graph: Option<Small>,
        /// What stands in the graph.
        lines: Option<String>,
        caption: String,
    },
}

/// The card.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Card {
    pub(crate) measured_with: String,
    /// The kind of the test, and how it ended if it did not finish.
    pub(crate) kind: String,
    /// The day, after what made the test fail and before the note.
    pub(crate) day: String,
    pub(crate) drive: String,
    pub(crate) place: String,
    pub(crate) body: Body,
    pub(crate) trust: Evidence,
    pub(crate) evidence: String,
    pub(crate) version: String,
}

impl Card {
    /// The card of `shared`, with the `note` if it is to be on it.
    pub(crate) fn of(shared: &Shared, note: Option<&str>) -> Self {
        let mut day: Vec<String> = words::failure(shared).into_iter().collect();
        day.push(place::day(shared.started_ms));
        day.extend(note.map(place::quoted));
        Self {
            measured_with: words::measured_with(shared.fio),
            kind: words::kind_on_card(shared),
            day: place::line(&day),
            drive: words::model(&shared.model),
            place: words::place(shared),
            body: Body::of(shared),
            trust: shared.evidence,
            evidence: words::evidence(shared.evidence, shared.test.kind),
            version: words::podokes(shared.podokes.as_deref()),
        }
    }

    /// Everything that is written on it, for who does not see it.
    pub(crate) fn texts(&self) -> Vec<String> {
        let mut texts = vec![
            self.kind.clone(),
            self.day.clone(),
            self.drive.clone(),
            self.place.clone(),
        ];
        match &self.body {
            Body::Table { head, rows } => {
                texts.push(head[0].clone());
                for row in rows {
                    let cell = |head: &str, cell: &Cell| {
                        let parts = [head, &cell.speed, &cell.below];
                        let said = parts.into_iter().filter(|part| !part.is_empty());
                        said.collect::<Vec<_>>().join(" ")
                    };
                    texts.extend([
                        format!("{} ({})", row.name, row.code),
                        cell(&head[1], &row.reading),
                        cell(&head[2], &row.writing),
                    ]);
                }
            }
            Body::Curve {
                sentence,
                lines,
                caption,
                graph,
            } => {
                texts.push(sentence.clone());
                texts.extend(lines.clone());
                texts.push(caption.clone());
                let ticks = graph
                    .iter()
                    .flat_map(|graph| graph.scale.iter().chain(&graph.ticks));
                texts.extend(ticks.map(|tick| tick.label.clone()));
            }
        }
        texts.extend([
            self.evidence.clone(),
            self.version.clone(),
            self.measured_with.clone(),
        ]);
        texts
    }
}

/// The `model` in the files, which are in English.
pub(crate) fn shown_model(model: &Model) -> &str {
    match model {
        Model::Known(name) => name,
        Model::Nameless | Model::LeftOut(_) => "Drive",
        Model::None(_) => "",
    }
}

impl Body {
    fn of(shared: &Shared) -> Self {
        match (&shared.write, shared.test.kind) {
            (Some(write), _) => Self::of_write(shared, write),
            (None, Kind::Quick(_)) => Self::Table {
                head: [
                    words::median(usize::from(rounds(shared.test))),
                    result::direction(Direction::Reading),
                    result::direction(Direction::Writing),
                ],
                rows: Workload::ALL
                    .into_iter()
                    .map(|workload| Row {
                        name: run::workload(workload),
                        code: words::code(workload.shape()),
                        reading: cell(shared, workload.shape(), Direction::Reading),
                        writing: cell(shared, workload.shape(), Direction::Writing),
                    })
                    .collect(),
            },
            (None, Kind::BlockSizes | Kind::SustainedWrite(_)) => Self::of_blocks(shared),
        }
    }

    fn of_blocks(shared: &Shared) -> Self {
        let values = shared.results();
        let from_drive = || {
            values
                .iter()
                .filter(|value| value.trust != Trust::NotFromDrive)
        };
        let highest = |direction| {
            from_drive()
                .filter(|value| value.id.direction == direction)
                .map(|value| value.summary.median)
                .max()
        };
        let measured: Vec<u64> = block_sizes()
            .into_iter()
            .filter(|size| from_drive().any(|value| value.id.shape.block_size == *size))
            .collect();
        let repeats = || from_drive().map(|value| value.summary.repeats);
        let graph = Small::block_sizes(&values);
        let has_lines = !graph.lines.is_empty();
        Self::Curve {
            sentence: shared
                .full_speeds
                .map_or_else(words::by_block_size, place::full_speed_from),
            graph: has_lines.then_some(graph),
            lines: has_lines.then(words::lines),
            caption: words::about_blocks(
                repeats().min().zip(repeats().max()),
                &measured,
                highest(Direction::Reading),
                highest(Direction::Writing),
            ),
        }
    }

    fn of_write(shared: &Shared, write: &SharedWrite) -> Self {
        let drop = write.finding.and_then(|finding| match finding.course {
            Course::Dropped(drop) => Some(drop),
            Course::TooShort | Course::NoDrop | Course::TooLate => None,
        });
        let has_seconds = !write.seconds.is_empty();
        Self::Curve {
            sentence: write_sentence(write),
            graph: has_seconds.then(|| {
                let stretches = stretches(&write.seconds, &write.gaps);
                Small::over_time(&stretches, drop.as_ref())
            }),
            lines: None,
            caption: words::about_write(shared, write),
        }
    }
}

/// What a sustained write has found, or that it is not known.
pub(super) fn write_sentence(write: &SharedWrite) -> String {
    write.finding.map_or_else(
        || words::sentence(&sustained::not_known_in_history()),
        |finding| sustained::sentence(finding, &write.facts),
    )
}

/// What ordinary files get on Btrfs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum NormalFiles {
    Speed(String),
    /// The speed, and how many of the repeats it has.
    Fewer(String, String),
    /// It did not come from the drive.
    FromMemory,
}

/// The value of ordinary files on Btrfs beside that of `shape`, if there is one.
pub(super) fn normal_files(shared: &Shared, shape: Shape) -> Option<NormalFiles> {
    let normal = shared.value(ValueId {
        folder: Folder::NormalFiles,
        shape,
        direction: Direction::Writing,
    })?;
    let rounds = usize::from(rounds(shared.test));
    let speed = speed(normal.summary.median);
    Some(if normal.trust == Trust::NotFromDrive {
        NormalFiles::FromMemory
    } else if normal.summary.repeats < rounds {
        NormalFiles::Fewer(speed, result::fewer_short(normal.summary.repeats, rounds))
    } else {
        NormalFiles::Speed(speed)
    })
}

/// The value of the drive for `shape` in one `direction`.
pub(super) fn of_drive(
    shared: &Shared,
    shape: Shape,
    direction: Direction,
) -> Option<&ValueResult> {
    shared.value(ValueId {
        folder: Folder::Drive,
        shape,
        direction,
    })
}

fn cell(shared: &Shared, shape: Shape, direction: Direction) -> Cell {
    let Some(value) = of_drive(shared, shape, direction) else {
        return Cell {
            speed: NOTHING.to_owned(),
            ..Cell::default()
        };
    };
    let rounds = usize::from(rounds(shared.test));
    let is_struck = value.trust == Trust::NotFromDrive;
    let mut below = Vec::new();
    if is_struck {
        below.push(result::mark(crate::results_table::Mark::NotFromDrive));
    } else if value.summary.repeats < rounds {
        below.push(result::fewer(value.summary.repeats, rounds));
    }
    if direction == Direction::Writing
        && let Some(normal) = normal_files(shared, shape)
    {
        below.push(words::normal_files(&normal));
    }
    Cell {
        speed: speed(value.summary.median),
        is_struck,
        below: place::line(&below),
    }
}
