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

//! The drives of the computer, and the one behind a mounted filesystem.
//!
//! A drive is a disk of the kernel that is a device: a loop device, a device-mapper device or an array
//! is made of others and is followed down to them. What is behind a filesystem is one drive only when
//! every step says so. A wrong drive would give a test the counters of another, so whatever is
//! missing or does not agree makes the drive unknown, and never a guess.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;

use crate::{
    block::{self, DeviceNumber},
    drive_id,
    links::{self, Hint, Link},
    mountinfo::{self, Mount},
    private::Private,
    reading::{Reading, Reason, read_attribute, read_string},
    redact,
    root::{Bound, Root},
    udev,
};

/// The unit of the sizes and counters of a block device, whatever its own sectors are.
const SECTOR: u64 = 512;
/// Between the parts of what a drive is known by. No serial number has it: each is one line.
const BETWEEN_PARTS: &str = "\n";
/// How much of the hash of a serial number is kept: 128 bits.
const HASH_BYTES: usize = 16;
/// The most devices made of others that are followed: a filesystem on LVM on LUKS on a partition is
/// four.
const MAX_LAYERS: usize = 16;

/// What is behind a mounted filesystem.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Behind {
    /// One drive.
    Drive {
        /// Its name, as in [`Drive::name`].
        name: String,
        /// The devices between the filesystem and the drive, from the top.
        layers: Vec<Layer>,
    },
    /// Not one drive, so its counters cannot vouch for a result.
    NotOneDrive(NotOneDrive),
    /// What is behind it cannot be told.
    Unknown(Reason),
}

/// What is behind a filesystem that is not on one drive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotOneDrive {
    /// Another computer.
    Network,
    /// A ZFS pool.
    Zfs,
    /// A file that acts as a drive.
    Loop,
    /// Several drives, or an array: the drives that were found, which need not be all.
    Several(Vec<String>),
    /// A device the kernel makes up, such as compressed memory or a drive of another computer.
    Virtual,
}

/// A device between a filesystem and its drive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Layer {
    /// A partition, with its name.
    Partition(String),
    /// An encrypted volume, with the name it was opened with.
    Encrypted(String),
    /// A logical volume, with its name.
    LogicalVolume(String),
    /// Any other device made of others, with its name.
    Mapped(String),
}

/// How a drive is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    /// `NVMe`, on PCI Express.
    Nvme,
    /// SATA, or the ATA before it.
    Sata,
    /// USB.
    Usb,
    /// An SD card or a soldered `eMMC`.
    Mmc,
    /// The drive of a virtual machine.
    Virtio,
    /// Anything else.
    Other,
}

/// What of a drive is in use, as far as this process can see.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Use {
    /// A filesystem on it is mounted.
    Mounted,
    /// Another device is made of it, an encrypted volume for example, but no mount of that is seen.
    Held,
    /// Neither is seen. In the Flatpak a filesystem that is mounted outside the folders of the
    /// sandbox is not seen either.
    NotSeen,
}

/// A drive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Drive {
    /// The kernel's name, `sda`. It is another one after a restart: [`Drive::id`] is not.
    pub name: String,
    /// The number of the device.
    pub device: DeviceNumber,
    /// The model, as the drive says it.
    pub model: Reading<String>,
    /// The size, in bytes.
    pub size: Reading<u64>,
    /// Whether the kernel says that its medium can be taken out.
    pub removable: Reading<bool>,
    /// Whether the kernel says that it spins. It says so of some USB sticks: nothing decides on it.
    pub rotational: Reading<bool>,
    /// How it is connected.
    pub transport: Transport,
    /// How many partitions it has.
    pub partitions: usize,
    /// Whether one of them, or the volume on the whole drive, was made by Windows, by its type or its
    /// filesystem.
    pub from_windows: bool,
    /// What of it is in use.
    pub in_use: Use,
    /// The link it is connected by.
    pub link: Reading<Link>,
    /// What of the link holds it back, if anything does.
    pub hint: Option<Hint>,
    /// The serial number, which leaves this crate only when it is asked for.
    #[serde(skip)]
    pub serial: Option<Private<String>>,
    /// What tells it from another drive of its model: what [`Drive::id`] hashes.
    #[serde(skip)]
    distinct_by: Option<Private<String>>,
}

