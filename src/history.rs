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

//! The tests of the past, read for the window. [`History::read`] reads files, so it is called off the main
//! thread; the rest is what the pages ask of it.

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use bench::{
    analysis::{Comparable, Course},
    estimate::Speeds,
    event::{Failure, How},
    file::RunId,
    files::CappedReadError,
    record::{
        DriveInfo, ListError, LoadError, Loaded, MarkedKind, MarkedPlace, Marks, MarksError,
        PlaceInfo, Runs, Scanned, Stamp, Status, folder_of, known_identity_key,
    },
    speed::Speed,
    state::{Direction, Finding, FullSpeeds, Results},
    test::{FileSize, FileSizeSetting, Kind, Test, Workloads},
    verify::Trust,
};
use machine::{
    drives::{Drive, DriveId, IdentityKey},
    places::{Place, PlaceIdentity},
};

use crate::{
    paths::Paths,
    place_entry::{PlaceEntry, name_of},
    subject::model_of,
    words::place::{self, line},
    write_result::WriteFacts,
};

/// How a test of the past ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Ending {
    Finished,
    Stopped,
    /// It ended at the limit that was set for it.
    AtLimit,
    Failed(Failure),
}

impl Ending {
    /// As a record says it.
    pub(crate) fn how(&self) -> How {
        match self {
            Self::Finished => How::Finished,
            Self::Stopped => How::Stopped,
            Self::AtLimit => How::LimitReached,
            Self::Failed(failure) => How::Failed(failure.clone()),
        }
    }
}

/// A test of the past.
#[derive(Clone, Debug)]
pub(crate) struct PastRun {
    /// What its record is called.
    pub(crate) id: RunId,
    /// When it started, in milliseconds since 1970.
    pub(crate) started_ms: u64,
    pub(crate) test: Test,
    pub(crate) place: PlaceInfo,
    /// The drive, if it was known.
    pub(crate) drive: Option<DriveInfo>,
    pub(crate) ending: Ending,
    /// Whether part of its record cannot be read any more.
    pub(crate) is_damaged: bool,
    pub(crate) results: Results,
    /// The numbers of a sustained write that the sentence on it has.
    pub(crate) write: WriteFacts,
    /// The size of its test file, if it was an automatic one.
    pub(crate) file_size: Option<FileSize>,
    /// How fast the drive was written, for the estimate of the next test.
    speeds: Option<(Speed, Speeds)>,
    /// What a comparison has to know of it.
    pub(crate) comparable: Comparable,
}

impl PastRun {
    /// The run of a record, unless it still goes on.
    pub(crate) fn of(loaded: Loaded) -> Option<Self> {
        let ending = match (loaded.status, loaded.state.end.as_ref().map(|end| &end.how)) {
            (Status::Live, _) => return None,
            (Status::Died, _) | (Status::Ended, None) => Ending::Failed(Failure::Closed),
            (Status::Ended, Some(How::Finished)) => Ending::Finished,
            (Status::Ended, Some(How::Stopped)) => Ending::Stopped,
            (Status::Ended, Some(How::LimitReached)) => Ending::AtLimit,
            (Status::Ended, Some(How::Failed(failure))) => Ending::Failed(failure.clone()),
        };
        let comparable = Comparable::of(&loaded);
        let speeds = loaded.state.writing.map(|writing| {
            let mut speeds = Speeds::new(writing);
            for value in &loaded.state.values {
                if value.id.direction == Direction::Writing
                    && let Some(repeat) = value.repeats.first()
                    && let Some(speed) = value
                        .summary()
                        .and_then(|summary| Speed::new(summary.median))
                {
                    let mut times: Vec<Duration> = value
                        .repeats
                        .iter()
                        .filter_map(|repeat| Some(repeat.counted.as_ref().ok()?.elapsed))
                        .collect();
                    times.sort_unstable();
                    speeds.saw(&repeat.job, speed, times.get(times.len() / 2).copied());
                }
            }
            (writing, speeds)
        });
        Some(Self {
            id: loaded.info.id,
            started_ms: loaded.info.started_unix_ms,
            test: loaded.info.test,
            place: loaded.info.place,
            drive: loaded.info.drive,
            ending,
            is_damaged: loaded.is_damaged,
            results: loaded.results,
            write: WriteFacts::of(&loaded.state),
            file_size: loaded.state.file_size,
            speeds,
            comparable,
        })
    }

    /// Whether it has measured everything that it was to, and its record is whole.
    pub(crate) fn is_complete(&self) -> bool {
        self.ending == Ending::Finished && !self.is_damaged
    }

