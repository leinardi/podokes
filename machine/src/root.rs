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
//
// From machine/src/root.rs of Cautes at f5f54ab, adapted.

//! The directory that stands for `/`: every read of the crate goes through a [`Root`].
//!
//! A root is live (a directory of the running machine, `/` itself or a tree of plain files), recording
//! (live, and keeping what it observes, see [`crate::recording`]) or a replay of a recording. Paths
//! are absolute in the machine's view (`/sys/...`); symbolic links are resolved by the root itself, so
//! that `..` and absolute link targets stay inside it.
//!
//! A recording root keeps the first observation of a read, a listing or a link and answers every
//! later call from it. [`Root::read_fresh`] and the probes ([`Root::statvfs`], [`Root::writable`],
//! [`Root::mount_id_of`]) are the exception: every call observes the machine again, is recorded in
//! order for its path and is replayed in that order, so that a reader that looks twice sees a change.

use std::{
    collections::{BTreeMap, VecDeque},
    fmt, fs,
    io::{self, Read},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

use rustix::fs::{Access, AtFlags, CWD, StatVfsMountFlags, StatxFlags};
use serde::{Deserialize, Serialize};

use crate::recording::{Observations, Recording};

/// The error numbers of Linux that decide an outcome. They are the same on every architecture Podokes
/// supports (x86-64 and aarch64 both use the generic table).
pub(crate) mod errno {
    pub(crate) const EPERM: i32 = 1;
    pub(crate) const ENOENT: i32 = 2;
    pub(crate) const EAGAIN: i32 = 11;
    pub(crate) const EACCES: i32 = 13;
    pub(crate) const ENOTDIR: i32 = 20;
    pub(crate) const EROFS: i32 = 30;
    pub(crate) const ELOOP: i32 = 40;
    pub(crate) const ENODATA: i32 = 61;
}

/// The file a hand-built tree puts in an empty directory so that git keeps it; never listed. No
/// file of `/sys`, `/proc` or `/run/udev` has this name.
const GIT_KEEP: &str = ".gitkeep";

/// The most symbolic links one path may go through, as the kernel's `MAXSYMLINKS`.
const MAX_LINKS: usize = 40;

/// The largest number of bytes a read accepts; a file over it is [`Failure::TooLarge`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Bound(u64);

impl Bound {
    /// A sysfs attribute: the kernel fills at most one page.
    pub const ATTRIBUTE: Self = Self(4 * 1024);
    /// A page of a drive's vital product data, a SCSI page of 16-bit length: 572 bytes for the ATA
    /// information, and far less for the others.
    pub const VPD: Self = Self(64 * 1024);
    /// A file of the udev database: a device's properties, a few kilobytes.
    pub const UDEV_DATA: Self = Self(64 * 1024);
    /// `/proc/self/mountinfo`: some hundred bytes per mount, but the overlays of containers name all
    /// their layers, a few kilobytes each.
    pub const MOUNTINFO: Self = Self(4 * 1024 * 1024);
    /// `/proc/stat`: a row for each CPU, and a number for each interrupt of the computer.
    pub const STAT: Self = Self(1024 * 1024);
    /// The most any read accepts, and what a recording root reads.
    pub const CEILING: Self = Self(16 * 1024 * 1024);

    /// A bound of `bytes` bytes.
    #[must_use]
    pub const fn bytes(bytes: u64) -> Self {
        Self(bytes)
    }

    /// The number of bytes.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for Bound {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} bytes", self.0)
    }
}

/// Why an operation of a [`Root`] gave no value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Failure {
    /// No such file (`ENOENT`, `ENOTDIR`).
    Absent,
    /// The replayed recording never saw this operation: absent, as far as the recording knows.
    NotRecorded,
    /// The file exists and has no value now (`ENODATA`, `EAGAIN`).
    NoValueNow,
    /// Not readable without privileges (`EACCES`, `EPERM`).
    Denied,
    /// Larger than the bound of the read; nothing of it is used.
    TooLarge {
        /// The bound the file exceeded.
        bound: Bound,
    },
    /// The contents are not UTF-8 where text was expected.
    NotText,
    /// Any other error, with its error number where there is one.
    Unreadable {
        /// The error number, `None` for an error that has none.
        errno: Option<i32>,
    },
}