/// What a drive is known by: its model and a hash of its serial number, which tells nothing without
/// the key.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct DriveId {
    /// The model, if the drive says one.
    pub model: Option<String>,
    /// The first 128 bits of the HMAC-SHA-256 of the serial numbers, in hexadecimal digits; `None` for
    /// a drive that has none, which its model alone does not tell from another.
    pub serial_hash: Option<String>,
}

/// The key of the hashes, random for each installation. Whoever keeps it can tell whether a drive is
/// one with a serial number they know.
#[derive(Clone)]
pub struct IdentityKey([u8; 32]);

impl IdentityKey {
    /// The key `bytes`, which the caller made and keeps.
    #[must_use]
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// The hash of `serial`: that of a drive with this serial number alone, as [`DriveId::serial_hash`] has it.
    #[must_use]
    pub fn hash(&self, serial: &str) -> Option<String> {
        // HMAC takes a key of any length, so this is never an error.
        let mut hash = Hmac::<Sha256>::new_from_slice(&self.0).ok()?;
        hash.update(serial.as_bytes());
        let hash = hash.finalize().into_bytes();
        Some(drive_id::hexadecimal(hash.get(..HASH_BYTES)?))
    }
}

impl fmt::Debug for IdentityKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("IdentityKey(..)")
    }
}

impl Drive {
    /// Whether it is plugged in through USB; any other drive is a part of the computer.
    #[must_use]
    pub const fn is_usb(&self) -> bool {
        matches!(self.transport, Transport::Usb)
    }

    /// Whether [`Drive::id`] hashes one serial number and nothing else, so that a text can be compared with the hash.
    #[must_use]
    pub fn is_known_by_one_serial(&self) -> bool {
        self.distinct_by
            .as_ref()
            .is_some_and(|parts| !parts.expose().contains(BETWEEN_PARTS))
    }

    /// What the drive is known by with `key`. It stays the same after a restart and in another port.
    ///
    /// A drive in a USB enclosure is known by the serial numbers of the enclosure and of the drive,
    /// and by its place among the drives of the enclosure. So it is another one when it is moved to
    /// another enclosure, to another bay or into the computer. Two drives of one model that are used
    /// in turn in an enclosure which hides their serial numbers are the same one.
    #[must_use]
    pub fn id(&self, key: &IdentityKey) -> DriveId {
        let serial_hash = self
            .distinct_by
            .as_ref()
            .and_then(|serials| key.hash(serials.expose()));
        DriveId {
            model: self.model.value().cloned(),
            serial_hash,
        }
    }
}

/// Every drive of the computer, by name. An empty card reader is none.
#[must_use]
pub fn read(root: &Root) -> Reading<Vec<Drive>> {
    let names = match root.read_dir("/sys/block") {
        Ok(names) => names,
        Err(failure) => return Reading::NoValue(failure.into()),
    };
    let mounted = mounted_drives(root);
    Reading::Value(
        names
            .into_iter()
            .filter_map(|name| {
                let directory = root.real_path(&format!("/sys/block/{name}")).ok()?;
                is_drive(root, &name, &directory).then(|| {
                    let mut drive = describe(root, name, &directory)?;
                    if mounted.contains(&drive.name) {
                        drive.in_use = Use::Mounted;
                    }
                    Some(drive)
                })?
            })
            .collect(),
    )
}

/// The names of the drives a filesystem this process sees is on.
fn mounted_drives(root: &Root) -> BTreeSet<String> {
    let mut drives = BTreeSet::new();
    for mount in mountinfo::read(root).unwrap_or_default() {
        if mount.stores_data() && !mount.device.is_loop() {
            match behind(root, &mount) {
                Behind::Drive { name, .. } => {
                    drives.insert(name);
                }
                Behind::NotOneDrive(NotOneDrive::Several(names)) => drives.extend(names),
                Behind::NotOneDrive(_) => {}
                Behind::Unknown(_) => drives.extend(source_drives(root, &mount)),
            }
        }
    }
    drives
}

