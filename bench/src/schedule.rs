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

//! What a test does in a place, step by step, as a pure function of the test and the facts of the
//! place (docs/architecture.md, "Tests and schedules").

use std::time::Duration;

use serde::{Deserialize, Serialize};

use machine::{
    Root, counters,
    drives::{Behind, Drive},
    places::{MountedAt, Obstacle, Place},
};

use crate::{
    estimate::{Estimate, Speeds, estimate},
    limit::{Budget, RunLimit},
    speed::Speed,
    test::{
        Access, Amount, Directions, FileSize, FileSizeSetting, KIB, Kind, MIB, Quick, Shape,
        SustainedWrite, Test, Workload,
    },
};

/// The warm-up before a read of the quick test counts.
const QUICK_WARM_UP: Duration = Duration::from_secs(1);
/// How long a read of the quick test counts.
const QUICK_READ_TIME: Duration = Duration::from_secs(3);
/// The longest a write of the quick test takes.
const QUICK_WRITE_TIME: Duration = Duration::from_secs(5);

/// How often every block size is measured.
pub const BLOCK_SIZE_ROUNDS: u8 = 3;
/// How long a read, and at most a write, of one block size takes.
const BLOCK_SIZE_TIME: Duration = Duration::from_secs(2);
/// How much is written with one block size, unless the time runs out first.
const BLOCK_SIZE_AMOUNT: u64 = 128 * MIB;
/// How many requests wait at once in the block-size test, as in spike 4.
pub const BLOCK_SIZE_DEPTH: u8 = 8;

/// The largest file of a FAT filesystem in whole MiB: 4 GiB less one byte.
const FAT_LARGEST_FILE: u64 = 4095 * MIB;

/// The oldest fio the tests run with: the oldest one tested (spike 2).
pub const OLDEST_FIO: FioVersion = FioVersion {
    major: 3,
    minor: 41,
};

/// The 13 block sizes, from 4 KiB to 16 MiB.
#[must_use]
pub fn block_sizes() -> [u64; 13] {
    std::array::from_fn(|doublings| (4 * KIB) << doublings)
}

/// A version of fio.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FioVersion {
    /// The number before the point.
    pub major: u32,
    /// The number after it.
    pub minor: u32,
}

/// What a schedule has to know of a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlaceFacts {
    /// The type of the filesystem, as the kernel names it.
    pub file_system: String,
    /// The size of the filesystem.
    pub total_bytes: u64,
    /// What this user can still write there.
    pub free_bytes: u64,
    /// The size of the drive behind it, if it is known.
    pub drive_bytes: Option<u64>,
    /// Why no test can run there, whatever the test.
    pub obstacle: Option<Obstacle>,
    /// Whether the drive's counters can be read.
    pub counters: DriveCounters,
}

/// Whether the counters of the drive behind a place can be read. That a drive is known does not mean
/// it, so it is tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DriveCounters {
    /// They were read.
    Readable,
    /// They were not, or there is no single drive behind the place.
    Unreadable,
}

impl DriveCounters {
    /// Tries to read those of the drive behind `place`, on the computer `root`.
    #[must_use]
    pub fn try_read(root: &Root, place: &Place) -> Self {
        let behind = place.mount.value().map(|mount| &mount.behind);
        if let Some(Behind::Drive { name, .. }) = behind
            && counters::read(root, name).value().is_some()
        {
            Self::Readable
        } else {
            Self::Unreadable
        }
    }
}

impl PlaceFacts {
    /// The facts of `place`, with `drives`, the drives of the computer, and whether the `counters` of
    /// its drive could be read; `None` when nothing is known of its mount. Of a place that does not
    /// tell its space, nothing counts as free.
    #[must_use]
    pub fn of(place: &Place, drives: &[Drive], counters: DriveCounters) -> Option<Self> {
        let mount = place.mount.value()?;
        let space = mount.space.value();
        Some(Self {
            file_system: mount.file_system.clone(),
            total_bytes: space.map_or(0, |space| space.total),
            free_bytes: space.map_or(0, |space| space.available),
            drive_bytes: drive_behind(mount, drives).and_then(|drive| drive.size.value().copied()),
            obstacle: mount.obstacle,
            counters,
        })
    }

    fn is_btrfs(&self) -> bool {
        self.file_system == "btrfs"
    }

    fn largest_file(&self) -> Option<u64> {
        self.is_fat().then_some(FAT_LARGEST_FILE)
    }

