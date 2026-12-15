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
// From machine/src/redact.rs of Cautes at f5f54ab, adapted.

//! Redaction of a recording: what identifies the computer, its user or its drives is removed before
//! a recording leaves the machine.
//!
//! Allow-list first: only the files a reader opened are in a recording at all; of a udev data file
//! only the properties the readers use are kept, of the options of a filesystem only those that say
//! how it stores data, of a drive's ATA information only the model, and of `/proc/stat` only the row of
//! the whole processor. Then every private value is
//! replaced, by the same placeholder wherever it appears, so that the readers draw the same relations
//! from a redacted recording:
//!
//! | Value | Learned from | Placeholder |
//! | --- | --- | --- |
//! | The host name | [`Identity`] | `redacted-host` |
//! | The login name, and the name of the home directory | [`Identity`] | `USER` |
//! | The serial number of a drive, its `wwid`, `eui` and `nguid` | sysfs, the VPD page `0x80`, udev | `REDACTED-SERIAL-<n>` |
//! | The UUID of a filesystem, a partition, a namespace or a device-mapper device | sysfs, udev, any text of that form | `REDACTED-UUID-<n>` |
//! | The server and the source of a network share | the mount table | `REDACTED-SERVER-<n>`, `REDACTED-SHARE-<n>` |
//! | A ZFS pool and its datasets, and where they are mounted, but for a first folder that every system has | the mount table | `REDACTED-DATASET-<n>` for each folder |
//! | A long hexadecimal number, such as a checksum | any text of that form | `REDACTED-ID-<n>` |
//! | The path of a mount that is no place, below its first folder: it names a package, a container or a service | the mount table | `REDACTED-PATH-<n>` for each folder |
//! | A MAC address | any text of that form | `REDACTED-MAC-<n>` |
//!
//! With [`Redactor::hide_places`] also what the user calls the places is replaced, by `REDACTED-PLACE-<n>` for each name:
//! the folders of their paths and of what is mounted there, but for those that every system has, and the labels of the
//! volumes. A label can be a word of the model of a drive, so it is only replaced where it is the label.
//!
//! Names are not replaced in the paths and the attributes of `/sys` and `/proc`, where a word equal
//! to one is the kernel's; the names of device-mapper devices are the exception. Without `hide_places` the
//! labels are kept, since the interface shows them. [`crate::validate`] checks the result on its own.

use std::{cmp::Reverse, collections::BTreeMap, fmt};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    drive_id,
    identity::Identity,
    load,
    mountinfo::{self, Line, Mount},
    places, udev,
    validate::{self, Shape},
};

/// What the host name is replaced with.
const HOST_NAME: &str = "redacted-host";
/// What the login name is replaced with.
const LOGIN: &str = "USER";
/// What stands for a file that is not text: it is none either, so a reader draws the same conclusion.
const NOT_TEXT: &[u8] = &[0xFF];
/// The field of a snapshot that has the label of a volume.
pub(crate) const LABEL: &str = "label";
/// The shortest value replaced inside a longer word: a shorter one is replaced as a whole word only.
const UNBOUNDED: usize = 8;
/// The shortest hexadecimal run that is replaced: a container's or a checksum's.
const HEX_RUN: usize = 32;

/// A kind of private value, each with its own numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Serial,
    Uuid,
    Server,
    Share,
    Id,
    Mac,
    Path,
    Dataset,
    Place,
}

impl Kind {
    const fn label(self) -> &'static str {
        match self {
            Self::Serial => "SERIAL",
            Self::Uuid => "UUID",
            Self::Server => "SERVER",
            Self::Share => "SHARE",
            Self::Id => "ID",
            Self::Mac => "MAC",
            Self::Path => "PATH",
            Self::Dataset => "DATASET",
            Self::Place => "PLACE",
        }
    }
}

/// The numbers handed out to private values. Two captures that share it give the same value the same
/// placeholder. It holds the values themselves: it is never committed or printed.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Mapping {
    numbers: BTreeMap<Kind, BTreeMap<String, usize>>,
}

