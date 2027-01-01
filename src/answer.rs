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

//! What a test has shown once it has ended (ui.md, "The answer when the test ends"), made without GTK: the same for
//! the test that has just ended and for one of the past.

use bench::{
    event::{End, Failure, How, Leftover},
    schedule::Folder,
    state::{Direction, ValueId, ValueResult},
    test::{FileSize, Kind, Workload, Workloads},
    verify::Trust,
};

use crate::{
    beside::{Beside, Offer, not_saved},
    history_view::Obstacle,
    live_write::Limits,
    note::{Glyph, Note, Tint},
    result_grid::ResultGrid,
    results_table::{Mark, Measured, NormalFiles},
    words::{
        format::{NOTHING, amount, duration, speed},
        live,
        place::{Tag, line, tag, when},
        report, result as words, run, summary, sustained,
    },
    write_result::{WriteFacts, notes_without_curve},
};

/// The shape of an end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EndGlyph {
    Finished,
    Stopped,
    Failed,
    NotStarted,
}

impl EndGlyph {
    pub(crate) const fn icon(self) -> &'static str {
        match self {
            Self::Finished => "object-select-symbolic",
            Self::Stopped => "media-playback-stop-symbolic",
            Self::Failed => "dialog-error-symbolic",
            Self::NotStarted => "window-close-symbolic",
        }
    }

    pub(crate) const fn is_error(self) -> bool {
        matches!(self, Self::Failed | Self::NotStarted)
    }
}

/// One of the large figures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Figure {
    /// What the number is of: "Reading" or "Writing, at most".
    pub(crate) label: String,
    /// The number, without its unit.
    pub(crate) number: String,
    /// The unit, where the number does not have it.
    pub(crate) unit: Option<String>,
    /// Whether it did not come from the drive.
    pub(crate) is_struck: bool,
    /// Its repeats, and whether to doubt it.
    pub(crate) line: String,
    pub(crate) normal_files: Option<NormalFiles>,
}

/// The answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Answer {
    pub(crate) glyph: EndGlyph,
    pub(crate) caption: String,
    pub(crate) title: String,
    /// What block sizes or a sustained write have found, in a sentence.
    pub(crate) sentence: Option<String>,
    /// What a stop or a failure means.
    pub(crate) body: Option<String>,
    pub(crate) figures: Vec<Figure>,
    /// What the figures are of.
    pub(crate) about_figures: Option<String>,
    pub(crate) notes: Vec<Note>,
    /// The other view of a quick test that has a value.
    pub(crate) grid: Option<ResultGrid>,
    /// What can be done with the baseline of its place, and why not now.
    pub(crate) offer: Option<Offer>,
    pub(crate) obstacle: Option<Obstacle>,
    /// Whether it has a value, without which there is nothing to share.
    pub(crate) has_values: bool,
    /// Whether the test can be started again here: not on a drive that is gone.
    pub(crate) has_run_again: bool,
}

/// What an answer has to know beside the test.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    /// When the test started, in milliseconds since 1970.
    pub(crate) started_ms: u64,
    /// The time now.
    pub(crate) now_ms: u64,
    pub(crate) is_flatpak: bool,
}

impl Answer {
    /// The answer of `measured`, which has ended with `end`.
    pub(crate) fn of(measured: Measured<'_>, end: &End, moment: Moment) -> Self {
        let Measured { test, state, .. } = measured;
        let has_values = state.has_values();
        let (glyph, title, body) = match &end.how {
            How::Finished | How::LimitReached => {
                (EndGlyph::Finished, run::title(test.kind, &end.how), None)
            }
            // It has no rounds, and its sentence says what was done until then.
            How::Stopped if is_sustained(measured) => (
                EndGlyph::Stopped,
                run::title(test.kind, &end.how),
                (!has_values).then(|| live::stopped_body(false)),
            ),
            How::Stopped => (
                EndGlyph::Stopped,
                live::stopped(state.round.max(1), measured.rounds()),
                Some(live::stopped_body(has_values)),
            ),
            How::Failed(failure) => {
                let is_start = !has_values && is_of_installation(failure);
                let (glyph, title) = if is_start {
                    (EndGlyph::NotStarted, words::could_not_start())
                } else {
                    (EndGlyph::Failed, live::failed(failure))
                };
                (glyph, title, Some(failure_body(measured, failure, moment)))
            }
        };
        Self {
            glyph,
            caption: caption(measured, moment),
            title,
            sentence: sentence(measured),
            body,
            figures: figures(measured),
            about_figures: about_figures(measured),
            notes: if has_values {
                notes(measured, Some(end))
            } else {
                Vec::new()
            },
            grid: ResultGrid::of(measured, Some(end)),
            offer: None,
            obstacle: None,
            has_values,
            has_run_again: end.how != How::Failed(Failure::Unplugged),
        }
    }