    fn is_fat(&self) -> bool {
        matches!(self.file_system.as_str(), "vfat" | "msdos")
    }

    /// What a test may put there: at least 10 % of the free space remains.
    fn usable_bytes(&self) -> u64 {
        share(self.free_bytes, 90)
    }
}

/// The drive of `drives` that `mount` is on.
pub(crate) fn drive_behind<'drives>(
    mount: &MountedAt,
    drives: &'drives [Drive],
) -> Option<&'drives Drive> {
    match &mount.behind {
        Behind::Drive { name, .. } => drives.iter().find(|drive| drive.name == *name),
        Behind::NotOneDrive(_) | Behind::Unknown(_) => None,
    }
}

/// `percent` of `bytes`, rounded down.
fn share(bytes: u64, percent: u8) -> u64 {
    // No more than `bytes`, for every percentage used here.
    u64::try_from(u128::from(bytes) * u128::from(percent) / 100).unwrap_or(u64::MAX)
}

/// The free space a place needs so that `bytes` leave 10 % of it.
#[must_use]
pub fn free_space_for(bytes: u64) -> u64 {
    u64::try_from((u128::from(bytes) * 10).div_ceil(9)).unwrap_or(u64::MAX)
}

/// Why a test cannot run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The place is read-only.
    #[error("the place is read-only")]
    ReadOnly,
    /// This user cannot write there.
    #[error("there is no permission to write in the place")]
    NoAccess,
    /// fio was not found.
    #[error("fio was not found")]
    FioMissing,
    /// fio is older than [`OLDEST_FIO`].
    #[error("fio {}.{} is too old", .0.major, .0.minor)]
    FioTooOld(FioVersion),
    /// The place has less free space than the test needs.
    #[error("{free} bytes are free and the test needs {needed}")]
    NotEnoughSpace {
        /// What is free.
        free: u64,
        /// What has to be free.
        needed: u64,
    },
    /// The filesystem takes no file as large as the test file.
    #[error("the filesystem takes no file larger than {largest} bytes")]
    FileTooLarge {
        /// The largest file it takes, in whole MiB.
        largest: u64,
    },
    /// The filesystem fills a file with zeros before it can be written in place. A sustained write
    /// would start on a drive that has just written all of it once.
    #[error("the filesystem would write the whole file once before the test")]
    FileFilledWithZeros,
    /// The drive's counters cannot be read, and the speed of a sustained write over time comes from them.
    #[error("the counters of the drive cannot be read")]
    NoCounters,
    /// The limit of the run is smaller than the test files of the first round.
    #[error("the limit of the run is less than the {needed} bytes of the first test files")]
    LimitTooSmall {
        /// The size of those files together.
        needed: u64,
    },
}

/// The folder a file is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Folder {
    /// The one whose results are the drive's: on Btrfs, the folder without copy-on-write.
    Drive,
    /// On Btrfs, the folder whose files are like the user's own, with copy-on-write.
    NormalFiles,
}

/// One step of a schedule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    /// The round it belongs to, from 1. The files of a round are removed before the next one starts.
    pub round: u8,
    /// What it does.
    pub action: Action,
}

/// What a step does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// The application writes a new test file with random data.
    WriteFile {
        /// Where.
        folder: Folder,
        /// Its size.
        bytes: u64,
    },
    /// The application makes a file of this size without writing data, for a job that fills it.
    ReserveFile {
        /// Where.
        folder: Folder,
        /// Its size.
        bytes: u64,
    },
    /// fio runs a job.
    Run(Job),
}

impl Action {
    /// The most it writes to the drive.
    #[must_use]
    pub const fn writes_at_most(self) -> u64 {
        match self {
            Self::WriteFile { bytes, .. } => bytes,
            Self::ReserveFile { .. } => 0,
            Self::Run(job) => match job.work {
                Work::Read { .. } => 0,
                Work::Write { amount, .. } => amount,
            },
        }
    }
}

/// One run of fio on the test file of a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    /// The folder of its file.
    pub folder: Folder,
    /// The shape of its requests.
    pub shape: Shape,
    /// The part of the file it uses, from the start: all of it.
    pub file_bytes: u64,
    /// What it does with the file, and when it ends.
    pub work: Work,
}

/// What a job does with its file, and when it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    /// It reads for a time.
    Read {
        /// The time before the measurement counts.
        warm_up: Duration,
        /// The time that counts.
        time: Duration,
    },
    /// It writes an amount, starting over when the file is smaller, unless the time runs out first.
    Write {
        /// How much.
        amount: u64,
        /// The longest it takes.
        at_most: Duration,
    },
}