    /// Whether others can be compared with it: it is complete, no value is from memory, a quick test has every
    /// workload, and a sustained write says whether the speed fell.
    pub(crate) fn can_be_baseline(&self) -> bool {
        let has_all = match self.test.kind {
            Kind::Quick(quick) => quick.workloads == Workloads::All,
            Kind::BlockSizes => true,
            Kind::SustainedWrite(_) => self.finding().is_some_and(|finding| {
                matches!(finding.course, Course::Dropped(_) | Course::NoDrop)
            }),
        };
        has_all && self.is_complete() && !self.has_values_from_memory()
    }

    /// Where it counts as a baseline.
    fn marked_place(&self) -> MarkedPlace {
        MarkedPlace::from(&self.place)
    }

    /// Whether it was in `place` itself.
    pub(crate) fn was_in(&self, place: &Place) -> bool {
        place.mount.value().is_some_and(|mount| {
            self.place.identity == mount.identity
                && self.place.is_own_storage == place.is_own_storage
                // Every folder that the portal shows is on one mount.
                && (self.place.path == place.path || !self.is_through_portal())
        })
    }

    /// The one of `entries` that is its place: the same folder of the same filesystem, which may be mounted elsewhere
    /// now. Where the record does not know that folder, only the same path is taken for it.
    pub(crate) fn place_now<'entries>(
        &self,
        entries: &'entries [PlaceEntry],
    ) -> Option<&'entries PlaceEntry> {
        let has_path = |place: &Place| place.path == self.place.path;
        let is_it = |entry: &&PlaceEntry| {
            entry.place.as_ref().is_some_and(|place| {
                let folder = place
                    .mount
                    .value()
                    .and_then(|mount| folder_of(place, mount));
                self.was_in(place)
                    && match (&self.place.folder, folder) {
                        (Some(then), Some(now)) => *then == now,
                        (None, _) | (_, None) => has_path(place),
                    }
            })
        };
        let there = || entries.iter().filter(is_it);
        there()
            .find(|entry| entry.place.as_ref().is_some_and(has_path))
            .or_else(|| there().next())
    }

    /// What it is a test of.
    pub(crate) fn of_what(&self) -> OfWhat {
        self.known_drive().cloned().map_or_else(
            || OfWhat::Place {
                identity: self.place.identity.clone(),
                is_own_storage: self.place.is_own_storage,
                folder: self.is_through_portal().then(|| self.place.path.clone()),
            },
            OfWhat::Drive,
        )
    }

    /// Its drive, if the record tells it from another of its model.
    fn known_drive(&self) -> Option<&DriveId> {
        let id = &self.drive.as_ref()?.id;
        id.serial_hash.is_some().then_some(id)
    }

    /// The name of its place.
    pub(crate) fn place_name(&self) -> String {
        name_of(
            self.place.is_own_storage,
            self.place.label.as_deref(),
            &self.place.path,
        )
    }

    /// Whether it was in a folder that is reached through a service of the system.
    pub(crate) fn is_through_portal(&self) -> bool {
        self.place.is_indirect()
    }

    /// Whether values of it did not come from the drive.
    pub(crate) fn has_values_from_memory(&self) -> bool {
        self.results
            .values
            .iter()
            .any(|value| value.trust == Trust::NotFromDrive)
    }

    /// What it found of block sizes, if it is a test of them and that can be said.
    pub(crate) fn full_speeds(&self) -> Option<FullSpeeds> {
        let has_finished = self.ending == Ending::Finished;
        has_finished
            .then(|| self.results.full_speeds(&How::Finished, self.is_damaged))
            .flatten()
    }

    /// What it found, if it is a sustained write and that can be said.
    pub(crate) fn finding(&self) -> Option<Finding> {
        self.results.finding(&self.ending.how(), self.is_damaged)
    }

    /// The size of its test files, once it was settled.
    pub(crate) fn test_file(&self) -> Option<FileSize> {
        self.file_size.or(match self.test.kind {
            Kind::Quick(quick) => match quick.file_size {
                FileSizeSetting::Fixed(size) => Some(size),
                FileSizeSetting::Automatic => None,
            },
            Kind::BlockSizes | Kind::SustainedWrite(_) => None,
        })
    }
}

/// What the tests of a group of the history are tests of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OfWhat {
    /// A drive that is told from every other one.
    Drive(DriveId),
    /// A place, whose drive is not known.
    Place {
        identity: PlaceIdentity,
        is_own_storage: bool,
        /// Every folder that the portal shows is on one mount.
        folder: Option<String>,
    },
}

