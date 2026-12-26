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

//! What the page of a test shows (ui.md, "The run view while a quick test runs"), and what the desktop is told
//! when it ends, made from the test alone and without GTK.

use std::rc::Rc;

use bench::{
    event::How,
    schedule::{Action, Folder, ScheduledSize, Work},
    state::{Direction, Phase, ValueResult},
    test::{FileSize, FileSizeSetting, Kind, Test, Workload, Workloads},
    verify::Trust,
};

use crate::{
    answer::{Answer, Moment},
    block_sizes::BlockSizes,
    live_run::{DRAWN, LiveRun, WithoutEnd},
    live_write::{LiveWrite, WriteCurve},
    results_table::{ResultsTable, rounds},
    words::{
        format,
        live::{self as words, Doubt},
        place::line,
        run, sustained,
    },
    write_result::{WriteFacts, curve},
};

/// What a test does, with its glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Doing {
    Preparing,
    Measuring,
    WritingFile,
    Stopping,
    Finishing,
}

impl Doing {
    fn of(run: &LiveRun) -> Self {
        if run.is_stopping() {
            return Self::Stopping;
        }
        match run.state().phase {
            Phase::Starting => Self::Preparing,
            Phase::Stopping => Self::Stopping,
            Phase::CleaningUp | Phase::Over => Self::Finishing,
            Phase::Working => match run.state().step.map(|step| step.step.action) {
                Some(Action::WriteFile { .. }) => Self::WritingFile,
                Some(Action::Run(_)) => Self::Measuring,
                // A file that is reserved is not written.
                Some(Action::ReserveFile { .. }) | None => Self::Preparing,
            },
        }
    }

    pub(crate) fn text(self) -> String {
        match self {
            Self::Preparing => words::preparing(),
            Self::Measuring => words::measuring(),
            Self::WritingFile => words::writing_file(),
            Self::Stopping => words::stopping(),
            Self::Finishing => words::finishing(),
        }
    }

    /// Its icon, which stands still.
    pub(crate) const fn icon(self) -> &'static str {
        match self {
            Self::Measuring => "media-playback-start-symbolic",
            Self::WritingFile => "text-x-generic-symbolic",
            Self::Stopping => "media-playback-stop-symbolic",
            Self::Preparing | Self::Finishing => "content-loading-symbolic",
        }
    }

    /// Whether it is in the colour of the accent.
    pub(crate) const fn is_accented(self) -> bool {
        matches!(self, Self::Measuring | Self::WritingFile)
    }
}

/// The speeds of what is measured now, drawn as a line.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Spark {
    /// The speeds, the last one last, each between 0 and 1.
    pub(crate) heights: Vec<f64>,
    /// How many there are when the line is as wide as it can be.
    pub(crate) most: usize,
    pub(crate) caption: String,
}

impl Spark {
    fn of(run: &LiveRun) -> Option<Self> {
        let all = run.speeds_now();
        let speeds = &all[all.len().saturating_sub(DRAWN)..];
        let highest = *speeds.iter().max()?;
        Some(Self {
            heights: speeds.iter().map(|speed| height(*speed, highest)).collect(),
            most: run.speeds_expected().max(speeds.len()).clamp(2, DRAWN),
            caption: words::highest(*all.iter().max()?),
        })
    }
}

/// The height of `speed`: there is a little room above the highest.
fn height(speed: u64, highest: u64) -> f64 {
    let thousandths = u128::from(speed) * 1_000 / (u128::from(highest.max(1)) * 11 / 10).max(1);
    f64::from(u32::try_from(thousandths).unwrap_or(u32::MAX).min(1_000)) / 1_000.0
}

/// A test that runs.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Progress {
    pub(crate) title: String,
    pub(crate) doing: Doing,
    pub(crate) caption: String,
    pub(crate) sentence: String,
    pub(crate) elapsed: String,
    /// The time that is left, or what ends a sustained write; empty when neither is known.
    pub(crate) left: String,
    /// Between 0 and 1.
    pub(crate) fraction: f64,
    pub(crate) stop: String,
    pub(crate) can_stop: bool,
    /// What the speed is of.
    pub(crate) now: String,
    /// The speed, without its unit.
    pub(crate) speed: Option<String>,
    /// Whether the speeds of a measurement are drawn beside it. A sustained write has its own card for them.
    pub(crate) has_sparkline: bool,
    pub(crate) spark: Option<Spark>,
    /// That the free space has lowered the amount of a sustained write.
    pub(crate) limited: Option<String>,
    pub(crate) note: Option<String>,
}

