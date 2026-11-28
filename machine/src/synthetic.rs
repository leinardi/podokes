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

//! A machine that is made up: disks and mounted filesystems from which the files the kernel would show are
//! written in memory, as a [`Recording`] that is replayed. The demo mode of the application shows such
//! machines, and its tests plug drives in and out of them. Only `Machine::build_in` makes files, for a test that needs
//! real ones.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    Root, Space,
    links::{PcieGeneration, PcieLink},
    mountinfo,
    recording::{Manifest, Recording},
};

/// How a [`Disk`] is connected, and the drive's own best with that of what it is plugged into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    /// `NVMe`, in a slot.
    Nvme {
        /// The best link of the drive.
        drive: PcieLink,
        /// The best link of the slot.
        slot: PcieLink,
    },
    /// SATA with 6 Gb/s.
    Sata,
    /// USB.
    Usb {
        /// The rate of the link, in Mb/s.
        speed: u32,
        /// The rate of the port, in Mb/s.
        port: u32,
    },
}

/// A disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    /// The model.
    pub model: &'static str,
    /// The serial number, made up.
    pub serial: &'static str,
    /// The size, in bytes.
    pub bytes: u64,
    /// The connection.
    pub connection: Connection,
    /// How many partitions it has.
    pub partitions: u8,
    /// Whether they are from Windows.
    pub from_windows: bool,
}

/// What a filesystem is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    /// A partition of a [`Disk`], by the number of the disk, from 0 in the order they were added, and that
    /// of the partition, from 1.
    Partition {
        /// The disk.
        disk: usize,
        /// The partition.
        number: u8,
        /// Whether an encrypted volume is between the two.
        is_encrypted: bool,
    },
    /// No block device: a dataset, a share or a service of the system, by its source.
    Elsewhere(&'static str),
}

/// A mounted filesystem.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    /// The mount point.
    pub point: String,
    /// The type of the filesystem.
    pub file_system: &'static str,
    /// What it is on.
    pub on: On,
    /// The label.
    pub label: Option<&'static str>,
    /// The UUID, for one that has that of another, as a clone does; `None` for one of its own.
    pub uuid: Option<String>,
    /// The size, in bytes.
    pub total: u64,
    /// What is free, in bytes.
    pub free: u64,
    /// Whether it is mounted for reading only.
    pub is_read_only: bool,
    /// Whether the user may write there.
    pub is_writable: bool,
}

/// The machine, which grows disk by disk and mount by mount.
#[derive(Clone, Debug, Default)]
pub struct Machine {
    files: BTreeMap<String, Vec<u8>>,
    links: BTreeMap<String, String>,
    folders: BTreeSet<String>,
    disks: Vec<Placed>,
    mounts: Vec<String>,
    space: BTreeMap<String, Space>,
    writable: BTreeMap<String, bool>,
    mount_ids: BTreeMap<String, u64>,
    /// What the ID of a mount is more than its number.
    ids_from: u64,
}

/// A disk with its place in the tree.
#[derive(Clone, Debug)]
struct Placed {
    name: String,
    directory: String,
    minor: usize,
}

impl Placed {
    /// The name of the partition `number`.
    fn partition(&self, number: u8) -> String {
        let separator = if self.name.starts_with("nvme") {
            "p"
        } else {
            ""
        };
        format!("{}{separator}{number}", self.name)
    }
}

/// The major number that every block device has here but those made of others.
const MAJOR: u32 = 8;
/// The major number of the device mapper.
const MAPPED: u32 = 252;
/// How many numbers a disk has for itself and its partitions.
const MINORS: usize = 16;

impl Machine {
    /// A machine without a disk.
    #[must_use]
    pub fn new() -> Self {
        let mut machine = Self::default();
        machine.folder("/sys/block");
        machine
    }

    /// Makes the machine look as if from inside the Flatpak.
    #[must_use]
    pub fn in_flatpak(mut self) -> Self {
        self.file("/.flatpak-info", "");
        self
    }

