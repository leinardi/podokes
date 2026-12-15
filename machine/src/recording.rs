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
// From machine/src/recording.rs of Cautes at f5f54ab, adapted.

//! Recording a machine and replaying it.
//!
//! A [`Recorder`] reads through a recording [`Root`] and keeps, in memory, the first observation of
//! every read, listing and link, and every observation of what is looked at afresh
//! ([`Root::read_fresh`] and the probes), in order. The readers of the capture and of the replay
//! therefore see the same values. [`Recorder::finish`] redacts the observations (see
//! [`crate::redact`]) into a [`Recording`].
//!
//! On disk a recording is a directory: [`MANIFEST`], authoritative for structure (format, every file
//! read, every listing, every link, every probe, every failed operation with its outcome), the
//! contents of the files read below [`TREE`], for review, and those of the fresh reads below
//! [`FRESH`], one directory for each different content of a path. Replay never enumerates the tree:
//! git keeps neither empty directories nor permissions nor `ENODATA`, so the manifest says what
//! exists. This crate writes nothing; [`Recording::manifest_json`] and [`Recording::files`] give
//! what a writer puts there.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{
    redact::Redactor,
    root::{Failure, Fakes, Live, Node, Outcome, Root, Space},
};

/// The manifest of a recording, in its directory.
pub const MANIFEST: &str = "recording.json";
/// The directory of a recording that holds the contents of the files read.
pub const TREE: &str = "tree";
/// The directory of a recording that holds the contents of the fresh reads.
pub const FRESH: &str = "fresh";
/// The version of the manifest format.
const FORMAT: u32 = 1;
/// What a recording root observed, by resolved path: the first observation of an
/// operation, or every one, in order, of what is looked at afresh.
#[derive(Debug, Default)]
pub(crate) struct Observations {
    pub(crate) reads: BTreeMap<String, Outcome<Vec<u8>>>,
    pub(crate) listings: BTreeMap<String, Outcome<Vec<String>>>,
    /// What every path checked while resolving is.
    pub(crate) nodes: BTreeMap<String, Node>,
    pub(crate) read_links: BTreeMap<String, Outcome<String>>,
    pub(crate) exists: BTreeMap<String, bool>,
    pub(crate) fresh: BTreeMap<String, Vec<Outcome<Vec<u8>>>>,
    pub(crate) space: BTreeMap<String, Vec<Outcome<Space>>>,
    pub(crate) writable: BTreeMap<String, Vec<Outcome<bool>>>,
    pub(crate) mount_ids: BTreeMap<String, Vec<Outcome<u64>>>,
}

/// The manifest: everything a replay answers from, but the contents of the files.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Manifest {
    pub(crate) format: u32,
    /// The application's own storage, as the capture was told, for the replay of its snapshot.
    pub(crate) own_storage: String,
    pub(crate) files: BTreeSet<String>,
    pub(crate) failed_reads: BTreeMap<String, Failure>,
    pub(crate) listings: BTreeMap<String, Vec<String>>,
    pub(crate) failed_listings: BTreeMap<String, Failure>,
    pub(crate) links: BTreeMap<String, String>,
    pub(crate) failed_links: BTreeMap<String, Failure>,
    pub(crate) exists: BTreeMap<String, bool>,
    /// The fresh reads of each path, in order: the number of the content read ([`FRESH`]), or why
    /// there is none.
    pub(crate) fresh: BTreeMap<String, Vec<Outcome<usize>>>,
    pub(crate) space: BTreeMap<String, Vec<Outcome<Space>>>,
    pub(crate) writable: BTreeMap<String, Vec<Outcome<bool>>>,
    pub(crate) mount_ids: BTreeMap<String, Vec<Outcome<u64>>>,
}

/// A recorded machine: the manifest and the contents of the files read, redacted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recording {
    pub(crate) manifest: Manifest,
    pub(crate) contents: BTreeMap<String, Vec<u8>>,
    /// What every fresh read gave: the manifest's list, with the contents.
    pub(crate) fresh: BTreeMap<String, Vec<Outcome<Vec<u8>>>>,
}

/// One file of a recording: what a read gave, and where it is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordedFile<'recording> {
    /// The path, in the machine's view.
    pub path: &'recording str,
    /// The number of the content, for a fresh read; `None` for any other.
    pub version: Option<usize>,
    /// The redacted contents.
    pub contents: &'recording [u8],
}

impl RecordedFile<'_> {
    /// Where the file is kept in the recording in `dir`; `None` for a path that is not absolute and
    /// normal.
    #[must_use]
    pub fn location(&self, dir: &Path) -> Option<PathBuf> {
        location(dir, self.path, self.version)
    }
}