/// The page of a test: a card, and its results below it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RunView {
    pub(crate) card: Card,
    pub(crate) table: Option<ResultsTable>,
    /// The results of block sizes, which have cards of their own instead of the table.
    pub(crate) block_sizes: Option<BlockSizes>,
    /// The speed over time of a sustained write.
    pub(crate) write: Option<Rc<WriteCurve>>,
}

/// The card at the top of the page.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Card {
    Running(Box<Progress>),
    Over(Box<Answer>),
}

impl RunView {
    /// The page of `run` at `now_ms`, whose worker `has_returned` or not: before it has, there is nothing to leave.
    pub(crate) fn of(run: &LiveRun, has_returned: bool, now_ms: u64, is_flatpak: bool) -> Self {
        let moment = Moment {
            started_ms: run.started_ms,
            now_ms,
            is_flatpak,
        };
        let measured = run.measured();
        let over = |answer| Card::Over(Box::new(answer));
        let is_of_block_sizes = run.test().kind == Kind::BlockSizes;
        let has_values = run.state().has_values();
        let block_sizes = |found| {
            let fastest = run.fastest().bytes_per_second();
            is_of_block_sizes.then(|| BlockSizes::of(measured, fastest, found))
        };
        match run.without_end() {
            Some(WithoutEnd::NotBegun(why)) => {
                return Self {
                    card: over(Answer::not_started(measured, why, moment)),
                    table: None,
                    block_sizes: None,
                    write: None,
                };
            }
            Some(WithoutEnd::BrokenOff) => {
                return Self {
                    card: over(Answer::broken_off(measured, moment)),
                    table: ResultsTable::of(measured).filter(|_| has_values),
                    block_sizes: block_sizes(None).filter(|_| has_values),
                    write: curve(measured).map(Rc::new),
                };
            }
            None => {}
        }
        let card = match &run.state().end {
            Some(end) if has_returned => over(Answer::of(measured, end, moment)),
            _ => Card::Running(Box::new(progress(run))),
        };
        // They are there from the start, and go only from an answer without a value.
        let is_running = matches!(card, Card::Running(_));
        // They name what the answer names, and not before it is there.
        let found = measured.full_speeds().filter(|_| !is_running);
        Self {
            card,
            table: ResultsTable::of(measured),
            block_sizes: block_sizes(found).filter(|_| is_running || has_values),
            write: if is_running {
                run.write().map(LiveWrite::curve)
            } else {
                curve(measured).map(Rc::new)
            },
        }
    }
}

fn progress(run: &LiveRun) -> Progress {
    let progress = usual_progress(run);
    match run.write() {
        Some(write) => of_write(run, write, progress),
        None => progress,
    }
}

/// `usual` with what is said of `write`: its limits, and what the drive counts. The share of the time alone is its
/// progress, since writes of other programs are in that count.
fn of_write(run: &LiveRun, write: &LiveWrite, usual: Progress) -> Progress {
    let limits = write.limits();
    let elapsed = write.elapsed(run.now(), run.state());
    let has_limits = matches!(usual.doing, Doing::Preparing | Doing::Measuring);
    Progress {
        caption: line(&[
            run.subject.place.clone(),
            run.subject.model.clone(),
            words::write_limits(limits.time, limits.bytes),
        ]),
        sentence: match usual.doing {
            Doing::Measuring => {
                let (written, fell_after) = write.written();
                words::write_sentence(written, fell_after)
            }
            Doing::Stopping => words::stopping_write_sentence(),
            Doing::Preparing | Doing::WritingFile | Doing::Finishing => usual.sentence,
        },
        elapsed: format::duration(elapsed),
        left: if has_limits {
            words::stops_after(limits.time, limits.bytes)
        } else {
            String::new()
        },
        fraction: (elapsed.as_secs_f64() / limits.time.as_secs_f64().max(1.0)).min(1.0),
        has_sparkline: false,
        spark: None,
        limited: write.is_limited().then(|| words::at_most(limits.bytes)),
        ..usual
    }
}