/// The drives the source of `mount` is on: enough to say that they are in use, and not that the
/// filesystem is on no other.
fn source_drives(root: &Root, mount: &Mount) -> BTreeSet<String> {
    let mut walk = Walk::default();
    if let Some(number) = block::number_of(root, &mount.source).value() {
        // What stopped it does not matter: what was found by then is in use.
        let _ = walk.device(root, *number);
    }
    walk.drives
}

/// Whether the disk `name` of the kernel, at `directory`, is a drive.
fn is_drive(root: &Root, name: &str, directory: &str) -> bool {
    // An optical drive has no use here; the boot and replay-protected areas of an eMMC are parts of
    // it; a hidden disk is one of the paths to an NVMe drive.
    let is_part = name.starts_with("mmcblk") && (name.contains("boot") || name.contains("rpmb"));
    let is_hidden = read_string(root, &format!("{directory}/hidden"))
        .value()
        .is_some_and(|hidden| hidden == "1");
    !name.starts_with("sr")
        && !is_part
        && !is_hidden
        && !is_virtual(directory)
        && read_attribute::<u64>(root, &format!("{directory}/size")).value() != Some(&0)
}

/// Whether the disk at `directory` is no device: the kernel makes it up. An NVMe drive with several
/// paths is below a directory of its own there.
fn is_virtual(directory: &str) -> bool {
    directory.starts_with("/sys/devices/virtual/")
        && !directory.starts_with("/sys/devices/virtual/nvme-subsystem/")
}

fn describe(root: &Root, name: String, directory: &str) -> Option<Drive> {
    let attribute = |name: &str| format!("{directory}/{name}");
    let flag = |name: &str| match read_attribute::<u8>(root, &attribute(name)) {
        Reading::Value(value) => Reading::Value(value != 0),
        Reading::NoValue(reason) => Reading::NoValue(reason),
    };
    let device: DeviceNumber = *read_attribute(root, &attribute("dev")).value()?;
    let transport = transport(&name, directory);
    let udev = udev::properties(root, device).unwrap_or_default();
    let partitions = partitions(root, &name, directory);
    let link = links::read(root, directory, transport);
    let serials = serials(root, directory, transport, &udev);
    let is_held = std::iter::once(directory.to_owned())
        .chain(partitions.iter().map(|partition| attribute(partition)))
        .any(|device| {
            root.read_dir(&format!("{device}/holders"))
                .is_ok_and(|holders| !holders.is_empty())
        });
    Some(Drive {
        device,
        model: model(root, directory, transport, &udev),
        size: read_attribute::<u64>(root, &attribute("size"))
            .map(|sectors| sectors.saturating_mul(SECTOR)),
        removable: flag("removable"),
        rotational: flag("queue/rotational"),
        transport,
        // A volume can also be on the whole drive, without partitions.
        from_windows: is_from_windows(root, directory)
            || partitions
                .iter()
                .any(|partition| is_from_windows(root, &attribute(partition))),
        partitions: partitions.len(),
        in_use: if is_held { Use::Held } else { Use::NotSeen },
        hint: link.value().and_then(Link::hint),
        link,
        distinct_by: distinct_by(&serials, directory, transport),
        serial: serials.into_iter().next().map(Private::new),
        name,
    })
}

/// How the disk `name` at `directory`, a path below `/sys/devices`, is connected.
fn transport(name: &str, directory: &str) -> Transport {
    let has = |bus: &str| {
        directory.split('/').any(|component| {
            component.strip_prefix(bus).is_some_and(|number| {
                !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
            })
        })
    };
    if name.starts_with("nvme") {
        Transport::Nvme
    } else if name.starts_with("mmcblk") {
        Transport::Mmc
    } else if has("usb") {
        Transport::Usb
    } else if has("virtio") {
        Transport::Virtio
    } else if has("ata") {
        Transport::Sata
    } else {
        Transport::Other
    }
}

/// The names of the partitions of the disk `name`.
fn partitions(root: &Root, name: &str, directory: &str) -> Vec<String> {
    root.read_dir(directory)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| {
            entry.starts_with(name) && root.exists(&format!("{directory}/{entry}/partition"))
        })
        .collect()
}