/// A recording that cannot be loaded.
#[derive(Debug, thiserror::Error)]
pub enum LoadRecordingError {
    /// The manifest or a file it lists could not be read.
    #[error("cannot read {path}")]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        #[source]
        source: io::Error,
    },
    /// The manifest is not a manifest of this format.
    #[error("invalid manifest {path}")]
    Manifest {
        /// The manifest.
        path: PathBuf,
        /// Why.
        #[source]
        source: serde_json::Error,
    },
    /// The manifest is of another version of the format.
    #[error("unsupported recording format {format}, expected {FORMAT}")]
    Format {
        /// The version found.
        format: u32,
    },
    /// The manifest names a path that is not absolute and normal (`..`, `.`, an empty component).
    #[error("invalid path {path:?} in the manifest")]
    Path {
        /// The path.
        path: String,
    },
    /// The contents of the fresh reads of a path are not numbered from 0 in the order they appear.
    #[error("invalid numbers of the fresh reads of {path:?} in the manifest")]
    Version {
        /// The path.
        path: String,
    },
}

impl Recording {
    /// Loads the recording in `dir`: the manifest, then the contents of every file it lists.
    ///
    /// # Errors
    ///
    /// A [`LoadRecordingError`] when a file cannot be read or the manifest is invalid.
    pub fn load(dir: &Path) -> Result<Self, LoadRecordingError> {
        let manifest_path = dir.join(MANIFEST);
        let text = fs::read(&manifest_path).map_err(|source| LoadRecordingError::Read {
            path: manifest_path,
            source,
        })?;
        Self::read_from(dir, &text, |file| fs::read(file))
    }

    /// The recording in `dir` whose manifest is `manifest`. `read` gives each file that it lists, from the disk or from
    /// an archive in memory.
    ///
    /// # Errors
    ///
    /// A [`LoadRecordingError`] when `read` fails or the manifest is invalid.
    pub fn read_from(
        dir: &Path,
        manifest: &[u8],
        read: impl Fn(&Path) -> io::Result<Vec<u8>>,
    ) -> Result<Self, LoadRecordingError> {
        let manifest: Manifest =
            serde_json::from_slice(manifest).map_err(|source| LoadRecordingError::Manifest {
                path: dir.join(MANIFEST),
                source,
            })?;
        if manifest.format != FORMAT {
            return Err(LoadRecordingError::Format {
                format: manifest.format,
            });
        }
        manifest.check_paths()?;
        let read_one = |path: &str, version| {
            let file = location(dir, path, version).ok_or_else(|| LoadRecordingError::Path {
                path: path.to_owned(),
            })?;
            read(&file).map_err(|source| LoadRecordingError::Read { path: file, source })
        };
        let mut contents = BTreeMap::new();
        for path in &manifest.files {
            contents.insert(path.clone(), read_one(path, None)?);
        }
        let mut fresh = BTreeMap::new();
        for (path, outcomes) in &manifest.fresh {
            let mut versions: Vec<Vec<u8>> = Vec::new();
            let mut observed = Vec::new();
            for outcome in outcomes {
                observed.push(match outcome {
                    Ok(version) => {
                        if *version == versions.len() {
                            versions.push(read_one(path, Some(*version))?);
                        }
                        Ok(versions
                            .get(*version)
                            .cloned()
                            .ok_or_else(|| LoadRecordingError::Version { path: path.clone() })?)
                    }
                    Err(failure) => Err(*failure),
                });
            }
            fresh.insert(path.clone(), observed);
        }
        Ok(Self {
            manifest,
            contents,
            fresh,
        })
    }

    /// A root that replays this recording.
    #[must_use]
    pub fn into_root(self) -> Root {
        Root::replay(self)
    }

    /// The manifest as pretty JSON, ending in a newline.
    #[must_use]
    pub fn manifest_json(&self) -> String {
        // A manifest is maps with string keys, lists, numbers and plain enums: it always serialises.
        let mut json = serde_json::to_string_pretty(&self.manifest).unwrap_or_default();
        json.push('\n');
        json
    }