impl Mapping {
    /// The placeholder of `value`, the same for the same value.
    fn placeholder(&mut self, kind: Kind, value: String) -> String {
        let numbers = self.numbers.entry(kind).or_default();
        let next = numbers.len() + 1;
        let number = *numbers.entry(value).or_insert(next);
        format!("REDACTED-{}-{number}", kind.label())
    }

    /// The placeholder `value` has already.
    fn known(&self, kind: Kind, value: &str) -> Option<String> {
        let number = self.numbers.get(&kind)?.get(value)?;
        Some(format!("REDACTED-{}-{number}", kind.label()))
    }
}

impl fmt::Debug for Mapping {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let counts = self
            .numbers
            .iter()
            .map(|(kind, values)| (kind, values.len()));
        formatter.debug_map().entries(counts).finish()
    }
}

/// How a private value is replaced.
#[derive(Clone, PartialEq, Eq)]
struct Replacement {
    placeholder: String,
    /// Only where no letter or digit is next to it.
    whole_word: bool,
    /// A name, which is left alone where the kernel chooses the words.
    is_name: bool,
}

/// Redacts one recording. It learns the private values first, then replaces them.
pub struct Redactor {
    mapping: Mapping,
    /// What is replaced, the longest text first.
    replacements: BTreeMap<(Reverse<usize>, String), Replacement>,
    /// Where the application keeps its data, and whether the machine is seen from inside a Flatpak: they
    /// decide which mounts are places.
    own_storage: String,
    is_flatpak: bool,
    /// Whether the names that the user gave the places are replaced too.
    hides_places: bool,
}

impl fmt::Debug for Redactor {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Redactor")
            .field("mapping", &self.mapping)
            .finish_non_exhaustive()
    }
}

impl Redactor {
    /// A redactor that knows the names of `identity` and continues the numbers of `mapping`.
    #[must_use]
    pub fn new(identity: &Identity, mapping: Mapping) -> Self {
        let mut redactor = Self {
            mapping,
            replacements: BTreeMap::new(),
            own_storage: String::new(),
            is_flatpak: false,
            hides_places: false,
        };
        if let Some(host) = identity.host() {
            redactor.add_name(host, HOST_NAME);
        }
        let home_names = identity
            .homes()
            .filter_map(|home| home.rsplit('/').next())
            .filter(|name| !name.is_empty());
        for login in identity.logins().chain(home_names) {
            redactor.add_name(login, LOGIN);
        }
        redactor
    }

    /// Replaces also what the user calls the places: the folders of their paths and the labels of their volumes.
    pub const fn hide_places(&mut self) {
        self.hides_places = true;
    }

    /// Learns every private value of the mapping, also those that are not in what is redacted now.
    pub fn learn_mapped(&mut self) {
        for (kind, values) in self.mapping.numbers.clone() {
            for value in values.into_keys() {
                match kind {
                    Kind::Share => self.learn_share(&value),
                    // A name, which the kernel can also use for something else.
                    Kind::Server => {
                        let placeholder = self.mapping.placeholder(kind, value.clone());
                        self.add_name(&value, &placeholder);
                    }
                    Kind::Serial | Kind::Uuid | Kind::Id | Kind::Mac => self.learn(kind, &value),
                    // Private as the path of such a mount only: the sandbox has `/media` as one. And the name of
                    // a place is one only there and as a label.
                    Kind::Path | Kind::Place => {}
                    Kind::Dataset => self.learn_dataset(&value),
                }
            }
        }
    }

    /// The placeholder of the UUID `uuid` of a filesystem, in any of its forms.
    pub fn uuid(&mut self, uuid: &str) -> String {
        self.learn(Kind::Uuid, uuid);
        self.text(uuid.trim())
    }

    /// The placeholder of the network share `source`, written without the escapes of the mount table.
    pub fn share(&mut self, source: &str) -> String {
        self.learn_share(&mountinfo::escape(source));
        self.text(source)
    }

    /// The numbers handed out so far, for the next capture.
    #[must_use]
    pub fn into_mapping(self) -> Mapping {
        self.mapping
    }

