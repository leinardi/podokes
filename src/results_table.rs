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

//! The table of results (ui.md, "The results table"), made from the state of a test without GTK: the same for a
//! test that runs, one that has ended and one of the past.

use std::path::Path;

use bench::{
    fio::{TestFiles, snippet},
    schedule::{Action, BLOCK_SIZE_ROUNDS, Folder, Job},
    state::{Direction, Finding, FullSpeeds, Phase, RunState, Value, ValueId, ValueResult},
    test::{Directions, FileSize, FileSizeSetting, Kind, Shape, Test, Workload, Workloads},
    verify::Trust,
};

use crate::{
    note::{Glyph, Note, Tint},
    subject::Subject,
    words::{
        format::{self, printable},
        result as words, run,
    },
};

/// The name of a test file in the commands: the one of the test is gone.
const TEST_FILE: &str = "podokes-test.tmp";
const NORMAL_TEST_FILE: &str = "podokes-test-normal.tmp";

/// How many rounds `test` has: so many repeats has each of its values at the end.
pub(crate) const fn rounds(test: Test) -> u8 {
    match test.kind {
        Kind::Quick(quick) => quick.rounds.count(),
        Kind::BlockSizes => BLOCK_SIZE_ROUNDS,
        Kind::SustainedWrite(_) => 1,
    }
}

/// A test and what it has measured.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Measured<'run> {
    pub(crate) subject: &'run Subject,
    pub(crate) test: Test,
    pub(crate) state: &'run RunState,
    /// Whether it goes on and more is to come: not while it stops.
    pub(crate) is_running: bool,
    /// Whether part of its record cannot be read any more.
    pub(crate) is_damaged: bool,
}

/// What there is to know of a value, beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    NotFromDrive,
    NotVerified,
    Processor,
    Varied,
    OtherActivity,
}

impl Mark {
    /// The one that says why to doubt a value with `trust`.
    const fn doubt(trust: Trust) -> Option<Self> {
        match trust {
            Trust::Verified => None,
            Trust::NotFromDrive => Some(Self::NotFromDrive),
            Trust::NotVerified(_) => Some(Self::NotVerified),
        }
    }

    /// Those of `value`, in their order.
    pub(crate) fn of(value: &ValueResult) -> Vec<Self> {
        Self::doubt(value.trust)
            .into_iter()
            .chain(value.limited_by_processor.then_some(Self::Processor))
            .chain(value.varied_a_lot.then_some(Self::Varied))
            .chain(value.other_activity.then_some(Self::OtherActivity))
            .collect()
    }

    pub(crate) const fn glyph(self) -> Glyph {
        match self {
            Self::NotFromDrive => Glyph::Cross,
            Self::NotVerified => Glyph::Question,
            Self::Processor => Glyph::Processor,
            Self::Varied => Glyph::Varied,
            Self::OtherActivity => Glyph::Activity,
        }
    }

    pub(crate) const fn tint(self) -> Tint {
        match self {
            Self::NotFromDrive => Tint::Error,
            Self::NotVerified | Self::Processor => Tint::Neutral,
            Self::Varied | Self::OtherActivity => Tint::Warning,
        }
    }
}

/// The repeats of a value around their median, from -1 to 1.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Strip {
    /// In the order they were measured.
    pub(crate) repeats: Vec<f64>,
    /// Whether the last one is new, and more are to come.
    pub(crate) has_new: bool,
}

impl Strip {
    /// The strip is as wide as half of the median to each side, or as the repeat that is farthest away.
    fn of(value: &Value, median: u64, has_new: bool) -> Self {
        let speeds = value
            .repeats
            .iter()
            .map(|repeat| repeat.report.bytes_per_second);
        let widest = speeds
            .clone()
            .map(|speed| speed.abs_diff(median))
            .max()
            .unwrap_or(0)
            .max(median / 2)
            .max(1);
        let along = |speed: u64| {
            let share = u128::from(speed.abs_diff(median)) * 10_000 / u128::from(widest);
            let share = f64::from(u32::try_from(share).unwrap_or(10_000)) / 10_000.0;
            if speed < median { -share } else { share }
        };
        Self {
            repeats: speeds.map(along).collect(),
            has_new,
        }
    }
}

/// What ordinary files get on Btrfs, beside what the drive gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NormalFiles {
    /// The speed, without its unit.
    pub(crate) speed: String,
    pub(crate) repeats: usize,
    /// What there is to know of it, whatever there is to know of the value of the drive.
    pub(crate) marks: Vec<Mark>,
    /// Whether the value of the drive is marked with the same doubt, which then stands there for both.
    pub(crate) shares_doubt: bool,
}

