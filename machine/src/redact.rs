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
//! | A long hexadecimal number, such as a checksum; what names a container | any text of that form; of the mount table, the mounts that store nothing | `REDACTED-ID-<n>` |
//! | A MAC address | any text of that form | `REDACTED-MAC-<n>` |
//!
//! Names are not replaced in the paths and the attributes of `/sys` and `/proc`, where a word equal
//! to one is the kernel's; the names of device-mapper devices are the exception. Volume labels are
//! kept, since the interface shows them. [`crate::validate`] checks the result on its own.

use std::{cmp::Reverse, collections::BTreeMap, fmt};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    drive_id,
    identity::Identity,
    load,
    mountinfo::{self, Line, Mount},
    udev,
    validate::{self, Shape},
};

/// What the host name is replaced with.
const HOST_NAME: &str = "redacted-host";
/// What the login name is replaced with.
const LOGIN: &str = "USER";
/// What stands for a file that is not text: it is none either, so a reader draws the same conclusion.
const NOT_TEXT: &[u8] = &[0xFF];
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
                    _ => {}
                }
            }
        } else if path == mountinfo::PATH {
            for line in text.lines() {
                self.learn_shapes(line);
                let Some(line) = Line::parse(line) else {
                    continue;
                };
                if line.is_network() {
                    self.learn_share(line.source);
                } else if Mount::new(&line).is_some_and(|mount| !mount.stores_data()) {
                    self.learn_container(&line);
                }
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
                Some(format!("E:{key}={}", self.replace(value, false)))
            })
        } else if path == mountinfo::PATH {
            lines(contents, |line| {
                let mount = Line::parse(line)?;
                let options = mountinfo::used_super_options(mount.super_options);
                let kept = Line {
                    super_options: &options.join(","),
                    ..mount
                };
                Some(self.replace(&kept.to_string(), false))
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
                .map(|(name, field)| (self.text(&name), self.json(field)))
                .collect(),
            Value::Null | Value::Bool(_) | Value::Number(_) => value,
        }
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

    /// Learns every word that looks like an identifier in a mount that stores nothing: container
    /// engines name namespaces and layers so, and no place is there.
    fn learn_container(&mut self, line: &Line) {
        for text in [line.root, line.mount_point] {
            for (_, range) in validate::shapes(text.as_bytes()) {
                self.learn(Kind::Id, text.get(range).unwrap_or_default());
            }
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
    const KINDS: [Kind; 6] = [
        Kind::Serial,
        Kind::Uuid,
        Kind::Server,
        Kind::Share,
        Kind::Id,
        Kind::Mac,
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