    /// Says how the machine is seen: with the application's data in `own_storage`, and from inside a
    /// Flatpak or not. Without it, it is seen from outside.
    pub(crate) fn set_view(&mut self, own_storage: &str, is_flatpak: bool) {
        own_storage.clone_into(&mut self.own_storage);
        self.is_flatpak = is_flatpak;
    }

    /// Learns the values that have an identifier's form in the path or name `path`.
    pub fn learn_path(&mut self, path: &str) {
        self.learn_shapes(path);
    }

    /// Learns the private values the file `path` holds.
    pub fn learn_contents(&mut self, path: &str, contents: &[u8]) {
        let name = path.rsplit('/').next().unwrap_or_default();
        let text = String::from_utf8_lossy(contents);
        if path.starts_with(udev::DATA) {
            for (key, value) in text.lines().filter_map(udev::property) {
                match key {
                    "ID_SERIAL_SHORT" | "ID_WWN" | "ID_WWN_WITH_EXTENSION" => {
                        self.learn(Kind::Serial, value);
                    }
                    "ID_FS_UUID" | "ID_FS_UUID_SUB" | "ID_PART_ENTRY_UUID"
                    | "ID_PART_TABLE_UUID" => self.learn(Kind::Uuid, value),
                    "DM_UUID" => self.learn_dm_uuid(value),
                    udev::FS_LABEL if self.hides_places && !value.is_empty() => {
                        self.mapping.placeholder(Kind::Place, value.to_owned());
                    }
                    _ => {}
                }
            }
        } else if path == mountinfo::PATH {
            for line in text.lines().filter_map(Line::parse) {
                if line.is_network() {
                    self.learn_share(line.source);
                } else if line.fs_type == "zfs" {
                    self.learn_dataset(line.source);
                    self.learn_dataset(line.mount_point);
                }
            }
            self.learn_hidden_mounts(&text);
            if self.hides_places {
                self.learn_places(&text);
            }
            for line in text.lines() {
                self.learn_shapes(line);
            }
        } else if path.ends_with("/dm/uuid") {
            self.learn_dm_uuid(text.trim());
        } else if name == "vpd_pg80" {
            if let Some(serial) = drive_id::serial_page(contents) {
                self.learn(Kind::Serial, serial);
            }
        } else if matches!(name, "serial" | "wwid" | "eui" | "nguid" | "cid") {
            self.learn(Kind::Serial, &text);
        } else if name == "uuid" {
            self.learn(Kind::Uuid, &text);
        } else if !is_binary_page(name) {
            self.learn_shapes(&text);
        }
    }

    /// `text`, a path or a value, with every private value replaced.
    #[must_use]
    pub fn text(&self, text: &str) -> String {
        self.replace(text, is_kernel_place(text))
    }

    /// `name`, an entry of the directory `path` or the target of the link `path`, with every private
    /// value replaced.
    pub(crate) fn name(&self, path: &str, name: &str) -> String {
        self.replace(name, is_kernel_place(path))
    }

    /// The redacted contents of the file `path`.
    #[must_use]
    pub fn contents(&self, path: &str, contents: &[u8]) -> Vec<u8> {
        let name = path.rsplit('/').next().unwrap_or_default();
        match name {
            "vpd_pg80" => {
                let serial = drive_id::serial_page(contents).unwrap_or_default();
                return drive_id::with_serial(contents, &self.replace(serial, true));
            }
            // It identifies the drive and nothing else; no reader needs it.
            "vpd_pg83" => return drive_id::with_serial(contents, ""),
            "vpd_pg89" => return drive_id::model_only(contents),
            _ => {}
        }
        if path == load::PATH {
            return lines(contents, |line| {
                line.starts_with(load::TOTAL).then(|| line.to_owned())
            });
        }
        if path.starts_with(udev::DATA) {
            lines(contents, |line| {
                let (key, value) = udev::property(line)?;
                if !udev::PROPERTIES.contains(&key) {
                    return None;
                }
                // A partition's type is public, and has the form of a UUID.
                if key == udev::PARTITION_TYPE {
                    return Some(line.to_owned());
                }
                let value = if key == udev::FS_LABEL {
                    self.label(value)
                } else {
                    self.replace(value, false)
                };
                Some(format!("E:{key}={value}"))
            })
        } else if path == mountinfo::PATH {
            let table = String::from_utf8_lossy(contents);
            let shown = self.shown(&table);
            lines(contents, |line| {
                let mount = Line::parse(line)?;
                let line = if shown.contains(&mount) {
                    let options = mountinfo::used_super_options(mount.super_options);
                    let super_options = &options.join(",");
                    Line {
                        super_options,
                        ..mount
                    }
                    .to_string()
                } else {
                    hide(&mount, &shown, |path| {
                        self.mapping.known(Kind::Path, path).unwrap_or_default()
                    })
                };
                Some(self.replace(&line, false))
            })
        } else if let Ok(text) = std::str::from_utf8(contents) {
            self.replace(text, has_fixed_words(path)).into_bytes()
        } else {
            NOT_TEXT.to_vec()
        }
    }

