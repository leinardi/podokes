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

//! Whether the sandbox shows of the machine what the host shows.
//!
//! Two snapshots are compared, taken by the same tool with one [`Mapping`](crate::redact::Mapping), so
//! that a private value has the same placeholder in both. What must be equal is every place below the
//! folders both see, with the drive behind it, the model of that drive, its link and its hint. What
//! changes from moment to moment is left out: free space, counters, load, and the rate a PCI Express
//! link has now, which some drives lower while they are idle.
//!
//! The application's own storage is somewhere else in the sandbox, so it is reported and decides
//! nothing. A place that should be there and is missing on both sides would go unnoticed: such places
//! are named to the comparison ([`RequiredPlace`]).

use std::{collections::BTreeSet, fmt};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{places, reading::Reading, redact::Redactor};

/// A place both snapshots must have. It holds private values until it is
/// [redacted](RequiredPlace::redacted).
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum RequiredPlace {
    /// A filesystem with a UUID.
    Uuid {
        /// Where it is mounted.
        mount_point: String,
        /// Its UUID.
        uuid: String,
    },
    /// A filesystem without one, such as a network share.
    Source {
        /// Where it is mounted.
        mount_point: String,
        /// Its type, as the kernel names it.
        file_system: String,
        /// What is mounted.
        source: String,
    },
}

impl fmt::Debug for RequiredPlace {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("RequiredPlace(..)")
    }
}

impl RequiredPlace {
    /// The place with the placeholders of `redactor` for its private values.
    #[must_use]
    pub fn redacted(self, redactor: &mut Redactor) -> Self {
        match self {
            Self::Uuid { mount_point, uuid } => {
                // First, because the mount point of a drive without a label is its UUID.
                let uuid = redactor.uuid(&uuid);
                Self::Uuid {
                    mount_point: redactor.text(&mount_point),
                    uuid,
                }
            }
            Self::Source {
                mount_point,
                file_system,
                source,
            } => {
                let source = redactor.share(&source);
                Self::Source {
                    mount_point: redactor.text(&mount_point),
                    file_system,
                    source,
                }
            }
        }
    }

    fn mount_point(&self) -> &str {
        match self {
            Self::Uuid { mount_point, .. } | Self::Source { mount_point, .. } => mount_point,
        }
    }

    /// Whether `mount` is what the place asks for.
    fn is(&self, mount: &SeenMount) -> bool {
        match self {
            Self::Uuid { uuid, .. } => mount.identity == json!({ "file_system": uuid }),
            Self::Source {
                file_system,
                source,
                ..
            } => mount.file_system == *file_system && mount.source == *source,
        }
    }
}

/// What two snapshots say of each other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Comparison {
    /// The result.
    pub outcome: Outcome,
    /// The places that were compared, by their mount points.
    pub places: Vec<String>,
    /// What differs between them.
    pub differences: Vec<Difference>,
    /// The required places that are not as asked for.
    pub required: Vec<Missing>,
    /// The application's own storage on each side, for the reader: it decides nothing.
    pub own_storage: OwnStorage,
}

/// The result of a comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The sandbox shows what the host shows.
    Equal,
    /// It does not, or a required place is not there.
    Different,
    /// There was no place to compare, which proves nothing.
    Inconclusive,
}

/// A side of the comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The computer itself.
    Host,
    /// The inside of the Flatpak.
    Sandbox,
}

/// A value the two sides do not agree on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Difference {
    /// The mount point of the place.
    pub place: String,
    /// What differs: `mount` when a side does not have the place, or cannot say what is mounted.
    pub field: String,
    /// What the host says, null for nothing.
    pub host: Value,
    /// What the sandbox says, null for nothing.
    pub sandbox: Value,
}

/// A required place that a side does not have as it was asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Missing {
    /// The mount point.
    pub place: String,
    /// The side.
    pub side: Side,
    /// Whether something else is mounted there.
    pub is_another: bool,
}

/// The application's own storage on each side, null where there is none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OwnStorage {
    /// On the host.
    pub host: Value,
    /// In the sandbox.
    pub sandbox: Value,
}

