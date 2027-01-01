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

//! What is said in what is shared of a result, and in the dialog that shares it (ui.md, "Share dialog", "Result card" and
//! "Text for forums").

use bench::{
    event::{Failure, How},
    schedule::FioVersion,
    state::ValueResult,
    test::{Access, KIB, Kind, MIB, Shape},
    verify::Trust,
};
use gettextrs::gettext;

use super::{
    format::{NOTHING, amount, binary_size, duration, speed},
    place, places, result,
    start::most,
};
use crate::{
    i18n::{gettext_f, ngettext_f},
    place_entry::Storage,
    share::{
        Evidence, Shared, SharedWrite,
        card::NormalFiles,
        model::{LeftOut, Model, Stand},
    },
};

fn plural(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// Who measured, with the `version` where that is known.
pub(crate) fn podokes(version: Option<&str>) -> String {
    match version {
        Some(version) => format!("Podokes {version}"),
        None => gettext("Podokes, version not recorded"),
    }
}

/// With what it was measured. The licence of fio asks for its name and its version where results are published.
pub(crate) fn measured_with(version: Option<FioVersion>) -> String {
    match version {
        Some(version) => gettext_f(
            "Measured with fio {version}",
            &[("version", &version.to_string())],
        ),
        None => gettext("Measured with fio, version not recorded"),
    }
}

/// How the test ended, if it did not finish, and whether its record is damaged.
fn remarks(shared: &Shared) -> Vec<String> {
    let of_end = match shared.end.how {
        How::Finished => None,
        How::Stopped => Some(gettext("stopped")),
        // Translators: a test that ended because the limit that was set for it was reached.
        How::LimitReached => Some(gettext("ended at its limit")),
        How::Failed(_) => Some(gettext("failed")),
    };
    // Translators: a result of which a part cannot be read any more.
    let of_record = shared.is_damaged.then(|| gettext("damaged"));
    of_end.into_iter().chain(of_record).collect()
}

/// The kind of the test with its remarks, on the card: "Quick test, stopped".
pub(crate) fn kind_on_card(shared: &Shared) -> String {
    let mut parts = vec![place::kind(shared.test.kind)];
    parts.extend(remarks(shared));
    parts.join(", ")
}

/// The same in the text for forums: "Quick test (stopped)".
pub(crate) fn kind_in_text(shared: &Shared) -> String {
    let kind = place::kind(shared.test.kind);
    let remarks = remarks(shared);
    if remarks.is_empty() {
        kind
    } else {
        format!("{kind} ({})", remarks.join(", "))
    }
}

/// What made the test fail, if it did.
pub(crate) fn failure(shared: &Shared) -> Option<String> {
    let of = |failure: &Failure| place::failure_title(failure);
    match &shared.end.how {
        How::Failed(failure) => Some(of(failure)),
        How::Finished | How::Stopped | How::LimitReached => None,
    }
}

/// The model of the drive, or what stands for it.
pub(crate) fn model(model: &Model) -> String {
    match model {
        Model::Known(model) => model.clone(),
        Model::Nameless => places::model_of_drive(None),
        // Translators: stands for the model of a drive that is not given.
        Model::LeftOut(_) => gettext("Drive"),
        Model::None(Stand::Folder) => places::folder(&Storage::Unknown),
        Model::None(Stand::Zfs) => places::model(&Storage::Zfs),
        Model::None(Stand::Network) => places::model(&Storage::Network),
        Model::None(Stand::Image) => places::model(&Storage::Image),
        Model::None(Stand::Several) => places::model(&Storage::Several),
        Model::None(Stand::Virtual) => places::model(&Storage::Virtual),
        Model::None(Stand::Unknown) => places::model(&Storage::Unknown),
    }
}

/// How the drive is connected, the filesystem, what the test was limited to, and whether the place was reached
/// indirectly.
pub(crate) fn place(shared: &Shared) -> String {
    let file_system = shared
        .file_system
        // Translators: a filesystem whose name is not given.
        .map_or_else(|| gettext("other filesystem"), str::to_owned);
    let mut parts: Vec<String> = Vec::new();
    parts.extend(shared.connection.and_then(place::connection));
    if !shared.is_indirect {
        parts.push(if shared.is_encrypted {
            place::encrypted(&file_system)
        } else {
            file_system
        });
    }
    let limits = shared.write.as_ref().and_then(|write| write.facts.limits);
    parts.extend(limits.map(|limits| {
        gettext_f(
            // Translators: the limits of a sustained write, for example "for 2 min, up to 1.6 GB".
            "for {time}, up to {amount}",
            &[
                ("time", &duration(limits.time)),
                ("amount", &most(limits.bytes)),
            ],
        )
    }));
    parts.extend(shared.file_size.map(|size| result::test_file(size.bytes())));
    if shared.is_indirect {
        parts.push(gettext("reached indirectly"));
    }
    place::line(&parts)
}

/// Whether the values are the drive's.
pub(crate) fn evidence(evidence: Evidence, kind: Kind) -> String {
    match evidence {
        Evidence::Verified => gettext("Verified with the drive’s own counters"),
        Evidence::FromMemory if matches!(kind, Kind::Quick(_)) => {
            gettext("Some values did not come from the drive; they are struck through")
        }
        Evidence::FromMemory => {
            gettext("Some values did not come from the drive; they are left out")
        }
        Evidence::NoDrive => {
            gettext("Not verified: Podokes can’t see where this place’s data comes from")
        }
        Evidence::NoCounters => {
            gettext("Not verified: the drive’s counters could not always be read")
        }
        Evidence::NotChecked => {
            gettext("Not verified: the test broke off before its value was checked")
        }
    }
}

/// The same in the text for forums, where nothing is struck through.
pub(crate) fn evidence_in_text(of: Evidence, kind: Kind) -> String {
    match of {
        Evidence::FromMemory if !matches!(kind, Kind::SustainedWrite(_)) => {
            gettext("Some values did not come from the drive; their place says so")
        }
        Evidence::Verified
        | Evidence::FromMemory
        | Evidence::NoDrive
        | Evidence::NoCounters
        | Evidence::NotChecked => evidence(of, kind),
    }
}

/// The median of `value` alone.
pub(crate) fn median_in_text(value: Option<&ValueResult>) -> String {
    match value {
        None => NOTHING.to_owned(),
        Some(value) if value.trust == Trust::NotFromDrive => gettext("not from drive"),
        Some(value) => speed(value.summary.median),
    }
}

/// What the values are, of a test with `rounds` rounds.
pub(crate) fn median(rounds: usize) -> String {
    ngettext_f(
        "{count} repeat, MB/s",
        "Median of {count} repeats, MB/s",
        plural(rounds),
        &[("count", &rounds.to_string())],
    )
}

/// The same where each value has its range behind it.
pub(crate) fn median_with_range(rounds: usize) -> String {
    ngettext_f(
        "Speeds of {count} repeat, MB/s",
        "Median of {count} repeats, MB/s (range)",
        plural(rounds),
        &[("count", &rounds.to_string())],
    )
}

/// The heading of block sizes that name no full speed.
pub(crate) fn by_block_size() -> String {
    gettext("Speed by block size")
}

/// How many `repeats` the medians have: the fewest and the most.
fn medians((fewest, most): (usize, usize)) -> String {
    if fewest < most {
        return gettext_f(
            // Translators: some of the values have fewer repeats than others, for example "Median of 1 to 2 repeats".
            "Median of {fewest} to {most} repeats",
            &[("fewest", &fewest.to_string()), ("most", &most.to_string())],
        );
    }
    ngettext_f(
        "Speeds of {count} repeat",
        "Median of {count} repeats",
        plural(most),
        &[("count", &most.to_string())],
    )
}

/// What the graph of block sizes shows: the median of the `repeats`, the fewest and the most of a value, at `sizes`
/// sizes, and the highest speeds.
pub(crate) fn about_blocks(
    repeats: Option<(usize, usize)>,
    sizes: &[u64],
    reading: Option<u64>,
    writing: Option<u64>,
) -> String {
    let ends = repeats.zip(sizes.first().zip(sizes.last()));
    let median = ends.map(|(repeats, (first, last))| {
        ngettext_f(
            // Translators: {median} is for example "Median of 3 repeats".
            "{median} at {count} block size, {first}",
            "{median} at {count} block sizes, {first} to {last}",
            plural(sizes.len()),
            &[
                ("median", &medians(repeats)),
                ("count", &sizes.len().to_string()),
                ("first", &binary_size(*first)),
                ("last", &binary_size(*last)),
            ],
        )
    });
    let up_to = match (reading.map(speed), writing.map(speed)) {
        (Some(reading), Some(writing)) => Some(gettext_f(
            "reading up to {reading} MB/s, writing up to {writing} MB/s",
            &[("reading", &reading), ("writing", &writing)],
        )),
        (Some(reading), None) => Some(gettext_f(
            "reading up to {reading} MB/s",
            &[("reading", &reading)],
        )),
        (None, Some(writing)) => Some(gettext_f(
            "writing up to {writing} MB/s",
            &[("writing", &writing)],
        )),
        (None, None) => None,
    };
    place::line(&median.into_iter().chain(up_to).collect::<Vec<_>>())
}

/// Which line of the small graph is which.
pub(crate) fn lines() -> String {
    gettext("Reading — solid, writing — dashed")
}

/// The mean speed and the amount of a sustained write, without the mean where it is not the drive's.
fn amounts(shared: &Shared, write: &SharedWrite, average: impl Fn(&str) -> String) -> Vec<String> {
    let mean = shared.values.first().filter(|_| {
        // A value from memory is not that of the drive, and there is no place here to strike it through.
        shared.evidence != Evidence::FromMemory
    });
    let time = duration(write.facts.time);
    let written = write.facts.written.map(|bytes| {
        gettext_f(
            // Translators: for example "51 GB written in 2 min".
            "{amount} written in {time}",
            &[("amount", &amount(bytes)), ("time", &time)],
        )
    });
    mean.map(|value| average(&speed(value.result.summary.median)))
        .into_iter()
        .chain([written.unwrap_or(time)])
        .collect()
}

/// What the graph of a sustained write shows, with its amounts.
pub(crate) fn about_write(shared: &Shared, write: &SharedWrite) -> String {
    let average = |speed: &str| gettext_f("average {speed} MB/s", &[("speed", speed)]);
    let mut parts = vec![gettext("Speed over time")];
    parts.extend(amounts(shared, write, average));
    place::line(&parts)
}

/// The amounts of a sustained write as a sentence.
pub(crate) fn amounts_in_text(shared: &Shared, write: &SharedWrite) -> String {
    let average = |speed: &str| gettext_f("Average {speed} MB/s", &[("speed", speed)]);
    sentence(&place::line(&amounts(shared, write, average)))
}

/// A line of the text as a sentence of its own.
pub(crate) fn sentence(text: &str) -> String {
    format!("{text}.")
}

/// What ordinary files get on Btrfs, below the value of the drive.
pub(crate) fn normal_files(normal: &NormalFiles) -> String {
    match normal {
        NormalFiles::Speed(speed) => gettext_f("Normal files {speed}", &[("speed", speed)]),
        NormalFiles::Fewer(speed, repeats) => gettext_f(
            // Translators: for example "Normal files 345 (3 of 5)", of which the last are repeats.
            "Normal files {speed} ({repeats})",
            &[("speed", speed), ("repeats", repeats)],
        ),
        NormalFiles::FromMemory => gettext("Normal files: not from the drive"),
    }
}

/// The same in the text for forums.
pub(crate) fn normal_files_in_text(normal: &NormalFiles) -> String {
    match normal {
        // The lines below the table say which values have fewer repeats.
        NormalFiles::Speed(speed) | NormalFiles::Fewer(speed, _) => {
            gettext_f("normal files {speed}", &[("speed", speed)])
        }
        NormalFiles::FromMemory => gettext("normal files not from drive"),
    }
}

/// The head of the column of the block sizes.
pub(crate) fn block_size() -> String {
    gettext("Block size")
}

/// The note in the text for forums, in quotation marks that every keyboard has.
pub(crate) fn note_in_text(note: &str) -> String {
    format!("\"{note}\"")
}

/// What is never shared, and what is.
pub(crate) fn privacy(has_note: bool) -> String {
    let left_out = gettext(
        "A shared result leaves out the drive’s serial number, the computer’s name, your user name and folder paths. The drive’s model is shared as the drive reports it.",
    );
    let note = if has_note {
        gettext("The note is shared as you wrote it.")
    } else {
        gettext("The note stays out, unless you include it.")
    };
    format!("{left_out} {note}")
}

/// Why the model of the drive is left out.
pub(crate) fn left_out(why: LeftOut) -> String {
    match why {
        LeftOut::Private => {
            gettext("The drive’s model is left out: a private name was found in it.")
        }
        LeftOut::Unsure => gettext(
            "The drive’s model is left out: Podokes could not read everything it has to be compared with.",
        ),
        LeftOut::Kind => gettext(
            "The drive’s model is left out: this is not a kind of drive whose model is known to be one.",
        ),
    }
}

/// What the table of values in the CSV file of a test of `kind` has.
pub(crate) fn about_csv(kind: Kind) -> String {
    match kind {
        Kind::Quick(_) => {
            gettext("The table: every workload, reading and writing, with each repeat")
        }
        Kind::BlockSizes => gettext("The values at each block size, with each repeat"),
        Kind::SustainedWrite(_) => gettext("The speed and the amount written, every second"),
    }
}

pub(crate) fn no_note() -> String {
    gettext("This result has no note")
}

pub(crate) fn saved(file: &str) -> String {
    gettext_f("Saved as {file}", &[("file", file)])
}

pub(crate) fn not_saved(file: &str) -> String {
    gettext_f("{file} could not be saved", &[("file", file)])
}

pub(crate) fn image_copied() -> String {
    gettext("Image copied")
}

pub(crate) fn text_copied() -> String {
    gettext("Text copied")
}

/// The title of the file chooser.
pub(crate) fn save() -> String {
    gettext("Save the Result")
}

/// The toast of a result that can no longer be read.
pub(crate) fn cannot_share() -> String {
    super::history::cannot_open()
}

/// The requests of a workload as those who know them write it: "SEQ1M Q8T1". Every job has one thread.
pub(crate) fn code(shape: Shape) -> String {
    let access = match shape.access {
        Access::Sequential => "SEQ",
        Access::Random => "RND",
    };
    let size = if shape.block_size.is_multiple_of(MIB) {
        format!("{}M", shape.block_size / MIB)
    } else {
        format!("{}K", shape.block_size / KIB)
    };
    format!("{access}{size} Q{}T1", shape.depth)
}