    /// `value` with every private value in its texts replaced.
    #[must_use]
    pub fn json(&self, value: Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.text(&text)),
            Value::Array(items) => items.into_iter().map(|item| self.json(item)).collect(),
            Value::Object(fields) => fields
                .into_iter()
                .map(|(name, field)| {
                    let field = match field.as_str().filter(|_| name == LABEL) {
                        Some(label) => Value::String(self.label(label)),
                        None => self.json(field),
                    };
                    (self.text(&name), field)
                })
                .collect(),
            Value::Null | Value::Bool(_) | Value::Number(_) => value,
        }
    }

    /// The label of a volume, redacted.
    fn label(&self, label: &str) -> String {
        let hidden = self.mapping.known(Kind::Place, label);
        hidden
            .filter(|_| self.hides_places)
            .unwrap_or_else(|| self.replace(label, false))
    }

    /// Learns a value of `kind`, unless it identifies nothing.
    fn learn(&mut self, kind: Kind, value: &str) {
        let value = value.trim();
        if identifies_nothing(value) {
            return;
        }
        let compact: String = value
            .chars()
            .filter(|character| *character != '-')
            .collect();
        let is_uuid = compact.len() == 32 && compact.bytes().all(|byte| byte.is_ascii_hexdigit());
        let normal = if is_uuid {
            compact.to_ascii_lowercase()
        } else {
            value.to_owned()
        };
        let kind = if is_uuid { Kind::Uuid } else { kind };
        let placeholder = self.mapping.placeholder(kind, normal.clone());
        let mut forms = vec![value.to_owned(), value.replace(' ', "_")];
        if is_uuid {
            let dashed = [0..8, 8..12, 12..16, 16..20, 20..32]
                .map(|range| normal.get(range).unwrap_or_default())
                .join("-");
            forms.extend([dashed, normal]);
        }
        for form in forms {
            for form in [form.to_ascii_lowercase(), form.to_ascii_uppercase(), form] {
                self.add(form, &placeholder, false);
            }
        }
    }

    /// Learns the UUID of a device-mapper device, `<owner>-<value>`. The owner tells LUKS from LVM and
    /// is kept, as is the name `cryptsetup` puts behind the UUID of a LUKS volume.
    fn learn_dm_uuid(&mut self, uuid: &str) {
        let Some((owner, rest)) = uuid.trim().split_once('-') else {
            self.learn(Kind::Uuid, uuid);
            return;
        };
        if owner == "CRYPT" {
            // CRYPT-LUKS2-<uuid without dashes>-<name>; CRYPT-PLAIN-<name> has none.
            let value = rest.split('-').nth(1).unwrap_or_default();
            if value.len() == 32 && value.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                self.learn(Kind::Uuid, value);
            }
        } else {
            self.learn(Kind::Uuid, rest);
        }
    }

    /// Learns the source of a network share, as it is in the mount table, and its server.
    fn learn_share(&mut self, source: &str) {
        let share = self.mapping.placeholder(Kind::Share, source.to_owned());
        let Some(server) = mountinfo::server(source) else {
            self.add(source.to_owned(), &share, false);
            return;
        };
        let host = self.mapping.placeholder(Kind::Server, server.to_owned());
        let placeholder = if source.starts_with("//") {
            format!("//{host}/{share}")
        } else {
            format!("{host}:/{share}")
        };
        self.add(mountinfo::unescape(source), &placeholder, false);
        self.add(source.to_owned(), &placeholder, false);
        self.add_name(server, &host);
    }

    /// Learns the paths of the mounts in the mount table `table` that are no place: packages, containers
    /// and services have mounts of their own, which say what is installed and running.
    fn learn_hidden_mounts(&mut self, table: &str) {
        let shown = self.shown(table);
        for line in table.lines().filter_map(Line::parse) {
            if !shown.contains(&line) {
                hide(&line, &shown, |path| {
                    self.mapping.placeholder(Kind::Path, path.to_owned())
                });
            }
        }
    }

    /// The mounts in the mount table `table` that the readers list as places.
    fn shown<'text>(&self, table: &'text str) -> Vec<Line<'text>> {
        let lines: Vec<Line> = table.lines().filter_map(Line::parse).collect();
        let mounts: Vec<Mount> = lines.iter().filter_map(Mount::new).collect();
        let shown = places::listed(&mounts, &self.own_storage, self.is_flatpak);
        lines
            .into_iter()
            .filter(|line| line.mount_id.parse().is_ok_and(|id| shown.contains(&id)))
            .collect()
    }

    /// Learns `field` of the mount table, a ZFS dataset or where it is mounted: servers have one for each
    /// service, named after it. Folder by folder, so that one inside another still is, and each folder on
    /// its own too: a pool that is not mounted itself is in the labels of its drives. A first folder that
    /// every system has is kept.
    fn learn_dataset(&mut self, field: &str) {
        let path = mountinfo::unescape(field);
        let mut folder = String::new();
        let mut replaced = String::new();
        for (depth, part) in path.split('/').enumerate() {
            if depth > 0 {
                folder.push('/');
                replaced.push('/');
            }
            folder.push_str(part);
            let is_first = folder.trim_start_matches('/') == part;
            if part.is_empty() || (is_first && mountinfo::is_system_folder(part)) {
                replaced.push_str(part);
                continue;
            }
            replaced.push_str(&self.mapping.placeholder(Kind::Dataset, folder.clone()));
            self.add(mountinfo::escape(&folder), &replaced, true);
            self.add(folder.clone(), &replaced, true);
        }
        if replaced != path {
            // As the kernel wrote it, which can escape more than `escape` does.
            self.add(field.to_owned(), &replaced, true);
        }
    }

    /// Learns what the places of the mount table `table` are called, and the folder of the application.
    fn learn_places(&mut self, table: &str) {
        for line in self.shown(table) {
            // The names of ZFS are those of datasets.
            if line.fs_type != "zfs" {
                self.learn_place(line.mount_point);
                self.learn_place(line.root);
            }
        }
        let own_storage = self.own_storage.clone();
        self.learn_place(&own_storage);
    }

    /// Learns the path `field` of the mount table, folder by folder. One name has one placeholder, so that a folder is
    /// still seen to have the name of its volume.
    fn learn_place(&mut self, field: &str) {
        let path = mountinfo::unescape(field);
        let mut folder = String::new();
        let mut replaced = String::new();
        for (depth, part) in path.split('/').enumerate() {
            if depth > 0 {
                folder.push('/');
                replaced.push('/');
            }
            folder.push_str(part);
            // The subvolumes that installers make are named after the folders of every system.
            let name = part.trim_start_matches('@');
            if name.is_empty() || mountinfo::is_system_folder(name) {
                replaced.push_str(part);
                continue;
            }
            let known = self.replace(part, false);
            if known == part {
                replaced.push_str(&self.mapping.placeholder(Kind::Place, part.to_owned()));
            } else {
                replaced.push_str(&known);
            }
            self.add(mountinfo::escape(&folder), &replaced, true);
            self.add(folder.clone(), &replaced, true);
        }
        if replaced != path {
            // As the kernel wrote it, which can escape more than `escape` does.
            self.add(field.to_owned(), &replaced, true);
        }
    }

    fn learn_shapes(&mut self, text: &str) {
        for (shape, range) in validate::shapes(text.as_bytes()) {
            let Some(value) = text.get(range) else {
                continue;
            };
            match shape {
                Shape::Uuid => self.learn(Kind::Uuid, value),
                Shape::MacAddress => self.learn(Kind::Mac, value),
                Shape::HexRun if value.len() >= HEX_RUN => self.learn(Kind::Id, value),
                Shape::HexRun | Shape::AlphanumericRun => {}
            }
        }
    }

    /// Replaces the name `name`, also with its hyphens doubled, as device-mapper writes them.
    fn add_name(&mut self, name: &str, placeholder: &str) {
        self.add(name.to_owned(), placeholder, true);
        self.add(
            name.replace('-', "--"),
            &placeholder.replace('-', "--"),
            true,
        );
    }

    fn add(&mut self, text: String, placeholder: &str, is_name: bool) {
        let replacement = Replacement {
            placeholder: placeholder.to_owned(),
            whole_word: is_name || text.len() < UNBOUNDED,
            is_name,
        };
        self.replacements
            .entry((Reverse(text.len()), text))
            .or_insert(replacement);
    }

    fn replace(&self, text: &str, in_kernel_place: bool) -> String {
        let mut replaced = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(next) = rest.chars().next() {
            let start = text.len() - rest.len();
            let found = self.replacements.iter().find(|((_, value), how)| {
                rest.starts_with(value.as_str())
                    && !(in_kernel_place && how.is_name)
                    && (!how.whole_word || validate::bounded(text.as_bytes(), start, value.len()))
            });
            let taken = if let Some(((_, value), how)) = found {
                replaced.push_str(&how.placeholder);
                value.len()
            } else {
                replaced.push(next);
                next.len_utf8()
            };
            rest = rest.get(taken..).unwrap_or_default();
        }
        replaced
    }
}

