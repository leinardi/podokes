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

//! The private values of a machine, gathered straight from where they are, for the check of a capture.
//!
//! It is deliberately apart from [`crate::redact`]: the redactor knows what the readers' files told
//! it, and a value it misses would pass a check that only looks for what it found.

use std::{collections::BTreeSet, fmt};

use crate::{
    drive_id::hexadecimal,
    identity::{Identity, Missing, hidden_by},
    mountinfo::{self, Line, Mount},
    places,
    root::{Bound, Outcome, Root},
    udev,
};

/// The attributes of a drive, of its namespaces and of the device it hangs from that identify it.
const DRIVE_ATTRIBUTES: [&str; 6] = ["serial", "wwid", "eui", "nguid", "uuid", "cid"];
/// The udev properties that identify a drive, a filesystem or a partition.
const UDEV_PROPERTIES: [&str; 10] = [
    "ID_SERIAL_SHORT",
    "ID_SCSI_SERIAL",
    "ID_WWN",
    "ID_WWN_WITH_EXTENSION",
    "ID_FS_UUID",
    "ID_FS_UUID_SUB",
    "ID_PART_ENTRY_UUID",
    "ID_PART_TABLE_UUID",
    "DM_UUID",
    "ID_USB_SERIAL_SHORT",
];
/// The shortest value looked for inside a longer word.
const UNBOUNDED: usize = 8;

/// What is looked for: lowercase bytes.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Needle {
    bytes: Vec<u8>,
    /// Only where no letter or digit is next to it.
    whole_word: bool,
    /// A name, which can also be a word of the kernel.
    is_name: bool,
}

impl Needle {
    const fn identifier(bytes: Vec<u8>) -> Self {
        Self {
            whole_word: bytes.len() < UNBOUNDED,
            is_name: false,
            bytes,
        }
    }

    const fn name(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            whole_word: true,
            is_name: true,
        }
    }
}

/// Who chose the words of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    /// A user can have: a name in it is a finding.
    Users,
    /// The kernel or this crate: a word equal to a login or a host name is not that name.
    Fixed,
}

/// The private values of a machine. It shows how many there are, never one of them.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Inventory {
    needles: BTreeSet<Needle>,
    /// The labels of the volumes, if places are private. They are looked for as labels only: one can be a word of the
    /// model of a drive.
    labels: BTreeSet<String>,
    values: usize,
    /// How many of the values are names, which can be ordinary words.
    names: usize,
    missing: BTreeSet<Missing>,
}

impl fmt::Debug for Inventory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Inventory")
            .field("values", &self.values)
            .field("missing", &self.missing)
            .finish_non_exhaustive()
    }
}

impl Inventory {
    /// The private values below `root`, which must be live, and the names of `identity`. What could not be read is
    /// in [`Inventory::missing`].
    #[must_use]
    pub fn gather(root: &Root, identity: &Identity) -> Self {
        let mut inventory = Self {
            missing: identity.missing().clone(),
            ..Self::default()
        };
        for name in identity
            .host()
            .into_iter()
            .chain(identity.logins())
            .chain(identity.homes())
        {
            inventory.add_name(name);
        }
        inventory.gather_drives(root);
        inventory.gather_udev(root);
        for name in inventory.list(root, "/sys/fs/btrfs") {
            if name.len() == 36 && name.contains('-') {
                inventory.add(&name);
            }
        }
        inventory.gather_sources(root);
        inventory.gather_packages(root);
        inventory
    }

    /// Adds the values of a list, one on each line; empty lines and those that start with `#` are
    /// left out. Whoever wrote the list knows what is private: every value is looked for, a short one
    /// as a whole word.
    pub fn add_list(&mut self, list: &str) {
        for line in list.lines().map(str::trim) {
            if !line.is_empty() && !line.starts_with('#') {
                self.add_always(line);
            }
        }
    }