impl Failure {
    /// The outcome an I/O error stands for.
    #[must_use]
    pub fn from_io(error: &io::Error) -> Self {
        Self::from_errno(error.raw_os_error())
    }

    /// The outcome an error number stands for.
    fn from_errno(number: Option<i32>) -> Self {
        match number {
            Some(errno::ENOENT | errno::ENOTDIR) => Self::Absent,
            Some(errno::ENODATA | errno::EAGAIN) => Self::NoValueNow,
            Some(errno::EACCES | errno::EPERM) => Self::Denied,
            errno => Self::Unreadable { errno },
        }
    }
}

/// The result of an operation of a [`Root`].
pub type Outcome<T> = Result<T, Failure>;

/// The size of a filesystem and whether it is mounted read-only, as `statvfs` gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Space {
    /// The size, in bytes.
    pub total: u64,
    /// What is free, in bytes, including what is reserved for the administrator.
    pub free: u64,
    /// What a user can still write, in bytes.
    pub available: u64,
    /// Whether the mount or its filesystem is read-only.
    pub read_only: bool,
}

/// The directory that stands for `/`. Cheap to clone; clones share one view.
#[derive(Clone)]
pub struct Root {
    inner: Arc<Inner>,
}

struct Inner {
    backend: Backend,
    flatpak: bool,
}

enum Backend {
    Live(Live),
    Recording {
        live: Live,
        seen: Mutex<Observations>,
    },
    Replay {
        recording: Recording,
        cursors: Mutex<Cursors>,
    },
}

/// How many observations of each sequence a replay has given.
#[derive(Debug, Default)]
struct Cursors {
    fresh: BTreeMap<String, usize>,
    space: BTreeMap<String, usize>,
    writable: BTreeMap<String, usize>,
    mount_ids: BTreeMap<String, usize>,
}

/// The next observation of `path`, in the order they were recorded; the last one again after the last.
fn next_recorded<T: Clone>(
    sequences: &BTreeMap<String, Vec<Outcome<T>>>,
    cursors: &mut BTreeMap<String, usize>,
    path: &str,
) -> Outcome<T> {
    let Some(sequence) = sequences.get(path) else {
        return Err(Failure::NotRecorded);
    };
    let cursor = cursors.entry(path.to_owned()).or_default();
    let observed = sequence.get(*cursor).or(sequence.last());
    *cursor = cursor.saturating_add(1);
    observed.cloned().unwrap_or(Err(Failure::NotRecorded))
}

impl fmt::Debug for Root {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = match &self.inner.backend {
            Backend::Live(live) => format!("live {}", live.base.display()),
            Backend::Recording { live, .. } => format!("recording {}", live.base.display()),
            Backend::Replay { .. } => "replay".to_owned(),
        };
        formatter
            .debug_struct("Root")
            .field("kind", &kind)
            .field("flatpak", &self.inner.flatpak)
            .finish()
    }
}

/// A directory of the running machine.
#[derive(Clone)]
pub(crate) struct Live {
    base: PathBuf,
    fakes: Arc<Mutex<Fakes>>,
}

/// Outcomes that replace the real ones, by resolved path, for tests of what a directory of plain files
/// cannot show: a failure such as `ENODATA`, the space of a filesystem, a mount that changes.
///
/// A sequence is given in order, and its last outcome again after the last. A path without one gives
/// what the directory gives.
#[derive(Clone, Debug, Default)]
pub struct Fakes {
    failures: BTreeMap<String, Failure>,
    fresh: BTreeMap<String, VecDeque<Outcome<Vec<u8>>>>,
    space: BTreeMap<String, VecDeque<Outcome<Space>>>,
    writable: BTreeMap<String, VecDeque<Outcome<bool>>>,
    mount_ids: BTreeMap<String, VecDeque<Outcome<u64>>>,
}

