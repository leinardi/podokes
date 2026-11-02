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

//! How fast the connection of a drive is, and what of it holds the drive back.
//!
//! The hints say facts of the connection, never whose fault it is: that a cable or a drive could do
//! more is not in `/sys`. A hint needs every value it is made of; one that is missing gives none.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{
    drives::{Transport, usb_device},
    reading::{Reading, Reason, read_attribute, read_string},
    root::Root,
};

/// The rate of a USB 2.0 link, in Mb/s.
const USB_2: u32 = 480;

/// The generation of a PCI Express link, by its rate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PcieGeneration {
    /// 1.0, 2.5 GT/s.
    Gen1,
    /// 2.0, 5 GT/s.
    Gen2,
    /// 3.0, 8 GT/s.
    Gen3,
    /// 4.0, 16 GT/s.
    Gen4,
    /// 5.0, 32 GT/s.
    Gen5,
    /// 6.0, 64 GT/s.
    Gen6,
}

impl PcieGeneration {
    /// The first number of its name: 3 for PCI Express 3.0.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Gen1 => 1,
            Self::Gen2 => 2,
            Self::Gen3 => 3,
            Self::Gen4 => 4,
            Self::Gen5 => 5,
            Self::Gen6 => 6,
        }
    }

    /// What a lane carries, in kB/s: the rate less its encoding, before the packets' own overhead.
    ///
    /// From the PCI Express Base Specification: 8b/10b for 2.5 and 5 GT/s, 128b/130b from 8 to
    /// 32 GT/s, and 242 bytes of each 256 of a flit for 64 GT/s.
    const fn lane_kilobytes(self) -> u32 {
        match self {
            Self::Gen1 => 250_000,
            Self::Gen2 => 500_000,
            Self::Gen3 => 984_615,
            Self::Gen4 => 1_969_231,
            Self::Gen5 => 3_938_462,
            Self::Gen6 => 7_562_500,
        }
    }
}

/// A text that is not the rate of a PCI Express link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not the rate of a PCI Express link")]
pub struct ParsePcieGenerationError;

impl FromStr for PcieGeneration {
    type Err = ParsePcieGenerationError;

    /// Parses the text of the kernel, `8.0 GT/s PCIe`, or `8 GT/s` for an older one.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (rate, _) = text.split_once(" GT/s").ok_or(ParsePcieGenerationError)?;
        match rate.strip_suffix(".0").unwrap_or(rate) {
            "2.5" => Ok(Self::Gen1),
            "5" => Ok(Self::Gen2),
            "8" => Ok(Self::Gen3),
            "16" => Ok(Self::Gen4),
            "32" => Ok(Self::Gen5),
            "64" => Ok(Self::Gen6),
            _ => Err(ParsePcieGenerationError),
        }
    }
}

/// The rate and the width of a PCI Express link.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PcieLink {
    /// The generation of the rate.
    pub generation: PcieGeneration,
    /// The number of lanes.
    pub lanes: u8,
}

impl PcieLink {
    /// What it carries, in kB/s.
    fn kilobytes(self) -> u32 {
        self.generation
            .lane_kilobytes()
            .saturating_mul(u32::from(self.lanes))
    }

    /// The best link between two ends that can do `self` and `other`.
    fn shared_with(self, other: Self) -> Self {
        Self {
            generation: self.generation.min(other.generation),
            lanes: self.lanes.min(other.lanes),
        }
    }
}

/// One end of a PCI Express link: a drive, or a bridge above it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PcieEnd {
    /// The link now. Some drives lower its rate while they are idle.
    pub current: Reading<PcieLink>,
    /// The best link this end can do.
    pub maximum: Reading<PcieLink>,
}

