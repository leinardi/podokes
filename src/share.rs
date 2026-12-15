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

//! What is shared of a result (docs/architecture.md, "What is shared"): a value of its own, filled field by field from
//! the record. The card, the text, JSON and CSV are made of it, and none of them sees the record. It has no path, label,
//! UUID, server, dataset, serial number or ID, no release of the kernel, and no free text of a failure. The texts that it
//! has are checked: the versions here, the model of the drive in [`model`].

use std::time::Duration;

use gtk::glib;

use bench::{
    event::{Failure, How, LimitKept, WriteEnd, Written},
    fio::Engine,
    record::Loaded,
    schedule::{FioVersion, Job},
    state::{FullSpeeds, Gap, Value, ValueId, ValueResult},
    test::{FileSize, Kind, Test},
    verify::{Check, Counted, Trust, Unverified},
};
use machine::counters::Counters;

use crate::{
    connection::Connection, note::Glyph, place_view::is_encrypted, results_table::Measured,
    subject::Subject, words::place::known_file_system, write_result::WriteFacts,
};

pub(crate) mod card;
pub(crate) mod csv;
pub(crate) mod json;
pub(crate) mod model;
pub(crate) mod text;

use self::model::{Computer, Model};

/// Whether the values of a result are the drive's, in one word for all of them: what the least certain one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Evidence {
    /// The counters of the drive confirm every value.
    Verified,
    /// Some came from memory.
    FromMemory,
    /// There is not one known drive behind the place.
    NoDrive,
    /// The counters could not be read.
    NoCounters,
    /// The test broke off before its value could be checked.
    NotChecked,
}

impl Evidence {
    /// The sign beside it.
    pub(crate) const fn glyph(self) -> Glyph {
        match self {
            Self::Verified => Glyph::Check,
            Self::FromMemory => Glyph::Cross,
            Self::NoDrive | Self::NoCounters | Self::NotChecked => Glyph::Question,
        }
    }
}

/// A repeat of a value: what fio and the drive say of it. The version that fio wrote in its answer is not in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Repeat {
    pub(crate) round: u8,
    pub(crate) job: Job,
    pub(crate) engine: Engine,
    pub(crate) error: i32,
    pub(crate) bytes: u64,
    pub(crate) time: Duration,
    pub(crate) bytes_per_second: u64,
    pub(crate) requests_per_second: f64,
    pub(crate) latency: Option<Duration>,
    pub(crate) latency_99: Option<Duration>,
    /// The time fio used a processor core, in percent: in its own code and in the kernel.
    pub(crate) processor: (f64, f64),
    pub(crate) counted: Result<Counted, Unverified>,
    pub(crate) check: Check,
}

/// A value with its repeats.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SharedValue {
    pub(crate) result: ValueResult,
    pub(crate) repeats: Vec<Repeat>,
}

impl SharedValue {
    fn of(value: &Value) -> Option<Self> {
        let repeats = value.repeats.iter().map(|measured| Repeat {
            round: measured.round,
            job: measured.job,
            engine: measured.engine,
            error: measured.report.error,
            bytes: measured.report.bytes,
            time: measured.report.time,
            bytes_per_second: measured.report.bytes_per_second,
            requests_per_second: measured.report.requests_per_second,
            latency: measured.report.latency,
            latency_99: measured.report.latency_99,
            processor: (
                measured.report.processor.user,
                measured.report.processor.system,
            ),
            counted: measured.counted,
            check: measured.check,
        });
        Some(Self {
            result: value.result()?,
            repeats: repeats.collect(),
        })
    }
}

/// What a sustained write has beside its value.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SharedWrite {
    pub(crate) facts: WriteFacts,
    /// Whether the speed fell, if that can be said.
    pub(crate) finding: Option<bench::state::Finding>,
    /// What the drive counted in each second, and the gaps between them.
    pub(crate) seconds: Vec<u64>,
    pub(crate) gaps: Vec<Gap>,
    /// How many of the seconds came after the runner had asked fio to end the write.
    pub(crate) after_request: usize,
    pub(crate) end: Option<WriteEnd>,
}