#[cfg(feature = "test-util")]
impl Fakes {
    /// No fake outcome.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Every operation on `path` fails with `failure`.
    #[must_use]
    pub fn failure(mut self, path: &str, failure: Failure) -> Self {
        self.failures.insert(path.to_owned(), failure);
        self
    }

    /// What the calls of [`Root::read_fresh`] on `path` give.
    #[must_use]
    pub fn fresh<B: Into<Vec<u8>>>(
        mut self,
        path: &str,
        outcomes: impl IntoIterator<Item = Outcome<B>>,
    ) -> Self {
        let outcomes = outcomes.into_iter().map(|outcome| outcome.map(Into::into));
        self.fresh.insert(path.to_owned(), outcomes.collect());
        self
    }

    /// What the calls of [`Root::statvfs`] on `path` give.
    #[must_use]
    pub fn space(mut self, path: &str, outcomes: impl IntoIterator<Item = Outcome<Space>>) -> Self {
        self.space
            .insert(path.to_owned(), outcomes.into_iter().collect());
        self
    }

    /// What the calls of [`Root::writable`] on `path` give.
    #[must_use]
    pub fn writable(
        mut self,
        path: &str,
        outcomes: impl IntoIterator<Item = Outcome<bool>>,
    ) -> Self {
        self.writable
            .insert(path.to_owned(), outcomes.into_iter().collect());
        self
    }

    /// What the calls of [`Root::mount_id_of`] on `path` give.
    #[must_use]
    pub fn mount_ids(
        mut self,
        path: &str,
        outcomes: impl IntoIterator<Item = Outcome<u64>>,
    ) -> Self {
        self.mount_ids
            .insert(path.to_owned(), outcomes.into_iter().collect());
        self
    }
}

/// The next fake outcome for `path`, if it has any.
fn next_fake<T: Clone>(
    sequences: &mut BTreeMap<String, VecDeque<Outcome<T>>>,
    path: &str,
) -> Option<Outcome<T>> {
    let sequence = sequences.get_mut(path)?;
    if sequence.len() > 1 {
        sequence.pop_front()
    } else {
        sequence.front().cloned()
    }
}

/// What a path is, as far as resolving links goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    /// A symbolic link, with its target.
    Link(String),
    /// A symbolic link whose target is not UTF-8: it is not followed, and the path is unusable.
    BadTarget,
    /// Anything else, or nothing.
    Other,
}

impl Live {
    pub(crate) fn new(base: PathBuf, fakes: Fakes) -> Self {
        Self {
            base,
            fakes: Arc::new(Mutex::new(fakes)),
        }
    }

    /// The failure a fake gives for every operation on `path`.
    fn fake_failure(&self, path: &str) -> Option<Failure> {
        lock(&self.fakes).failures.get(path).copied()
    }

    fn host_path(&self, path: &str) -> PathBuf {
        self.base.join(path.trim_start_matches('/'))
    }

    fn node(&self, path: &str) -> Node {
        let host = self.host_path(path);
        let is_link =
            fs::symlink_metadata(&host).is_ok_and(|metadata| metadata.file_type().is_symlink());
        if !is_link {
            return Node::Other;
        }
        let Ok(target) = fs::read_link(&host) else {
            return Node::Other;
        };
        target.into_os_string().into_string().map_or_else(
            |_| {
                tracing::warn!("Not following the link {path}: its target is not UTF-8");
                Node::BadTarget
            },
            Node::Link,
        )
    }

    fn read(&self, path: &str, bound: Bound) -> Outcome<Vec<u8>> {
        if let Some(failure) = self.fake_failure(path) {
            return Err(failure);
        }
        let file = fs::File::open(self.host_path(path)).map_err(|err| Failure::from_io(&err))?;
        let mut contents = Vec::new();
        file.take(bound.0.saturating_add(1))
            .read_to_end(&mut contents)
            .map_err(|err| Failure::from_io(&err))?;
        if u64::try_from(contents.len()).map_or(true, |len| len > bound.0) {
            return Err(Failure::TooLarge { bound });
        }
        Ok(contents)
    }