/// The limits of a sustained write in a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SustainedLimit {
    /// The longest it writes.
    pub time: Duration,
    /// The most it writes, in whole blocks.
    pub bytes: u64,
    /// What made it that amount.
    pub bytes_from: AmountFrom,
}

/// What decides how much a sustained write may write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmountFrom {
    /// The setting.
    Setting,
    /// The free space, of which 10 % has to remain.
    FreeSpace,
    /// The limit of the whole run.
    RunLimit,
}

/// How the size of the test file was settled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScheduledSize {
    /// It is final.
    Settled(FileSize),
    /// The first file starts with it, and the speed of writing that file settles it
    /// ([`Schedule::settle`]).
    Provisional(FileSize),
}

impl ScheduledSize {
    /// The size the steps are made with.
    #[must_use]
    pub const fn size(self) -> FileSize {
        match self {
            Self::Settled(size) | Self::Provisional(size) => size,
        }
    }
}

/// What a test does in a place, step by step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schedule {
    test: Test,
    is_btrfs: bool,
    plan: Plan,
    steps: Vec<Step>,
}

/// What the steps are made from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Plan {
    Quick(Quick, ScheduledSize),
    BlockSizes(ScheduledSize),
    SustainedWrite(SustainedLimit),
}

impl Schedule {
    /// The schedule of `test` in a place, with the `fio` that was found, if one was.
    ///
    /// # Errors
    ///
    /// Why the test cannot run there.
    pub fn new(test: Test, place: &PlaceFacts, fio: Option<FioVersion>) -> Result<Self, Refusal> {
        match place.obstacle {
            Some(Obstacle::ReadOnly) => return Err(Refusal::ReadOnly),
            Some(Obstacle::NoAccess) => return Err(Refusal::NoAccess),
            None => {}
        }
        match fio {
            None => return Err(Refusal::FioMissing),
            Some(version) if version < OLDEST_FIO => return Err(Refusal::FioTooOld(version)),
            Some(_) => {}
        }
        let is_btrfs = place.is_btrfs();
        let plan = match test.kind {
            Kind::Quick(quick) => {
                let files = quick_folders(quick, is_btrfs).len();
                Plan::Quick(
                    quick,
                    first_size(quick.file_size, files, test.limit, place)?,
                )
            }
            Kind::BlockSizes => Plan::BlockSizes(first_size(
                FileSizeSetting::Automatic,
                1,
                test.limit,
                place,
            )?),
            Kind::SustainedWrite(write) => {
                Plan::SustainedWrite(sustained_limit(write, test.limit, place)?)
            }
        };
        let schedule = Self {
            test,
            is_btrfs,
            plan,
            steps: plan.steps(is_btrfs),
        };
        let needed = free_space_for(schedule.space());
        if place.free_bytes < needed {
            return Err(Refusal::NotEnoughSpace {
                free: place.free_bytes,
                needed,
            });
        }
        Ok(schedule)
    }

    /// The same schedule once the first test file is seen to be written at `speed`: the size of the
    /// files is final, and never larger than the one it started with. A schedule whose size is
    /// already settled does not change.
    #[must_use]
    pub fn settle(self, speed: Speed) -> Self {
        match self.file_size() {
            Some(ScheduledSize::Provisional(first)) => {
                self.with_size(first.min(FileSize::for_speed(speed)))
            }
            Some(ScheduledSize::Settled(_)) | None => self,
        }
    }

    /// The same schedule with test files of `size`, once that is known.
    #[must_use]
    pub fn with_size(self, size: FileSize) -> Self {
        let size = ScheduledSize::Settled(size);
        let plan = match self.plan {
            Plan::Quick(quick, _) => Plan::Quick(quick, size),
            Plan::BlockSizes(_) => Plan::BlockSizes(size),
            Plan::SustainedWrite(_) => self.plan,
        };
        Self {
            plan,
            steps: plan.steps(self.is_btrfs),
            ..self
        }
    }

    /// The test.
    #[must_use]
    pub const fn test(&self) -> Test {
        self.test
    }

    /// The steps, in order. The limit of the run can end them early.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// The jobs of a round.
    #[must_use]
    pub fn jobs(&self, round: u8) -> Vec<Job> {
        self.steps
            .iter()
            .filter(|step| step.round == round)
            .filter_map(|step| match step.action {
                Action::Run(job) => Some(job),
                Action::WriteFile { .. } | Action::ReserveFile { .. } => None,
            })
            .collect()
    }