    /// The answer of `measured`, which nobody ended: what did it has broken off.
    pub(crate) fn broken_off(measured: Measured<'_>, moment: Moment) -> Self {
        let has_values = measured.state.has_values();
        let mut body = vec![words::broken_off()];
        body.extend(has_values.then(words::values_below));
        Self {
            glyph: EndGlyph::Failed,
            caption: caption(measured, moment),
            title: live::could_not_go_on(),
            sentence: None,
            body: Some(body.join(" ")),
            figures: figures(measured),
            about_figures: about_figures(measured),
            notes: if has_values {
                notes(measured, None)
            } else {
                Vec::new()
            },
            grid: ResultGrid::of(measured, None),
            offer: None,
            obstacle: None,
            has_values,
            has_run_again: true,
        }
    }

    /// The answer of `measured`, which did not begin because of `why`.
    pub(crate) fn not_started(measured: Measured<'_>, why: &str, moment: Moment) -> Self {
        Self {
            glyph: EndGlyph::NotStarted,
            caption: caption(measured, moment),
            title: words::could_not_start(),
            sentence: None,
            body: Some(format!("{why} {}", report::helps())),
            figures: Vec::new(),
            about_figures: None,
            notes: Vec::new(),
            grid: None,
            offer: None,
            obstacle: None,
            has_values: false,
            has_run_again: true,
        }
    }
}

impl Answer {
    /// Says what the history has `beside` the values too.
    pub(crate) fn stand(&mut self, beside: &Beside) {
        if beside.is_baseline {
            self.caption = line(&[std::mem::take(&mut self.caption), tag(Tag::Baseline)]);
        }
        self.notes_after_trust(beside.about_baseline.clone());
        if let Some(grid) = &mut self.grid {
            grid.compare(beside.tally);
        }
        self.offer.clone_from(&beside.offer);
        self.obstacle = beside.obstacle;
    }

    /// Says that the history does not have the result.
    pub(crate) fn tell_not_saved(&mut self) {
        let note = not_saved();
        if let Some(grid) = &mut self.grid {
            grid.tell_not_saved(note.clone());
        }
        self.notes_after_trust(Some(note));
    }

    /// Says with `note` what the damage of the record means, before anything else.
    pub(crate) fn tell_damaged(&mut self, note: Note) {
        if let Some(grid) = &mut self.grid {
            grid.tell_damaged(note.clone());
        }
        self.notes.insert(0, note);
    }

    /// Puts `note` after those that say whether the values can be trusted.
    fn notes_after_trust(&mut self, note: Option<Note>) {
        let is_of_trust =
            |note: &&Note| matches!(note.glyph, Glyph::Cross | Glyph::Question | Glyph::Check);
        let at = self.notes.iter().take_while(is_of_trust).count();
        self.notes.splice(at..at, note);
    }
}

/// Whether `failure` is one of the programs Podokes needs, and none of the drive.
const fn is_of_installation(failure: &Failure) -> bool {
    match failure {
        Failure::FioMissing | Failure::FioFailed(_) | Failure::NoEngine | Failure::Folder(_) => {
            true
        }
        Failure::Unplugged
        | Failure::Full
        | Failure::ReadOnly
        | Failure::ReadError
        | Failure::WriteError
        | Failure::NoCounters
        | Failure::Closed => false,
    }
}

/// The place, the drive and the time; the workload if there is one only, and an unusual size of the test files.
fn caption(measured: Measured<'_>, moment: Moment) -> String {
    let subject = measured.subject;
    let mut parts = vec![
        subject.place.clone(),
        subject.model.clone(),
        when(moment.started_ms, moment.now_ms),
    ];
    if let Kind::Quick(quick) = measured.test.kind
        && let Workloads::One(workload) = quick.workloads
    {
        parts.push(run::workload(workload));
    }
    parts.extend(
        measured
            .file_size()
            .filter(|size| *size != FileSize::Gib1)
            .map(|size| words::test_file(size.bytes())),
    );
    line(&parts)
}

const fn is_sustained(measured: Measured<'_>) -> bool {
    matches!(measured.test.kind, Kind::SustainedWrite(_))
}

/// What the test has found.
fn sentence(measured: Measured<'_>) -> Option<String> {
    let of_a_write = |finding| sustained::sentence(finding, &WriteFacts::of(measured.state));
    let full_speeds = measured.full_speeds().map(words::full_speeds);
    full_speeds.or_else(|| measured.finding().map(of_a_write))
}

fn failure_body(measured: Measured<'_>, failure: &Failure, moment: Moment) -> String {
    let file = match measured.state.leftover {
        Some(Leftover::None) => Some(live::file_removed()),
        // Its sentence says so already.
        Some(Leftover::Folder) => (*failure != Failure::Unplugged).then(live::file_left),
        None => None,
    };
    let mut body = vec![words::failure(failure, measured.subject, moment.is_flatpak)];
    body.extend(file);
    if !measured.state.values.is_empty() {
        body.push(words::values_below());
    }
    body.join(" ")
}

