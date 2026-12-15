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
// From machine/src/validate.rs of Cautes at f5f54ab, adapted.

//! The check of a recording before it is published: no private value is left in it.
//!
//! Two checks, on every file, every path and key of the manifest, every probe and the snapshot. No
//! value of the [`Inventory`], which is gathered apart from the redactor, in any of its forms. And no
//! string of an identifier's shape (a UUID, a MAC address, a long hexadecimal or mixed alphanumeric
//! run), except a public one in its place:
//!
//! | Place | Shape |
//! | --- | --- |
//! | Any path component | A PCI device name (`0000:00:14.0`) or an ACPI one (`PNP0C14:00`) |
//! | Any path component | A kernel block device name: an NVMe namespace (`nvme0n1p1`) or an MMC device (`mmcblk0p2`) |
//! | The `model` attribute of an NVMe controller or a SCSI device, the udev `ID_MODEL`, the ATA information page, which holds nothing else of the drive, and a `model` field of the snapshot | A drive's model |
//! | The udev `ID_PART_ENTRY_TYPE` | The type of a partition, the same on every computer |

use std::{fmt, ops::Range};

use serde_json::Value;

use crate::{
    inventory::{Inventory, Words},
    mountinfo,
    recording::{MANIFEST, Recording},
    redact, udev,
};

/// The name the snapshot has in a finding.
const SNAPSHOT: &str = "snapshot.json";

/// The shapes of identifiers the check rejects outside their known places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Shape {
    /// `xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx` in hexadecimal.
    Uuid,
    /// Six hexadecimal pairs separated by `:` or `-`.
    MacAddress,
    /// At least 16 hexadecimal digits, with a letter and a digit among them.
    HexRun,
    /// At least 8 letters and digits that alternate at least 4 times, as in serial and part numbers.
    AlphanumericRun,
}

/// The shortest hexadecimal run that is suspect.
const HEX_RUN: usize = 16;
/// The shortest alphanumeric run that is suspect, and how often it must switch between letters and
/// digits: a serial number does more often than a word with a number behind it.
const ALPHANUMERIC_RUN: usize = 8;
const ALPHANUMERIC_SWITCHES: usize = 4;

/// Something in a recording that must not be published.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// Where: a path in the machine's view, the manifest or the snapshot. A path that is private
    /// itself is not named.
    pub place: String,
    /// What.
    pub kind: FindingKind,
}

/// What a [`Finding`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FindingKind {
    /// A private value of this machine; not shown.
    PrivateValue,
    /// A string of an identifier's shape outside its known places, with the string.
    Shape {
        /// The shape.
        shape: Shape,
        /// The string that has it; `None` where a private value was found too.
        text: Option<String>,
    },
}

impl fmt::Display for Finding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            FindingKind::PrivateValue => write!(formatter, "{}: holds a private value", self.place),
            FindingKind::Shape {
                shape,
                text: Some(text),
            } => write!(formatter, "{}: {shape:?} {text:?}", self.place),
            FindingKind::Shape { shape, text: None } => {
                write!(formatter, "{}: {shape:?}, not shown", self.place)
            }
        }
    }
}

/// Every finding in `recording` and its `snapshot` (the JSON text), given the private values of the
/// machine; empty when both can be published.
#[must_use]
pub fn check(recording: &Recording, snapshot: &str, inventory: &Inventory) -> Vec<Finding> {
    let mut check = Check {
        inventory,
        findings: Vec::new(),
    };
    for file in recording.files() {
        check.path(file.path, file.path);
        check.contents(file.path, file.contents);
    }
    // Each document as it is written, for values JSON has not escaped, then its strings, where it is
    // known who chose the words.
    let manifest = recording.manifest_json();
    for (place, document) in [(MANIFEST, manifest.as_str()), (SNAPSHOT, snapshot)] {
        let shown = check.private(place, document.as_bytes(), Words::Fixed);
        match serde_json::from_str::<Value>(document) {
            Ok(value) => check.json(place, None, Words::Users, &value),
            Err(_) => check.shapes(place, document.as_bytes(), shown),
        }
    }
    check.findings
}