    /// Adds what the user calls the places below `root`: the paths of those that a machine with the application's data in
    /// `own_storage` has, and the labels of the volumes.
    pub fn add_places(&mut self, root: &Root, own_storage: &str) {
        let table = root.read_bytes(mountinfo::PATH, Bound::MOUNTINFO);
        let table = self.found(mountinfo::PATH, table).unwrap_or_default();
        let table = String::from_utf8_lossy(&table).into_owned();
        let mounts: Vec<Mount> = table
            .lines()
            .filter_map(Line::parse)
            .filter_map(|line| Mount::new(&line))
            .collect();
        let listed = places::listed(&mounts, own_storage, root.is_flatpak());
        let paths = mounts
            .iter()
            .filter(|mount| listed.contains(&mount.id))
            .map(|mount| mount.point.as_str());
        for path in paths.chain([own_storage]) {
            if !places::names_in(path).is_empty() {
                self.add_name(path);
                self.add_name(&mountinfo::escape(path));
            }
        }
        for name in self.list(root, "/run/udev/data") {
            let path = format!("/run/udev/data/{name}");
            if name.starts_with('b')
                && let Some(data) = self.found(&path, root.read_bytes(&path, Bound::UDEV_DATA))
            {
                let data = String::from_utf8_lossy(&data);
                let properties = data.lines().filter_map(udev::property);
                let labels =
                    properties.filter(|(key, value)| *key == udev::FS_LABEL && !value.is_empty());
                self.labels
                    .extend(labels.map(|(_, label)| label.to_owned()));
            }
        }
    }

    /// Whether `label`, that of a volume, is one that is private.
    pub(crate) fn has_label(&self, label: &str) -> bool {
        self.labels.contains(label)
    }

    /// What is not in it because it could not be read: the parts of the identity, and each file that is there.
    #[must_use]
    pub const fn missing(&self) -> &BTreeSet<Missing> {
        &self.missing
    }