impl OfWhat {
    /// By what its tests are told from others.
    pub(crate) const fn by(&self) -> By {
        match self {
            Self::Drive(_) => By::Drive,
            Self::Place { .. } => By::Place,
        }
    }
}

/// By what the tests of the past are those of a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    /// The drive, in all its places.
    Drive,
    /// The place alone.
    Place,
}

/// The tests of the past that count for a place, the newest first.
#[derive(Clone, Debug)]
pub(crate) struct Matching<'history> {
    pub(crate) runs: Vec<&'history PastRun>,
    pub(crate) by: By,
}

/// The tests on a drive, or in a place whose drive is not known, the newest first. There is at least one.
#[derive(Clone, Debug)]
pub(crate) struct Group<'history> {
    pub(crate) of_what: &'history OfWhat,
    pub(crate) runs: Vec<&'history Past>,
}

impl Group<'_> {
    /// Whether they were in more than one place.
    pub(crate) fn has_several_places(&self) -> bool {
        let place = |past: &Past| {
            let place = &past.run.place;
            (place.identity.clone(), place.is_own_storage)
        };
        let Some(first) = self.runs.first().map(|past| place(past)) else {
            return false;
        };
        self.runs.iter().any(|past| place(past) != first)
    }
}

/// A test of the history with what its row says. That is made where the records are read, since there can be
/// thousands.
#[derive(Clone, Debug)]
pub(crate) struct Past {
    pub(crate) run: Arc<PastRun>,
    pub(crate) of_what: OfWhat,
    /// Its kind and when it was.
    pub(crate) title: String,
    /// What it showed, in a few words.
    pub(crate) result: String,
    pub(crate) place: String,
    pub(crate) note: Option<String>,
    /// Whether it is the baseline of its place.
    pub(crate) is_baseline: bool,
    /// What a search looks at, in lower case.
    searched: String,
    stamp: Stamp,
}

impl Past {
    fn of(run: Arc<PastRun>, stamp: Stamp, marks: Option<&Marks>, now_ms: u64) -> Self {
        let note = marks
            .and_then(|marks| marks.note(&run.id))
            .map(str::to_owned);
        let place = run.place_name();
        let kind = place::kind(run.test.kind);
        let when = place::when(run.started_ms, now_ms);
        let model = model_of(&run.place, run.drive.as_ref());
        let searched = [
            note.as_deref().unwrap_or_default(),
            &model,
            &place,
            &kind,
            &when,
            // Today's say "Today", but have a date in their dialog and in what is shared.
            &place::day(run.started_ms),
        ]
        .join(" ")
        .to_lowercase();
        Self {
            of_what: run.of_what(),
            title: line(&[kind, when]),
            result: place::main_result(&run),
            place,
            is_baseline: marks.is_some_and(|marks| marks.is_baseline(&run.id)),
            note,
            searched,
            stamp,
            run,
        }
    }

    /// Whether `text`, which is in lower case, is in what is said of it.
    pub(crate) fn has(&self, text: &str) -> bool {
        self.searched.contains(text)
    }
}

/// Why there are no notes and baselines, though there is a file with them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MarksTrouble {
    Damaged,
    TooLarge,
    /// The system does not let it be read, and says why.
    NotReadable(String),
    /// A newer Podokes wrote it.
    Newer,
}

impl From<MarksError> for MarksTrouble {
    fn from(error: MarksError) -> Self {
        match error {
            MarksError::Newer(_) => Self::Newer,
            MarksError::Read(CappedReadError::Io(error)) => Self::NotReadable(error.to_string()),
            MarksError::Read(CappedReadError::TooLarge(_)) => Self::TooLarge,
            MarksError::NotUnderstood(_) => Self::Damaged,
        }
    }
}

/// How many records are there that nothing is known of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Unreadable {
    /// Those that a newer Podokes wrote.
    pub(crate) newer: usize,
    /// Those that are damaged beyond reading.
    pub(crate) damaged: usize,
}

impl Unreadable {
    fn count(&mut self, error: &LoadError) {
        match error {
            LoadError::Newer(_) => self.newer += 1,
            // The test died before it had described itself, or is about to.
            LoadError::Read(CappedReadError::Io(error))
                if error.kind() == std::io::ErrorKind::NotFound => {}
            // It was deleted meanwhile.
            LoadError::NotFound => {}
            LoadError::Read(_)
            | LoadError::NotUnderstood(_)
            | LoadError::AnotherRun
            | LoadError::Clearing(_) => {
                self.damaged += 1;
            }
        }
    }
}