/// The workload of the large figures: the first one of the test.
fn first_workload(measured: Measured<'_>) -> Option<Workload> {
    match measured.test.kind {
        Kind::Quick(quick) => Some(match quick.workloads {
            Workloads::All => Workload::LargeMany,
            Workloads::One(workload) => workload,
        }),
        Kind::BlockSizes | Kind::SustainedWrite(_) => None,
    }
}

fn about_figures(measured: Measured<'_>) -> Option<String> {
    if measured.full_speeds().is_some() {
        return Some(words::about_full_speed());
    }
    if is_sustained(measured) {
        return about_sustained(measured);
    }
    let workload = first_workload(measured)?;
    (!figures(measured).is_empty()).then(|| words::about_figures(workload))
}

/// The limits of a sustained write that was not cut short, and which of the ends came first. That is only said where
/// the course is known too, since one of them is a drop.
fn about_sustained(measured: Measured<'_>) -> Option<String> {
    let is_whole = match measured.state.end.as_ref()?.how {
        How::Finished | How::LimitReached => measured.state.has_values(),
        How::Stopped | How::Failed(_) => false,
    };
    let limits = WriteFacts::of(measured.state).limits.filter(|_| is_whole)?;
    let ended_by = measured.finding().map(|finding| finding.ended_by);
    Some(sustained::about_figures(limits, ended_by))
}

/// The figures of a sustained write. The mean and the amount are the test's own, which only fio tells.
fn of_sustained(measured: Measured<'_>) -> Vec<Figure> {
    if !measured.state.has_values() {
        return Vec::new();
    }
    let facts = WriteFacts::of(measured.state);
    let values = measured.state.results().values;
    let value = values.first();
    let is_struck = value.is_some_and(|value| value.trust == Trust::NotFromDrive);
    let average = match value {
        None => String::new(),
        Some(value) => {
            let drop = measured.finding().and_then(|finding| finding.drop());
            let levels =
                drop.map_or_else(sustained::over_the_whole_run, sustained::before_and_after);
            match value.trust {
                Trust::Verified => levels,
                Trust::NotFromDrive => words::mark(Mark::NotFromDrive),
                Trust::NotVerified(_) => {
                    line(&[levels, words::mark_in_sentence(Mark::NotVerified)])
                }
            }
        }
    };
    // The two parts of an amount as it is written everywhere, such as "51 GB".
    let written = facts.written.map(amount);
    let (number, unit) = match written.as_deref().and_then(|text| text.split_once(' ')) {
        Some((number, unit)) => (number.to_owned(), Some(unit.to_owned())),
        None => (NOTHING.to_owned(), None),
    };
    let limit = |line: fn(Limits) -> String| facts.limits.map_or_default(line);
    let figure = |label, number, unit, line| Figure {
        label,
        number,
        unit,
        is_struck: false,
        line,
        normal_files: None,
    };
    let mean = value.map(|value| speed(value.summary.median));
    vec![
        Figure {
            is_struck,
            ..figure(
                sustained::average(),
                mean.clone().unwrap_or_else(|| NOTHING.to_owned()),
                mean.map(|_| words::unit()),
                average,
            )
        },
        figure(
            sustained::written(),
            number,
            unit,
            limit(sustained::amount_limit),
        ),
        figure(
            sustained::time(),
            duration(facts.time),
            None,
            limit(sustained::time_limit),
        ),
    ]
}

/// The highest speeds of block sizes, and from which size on the drive reaches them.
fn full_speeds(measured: Measured<'_>) -> Vec<Figure> {
    let Some(found) = measured.full_speeds() else {
        return Vec::new();
    };
    let values = measured.state.results().values;
    [
        (Direction::Reading, found.reading),
        (Direction::Writing, found.writing),
    ]
    .into_iter()
    .map(|(direction, full)| {
        let has_doubt = values.iter().any(|value| {
            value.id.direction == direction && matches!(value.trust, Trust::NotVerified(_))
        });
        let mut parts = vec![words::full_speed_from(full.from)];
        parts.extend(has_doubt.then(|| words::mark_in_sentence(Mark::NotVerified)));
        Figure {
            label: words::at_most(direction),
            number: speed(full.highest),
            unit: Some(words::unit()),
            is_struck: false,
            line: line(&parts),
            normal_files: None,
        }
    })
    .collect()
}

