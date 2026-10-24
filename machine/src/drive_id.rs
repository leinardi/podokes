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

//! The pages of a drive's vital product data (SCSI Primary Commands), as sysfs gives them.
//!
//! A page has a header of four bytes: the kind of device, the page, and the length of the rest, most
//! significant byte first.

use std::{fmt::Write as _, ops::Range};

/// The length of a page's header.
const HEADER: usize = 4;
/// Where the model is in the page `0x89` (ATA Information): the words 27 to 46 of the drive's IDENTIFY
/// DEVICE data, which starts at byte 60 (SCSI / ATA Translation).
pub(crate) const ATA_MODEL: Range<usize> = 114..154;
/// Where the IDENTIFY DEVICE data starts; what is before it describes the translation.
const ATA_IDENTIFY: usize = 60;

/// The serial number the page `0x80` holds, trimmed.
pub(crate) fn serial_page(page: &[u8]) -> Option<&str> {
    let serial = std::str::from_utf8(page.get(HEADER..)?).ok()?;
    Some(serial.trim_matches(|character: char| character.is_whitespace() || character == '\0'))
}

/// The model the page `0x89` holds, whole. ATA writes text with the bytes of each pair swapped.
pub(crate) fn ata_model(page: &[u8]) -> Option<String> {
    let swapped = page.get(ATA_MODEL)?;
    let bytes: Vec<u8> = swapped
        .chunks(2)
        .flat_map(|pair| pair.iter().rev().copied())
        .collect();
    let model = String::from_utf8(bytes).ok()?;
    let model =
        model.trim_matches(|character: char| character.is_whitespace() || character == '\0');
    (!model.is_empty()).then(|| model.to_owned())
}

/// The page `page` with `serial` as all of its contents.
pub(crate) fn with_serial(page: &[u8], serial: &str) -> Vec<u8> {
    let mut changed: Vec<u8> = page.iter().copied().take(2).collect();
    let length = u16::try_from(serial.len()).unwrap_or(u16::MAX);
    changed.extend(length.to_be_bytes());
    changed.extend(serial.as_bytes());
    changed
}

/// The page `0x89` with nothing left of the drive's data but the model: it holds the serial number,
/// the World Wide Name and what the vendor likes.
pub(crate) fn model_only(page: &[u8]) -> Vec<u8> {
    page.iter()
        .enumerate()
        .map(|(index, byte)| {
            if index < ATA_IDENTIFY || ATA_MODEL.contains(&index) {
                *byte
            } else {
                0
            }
        })
        .collect()
}

/// `bytes` in hexadecimal digits.
pub(crate) fn hexadecimal(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        // Writing to a String does not fail.
        let _infallible = write!(text, "{byte:02x}");
        text
    })
}
