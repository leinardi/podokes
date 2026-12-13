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

//! The sentences of the page of a place (ui.md, "The place page").

use bench::{
    analysis::Warning,
    event::Failure,
    schedule::Folder,
    state::{Direction, FullSpeeds},
    test::{Directions, FileSize, Kind, Workload, Workloads},
};
use gettextrs::gettext;
use gtk::glib;
use machine::{drives::Transport, links::Hint};

use super::{
    format::{amount, binary_size, printable, speed},
    run, sustained,
};
use crate::{
    connection::{Connection, Rate},
    history::{Ending, PastRun},
    i18n::{gettext_f, ngettext_f},
    settings::TestSettings,
};

/// What stands between the parts of a line.
const SEPARATOR: &str = " · ";

/// `parts` as one line.
pub(crate) fn line(parts: &[String]) -> String {
    parts.join(SEPARATOR)
}

/// The rate of a link, whose unit is a thousand times smaller than that of the values.
fn rate(megabits: u32) -> String {
    if megabits < 1_000 {
        // Translators: the rate of a USB 2.0 link, in megabits per second.
        gettext_f("{rate} Mb/s", &[("rate", &megabits.to_string())])
    } else {
        let (whole, tenths) = (megabits / 1_000, megabits % 1_000 / 100);
        let number = if tenths == 0 {
            whole.to_string()
        } else {
            format!("{whole}.{tenths}")
        };
        // Translators: the rate of a link, in gigabits per second.
        gettext_f("{rate} Gb/s", &[("rate", &number)])
    }
}

/// How a drive is connected; `None` when nothing is known of it.
pub(crate) fn connection(connection: Connection) -> Option<String> {
    let name = match connection.transport {
        Transport::Nvme => "NVMe".to_owned(),
        Transport::Sata => "SATA".to_owned(),
        Transport::Usb if connection.rate == Some(Rate::Megabits(480)) => "USB 2.0".to_owned(),
        Transport::Usb => "USB".to_owned(),
        Transport::Mmc => gettext("SD or eMMC"),
        Transport::Virtio => gettext("Drive of a virtual machine"),
        Transport::Other => return None,
    };
    let rate = connection.rate.map(|link| match link {
        Rate::Pcie(generation) => format!("PCIe {generation}.0"),
        Rate::Megabits(megabits) => rate(megabits),
    });
    Some(match rate {
        Some(rate) => format!("{name}, {rate}"),
        None => name,
    })
}

/// The name of a filesystem that the kernel calls `name`, if it is one that is known here.
pub(crate) fn known_file_system(name: &str) -> Option<&'static str> {
    Some(match name {
        "btrfs" => "Btrfs",
        "vfat" | "msdos" => "FAT",
        "exfat" => "exFAT",
        "ntfs" | "ntfs3" | "fuseblk" => "NTFS",
        "zfs" => "ZFS",
        "xfs" => "XFS",
        "f2fs" => "F2FS",
        "nfs" | "nfs4" => "NFS",
        "cifs" | "smb3" => "SMB",
        "ext2" => "ext2",
        "ext3" => "ext3",
        "ext4" => "ext4",
        "bcachefs" => "bcachefs",
        "jfs" => "JFS",
        "nilfs2" => "NILFS2",
        "hfs" => "HFS",
        "hfsplus" => "HFS+",
        "udf" => "UDF",
        "tmpfs" => "tmpfs",
        _ => return None,
    })
}

/// The name of a filesystem that the kernel calls `name`.
pub(crate) fn file_system(name: &str) -> String {
    known_file_system(name).map_or_else(|| printable(name), str::to_owned)
}

pub(crate) fn encrypted(file_system: &str) -> String {
    gettext_f("{filesystem}, encrypted", &[("filesystem", file_system)])
}

pub(crate) fn drive_size(size: &str) -> String {
    // Translators: the size of the drive, for example "500 GB drive".
    gettext_f("{size} drive", &[("size", size)])
}

pub(crate) fn free(free: &str, total: &str) -> String {
    gettext_f(
        "{free} free of {total}",
        &[("free", free), ("total", total)],
    )
}

/// The tag of a folder that is reached through a service of the system.
pub(crate) fn indirect() -> String {
    // Translators: a folder that is reached through a service of the system.
    gettext("Indirect")
}

/// The tag of a place of which nothing can be verified.
pub(crate) fn not_verified() -> String {
    gettext("Not verified")
}