fn usual_progress(run: &LiveRun) -> Progress {
    let doing = Doing::of(run);
    let state = run.state();
    let test = run.test();
    let settled = match run.file_size() {
        Some(ScheduledSize::Settled(size)) => Some(size),
        Some(ScheduledSize::Provisional(_)) | None => None,
    };
    let is_working = matches!(doing, Doing::Measuring | Doing::WritingFile);
    let (now, length) = (run.now(), run.length());
    Progress {
        title: words::name(test),
        doing,
        caption: line(&[
            run.subject.place.clone(),
            run.subject.model.clone(),
            words::extent(rounds(test), settled.map(FileSize::bytes)),
        ]),
        sentence: sentence(run, doing),
        elapsed: words::elapsed(now, length),
        left: if is_working || doing == Doing::Preparing {
            words::left(length.saturating_sub(now), run.is_guess())
        } else {
            String::new()
        },
        fraction: (now.as_secs_f64() / length.as_secs_f64().max(1.0)).min(1.0),
        stop: if doing == Doing::Stopping {
            words::is_stopping()
        } else {
            words::stop()
        },
        can_stop: run.can_stop(),
        now: match (doing, state.step.map(|step| step.step.action)) {
            (Doing::Measuring, Some(Action::Run(job))) => {
                let direction = Direction::of(job.work);
                if test.kind == Kind::BlockSizes {
                    words::now_of_blocks(direction, job.shape.block_size)
                } else {
                    words::now(direction)
                }
            }
            (Doing::WritingFile, _) => words::now_writing_file(),
            (Doing::Preparing | Doing::Measuring | Doing::Stopping | Doing::Finishing, _) => {
                doing.text()
            }
        },
        speed: state.live.filter(|_| is_working).map(format::speed),
        has_sparkline: true,
        spark: is_working.then(|| Spark::of(run)).flatten(),
        limited: None,
        note: settled
            .filter(|size| {
                run.is_first_file()
                    && !run.is_stopping()
                    && *size != FileSize::Gib1
                    && is_automatic(test)
            })
            .map(|size| words::slow_drive(size.bytes(), length)),
    }
}

const fn is_automatic(test: Test) -> bool {
    match test.kind {
        Kind::Quick(quick) => matches!(quick.file_size, FileSizeSetting::Automatic),
        Kind::BlockSizes => true,
        Kind::SustainedWrite(_) => false,
    }
}

fn sentence(run: &LiveRun, doing: Doing) -> String {
    let rounds = rounds(run.test());
    let action = run.state().step.map(|step| step.step.action);
    match (doing, action) {
        (Doing::Stopping, _) => words::stopping_sentence(),
        (Doing::Finishing, _) => words::finishing_sentence(),
        (Doing::WritingFile, Some(Action::WriteFile { bytes, .. })) => {
            let size = run.file_size().map_or(bytes, |size| size.size().bytes());
            words::writing_sentence(run.round(), rounds, size)
        }
        // Some of them have the shape of a workload of the quick test.
        (Doing::Measuring, Some(Action::Run(job))) if run.test().kind == Kind::BlockSizes => {
            words::measuring_blocks_sentence(
                (run.round(), rounds),
                job.shape.block_size,
                Direction::of(job.work),
            )
        }
        (Doing::Measuring, Some(Action::Run(job))) => {
            let workload = Workload::ALL
                .into_iter()
                .find(|workload| workload.shape() == job.shape);
            // A sustained write has a sentence of its own.
            workload.map_or_else(words::preparing_sentence, |workload| {
                words::measuring_sentence(
                    (run.round(), rounds),
                    workload,
                    Direction::of(job.work),
                    match job.work {
                        Work::Read { .. } => Folder::Drive,
                        Work::Write { .. } => job.folder,
                    },
                )
            })
        }
        (Doing::Preparing | Doing::WritingFile | Doing::Measuring, _) => {
            words::preparing_sentence()
        }
    }
}