/// The model: whole from the ATA information, which the kernel cuts at 16 characters.
fn model(
    root: &Root,
    directory: &str,
    transport: Transport,
    udev: &BTreeMap<String, String>,
) -> Reading<String> {
    let attribute = match transport {
        Transport::Mmc => "name",
        Transport::Nvme
        | Transport::Sata
        | Transport::Usb
        | Transport::Virtio
        | Transport::Other => "model",
    };
    // A SATA drive behind a SAS controller does not show that it is one.
    let ata = matches!(transport, Transport::Sata | Transport::Other)
        .then(|| root.read_bytes(&format!("{directory}/device/vpd_pg89"), Bound::VPD))
        .and_then(Result::ok)
        .and_then(|page| drive_id::ata_model(&page));
    let sysfs = || read_string(root, &format!("{directory}/device/{attribute}"));
    match ata.map_or_else(sysfs, Reading::Value) {
        Reading::Value(model) if !model.is_empty() => Reading::Value(model),
        Reading::Value(_) => udev_model(udev, Reason::NoValueNow),
        Reading::NoValue(reason) => udev_model(udev, reason),
    }
}

/// The model udev knows, or `reason`.
fn udev_model(udev: &BTreeMap<String, String>, reason: Reason) -> Reading<String> {
    udev.get(udev::MODEL)
        .map_or(Reading::NoValue(reason), |model| {
            Reading::Value(model.clone())
        })
}

/// The serial numbers of the disk at `directory`, the first being the one to show: none that firmware
/// writes where it has none. Only a USB disk has two, that of the USB device and its own.
fn serials(
    root: &Root,
    directory: &str,
    transport: Transport,
    udev: &BTreeMap<String, String>,
) -> Vec<String> {
    let page = || {
        let page = root
            .read_bytes(&format!("{directory}/device/vpd_pg80"), Bound::VPD)
            .ok()?;
        drive_id::serial_page(&page).map(str::to_owned)
    };
    let attribute = |path: String| read_string(root, &path).value().cloned();
    let candidates = match transport {
        Transport::Nvme | Transport::Mmc => {
            vec![attribute(format!("{directory}/device/serial"))]
        }
        Transport::Virtio => vec![attribute(format!("{directory}/serial"))],
        // The one of the USB device first: some adapters make up the one of the drive inside.
        Transport::Usb => vec![
            usb_device(root, directory).and_then(|device| attribute(format!("{device}/serial"))),
            page(),
        ],
        Transport::Sata | Transport::Other => vec![page()],
    };
    let is_usable = |serial: &String| !redact::identifies_nothing(serial);
    let mut serials: Vec<String> = candidates.into_iter().flatten().filter(is_usable).collect();
    serials.dedup();
    if serials.is_empty() {
        serials.extend(
            udev.get(udev::SERIAL)
                .filter(|serial| is_usable(serial))
                .cloned(),
        );
    }
    serials
}

/// What tells the disk at `directory` from another of its model: its serial numbers and, for one of
/// several disks of a USB device, which of them it is. `None` without a serial number.
fn distinct_by(
    serials: &[String],
    directory: &str,
    transport: Transport,
) -> Option<Private<String>> {
    if serials.is_empty() {
        return None;
    }
    let place = (transport == Transport::Usb)
        .then(|| place_in_usb_device(directory))
        .flatten();
    let parts: Vec<&str> = serials.iter().map(String::as_str).chain(place).collect();
    Some(Private::new(parts.join(BETWEEN_PARTS)))
}

/// The channel, target and unit of the SCSI disk at `directory`, unless it is the first of its USB
/// device. The number of the host before them is another one each time.
fn place_in_usb_device(directory: &str) -> Option<&str> {
    let (above, _) = directory.rsplit_once("/block/")?;
    let (_, address) = above.rsplit_once('/')?;
    let (_, place) = address.split_once(':')?;
    (place != "0:0:0").then_some(place)
}

/// The directory of the USB device the disk at `directory` hangs from: the closest one above it that
/// has a speed.
pub(crate) fn usb_device(root: &Root, directory: &str) -> Option<String> {
    let mut directory = directory;
    while let Some((parent, _)) = directory.rsplit_once('/') {
        if parent == "/sys/devices" {
            return None;
        }
        if root.exists(&format!("{parent}/speed")) && root.exists(&format!("{parent}/devnum")) {
            return Some(parent.to_owned());
        }
        directory = parent;
    }
    None
}