    /// The files read, with their redacted contents, each content of a fresh read once.
    pub fn files(&self) -> impl Iterator<Item = RecordedFile<'_>> {
        let memoized = self.contents.iter().map(|(path, contents)| RecordedFile {
            path,
            version: None,
            contents,
        });
        let fresh = self.manifest.fresh.iter().flat_map(|(path, versions)| {
            let observed = self.fresh.get(path).into_iter().flatten();
            let mut next = 0;
            versions.iter().zip(observed).filter_map(move |pair| {
                let (Ok(version), Ok(contents)) = pair else {
                    return None;
                };
                (*version == next).then(|| {
                    next += 1;
                    RecordedFile {
                        path,
                        version: Some(*version),
                        contents,
                    }
                })
            })
        });
        memoized.chain(fresh)
    }

    /// The application's own storage, as the capture was told, redacted.
    #[must_use]
    pub fn own_storage(&self) -> &str {
        &self.manifest.own_storage
    }

    pub(crate) fn read(&self, path: &str) -> Outcome<Vec<u8>> {
        if let Some(bytes) = self.contents.get(path) {
            return Ok(bytes.clone());
        }
        Err(self
            .manifest
            .failed_reads
            .get(path)
            .copied()
            .unwrap_or(Failure::NotRecorded))
    }

    pub(crate) fn read_dir(&self, path: &str) -> Outcome<Vec<String>> {
        if let Some(names) = self.manifest.listings.get(path) {
            return Ok(names.clone());
        }
        Err(self
            .manifest
            .failed_listings
            .get(path)
            .copied()
            .unwrap_or(Failure::NotRecorded))
    }

    pub(crate) fn read_link(&self, path: &str) -> Outcome<String> {
        if let Some(target) = self.manifest.links.get(path) {
            return Ok(target.clone());
        }
        Err(self
            .manifest
            .failed_links
            .get(path)
            .copied()
            .unwrap_or(Failure::NotRecorded))
    }

    /// What `path` is for resolving: a link with a target that is not UTF-8 is kept as a failed
    /// link with `NotText`.
    pub(crate) fn node(&self, path: &str) -> Node {
        if let Some(target) = self.manifest.links.get(path) {
            return Node::Link(target.clone());
        }
        match self.manifest.failed_links.get(path) {
            Some(Failure::NotText) => Node::BadTarget,
            Some(_) | None => Node::Other,
        }
    }

    pub(crate) fn exists(&self, path: &str) -> bool {
        self.manifest.exists.get(path).copied().unwrap_or(false)
    }
}

impl Manifest {
    fn check_paths(&self) -> Result<(), LoadRecordingError> {
        let paths = self
            .files
            .iter()
            .chain(self.failed_reads.keys())
            .chain(self.listings.keys())
            .chain(self.failed_listings.keys())
            .chain(self.links.keys())
            .chain(self.failed_links.keys())
            .chain(self.exists.keys())
            .chain(self.fresh.keys())
            .chain(self.space.keys())
            .chain(self.writable.keys())
            .chain(self.mount_ids.keys());
        for path in paths {
            if !is_normal(path) {
                return Err(LoadRecordingError::Path { path: path.clone() });
            }
        }
        Ok(())
    }
}

/// Whether `path` is absolute with only plain components: no `.`, `..` or empty one.
fn is_normal(path: &str) -> bool {
    path == "/"
        || path.strip_prefix('/').is_some_and(|rest| {
            rest.split('/')
                .all(|component| !component.is_empty() && component != "." && component != "..")
        })
}

fn location(dir: &Path, path: &str, version: Option<usize>) -> Option<PathBuf> {
    if path == "/" || !is_normal(path) {
        return None;
    }
    let base = match version {
        None => dir.join(TREE),
        Some(version) => dir.join(FRESH).join(version.to_string()),
    };
    Some(base.join(path.trim_start_matches('/')))
}

/// Records a machine: hands out a recording [`Root`], then turns what it observed into a
/// [`Recording`].
#[derive(Debug)]
pub struct Recorder {
    root: Root,
}

impl Recorder {
    /// A recorder over the live directory `base`, `/` for the running machine.
    #[must_use]
    pub fn new(base: impl Into<PathBuf>) -> Self {
        Self::with(base.into(), Fakes::default())
    }

