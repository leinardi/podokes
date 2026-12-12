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

//! Whether two runs may be compared, and what comes of it (docs/architecture.md, "Verification and analysis"). There is
//! no other place that says that one is faster than another.

use super::{Comparison, Summary, Verdict, compare};
use crate::{
    event::How,
    fio::Engine,
    record::Loaded,
    schedule::{Folder, Job},
    state::{Direction, ValueId},
    test::{Directions, FileSize, FileSizeSetting, Kind, Quick, Workload},
    verify::Trust,
};

/// How a run ended, as far as a comparison asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Finished,
    Stopped,
    Failed,
    AtLimit,
}

/// How a value was measured: the job and the engine of its repeats.
type Way = (Job, Engine);

/// A value with what a comparison has to know of it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measured {
    id: ValueId,
    summary: Summary,
    trust: Trust,
    /// `None` when the repeats were not all measured in one way.
    way: Option<Way>,
}

/// What a comparison has to know of a run. It is small, so that a history can keep it of every one.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparable {
    kind: Kind,
    is_damaged: bool,
    ending: Ending,
    /// The size of its test files, once it was settled.
    file_size: Option<FileSize>,
    /// The folder, where it is reached through a service of the system.
    indirect_folder: Option<String>,
    /// Those of the drive.
    values: Vec<Measured>,
}

/// Why two runs cannot be compared at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunReason {
    /// They are different kinds of test.
    Kinds,
    /// Part of a record is damaged.
    Damaged,
    /// One was stopped.
    Stopped,
    /// One failed.
    Failed,
    /// One ended at the limit that was set for it.
    AtLimit,
    /// Their test files had different sizes: the one of the reference, and the other one.
    FileSizes(FileSize, FileSize),
    /// They have different numbers of repeats.
    Repeats,
    /// One measured reading only.
    ReadingOnly,
    /// One went through a folder that is reached indirectly.
    OneIndirect,
    /// They went through different ones.
    OtherIndirect,
}

/// Why a value of two runs that can be compared cannot be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueReason {
    /// One of the two was not measured.
    NotMeasured,
    /// One did not come from the drive.
    NotFromDrive,
    /// One has fewer repeats than this, which the reference was to have.
    FewerRepeats(u8),
    /// The jobs or the engines were different.
    OtherWay,
}

/// A value of two runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComparedValue {
    /// Which one.
    pub id: ValueId,
    /// What comes of it, or why nothing does.
    pub outcome: Result<Comparison, ValueReason>,
}

/// How many values of two runs have which outcome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tally {
    /// The other run is faster.
    pub faster: usize,
    /// It is slower.
    pub slower: usize,
    /// There is no meaningful difference.
    pub same: usize,
    /// They cannot be compared.
    pub not_comparable: usize,
}

impl Tally {
    /// Of `values`.
    #[must_use]
    pub fn of(values: &[ComparedValue]) -> Self {
        let mut tally = Self::default();
        for value in values {
            let count = match value.outcome {
                Ok(comparison) => match comparison.verdict {
                    Verdict::Faster => &mut tally.faster,
                    Verdict::Slower => &mut tally.slower,
                    Verdict::NoMeaningfulDifference => &mut tally.same,
                },
                Err(_) => &mut tally.not_comparable,
            };
            *count += 1;
        }
        tally
    }

    /// How many values there are.
    #[must_use]
    pub const fn all(self) -> usize {
        self.faster + self.slower + self.same + self.not_comparable
    }
}

impl Comparable {
    /// Of the record `loaded`.
    #[must_use]
    pub fn of(loaded: &Loaded) -> Self {
        let state = &loaded.state;
        let values = state.values.iter().filter_map(|value| {
            let first = value.repeats.first()?;
            let way = (first.job, first.engine);
            let is_one_way = value
                .repeats
                .iter()
                .all(|repeat| (repeat.job, repeat.engine) == way);
            Some(Measured {
                id: value.id,
                summary: value.summary()?,
                trust: value.trust()?,
                way: is_one_way.then_some(way),
            })
        });
        let place = &loaded.info.place;
        Self {
            kind: loaded.info.test.kind,
            is_damaged: loaded.is_damaged,
            ending: match state.end.as_ref().map(|end| &end.how) {
                Some(How::Finished) => Ending::Finished,
                Some(How::Stopped) => Ending::Stopped,
                Some(How::LimitReached) => Ending::AtLimit,
                Some(How::Failed(_)) | None => Ending::Failed,
            },
            file_size: state.file_size.or(match loaded.info.test.kind {
                Kind::Quick(Quick {
                    file_size: FileSizeSetting::Fixed(size),
                    ..
                }) => Some(size),
                Kind::Quick(_) | Kind::BlockSizes | Kind::SustainedWrite(_) => None,
            }),
            indirect_folder: place.is_indirect().then(|| place.path.clone()),
            values: values
                .filter(|value| value.id.folder == Folder::Drive)
                .collect(),
        }
    }