impl NormalFiles {
    /// `normal`, beside the value of the drive with `trust`.
    fn beside(normal: &ValueResult, trust: Trust) -> Self {
        Self {
            speed: format::speed(normal.summary.median),
            repeats: normal.summary.repeats,
            marks: Mark::of(normal),
            shares_doubt: Mark::doubt(normal.trust) == Mark::doubt(trust),
        }
    }

    /// Whether it did not come from the drive.
    pub(crate) fn is_struck(&self) -> bool {
        self.marks.contains(&Mark::NotFromDrive)
    }

    /// Why to doubt it, if there is a reason that the value of the drive does not have.
    pub(crate) fn doubt(&self) -> Option<Mark> {
        let is_doubt = |mark: &Mark| matches!(mark, Mark::NotFromDrive | Mark::NotVerified);
        let doubt = self.marks.iter().copied().find(is_doubt);
        doubt.filter(|_| !self.shares_doubt)
    }

    /// The doubt that a sentence has to name, where nobody sees that the value is struck through.
    pub(crate) fn said_doubt(&self) -> Option<Mark> {
        let struck = self.is_struck().then_some(Mark::NotFromDrive);
        self.doubt().or(struck)
    }
}

/// The value of one way of working in one direction.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Cell {
    /// The speed, without its unit.
    pub(crate) speed: Option<String>,
    /// The same in bytes per second, once it is measured.
    pub(crate) bytes_per_second: Option<u64>,
    /// How many repeats it has.
    pub(crate) repeats: usize,
    /// The lowest and the highest repeat of a value that varied a lot.
    pub(crate) wide_range: Option<String>,
    /// Whether it did not come from the drive.
    pub(crate) is_struck: bool,
    /// Whether it is measured now.
    pub(crate) is_now: bool,
    pub(crate) marks: Vec<Mark>,
    pub(crate) strip: Option<Strip>,
    pub(crate) line: String,
    pub(crate) normal_files: Option<NormalFiles>,
    /// All of it, for who does not see it.
    pub(crate) sentence: String,
}

/// A line of the part of a row that opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Detail {
    pub(crate) name: String,
    pub(crate) reading: String,
    pub(crate) writing: String,
    /// Whether it says that a value is not from the drive.
    pub(crate) is_doubt: bool,
}

/// What "Copy Commands" copies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Commands {
    pub(crate) text: String,
    /// How many commands there are.
    pub(crate) count: usize,
    /// Where they ran.
    pub(crate) place: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub(crate) name: String,
    /// What it is for those who know the terms.
    pub(crate) technical: String,
    pub(crate) reading: Cell,
    pub(crate) writing: Cell,
    pub(crate) meaning: String,
    pub(crate) details: Vec<Detail>,
    pub(crate) commands: Option<Commands>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResultsTable {
    /// The head of the column of writing.
    pub(crate) writing: String,
    pub(crate) rows: Vec<Row>,
    pub(crate) notes: Vec<Note>,
}

impl ResultsTable {
    /// The table of `measured`; none for a test without one, and for one that ended without a value.
    pub(crate) fn of(measured: Measured<'_>) -> Option<Self> {
        let rows: Vec<Row> = match measured.test.kind {
            Kind::Quick(_) => Workload::ALL
                .into_iter()
                .map(|workload| {
                    let name = words::workload(workload);
                    let meaning = words::meaning(workload);
                    measured.row(workload.shape(), name, meaning)
                })
                .collect(),
            // They have cards of their own.
            Kind::BlockSizes | Kind::SustainedWrite(_) => Vec::new(),
        };
        let is_over = !measured.is_running && !measured.state.has_values();
        (!rows.is_empty() && !is_over).then(|| Self {
            writing: if measured.has_two_folders() {
                words::writing_twice()
            } else {
                words::direction(Direction::Writing)
            },
            rows,
            notes: notes(measured),
        })
    }
}

impl<'run> Measured<'run> {
    /// How many repeats a value has when the test is over.
    pub(crate) fn rounds(self) -> usize {
        usize::from(rounds(self.test))
    }

    /// Whether writing is measured in two folders.
    fn has_two_folders(self) -> bool {
        self.subject.is_btrfs && self.is_quick() && !self.is_reading_only()
    }