    /// How many values there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.values
    }

    /// How many of the values identify by themselves: those that [`Words::Fixed`] looks for.
    #[must_use]
    pub const fn identifiers(&self) -> usize {
        self.values - self.names
    }

    /// Whether there is no value.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.values == 0
    }

    /// Whether `haystack` holds one of the values, in any case: as text, as the hexadecimal digits of
    /// its text, as the bytes its hexadecimal digits stand for, or with the bytes of each pair
    /// swapped, as ATA writes text. Names are left out where the words are fixed.
    #[must_use]
    pub fn found_in(&self, haystack: &[u8], words: Words) -> bool {
        let haystack = haystack.to_ascii_lowercase();
        let needles = self
            .needles
            .iter()
            .filter(|needle| words == Words::Users || !needle.is_name);
        needles.into_iter().any(|needle| {
            haystack
                .windows(needle.bytes.len())
                .enumerate()
                .any(|(start, window)| {
                    window == needle.bytes
                        && (!needle.whole_word || stands_alone(&haystack, start, window.len()))
                })
        })
    }

    /// What `outcome` gave of the file or the folder `path`, which is missing when it is there and gave nothing.
    fn found<T>(&mut self, path: &str, outcome: Outcome<T>) -> Option<T> {
        outcome
            .map_err(|failure| self.missing.extend(hidden_by(failure, path)))
            .ok()
    }

    /// The names in the folder `path`.
    fn list(&mut self, root: &Root, path: &str) -> Vec<String> {
        self.found(path, root.read_dir(path)).unwrap_or_default()
    }

    fn gather_drives(&mut self, root: &Root) {
        let mut directories = BTreeSet::new();
        for class in ["/sys/block", "/sys/class/nvme"] {
            for name in self.list(root, class) {
                let link = format!("{class}/{name}");
                let Some(real) = self.found(&link, root.real_path(&link)) else {
                    continue;
                };
                directories.insert(format!("{real}/device"));
                // A USB drive's serial number is that of a device above it.
                let mut directory = real.as_str();
                while directory.starts_with("/sys/devices/") {
                    directories.insert(directory.to_owned());
                    directory = directory.rsplit_once('/').map_or("", |(parent, _)| parent);
                }
                let uuid = format!("{real}/dm/uuid");
                if let Some(uuid) = self.found(&uuid, root.read_text(&uuid, Bound::ATTRIBUTE)) {
                    self.add(&uuid);
                    for part in uuid.trim().split('-').filter(|part| part.len() >= 16) {
                        self.add(part);
                    }
                }
            }
        }
        for directory in directories {
            for attribute in DRIVE_ATTRIBUTES {
                let path = format!("{directory}/{attribute}");
                if let Some(value) = self.found(&path, root.read_bytes(&path, Bound::ATTRIBUTE)) {
                    self.add_bytes(&value);
                    // The number of `eui.<number>` and its like.
                    if let Some((_, number)) = String::from_utf8_lossy(&value).split_once('.') {
                        self.add(number);
                    }
                }
            }
            let path = format!("{directory}/vpd_pg80");
            if let Some(page) = self.found(&path, root.read_bytes(&path, Bound::VPD)) {
                self.add_bytes(page.get(4..).unwrap_or_default());
            }
            let path = format!("{directory}/vpd_pg83");
            if let Some(page) = self.found(&path, root.read_bytes(&path, Bound::VPD)) {
                self.add_designators(page.get(4..).unwrap_or_default());
            }
        }
    }

    /// Adds the designators of the page `0x83`: each has a header of four bytes, the code set in the
    /// low half of the first and the length in the last.
    fn add_designators(&mut self, mut designators: &[u8]) {
        while let [code_set, _, _, length, rest @ ..] = designators {
            let (value, next) = rest
                .split_at_checked(usize::from(*length))
                .unwrap_or((rest, &[]));
            if code_set & 0x0F == 1 {
                // Binary: a World Wide Name. The relative port, of four bytes, is no identifier.
                if value.len() >= 8 {
                    self.add(&hexadecimal(value));
                }
            } else {
                // Text: the vendor, the model and the serial number, in fields padded with spaces.
                let text = String::from_utf8_lossy(value).into_owned();
                if let Some(serial) = text.split_whitespace().last()
                    && text.split_whitespace().count() > 1
                {
                    self.add(serial);
                }
            }
            designators = next;
        }
    }

    fn gather_udev(&mut self, root: &Root) {
        for name in self.list(root, "/run/udev/data") {
            // Block devices only: the readers open no other.
            if !name.starts_with('b') {
                continue;
            }
            let path = format!("/run/udev/data/{name}");
            let Some(data) = self.found(&path, root.read_bytes(&path, Bound::UDEV_DATA)) else {
                continue;
            };
            let property = |name: &str| {
                let start = format!("E:{name}=");
                data.split(|byte| *byte == b'\n')
                    .find_map(|line| line.strip_prefix(start.as_bytes()))
            };
            for name in UDEV_PROPERTIES {
                self.add_bytes(property(name).unwrap_or_default());
            }
            // The serial number, the model with it, or, for a drive without one, the model or the
            // vendor and the model, which are public.
            let serial = property("ID_SERIAL").unwrap_or_default();
            let model = property("ID_MODEL").unwrap_or_default();
            let vendor = property("ID_VENDOR").unwrap_or_default();
            if serial != model && serial != [vendor, model].join(&b'_') {
                self.add_bytes(serial);
            }
        }
    }

    /// Adds the network shares, their servers and the ZFS datasets.
    fn gather_sources(&mut self, root: &Root) {
        let mounts = root.read_bytes(mountinfo::PATH, Bound::MOUNTINFO);
        let Some(mounts) = self.found(mountinfo::PATH, mounts) else {
            return;
        };
        for line in String::from_utf8_lossy(&mounts).lines() {
            let Some(line) = Line::parse(line) else {
                continue;
            };
            if line.is_network() {
                self.add(line.source);
                if let Some(server) = mountinfo::server(line.source) {
                    self.add_name(server);
                }
            } else if line.fs_type == "zfs" {
                // The name of a dataset is that of a service or of what it stores.
                self.add_folders(line.source);
                self.add_folders(line.mount_point);
            }
        }
    }

    /// Adds `path`, a dataset or where it is mounted, and every folder above it, which can be a pool that is
    /// not mounted itself. A first folder that every system has says nothing.
    fn add_folders(&mut self, path: &str) {
        for path in BTreeSet::from([path.to_owned(), mountinfo::unescape(path)]) {
            let mut folder = path.as_str();
            loop {
                let name = folder.trim_start_matches('/');
                if !name.is_empty() && !mountinfo::is_system_folder(name) {
                    self.add_name(folder);
                }
                let Some((above, _)) = folder.rsplit_once('/') else {
                    break;
                };
                folder = above;
            }
        }
    }

    /// Adds the names of the installed snaps, each of which has a mount.
    fn gather_packages(&mut self, root: &Root) {
        for folder in ["/snap", "/var/lib/snapd/snap"] {
            for name in self.list(root, folder) {
                // What every installation has.
                if !["README", "bin", "snapd"].contains(&name.as_str()) {
                    self.add_name(&name);
                }
            }
        }
    }

    /// Adds a name, which is only one as a whole word.
    fn add_name(&mut self, name: &str) {
        self.values += 1;
        self.names += 1;
        for form in [name.to_owned(), name.replace('-', "--")] {
            self.insert(form.as_bytes(), Needle::name);
        }
    }

    /// Adds an identifier as it was read. Of one that is not UTF-8, its bytes and every text in it.
    fn add_bytes(&mut self, value: &[u8]) {
        if let Ok(text) = std::str::from_utf8(value) {
            self.add(text);
            return;
        }
        let value = value.trim_ascii();
        self.values += 1;
        self.insert(value, Needle::identifier);
        self.insert(hexadecimal(value).as_bytes(), Needle::identifier);
        for chunk in value.utf8_chunks() {
            self.add(chunk.valid());
        }
    }

    /// Adds an identifier, unless it tells nothing apart.
    fn add(&mut self, value: &str) {
        let value = value
            .trim_matches(|character: char| character.is_whitespace() || character.is_control());
        if !tells_nothing_apart(value) {
            self.add_always(value);
        }
    }

    /// Adds an identifier in every form it can appear in.
    fn add_always(&mut self, value: &str) {
        self.values += 1;
        self.insert(value.as_bytes(), Needle::identifier);
        self.insert(value.replace(' ', "_").as_bytes(), Needle::identifier);
        self.insert(hexadecimal(value.as_bytes()).as_bytes(), Needle::identifier);
        let digits: String = value
            .trim_start_matches("0x")
            .chars()
            .filter(|character| !matches!(character, '-' | ':' | ' '))
            .collect();
        if digits.len() >= 16 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            self.insert(digits.as_bytes(), Needle::identifier);
            if let Some(bytes) = decoded(&digits) {
                self.insert(&bytes, Needle::identifier);
            }
        }
        if value.len() >= UNBOUNDED {
            let swapped: Vec<u8> = value
                .as_bytes()
                .chunks(2)
                .flat_map(|pair| pair.iter().rev().copied())
                .collect();
            self.insert(&swapped, Needle::identifier);
        }
    }

    fn insert(&mut self, bytes: &[u8], needle: impl Fn(Vec<u8>) -> Needle) {
        if !bytes.is_empty() {
            self.needles.insert(needle(bytes.to_ascii_lowercase()));
        }
    }
}