/// What holds a drive back.
pub(crate) fn hint(hint: Hint) -> String {
    match hint {
        Hint::SlotLimitsDrive {
            drive,
            slot,
            megabytes,
        } => {
            let megabytes = grouped(megabytes);
            if drive.generation > slot.generation {
                gettext_f(
                    "This drive supports PCIe {drive}.0, but its slot only offers PCIe {slot}.0. That limits it to about {speed} MB/s.",
                    &[
                        ("drive", &drive.generation.number().to_string()),
                        ("slot", &slot.generation.number().to_string()),
                        ("speed", &megabytes),
                    ],
                )
            } else {
                gettext_f(
                    "This drive uses {drive} PCIe lanes, but its slot only has {slot}. That limits it to about {speed} MB/s.",
                    &[
                        ("drive", &drive.lanes.to_string()),
                        ("slot", &slot.lanes.to_string()),
                        ("speed", &megabytes),
                    ],
                )
            }
        }
        Hint::PortAllowsMore { speed, port } => gettext_f(
            "Connected at {speed}. This port supports {port}.",
            &[("speed", &rate(speed)), ("port", &rate(port))],
        ),
        Hint::Usb2 { megabytes } => gettext_f(
            "Connected at {rate} (USB 2.0). That limits it to about {speed} MB/s.",
            &[("rate", &rate(480)), ("speed", &grouped(megabytes))],
        ),
    }
}

/// About `megabytes`, which is never known to a tenth.
fn grouped(megabytes: u32) -> String {
    let speed = speed(u64::from(megabytes) * 1_000_000);
    speed.trim_end_matches(".0").to_owned()
}

pub(crate) fn pool_hint() -> String {
    gettext(
        "Podokes can’t see which drives hold this pool, so it can’t check where the data came from. Its values are marked “Not verified”: they may be right.",
    )
}

pub(crate) fn share_hint() -> String {
    gettext(
        "This is a network share. Podokes can’t check where the data came from, so its values are marked “Not verified”. They include the speed of the network.",
    )
}

/// The hint of any other place whose drive cannot be told.
pub(crate) fn unknown_hint() -> String {
    gettext(
        "Podokes can’t see which one drive holds this place, so it can’t check where the data came from. Its values are marked “Not verified”: they may be right.",
    )
}

pub(crate) fn encryption_hint() -> String {
    gettext("This drive is encrypted. The results include the cost of encryption.")
}

pub(crate) fn btrfs_hint() -> String {
    gettext(
        "This place uses Btrfs. Writing is measured twice: what the drive can do, and what normal files get on this filesystem.",
    )
}

pub(crate) fn indirect_hint() -> String {
    gettext(
        "Podokes reaches this folder through a system service that slows small transfers down by more than half. The result is labelled and never compared with direct results.",
    )
}

/// What may disturb a test that is started now.
pub(crate) fn warning(warning: Warning) -> String {
    match warning {
        Warning::BusyDrive => gettext(
            "Other programs are using this drive heavily. The results would be lower than the drive can do; the affected values will be marked.",
        ),
        Warning::BusyProcessor => {
            gettext("Other programs keep the processor busy. Fast drives may measure lower.")
        }
        Warning::OnBattery => gettext(
            "This computer runs on battery, which can slow the drive and the processor down.",
        ),
        Warning::PowerSaver => gettext(
            "This computer is in power-saver mode, which can slow the drive and the processor down.",
        ),
    }
}

/// What the quick test does. A drive without a result gets an introduction.
pub(crate) fn body(settings: TestSettings, is_new: bool) -> String {
    let repeats = settings.repeats.count();
    let count = [("count", &*repeats.to_string())];
    let sentence = match settings.directions {
        Directions::ReadingAndWriting => ngettext_f(
            "The quick test measures four ways of working, {count} time each.",
            "The quick test measures four ways of working, {count} times each.",
            u64::from(repeats),
            &count,
        ),
        Directions::ReadingOnly => ngettext_f(
            "The quick test measures four ways of working, {count} time each, reading only.",
            "The quick test measures four ways of working, {count} times each, reading only.",
            u64::from(repeats),
            &count,
        ),
    };
    if is_new {
        let introduction = gettext(
            "Podokes measures how fast this drive reads and writes, and checks that every number really came from the drive.",
        );
        format!("{introduction} {sentence}")
    } else {
        sentence
    }
}

/// How long a test takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Length {
    /// On a drive that was measured before, in half minutes.
    About(u64),
    /// By the rate of the connection, in minutes.
    FromConnection(u64, u64),
    /// By nothing but the limits of the test, in minutes.
    Between(u64, u64),
}