/// How a test ended.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SharedEnd {
    /// The texts of a failure are empty.
    pub(crate) how: How,
    pub(crate) after: Duration,
    pub(crate) written: Written,
    pub(crate) limit: Option<LimitKept>,
    /// What the drive counted from the start to the end, for every program.
    pub(crate) on_drive: Option<Counters>,
}

/// What is shared of a result.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Shared {
    pub(crate) test: Test,
    /// In milliseconds since 1970.
    pub(crate) started_ms: u64,
    /// The versions that measured, where they are known.
    pub(crate) podokes: Option<String>,
    pub(crate) fio: Option<FioVersion>,
    pub(crate) model: Model,
    pub(crate) connection: Option<Connection>,
    pub(crate) drive_bytes: Option<u64>,
    /// The name of the filesystem, if it is one that Podokes knows.
    pub(crate) file_system: Option<&'static str>,
    pub(crate) is_encrypted: bool,
    /// Whether the place was reached through a service of the system.
    pub(crate) is_indirect: bool,
    pub(crate) file_size: Option<FileSize>,
    pub(crate) values: Vec<SharedValue>,
    pub(crate) evidence: Evidence,
    pub(crate) full_speeds: Option<FullSpeeds>,
    pub(crate) write: Option<SharedWrite>,
    pub(crate) end: SharedEnd,
    /// Whether part of the record cannot be read any more, so that values may be missing.
    pub(crate) is_damaged: bool,
}

impl Shared {
    /// What is shared of `loaded`, whose model is compared with what is known of `computer`. None for a test that goes
    /// on and for one without a value.
    pub(crate) fn of(loaded: &Loaded, computer: &Computer) -> Option<Self> {
        let (info, state) = (&loaded.info, &loaded.state);
        let end = state.end.as_ref().filter(|_| state.has_values())?;
        let subject = Subject::of_record(info);
        let measured = Measured {
            subject: &subject,
            test: info.test,
            state,
            is_running: false,
            is_damaged: loaded.is_damaged,
        };
        let is_sustained = matches!(info.test.kind, Kind::SustainedWrite(_));
        let drive = info.drive.as_ref();
        Some(Self {
            test: info.test,
            started_ms: info.started_unix_ms,
            podokes: own_version(&info.versions.podokes),
            fio: info.versions.fio,
            model: Model::of(&info.place, drive, computer),
            connection: drive.map(|drive| Connection::of(drive.transport, drive.link.value())),
            drive_bytes: drive.and_then(|drive| drive.size.value().copied()),
            file_system: known_file_system(&info.place.file_system),
            is_encrypted: is_encrypted(&info.place.behind),
            is_indirect: info.place.is_indirect(),
            file_size: measured.file_size(),
            values: state.values.iter().filter_map(SharedValue::of).collect(),
            evidence: evidence(loaded, &end.how, is_sustained),
            full_speeds: measured
                .full_speeds()
                .filter(|_| info.test.kind == Kind::BlockSizes),
            write: is_sustained.then(|| SharedWrite {
                facts: WriteFacts::of(state),
                finding: measured.finding(),
                seconds: state.seconds.clone(),
                gaps: state.gaps.clone(),
                after_request: state.seconds.len() - state.course_seconds().len(),
                end: state.write_end,
            }),
            end: SharedEnd {
                how: without_text(&end.how),
                after: end.after,
                written: end.written,
                limit: end.limit,
                on_drive: end.on_drive,
            },
            is_damaged: loaded.is_damaged,
        })
    }

    /// The value `id`.
    pub(crate) fn value(&self, id: ValueId) -> Option<&ValueResult> {
        let mut results = self.values.iter().map(|value| &value.result);
        results.find(|value| value.id == id)
    }

    pub(crate) fn results(&self) -> Vec<ValueResult> {
        self.values.iter().map(|value| value.result).collect()
    }
}