/// The medians of the first workload of `run`, and what there is to doubt in them.
fn result(run: &LiveRun) -> Option<(String, Option<Doubt>)> {
    let workload = match run.test().kind {
        Kind::Quick(quick) => match quick.workloads {
            Workloads::All => Workload::LargeMany,
            Workloads::One(workload) => workload,
        },
        Kind::BlockSizes | Kind::SustainedWrite(_) => return None,
    };
    let results = run.state().results();
    let value = |direction| -> Option<&ValueResult> {
        results.values.iter().find(|value| {
            value.id.shape == workload.shape()
                && value.id.folder == Folder::Drive
                && value.id.direction == direction
        })
    };
    let (reading, writing) = (value(Direction::Reading), value(Direction::Writing));
    let median = |value: Option<&ValueResult>| value.map(|value| value.summary.median);
    let clause = words::speeds(run.test(), median(reading), median(writing))?;
    let has = |is_it: fn(Trust) -> bool| {
        [reading, writing]
            .into_iter()
            .flatten()
            .any(|value| is_it(value.trust))
    };
    let doubt = if has(|trust| trust == Trust::NotFromDrive) {
        Some(Doubt::NotFromDrive)
    } else if has(|trust| matches!(trust, Trust::NotVerified(_))) {
        Some(Doubt::NotVerified)
    } else {
        None
    };
    Some((clause, doubt))
}

/// What a notification of `run` is about: its place, with the drive where that is known.
fn subject_of(run: &LiveRun) -> String {
    words::subject(&run.subject.place, run.subject.drive.as_deref())
}

/// What there is to say of block sizes that ended as `how` says; none for the other tests, and where the end alone
/// says it.
fn of_block_sizes(run: &LiveRun, how: &How) -> Option<String> {
    if run.test().kind != Kind::BlockSizes {
        return None;
    }
    let found = match how {
        How::Finished => run.measured().full_speeds(),
        How::Stopped => return Some(words::about(&subject_of(run), &words::stopped_early())),
        How::LimitReached | How::Failed(_) => return None,
    };
    let clause = words::full_speed_found(found.map(|found| found.reading.from));
    let has_doubt = found.is_some()
        && run.state().results().values.iter().any(|value| {
            value.id.direction == Direction::Reading && matches!(value.trust, Trust::NotVerified(_))
        });
    let doubt = has_doubt.then_some(Doubt::NotVerified);
    said(&subject_of(run), Some(&(clause, doubt)))
}

/// What there is to say of a sustained write that ended as `how` says; none for the other tests, and where the end
/// alone says it.
fn of_sustained(run: &LiveRun, how: &How) -> Option<String> {
    if !matches!(run.test().kind, Kind::SustainedWrite(_)) || matches!(how, How::Failed(_)) {
        return None;
    }
    let clause = match run.measured().finding() {
        Some(finding) => sustained::clause(finding, &WriteFacts::of(run.state())),
        None if *how == How::Stopped => words::stopped_early(),
        None => sustained::not_known(),
    };
    let is_doubted = |value: &ValueResult| matches!(value.trust, Trust::NotVerified(_));
    let has_doubt = run.state().results().values.iter().any(is_doubted);
    let doubt = has_doubt.then_some(Doubt::NotVerified);
    said(&subject_of(run), Some(&(clause, doubt)))
}

/// The result of `subject` in a sentence, with the doubt there is.
fn said(subject: &str, result: Option<&(String, Option<Doubt>)>) -> Option<String> {
    let (clause, doubt) = result?;
    let mut sentences = vec![words::about(subject, clause)];
    sentences.extend(doubt.map(words::doubt));
    Some(sentences.join(" "))
}

/// What the desktop is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Notification {
    pub(crate) title: String,
    pub(crate) body: String,
}

impl Notification {
    /// The end of `run`; one without an end did not begin.
    pub(crate) fn of(run: &LiveRun) -> Self {
        let test = run.test();
        let subject = subject_of(run);
        let Some(end) = &run.state().end else {
            return Self {
                title: run::failed_title(test.kind),
                body: match run.without_end() {
                    Some(WithoutEnd::BrokenOff) => words::broken_off_body(&subject),
                    Some(WithoutEnd::NotBegun(_)) | None => words::not_started_body(&subject),
                },
            };
        };
        let result = said(&subject, result(run).as_ref());
        let body = match &end.how {
            how if let Some(body) = of_block_sizes(run, how).or_else(|| of_sustained(run, how)) => {
                body
            }
            How::Finished | How::LimitReached => {
                result.unwrap_or_else(|| words::about(&subject, &run::title(test.kind, &end.how)))
            }
            How::Stopped => result.map_or_else(
                || words::about(&subject, &words::stopped_early()),
                |result| format!("{result} {}", words::stopped_early_too()),
            ),
            How::Failed(failure) => words::failed_body(&subject, failure),
        };
        Self {
            title: run::title(test.kind, &end.how),
            body,
        }
    }
}