/// Whether the strings of a finding can be shown.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Shown {
    Yes,
    /// A private value is among them, or around them.
    No,
}

struct Check<'check> {
    inventory: &'check Inventory,
    findings: Vec<Finding>,
}

impl Check<'_> {
    fn push(&mut self, place: &str, kind: FindingKind) {
        let place = if self.holds(place.as_bytes(), words_of(place)) {
            "a path that is private itself".to_owned()
        } else {
            place.to_owned()
        };
        let finding = Finding { place, kind };
        if !self.findings.contains(&finding) {
            self.findings.push(finding);
        }
    }

    fn holds(&self, haystack: &[u8], words: Words) -> bool {
        self.inventory
            .found_in(&redact::without_placeholders(haystack), words)
    }

    fn private(&mut self, place: &str, haystack: &[u8], words: Words) -> Shown {
        if self.holds(haystack, words) {
            self.push(place, FindingKind::PrivateValue);
            Shown::No
        } else {
            Shown::Yes
        }
    }

    fn shapes(&mut self, place: &str, text: &[u8], shown: Shown) {
        for (shape, range) in shapes(text) {
            let text = text.get(range).unwrap_or_default();
            let text = (shown == Shown::Yes).then(|| String::from_utf8_lossy(text).into_owned());
            self.push(place, FindingKind::Shape { shape, text });
        }
    }

    /// A path in the machine's view, or another string.
    fn path(&mut self, place: &str, path: &str) {
        let shown = self.private(place, path.as_bytes(), words_of(path));
        self.components(place, path, shown);
    }

    /// Every component of a path that is not a public name is scanned.
    fn components(&mut self, place: &str, path: &str, shown: Shown) {
        for component in path.split('/') {
            if !is_public_name(component) {
                self.shapes(place, component.as_bytes(), shown);
            }
        }
    }

    /// The contents of a file, but for its public identifiers.
    fn contents(&mut self, path: &str, contents: &[u8]) {
        let words = if redact::has_fixed_words(path) {
            Words::Fixed
        } else {
            Words::Users
        };
        let mut shown = self.private(path, contents, words);
        if path.ends_with("/vpd_pg89") || is_drive_model(path) {
            return;
        }
        let text = String::from_utf8_lossy(contents);
        if path.starts_with(udev::DATA) {
            for line in text.lines() {
                let property = udev::property(line);
                if property.is_some_and(|(key, value)| {
                    key == udev::FS_LABEL && self.inventory.has_label(value)
                }) {
                    self.push(path, FindingKind::PrivateValue);
                }
                let public = property
                    .is_some_and(|(key, _)| [udev::PARTITION_TYPE, udev::MODEL].contains(&key));
                if !public {
                    self.shapes(path, line.as_bytes(), shown);
                }
            }
        } else if path == mountinfo::PATH {
            // As the kernel wrote it, and as it reads.
            let plain = mountinfo::unescape(&text);
            if self.private(path, plain.as_bytes(), words) == Shown::No {
                shown = Shown::No;
            }
            for word in text.split([' ', '\n', ',']) {
                self.components(path, word, shown);
            }
        } else {
            self.shapes(path, contents, shown);
        }
    }

    /// Every string of `value`, the field `field` of its object, below a key with `words`.
    fn json(&mut self, place: &str, field: Option<&str>, words: Words, value: &Value) {
        match value {
            Value::String(text) => {
                let words = if text.starts_with('/') {
                    words_of(text)
                } else {
                    words
                };
                let shown = self.private(place, text.as_bytes(), words);
                if field == Some(redact::LABEL) && self.inventory.has_label(text) {
                    self.push(place, FindingKind::PrivateValue);
                }
                if field != Some("model") {
                    self.components(place, text, shown);
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.json(place, field, words, item);
                }
            }
            Value::Object(fields) => {
                for (name, value) in fields {
                    // A key is a path, or a word of this crate.
                    let words = if name.starts_with('/') {
                        words_of(name)
                    } else {
                        words
                    };
                    let own = if name.starts_with('/') {
                        words
                    } else {
                        Words::Fixed
                    };
                    let shown = self.private(place, name.as_bytes(), own);
                    self.components(place, name, shown);
                    // The value of a reading is its field's.
                    let field = if name == "value" {
                        field
                    } else {
                        Some(name.as_str())
                    };
                    self.json(place, field, words, value);
                }
            }
            Value::Null | Value::Bool(_) | Value::Number(_) => {}
        }
    }
}

