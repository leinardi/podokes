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

use std::time::Duration;

use bench::{
    estimate::Speeds,
    event::{Failure, How},
    file::RunId,
    files::CappedReadError,
    record::{DriveInfo, LoadError, Loaded, PlaceInfo, Runs, Status, known_identity_key},
    speed::Speed,
    state::{Direction, Finding, FullSpeeds, Results},
    test::{FileSize, FileSizeSetting, Kind, Test},
    verify::Trust,
};
use machine::{
    drives::{Drive, DriveId, IdentityKey},
    places::{Place, PlaceIdentity},
};

use crate::{
    paths::Paths,
    place_entry::{PlaceEntry, name_of},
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
        })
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
        let how = match &self.ending {
            Ending::Finished => How::Finished,
            Ending::Stopped => How::Stopped,
            Ending::AtLimit => How::LimitReached,
            Ending::Failed(failure) => How::Failed(failure.clone()),
        };
        self.results.finding(&how, self.is_damaged)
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

impl Matching<'_> {
    /// Whether they were in more than one place.
    pub(crate) fn has_several_places(&self) -> bool {
        let place = |run: &PastRun| (run.place.identity.clone(), run.place.is_own_storage);
        let mut pairs = self.runs.iter().zip(self.runs.iter().skip(1));
        pairs.any(|(run, next)| place(run) != place(next))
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
    runs: Vec<PastRun>,
    pub(crate) unreadable: Unreadable,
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
    /// Reads the records of `paths`. What cannot be read is only counted.
    pub(crate) fn read(paths: &Paths) -> Self {
        let entries = Runs::new(&paths.data).list().unwrap_or_else(|error| {
            tracing::warn!("The history cannot be read: {error}");
            Vec::new()
        });
        let key = known_identity_key(&paths.data).unwrap_or_else(|error| {
            tracing::warn!("The drives of the history cannot be told: {error}");
            None
        });
        let mut unreadable = Unreadable::default();
        let mut runs: Vec<PastRun> = entries
            .into_iter()
            .filter_map(|entry| match entry.loaded {
                Ok(loaded) => PastRun::of(loaded),
                Err(error) => {
                    tracing::warn!("The record {} cannot be read: {error}", entry.id);
                    unreadable.count(&error);
                    None
                }
            })
            .collect();
        // Those of one moment have an order too, so that two readings give the same.
        runs.sort_by(|one, other| {
            let by_time = other.started_ms.cmp(&one.started_ms);
            by_time.then_with(|| other.id.as_str().cmp(one.id.as_str()))
        });
        Self {
            runs,
            unreadable,
            key,
        }
    }

    /// How many tests have ended: those that were stopped, that failed or that died count too.
    pub(crate) const fn count(&self) -> usize {
        self.runs.len()
    }

    /// The newest quick test.
    pub(crate) fn newest_quick(&self) -> Option<&PastRun> {
        let mut runs = self.runs.iter();
        runs.find(|run| matches!(run.test.kind, Kind::Quick(_)))
    }

    /// The tests on the drive of `entry`, in any of its places. Where the drive is not known, or does not
    /// tell itself from another of its model, those in this place.
    pub(crate) fn of(&self, entry: &PlaceEntry) -> Matching<'_> {
        let drive = entry.storage.drive().and_then(|drive| self.id(drive));
        let runs = self
            .runs
            .iter()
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

    /// All tests by what they are the tests of: those of the drives and places of `entries` in their order, then
    /// the others, the one with the newest test first.
    pub(crate) fn groups(&self, entries: &[PlaceEntry]) -> Vec<Matching<'_>> {
        let mut groups: Vec<Matching<'_>> = Vec::new();
        for run in &self.runs {
            let of_what = run.of_what();
            let its_group = groups.iter_mut().find(|group| {
                let mut runs = group.runs.iter();
                runs.next().is_some_and(|first| first.of_what() == of_what)
            });
            match its_group {
                Some(group) => group.runs.push(run),
                None => groups.push(Matching {
                    runs: vec![run],
                    by: match of_what {
                        OfWhat::Drive(_) => By::Drive,
                        OfWhat::Place { .. } => By::Place,
                    },
                }),
            }
        }
        let drives: Vec<Option<DriveId>> = entries
            .iter()
            .map(|entry| entry.storage.drive().and_then(|drive| self.id(drive)))
            .collect();
        groups.sort_by_key(|group| {
            let first = group.runs.first();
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