/// The connection of a drive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    /// PCI Express.
    Pcie {
        /// The end of the drive.
        drive: PcieEnd,
        /// The bridges above it, the closest first: the slot, then what the slot hangs from. A bridge
        /// in a Thunderbolt tunnel gives a rate that is not the tunnel's, so nothing decides on
        /// those above the slot.
        bridges: Vec<PcieEnd>,
    },
    /// USB.
    Usb {
        /// The rate of the link, in Mb/s.
        speed: Reading<u32>,
        /// The rate of the hub it is plugged into, in Mb/s: the most its port allows.
        port: Reading<u32>,
    },
    /// SATA.
    Sata {
        /// The rate of the link, in Mb/s.
        speed: Reading<u32>,
        /// The rate the kernel limits it to, in Mb/s. Most ports have no limit, and no value.
        limit: Reading<u32>,
    },
}

/// What holds a drive back. The interface makes a sentence of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hint {
    /// The slot does less than the drive.
    SlotLimitsDrive {
        /// The best link of the drive.
        drive: PcieLink,
        /// The best link of the slot.
        slot: PcieLink,
        /// About what the two can do together, in MB/s.
        megabytes: u32,
    },
    /// The port allows more than the link does.
    PortAllowsMore {
        /// The rate of the link, in Mb/s.
        speed: u32,
        /// The rate of the port, in Mb/s.
        port: u32,
    },
    /// The link is USB 2.0, whatever the port allows.
    Usb2 {
        /// About what it carries, in MB/s.
        megabytes: u32,
    },
}

impl Link {
    /// About the most the link carries as it is now, in MB/s, if its rate is known.
    #[must_use]
    pub fn megabytes(&self) -> Option<u32> {
        match self {
            Self::Pcie { drive, .. } => drive.current.value().map(|link| about(link.kilobytes())),
            Self::Usb { speed, .. } => usb_megabytes(*speed.value()?),
            Self::Sata { speed, .. } => sata_megabytes(*speed.value()?),
        }
    }

    /// What of the link holds the drive back.
    #[must_use]
    pub fn hint(&self) -> Option<Hint> {
        match self {
            // By the best each end can do: the rate now may be that of an idle drive.
            Self::Pcie { drive, bridges } => {
                let drive = *drive.maximum.value()?;
                let slot = *bridges.first()?.maximum.value()?;
                let shared = drive.shared_with(slot);
                (shared.kilobytes() < drive.kilobytes()).then(|| Hint::SlotLimitsDrive {
                    drive,
                    slot,
                    megabytes: about(shared.kilobytes()),
                })
            }
            Self::Usb { speed, port } => {
                let speed = *speed.value()?;
                if speed == USB_2 {
                    return usb_megabytes(speed).map(|megabytes| Hint::Usb2 { megabytes });
                }
                let port = *port.value()?;
                (port > speed).then_some(Hint::PortAllowsMore { speed, port })
            }
            // A port does not say what more it could do.
            Self::Sata { .. } => None,
        }
    }
}

/// `kilobytes` per second in MB/s, to two digits: the overhead of the packets is not known better.
fn about(kilobytes: u32) -> u32 {
    let megabytes = kilobytes / 1000;
    let mut unit = 1;
    while megabytes / unit >= 100 {
        unit *= 10;
    }
    (megabytes + unit / 2) / unit * unit
}

/// About what a USB link of `megabits` carries, in MB/s.
///
/// USB 2.0: a microframe has room for 13 bulk packets of 512 bytes (specification, 5.8.4), 53 MB/s,
/// and drives get about 40 of it. From 5 Gb/s, the rate less its encoding (USB 3.2 specification):
/// 8b/10b for 5 Gb/s, 128b/132b for each lane of 10 Gb/s.
const fn usb_megabytes(megabits: u32) -> Option<u32> {
    match megabits {
        USB_2 => Some(40),
        5_000 => Some(500),
        10_000 => Some(1_200),
        20_000 => Some(2_400),
        _ => None,
    }
}

/// What a SATA link of `megabits` carries, in MB/s: the rate less its 8b/10b encoding (Serial ATA
/// specification).
const fn sata_megabytes(megabits: u32) -> Option<u32> {
    match megabits {
        1_500 => Some(150),
        3_000 => Some(300),
        6_000 => Some(600),
        _ => None,
    }
}

