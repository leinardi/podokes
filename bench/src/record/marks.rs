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

use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

use machine::places::PlaceIdentity;
use serde::{Deserialize, Serialize};

use super::PlaceInfo;
use crate::{
    file::RunId,
    files::{CappedReadError, read_capped, replace},
    test::Kind,
};

/// The file in the application's data directory.
const FILE: &str = "history.json";
const FORMAT: u32 = 1;
/// The largest one that is read: a long note is 2 kB.
const MAX: u64 = 16 << 20;
/// The most characters of a note.
pub const LONGEST_NOTE: usize = 500;

/// Why the notes and the baselines cannot be read. Their file is left as it is.
#[derive(Debug, thiserror::Error)]
pub enum MarksError {
    /// A newer Podokes wrote it.
    #[error("the notes and baselines have the newer format {0}")]
    Newer(u32),
    /// The file cannot be read, or is too large.
    #[error("the notes and baselines cannot be read: {0}")]
    Read(#[from] CappedReadError),
    /// The file holds something else.
    #[error("the notes and baselines are not understood: {0}")]
    NotUnderstood(#[from] serde_json::Error),
}

/// Where a baseline counts: what a record is compared with to tell whether its run was in the same place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkedPlace {
    /// The filesystem.
    pub identity: PlaceIdentity,
    /// Whether it is the application's own storage.
    pub is_own_storage: bool,
    /// The folder that is reached indirectly: every one is on the mount of the portal.
    pub folder: Option<String>,
}

impl From<&PlaceInfo> for MarkedPlace {
    fn from(place: &PlaceInfo) -> Self {
        Self {
            identity: place.identity.clone(),
            is_own_storage: place.is_own_storage,
            folder: place.is_indirect().then(|| place.path.clone()),
        }
    }
}

/// A kind of test, whatever its settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarkedKind {
    /// A quick test.
    Quick,
    /// Block sizes.
    BlockSizes,
    /// A sustained write.
    SustainedWrite,
}

impl From<Kind> for MarkedKind {
    fn from(kind: Kind) -> Self {
        match kind {
            Kind::Quick(_) => Self::Quick,
            Kind::BlockSizes => Self::BlockSizes,
            Kind::SustainedWrite(_) => Self::SustainedWrite,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Baseline {
    place: MarkedPlace,
    kind: MarkedKind,
    run: RunId,
}

/// `history.json`: what belongs to the results and was not measured, their notes and which are baselines.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marks {
    format: u32,
    /// Whether no baseline can be missing here, so that old results that are none may be deleted. It cannot be
    /// told of a file that was made beside older records, since one before it may have been lost.
    #[serde(default)]
    knows_every_baseline: bool,
    #[serde(default)]
    notes: BTreeMap<RunId, String>,
    #[serde(default)]
    baselines: Vec<Baseline>,
}

/// Only the version of the file, which is read before the rest.
#[derive(Deserialize)]
struct Format {
    format: u32,
}

impl Marks {
    /// Those of a new file.
    #[must_use]
    pub const fn new(knows_every_baseline: bool) -> Self {
        Self {
            format: FORMAT,
            knows_every_baseline,
            notes: BTreeMap::new(),
            baselines: Vec::new(),
        }
    }

    /// Those in the application's data directory `data`; `None` without a file.
    ///
    /// # Errors
    ///
    /// The file is there and cannot be used.
    pub fn read(data: &Path) -> Result<Option<Self>, MarksError> {
        let text = match read_capped(&path(data), MAX) {
            Ok(text) => text,
            Err(CappedReadError::Io(error)) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
        };
        let Format { format } = serde_json::from_slice(&text)?;
        if format > FORMAT {
            return Err(MarksError::Newer(format));
        }
        let mut marks: Self = serde_json::from_slice(&text)?;
        for note in marks.notes.values_mut() {
            *note = clean(note);
        }
        Ok(Some(marks))
    }

    pub(super) fn write(&self, data: &Path) -> io::Result<()> {
        replace(&path(data), &serde_json::to_vec_pretty(self)?)
    }

    /// The note of `run`.
    #[must_use]
    pub fn note(&self, run: &RunId) -> Option<&str> {
        self.notes.get(run).map(String::as_str)
    }

    /// Whether `run` is the baseline of its place.
    #[must_use]
    pub fn is_baseline(&self, run: &RunId) -> bool {
        self.baselines.iter().any(|baseline| baseline.run == *run)
    }

    /// The baseline of `place` for tests of `kind`.
    #[must_use]
    pub fn baseline(&self, place: &MarkedPlace, kind: MarkedKind) -> Option<&RunId> {
        self.baselines
            .iter()
            .find(|baseline| baseline.place == *place && baseline.kind == kind)
            .map(|baseline| &baseline.run)
    }

    /// Whether no baseline can be missing here.
    #[must_use]
    pub const fn knows_every_baseline(&self) -> bool {
        self.knows_every_baseline
    }

    pub(super) const fn know_every_baseline(&mut self) {
        self.knows_every_baseline = true;
    }

    /// Gives `run` the note `text`, or none when nothing is left of it.
    pub(super) fn set_note(&mut self, run: &RunId, text: &str) {
        let note = clean(text);
        if note.is_empty() {
            self.notes.remove(run);
        } else {
            self.notes.insert(run.clone(), note);
        }
    }

    /// Makes `run` the baseline of `place` for tests of `kind`, in the place of an earlier one.
    pub(super) fn set_baseline(&mut self, place: MarkedPlace, kind: MarkedKind, run: &RunId) {
        self.baselines
            .retain(|baseline| baseline.place != place || baseline.kind != kind);
        self.baselines.push(Baseline {
            place,
            kind,
            run: run.clone(),
        });
    }

    pub(super) fn remove_baseline(&mut self, run: &RunId) {
        self.baselines.retain(|baseline| baseline.run != *run);
    }

    /// Forgets everything of `runs`. Gives whether there was something.
    pub(super) fn forget(&mut self, runs: &[&RunId]) -> bool {
        let before = (self.notes.len(), self.baselines.len());
        self.notes.retain(|run, _| !runs.contains(&run));
        self.baselines
            .retain(|baseline| !runs.contains(&&baseline.run));
        before != (self.notes.len(), self.baselines.len())
    }
}

/// `text` as a note: one line without what controls a terminal, a line or the direction of the text, and not
/// too long. Lines and columns that were pasted keep a space between them.
#[must_use]
pub fn clean(text: &str) -> String {
    let is_break = |character: char| {
        character.is_control() && character.is_whitespace()
            || matches!(character, '\u{2028}' | '\u{2029}')
    };
    let text = text
        .split(is_break)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let is_kept = |character: &char| {
        !character.is_control()
            && !matches!(
                character,
                '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
            )
    };
    let kept: String = text.chars().filter(is_kept).take(LONGEST_NOTE).collect();
    kept.trim().to_owned()
}

fn path(data: &Path) -> PathBuf {
    data.join(FILE)
}