pub(crate) fn length(length: Length) -> String {
    let range = |shortest: u64, longest: u64| {
        [
            ("shortest", shortest.to_string()),
            ("longest", longest.to_string()),
        ]
    };
    match length {
        Length::About(halves) if halves <= 2 => gettext("About 1 min"),
        Length::About(halves) if halves.is_multiple_of(2) => gettext_f(
            "About {minutes} min",
            &[("minutes", &(halves / 2).to_string())],
        ),
        Length::About(halves) => {
            let [(low, shortest), (high, longest)] = &range(halves / 2, halves / 2 + 1);
            gettext_f(
                "About {shortest}–{longest} min",
                &[(low, shortest), (high, longest)],
            )
        }
        Length::FromConnection(shortest, longest) => {
            let [(low, shortest), (high, longest)] = &range(shortest, longest);
            gettext_f(
                "Estimated {shortest}–{longest} min from its connection",
                &[(low, shortest), (high, longest)],
            )
        }
        Length::Between(shortest, longest) => {
            let [(low, shortest), (high, longest)] = &range(shortest, longest);
            gettext_f(
                "Estimated {shortest}–{longest} min",
                &[(low, shortest), (high, longest)],
            )
        }
    }
}

/// The time and the amount of a test.
pub(crate) fn caption(time: Length, bytes: u64) -> String {
    gettext_f(
        "{time} · writes up to {amount} to a temporary file, which is removed afterwards. Your own files are not touched.",
        &[("time", &length(time)), ("amount", &amount(bytes))],
    )
}

pub(crate) fn runs_elsewhere(place: &str) -> String {
    gettext_f(
        "Another test is running, on {place}. One test runs at a time.",
        &[("place", place)],
    )
}

/// The description of the results of a drive that has none in `place`.
pub(crate) fn other_place(other: &str, place: &str) -> String {
    gettext_f(
        "Measured in {other}, another place on this drive. They are not a reference for {place}, which has no results of its own yet.",
        &[("other", other), ("place", place)],
    )
}

pub(crate) fn on_this_drive() -> String {
    gettext("On this drive")
}

pub(crate) fn in_all_places() -> String {
    gettext("On this drive, in all its places")
}

pub(crate) fn in_this_place() -> String {
    gettext("In this place")
}

/// One of the descriptions above, for a `place` that has results and no baseline.
pub(crate) fn without_baseline(description: &str, place: &str) -> String {
    gettext_f(
        // Translators: {description} is for example "On this drive".
        "{description} · no baseline for {place} yet",
        &[("description", description), ("place", place)],
    )
}

pub(crate) fn all_results(count: usize) -> String {
    ngettext_f(
        "All {count} Result of This Drive",
        "All {count} Results of This Drive",
        u64::try_from(count).unwrap_or(u64::MAX),
        &[("count", &count.to_string())],
    )
}

pub(crate) fn all_in_place(count: usize) -> String {
    ngettext_f(
        "All {count} Result in This Place",
        "All {count} Results in This Place",
        u64::try_from(count).unwrap_or(u64::MAX),
        &[("count", &count.to_string())],
    )
}

/// The kind of a test of the past, in sentence case.
pub(crate) fn kind(kind: Kind) -> String {
    match kind {
        Kind::Quick(_) => gettext("Quick test"),
        Kind::BlockSizes => gettext("Block sizes"),
        Kind::SustainedWrite(_) => gettext("Sustained write"),
    }
}

/// The local time of `milliseconds` since 1970.
fn local(milliseconds: u64) -> Option<glib::DateTime> {
    glib::DateTime::from_unix_local(i64::try_from(milliseconds / 1_000).ok()?).ok()
}

/// Whether two times are on one day here, both in milliseconds since 1970.
pub(crate) fn is_same_day(one: u64, other: u64) -> bool {
    let days = local(one).zip(local(other));
    days.is_some_and(|(one, other)| one.ymd() == other.ymd())
}

/// When something was, seen from `now`.
pub(crate) fn when(milliseconds: u64, now: u64) -> String {
    let written = local(milliseconds).zip(local(now)).and_then(|(then, now)| {
        let time = then.format("%H:%M").ok()?;
        if then.ymd() == now.ymd() {
            return Some(gettext_f("Today, {time}", &[("time", &time)]));
        }
        let day = then.format("%-d %b %Y").ok()?;
        // Translators: a day and the time of that day.
        Some(gettext_f(
            "{day}, {time}",
            &[("day", &day), ("time", &time)],
        ))
    });
    written.unwrap_or_else(|| super::format::NOTHING.to_owned())
}

/// The day something was.
pub(crate) fn day(milliseconds: u64) -> String {
    let written = local(milliseconds).and_then(|then| then.format("%-d %b %Y").ok());
    written.map_or_else(|| super::format::NOTHING.to_owned(), Into::into)
}

/// That day as it is written in the name of a file.
pub(crate) fn iso_day(milliseconds: u64) -> Option<String> {
    let day = local(milliseconds)?.format("%Y-%m-%d").ok()?;
    Some(day.into())
}