    /// Gives the mounts IDs from `before` + 1 on: a mount that stands for a real folder needs the ID of that
    /// one's. Before the first mount.
    pub const fn number_mounts_after(&mut self, before: u64) {
        self.ids_from = before;
    }

    /// Adds the folder `path`.
    pub fn folder(&mut self, path: &str) {
        let mut path = path;
        while !path.is_empty() && self.folders.insert(path.to_owned()) {
            path = path.rsplit_once('/').map_or("", |(above, _)| above);
        }
    }

    /// Adds the file `path`.
    pub fn file(&mut self, path: &str, contents: impl Into<Vec<u8>>) {
        self.folder_of(path);
        self.files.insert(path.to_owned(), contents.into());
    }

    fn link(&mut self, path: &str, target: &str) {
        self.folder_of(path);
        self.links.insert(path.to_owned(), target.to_owned());
    }

    fn folder_of(&mut self, path: &str) {
        if let Some((above, _)) = path.rsplit_once('/') {
            self.folder(above);
        }
    }

    /// Adds `disk`.
    pub fn disk(&mut self, disk: &Disk) {
        let index = self.disks.len();
        // One letter for each: a machine here has fewer than 26 disks.
        let letter = char::from(b'a' + u8::try_from(index % 26).unwrap_or_default());
        let (name, above) = match disk.connection {
            Connection::Nvme { drive, slot } => {
                let bridge = format!("/sys/devices/pci0000:00/0000:00:{index:02x}.0");
                let function = format!("{bridge}/0000:{:02x}:00.0", index + 1);
                self.pcie_end(&bridge, slot);
                self.pcie_end(&function, drive);
                let controller = format!("{function}/nvme/nvme{index}");
                (format!("nvme{index}n1"), controller)
            }
            Connection::Sata => {
                let port = index + 1;
                let ata = format!("/sys/devices/pci0000:00/0000:00:17.0/ata{port}");
                let link = format!("{ata}/link{port}/ata_link/link{port}");
                self.file(&format!("{link}/sata_spd"), "6.0 Gbps\n");
                self.file(&format!("{link}/sata_spd_limit"), "<unknown>\n");
                let unit = format!("{ata}/host{index}/target{index}:0:0/{index}:0:0:0/block");
                (format!("sd{letter}"), unit)
            }
            Connection::Usb { speed, port } => {
                let hub = format!("/sys/devices/pci0000:00/0000:00:14.0/usb{index}");
                let device = format!("{hub}/{index}-1");
                for (directory, rate) in [(&hub, port), (&device, speed)] {
                    self.file(&format!("{directory}/speed"), format!("{rate}\n"));
                    self.file(&format!("{directory}/devnum"), "1\n");
                }
                self.file(&format!("{device}/serial"), format!("{}\n", disk.serial));
                let unit = format!(
                    "{device}/{index}-1:1.0/host{index}/target{index}:0:0/{index}:0:0:0/block"
                );
                (format!("sd{letter}"), unit)
            }
        };
        let directory = format!("{above}/{name}");
        let placed = Placed {
            minor: index * MINORS,
            name,
            directory,
        };
        self.device(&placed.directory, MAJOR, placed.minor);
        self.link(
            &format!("/sys/block/{}", placed.name),
            &placed.directory.replacen("/sys", "..", 1),
        );
        let directory = placed.directory.as_str();
        // The unit of the kernel, whatever the sectors of the drive are.
        self.file(
            &format!("{directory}/size"),
            format!("{}\n", disk.bytes / 512),
        );
        self.file(&format!("{directory}/removable"), "0\n");
        self.file(&format!("{directory}/queue/rotational"), "0\n");
        self.file(
            &format!("{directory}/device/model"),
            format!("{}\n", disk.model),
        );
        self.file(
            &format!("{directory}/device/serial"),
            format!("{}\n", disk.serial),
        );
        if let (Connection::Sata, Ok(length)) = (disk.connection, u8::try_from(disk.serial.len())) {
            // The kernel gives the serial number of a SATA drive in a page of SCSI: its type, its
            // number, its length and the text.
            let mut page = vec![0, 0x80, 0, length];
            page.extend_from_slice(disk.serial.as_bytes());
            self.file(&format!("{directory}/device/vpd_pg80"), page);
        }
        self.folder(&format!("{directory}/slaves"));
        self.folder(&format!("{directory}/holders"));
        for number in 1..=disk.partitions {
            let partition = format!("{directory}/{}", placed.partition(number));
            let minor = placed.minor + usize::from(number);
            self.device(&partition, MAJOR, minor);
            self.file(&format!("{partition}/partition"), format!("{number}\n"));
            self.folder(&format!("{partition}/holders"));
            if disk.from_windows {
                self.file(
                    &format!("/run/udev/data/b{MAJOR}:{minor}"),
                    "E:ID_FS_TYPE=ntfs\n",
                );
            }
        }
        self.disks.push(placed);
        self.moved(self.disks.len() - 1, 0, 0);
    }