/// The line `line` of a mount that is no place, with what `placeholder` gives for its folders, each named by
/// its whole path. Folder by folder, so that a mount that was above another one still is.
///
/// What decides that it is none stays: the first folder of its mount point, a mount point that is the same
/// on every computer, and what its paths share with those of the places `shown`.
fn hide(line: &Line, shown: &[Line], mut placeholder: impl FnMut(&str) -> String) -> String {
    let mut hidden = |path: &str, is_kept: &dyn Fn(&str) -> bool| {
        let mut result = String::new();
        let ends = path.match_indices('/').map(|(end, _)| end).skip(1);
        let mut start = 0;
        for end in ends.chain([path.len()]) {
            let folder = path.get(..end).unwrap_or_default();
            if is_kept(folder) {
                result.push_str(path.get(start..end).unwrap_or_default());
            } else {
                result.push('/');
                result.push_str(&placeholder(folder));
            }
            start = end;
        }
        result
    };
    let mount_point = hidden(line.mount_point, &|folder| {
        folder.rfind('/') == Some(0)
            || ["/sys", "/proc", "/dev", "/boot", "/efi"]
                .iter()
                .any(|known| places::is_at_or_below(folder, known))
            || shown
                .iter()
                .any(|place| places::is_at_or_below(place.mount_point, folder))
    });
    let is_kept_root = |folder: &str| {
        // What is no path is the kernel's name of a namespace.
        folder == "/"
            || !folder.starts_with('/')
            || shown
                .iter()
                .filter(|place| place.device == line.device)
                .any(|place| places::is_at_or_below(place.root, folder))
    };
    let root = hidden(line.root, &is_kept_root);
    let options: Vec<String> = mountinfo::used_super_options(line.super_options)
        .into_iter()
        .map(|option| match option.strip_prefix("subvol=") {
            Some(subvolume) => format!("subvol={}", hidden(subvolume, &is_kept_root)),
            None => option.to_owned(),
        })
        .collect();
    Line {
        root: &root,
        mount_point: &mount_point,
        super_options: &options.join(","),
        ..*line
    }
    .to_string()
}

