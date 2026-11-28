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

//! What is said of a run, its values and its end. The words are those of docs/internal/ui.md.

use bench::{
    analysis::{Course, Drop},
    event::{Failure, How},
    lock::AcquireError,
    runner::StartError,
    schedule::{Folder, OLDEST_FIO, Refusal},
    state::{Direction, ValueId, ValueResult},
    test::{Kind, Workload},
};
use gettextrs::gettext;
use machine::drives::{Behind, NotOneDrive};

use super::format;
use crate::i18n::{gettext_f, ngettext_f};

/// The name of a test.
pub(crate) fn test(kind: Kind) -> String {
    match kind {
        Kind::Quick(_) => gettext("Quick Test"),
        Kind::BlockSizes => gettext("Block Sizes"),
        Kind::SustainedWrite(_) => gettext("Sustained Write"),
    }
}

/// The title of a run that ended.
pub(crate) fn title(kind: Kind, how: &How) -> String {
    let name = test(kind);
    let name = [("test", name.as_str())];
    match how {
        How::Finished => gettext_f("{test} Finished", &name),
        How::Stopped => gettext_f("{test} Stopped", &name),
        How::LimitReached => gettext_f("{test} Ended at Its Limit", &name),
        How::Failed(_) => failed_title(kind),
    }
}

/// The title of a run that failed, or that did not begin.
pub(crate) fn failed_title(kind: Kind) -> String {
    gettext_f("{test} Failed", &[("test", &test(kind))])
}

/// The short name of a workload.
pub(crate) fn workload(workload: Workload) -> String {
    match workload {
        Workload::LargeMany => gettext("Large files, many at once"),
        Workload::LargeOne => gettext("Large files, one at a time"),
        Workload::SmallMany => gettext("Small pieces, many at once"),
        Workload::SmallOne => gettext("Small pieces, one at a time"),
    }
}

/// What a value measures: its workload, or the size of its blocks.
pub(crate) fn subject(kind: Kind, id: ValueId) -> String {
    match kind {
        Kind::Quick(_) => Workload::ALL
            .into_iter()
            .find(|found| found.shape() == id.shape)
            .map_or_else(|| format::binary_size(id.shape.block_size), workload),
        Kind::BlockSizes => format::binary_size(id.shape.block_size),
        Kind::SustainedWrite(_) => gettext("Sustained write"),
    }
}

/// A value of a run, named in a sentence.
pub(crate) fn value(kind: Kind, id: ValueId) -> String {
    let subject = subject(kind, id);
    let name = [("subject", subject.as_str())];
    match (id.direction, id.folder) {
        (Direction::Reading, _) => gettext_f("{subject}, reading", &name),
        (Direction::Writing, Folder::Drive) => gettext_f("{subject}, writing", &name),
        (Direction::Writing, Folder::NormalFiles) => {
            gettext_f("{subject}, writing normal files", &name)
        }
    }
}

/// Why a run failed: what happened, and what to do.
pub(crate) fn failure(failure: &Failure, is_flatpak: bool) -> String {
    match failure {
        Failure::FioMissing => fio_missing(is_flatpak),
        Failure::FioFailed(why) => gettext_f(
            "fio, the program Podokes measures with, does not work: {reason}.",
            &[("reason", &format::printable(why))],
        ),
        Failure::NoEngine => gettext(
            "The system lets fio use neither io_uring nor libaio, and Podokes measures with one of them.",
        ),
        Failure::Folder(why) => gettext_f(
            "The folder of the test file cannot be used: {reason}.",
            &[("reason", &format::printable(why))],
        ),
        Failure::Unplugged => gettext(
            "The drive was unplugged. Plug it in again to start a new test. The temporary file is removed when it is back.",
        ),
        Failure::Full => gettext("Something else filled the drive while the test was writing."),
        Failure::ReadOnly => gettext(
            "The system switched the drive to read-only during the test. It can do this after an error on the drive; Podokes can’t tell why.",
        ),
        Failure::ReadError => gettext(
            "The drive reported a read error. Drives report errors rarely, so take it seriously: if this drive holds files you need, copy them elsewhere.",
        ),
        Failure::WriteError => gettext(
            "The drive reported a write error. Drives report errors rarely, so take it seriously: if this drive holds files you need, copy them elsewhere.",
        ),
        Failure::NoCounters => gettext(
            "The drive’s own counters can’t be read any more, and the speed over time comes from them. Nothing was measured.",
        ),
        Failure::Closed => gettext("Podokes was closed during the test."),
    }
}

pub(crate) fn fio_missing(is_flatpak: bool) -> String {
    if is_flatpak {
        gettext(
            "Podokes could not find fio, the program it measures with. fio comes with Podokes, so this installation is incomplete; reinstalling Podokes should fix it.",
        )
    } else {
        gettext(
            "Podokes could not find fio, the program it measures with. Install it with the package manager of your distribution.",
        )
    }
}