/// Whether `value` is the same on many drives: too short, one character repeated, a word firmware
/// writes where it has no serial number, or the PCI address a USB host controller gives as its own.
fn tells_nothing_apart(value: &str) -> bool {
    let letters: BTreeSet<u8> = value
        .to_ascii_lowercase()
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .collect();
    let is_pci_address = value.len() == 12
        && value.as_bytes().get(4) == Some(&b':')
        && value.as_bytes().get(7) == Some(&b':')
        && value.as_bytes().get(10) == Some(&b'.');
    value.len() < 4
        || letters.len() < 2
        || is_pci_address
        || [
            "none",
            "unknown",
            "not specified",
            "default string",
            "to be filled by o.e.m.",
        ]
        .contains(&value.to_ascii_lowercase().as_str())
}

fn stands_alone(haystack: &[u8], start: usize, len: usize) -> bool {
    let is_part = |index: Option<usize>| {
        index
            .and_then(|index| haystack.get(index))
            .is_some_and(u8::is_ascii_alphanumeric)
    };
    !is_part(start.checked_sub(1)) && !is_part(start.checked_add(len))
}

/// The bytes the hexadecimal `digits` stand for.
fn decoded(digits: &str) -> Option<Vec<u8>> {
    digits
        .as_bytes()
        .chunks(2)
        .map(|pair| {
            let pair = std::str::from_utf8(pair).ok()?;
            u8::from_str_radix(pair, 16).ok()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holding(value: &str) -> Inventory {
        let mut inventory = Inventory::default();
        inventory.add_list(value);
        inventory
    }

    #[test]
    fn a_value_is_found_in_each_of_its_forms() {
        let inventory = holding("S7KG NX0W12");
        for text in [
            "S7KG NX0W12",
            "s7kg nx0w12",
            "Model_S7KG_NX0W12_2",
            "53374b47204e5830573132",
            "7SGKN 0X1W2",
        ] {
            assert!(inventory.found_in(text.as_bytes(), Words::Users), "{text}");
        }
        assert!(!inventory.found_in(b"S7KG", Words::Users));
        assert!(!inventory.found_in(b"", Words::Users));
    }

    #[test]
    fn a_number_is_found_as_the_bytes_it_stands_for() {
        let inventory = holding("0x5001b448b1a2c3d4");
        assert!(inventory.found_in(
            &[1, 3, 0x50, 0x01, 0xB4, 0x48, 0xB1, 0xA2, 0xC3, 0xD4, 0],
            Words::Users
        ));
        assert!(inventory.found_in(b"naa.5001B448B1A2C3D4", Words::Users));
        let uuid = holding("0a1b2c3d-0000-4000-8000-00000000beef");
        assert!(uuid.found_in(
            b"CRYPT-LUKS2-0a1b2c3d00004000800000000000beef-home",
            Words::Users
        ));
    }

    #[test]
    fn a_short_value_is_a_whole_word() {
        let inventory = holding("A1B2");
        assert!(inventory.found_in(b"/media/A1B2/x", Words::Users));
        assert!(!inventory.found_in(b"/media/XA1B2", Words::Users));
    }

    #[test]
    fn a_filler_is_no_value_unless_it_is_listed() {
        for filler in ["0000000000", "abc", "Unknown", "0000:00:14.0"] {
            let mut inventory = Inventory::default();
            inventory.add(filler);
            assert!(inventory.is_empty(), "{filler}");
            inventory.add_list(filler);
            assert!(
                inventory.found_in(format!("/mnt/{filler}/x").as_bytes(), Words::Fixed),
                "{filler}"
            );
        }
        assert!(holding("# comment\n\n").is_empty());
    }

    #[test]
    fn a_name_is_not_looked_for_in_fixed_words() {
        let mut inventory = Inventory::default();
        inventory.add_name("block");
        assert!(inventory.found_in(b"/media/block", Words::Users));
        assert!(!inventory.found_in(b"/sys/block", Words::Fixed));
    }

    #[test]
    fn a_value_that_is_not_text_is_found_as_it_is() {
        let mut inventory = Inventory::default();
        inventory.add_bytes(b"A1B2C3\xffD4E5\n");
        assert!(inventory.found_in(b"x A1B2C3\xffD4E5", Words::Fixed));
        assert!(inventory.found_in(b"x A1B2C3 y", Words::Fixed));
    }
}
