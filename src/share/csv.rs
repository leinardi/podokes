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

//! The CSV of a result, for a spreadsheet (docs/architecture.md, "What is shared"): in English, with fixed columns,
//! decimal points and the quotes of RFC 4180. Each line has what is said of the whole test in its first columns, so that
//! the lines of several files can be put below each other.

use std::time::Duration;

use bench::{
    state::Direction,
    test::{Access, Kind},
    verify::{Trust, Unverified},
};
use machine::drives::Transport;

use super::{
    Repeat, Shared, SharedWrite,
    card::shown_model,
    json::{evidence, failure, how},
};
use crate::{
    connection::Rate,
    graph::over_time::{Stretch, stretches},
};

/// The columns that every line of a file has the same in.
const OF_THE_TEST: [&str; 18] = [
    "started",
    "podokes_version",
    "fio_version",
    "test",
    "end",
    "failure",
    "damaged",
    "drive",
    "drive_bytes",
    "connection",
    "link",
    "filesystem",
    "encrypted",
    "indirect",
    "test_file_bytes",
    "evidence",
    "test_seconds",
    "test_wrote_bytes",
];
/// The columns of a repeat of a value.
const OF_A_REPEAT: [&str; 18] = [
    "folder",
    "access",
    "block_size_bytes",
    "queue_depth",
    "direction",
    "repeat",
    "bytes_per_second",
    "requests_per_second",
    "latency_us",
    "latency_99_us",
    "measured_bytes",
    "measured_seconds",
    "engine",
    "drive_read_bytes",
    "drive_wrote_bytes",
    "trust",
    "other_activity",
    "limited_by_processor",
];
/// The columns of a second of a sustained write, or of a gap between two.
const OF_A_SECOND: [&str; 6] = [
    "from_seconds",
    "to_seconds",
    "bytes_per_second",
    "drive_wrote_bytes",
    "counted",
    "after_request",
];

/// The CSV of `shared`, with the `note` as its last column if it is to be in it.
pub(crate) fn csv(shared: &Shared, note: Option<&str>) -> String {
    let (columns, rows): (&[&str], Vec<Vec<String>>) = match &shared.write {
        Some(write) => (&OF_A_SECOND, seconds(write)),
        None => (&OF_A_REPEAT, repeats(shared)),
    };
    let heads = OF_THE_TEST.iter().chain(columns);
    let mut text = line(
        heads
            .chain(note.is_some().then_some(&"note"))
            .map(|&head| head.to_owned()),
    );
    let of_the_test = of_the_test(shared);
    for row in rows {
        let cells = of_the_test.iter().cloned().chain(row);
        text.push_str(&line(cells.chain(note.map(harmless))));
    }
    text
}

/// `cells` as a line, which ends as RFC 4180 says.
fn line(cells: impl Iterator<Item = String>) -> String {
    let cells: Vec<String> = cells.map(quoted).collect();
    format!("{}\r\n", cells.join(","))
}

/// `cell` in quotation marks, if something in it needs them.
fn quoted(cell: String) -> String {
    if cell.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell
    }
}

/// A `text` of others with an apostrophe before it, if a spreadsheet would take it for a formula.
fn harmless(text: &str) -> String {
    if text
        .trim_start_matches(' ')
        .starts_with(['=', '+', '-', '@', '\t', '\r', '\n'])
    {
        format!("'{text}")
    } else {
        text.to_owned()
    }
}

fn number(value: Option<impl ToString>) -> String {
    value.map_or_else(String::new, |value| value.to_string())
}

fn decimal(seconds: f64) -> String {
    format!("{seconds:.3}")
}

fn microseconds(time: Option<Duration>) -> String {
    time.map_or_else(String::new, |time| decimal(time.as_secs_f64() * 1e6))
}

const fn yes(is_so: bool) -> &'static str {
    if is_so { "yes" } else { "no" }
}