    fn read_dir(&self, path: &str) -> Outcome<Vec<String>> {
        if let Some(failure) = self.fake_failure(path) {
            return Err(failure);
        }
        let entries = fs::read_dir(self.host_path(path)).map_err(|err| Failure::from_io(&err))?;
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|err| Failure::from_io(&err))?;
            match entry.file_name().into_string() {
                // A tree of plain files marks an empty directory, which git does not keep, with it.
                Ok(name) if name == GIT_KEEP => {}
                Ok(name) => names.push(name),
                Err(name) => tracing::warn!("Skipping {path}/{}: not UTF-8", name.display()),
            }
        }
        names.sort();
        Ok(names)
    }

    fn read_link(&self, path: &str) -> Outcome<String> {
        if let Some(failure) = self.fake_failure(path) {
            return Err(failure);
        }
        let target = fs::read_link(self.host_path(path)).map_err(|err| Failure::from_io(&err))?;
        target
            .into_os_string()
            .into_string()
            .map_err(|_| Failure::NotText)
    }

    fn exists(&self, path: &str) -> bool {
        match self.fake_failure(path) {
            Some(Failure::Absent | Failure::NotRecorded) => false,
            Some(_) => true,
            None => fs::symlink_metadata(self.host_path(path)).is_ok(),
        }
    }

    fn read_fresh(&self, path: &str, bound: Bound) -> Outcome<Vec<u8>> {
        let fake = next_fake(&mut lock(&self.fakes).fresh, path);
        match fake {
            Some(outcome) => within(outcome, bound),
            None => self.read(path, bound),
        }
    }

    fn space(&self, path: &str) -> Outcome<Space> {
        if let Some(failure) = self.fake_failure(path) {
            return Err(failure);
        }
        if let Some(outcome) = next_fake(&mut lock(&self.fakes).space, path) {
            return outcome;
        }
        let stats = rustix::fs::statvfs(self.host_path(path)).map_err(from_rustix)?;
        let bytes = |blocks: u64| blocks.saturating_mul(stats.f_frsize);
        Ok(Space {
            total: bytes(stats.f_blocks),
            free: bytes(stats.f_bfree),
            available: bytes(stats.f_bavail),
            read_only: stats.f_flag.contains(StatVfsMountFlags::RDONLY),
        })
    }

    fn writable(&self, path: &str) -> Outcome<bool> {
        if let Some(failure) = self.fake_failure(path) {
            return Err(failure);
        }
        if let Some(outcome) = next_fake(&mut lock(&self.fakes).writable, path) {
            return outcome;
        }
        match rustix::fs::access(self.host_path(path), Access::WRITE_OK) {
            Ok(()) => Ok(true),
            Err(error)
                if [errno::EACCES, errno::EPERM, errno::EROFS].contains(&error.raw_os_error()) =>
            {
                Ok(false)
            }
            Err(error) => Err(from_rustix(error)),
        }
    }

    fn mount_id(&self, path: &str) -> Outcome<u64> {
        if let Some(failure) = self.fake_failure(path) {
            return Err(failure);
        }
        if let Some(outcome) = next_fake(&mut lock(&self.fakes).mount_ids, path) {
            return outcome;
        }
        let stats = rustix::fs::statx(
            CWD,
            self.host_path(path),
            AtFlags::NO_AUTOMOUNT,
            StatxFlags::MNT_ID,
        )
        .map_err(from_rustix)?;
        // The kernel says which fields it filled in: the mount ID since Linux 5.8.
        if StatxFlags::from_bits_retain(stats.stx_mask).contains(StatxFlags::MNT_ID) {
            Ok(stats.stx_mnt_id)
        } else {
            Err(Failure::Unreadable { errno: None })
        }
    }
}

/// How far [`Root::resolve`] follows links.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Follow {
    /// Every component, the last one too.
    All,
    /// Every component but the last.
    Parents,
}

impl Root {
    /// A live root on the directory `base`, `/` for the running machine.
    #[must_use]
    pub fn live(base: impl Into<PathBuf>) -> Self {
        Self::from_live(Live::new(base.into(), Fakes::default()))
    }

