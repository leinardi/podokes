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

//! What the page of a place shows (ui.md, "The place page"), made of what is known of the place, its
//! history and the settings, without GTK.

use bench::{
    analysis::Warning,
    runner::StartError,
    schedule::{OLDEST_FIO, PlaceFacts, Refusal, Schedule},
    speed::Speed,
    test::{Test, Workloads},
};
use machine::drives::{Behind, Layer};

use crate::{
    connection::Connection,
    expected::{Expected, middle},
    history::{By, History, Matching, PastRun},
    history_view::{PastRow, Where},
    note::{Glyph, Note, Tint},
    place_entry::{PlaceEntry, Reach, Spot, Storage},
    settings::TestSettings,
    start_view::BLOCK_SIZES,
    words::{
        format::{capacity, half_minutes, printable},
        place::{self as words, Length},
        places, run, start,
    },
    write_limit::Offer,
};

/// How many of the earlier results are listed.
const LISTED: usize = 4;

/// What a place is marked with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaceTag {
    Indirect,
    NotVerified,
}

impl PlaceTag {
    pub(crate) fn text(self) -> String {
        match self {
            Self::Indirect => words::indirect(),
            Self::NotVerified => words::not_verified(),
        }
    }
}

/// The tests of the past on the drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Earlier {
    pub(crate) description: String,
    /// The newest ones.
    pub(crate) rows: Vec<PastRow>,
    /// What leads to all of them, when there are more.
    pub(crate) more: Option<String>,
}

/// What a refused start was about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum About {
    /// The place: a new reading says better whether a test can begin there.
    Place,
    /// What was mounted there, which a new reading shows. It does not show that nothing was tested.
    Change,
    /// Something that no reading of the places tells.
    Other,
}

/// A test that did not begin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NotStarted {
    spot: Spot,
    why: String,
    about: About,
}

impl NotStarted {
    pub(crate) fn new(spot: Spot, error: &StartError, is_flatpak: bool) -> Self {
        let about = match error {
            StartError::PlaceUnknown => About::Place,
            StartError::PlaceChanged => About::Change,
            StartError::Refused(refusal) => match refusal {
                Refusal::ReadOnly
                | Refusal::NoAccess
                | Refusal::NotEnoughSpace { .. }
                | Refusal::FileTooLarge { .. }
                | Refusal::FileFilledWithZeros
                | Refusal::NoCounters => About::Place,
                Refusal::FioMissing | Refusal::FioTooOld(_) | Refusal::LimitTooSmall { .. } => {
                    About::Other
                }
            },
            StartError::Locked(_) | StartError::Fio(_) | StartError::Files(_) => About::Other,
        };
        Self {
            spot,
            why: run::not_started(error, is_flatpak),
            about,
        }
    }

    /// Whether `error` is about what Podokes needs, and neither about the place nor about another test.
    pub(crate) const fn is_of_installation(error: &StartError) -> bool {
        match error {
            StartError::Fio(_)
            | StartError::Files(_)
            | StartError::Refused(Refusal::FioMissing | Refusal::FioTooOld(_)) => true,
            StartError::Locked(_)
            | StartError::PlaceUnknown
            | StartError::PlaceChanged
            | StartError::Refused(
                Refusal::ReadOnly
                | Refusal::NoAccess
                | Refusal::NotEnoughSpace { .. }
                | Refusal::FileTooLarge { .. }
                | Refusal::FileFilledWithZeros
                | Refusal::NoCounters
                | Refusal::LimitTooSmall { .. },
            ) => false,
        }
    }

    /// Why, if it was in `entry`.
    pub(crate) fn in_entry(&self, entry: &PlaceEntry) -> Option<&str> {
        let is_there = match self.about {
            // The entry has another key once the other filesystem is read.
            About::Change => self.spot.is_at(entry),
            About::Place | About::Other => entry.spot() == self.spot,
        };
        is_there.then_some(self.why.as_str())
    }