/// Whether the kernel, and not a user, chooses the words of the path `path`.
pub(crate) fn is_kernel_place(path: &str) -> bool {
    ["/sys/", "/proc/", "/run/udev/"]
        .iter()
        .any(|place| path.starts_with(place))
}

/// Whether the kernel chooses the words in the file `path`: not those of a mount, of udev's data or of
/// the name of a device-mapper device.
pub(crate) fn has_fixed_words(path: &str) -> bool {
    is_kernel_place(path)
        && path != mountinfo::PATH
        && !path.starts_with(udev::DATA)
        && !path.ends_with("/dm/name")
        && !path.ends_with("/dm/uuid")
}

/// `text` with every placeholder blanked, for a check that must not take one for a value: `user` is a
/// login name too.
pub(crate) fn without_placeholders(text: &[u8]) -> Vec<u8> {
    let mut blanked = text.to_vec();
    let mut start = 0;
    while let Some(rest) = text.get(start..).filter(|rest| !rest.is_empty()) {
        let len = placeholder_at(rest);
        if len > 0 && validate::bounded(text, start, len) {
            if let Some(found) = blanked.get_mut(start..start + len) {
                found.fill(b' ');
            }
            start += len;
        } else {
            start += 1;
        }
    }
    blanked
}

/// The length of the placeholder `text` starts with, 0 for none.
fn placeholder_at(text: &[u8]) -> usize {
    const KINDS: [Kind; 9] = [
        Kind::Serial,
        Kind::Uuid,
        Kind::Server,
        Kind::Share,
        Kind::Id,
        Kind::Mac,
        Kind::Path,
        Kind::Dataset,
        Kind::Place,
    ];
    // As they are, and as device-mapper writes them, with their hyphens doubled.
    for hyphen in ["-", "--"] {
        for name in [HOST_NAME, LOGIN] {
            let name = name.replace('-', hyphen);
            if text.starts_with(name.as_bytes()) {
                return name.len();
            }
        }
        for kind in KINDS {
            let start = format!("REDACTED{hyphen}{}{hyphen}", kind.label());
            if let Some(number) = text.strip_prefix(start.as_bytes()) {
                let digits = number
                    .iter()
                    .take_while(|byte| byte.is_ascii_digit())
                    .count();
                if digits > 0 {
                    return start.len() + digits;
                }
            }
        }
    }
    0
}