fn of_the_test(shared: &Shared) -> Vec<String> {
    let test = match shared.test.kind {
        Kind::Quick(_) => "quick",
        Kind::BlockSizes => "block_sizes",
        Kind::SustainedWrite(_) => "sustained_write",
    };
    let connection = shared
        .connection
        .map_or("", |connection| match connection.transport {
            Transport::Nvme => "nvme",
            Transport::Sata => "sata",
            Transport::Usb => "usb",
            Transport::Mmc => "mmc",
            Transport::Virtio => "virtio",
            Transport::Other => "other",
        });
    let rate = shared.connection.and_then(|connection| connection.rate);
    let link = rate.map(|rate| match rate {
        Rate::Pcie(generation) => format!("PCIe {generation}"),
        Rate::Megabits(speed) => format!("{speed} Mb/s"),
    });
    vec![
        super::started(shared.started_ms).unwrap_or_default(),
        shared.podokes.clone().unwrap_or_default(),
        shared.fio.map_or_default(super::fio_version),
        test.to_owned(),
        how(&shared.end.how).to_owned(),
        failure(&shared.end.how).unwrap_or_default().to_owned(),
        yes(shared.is_damaged).to_owned(),
        harmless(shown_model(&shared.model)),
        number(shared.drive_bytes),
        connection.to_owned(),
        link.unwrap_or_default(),
        super::file_system(shared).to_owned(),
        yes(shared.is_encrypted).to_owned(),
        yes(shared.is_indirect).to_owned(),
        number(shared.file_size.map(bench::test::FileSize::bytes)),
        evidence(shared.evidence).to_owned(),
        decimal(shared.end.after.as_secs_f64()),
        number(Some(shared.end.written.bytes)),
    ]
}

fn repeats(shared: &Shared) -> Vec<Vec<String>> {
    let of_value = |value: &super::SharedValue| {
        let id = value.result.id;
        let row = move |repeat: &Repeat| of_a_repeat(id, repeat);
        value.repeats.iter().map(row).collect::<Vec<_>>()
    };
    shared.values.iter().flat_map(of_value).collect()
}

fn of_a_repeat(id: bench::state::ValueId, repeat: &Repeat) -> Vec<String> {
    let counted = repeat.counted.ok().map(|counted| counted.moved);
    let texts = [
        match id.folder {
            bench::schedule::Folder::Drive => "drive",
            bench::schedule::Folder::NormalFiles => "normal_files",
        },
        match id.shape.access {
            Access::Sequential => "sequential",
            Access::Random => "random",
        },
        match id.direction {
            Direction::Reading => "reading",
            Direction::Writing => "writing",
        },
        match repeat.check.trust {
            Trust::Verified => "verified",
            Trust::NotFromDrive => "not_from_drive",
            Trust::NotVerified(Unverified::NoDrive) => "no_drive",
            Trust::NotVerified(Unverified::NoCounters) => "no_counters",
            Trust::NotVerified(Unverified::NothingMoved) => "nothing_moved",
        },
    ];
    let [folder, access, direction, trust] = texts.map(str::to_owned);
    vec![
        folder,
        access,
        number(Some(id.shape.block_size)),
        number(Some(id.shape.depth)),
        direction,
        number(Some(repeat.round)),
        number(Some(repeat.bytes_per_second)),
        decimal(repeat.requests_per_second),
        microseconds(repeat.latency),
        microseconds(repeat.latency_99),
        number(Some(repeat.bytes)),
        decimal(repeat.time.as_secs_f64()),
        repeat.engine.name().to_owned(),
        number(counted.map(|moved| moved.read_bytes)),
        number(counted.map(|moved| moved.written_bytes)),
        trust,
        yes(repeat.check.other_activity).to_owned(),
        yes(repeat.check.limited_by_processor).to_owned(),
    ]
}

/// The seconds of `write` and its gaps, with what the drive had written by the end of each. After a gap whose bytes are
/// not known, that is not known either. Without a second there is one line, for what is said of the whole test.
fn seconds(write: &SharedWrite) -> Vec<Vec<String>> {
    let mut from = Duration::ZERO;
    let mut written = Some(0_u64);
    let in_course = write.seconds.len().saturating_sub(write.after_request);
    let mut counted = 0;
    let mut rows = Vec::new();
    for stretch in stretches(&write.seconds, &write.gaps) {
        let (is_counted, bytes) = match stretch {
            Stretch::Second(bytes) => {
                counted += 1;
                (true, Some(bytes))
            }
            Stretch::Gap { bytes, .. } => (false, bytes),
        };
        // A gap after the last second before the request can lie on both sides of it: it is told with what follows.
        let is_after =
            counted > in_course || !is_counted && counted == in_course && write.after_request > 0;
        let time = stretch.time();
        written = written
            .zip(bytes)
            .map(|(sum, more)| sum.saturating_add(more));
        let to = from.saturating_add(time);
        let speed = bytes.filter(|_| is_counted);
        rows.push(vec![
            decimal(from.as_secs_f64()),
            decimal(to.as_secs_f64()),
            number(speed),
            number(written),
            yes(is_counted).to_owned(),
            yes(is_after).to_owned(),
        ]);
        from = to;
    }
    if rows.is_empty() {
        rows.push(vec![String::new(); OF_A_SECOND.len()]);
    }
    rows
}