    /// What block sizes have found; none while they are measured, and where that cannot be said.
    pub(crate) fn full_speeds(self) -> Option<FullSpeeds> {
        let how = &self.state.end.as_ref()?.how;
        self.state.results().full_speeds(how, self.is_damaged)
    }

    /// What a sustained write has found; none while it runs, and where nothing can be said.
    pub(crate) fn finding(self) -> Option<Finding> {
        let how = &self.state.end.as_ref()?.how;
        self.state.results().finding(how, self.is_damaged)
    }

    /// Whether writing is measured only in the folder that is made for it on Btrfs.
    fn is_without_normal_files(self) -> bool {
        self.subject.is_btrfs && self.test.kind == Kind::BlockSizes
    }

    const fn is_quick(self) -> bool {
        matches!(self.test.kind, Kind::Quick(_))
    }

    const fn is_reading_only(self) -> bool {
        match self.test.kind {
            Kind::Quick(quick) => matches!(quick.directions, Directions::ReadingOnly),
            Kind::BlockSizes | Kind::SustainedWrite(_) => false,
        }
    }

    /// The size of the test files, once it is known.
    pub(crate) fn file_size(self) -> Option<FileSize> {
        self.state.file_size.or(match self.test.kind {
            Kind::Quick(quick) => match quick.file_size {
                FileSizeSetting::Fixed(size) => Some(size),
                FileSizeSetting::Automatic => None,
            },
            Kind::BlockSizes | Kind::SustainedWrite(_) => None,
        })
    }

    /// The size of the test files, if Podokes chose it and it is a smaller one.
    fn smaller_file(self) -> Option<FileSize> {
        let is_automatic = match self.test.kind {
            Kind::Quick(quick) => quick.file_size == FileSizeSetting::Automatic,
            Kind::BlockSizes | Kind::SustainedWrite(_) => true,
        };
        self.state
            .file_size
            .filter(|size| is_automatic && *size != FileSize::Gib1)
    }

    /// The value with its repeats, and what is said of it.
    pub(crate) fn value(self, id: ValueId) -> Option<(&'run Value, ValueResult)> {
        let value = self.state.values.iter().find(|value| value.id == id)?;
        Some((value, value.result()?))
    }

    /// What ordinary files get where the drive gives `value` for `id`.
    pub(crate) fn normal_files(self, id: ValueId, value: &ValueResult) -> Option<NormalFiles> {
        let (_, normal) = self.value(ValueId {
            folder: Folder::NormalFiles,
            ..id
        })?;
        Some(NormalFiles::beside(&normal, value.trust))
    }

    /// The job that is measured now.
    pub(crate) fn job(self) -> Option<Job> {
        let step = self.state.step.filter(|_| self.is_running)?;
        match step.step.action {
            Action::Run(job) if self.state.phase == Phase::Working => Some(job),
            Action::Run(_) | Action::WriteFile { .. } | Action::ReserveFile { .. } => None,
        }
    }

    /// The values of `shape` that the drive gives, reading and writing.
    const fn ids(shape: Shape) -> [ValueId; 2] {
        let folder = Folder::Drive;
        [
            ValueId {
                folder,
                shape,
                direction: Direction::Reading,
            },
            ValueId {
                folder,
                shape,
                direction: Direction::Writing,
            },
        ]
    }

    /// The cells of `shape`, reading and writing.
    pub(crate) fn cells(self, shape: Shape) -> [Cell; 2] {
        Self::ids(shape).map(|id| self.cell(id))
    }

    fn row(self, shape: Shape, name: String, meaning: String) -> Row {
        let [reading, writing] = self.cells(shape);
        let [id_reading, id_writing] = Self::ids(shape);
        Row {
            name,
            technical: words::technical(shape),
            reading,
            writing,
            meaning,
            details: self.details(id_reading, id_writing),
            commands: self.commands(shape),
        }
    }

    /// Why this test has no value `id`, whatever happens.
    fn missing(self, id: ValueId) -> Option<String> {
        let Kind::Quick(quick) = self.test.kind else {
            return None;
        };
        let is_other = match quick.workloads {
            Workloads::All => false,
            Workloads::One(workload) => workload.shape() != id.shape,
        };
        if id.direction == Direction::Writing && self.is_reading_only() {
            Some(words::reading_only())
        } else if is_other {
            Some(words::not_part())
        } else {
            None
        }
    }