/// Whether `name` is an attribute with a binary page.
fn is_binary_page(name: &str) -> bool {
    name.starts_with("vpd_pg")
}

/// Whether `value` identifies nothing: a filler of the firmware, a value too short to tell one drive
/// from another, or a USB host controller's PCI address.
pub(crate) fn identifies_nothing(value: &str) -> bool {
    const FILLERS: [&str; 5] = [
        "none",
        "unknown",
        "not specified",
        "default string",
        "to be filled by o.e.m.",
    ];
    let mut meaningful = value
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .map(|byte| byte.to_ascii_lowercase());
    let first = meaningful.next();
    value.len() < 4
        || meaningful.all(|byte| Some(byte) == first)
        || FILLERS
            .iter()
            .any(|filler| value.eq_ignore_ascii_case(filler))
        || validate::is_pci_name(value)
}

/// Applies `line` to every line of `contents`; a line it maps to `None`, or that is not UTF-8, is
/// dropped.
fn lines(contents: &[u8], line: impl Fn(&str) -> Option<String>) -> Vec<u8> {
    let mut redacted = String::with_capacity(contents.len());
    let texts = contents
        .split(|byte| *byte == b'\n')
        .filter_map(|line| std::str::from_utf8(line).ok());
    for mapped in texts.filter_map(line) {
        redacted.push_str(&mapped);
        redacted.push('\n');
    }
    redacted.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mount table `table`, redacted as seen with the application's data in `own_storage`.
    fn redacted(table: &str, own_storage: &str, is_flatpak: bool) -> String {
        let mut redactor = Redactor::new(&Identity::default(), Mapping::default());
        redactor.set_view(own_storage, is_flatpak);
        redactor.learn_contents(mountinfo::PATH, table.as_bytes());
        String::from_utf8_lossy(&redactor.contents(mountinfo::PATH, table.as_bytes())).into_owned()
    }

    #[test]
    fn a_sandbox_shows_its_places_and_no_runtime() {
        let table = "\
10 1 0:90 /newroot / rw - tmpfs tmpfs rw
11 10 8:2 /var/lib/flatpak/runtime/org.gnome.Platform.Locale/x86_64/51/de-it/files /usr/share/runtime/locale ro - ext4 /dev/sda2 rw
12 10 8:2 /etc/machine-id /etc/machine-id ro - ext4 /dev/sda2 rw
13 10 0:91 / /run/user/1027 rw - tmpfs tmpfs rw
14 10 0:92 /media /media rw - tmpfs tmpfs rw
15 14 8:17 / /media/disk rw - ext4 /dev/sdb1 rw
16 10 8:3 /ann/.var/app/x /home/ann/.var/app/x rw - ext4 /dev/sda3 rw
";
        assert_eq!(
            redacted(table, "/home/ann/.var/app/x/data", true),
            "\
10 1 0:90 /REDACTED-PATH-1 / rw - tmpfs tmpfs rw
11 10 8:2 /REDACTED-PATH-5/REDACTED-PATH-6/REDACTED-PATH-7/REDACTED-PATH-8/REDACTED-PATH-9/REDACTED-PATH-10/REDACTED-PATH-11/REDACTED-PATH-12/REDACTED-PATH-13 /usr/REDACTED-PATH-2/REDACTED-PATH-3/REDACTED-PATH-4 ro - ext4 /dev/sda2 rw
12 10 8:2 /REDACTED-PATH-15/REDACTED-PATH-14 /etc/REDACTED-PATH-14 ro - ext4 /dev/sda2 rw
13 10 0:91 / /run/REDACTED-PATH-16/REDACTED-PATH-17 rw - tmpfs tmpfs rw
14 10 0:92 /REDACTED-PATH-18 /media rw - tmpfs tmpfs rw
15 14 8:17 / /media/disk rw - ext4 /dev/sdb1 rw
16 10 8:3 /ann/.var/app/x /home/ann/.var/app/x rw - ext4 /dev/sda3 rw
"
        );
    }

    #[test]
    fn a_folder_bound_by_a_package_is_hidden_and_still_no_place() {
        let table = "\
20 1 8:2 / / rw - ext4 /dev/sda2 rw
21 20 8:2 /usr/share/hunspell /var/snap/firefox/common/host-hunspell ro - ext4 /dev/sda2 rw
22 20 0:45 /@ /mnt/pool rw - btrfs /dev/sdb1 rw,subvol=/@
23 20 0:45 /@/lib/engine /var/lib/engine rw - btrfs /dev/sdb1 rw,subvol=/@
24 20 0:45 /@ /srv/engine rw - btrfs /dev/sdb1 rw,subvol=/@
";
        let redacted = redacted(table, "/home/ann", false);
        assert_eq!(
            redacted,
            "\
20 1 8:2 / / rw - ext4 /dev/sda2 rw
21 20 8:2 /REDACTED-PATH-5/REDACTED-PATH-6/REDACTED-PATH-7 /var/REDACTED-PATH-1/REDACTED-PATH-2/REDACTED-PATH-3/REDACTED-PATH-4 ro - ext4 /dev/sda2 rw
22 20 0:45 /@ /mnt/pool rw - btrfs /dev/sdb1 rw,subvol=/@
23 20 0:45 /@/REDACTED-PATH-10/REDACTED-PATH-11 /var/REDACTED-PATH-8/REDACTED-PATH-9 rw - btrfs /dev/sdb1 rw,subvol=/@
24 20 0:45 /@ /srv/REDACTED-PATH-12 rw - btrfs /dev/sdb1 rw,subvol=/@
"
        );
        let shown = |table: &str| {
            let mounts: Vec<Mount> = table
                .lines()
                .filter_map(Line::parse)
                .filter_map(|line| Mount::new(&line))
                .collect();
            places::listed(&mounts, "/home/ann", false)
        };
        assert_eq!(shown(&redacted), shown(table));
        assert_eq!(shown(table), [20, 22].into());
    }
}