/// Why a test cannot run in a place.
pub(crate) fn refusal(refusal: &Refusal, is_flatpak: bool) -> String {
    match refusal {
        Refusal::ReadOnly => gettext(
            "The place is open for reading only, so Podokes can’t write its test file there.",
        ),
        Refusal::NoAccess => gettext("You have no permission to write in the place."),
        Refusal::FioMissing => fio_missing(is_flatpak),
        Refusal::FioTooOld(found) => gettext_f(
            "fio {found} is too old: Podokes needs {needed} or later.",
            &[
                ("found", &found.to_string()),
                ("needed", &OLDEST_FIO.to_string()),
            ],
        ),
        Refusal::NotEnoughSpace { free, needed } => gettext_f(
            "The place has {free} free, and the test needs {needed}.",
            &[
                ("free", &format::amount(*free)),
                ("needed", &format::amount(*needed)),
            ],
        ),
        Refusal::FileTooLarge { largest } => gettext_f(
            "The filesystem takes no file larger than {size}.",
            &[("size", &format::binary_size(*largest))],
        ),
        Refusal::FileFilledWithZeros => gettext(
            "A sustained write can’t be measured on FAT: Linux first fills the whole file with zeros, so the drive would not be fresh.",
        ),
        Refusal::NoCounters => gettext(
            "A sustained write can’t be measured here: the speed over time comes from the drive’s own counters, and Podokes can’t read them for this place.",
        ),
        Refusal::LimitTooSmall { needed } => gettext_f(
            "The limit is less than the {size} of the first test files.",
            &[("size", &format::binary_size(*needed))],
        ),
    }
}

/// Why a run did not begin.
pub(crate) fn not_started(error: &StartError, is_flatpak: bool) -> String {
    match error {
        StartError::Locked(AcquireError::AlreadyRunning) => {
            gettext("A test is already running. Only one can run at a time.")
        }
        StartError::Locked(AcquireError::PreviousEnding) => {
            gettext("The previous test is still ending. Try again in a moment.")
        }
        StartError::Refused(reason) => refusal(reason, is_flatpak),
        StartError::PlaceUnknown => gettext("Podokes can’t see what is mounted at the place."),
        StartError::PlaceChanged => gettext(
            "What is mounted at the place has changed since it was shown, so nothing was tested. Check the place and start again.",
        ),
        StartError::Locked(AcquireError::Io { .. }) | StartError::Fio(_) | StartError::Files(_) => {
            gettext_f(
                "The test could not start: {reason}.",
                &[("reason", &format::printable(&error.to_string()))],
            )
        }
    }
}

/// The reason why nothing can be verified on a place; `None` when its drive is known.
pub(crate) fn why_not_verified(behind: &Behind) -> Option<String> {
    let several;
    let why = match behind {
        Behind::Drive { .. } => return None,
        Behind::NotOneDrive(NotOneDrive::Network) => gettext(
            "its files are on another computer, and the values include the speed of the network",
        ),
        Behind::NotOneDrive(NotOneDrive::Zfs) => gettext("it is in a ZFS pool"),
        Behind::NotOneDrive(NotOneDrive::Loop) => gettext("it is in a file that acts as a drive"),
        Behind::NotOneDrive(NotOneDrive::Several(names)) => {
            several = format::printable(&names.join(", "));
            gettext_f(
                "it is on several drives ({drives})",
                &[("drives", &several)],
            )
        }
        Behind::NotOneDrive(NotOneDrive::Virtual) => gettext("it is not on a real drive"),
        Behind::Unknown(_) => gettext("Podokes can’t see where its data comes from"),
    };
    Some(why)
}

/// That nothing was verified, with the reason `why`: the words it starts with, and the rest.
pub(crate) fn not_verified(why: &str) -> (String, String) {
    (
        gettext("Not verified:"),
        gettext_f("{reason}. The values may be right.", &[("reason", why)]),
    )
}

/// That the counters of a known drive could not be read for `values`.
pub(crate) fn without_counters(values: &str) -> String {
    gettext_f(
        "Not verified, because the drive’s counters could not be read: {values}. The values may be right.",
        &[("values", values)],
    )
}

/// The words the sentence starts with, and the rest.
pub(crate) fn limited_by_processor(values: &str) -> (String, String) {
    (
        gettext("Limited by the processor:"),
        gettext_f(
            "{values}. One processor core was fully busy, so the drive could probably do more.",
            &[("values", values)],
        ),
    )
}

/// The words the sentence starts with, and the rest.
pub(crate) fn other_activity(values: &str) -> (String, String) {
    (
        gettext("Other activity:"),
        gettext_f(
            "{values}. Other programs used the drive meanwhile, so these values are probably lower than the drive can do.",
            &[("values", values)],
        ),
    )
}

/// The names of the values that `is_meant` holds for, if there are any.
pub(crate) fn names(
    kind: Kind,
    values: &[ValueResult],
    is_meant: impl Fn(&ValueResult) -> bool,
) -> Option<String> {
    let names: Vec<String> = values
        .iter()
        .filter(|value| is_meant(value))
        .map(|found| value(kind, found.id))
        .collect();
    (!names.is_empty()).then(|| names.join("; "))
}

/// What a sustained write showed.
pub(crate) fn course(course: Course, seconds: usize, how: &How) -> String {
    match course {
        Course::Dropped(Drop {
            written,
            level_before,
            speed_after,
            ..
        }) => gettext_f(
            "After about {amount} the speed fell from {before} to {after} MB/s.",
            &[
                ("amount", &format::amount(written)),
                ("before", &format::speed(level_before)),
                ("after", &format::speed(speed_after)),
            ],
        ),
        Course::TooLate => gettext(
            "The speed fell shortly before the end. A longer test would show whether it stays there.",
        ),
        Course::TooShort => gettext("The test was too short to see a slowdown."),
        Course::NoDrop if *how == How::Stopped => gettext("No slowdown until then."),
        Course::NoDrop => ngettext_f(
            "No slowdown within {count} second.",
            "No slowdown within {count} seconds.",
            u64::try_from(seconds).unwrap_or(u64::MAX),
            &[("count", &seconds.to_string())],
        ),
    }
}
