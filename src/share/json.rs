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

//! The JSON of a result, for other programs (docs/architecture.md, "What is shared"): everything that was measured, with
//! the settings of the test. A time is an object with `secs` and `nanos` and an amount is in bytes, as in what the
//! command line prints.

use bench::event::{Failure, How};
use serde_json::{Value, json};

use super::{Evidence, Repeat, Shared, SharedValue, SharedWrite, card::shown_model};
use crate::connection::Rate;

/// The version of what is written here, which is not that of the records.
const FORMAT: u32 = 1;

/// The JSON of `shared`, with the `note` if it is to be in it.
pub(crate) fn json(shared: &Shared, note: Option<&str>) -> String {
    let mut value = json!({
        "format": FORMAT,
        "podokes": shared.podokes,
        "fio": shared.fio.map(super::fio_version),
        "started": super::started(shared.started_ms),
        "test": shared.test,
        "test_file_bytes": shared.file_size.map(bench::test::FileSize::bytes),
        "drive": {
            "model": shown_model(&shared.model),
            "bytes": shared.drive_bytes,
            "connection": shared.connection.map(|connection| connection.transport),
            "link": shared.connection.and_then(|connection| connection.rate).map(link),
        },
        "place": {
            "file_system": super::file_system(shared),
            "is_encrypted": shared.is_encrypted,
            "is_indirect": shared.is_indirect,
        },
        "evidence": evidence(shared.evidence),
        "values": shared.values.iter().map(one_value).collect::<Vec<_>>(),
        "full_speeds": shared.full_speeds.map(|found| {
            let of = |speed: bench::state::FullSpeed| {
                json!({ "highest": speed.highest, "from_block_size": speed.from })
            };
            json!({ "reading": of(found.reading), "writing": of(found.writing) })
        }),
        "sustained": shared.write.as_ref().map(sustained),
        "end": {
            "how": how(&shared.end.how),
            "failure": failure(&shared.end.how),
            "after": shared.end.after,
            "written": shared.end.written,
            "limit": shared.end.limit,
            "on_drive": shared.end.on_drive,
        },
        "is_damaged": shared.is_damaged,
    });
    if let (Some(note), Value::Object(fields)) = (note, &mut value) {
        fields.insert("note".to_owned(), note.into());
    }
    let mut text = format!("{value:#}");
    text.push('\n');
    text
}

pub(crate) fn link(rate: Rate) -> Value {
    match rate {
        Rate::Pcie(generation) => json!({ "pcie_generation": generation }),
        Rate::Megabits(speed) => json!({ "megabits_per_second": speed }),
    }
}

/// The word for `evidence` in the files.
pub(super) const fn evidence(evidence: Evidence) -> &'static str {
    match evidence {
        Evidence::Verified => "verified",
        Evidence::FromMemory => "not_from_drive",
        Evidence::NoDrive => "no_drive",
        Evidence::NoCounters => "no_counters",
        Evidence::NotChecked => "not_checked",
    }
}

/// The word for `how` a test ended.
pub(crate) const fn how(how: &How) -> &'static str {
    match how {
        How::Finished => "finished",
        How::Stopped => "stopped",
        How::LimitReached => "limit_reached",
        How::Failed(_) => "failed",
    }
}

/// The word for what made a test fail, without the text of it.
pub(crate) const fn failure(how: &How) -> Option<&'static str> {
    let failure = match how {
        How::Finished | How::Stopped | How::LimitReached => return None,
        How::Failed(failure) => failure,
    };
    Some(match failure {
        Failure::FioMissing => "fio_missing",
        Failure::FioFailed(_) => "fio_failed",
        Failure::NoEngine => "no_engine",
        Failure::Folder(_) => "folder",
        Failure::Unplugged => "unplugged",
        Failure::NoCounters => "no_counters",
        Failure::Full => "full",
        Failure::ReadOnly => "read_only",
        Failure::ReadError => "read_error",
        Failure::WriteError => "write_error",
        Failure::Closed => "closed",
    })
}

fn one_value(value: &SharedValue) -> Value {
    let result = &value.result;
    json!({
        "id": result.id,
        "summary": result.summary,
        "trust": result.trust,
        "varied_a_lot": result.varied_a_lot,
        "other_activity": result.other_activity,
        "limited_by_processor": result.limited_by_processor,
        "repeats": value.repeats.iter().map(repeat).collect::<Vec<_>>(),
    })
}

fn repeat(repeat: &Repeat) -> Value {
    let (user, system) = repeat.processor;
    json!({
        "round": repeat.round,
        "job": repeat.job,
        "engine": repeat.engine,
        "error": repeat.error,
        "bytes": repeat.bytes,
        "time": repeat.time,
        "bytes_per_second": repeat.bytes_per_second,
        "requests_per_second": repeat.requests_per_second,
        "latency": repeat.latency,
        "latency_99": repeat.latency_99,
        "processor": { "user": user, "system": system },
        "counted": repeat.counted.ok(),
        "check": repeat.check,
    })
}

fn sustained(write: &SharedWrite) -> Value {
    json!({
        "course": write.finding.map(|finding| finding.course),
        "ended_by": write.finding.map(|finding| finding.ended_by),
        "end": write.end,
        "seconds": write.seconds,
        "after_request": write.after_request,
        "gaps": write.gaps,
    })
}