/// Whether Windows made the partition at `directory`: a type only it uses, or its filesystem. The type
/// of a basic data partition is not one: other systems use it for a volume they share.
fn is_from_windows(root: &Root, directory: &str) -> bool {
    const TYPES: [&str; 5] = [
        // Microsoft reserved, Windows recovery, and the two of the logical disk manager; the last is
        // the hidden recovery partition of an MBR.
        "e3c9e316-0b5c-4db8-817d-f92df00215ae",
        "de94bba4-06d1-4d40-a16a-bfd50179d6ac",
        "5808c8aa-7e8f-42e0-85d2-e1e90434cfb3",
        "af9b60a0-1431-4f62-bc68-3311714a69ad",
        "0x27",
    ];
    const FILE_SYSTEMS: [&str; 3] = ["ntfs", "BitLocker", "ReFS"];
    let Some(device) = read_attribute(root, &format!("{directory}/dev"))
        .value()
        .copied()
    else {
        return false;
    };
    let udev = udev::properties(root, device).unwrap_or_default();
    let is = |name: &str, known: &[&str]| {
        udev.get(name)
            .is_some_and(|value| known.contains(&value.as_str()))
    };
    is(udev::PARTITION_TYPE, &TYPES) || is(udev::FS_TYPE, &FILE_SYSTEMS)
}

/// What is behind `mount`.
pub(crate) fn behind(root: &Root, mount: &Mount) -> Behind {
    if mount.is_network {
        return Behind::NotOneDrive(NotOneDrive::Network);
    }
    if mount.fs_type == "zfs" {
        return Behind::NotOneDrive(NotOneDrive::Zfs);
    }
    let device = if mount.fs_type == "btrfs" {
        btrfs_device(root, mount)
    } else if mount.device.is_anonymous() {
        // A filesystem that can be on several devices, and does not say on which.
        Err(Stop::Unknown(Reason::NotListed))
    } else {
        Ok(mount.device)
    };
    let mut walk = Walk::default();
    match device.and_then(|device| walk.device(root, device)) {
        Err(Stop::Unknown(reason)) => Behind::Unknown(reason),
        Err(Stop::NotOneDrive(what)) => Behind::NotOneDrive(what),
        Ok(()) => {
            let mut drives = walk.drives.into_iter();
            match (drives.next(), drives.next()) {
                (Some(name), None) => Behind::Drive {
                    name,
                    layers: walk.layers,
                },
                (Some(first), Some(second)) => Behind::NotOneDrive(NotOneDrive::Several(
                    [first, second].into_iter().chain(drives).collect(),
                )),
                (None, _) => Behind::Unknown(Reason::NotListed),
            }
        }
    }
}

/// Why the way down to a drive ends before one.
enum Stop {
    NotOneDrive(NotOneDrive),
    Unknown(Reason),
}

/// The only device of the Btrfs filesystem `mount`, when everything the kernel says of its members
/// agrees that there is one: `devinfo` lists every member the filesystem has, a missing one too,
/// `devices` those that are there, and the one that is there is the source of the mount.
fn btrfs_device(root: &Root, mount: &Mount) -> Result<DeviceNumber, Stop> {
    const FILE_SYSTEMS: &str = "/sys/fs/btrfs";
    let unknown = |reason| Stop::Unknown(reason);
    let list = |path: &str| {
        root.read_dir(path)
            .map_err(|failure| unknown(failure.into()))
    };
    let source = match block::number_of(root, &mount.source) {
        Reading::Value(number) => number,
        Reading::NoValue(reason) => return Err(unknown(reason)),
    };
    let number_of = |path: &str| read_attribute::<DeviceNumber>(root, &format!("{path}/dev"));

    // The filesystem that has the source among its members.
    let mut directory = None;
    for name in list(FILE_SYSTEMS)? {
        let candidate = format!("{FILE_SYSTEMS}/{name}");
        let members = root
            .read_dir(&format!("{candidate}/devices"))
            .unwrap_or_default();
        if members.iter().any(|member| {
            number_of(&format!("{candidate}/devices/{member}")).value() == Some(&source)
        }) {
            directory = Some((candidate, members));
        }
    }
    let Some((directory, present)) = directory else {
        return Err(unknown(Reason::NotListed));
    };
    let members = list(&format!("{directory}/devinfo"))?;
    if members.len() > 1 || present.len() > 1 {
        let mut walk = Walk::default();
        for member in &present {
            // A member that leads nowhere is still a member.
            if let Some(number) = number_of(&format!("{directory}/devices/{member}")).value() {
                let _ = walk.device(root, *number);
            }
        }
        return Err(Stop::NotOneDrive(NotOneDrive::Several(
            walk.drives.into_iter().collect(),
        )));
    }
    let [member] = members.as_slice() else {
        return Err(unknown(Reason::Inconsistent));
    };
    match read_string(root, &format!("{directory}/devinfo/{member}/missing")) {
        Reading::Value(missing) if missing == "0" => Ok(source),
        Reading::Value(_) => Err(unknown(Reason::Inconsistent)),
        Reading::NoValue(reason) => Err(unknown(reason)),
    }
}

