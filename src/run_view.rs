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

use bench::{
    event::{How, Leftover},
    schedule::{Action, Folder, ScheduledSize, Work},
    state::{Direction, Phase, ValueResult},
    test::{FileSize, FileSizeSetting, Kind, Test, Workload, Workloads},
    verify::Trust,
};

use crate::{
    live_run::{DRAWN, LiveRun},
    words::{
        format,
        live::{self as words, Doubt},
        place::line,
        run,
    },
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
                Some(Action::WriteFile { .. } | Action::ReserveFile { .. }) => Self::WritingFile,
                Some(Action::Run(_)) => Self::Measuring,
                None => Self::Preparing,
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
    /// The time that is left; empty when it is not known.
    pub(crate) left: String,
    /// Between 0 and 1.
    pub(crate) fraction: f64,
    pub(crate) stop: String,
    pub(crate) can_stop: bool,
    /// What the speed is of.
    pub(crate) now: String,
    /// The speed, without its unit.
    pub(crate) speed: Option<String>,
    pub(crate) spark: Option<Spark>,
    pub(crate) note: Option<String>,
}

/// A test that has ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Ending {
    pub(crate) title: String,
    pub(crate) caption: String,
    pub(crate) body: String,
    pub(crate) glyph: EndGlyph,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EndGlyph {
    Finished,
    Stopped,
    Failed,
}

impl EndGlyph {
    pub(crate) const fn icon(self) -> &'static str {
        match self {
            Self::Finished => "object-select-symbolic",
            Self::Stopped => "media-playback-stop-symbolic",
            Self::Failed => "dialog-error-symbolic",
        }
    }
}

/// The page of a test.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum RunView {
    Running(Box<Progress>),
    Over(Ending),
}

impl RunView {
    /// The page of `run`, whose worker `has_returned` or not: before it has, there is nothing to leave.
    pub(crate) fn of(run: &LiveRun, has_returned: bool, is_flatpak: bool) -> Self {
        match &run.state().end {
            Some(end) if has_returned => Self::Over(ending(run, &end.how, is_flatpak)),
            _ => Self::Running(Box::new(progress(run))),
        }
    }
}

const fn rounds(test: Test) -> u8 {
    match test.kind {
        Kind::Quick(quick) => quick.rounds.count(),
        Kind::BlockSizes | Kind::SustainedWrite(_) => 1,
    }
}

fn progress(run: &LiveRun) -> Progress {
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
            (Doing::Measuring, Some(Action::Run(job))) => words::now(Direction::of(job.work)),
            (Doing::WritingFile, _) => words::now_writing_file(),
            (Doing::Preparing | Doing::Measuring | Doing::Stopping | Doing::Finishing, _) => {
                doing.text()
            }
        },
        speed: state.live.filter(|_| is_working).map(format::speed),
        spark: is_working.then(|| Spark::of(run)).flatten(),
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
        (Doing::Measuring, Some(Action::Run(job))) => {
            let workload = Workload::ALL
                .into_iter()
                .find(|workload| workload.shape() == job.shape);
            // The other tests have sentences of their own.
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

fn ending(run: &LiveRun, how: &How, is_flatpak: bool) -> Ending {
    let test = run.test();
    let mut caption = vec![run.subject.place.clone(), run.subject.model.clone()];
    if let Kind::Quick(quick) = test.kind
        && let Workloads::One(workload) = quick.workloads
    {
        caption.push(run::workload(workload));
    }
    let result = result(run);
    let (title, body, glyph) = match how {
        How::Finished | How::LimitReached => (
            run::title(test.kind, how),
            said(&run.subject.place, result.as_ref()).unwrap_or_default(),
            EndGlyph::Finished,
        ),
        How::Stopped => (
            words::stopped(run.round(), rounds(test)),
            words::stopped_body(run.state().has_values()),
            EndGlyph::Stopped,
        ),
        How::Failed(failure) => {
            let file = match run.state().leftover {
                Some(Leftover::None) => Some(words::file_removed()),
                Some(Leftover::Folder) => {
                    // Its sentence says so already.
                    (*failure != bench::event::Failure::Unplugged).then(words::file_left)
                }
                None => None,
            };
            let mut body = vec![run::failure(failure, is_flatpak)];
            body.extend(file);
            (words::failed(failure), body.join(" "), EndGlyph::Failed)
        }
    };
    Ending {
        title,
        caption: line(&caption),
        body,
        glyph,
    }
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
        let subject = words::subject(&run.subject.place, run.subject.drive.as_deref());
        let Some(end) = &run.state().end else {
            return Self {
                title: run::failed_title(test.kind),
                body: words::not_started_body(&subject),
            };
        };
        let result = said(&subject, result(run).as_ref());
        let body = match &end.how {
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