/// The tests of the past, the newest first.
#[derive(Debug, Default)]
pub(crate) struct History {
    runs: Vec<Past>,
    pub(crate) unreadable: Unreadable,
    /// Why the notes and the baselines are not known, when they cannot be read.
    pub(crate) marks_trouble: Option<MarksTrouble>,
    /// Whether each baseline is known, so that what is none can be deleted for its age.
    pub(crate) knows_every_baseline: bool,
    /// Why no test is known, when a "Clear History" goes on and what it removes cannot be told.
    pub(crate) clearing_trouble: Option<String>,
    /// When it was read, in milliseconds since 1970.
    read_ms: u64,
    /// What the records know the drives by.
    key: Option<IdentityKey>,
}

/// Reads the record of the test `id` in `paths`. None when that cannot be done any more.
pub(crate) fn load(paths: &Paths, id: &RunId) -> Option<Loaded> {
    match Runs::new(&paths.data).load(id) {
        Ok(loaded) => Some(loaded),
        Err(error) => {
            tracing::warn!("The record {id} cannot be read: {error}");
            None
        }
    }
}

impl History {
    /// Reads the records of `paths` at `now_ms`. Those that `before` has are kept, unless their files have
    /// changed. What cannot be read is only counted.
    pub(crate) fn read(paths: &Paths, before: &Self, now_ms: u64) -> Self {
        let known: BTreeMap<&RunId, &Past> = before
            .runs
            .iter()
            .map(|past| (&past.run.id, past))
            .collect();
        let is_known =
            |id: &RunId, stamp: &Stamp| known.get(id).is_some_and(|past| past.stamp == *stamp);
        let mut clearing_trouble = None;
        let scanned = Runs::new(&paths.data)
            .scan(is_known)
            .unwrap_or_else(|error| {
                tracing::warn!("The history cannot be read: {error}");
                if let ListError::Clearing(error) = error {
                    clearing_trouble = Some(error.to_string());
                }
                Vec::new()
            });
        let mut marks_trouble = None;
        let marks = Marks::read(&paths.data).unwrap_or_else(|error| {
            tracing::warn!("The history has no notes and baselines: {error}");
            marks_trouble = Some(error.into());
            None
        });
        let key = known_identity_key(&paths.data).unwrap_or_else(|error| {
            tracing::warn!("The drives of the history cannot be told: {error}");
            None
        });
        let mut unreadable = Unreadable::default();
        let mut runs: Vec<Past> = scanned
            .into_iter()
            .filter_map(|Scanned { id, stamp, loaded }| {
                let run = match loaded {
                    None => Arc::clone(&known.get(&id)?.run),
                    Some(Ok(loaded)) => Arc::new(PastRun::of(loaded)?),
                    Some(Err(error)) => {
                        tracing::warn!("The record {id} cannot be read: {error}");
                        unreadable.count(&error);
                        return None;
                    }
                };
                Some(Past::of(run, stamp, marks.as_ref(), now_ms))
            })
            .collect();
        // Those of one moment have an order too, so that two readings give the same.
        runs.sort_by(|one, other| {
            let (one, other) = (&one.run, &other.run);
            let by_time = other.started_ms.cmp(&one.started_ms);
            by_time.then_with(|| other.id.as_str().cmp(one.id.as_str()))
        });
        Self {
            // Without a result there is no baseline either.
            knows_every_baseline: marks_trouble.is_none()
                && marks
                    .as_ref()
                    .map_or(runs.is_empty(), Marks::knows_every_baseline),
            runs,
            unreadable,
            marks_trouble,
            clearing_trouble,
            read_ms: now_ms,
            key,
        }
    }

    /// The records of `paths`, read for the first time.
    #[cfg(test)]
    pub(crate) fn first(paths: &Paths, now_ms: u64) -> Self {
        Self::read(paths, &Self::default(), now_ms)
    }

    /// Whether it still says of a test at `now_ms` rightly that it was today.
    pub(crate) fn is_of_today(&self, now_ms: u64) -> bool {
        self.runs.is_empty() || place::is_same_day(self.read_ms, now_ms)
    }

    /// The tests, the newest first.
    pub(crate) fn runs(&self) -> &[Past] {
        &self.runs
    }

    /// The baseline of the place of `run` for tests of its kind.
    pub(crate) fn baseline_of(&self, run: &PastRun) -> Option<&Past> {
        let (place, kind) = (run.marked_place(), MarkedKind::from(run.test.kind));
        self.runs.iter().find(|past| {
            past.is_baseline
                && MarkedKind::from(past.run.test.kind) == kind
                && past.run.marked_place() == place
        })
    }