/// Who chose the words of the path `path`.
fn words_of(path: &str) -> Words {
    if redact::is_kernel_place(path) {
        Words::Fixed
    } else {
        Words::Users
    }
}

/// Whether `component` is a name the kernel gives a device by where it sits.
fn is_public_name(component: &str) -> bool {
    is_pci_name(component) || is_acpi_name(component) || is_block_device_name(component)
}

/// Whether `path` is the `model` attribute of a drive: of an NVMe controller (`nvme0`) or of a
/// SCSI device (`1:0:0:0`), below `/sys/devices/`.
fn is_drive_model(path: &str) -> bool {
    let Some(directory) = path
        .strip_prefix("/sys/devices/")
        .and_then(|path| path.strip_suffix("/model"))
    else {
        return false;
    };
    let device = directory.rsplit('/').next().unwrap_or_default();
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    device.strip_prefix("nvme").is_some_and(digits)
        || (device.split(':').count() == 4 && device.split(':').all(digits))
}

/// A kernel block device name with letters and numbers mixed: an NVMe namespace (`nvme0n1`,
/// `nvme0c1n1`) or an MMC device (`mmcblk0`, `mmcblk0boot0`, `mmcblk0rpmb`), either with a
/// partition (`p1`).
fn is_block_device_name(component: &str) -> bool {
    /// The rest after a run of at least one digit; `None` without one.
    fn number(text: &str) -> Option<&str> {
        let rest = text.trim_start_matches(|character: char| character.is_ascii_digit());
        (rest.len() < text.len()).then_some(rest)
    }
    /// Whether `text` is empty or a partition, `p` and a number.
    fn partition(text: &str) -> bool {
        text.is_empty() || text.strip_prefix('p').and_then(number) == Some("")
    }
    if let Some(rest) = component.strip_prefix("nvme").and_then(number) {
        let rest = rest.strip_prefix('c').and_then(number).unwrap_or(rest);
        return rest
            .strip_prefix('n')
            .and_then(number)
            .is_some_and(partition);
    }
    component
        .strip_prefix("mmcblk")
        .and_then(number)
        .is_some_and(|rest| {
            partition(rest)
                || rest == "rpmb"
                || rest.strip_prefix("boot").and_then(number) == Some("")
        })
}

/// `dddd:bb:dd.f` in hexadecimal.
pub(crate) fn is_pci_name(component: &str) -> bool {
    let bytes = component.as_bytes();
    bytes.len() == 12
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            4 | 7 => *byte == b':',
            10 => *byte == b'.',
            _ => byte.is_ascii_hexdigit(),
        })
}