fn figures(measured: Measured<'_>) -> Vec<Figure> {
    let shape = match measured.test.kind {
        Kind::Quick(_) => first_workload(measured).map(Workload::shape),
        Kind::SustainedWrite(_) => return of_sustained(measured),
        Kind::BlockSizes => return full_speeds(measured),
    };
    let Some(shape) = shape else {
        return Vec::new();
    };
    [Direction::Reading, Direction::Writing]
        .into_iter()
        .filter_map(|direction| {
            let id = ValueId {
                folder: Folder::Drive,
                shape,
                direction,
            };
            let (_, value) = measured.value(id)?;
            Some(Figure {
                label: words::direction(direction),
                number: speed(value.summary.median),
                unit: Some(words::unit()),
                is_struck: value.trust == Trust::NotFromDrive,
                line: about(&value, measured.rounds()),
                normal_files: measured.normal_files(id, &value),
            })
        })
        .collect()
}

/// The line below a figure.
fn about(value: &ValueResult, rounds: usize) -> String {
    if value.trust == Trust::NotFromDrive {
        return words::mark(Mark::NotFromDrive);
    }
    let repeats = value.summary.repeats;
    let mut text = if repeats < rounds {
        words::fewer(repeats, rounds)
    } else if repeats == 1 {
        words::repeats(1)
    } else {
        words::figure_range(value.summary)
    };
    if value.varied_a_lot {
        text = words::with_remark(&text, Mark::Varied);
    }
    match value.trust {
        Trust::NotVerified(_) => line(&[text, words::mark_in_sentence(Mark::NotVerified)]),
        Trust::Verified | Trust::NotFromDrive => text,
    }
}

/// Whether the values can be trusted, then what there is to know of them.
fn notes(measured: Measured<'_>, end: Option<&End>) -> Vec<Note> {
    let subject = measured.subject;
    let values = measured.state.results().values;
    let led = |glyph, tint, (lead, text)| Note::led(glyph, tint, lead, text);
    let has_failed = matches!(end.map(|end| &end.how), Some(How::Failed(_)));
    let mut notes = if is_sustained(measured) && has_failed {
        // Nothing that it says was checked at its end.
        Vec::new()
    } else {
        trust(measured, &values)
    };
    let rounds = measured.rounds();
    let is_whole = values.iter().all(|value| value.summary.repeats == rounds);
    let has_fewer = match end.map(|end| &end.how) {
        Some(How::Stopped) => true,
        Some(How::LimitReached) => !is_whole,
        Some(How::Finished | How::Failed(_)) | None => false,
    };
    // The other tests are not compared value by value.
    if has_fewer && matches!(measured.test.kind, Kind::Quick(_)) {
        notes.push(led(
            Glyph::Info,
            Tint::Neutral,
            words::fewer_repeats(rounds),
        ));
    }
    notes.extend(end.and_then(|end| about_limit(measured, end)));
    notes.extend(notes_without_curve(measured));
    if subject.is_indirect {
        notes.push(led(Glyph::Indirect, Tint::Warning, words::indirect()));
    }
    notes.extend(subject.hints.iter().cloned());
    notes
}

/// What was written, and what the limit was, of a test that was started with one.
pub(crate) fn about_limit(measured: Measured<'_>, end: &End) -> Option<Note> {
    measured.test.limit.is_some().then(|| {
        Note::led(
            Glyph::Info,
            Tint::Neutral,
            words::limit(),
            summary::written(measured.test, end).join(" "),
        )
    })
}

/// The line of trust: what the counters of the drive say of the values. More than one when they do not all say the
/// same.
pub(crate) fn trust(measured: Measured<'_>, values: &[ValueResult]) -> Vec<Note> {
    let kind = measured.test.kind;
    let mut notes = Vec::new();
    let from_memory = values
        .iter()
        .filter(|value| value.trust == Trust::NotFromDrive)
        .count();
    if from_memory > 0 {
        let (lead, mut text) = words::from_memory(from_memory);
        let has_finished = matches!(&measured.state.end, Some(end) if end.how == How::Finished);
        if kind == Kind::BlockSizes && has_finished {
            text = format!("{text} {}", words::no_full_speed(from_memory));
        }
        if is_sustained(measured) {
            text = sustained::struck();
        }
        notes.push(Note::led(Glyph::Cross, Tint::Error, lead, text));
    }
    let not_verified = run::names(kind, values, |value| {
        matches!(value.trust, Trust::NotVerified(_))
    });
    if let Some(names) = not_verified {
        notes.push(match &measured.subject.unverified {
            Some(why) => {
                let (lead, text) = run::not_verified(why);
                Note::led(Glyph::Question, Tint::Neutral, lead, text)
            }
            None => Note::plain(Glyph::Question, run::without_counters(&names)),
        });
    }
    if notes.is_empty() && !values.is_empty() {
        let (lead, text) = if is_sustained(measured) {
            sustained::verified()
        } else {
            words::verified(values.len())
        };
        notes.push(Note::led(Glyph::Check, Tint::Neutral, lead, text));
    }
    notes
}

#[cfg(test)]
mod tests;