    /// Sets what the disk of the number `disk` has read and written since the start, in bytes.
    pub fn moved(&mut self, disk: usize, read: u64, written: u64) {
        let Some(directory) = self.disks.get(disk).map(|disk| disk.directory.clone()) else {
            return;
        };
        // The unit of the kernel, whatever the sectors of the drive are.
        let (read, written) = (read / 512, written / 512);
        self.file(
            &format!("{directory}/stat"),
            format!("1 0 {read} 0 1 0 {written} 0 0 0 0 0 0 0 0 0 0\n"),
        );
    }

    /// Takes the counters of the disk of the number `disk` away, so that they cannot be read.
    pub fn no_counters(&mut self, disk: usize) {
        if let Some(disk) = self.disks.get(disk) {
            self.files.remove(&format!("{}/stat", disk.directory));
        }
    }

    /// Sets how long the processor was busy and idle since the start, in the ticks of the kernel.
    pub fn processor(&mut self, busy: u64, idle: u64) {
        self.file(
            "/proc/stat",
            format!("cpu  {busy} 0 0 {idle} 0 0 0 0 0 0\n"),
        );
    }

    /// Adds nothing where a disk could be, so that the disks after it have the names they would have with it:
    /// unplugging one does not change the others.
    pub fn no_disk(&mut self) {
        self.disks.push(Placed {
            name: String::new(),
            directory: String::new(),
            minor: 0,
        });
    }

    fn pcie_end(&mut self, directory: &str, best: PcieLink) {
        let rate = match best.generation {
            PcieGeneration::Gen1 => "2.5",
            PcieGeneration::Gen2 => "5.0",
            PcieGeneration::Gen3 => "8.0",
            PcieGeneration::Gen4 => "16.0",
            PcieGeneration::Gen5 => "32.0",
            PcieGeneration::Gen6 => "64.0",
        };
        for which in ["current", "max"] {
            self.file(
                &format!("{directory}/{which}_link_speed"),
                format!("{rate} GT/s PCIe\n"),
            );
            self.file(
                &format!("{directory}/{which}_link_width"),
                format!("{}\n", best.lanes),
            );
        }
    }

    /// The block device at `directory`, with the links to it.
    fn device(&mut self, directory: &str, major: u32, minor: usize) {
        let name = directory.rsplit('/').next().unwrap_or_default();
        let target = directory.replacen("/sys", "../..", 1);
        self.file(&format!("{directory}/dev"), format!("{major}:{minor}\n"));
        self.link(&format!("/sys/class/block/{name}"), &target);
        self.link(&format!("/sys/dev/block/{major}:{minor}"), &target);
    }