    /// A live root that gives `fakes` instead of the real outcomes.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn live_with(base: impl Into<PathBuf>, fakes: Fakes) -> Self {
        Self::from_live(Live::new(base.into(), fakes))
    }

    fn from_live(live: Live) -> Self {
        let flatpak = live.exists(FLATPAK_INFO);
        Self {
            inner: Arc::new(Inner {
                backend: Backend::Live(live),
                flatpak,
            }),
        }
    }

    /// A recording root over `live`; whether it runs in Flatpak is its first observation.
    pub(crate) fn recording(live: Live) -> Self {
        let root = Self {
            inner: Arc::new(Inner {
                backend: Backend::Recording {
                    live,
                    seen: Mutex::new(Observations::default()),
                },
                flatpak: false,
            }),
        };
        let flatpak = root.exists(FLATPAK_INFO);
        let Ok(inner) = Arc::try_unwrap(root.inner) else {
            unreachable!("a root that was just built has no clone");
        };
        Self {
            inner: Arc::new(Inner { flatpak, ..inner }),
        }
    }

    /// A root that replays `recording`.
    pub(crate) fn replay(recording: Recording) -> Self {
        let flatpak = recording.exists(FLATPAK_INFO);
        Self {
            inner: Arc::new(Inner {
                backend: Backend::Replay {
                    recording,
                    cursors: Mutex::new(Cursors::default()),
                },
                flatpak,
            }),
        }
    }

    /// Takes what a recording root observed, leaving it empty; `None` for any other root.
    pub(crate) fn take_observations(&self) -> Option<Observations> {
        match &self.inner.backend {
            Backend::Recording { seen, .. } => Some(std::mem::take(&mut *lock(seen))),
            Backend::Live(_) | Backend::Replay { .. } => None,
        }
    }

    /// Whether the machine is seen from inside a Flatpak sandbox (`/.flatpak-info` exists).
    #[must_use]
    pub fn is_flatpak(&self) -> bool {
        self.inner.flatpak
    }

    /// The contents of the file at `path`, if they are at most `bound` bytes.
    ///
    /// # Errors
    ///
    /// The [`Failure`] the read gave.
    pub fn read_bytes(&self, path: &str, bound: Bound) -> Outcome<Vec<u8>> {
        let path = self.resolve(path, Follow::All)?;
        match &self.inner.backend {
            Backend::Live(live) => live.read(&path, bound),
            Backend::Recording { live, seen } => {
                let mut seen = lock(seen);
                let observed = seen
                    .reads
                    .entry(path)
                    .or_insert_with_key(|path| live.read(path, Bound::CEILING));
                within(observed.clone(), bound)
            }
            Backend::Replay { recording, .. } => within(recording.read(&path), bound),
        }
    }

    /// The contents of the file at `path` as text, if they are at most `bound` bytes.
    ///
    /// # Errors
    ///
    /// The [`Failure`] the read gave; [`Failure::NotText`] for contents that are not UTF-8.
    pub fn read_text(&self, path: &str, bound: Bound) -> Outcome<String> {
        String::from_utf8(self.read_bytes(path, bound)?).map_err(|_| Failure::NotText)
    }

    /// The contents of the file at `path` now, if they are at most `bound` bytes: read again at every
    /// call, for a file that can change between two looks (`/proc/self/mountinfo`).
    ///
    /// # Errors
    ///
    /// The [`Failure`] the read gave.
    pub fn read_fresh(&self, path: &str, bound: Bound) -> Outcome<Vec<u8>> {
        let path = self.resolve(path, Follow::All)?;
        match &self.inner.backend {
            Backend::Live(live) => live.read_fresh(&path, bound),
            Backend::Recording { live, seen } => {
                let observed = live.read_fresh(&path, Bound::CEILING);
                observe(&mut lock(seen).fresh, path, &observed);
                within(observed, bound)
            }
            Backend::Replay { recording, cursors } => within(
                next_recorded(&recording.fresh, &mut lock(cursors).fresh, &path),
                bound,
            ),
        }
    }

    /// The size of the filesystem mounted at `path`, now. A network share whose server is gone can
    /// block it, as it blocks any program.
    ///
    /// # Errors
    ///
    /// The [`Failure`] `statvfs` gave.
    pub fn statvfs(&self, path: &str) -> Outcome<Space> {
        let path = self.resolve(path, Follow::All)?;
        match &self.inner.backend {
            Backend::Live(live) => live.space(&path),
            Backend::Recording { live, seen } => {
                let observed = live.space(&path);
                observe(&mut lock(seen).space, path, &observed);
                observed
            }
            Backend::Replay { recording, cursors } => {
                next_recorded(&recording.manifest.space, &mut lock(cursors).space, &path)
            }
        }
    }

    /// Whether this user can write to the directory `path`, now.
    ///
    /// # Errors
    ///
    /// The [`Failure`] `access` gave, for any error but a refusal.
    pub fn writable(&self, path: &str) -> Outcome<bool> {
        let path = self.resolve(path, Follow::All)?;
        match &self.inner.backend {
            Backend::Live(live) => live.writable(&path),
            Backend::Recording { live, seen } => {
                let observed = live.writable(&path);
                observe(&mut lock(seen).writable, path, &observed);
                observed
            }
            Backend::Replay { recording, cursors } => next_recorded(
                &recording.manifest.writable,
                &mut lock(cursors).writable,
                &path,
            ),
        }
    }

    /// The ID of the mount `path` is on, now: the first field of its line in
    /// `/proc/self/mountinfo`, which ties the probes of a path to one mount.
    ///
    /// # Errors
    ///
    /// The [`Failure`] `statx` gave; `Unreadable` on a kernel that does not tell (before 5.8).
    pub fn mount_id_of(&self, path: &str) -> Outcome<u64> {
        let path = self.resolve(path, Follow::All)?;
        match &self.inner.backend {
            Backend::Live(live) => live.mount_id(&path),
            Backend::Recording { live, seen } => {
                let observed = live.mount_id(&path);
                observe(&mut lock(seen).mount_ids, path, &observed);
                observed
            }
            Backend::Replay { recording, cursors } => next_recorded(
                &recording.manifest.mount_ids,
                &mut lock(cursors).mount_ids,
                &path,
            ),
        }
    }

    /// The names in the directory at `path`, sorted.
    ///
    /// # Errors
    ///
    /// The [`Failure`] the listing gave.
    pub fn read_dir(&self, path: &str) -> Outcome<Vec<String>> {
        let path = self.resolve(path, Follow::All)?;
        match &self.inner.backend {
            Backend::Live(live) => live.read_dir(&path),
            Backend::Recording { live, seen } => lock(seen)
                .listings
                .entry(path)
                .or_insert_with_key(|path| live.read_dir(path))
                .clone(),
            Backend::Replay { recording, .. } => recording.read_dir(&path),
        }
    }

    /// The target of the symbolic link at `path`, as written in the link.
    ///
    /// # Errors
    ///
    /// The [`Failure`] the operation gave: `Unreadable` with `EINVAL` when `path` is not a link.
    pub fn read_link(&self, path: &str) -> Outcome<String> {
        let path = self.resolve(path, Follow::Parents)?;
        match &self.inner.backend {
            Backend::Live(live) => live.read_link(&path),
            Backend::Recording { live, seen } => {
                let mut seen = lock(seen);
                match seen.nodes.get(&path) {
                    Some(Node::Link(target)) => return Ok(target.clone()),
                    Some(Node::BadTarget) => return Err(Failure::NotText),
                    Some(Node::Other) | None => {}
                }
                seen.read_links
                    .entry(path)
                    .or_insert_with_key(|path| live.read_link(path))
                    .clone()
            }
            Backend::Replay { recording, .. } => recording.read_link(&path),
        }
    }

    /// Whether something exists at `path`, following links.
    #[must_use]
    pub fn exists(&self, path: &str) -> bool {
        let Ok(path) = self.resolve(path, Follow::All) else {
            return false;
        };
        match &self.inner.backend {
            Backend::Live(live) => live.exists(&path),
            Backend::Recording { live, seen } => *lock(seen)
                .exists
                .entry(path)
                .or_insert_with_key(|path| live.exists(path)),
            Backend::Replay { recording, .. } => recording.exists(&path),
        }
    }

    /// The path `path` leads to once every link on it is resolved, inside the root; it need not
    /// exist.
    ///
    /// # Errors
    ///
    /// `Unreadable` with `ELOOP` for a path through more than 40 links.
    pub fn real_path(&self, path: &str) -> Outcome<String> {
        self.resolve(path, Follow::All)
    }

    /// The link at `path` (a resolved path), if it is one.
    fn node(&self, path: &str) -> Node {
        match &self.inner.backend {
            Backend::Live(live) => live.node(path),
            Backend::Recording { live, seen } => {
                let mut seen = lock(seen);
                seen.nodes
                    .entry(path.to_owned())
                    .or_insert_with(|| live.node(path))
                    .clone()
            }
            Backend::Replay { recording, .. } => recording.node(path),
        }
    }

    /// `path` with every `.`, `..` and link resolved inside the root.
    fn resolve(&self, path: &str, follow: Follow) -> Outcome<String> {
        let mut pending: VecDeque<String> = components(path).collect();
        let mut resolved: Vec<String> = Vec::new();
        let mut links = 0;
        while let Some(component) = pending.pop_front() {
            if component == ".." {
                resolved.pop();
                continue;
            }
            resolved.push(component);
            if follow == Follow::Parents && pending.is_empty() {
                break;
            }
            let current = join(&resolved);
            if current == PROC_SELF {
                continue;
            }
            let target = match self.node(&current) {
                Node::Link(target) => target,
                Node::BadTarget => return Err(Failure::NotText),
                Node::Other => continue,
            };
            links += 1;
            if links > MAX_LINKS {
                return Err(Failure::Unreadable {
                    errno: Some(errno::ELOOP),
                });
            }
            resolved.pop();
            if target.starts_with('/') {
                resolved.clear();
            }
            for component in components(&target).collect::<Vec<_>>().into_iter().rev() {
                pending.push_front(component);
            }
        }
        Ok(join(&resolved))
    }
}