/// What the values of `loaded` are together. Those that it wrote at its end count too, which a damaged one can have lost.
fn evidence(loaded: &Loaded, how: &How, is_sustained: bool) -> Evidence {
    let left = loaded.state.results().values;
    let trusts = || {
        left.iter()
            .chain(&loaded.results.values)
            .map(|value| value.trust)
    };
    let has = |is_meant: fn(Trust) -> bool| trusts().any(is_meant);
    if has(|trust| trust == Trust::NotFromDrive) {
        Evidence::FromMemory
    } else if has(|trust| trust == Trust::NotVerified(Unverified::NoDrive)) {
        Evidence::NoDrive
    } else if has(|trust| matches!(trust, Trust::NotVerified(_))) {
        Evidence::NoCounters
    } else if left.is_empty() || is_sustained && matches!(how, How::Failed(_)) {
        Evidence::NotChecked
    } else {
        Evidence::Verified
    }
}

/// `how` without the text of a failure, which can name a folder.
fn without_text(how: &How) -> How {
    let failure = match how {
        How::Finished => return How::Finished,
        How::Stopped => return How::Stopped,
        How::LimitReached => return How::LimitReached,
        How::Failed(failure) => failure,
    };
    How::Failed(match failure {
        Failure::FioFailed(_) => Failure::FioFailed(String::new()),
        Failure::Folder(_) => Failure::Folder(String::new()),
        Failure::FioMissing => Failure::FioMissing,
        Failure::NoEngine => Failure::NoEngine,
        Failure::Unplugged => Failure::Unplugged,
        Failure::NoCounters => Failure::NoCounters,
        Failure::Full => Failure::Full,
        Failure::ReadOnly => Failure::ReadOnly,
        Failure::ReadError => Failure::ReadError,
        Failure::WriteError => Failure::WriteError,
        Failure::Closed => Failure::Closed,
    })
}

/// The version `text` of Podokes, if it is one that its build makes: "1.2.3", "1.2.3-devel", or "1.2.3-" with the short
/// hash of a commit, which is given as "1.2.3-devel". Any other text can hold anything.
fn own_version(text: &str) -> Option<String> {
    let (numbers, suffix) = match text.split_once('-') {
        Some((numbers, suffix)) => (numbers, Some(suffix)),
        None => (text, None),
    };
    // No version has more digits, and a serial number has.
    let is_number = |part: &str| {
        (1..=4).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    let is_hash = |suffix: &str| {
        let is_digit = |byte: u8| matches!(byte, b'0'..=b'9' | b'a'..=b'f');
        (4..=40).contains(&suffix.len()) && suffix.bytes().all(is_digit)
    };
    if numbers.split('.').count() != 3 || !numbers.split('.').all(is_number) {
        return None;
    }
    match suffix {
        None => Some(numbers.to_owned()),
        Some(suffix) if suffix == "devel" || is_hash(suffix) => Some(format!("{numbers}-devel")),
        Some(_) => None,
    }
}

/// The name of the filesystem in the files.
fn file_system(shared: &Shared) -> &'static str {
    shared.file_system.unwrap_or("other")
}

/// `version` as fio itself gives it.
fn fio_version(version: FioVersion) -> String {
    format!("{}.{}", version.major, version.minor)
}

/// The start in the files: ISO 8601, in UTC.
pub(crate) fn started(milliseconds: u64) -> Option<String> {
    let seconds = i64::try_from(milliseconds / 1000).ok()?;
    let start = glib::DateTime::from_unix_utc(seconds).ok()?;
    start.format("%Y-%m-%dT%H:%M:%SZ").ok().map(Into::into)
}

/// The names of the files that are saved of `shared`, without the extension: the test and the day it began.
pub(crate) fn file_stem(shared: &Shared) -> String {
    let test = match shared.test.kind {
        Kind::Quick(_) => "quick-test",
        Kind::BlockSizes => "block-sizes",
        Kind::SustainedWrite(_) => "sustained-write",
    };
    match crate::words::place::iso_day(shared.started_ms) {
        Some(day) => format!("podokes-{day}-{test}"),
        None => format!("podokes-{test}"),
    }
}

#[cfg(test)]
pub(crate) mod tests;
