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
// From machine/src/capture.rs of Cautes at f5f54ab, adapted.

//! The capture of a machine, and the checks it passes before it leaves the machine.
//!
//! A capture is a redacted recording of what a reader reads, and the snapshot of its replay. It can
//! be published once [`Capture::check`] has found no private value in it ([`crate::validate`]) and has
//! seen it replay to its snapshot. Everything here only reads: writing is the caller's.

use std::{fmt, path::PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::{
    identity::Identity,
    inventory::Inventory,
    recording::{Recorder, Recording},
    redact::{Mapping, Redactor},
    root::{Fakes, Root},
    validate::{self, Finding},
};

/// A machine to capture, and what is known of its private values besides what it says itself.
#[derive(Debug)]
pub struct Source {
    base: PathBuf,
    fakes: Fakes,
    own_storage: String,
    identity: Identity,
    private_list: String,
    mapping: Mapping,
    hides_places: bool,
}

/// What [`Source::record`] gives.
#[derive(Debug)]
pub struct Capture {
    /// The redacted recording.
    pub recording: Recording,
    /// The snapshot of its replay, as JSON ([`to_json`]).
    pub snapshot: String,
    /// The placeholders handed out, for a second capture that is compared with this one.
    pub mapping: Mapping,
    inventory: Inventory,
}

impl Source {
    /// The machine whose `/` is the directory `base`. `own_storage` is the directory where the
    /// application keeps its data.
    #[must_use]
    pub fn new(base: impl Into<PathBuf>, own_storage: impl Into<String>) -> Self {
        let base = base.into();
        Self {
            identity: Identity::read(&Root::live(&base)),
            base,
            fakes: Fakes::default(),
            own_storage: own_storage.into(),
            private_list: String::new(),
            mapping: Mapping::default(),
            hides_places: false,
        }
    }

    /// Gives `fakes` instead of the real outcomes.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn with_fakes(mut self, fakes: Fakes) -> Self {
        self.fakes = fakes;
        self
    }

    /// Checks also for the values of `list`, one on each line.
    #[must_use]
    pub fn with_private_list(mut self, list: impl Into<String>) -> Self {
        self.private_list = list.into();
        self
    }

    /// Continues the placeholders of an earlier capture.
    #[must_use]
    pub fn with_mapping(mut self, mapping: Mapping) -> Self {
        self.mapping = mapping;
        self
    }

    /// Replaces also what the user calls the places: the folders of their paths and the labels of their volumes.
    #[must_use]
    pub const fn without_place_names(mut self) -> Self {
        self.hides_places = true;
        self
    }

    /// The names of the computer and its user.
    #[must_use]
    pub const fn identity(&self) -> &Identity {
        &self.identity
    }

    /// Adds the login name `login`, and its home directory if the machine tells it: a user this
    /// process does not run as.
    #[must_use]
    pub fn with_login(mut self, login: &str) -> Self {
        self.identity.add_account(&Root::live(&self.base), login);
        self
    }

    /// Adds the home directory `home`.
    #[must_use]
    pub fn with_home(mut self, home: &str) -> Self {
        self.identity.add_home(home);
        self
    }

    /// Records what `read` reads, redacts it and takes the snapshot of the replay.
    ///
    /// # Errors
    ///
    /// [`CheckError::Changed`] when the redacted recording does not give what the machine gave but
    /// for its private values; [`CheckError::Json`] when what `read` gives does not serialise.
    pub fn record<S: Serialize>(
        &self,
        read: impl Fn(&Root, &str) -> S,
    ) -> Result<Capture, CheckError> {
        let recorder = Recorder::with(self.base.clone(), self.fakes.clone());
        let seen = to_value(&read(recorder.root(), &self.own_storage))?;
        let mut redactor = Redactor::new(&self.identity, self.mapping.clone());
        if self.hides_places {
            redactor.hide_places();
        }
        // What an earlier capture knew to be private is so here too, where nothing may say it.
        redactor.learn_mapped();
        let recording = recorder.finish(&self.own_storage, &mut redactor);

        let replayed = read(&recording.clone().into_root(), recording.own_storage());
        if redactor.json(seen) != to_value(&replayed)? {
            return Err(CheckError::Changed);
        }
        let live = Root::live(&self.base);
        let mut inventory = Inventory::gather(&live, &self.identity);
        inventory.add_list(&self.private_list);
        if self.hides_places {
            inventory.add_places(&live, &self.own_storage);
        }
        Ok(Capture {
            snapshot: to_json(&replayed)?,
            recording,
            mapping: redactor.into_mapping(),
            inventory,
        })
    }
}

impl Capture {
    /// The checks before a capture leaves the machine: `written`, its recording as read back from
    /// where it was written, and its snapshot hold no private value and no identifier of a suspect
    /// shape; `written` is the recording, and replays with `read` to the snapshot.
    ///
    /// # Errors
    ///
    /// The first check that fails.
    pub fn check<S: Serialize>(
        &self,
        written: Recording,
        read: impl Fn(&Root, &str) -> S,
    ) -> Result<(), CheckError> {
        let findings = validate::check(&written, &self.snapshot, &self.inventory);
        if !findings.is_empty() {
            return Err(CheckError::Findings(findings));
        }
        if written != self.recording {
            return Err(CheckError::NotWritten);
        }
        let own_storage = written.own_storage().to_owned();
        if to_json(&read(&written.into_root(), &own_storage))? != self.snapshot {
            return Err(CheckError::Replay);
        }
        Ok(())
    }
}

/// Why a capture must not leave the machine.
#[derive(Debug)]
pub enum CheckError {
    /// It holds what must not be published.
    Findings(Vec<Finding>),
    /// Redaction changed more than the private values.
    Changed,
    /// The recording read back is not the recording that was written.
    NotWritten,
    /// The recording does not replay to its snapshot.
    Replay,
    /// The snapshot does not serialise.
    Json(serde_json::Error),
}

impl fmt::Display for CheckError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Findings(findings) => {
                formatter.write_str("the capture holds what must not be published:")?;
                for finding in findings {
                    write!(formatter, "\n  {finding}")?;
                }
                Ok(())
            }
            Self::Changed => {
                formatter.write_str("the redacted recording does not give what the machine gave")
            }
            Self::NotWritten => {
                formatter.write_str("the recording read back is not the one written")
            }
            Self::Replay => formatter.write_str("the recording does not replay to its snapshot"),
            Self::Json(_) => formatter.write_str("the snapshot does not serialise"),
        }
    }
}

impl std::error::Error for CheckError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(source) => Some(source),
            Self::Findings(_) | Self::Changed | Self::NotWritten | Self::Replay => None,
        }
    }
}

fn to_value(value: &impl Serialize) -> Result<Value, CheckError> {
    serde_json::to_value(value).map_err(CheckError::Json)
}

/// `value` as pretty JSON with a final newline: how a snapshot is written beside its recording.
///
/// # Errors
///
/// [`CheckError::Json`] if it does not serialise.
pub fn to_json(value: &impl Serialize) -> Result<String, CheckError> {
    let mut json = serde_json::to_string_pretty(value).map_err(CheckError::Json)?;
    json.push('\n');
    Ok(json)
}