/// The marker of a Flatpak sandbox.
const FLATPAK_INFO: &str = "/.flatpak-info";

/// The link to the directory of the reading process. It is kept as it is, so that a recording does not
/// depend on the number of the process that made it.
const PROC_SELF: &str = "/proc/self";

fn from_rustix(error: rustix::io::Errno) -> Failure {
    Failure::from_errno(Some(error.raw_os_error()))
}

/// Adds `observed` to the sequence of `path`.
fn observe<T: Clone>(
    sequences: &mut BTreeMap<String, Vec<Outcome<T>>>,
    path: String,
    observed: &Outcome<T>,
) {
    sequences.entry(path).or_default().push(observed.clone());
}

/// The observed outcome of a read, against the bound of this read.
fn within(observed: Outcome<Vec<u8>>, bound: Bound) -> Outcome<Vec<u8>> {
    let contents = observed.map_err(|failure| match failure {
        Failure::TooLarge { .. } => Failure::TooLarge { bound },
        Failure::Absent
        | Failure::NotRecorded
        | Failure::NoValueNow
        | Failure::Denied
        | Failure::NotText
        | Failure::Unreadable { .. } => failure,
    })?;
    if u64::try_from(contents.len()).map_or(true, |len| len > bound.0) {
        return Err(Failure::TooLarge { bound });
    }
    Ok(contents)
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    // A panic while the lock was held leaves what it guards as it was before the operation: every
    // entry is inserted whole.
    shared
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The components of a path, without empty ones and `.`.
fn components(path: &str) -> impl Iterator<Item = String> + '_ {
    path.split('/')
        .filter(|component| !component.is_empty() && *component != ".")
        .map(str::to_owned)
}

fn join(components: &[String]) -> String {
    format!("/{}", components.join("/"))
}
