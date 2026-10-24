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

//! Block devices as the kernel names and numbers them.

use std::{fmt, str::FromStr};

use serde::{Serialize, Serializer};

use crate::{
    reading::{Reading, Reason, read_string},
    root::Root,
};

/// The number of a block device. An anonymous one, with the major number 0, stands for no device: the
/// kernel gives it to a filesystem that is not on one device alone, such as Btrfs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceNumber {
    /// The driver's number.
    pub major: u32,
    /// The device's number for its driver.
    pub minor: u32,
}

/// The major number of loop devices.
const LOOP: u32 = 7;

impl DeviceNumber {
    /// Whether it stands for no device.
    #[must_use]
    pub const fn is_anonymous(self) -> bool {
        self.major == 0
    }

    /// Whether it is a loop device's: a file that acts as a drive.
    #[must_use]
    pub const fn is_loop(self) -> bool {
        self.major == LOOP
    }
}

impl fmt::Display for DeviceNumber {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}", self.major, self.minor)
    }
}

/// A text that is not a device number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a device number")]
pub struct ParseDeviceNumberError;

impl FromStr for DeviceNumber {
    type Err = ParseDeviceNumberError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (major, minor) = text.split_once(':').ok_or(ParseDeviceNumberError)?;
        let number = |text: &str| text.parse().map_err(|_| ParseDeviceNumberError);
        Ok(Self {
            major: number(major)?,
            minor: number(minor)?,
        })
    }
}

impl Serialize for DeviceNumber {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

/// The number of the device a mount's `source` names (`/dev/sda1`, `/dev/mapper/home`), found through
/// `/sys`: a sandbox has no `/dev` of the host.
pub(crate) fn number_of(root: &Root, source: &str) -> Reading<DeviceNumber> {
    let name = match source.strip_prefix("/dev/mapper/") {
        Some(mapped) => match mapped_device(root, mapped) {
            Some(name) => name,
            None => return Reading::NoValue(Reason::NotListed),
        },
        None => match source.strip_prefix("/dev/") {
            Some(name) if !name.contains('/') => name.to_owned(),
            Some(_) | None => return Reading::NoValue(Reason::NotListed),
        },
    };
    match read_string(root, &format!("/sys/class/block/{name}/dev")) {
        Reading::Value(number) => number
            .parse()
            .map_or(Reading::NoValue(Reason::Malformed), Reading::Value),
        Reading::NoValue(reason) => Reading::NoValue(reason),
    }
}

/// The `dm-<n>` whose name is `mapped`.
fn mapped_device(root: &Root, mapped: &str) -> Option<String> {
    root.read_dir("/sys/class/block")
        .ok()?
        .into_iter()
        .filter(|name| name.starts_with("dm-"))
        .find(|name| {
            let own = read_string(root, &format!("/sys/class/block/{name}/dm/name"));
            own.value().is_some_and(|own| own == mapped)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_read_and_written() {
        let number: DeviceNumber = "259:3".parse().expect("a number");
        assert_eq!((number.major, number.minor), (259, 3));
        assert_eq!(number.to_string(), "259:3");
        for text in ["", "259", "259:", ":3", "259:3:1", "-1:3", "a:b"] {
            assert_eq!(
                text.parse::<DeviceNumber>(),
                Err(ParseDeviceNumberError),
                "{text:?}"
            );
        }
    }
}