/// What a test of the past showed, in a few words.
pub(crate) fn main_result(past: &PastRun) -> String {
    if let Ending::Failed(failure) = &past.ending {
        return failure_title(failure);
    }
    match past.test.kind {
        Kind::Quick(quick) => {
            let workload = match quick.workloads {
                Workloads::All => Workload::LargeMany,
                Workloads::One(workload) => workload,
            };
            let speeds = quick_result(past, workload);
            match quick.workloads {
                Workloads::One(workload) if workload != Workload::LargeMany => gettext_f(
                    // Translators: a way of working, and the speeds of it.
                    "{workload}: {speeds}",
                    &[("workload", &run::workload(workload)), ("speeds", &speeds)],
                ),
                Workloads::All | Workloads::One(_) => speeds,
            }
        }
        Kind::BlockSizes => full_speeds(past),
        Kind::SustainedWrite(_) => sustained_write(past),
    }
}

fn quick_result(past: &PastRun, workload: Workload) -> String {
    let median = |direction| {
        past.results
            .values
            .iter()
            .find(|value| {
                value.id.shape == workload.shape()
                    && value.id.folder == Folder::Drive
                    && value.id.direction == direction
            })
            .map(|value| speed(value.summary.median))
    };
    let speeds = match (median(Direction::Reading), median(Direction::Writing)) {
        (Some(reading), Some(writing)) => gettext_f(
            "Reading {reading} MB/s, writing {writing} MB/s",
            &[("reading", &reading), ("writing", &writing)],
        ),
        (Some(reading), None) => gettext_f("Reading {reading} MB/s", &[("reading", &reading)]),
        (None, Some(writing)) => gettext_f("Writing {writing} MB/s", &[("writing", &writing)]),
        (None, None) => return gettext("No values"),
    };
    match past.test_file() {
        Some(size) if size != FileSize::Gib1 => gettext_f(
            "{speeds}, {size} test file",
            &[("speeds", &speeds), ("size", &binary_size(size.bytes()))],
        ),
        Some(_) | None => speeds,
    }
}

/// From which block sizes on a drive is at its full speed.
pub(crate) fn full_speed_from(found: FullSpeeds) -> String {
    gettext_f(
        "Full speed from {reading} reading, {writing} writing",
        &[
            ("reading", &binary_size(found.reading.from)),
            ("writing", &binary_size(found.writing.from)),
        ],
    )
}

fn full_speeds(past: &PastRun) -> String {
    match past.full_speeds() {
        Some(found) => full_speed_from(found),
        None if past.ending == Ending::Finished => gettext("Full speed not known"),
        None => gettext("Not finished"),
    }
}

fn sustained_write(past: &PastRun) -> String {
    if past.results.sustained.is_none() {
        return gettext("No values");
    }
    past.finding()
        .map_or_else(sustained::not_known_in_history, |finding| {
            sustained::clause(finding, &past.write)
        })
}

/// What ended a test, without an article.
pub(crate) fn failure_title(failure: &Failure) -> String {
    match failure {
        Failure::Unplugged => gettext("Drive Was Unplugged"),
        Failure::Full => gettext("Drive Became Full"),
        Failure::ReadOnly => gettext("Drive Became Read-Only"),
        Failure::ReadError => gettext("Drive Reported a Read Error"),
        Failure::WriteError => gettext("Drive Reported a Write Error"),
        Failure::Closed => gettext("Podokes Was Closed"),
        Failure::FioMissing
        | Failure::FioFailed(_)
        | Failure::NoEngine
        | Failure::Folder(_)
        | Failure::NoCounters => gettext("Test Could Not Go On"),
    }
}

pub(crate) fn on_place(place: &str) -> String {
    gettext_f("on {place}", &[("place", place)])
}

/// The note of a test, as it stands in a line.
pub(crate) fn quoted(note: &str) -> String {
    // Translators: the note that the user gave a result, in quotation marks.
    gettext_f("“{note}”", &[("note", note)])
}

/// The tags of a test of the past.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tag {
    /// The one that others in its place are compared with.
    Baseline,
    Stopped,
    Failed,
    /// Part of its record cannot be read any more.
    Damaged,
    Indirect,
    NotFromDrive,
}

pub(crate) fn tag(tag: Tag) -> String {
    match tag {
        Tag::Baseline => gettext("Baseline"),
        Tag::Stopped => gettext("Stopped"),
        Tag::Failed => gettext("Failed"),
        Tag::Damaged => gettext("Damaged"),
        Tag::Indirect => indirect(),
        Tag::NotFromDrive => gettext("Not from the drive"),
    }
}