/// Why two texts are not compared.
#[derive(Debug, thiserror::Error)]
pub enum CompareError {
    /// A text is not a snapshot.
    #[error("not a snapshot")]
    NotASnapshot(#[from] serde_json::Error),
    /// The first is not of a host, or the second not of a sandbox.
    #[error("not a snapshot of the host and one of the sandbox")]
    WrongSides,
    /// The places or the drives of a snapshot could not be read.
    #[error("a snapshot has no list of places or drives")]
    NoList,
}

/// What is read of a [`Snapshot`](crate::Snapshot).
#[derive(Deserialize)]
struct Seen {
    flatpak: bool,
    places: Reading<Vec<SeenPlace>>,
    drives: Reading<Vec<SeenDrive>>,
}

#[derive(Deserialize)]
struct SeenPlace {
    path: String,
    is_own_storage: bool,
    mount: Reading<SeenMount>,
}

#[derive(Deserialize)]
struct SeenMount {
    identity: Value,
    file_system: String,
    source: String,
    behind: Value,
}

#[derive(Deserialize)]
struct SeenDrive {
    name: String,
    model: Value,
    link: Value,
    hint: Value,
}

/// Compares the snapshot `host` with the snapshot `sandbox`, both as JSON. The places of `required`
/// are redacted as the snapshots are.
///
/// # Errors
///
/// A [`CompareError`] when they are not the two snapshots, or one lists nothing.
pub fn compare(
    host: &str,
    sandbox: &str,
    required: &[RequiredPlace],
) -> Result<Comparison, CompareError> {
    let host = SideView::parse(host)?;
    let sandbox = SideView::parse(sandbox)?;
    if host.is_flatpak || !sandbox.is_flatpak {
        return Err(CompareError::WrongSides);
    }
    let places: BTreeSet<&str> = host.comparable().chain(sandbox.comparable()).collect();
    let differences: Vec<Difference> = places
        .iter()
        .flat_map(|place| differences(place, &host, &sandbox))
        .collect();
    let required: Vec<Missing> = required
        .iter()
        .flat_map(|place| {
            [(Side::Host, &host), (Side::Sandbox, &sandbox)]
                .into_iter()
                .filter_map(|(side, view)| missing(place, side, view))
        })
        .collect();
    let outcome = if !differences.is_empty() || !required.is_empty() {
        Outcome::Different
    } else if places.is_empty() {
        Outcome::Inconclusive
    } else {
        Outcome::Equal
    };
    Ok(Comparison {
        outcome,
        places: places.into_iter().map(str::to_owned).collect(),
        differences,
        required,
        own_storage: OwnStorage {
            host: host.own_storage(),
            sandbox: sandbox.own_storage(),
        },
    })
}

/// One snapshot, with its lists.
struct SideView {
    is_flatpak: bool,
    places: Vec<SeenPlace>,
    drives: Vec<SeenDrive>,
}

impl SideView {
    fn parse(json: &str) -> Result<Self, CompareError> {
        let seen: Seen = serde_json::from_str(json)?;
        let (Reading::Value(places), Reading::Value(drives)) = (seen.places, seen.drives) else {
            return Err(CompareError::NoList);
        };
        Ok(Self {
            is_flatpak: seen.flatpak,
            places,
            drives,
        })
    }

    /// The mount points below the folders both sides see.
    fn comparable(&self) -> impl Iterator<Item = &str> {
        self.places
            .iter()
            .filter(|place| !place.is_own_storage)
            .map(|place| place.path.as_str())
            .filter(|path| places::is_below_permitted(path))
    }

    /// What is mounted at `path`, if that is known.
    fn mount(&self, path: &str) -> Option<&SeenMount> {
        self.places
            .iter()
            .find(|place| !place.is_own_storage && place.path == path)
            .and_then(|place| place.mount.value())
    }

    /// What has to be equal of `mount`, by name.
    fn stable(&self, mount: &SeenMount) -> [(&'static str, Value); 7] {
        let drive = mount
            .behind
            .pointer("/drive/name")
            .and_then(Value::as_str)
            .and_then(|name| self.drives.iter().find(|drive| drive.name == name));
        let of_drive = |value: fn(&SeenDrive) -> Value| drive.map_or(Value::Null, value);
        [
            ("identity", mount.identity.clone()),
            ("file_system", mount.file_system.as_str().into()),
            ("source", mount.source.as_str().into()),
            ("behind", mount.behind.clone()),
            ("model", of_drive(|drive| drive.model.clone())),
            ("link", of_drive(|drive| without_current(&drive.link))),
            ("hint", of_drive(|drive| drive.hint.clone())),
        ]
    }

    fn own_storage(&self) -> Value {
        self.places
            .iter()
            .find(|place| place.is_own_storage)
            .map_or(Value::Null, |place| {
                json!({
                    "path": place.path,
                    "behind": place.mount.value().map(|mount| &mount.behind),
                })
            })
    }
}

/// `link` without the rate a PCI Express link has now.
fn without_current(link: &Value) -> Value {
    match link {
        Value::Object(fields) => fields
            .iter()
            .filter(|(name, _)| *name != "current")
            .map(|(name, field)| (name.clone(), without_current(field)))
            .collect(),
        Value::Array(items) => items.iter().map(without_current).collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => link.clone(),
    }
}

/// What the two sides do not agree on at `place`.
fn differences(place: &str, host: &SideView, sandbox: &SideView) -> Vec<Difference> {
    let difference = |field: &str, host: Value, sandbox: Value| Difference {
        place: place.to_owned(),
        field: field.to_owned(),
        host,
        sandbox,
    };
    let source =
        |mount: Option<&SeenMount>| mount.map_or(Value::Null, |mount| mount.source.as_str().into());
    match (host.mount(place), sandbox.mount(place)) {
        (Some(on_host), Some(in_sandbox)) => host
            .stable(on_host)
            .into_iter()
            .zip(sandbox.stable(in_sandbox))
            .filter(|((_, on_host), (_, in_sandbox))| on_host != in_sandbox)
            .map(|((field, on_host), (_, in_sandbox))| difference(field, on_host, in_sandbox))
            .collect(),
        // Also when neither knows: nothing was compared then.
        (on_host, in_sandbox) => vec![difference("mount", source(on_host), source(in_sandbox))],
    }
}

/// What is wrong with the required `place` on `side`.
fn missing(place: &RequiredPlace, side: Side, view: &SideView) -> Option<Missing> {
    let mount = view.mount(place.mount_point());
    (!mount.is_some_and(|mount| place.is(mount))).then(|| Missing {
        place: place.mount_point().to_owned(),
        side,
        is_another: mount.is_some(),
    })
}