    fn value(&self, id: ValueId) -> Option<&Measured> {
        self.values.iter().find(|value| value.id == id)
    }

    /// Compares each value of `other` with that of this run, the reference, in the order of the table of results. A
    /// value that neither of them measured is left out. Block sizes and sustained writes have no verdicts, and so
    /// no values here.
    ///
    /// # Errors
    ///
    /// The runs cannot be compared at all: the first reason that holds.
    pub fn compare(&self, other: &Self) -> Result<Vec<ComparedValue>, RunReason> {
        let has = |ending| self.ending == ending || other.ending == ending;
        if std::mem::discriminant(&self.kind) != std::mem::discriminant(&other.kind) {
            return Err(RunReason::Kinds);
        }
        if self.is_damaged || other.is_damaged {
            return Err(RunReason::Damaged);
        }
        for (ending, reason) in [
            (Ending::Stopped, RunReason::Stopped),
            (Ending::Failed, RunReason::Failed),
            (Ending::AtLimit, RunReason::AtLimit),
        ] {
            if has(ending) {
                return Err(reason);
            }
        }
        let quick = match (self.kind, other.kind) {
            (Kind::Quick(own), Kind::Quick(others)) => Some((own, others)),
            _ => None,
        };
        if let Some((own, others)) = quick {
            if let (Some(own), Some(others)) = (self.file_size, other.file_size)
                && own != others
            {
                return Err(RunReason::FileSizes(own, others));
            }
            if own.rounds != others.rounds {
                return Err(RunReason::Repeats);
            }
            if own.directions != others.directions {
                return Err(RunReason::ReadingOnly);
            }
        }
        if let Some(reason) = self.other_folder(other) {
            return Err(reason);
        }
        Ok(quick.map_or_else(Vec::new, |(own, _)| self.compare_values(other, own)))
    }

    /// Whether `other` went to its drive another way than this run, and why: one through a folder that is reached
    /// indirectly measured that way too, so the curves of the two are not drawn over each other either.
    #[must_use]
    pub fn other_folder(&self, other: &Self) -> Option<RunReason> {
        match (&self.indirect_folder, &other.indirect_folder) {
            (None, None) => None,
            (Some(own), Some(others)) if own == others => None,
            (Some(_), Some(_)) => Some(RunReason::OtherIndirect),
            (Some(_), None) | (None, Some(_)) => Some(RunReason::OneIndirect),
        }
    }

    fn compare_values(&self, other: &Self, quick: Quick) -> Vec<ComparedValue> {
        let directions: &[Direction] = match quick.directions {
            Directions::ReadingAndWriting => &[Direction::Reading, Direction::Writing],
            Directions::ReadingOnly => &[Direction::Reading],
        };
        let ids = Workload::ALL.into_iter().flat_map(|workload| {
            directions.iter().map(move |direction| ValueId {
                folder: Folder::Drive,
                shape: workload.shape(),
                direction: *direction,
            })
        });
        ids.filter_map(|id| {
            let outcome = match (self.value(id), other.value(id)) {
                (None, None) => return None,
                (Some(own), Some(others)) => compare_value(own, others, quick.rounds.count()),
                (Some(_), None) | (None, Some(_)) => Err(ValueReason::NotMeasured),
            };
            Some(ComparedValue { id, outcome })
        })
        .collect()
    }
}

fn compare_value(own: &Measured, others: &Measured, rounds: u8) -> Result<Comparison, ValueReason> {
    let both = [own, others];
    if both.iter().any(|value| value.trust == Trust::NotFromDrive) {
        return Err(ValueReason::NotFromDrive);
    }
    if both
        .iter()
        .any(|value| value.summary.repeats < usize::from(rounds))
    {
        return Err(ValueReason::FewerRepeats(rounds));
    }
    if own.way.is_none() || own.way != others.way {
        return Err(ValueReason::OtherWay);
    }
    Ok(compare(&own.summary, &others.summary))
}