    /// A recorder over `base` that gives `fakes` instead of the real outcomes.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn with_fakes(base: impl Into<PathBuf>, fakes: Fakes) -> Self {
        Self::with(base.into(), fakes)
    }

    pub(crate) fn with(base: PathBuf, fakes: Fakes) -> Self {
        Self {
            root: Root::recording(Live::new(base, fakes)),
        }
    }

    /// The recording root. Its clones share the observations.
    #[must_use]
    pub const fn root(&self) -> &Root {
        &self.root
    }

    /// Redacts what the root observed into a recording, with `own_storage`, the application's own
    /// storage. Only files a reader opened are in it. `redactor` learns every private value of the
    /// observations first, so that a value is replaced wherever it appears.
    #[must_use]
    pub fn finish(self, own_storage: &str, redactor: &mut Redactor) -> Recording {
        let observed = self.root.take_observations().unwrap_or_default();
        let is_flatpak = observed.exists.get("/.flatpak-info") == Some(&true);
        redactor.set_view(own_storage, is_flatpak);
        learn(&observed, redactor);

        let mut manifest = Manifest {
            format: FORMAT,
            own_storage: redactor.text(own_storage),
            exists: rekey(observed.exists, redactor),
            space: rekey(observed.space, redactor),
            writable: rekey(observed.writable, redactor),
            mount_ids: rekey(observed.mount_ids, redactor),
            ..Manifest::default()
        };
        let mut contents = BTreeMap::new();
        for (path, outcome) in observed.reads {
            let name = redactor.text(&path);
            match outcome {
                Ok(bytes) => {
                    manifest.files.insert(name.clone());
                    contents.insert(name, redactor.contents(&path, &bytes));
                }
                Err(failure) => {
                    manifest.failed_reads.insert(name, failure);
                }
            }
        }
        let mut fresh = BTreeMap::new();
        for (path, outcomes) in observed.fresh {
            let outcomes: Vec<Outcome<Vec<u8>>> = outcomes
                .into_iter()
                .map(|outcome| outcome.map(|bytes| redactor.contents(&path, &bytes)))
                .collect();
            let name = redactor.text(&path);
            manifest.fresh.insert(name.clone(), versions(&outcomes));
            fresh.insert(name, outcomes);
        }
        for (path, outcome) in observed.listings {
            let name = redactor.text(&path);
            match outcome {
                Ok(names) => {
                    let names = names.iter().map(|entry| redactor.name(&path, entry));
                    manifest.listings.insert(name, names.collect());
                }
                Err(failure) => {
                    manifest.failed_listings.insert(name, failure);
                }
            }
        }
        for (path, node) in observed.nodes {
            let name = redactor.text(&path);
            match node {
                Node::Link(target) => {
                    let target = redactor.name(&path, &target);
                    manifest.links.insert(name, target);
                }
                Node::BadTarget => {
                    manifest.failed_links.insert(name, Failure::NotText);
                }
                Node::Other => {}
            }
        }
        for (path, outcome) in observed.read_links {
            let name = redactor.text(&path);
            match outcome {
                Ok(target) => {
                    let target = redactor.name(&path, &target);
                    manifest.links.insert(name, target);
                }
                Err(failure) => {
                    manifest.failed_links.insert(name, failure);
                }
            }
        }
        Recording {
            manifest,
            contents,
            fresh,
        }
    }
}

/// Shows `redactor` every path, name and file of the observations.
fn learn(observed: &Observations, redactor: &mut Redactor) {
    for (path, outcome) in &observed.reads {
        redactor.learn_path(path);
        if let Ok(bytes) = outcome {
            redactor.learn_contents(path, bytes);
        }
    }
    for (path, outcomes) in &observed.fresh {
        redactor.learn_path(path);
        for bytes in outcomes.iter().flatten() {
            redactor.learn_contents(path, bytes);
        }
    }
    for (path, outcome) in &observed.listings {
        redactor.learn_path(path);
        for name in outcome.iter().flatten() {
            redactor.learn_path(name);
        }
    }
    let links = observed.read_links.iter();
    for (path, outcome) in links {
        redactor.learn_path(path);
        if let Ok(target) = outcome {
            redactor.learn_path(target);
        }
    }
    for (path, node) in &observed.nodes {
        redactor.learn_path(path);
        if let Node::Link(target) = node {
            redactor.learn_path(target);
        }
    }
    let probed = observed
        .exists
        .keys()
        .chain(observed.space.keys())
        .chain(observed.writable.keys())
        .chain(observed.mount_ids.keys());
    for path in probed {
        redactor.learn_path(path);
    }
}

/// The number of the content of each outcome: the same for the same content, from 0 in the order
/// they appear.
fn versions(outcomes: &[Outcome<Vec<u8>>]) -> Vec<Outcome<usize>> {
    let mut seen: Vec<&[u8]> = Vec::new();
    outcomes
        .iter()
        .map(|outcome| match outcome {
            Ok(bytes) => Ok(seen
                .iter()
                .position(|known| known == bytes)
                .unwrap_or_else(|| {
                    seen.push(bytes);
                    seen.len() - 1
                })),
            Err(failure) => Err(*failure),
        })
        .collect()
}

/// `map` with each path redacted.
fn rekey<V>(map: BTreeMap<String, V>, redactor: &Redactor) -> BTreeMap<String, V> {
    map.into_iter()
        .map(|(path, value)| (redactor.text(&path), value))
        .collect()
}