    /// Whether it still counts once the places are read again.
    pub(crate) const fn outlives_reading(&self) -> bool {
        match self.about {
            About::Place => false,
            About::Change | About::Other => true,
        }
    }
}

/// What a page is made of.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ground<'seen> {
    pub(crate) entry: &'seen PlaceEntry,
    /// Every place there is.
    pub(crate) entries: &'seen [PlaceEntry],
    pub(crate) history: &'seen History,
    pub(crate) settings: TestSettings,
    /// What may disturb a test that is started now.
    pub(crate) warnings: &'seen [Warning],
    /// The place of the test that runs, which is another one: the page of its own shows the test.
    pub(crate) running: Option<&'seen str>,
    /// Why the last start here was refused.
    pub(crate) not_started: Option<&'seen str>,
    pub(crate) is_flatpak: bool,
}

/// A row of "More Tests".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OtherTest {
    /// What the test tells, how long it takes and what it writes, or why it cannot start.
    pub(crate) subtitle: String,
    pub(crate) can_start: bool,
}

/// The page of a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaceView {
    pub(crate) name: String,
    pub(crate) icon: &'static str,
    pub(crate) tag: Option<PlaceTag>,
    pub(crate) model: String,
    pub(crate) facts: String,
    pub(crate) hints: Vec<Note>,
    pub(crate) warnings: Vec<Note>,
    /// What the quick test does.
    pub(crate) body: String,
    /// How long it takes and what it writes, or which test runs.
    pub(crate) caption: String,
    /// Why it cannot start, or did not.
    pub(crate) refusal: Option<String>,
    pub(crate) can_start: bool,
    /// Whether a test runs elsewhere.
    pub(crate) is_testing: bool,
    pub(crate) block_sizes: OtherTest,
    pub(crate) sustained_write: OtherTest,
    pub(crate) earlier: Option<Earlier>,
}

impl PlaceView {
    pub(crate) fn of(ground: Ground<'_>) -> Self {
        let Ground {
            entry,
            settings,
            running,
            ..
        } = ground;
        let past = ground.history.of(entry);
        let schedule = schedule(entry, settings.quick_test(Workloads::All));
        let refusal = match &schedule {
            Err(refusal) => Some(run::refusal(refusal, ground.is_flatpak)),
            Ok(_) => ground.not_started.map(str::to_owned),
        };
        let caption = match (running, &schedule) {
            (Some(place), _) => words::runs_elsewhere(place),
            (None, Ok(schedule)) => estimate(schedule, entry, &past.runs)
                .map_or_else(String::new, |(time, bytes)| words::caption(time, bytes)),
            (None, Err(_)) => String::new(),
        };
        Self {
            name: entry.name.clone(),
            icon: entry.icon(),
            tag: tag(entry),
            model: if entry.folder.is_some() {
                places::folder(&entry.storage)
            } else {
                places::model(&entry.storage)
            },
            facts: words::line(&facts(entry)),
            hints: hints(entry),
            warnings: if running.is_some() {
                Vec::new()
            } else {
                warnings(ground.warnings)
            },
            body: words::body(settings, past.runs.is_empty()),
            caption,
            refusal: refusal.filter(|_| running.is_none()),
            can_start: running.is_none() && schedule.is_ok(),
            is_testing: running.is_some(),
            block_sizes: block_sizes(ground, &past.runs),
            sustained_write: sustained_write(ground),
            earlier: earlier(ground, &past),
        }
    }
}

/// The schedule of `test` in `entry`. That there is a fio is seen at the start.
pub(crate) fn schedule(entry: &PlaceEntry, test: Test) -> Result<Schedule, Refusal> {
    let facts = facts_of(entry).ok_or(Refusal::NoAccess)?;
    Schedule::new(test, &facts, Some(OLDEST_FIO))
}