/// The way from a device down to the drives it is on.
#[derive(Default)]
struct Walk {
    layers: Vec<Layer>,
    drives: BTreeSet<String>,
}

impl Walk {
    fn device(&mut self, root: &Root, device: DeviceNumber) -> Result<(), Stop> {
        let link = format!("/sys/dev/block/{device}");
        let directory = root
            .real_path(&link)
            .map_err(|failure| Stop::Unknown(failure.into()))?;
        // Without the link the path resolves to itself.
        if directory == link {
            return Err(Stop::Unknown(Reason::NotListed));
        }
        self.follow(root, &directory, MAX_LAYERS)
    }

    /// Follows the block device at `directory`, through at most `left` more.
    fn follow(&mut self, root: &Root, directory: &str, left: usize) -> Result<(), Stop> {
        let malformed = || Stop::Unknown(Reason::Malformed);
        let left = left.checked_sub(1).ok_or_else(malformed)?;
        let (parent, name) = directory.rsplit_once('/').ok_or_else(malformed)?;
        if name.starts_with("loop") {
            return Err(Stop::NotOneDrive(NotOneDrive::Loop));
        }
        if root.exists(&format!("{directory}/partition")) {
            self.add(Layer::Partition(name.to_owned()));
            return self.follow(root, parent, left);
        }
        let members = root
            .read_dir(&format!("{directory}/slaves"))
            .map_err(|failure| Stop::Unknown(failure.into()))?;
        let is_array = root.exists(&format!("{directory}/md"));
        if !is_virtual(directory) && members.is_empty() {
            self.drives.insert(name.to_owned());
            return Ok(());
        }
        if members.is_empty() {
            let is_mapped = root.exists(&format!("{directory}/dm"));
            return Err(if is_mapped || is_array {
                Stop::Unknown(Reason::NotListed)
            } else {
                Stop::NotOneDrive(NotOneDrive::Virtual)
            });
        }
        if !is_array {
            self.add(layer(root, name, directory));
        }
        let mut stopped = Ok(());
        for member in members {
            let next = root
                .real_path(&format!("{directory}/slaves/{member}"))
                .map_err(|failure| Stop::Unknown(failure.into()))
                .and_then(|next| self.follow(root, &next, left));
            stopped = stopped.and(next);
        }
        stopped?;
        // An array that runs with one drive left is still one.
        if is_array {
            return Err(Stop::NotOneDrive(NotOneDrive::Several(
                self.drives.iter().cloned().collect(),
            )));
        }
        Ok(())
    }

    fn add(&mut self, layer: Layer) {
        if !self.layers.contains(&layer) {
            self.layers.push(layer);
        }
    }
}

/// What the device `name`, made of others, is.
fn layer(root: &Root, name: &str, directory: &str) -> Layer {
    let mapped = read_string(root, &format!("{directory}/dm/name"))
        .value()
        .cloned()
        .unwrap_or_else(|| name.to_owned());
    let uuid = read_string(root, &format!("{directory}/dm/uuid"));
    let uuid = uuid.value().map_or("", String::as_str);
    if uuid.starts_with("CRYPT-") {
        Layer::Encrypted(mapped)
    } else if uuid.starts_with("LVM-") {
        Layer::LogicalVolume(mapped)
    } else {
        Layer::Mapped(mapped)
    }
}