    /// Mounts `volume`. One on a disk that was not added is on a drive that cannot be told.
    pub fn mount(&mut self, volume: &Volume) {
        let id = self.mounts.len() + 1;
        let uuid = volume
            .uuid
            .clone()
            .unwrap_or_else(|| format!("00000000-0000-4000-8000-{id:012}"));
        let (device, source) = match volume.on {
            On::Elsewhere(source) => (format!("0:{}", 100 + id), source.to_owned()),
            On::Partition {
                disk,
                number,
                is_encrypted,
            } => self.block_device(disk, number, is_encrypted, id),
        };
        let device = if volume.file_system == "btrfs" {
            self.btrfs(&uuid, &source);
            format!("0:{}", 100 + id)
        } else {
            device
        };
        if matches!(volume.on, On::Partition { .. }) {
            self.udev(&source, &uuid, volume);
        }
        let options = if volume.is_read_only { "ro" } else { "rw" };
        let point = mountinfo::escape(&volume.point);
        let number = self.ids_from + u64::try_from(id).unwrap_or(u64::MAX);
        self.mounts.push(format!(
            "{number} {parent} {device} / {point} {options},relatime - {file_system} {source} {options}\n",
            parent = if id > 1 { self.ids_from + 1 } else { 0 },
            file_system = volume.file_system,
        ));
        self.folder(&volume.point);
        self.space.insert(
            volume.point.clone(),
            Space {
                total: volume.total,
                free: volume.free,
                available: volume.free,
                read_only: volume.is_read_only,
            },
        );
        self.writable.insert(
            volume.point.clone(),
            volume.is_writable && !volume.is_read_only,
        );
        self.mount_ids.insert(volume.point.clone(), number);
    }

    /// Adds the folder `path` on the filesystem mounted at `point`, to be looked at like a place: the
    /// application's own storage, or a folder the user picks.
    pub fn folder_on(&mut self, path: &str, point: &str) {
        self.folder(path);
        if let Some(space) = self.space.get(point).copied() {
            self.space.insert(path.to_owned(), space);
        }
        if let Some(is_writable) = self.writable.get(point).copied() {
            self.writable.insert(path.to_owned(), is_writable);
        }
        if let Some(id) = self.mount_ids.get(point).copied() {
            self.mount_ids.insert(path.to_owned(), id);
        }
    }

    /// The number and the source of what is mounted from the partition `number` of `disk`.
    fn block_device(
        &mut self,
        disk: usize,
        number: u8,
        is_encrypted: bool,
        id: usize,
    ) -> (String, String) {
        let Some(placed) = self.disks.get(disk).cloned() else {
            return (format!("{MAJOR}:255"), "/dev/unknown".to_owned());
        };
        let partition = placed.partition(number);
        if !is_encrypted {
            let minor = placed.minor + usize::from(number);
            return (format!("{MAJOR}:{minor}"), format!("/dev/{partition}"));
        }
        let mapped = format!("/sys/devices/virtual/block/dm-{id}");
        let member = format!("{}/{partition}", placed.directory);
        self.device(&mapped, MAPPED, id);
        self.file(&format!("{mapped}/dm/name"), format!("luks-{id}\n"));
        self.file(&format!("{mapped}/dm/uuid"), format!("CRYPT-LUKS2-{id}\n"));
        self.link(&format!("{mapped}/slaves/{partition}"), &member);
        self.link(&format!("{member}/holders/dm-{id}"), &mapped);
        (format!("{MAPPED}:{id}"), format!("/dev/dm-{id}"))
    }

    /// What the kernel says of a Btrfs filesystem on `source` alone.
    fn btrfs(&mut self, uuid: &str, source: &str) {
        let name = source.rsplit('/').next().unwrap_or_default();
        let directory = format!("/sys/fs/btrfs/{uuid}");
        self.link(
            &format!("{directory}/devices/{name}"),
            &format!("/sys/class/block/{name}"),
        );
        self.file(&format!("{directory}/devinfo/1/missing"), "0\n");
    }