/// The connection of the disk at `directory`, a path below `/sys/devices`.
pub(crate) fn read(root: &Root, directory: &str, transport: Transport) -> Reading<Link> {
    match transport {
        Transport::Nvme => pcie(root, directory),
        Transport::Usb => usb(root, directory),
        Transport::Sata => sata(root, directory),
        // Their connections say no rate, or none that is known here.
        Transport::Mmc | Transport::Virtio | Transport::Other => {
            Reading::NoValue(Reason::NotListed)
        }
    }
}

fn pcie(root: &Root, directory: &str) -> Reading<Link> {
    let controller = match controller(root, directory) {
        Ok(controller) => controller,
        Err(reason) => return Reading::NoValue(reason),
    };
    // The functions from the drive up to its root bus, `pci0000:00`.
    let mut ends = Vec::new();
    let mut path = controller.as_str();
    while let Some((parent, name)) = path.rsplit_once('/') {
        if is_pci_function(name) {
            ends.push(pcie_end(root, path));
        } else if !ends.is_empty() {
            break;
        }
        path = parent;
    }
    let mut ends = ends.into_iter();
    ends.next()
        .map_or(Reading::NoValue(Reason::NotListed), |drive| {
            Reading::Value(Link::Pcie {
                drive,
                bridges: ends.collect(),
            })
        })
}

/// The directory of the controller of the NVMe disk at `directory`. A disk that can have several is not
/// below any of them, and its directory's parent links them.
fn controller(root: &Root, directory: &str) -> Result<String, Reason> {
    if !directory.starts_with("/sys/devices/virtual/") {
        return Ok(directory.to_owned());
    }
    let (subsystem, _) = directory.rsplit_once('/').ok_or(Reason::Malformed)?;
    let controllers: Vec<String> = root
        .read_dir(subsystem)?
        .into_iter()
        .filter(|name| {
            name.strip_prefix("nvme").is_some_and(|number| {
                !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
            })
        })
        .collect();
    match controllers.as_slice() {
        [controller] => Ok(root.real_path(&format!("{subsystem}/{controller}"))?),
        // None, or several paths to one drive: no link is the drive's.
        _ => Err(Reason::NotListed),
    }
}

/// Whether `name` is that of a PCI function: `0000:01:00.0`.
fn is_pci_function(name: &str) -> bool {
    let is_hexadecimal =
        |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_hexdigit());
    let mut parts = name.split(':');
    let (Some(domain), Some(bus), Some(device), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    is_hexadecimal(domain)
        && is_hexadecimal(bus)
        && device
            .split_once('.')
            .is_some_and(|(slot, function)| is_hexadecimal(slot) && is_hexadecimal(function))
}

fn pcie_end(root: &Root, directory: &str) -> PcieEnd {
    let link = |which: &str| {
        let generation = match read_string(root, &format!("{directory}/{which}_link_speed")) {
            Reading::Value(text) if text.starts_with("Unknown") => {
                return Reading::NoValue(Reason::NoValueNow);
            }
            Reading::Value(text) => match text.parse() {
                Ok(generation) => generation,
                Err(ParsePcieGenerationError) => return Reading::NoValue(Reason::Malformed),
            },
            Reading::NoValue(reason) => return Reading::NoValue(reason),
        };
        match read_attribute(root, &format!("{directory}/{which}_link_width")) {
            // The kernel says 0 for a link that is down and 255 for one it cannot read.
            Reading::Value(lanes @ 1..=32) => Reading::Value(PcieLink { generation, lanes }),
            Reading::Value(_) => Reading::NoValue(Reason::NoValueNow),
            Reading::NoValue(reason) => Reading::NoValue(reason),
        }
    };
    PcieEnd {
        current: link("current"),
        maximum: link("max"),
    }
}