    /// Whether `entry` has a baseline, for any kind of test.
    pub(crate) fn has_baseline(&self, entry: &PlaceEntry) -> bool {
        self.runs.iter().any(|past| {
            past.is_baseline
                && entry
                    .place
                    .as_ref()
                    .is_some_and(|place| past.run.was_in(place))
        })
    }

    /// The test `id`.
    pub(crate) fn get(&self, id: &RunId) -> Option<&Past> {
        self.runs.iter().find(|past| past.run.id == *id)
    }

    /// How many tests have ended: those that were stopped, that failed or that died count too.
    pub(crate) const fn count(&self) -> usize {
        self.runs.len()
    }

    /// The newest quick test.
    pub(crate) fn newest_quick(&self) -> Option<&PastRun> {
        let mut runs = self.runs.iter().map(|past| &*past.run);
        runs.find(|run| matches!(run.test.kind, Kind::Quick(_)))
    }

    /// The tests on the drive of `entry`, in any of its places. Where the drive is not known, or does not
    /// tell itself from another of its model, those in this place.
    pub(crate) fn of(&self, entry: &PlaceEntry) -> Matching<'_> {
        let drive = entry.storage.drive().and_then(|drive| self.id(drive));
        let runs = self
            .runs
            .iter()
            .map(|past| &*past.run)
            .filter(|run| {
                drive.is_some() && run.known_drive() == drive.as_ref()
                    || entry.place.as_ref().is_some_and(|place| run.was_in(place))
            })
            .collect();
        Matching {
            runs,
            by: if drive.is_some() {
                By::Drive
            } else {
                By::Place
            },
        }
    }

    /// What the tests on the drive of `entry` are of: that drive, if one was on it, and otherwise what the newest
    /// test in this place was on.
    pub(crate) fn of_what(&self, entry: &PlaceEntry) -> Option<OfWhat> {
        let drive = entry.storage.drive().and_then(|drive| self.id(drive));
        let own = drive.map(OfWhat::Drive);
        let has_own = self
            .runs
            .iter()
            .any(|past| Some(&past.of_what) == own.as_ref());
        if has_own {
            return own;
        }
        self.of(entry).runs.first().map(|run| run.of_what())
    }

    /// All tests by what they are the tests of: those of the drives and places of `entries` in their order, then
    /// the others, the one with the newest test first.
    pub(crate) fn groups(&self, entries: &[PlaceEntry]) -> Vec<Group<'_>> {
        let mut groups: Vec<Group<'_>> = Vec::new();
        for past in &self.runs {
            let mut known = groups.iter_mut();
            match known.find(|group| *group.of_what == past.of_what) {
                Some(group) => group.runs.push(past),
                None => groups.push(Group {
                    of_what: &past.of_what,
                    runs: vec![past],
                }),
            }
        }
        let drives: Vec<Option<DriveId>> = entries
            .iter()
            .map(|entry| entry.storage.drive().and_then(|drive| self.id(drive)))
            .collect();
        groups.sort_by_key(|group| {
            let first = group.runs.first().map(|past| &past.run);
            entries
                .iter()
                .zip(&drives)
                .position(|(entry, drive)| {
                    first.is_some_and(|first| match first.known_drive() {
                        Some(known) => drive.as_ref() == Some(known),
                        None => entry
                            .place
                            .as_ref()
                            .is_some_and(|place| first.was_in(place)),
                    })
                })
                .unwrap_or(usize::MAX)
        });
        groups
    }

    /// What the records call `drive`, if that is it alone.
    fn id(&self, drive: &Drive) -> Option<DriveId> {
        let id = drive.id(self.key.as_ref()?);
        id.serial_hash.is_some().then_some(id)
    }
}

/// The mean speed of the newest sustained write of `runs` that has finished, whose record is whole and whose
/// value is not from memory.
pub(crate) fn written_at(runs: &[&PastRun]) -> Option<Speed> {
    let run = runs.iter().find(|run| {
        matches!(run.test.kind, Kind::SustainedWrite(_))
            && run.ending == Ending::Finished
            && !run.is_damaged
            && !run.has_values_from_memory()
            && !run.results.values.is_empty()
    })?;
    Speed::new(run.results.values.first()?.summary.median)
}

/// How fast the drive was written in the newest of `runs` that is finished and of the kind of `test`: a
/// test file, and everything.
pub(crate) fn speeds<'run>(runs: &[&'run PastRun], test: Test) -> Option<&'run (Speed, Speeds)> {
    runs.iter()
        .find(|run| {
            run.ending == Ending::Finished
                && std::mem::discriminant(&run.test.kind) == std::mem::discriminant(&test.kind)
        })
        .and_then(|run| run.speeds.as_ref())
}