/// Why each test cannot start in `entry` with `settings`, if it cannot: the quick test, block sizes and the sustained
/// write.
pub(crate) fn refusals(entry: &PlaceEntry, settings: TestSettings) -> [Option<Refusal>; 3] {
    [
        schedule(entry, settings.quick_test(Workloads::All)).err(),
        schedule(entry, BLOCK_SIZES).err(),
        Offer::of(entry, settings).err(),
    ]
}

/// What a schedule has to know of `entry`.
pub(crate) fn facts_of(entry: &PlaceEntry) -> Option<PlaceFacts> {
    let drives = entry.storage.drive().map_or(&[][..], std::slice::from_ref);
    PlaceFacts::of(entry.place.as_ref()?, drives, entry.counters)
}

/// What may disturb a test, as notes.
pub(crate) fn warnings(warnings: &[Warning]) -> Vec<Note> {
    warnings
        .iter()
        .map(|warning| Note {
            tint: Tint::Warning,
            ..Note::plain(Glyph::Warning, words::warning(*warning))
        })
        .collect()
}

/// The row "Block Sizes" of "More Tests".
fn block_sizes(ground: Ground<'_>, past: &[&PastRun]) -> OtherTest {
    match schedule(ground.entry, BLOCK_SIZES) {
        Ok(schedule) => OtherTest {
            subtitle: start::block_sizes_row(estimate(&schedule, ground.entry, past)),
            can_start: ground.running.is_none(),
        },
        Err(refusal) => OtherTest {
            subtitle: run::refusal(&refusal, ground.is_flatpak),
            can_start: false,
        },
    }
}

/// The row "Sustained Write" of "More Tests".
fn sustained_write(ground: Ground<'_>) -> OtherTest {
    match Offer::of(ground.entry, ground.settings) {
        Ok(offer) => OtherTest {
            subtitle: start::sustained_row(offer.usual),
            can_start: ground.running.is_none(),
        },
        Err(refusal) => OtherTest {
            subtitle: run::refusal(&refusal, ground.is_flatpak),
            can_start: false,
        },
    }
}

/// How long `schedule` takes in `entry` by the tests of the `past`, and what it writes at most, in bytes.
pub(crate) fn estimate(
    schedule: &Schedule,
    entry: &PlaceEntry,
    past: &[&PastRun],
) -> Option<(Length, u64)> {
    let expected = Expected::of(entry, past, schedule)?;
    let length = expected.length(schedule);
    Some(match expected {
        Expected::Measured(writing, _) => {
            // A drive that is a little faster this time gets the next larger file.
            let faster = Speed::new(writing.bytes_per_second().saturating_mul(5) / 4);
            let bytes = schedule
                .clone()
                .settle(faster.unwrap_or(writing))
                .writes_at_most();
            (Length::About(half_minutes(middle(length))), bytes)
        }
        Expected::Between {
            is_from_connection, ..
        } => {
            let shortest = (length.0.as_secs() / 60).max(1);
            let longest = length.1.as_secs().div_ceil(60).max(shortest + 1);
            let length = if is_from_connection {
                Length::FromConnection(shortest, longest)
            } else {
                Length::Between(shortest, longest)
            };
            (length, schedule.writes_at_most())
        }
    })
}

fn tag(entry: &PlaceEntry) -> Option<PlaceTag> {
    if entry.folder == Some(Reach::Indirect) {
        Some(PlaceTag::Indirect)
    } else if entry.storage.drive().is_none() {
        Some(PlaceTag::NotVerified)
    } else {
        None
    }
}