fn usb(root: &Root, directory: &str) -> Reading<Link> {
    let Some(device) = usb_device(root, directory) else {
        return Reading::NoValue(Reason::NotListed);
    };
    // The directory above a USB device is that of the hub it is plugged into.
    let hub = device.rsplit_once('/').map_or("", |(hub, _)| hub);
    Reading::Value(Link::Usb {
        speed: read_attribute(root, &format!("{device}/speed")),
        port: read_attribute(root, &format!("{hub}/speed")),
    })
}

fn sata(root: &Root, directory: &str) -> Reading<Link> {
    let components: Vec<&str> = directory.split('/').collect();
    let port = components.iter().position(|component| {
        component.strip_prefix("ata").is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        })
    });
    let Some((above, number)) = port.and_then(|index| {
        let above = components.get(..=index)?.join("/");
        Some((above, components.get(index)?.strip_prefix("ata")?))
    }) else {
        return Reading::NoValue(Reason::NotListed);
    };
    // Behind a port multiplier each drive has a link of its own, by the channel of its address.
    let own = components
        .iter()
        .find_map(|component| component.strip_prefix("target"))
        .and_then(|address| address.split(':').nth(1))
        .map(|channel| format!("link{number}.{channel}"))
        .filter(|link| root.exists(&format!("{above}/{link}")));
    let link = own.unwrap_or_else(|| format!("link{number}"));
    let rate = |name: &str| sata_rate(root, &format!("{above}/{link}/ata_link/{link}/{name}"));
    Reading::Value(Link::Sata {
        speed: rate("sata_spd"),
        limit: rate("sata_spd_limit"),
    })
}

/// The rate at `path`, "6.0 Gbps", in Mb/s.
fn sata_rate(root: &Root, path: &str) -> Reading<u32> {
    match read_string(root, path) {
        Reading::Value(text) => match text.as_str() {
            "1.5 Gbps" => Reading::Value(1_500),
            "3.0 Gbps" => Reading::Value(3_000),
            "6.0 Gbps" => Reading::Value(6_000),
            "<unknown>" => Reading::NoValue(Reason::NoValueNow),
            _ => Reading::NoValue(Reason::Malformed),
        },
        Reading::NoValue(reason) => Reading::NoValue(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rate_is_a_generation() {
        for (text, number) in [
            ("2.5 GT/s PCIe", 1),
            ("5.0 GT/s PCIe", 2),
            ("8 GT/s", 3),
            ("16.0 GT/s PCIe", 4),
            ("32.0 GT/s PCIe", 5),
            ("64.0 GT/s PCIe", 6),
        ] {
            assert_eq!(
                text.parse::<PcieGeneration>().map(PcieGeneration::number),
                Ok(number),
                "{text}"
            );
        }
        for text in ["Unknown", "Unknown speed", "", "9.0 GT/s PCIe"] {
            assert_eq!(
                text.parse::<PcieGeneration>(),
                Err(ParsePcieGenerationError),
                "{text}"
            );
        }
    }

    #[test]
    fn a_limit_has_two_digits() {
        let four_lanes = |generation| {
            about(
                PcieLink {
                    generation,
                    lanes: 4,
                }
                .kilobytes(),
            )
        };
        assert_eq!(four_lanes(PcieGeneration::Gen1), 1_000);
        assert_eq!(four_lanes(PcieGeneration::Gen3), 3_900);
        assert_eq!(four_lanes(PcieGeneration::Gen4), 7_900);
        assert_eq!(four_lanes(PcieGeneration::Gen5), 16_000);
        assert_eq!(about(99_000), 99);
    }

    #[test]
    fn a_function_is_told_from_a_bus() {
        assert!(is_pci_function("0000:01:00.0"));
        assert!(is_pci_function("10000:e1:00.0"));
        for name in [
            "pci0000:00",
            "nvme0",
            "5:0:0:0",
            "target5:0:0",
            "0000:01:00",
        ] {
            assert!(!is_pci_function(name), "{name}");
        }
    }
}