/// An ACPI device: a hardware ID of 3 to 8 capitals and digits, `:` and a two-digit instance.
fn is_acpi_name(component: &str) -> bool {
    component.split_once(':').is_some_and(|(id, instance)| {
        (3..=8).contains(&id.len())
            && id
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
            && instance.len() == 2
            && instance.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

const UUID_LEN: usize = 36;
const MAC_LEN: usize = 17;

/// The identifier shapes in `bytes`, with where they are.
pub(crate) fn shapes(bytes: &[u8]) -> Vec<(Shape, Range<usize>)> {
    let mut found = Vec::new();
    let mut masked = bytes.to_vec();
    for start in 0..bytes.len() {
        let shape = if uuid_at(bytes, start) && bounded(bytes, start, UUID_LEN) {
            Some((Shape::Uuid, UUID_LEN))
        } else if mac_at(bytes, start) && bounded(bytes, start, MAC_LEN) {
            Some((Shape::MacAddress, MAC_LEN))
        } else {
            None
        };
        if let Some((shape, len)) = shape {
            found.push((shape, start..start + len));
            masked[start..start + len].fill(b' ');
        }
    }
    let mut start = 0;
    while start < masked.len() {
        if !masked[start].is_ascii_alphanumeric() {
            start += 1;
            continue;
        }
        let len = masked[start..]
            .iter()
            .position(|byte| !byte.is_ascii_alphanumeric())
            .unwrap_or(masked.len() - start);
        let run = &masked[start..start + len];
        if let Some(shape) = run_shape(run) {
            found.push((shape, start..start + len));
        }
        start += len;
    }
    found
}

fn run_shape(run: &[u8]) -> Option<Shape> {
    let letters = run.iter().any(u8::is_ascii_alphabetic);
    let digits = run.iter().any(u8::is_ascii_digit);
    if run.len() >= HEX_RUN && letters && digits && run.iter().all(u8::is_ascii_hexdigit) {
        return Some(Shape::HexRun);
    }
    let switches = run
        .windows(2)
        .filter(|pair| pair[0].is_ascii_digit() != pair[1].is_ascii_digit())
        .count();
    (run.len() >= ALPHANUMERIC_RUN && switches >= ALPHANUMERIC_SWITCHES)
        .then_some(Shape::AlphanumericRun)
}

/// Whether a UUID starts at `start` (its boundaries not checked).
fn uuid_at(bytes: &[u8], start: usize) -> bool {
    bytes.get(start..start + UUID_LEN).is_some_and(|candidate| {
        candidate
            .iter()
            .enumerate()
            .all(|(index, byte)| match index {
                8 | 13 | 18 | 23 => *byte == b'-',
                _ => byte.is_ascii_hexdigit(),
            })
    })
}

/// Whether a MAC address starts at `start` (its boundaries not checked).
fn mac_at(bytes: &[u8], start: usize) -> bool {
    bytes.get(start..start + MAC_LEN).is_some_and(|candidate| {
        let separator = candidate[2];
        (separator == b':' || separator == b'-')
            && candidate.iter().enumerate().all(|(index, byte)| {
                if index % 3 == 2 {
                    *byte == separator
                } else {
                    byte.is_ascii_hexdigit()
                }
            })
    })
}

/// Whether the match at `start..start + len` stands alone: no letter or digit around it.
pub(crate) fn bounded(bytes: &[u8], start: usize, len: usize) -> bool {
    let before = start
        .checked_sub(1)
        .and_then(|index| bytes.get(index))
        .is_some_and(u8::is_ascii_alphanumeric);
    let after = bytes
        .get(start + len)
        .is_some_and(u8::is_ascii_alphanumeric);
    !before && !after
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<Shape> {
        shapes(text.as_bytes())
            .into_iter()
            .map(|(shape, _)| shape)
            .collect()
    }

    #[test]
    fn identifiers_have_their_shapes() {
        for (text, shape) in [
            ("0a1b2c3d-0000-4000-8000-00000000beef", Shape::Uuid),
            ("aa:bb:cc:00:11:22", Shape::MacAddress),
            ("5001b448b1a2c3d4", Shape::HexRun),
            ("S7K9N1X0W2", Shape::AlphanumericRun),
        ] {
            assert_eq!(found(&format!("x {text} y")), [shape], "{text}");
        }
    }

    #[test]
    fn words_and_public_names_have_none() {
        for text in [
            "dm_crypt-0",
            "x86_64",
            "REDACTED-UUID-12",
            "pci0000:00",
            "subvolid=5",
        ] {
            assert_eq!(found(text), [], "{text}");
        }
        for name in [
            "nvme0n1p3",
            "nvme0c1n1",
            "mmcblk0p2",
            "0000:03:00.0",
            "PNP0A08:00",
        ] {
            assert!(is_public_name(name), "{name}");
        }
        assert!(!is_public_name("nvme0n1x"));
    }

    #[test]
    fn the_model_of_a_drive_is_known_by_its_place() {
        assert!(is_drive_model("/sys/devices/pci0000:00/nvme/nvme0/model"));
        assert!(is_drive_model(
            "/sys/devices/ata1/host0/target0:0:0/0:0:0:0/model"
        ));
        assert!(!is_drive_model("/sys/devices/other/model"));
        assert!(!is_drive_model("/media/nvme0/model"));
    }
}