/// What is said of `entry` below the model of its drive: the path of the folder, the connection, the size of the drive,
/// the filesystem and what is free.
pub(crate) fn facts(entry: &PlaceEntry) -> Vec<String> {
    let mount = entry.place.as_ref().and_then(|place| place.mount.value());
    let mut facts = Vec::new();
    // Behind the service the path is one of its own, which tells nothing.
    if entry.folder == Some(Reach::Direct)
        && let Some(place) = &entry.place
    {
        facts.push(printable(&place.path));
    }
    if let Some(drive) = entry.storage.drive() {
        let connection = Connection::of(drive.transport, drive.link.value());
        facts.extend(words::connection(connection));
        facts.extend(
            drive
                .size
                .value()
                .map(|size| words::drive_size(&capacity(*size))),
        );
    }
    let Some(mount) = mount else {
        return facts;
    };
    if entry.folder != Some(Reach::Indirect) {
        let file_system = words::file_system(&mount.file_system);
        facts.push(if is_encrypted(&mount.behind) {
            words::encrypted(&file_system)
        } else {
            file_system
        });
    }
    if let Some(space) = mount.space.value() {
        facts.push(words::free(
            &capacity(space.available),
            &capacity(space.total),
        ));
    }
    facts
}

pub(crate) fn is_encrypted(behind: &Behind) -> bool {
    match behind {
        Behind::Drive { layers, .. } => layers.iter().any(|layer| match layer {
            Layer::Encrypted(_) => true,
            Layer::Partition(_) | Layer::LogicalVolume(_) | Layer::Mapped(_) => false,
        }),
        Behind::NotOneDrive(_) | Behind::Unknown(_) => false,
    }
}

fn hints(entry: &PlaceEntry) -> Vec<Note> {
    let mount = entry.place.as_ref().and_then(|place| place.mount.value());
    let of_storage = match &entry.storage {
        Storage::Drive(drive) => drive.hint.map(|hint| (Glyph::Plug, words::hint(hint))),
        Storage::Zfs => Some((Glyph::Question, words::pool_hint())),
        Storage::Network => Some((Glyph::Question, words::share_hint())),
        Storage::Image | Storage::Several | Storage::Virtual | Storage::Unknown => {
            Some((Glyph::Question, words::unknown_hint()))
        }
    };
    [
        of_storage,
        mount
            .filter(|mount| is_encrypted(&mount.behind))
            .map(|_| (Glyph::Lock, words::encryption_hint())),
        mount
            .filter(|mount| mount.file_system == "btrfs")
            .map(|_| (Glyph::FileSystem, words::btrfs_hint())),
        (entry.folder == Some(Reach::Indirect)).then(|| (Glyph::Indirect, words::indirect_hint())),
    ]
    .into_iter()
    .flatten()
    .map(|(glyph, text)| Note::plain(glyph, text))
    .collect()
}

fn earlier(ground: Ground<'_>, past: &Matching<'_>) -> Option<Earlier> {
    let Matching { runs: past, by } = past;
    let newest = past.first()?;
    let entry = ground.entry;
    let was_here = |run: &PastRun| entry.place.as_ref().is_some_and(|place| run.was_in(place));
    let drive = entry.drive_key();
    let places_of_drive = ground
        .entries
        .iter()
        .filter(|other| {
            drive.is_some()
                && other.place.is_some()
                && other.folder != Some(Reach::Indirect)
                && other.drive_key() == drive
        })
        .count();
    let is_by_drive = *by == By::Drive;
    let has_several = is_by_drive && places_of_drive > 1;
    let description = if past.iter().any(|run| was_here(run)) {
        let description = if !is_by_drive {
            words::in_this_place()
        } else if has_several {
            words::in_all_places()
        } else {
            words::on_this_drive()
        };
        // Without the marks nobody knows whether there is one.
        if ground.history.marks_trouble.is_some() || ground.history.has_baseline(entry) {
            description
        } else {
            words::without_baseline(&description, &entry.name)
        }
    } else {
        words::other_place(&newest.place_name(), &entry.name)
    };
    let rows = past
        .iter()
        .take(LISTED)
        .filter_map(|run| {
            let place = if has_several || !was_here(run) {
                Where::Said
            } else {
                Where::Known
            };
            Some(PastRow::of(ground.history.get(&run.id)?, place))
        })
        .collect();
    Some(Earlier {
        description,
        rows,
        more: (past.len() > LISTED).then(|| {
            if is_by_drive {
                words::all_results(past.len())
            } else {
                words::all_in_place(past.len())
            }
        }),
    })
}