    fn cell(self, id: ValueId) -> Cell {
        if let Some(line) = self.missing(id) {
            return Cell {
                sentence: words::sentence(id.direction, std::slice::from_ref(&line)),
                line,
                ..Cell::default()
            };
        }
        let folder = self
            .job()
            .filter(|job| job.shape == id.shape && Direction::of(job.work) == id.direction)
            .map(|job| job.folder);
        let is_now = folder.is_some();
        let count = |folder| {
            let found = self.value(ValueId { folder, ..id });
            found.map_or(0, |(value, _)| value.repeats.len())
        };
        let rounds = self.rounds();
        let now = folder.map(|folder| words::repeat_now(count(folder) + 1, rounds));
        let Some((value, result)) = self.value(id) else {
            // The live speed is that of the drive, which is what this value will be.
            let measured_now = self.state.live.filter(|_| folder == Some(Folder::Drive));
            let line = now.unwrap_or_else(|| {
                if self.is_running {
                    words::waiting()
                } else {
                    words::not_measured()
                }
            });
            let speed = measured_now.map(format::speed);
            return Cell {
                is_now,
                sentence: words::sentence(
                    id.direction,
                    &[speed
                        .as_deref()
                        .map_or_else(|| line.clone(), words::measuring_now)],
                ),
                speed,
                line,
                ..Cell::default()
            };
        };
        let is_struck = result.trust == Trust::NotFromDrive;
        let summary = result.summary;
        let normal_files = self.normal_files(id, &result);
        let marks = Mark::of(&result);
        let line = if is_struck {
            words::mark(Mark::NotFromDrive)
        } else if let Some(now) = now {
            now
        } else if summary.repeats < rounds {
            words::fewer(summary.repeats, rounds)
        } else if summary.repeats == 1 {
            words::repeats(1)
        } else {
            words::range(summary)
        };
        Cell {
            speed: Some(format::speed(summary.median)),
            bytes_per_second: Some(summary.median),
            repeats: summary.repeats,
            wide_range: result.varied_a_lot.then(|| words::range(summary)),
            is_struck,
            is_now,
            strip: (!is_struck).then(|| {
                let has_new = self.is_running && summary.repeats < rounds;
                Strip::of(value, summary.median, has_new)
            }),
            sentence: words::sentence(
                id.direction,
                &words::value(summary, normal_files.as_ref(), &marks),
            ),
            marks,
            line,
            normal_files,
        }
    }

    /// What fio says of the requests of both values, the middle of their repeats.
    fn details(self, reading: ValueId, writing: ValueId) -> Vec<Detail> {
        let values = [reading, writing].map(|id| self.value(id));
        let is_struck = |found: &Option<(&Value, ValueResult)>| matches!(found, Some((_, result)) if result.trust == Trust::NotFromDrive);
        let line = |name: String, say: fn(&Value, &ValueResult) -> Option<String>| {
            let [reading, writing] = [&values[0], &values[1]].map(|found| {
                found
                    .as_ref()
                    .filter(|(_, result)| result.trust != Trust::NotFromDrive)
                    .and_then(|(value, result)| say(value, result))
                    .unwrap_or_else(|| format::NOTHING.to_owned())
            });
            Detail {
                name,
                reading,
                writing,
                is_doubt: false,
            }
        };
        let mut lines = vec![
            line(words::operations(), |value, _| {
                let all = value.repeats.iter();
                middle(all.map(|repeat| repeat.report.requests_per_second)).map(format::operations)
            }),
            line(words::latency(), |value, _| {
                let all = value.repeats.iter();
                middle(all.filter_map(|repeat| Some(repeat.report.latency?.as_secs_f64())))
                    .map(format::latency)
            }),
            line(words::latency_99(), |value, _| {
                let all = value.repeats.iter();
                middle(all.filter_map(|repeat| Some(repeat.report.latency_99?.as_secs_f64())))
                    .map(format::latency)
            }),
            line(words::processor(), |value, result| {
                if result.limited_by_processor {
                    return Some(words::full_core());
                }
                let all = value.repeats.iter();
                middle(
                    all.map(|repeat| repeat.report.processor.user + repeat.report.processor.system),
                )
                .map(words::percent)
            }),
        ];
        if values.iter().any(is_struck) {
            let [reading, writing] = [&values[0], &values[1]].map(|found| {
                if is_struck(found) {
                    words::mark(Mark::NotFromDrive)
                } else {
                    format::NOTHING.to_owned()
                }
            });
            lines.push(Detail {
                name: words::source(),
                reading,
                writing,
                is_doubt: true,
            });
        }
        lines
    }