    /// The size of the test files; `None` for a sustained write, which has its own limits.
    #[must_use]
    pub const fn file_size(&self) -> Option<ScheduledSize> {
        match self.plan {
            Plan::Quick(_, size) | Plan::BlockSizes(size) => Some(size),
            Plan::SustainedWrite(_) => None,
        }
    }

    /// The limits of a sustained write; `None` for the other tests.
    #[must_use]
    pub const fn sustained_limit(&self) -> Option<SustainedLimit> {
        match self.plan {
            Plan::SustainedWrite(limit) => Some(limit),
            Plan::Quick(..) | Plan::BlockSizes(_) => None,
        }
    }

    /// The most the test writes, its own files included. Slow writes end earlier.
    #[must_use]
    pub fn writes_at_most(&self) -> u64 {
        let steps = self
            .steps
            .iter()
            .map(|step| step.action.writes_at_most())
            .sum();
        self.test
            .limit
            .map_or(steps, |limit| limit.bytes().min(steps))
    }

    /// How long the test takes at `speeds`.
    #[must_use]
    pub fn estimate(&self, speeds: &Speeds) -> Estimate {
        let budget = self
            .test
            .limit
            .map(|limit| Budget::start(limit, Duration::ZERO));
        estimate(&self.steps, speeds, budget.as_ref(), Duration::ZERO)
    }

    /// The most space its files take at once.
    fn space(&self) -> u64 {
        // Every round takes the same, and removes its files before the next.
        self.steps
            .iter()
            .filter(|step| step.round == 1)
            .map(|step| match step.action {
                Action::WriteFile { bytes, .. } | Action::ReserveFile { bytes, .. } => bytes,
                // With copy-on-write the new data is stored beside the old at first.
                Action::Run(job) if job.folder == Folder::NormalFiles => {
                    step.action.writes_at_most()
                }
                Action::Run(_) => 0,
            })
            .sum()
    }
}

/// The size the first test file starts with, in a test whose rounds write `files` of them before
/// their first job.
fn first_size(
    setting: FileSizeSetting,
    files: usize,
    limit: Option<RunLimit>,
    place: &PlaceFacts,
) -> Result<ScheduledSize, Refusal> {
    let limit = limit.map_or(u64::MAX, RunLimit::bytes);
    let together = |size: FileSize| std::iter::repeat_n(size.bytes(), files).sum();
    let too_small = |size: FileSize| Refusal::LimitTooSmall {
        needed: together(size),
    };
    match setting {
        FileSizeSetting::Automatic => FileSize::AUTOMATIC
            .into_iter()
            .find(|size| together(*size) <= limit)
            .map(ScheduledSize::Provisional)
            .ok_or(too_small(FileSize::Mib64)),
        FileSizeSetting::Fixed(size) => match place.largest_file() {
            Some(largest) if size.bytes() > largest => Err(Refusal::FileTooLarge { largest }),
            Some(_) | None if together(size) > limit => Err(too_small(size)),
            Some(_) | None => Ok(ScheduledSize::Settled(size)),
        },
    }
}

/// The limits of a sustained write in `place`: the smallest amount of the setting, the free space and
/// the limit of the run.
fn sustained_limit(
    write: SustainedWrite,
    limit: Option<RunLimit>,
    place: &PlaceFacts,
) -> Result<SustainedLimit, Refusal> {
    if place.is_fat() {
        return Err(Refusal::FileFilledWithZeros);
    }
    if place.counters == DriveCounters::Unreadable {
        return Err(Refusal::NoCounters);
    }
    let asked = match write.amount() {
        Amount::ShareOfCapacity(percent) => {
            share(place.drive_bytes.unwrap_or(place.total_bytes), percent)
        }
        Amount::Bytes(bytes) => bytes,
    };
    let mut bytes = asked;
    let mut bytes_from = AmountFrom::Setting;
    for (other, from) in [
        (Some(place.usable_bytes()), AmountFrom::FreeSpace),
        (limit.map(RunLimit::bytes), AmountFrom::RunLimit),
    ] {
        if let Some(other) = other
            && other < bytes
        {
            (bytes, bytes_from) = (other, from);
        }
    }
    let block = SustainedWrite::SHAPE.block_size;
    bytes -= bytes % block;
    if bytes == 0 {
        return Err(Refusal::NotEnoughSpace {
            free: place.free_bytes,
            needed: free_space_for(block),
        });
    }
    Ok(SustainedLimit {
        time: limit.map_or(write.time(), |limit| limit.time().min(write.time())),
        bytes,
        bytes_from,
    })
}