    fn udev(&mut self, source: &str, uuid: &str, volume: &Volume) {
        let name = source.rsplit('/').next().unwrap_or_default();
        let Some(directory) = self
            .links
            .get(&format!("/sys/class/block/{name}"))
            .map(|target| target.replacen("../..", "/sys", 1))
        else {
            return;
        };
        let Some(number) = self.files.get(&format!("{directory}/dev")) else {
            return;
        };
        let number = String::from_utf8_lossy(number).trim().to_owned();
        let label = volume
            .label
            .map_or_else(String::new, |label| format!("E:ID_FS_LABEL={label}\n"));
        self.file(
            &format!("/run/udev/data/b{number}"),
            format!(
                "E:ID_FS_UUID={uuid}\nE:ID_FS_TYPE={}\n{label}",
                volume.file_system
            ),
        );
    }

    /// What the kernel lists as mounted.
    #[must_use]
    pub fn mount_table(&self) -> String {
        self.mounts.concat()
    }

    /// Makes the files of the machine below the empty directory `base`, for a test in which something changes
    /// them, and gives that as a root.
    ///
    /// # Errors
    ///
    /// A file cannot be made.
    #[cfg(feature = "test-util")]
    pub fn build_in(&self, base: &std::path::Path) -> std::io::Result<Root> {
        use std::{fs, os::unix::fs::symlink};

        let host = |path: &str| base.join(path.trim_start_matches('/'));
        for folder in &self.folders {
            fs::create_dir_all(host(folder))?;
        }
        for (path, contents) in &self.files {
            fs::write(host(path), contents)?;
        }
        for (path, target) in &self.links {
            symlink(target, host(path))?;
        }
        let table = host(mountinfo::PATH);
        if let Some(above) = table.parent() {
            fs::create_dir_all(above)?;
        }
        fs::write(table, self.mount_table())?;
        let mut fakes = crate::Fakes::new();
        for (path, space) in &self.space {
            fakes = fakes.space(path, [Ok(*space)]);
        }
        for (path, is_writable) in &self.writable {
            fakes = fakes.writable(path, [Ok(*is_writable)]);
        }
        for (path, id) in &self.mount_ids {
            fakes = fakes.mount_ids(path, [Ok(*id)]);
        }
        Ok(Root::live_with(base, fakes))
    }

    /// The machine as a root that is read like any other.
    #[must_use]
    pub fn root(&self) -> Root {
        let mut listings: BTreeMap<String, Vec<String>> = self
            .folders
            .iter()
            .map(|folder| (folder.clone(), Vec::new()))
            .collect();
        let paths = || {
            self.folders
                .iter()
                .chain(self.files.keys())
                .chain(self.links.keys())
        };
        for path in paths() {
            if let Some((above, name)) = path.rsplit_once('/')
                && let Some(names) = listings.get_mut(above)
            {
                names.push(name.to_owned());
            }
        }
        for names in listings.values_mut() {
            names.sort();
        }
        let table = self.mounts.concat().into_bytes();
        let fresh = BTreeMap::from([(mountinfo::PATH.to_owned(), vec![Ok(table)])]);
        let manifest = Manifest {
            files: self.files.keys().cloned().collect(),
            listings,
            links: self.links.clone(),
            exists: paths().map(|path| (path.clone(), true)).collect(),
            space: each(&self.space),
            writable: each(&self.writable),
            mount_ids: each(&self.mount_ids),
            ..Manifest::default()
        };
        Recording {
            manifest,
            contents: self.files.clone(),
            fresh,
        }
        .into_root()
    }
}

/// Every value of `probes` as what is seen each time.
fn each<T: Copy, E>(probes: &BTreeMap<String, T>) -> BTreeMap<String, Vec<Result<T, E>>> {
    probes
        .iter()
        .map(|(path, value)| (path.clone(), vec![Ok(*value)]))
        .collect()
}