    /// The commands of the values of `shape`, as they ran.
    fn commands(self, shape: Shape) -> Option<Commands> {
        let ran: Vec<_> = self
            .state
            .values
            .iter()
            .filter(|value| value.id.shape == shape)
            .filter_map(|value| value.repeats.last())
            .collect();
        let engine = ran.last()?.engine;
        let jobs: Vec<Job> = ran.iter().map(|repeat| repeat.job).collect();
        let folder = Path::new(self.subject.path.as_deref().unwrap_or("."));
        let (drive, normal) = (folder.join(TEST_FILE), folder.join(NORMAL_TEST_FILE));
        let has_normal = jobs.iter().any(|job| job.folder == Folder::NormalFiles);
        let files = TestFiles {
            drive: &drive,
            normal: has_normal.then_some(normal.as_path()),
        };
        Some(Commands {
            text: snippet(&jobs, engine, files),
            count: jobs.len(),
            place: self
                .subject
                .path
                .as_deref()
                .map_or_else(words::on_the_folder, |path| {
                    words::on_folder(&printable(path))
                }),
        })
    }
}

/// The middle one of `values`, or the mean of the two in the middle.
fn middle(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut sorted: Vec<f64> = values.collect();
    sorted.sort_by(f64::total_cmp);
    let upper = *sorted.get(sorted.len() / 2)?;
    if sorted.len() % 2 == 1 {
        return Some(upper);
    }
    let lower = *sorted.get(sorted.len() / 2 - 1)?;
    Some(lower.midpoint(upper))
}

fn limited_by_processor(kind: Kind, values: &[ValueResult]) -> Option<Note> {
    let names = run::names(kind, values, |value| value.limited_by_processor)?;
    let (lead, text) = run::limited_by_processor(&names);
    Some(Note::led(Glyph::Processor, Tint::Neutral, lead, text))
}

fn other_activity(kind: Kind, values: &[ValueResult]) -> Option<Note> {
    let names = run::names(kind, values, |value| value.other_activity)?;
    let (lead, text) = run::other_activity(&names);
    Some(Note::led(Glyph::Activity, Tint::Warning, lead, text))
}

/// What may have lowered the value of a test that has only one.
pub(crate) fn notes_on_the_value(measured: Measured<'_>) -> Vec<Note> {
    let kind = measured.test.kind;
    let values = measured.state.results().values;
    let notes = [
        other_activity(kind, &values),
        limited_by_processor(kind, &values),
    ];
    notes.into_iter().flatten().collect()
}

/// The notes below the rows, each when it applies.
pub(crate) fn notes(measured: Measured<'_>) -> Vec<Note> {
    let kind = measured.test.kind;
    let values = measured.state.results().values;
    let named = |is_meant: fn(&ValueResult) -> bool| {
        let count = values.iter().filter(|value| is_meant(value)).count();
        run::names(kind, &values, is_meant).map(|names| (names, count))
    };
    let from_memory = named(|value| value.trust == Trust::NotFromDrive);
    let is_verified =
        !values.is_empty() && values.iter().all(|value| value.trust == Trust::Verified);
    let running = measured.is_running;
    let subject = measured.subject;
    let warning = |glyph, (lead, text)| Note::led(glyph, Tint::Warning, lead, text);
    let neutral = |glyph, (lead, text)| Note::led(glyph, Tint::Neutral, lead, text);
    [
        from_memory.map(|(names, count)| {
            let (lead, text) = words::note_from_memory(&names, count);
            Note::led(Glyph::Cross, Tint::Error, lead, text)
        }),
        // Once the test has ended the answer says it.
        subject
            .unverified
            .as_deref()
            .filter(|_| running)
            .map(|why| neutral(Glyph::Question, run::not_verified(why))),
        limited_by_processor(kind, &values),
        named(|value| value.varied_a_lot)
            .map(|(names, count)| warning(Glyph::Varied, words::note_varied(&names, count))),
        other_activity(kind, &values),
        measured
            .has_two_folders()
            .then(|| neutral(Glyph::FileSystem, words::note_btrfs())),
        measured
            .is_without_normal_files()
            .then(|| neutral(Glyph::FileSystem, words::note_btrfs_folder())),
        measured
            .smaller_file()
            .map(|size| neutral(Glyph::File, words::note_smaller_file(size.bytes()))),
        (subject.is_indirect && running).then(|| warning(Glyph::Indirect, words::note_indirect())),
        measured
            .is_reading_only()
            .then(|| neutral(Glyph::Info, words::note_reading_only())),
        (running && is_verified).then(|| neutral(Glyph::Check, words::note_verified())),
    ]
    .into_iter()
    .flatten()
    .collect()
}