impl Plan {
    fn steps(self, is_btrfs: bool) -> Vec<Step> {
        match self {
            Self::Quick(quick, size) => (1..=quick.rounds.count())
                .flat_map(|round| in_round(round, quick_round(quick, size.size(), is_btrfs)))
                .collect(),
            Self::BlockSizes(size) => (1..=BLOCK_SIZE_ROUNDS)
                .flat_map(|round| in_round(round, block_size_round(size.size())))
                .collect(),
            Self::SustainedWrite(limit) => in_round(1, sustained_write(limit)).collect(),
        }
    }
}

fn in_round(round: u8, actions: Vec<Action>) -> impl Iterator<Item = Step> {
    actions
        .into_iter()
        .map(move |action| Step { round, action })
}

/// The folders in which a round of the quick test writes a file.
const fn quick_folders(quick: Quick, is_btrfs: bool) -> &'static [Folder] {
    match quick.directions {
        Directions::ReadingAndWriting if is_btrfs => &[Folder::Drive, Folder::NormalFiles],
        // Only writes differ between the folders.
        Directions::ReadingAndWriting | Directions::ReadingOnly => &[Folder::Drive],
    }
}

/// One round of the quick test: the files, all reads, the sequential writes, the random writes.
///
/// Random writes slow down whatever follows them on the same file (spike 4), so they come last, in
/// both folders of Btrfs.
fn quick_round(quick: Quick, size: FileSize, is_btrfs: bool) -> Vec<Action> {
    let file_bytes = size.bytes();
    let folders = quick_folders(quick, is_btrfs);
    let written_in = match quick.directions {
        Directions::ReadingAndWriting => folders,
        Directions::ReadingOnly => &[],
    };
    let workloads = quick.workloads.list();
    let mut actions: Vec<Action> = folders
        .iter()
        .map(|folder| Action::WriteFile {
            folder: *folder,
            bytes: file_bytes,
        })
        .collect();
    actions.extend(workloads.iter().map(|workload| {
        Action::Run(Job {
            folder: Folder::Drive,
            shape: workload.shape(),
            file_bytes,
            work: Work::Read {
                warm_up: QUICK_WARM_UP,
                time: QUICK_READ_TIME,
            },
        })
    }));
    for access in [Access::Sequential, Access::Random] {
        for folder in written_in {
            actions.extend(
                workloads
                    .iter()
                    .filter(|workload| workload.shape().access == access)
                    .map(|workload| quick_write(*folder, *workload, file_bytes)),
            );
        }
    }
    actions
}

fn quick_write(folder: Folder, workload: Workload, file_bytes: u64) -> Action {
    Action::Run(Job {
        folder,
        shape: workload.shape(),
        file_bytes,
        work: Work::Write {
            amount: workload.write_amount(),
            at_most: QUICK_WRITE_TIME,
        },
    })
}

/// One round of the block-size test: the file, all reads, then all writes.
fn block_size_round(size: FileSize) -> Vec<Action> {
    let file_bytes = size.bytes();
    let read = Work::Read {
        warm_up: Duration::ZERO,
        time: BLOCK_SIZE_TIME,
    };
    let write = Work::Write {
        amount: BLOCK_SIZE_AMOUNT,
        at_most: BLOCK_SIZE_TIME,
    };
    let jobs = [read, write].into_iter().flat_map(|work| {
        block_sizes().into_iter().map(move |block_size| {
            Action::Run(Job {
                folder: Folder::Drive,
                shape: Shape::sequential(block_size, BLOCK_SIZE_DEPTH),
                file_bytes,
                work,
            })
        })
    });
    std::iter::once(Action::WriteFile {
        folder: Folder::Drive,
        bytes: file_bytes,
    })
    .chain(jobs)
    .collect()
}

fn sustained_write(limit: SustainedLimit) -> Vec<Action> {
    vec![
        Action::ReserveFile {
            folder: Folder::Drive,
            bytes: limit.bytes,
        },
        Action::Run(Job {
            folder: Folder::Drive,
            shape: SustainedWrite::SHAPE,
            file_bytes: limit.bytes,
            work: Work::Write {
                amount: limit.bytes,
                at_most: limit.time,
            },
        }),
    ]
}

#[cfg(test)]
mod tests;
