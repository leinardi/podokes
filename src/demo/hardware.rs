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

//! The computers of the demo: the drives A to H and the places of ui.md ("The drives and places of the
//! prototype"), made up in memory.

use std::collections::BTreeSet;

use machine::{
    Root,
    links::{PcieGeneration, PcieLink},
    synthetic::{Connection, Disk, Machine, On, Volume},
};

use crate::{
    place_entry::{PlaceEntry, PlaceKey, Storage},
    words::places as words,
};

/// The application's own storage on every computer of the demo.
pub(crate) const OWN_STORAGE: &str = "/home/alex/.var/app/com.leinardi.Podokes/data";
/// Where the document portal shows the folder that was picked.
pub(crate) const FOLDER: &str = "/run/user/1000/doc/3f1a2b7c/Projects";
const PORTAL: &str = "/run/user/1000/doc";

/// No computer has more.
const MOST_DISKS: usize = 9;
const GB: u64 = 1_000_000_000;
const TB: u64 = 1_000 * GB;

/// A computer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Computer {
    /// The one with the drives A to G.
    #[default]
    Desktop,
    /// The one with the drive H only.
    Laptop,
    /// One on which no drive can be tested.
    None,
}

impl Computer {
    pub(crate) const ALL: [Self; 3] = [Self::Desktop, Self::Laptop, Self::None];

    /// Its name on the command line.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::Laptop => "laptop",
            Self::None => "none",
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|computer| computer.id() == id)
    }

    /// The place that is selected when nothing else is asked for.
    pub(crate) const fn first_place(self) -> Option<PlaceId> {
        match self {
            Self::Desktop => Some(PlaceId::Home),
            Self::Laptop => Some(PlaceId::Laptop),
            Self::None => None,
        }
    }
}

/// A place of the demo, as the roadmap names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum PlaceId {
    /// "Home" on the fast internal SSD.
    Home,
    /// "Steam" on the same drive.
    Steam,
    /// The SATA SSD.
    SataSsd,
    /// The USB SSD, with Btrfs.
    UsbSsd,
    /// The USB stick.
    Stick,
    /// The USB hard disk.
    HardDisk,
    /// The ZFS pool.
    FPool,
    /// The network share.
    FShare,
    /// The folder that was picked.
    Folder,
    /// "Home" of the laptop.
    Laptop,
    /// A full drive.
    GFull,
    /// A read-only card.
    GReadOnly,
    /// A drive that is not opened.
    GNotMounted,
    /// A place without access.
    GNoAccess,
    /// The very fast drive X, which is there only in the state for it.
    Scratch,
}

impl PlaceId {
    /// Those of the computers as they are in every state, which is all but [`Self::Scratch`].
    pub(crate) const ALL: [Self; 14] = [
        Self::Home,
        Self::Steam,
        Self::SataSsd,
        Self::UsbSsd,
        Self::Stick,
        Self::HardDisk,
        Self::FPool,
        Self::FShare,
        Self::Folder,
        Self::Laptop,
        Self::GFull,
        Self::GReadOnly,
        Self::GNotMounted,
        Self::GNoAccess,
    ];

    /// Its name on the command line and in the table of the roadmap.
    pub(crate) const fn id(self) -> &'static str {
        match self {
            Self::Home => "a-home",
            Self::Steam => "a-steam",
            Self::SataSsd => "b",
            Self::UsbSsd => "c",
            Self::Stick => "d",
            Self::HardDisk => "e",
            Self::FPool => "f-pool",
            Self::FShare => "f-share",
            Self::Folder => "folder",
            Self::Laptop => "h",
            Self::GFull => "g-full",
            Self::GReadOnly => "g-read-only",
            Self::GNotMounted => "g-not-mounted",
            Self::GNoAccess => "g-no-access",
            Self::Scratch => "x",
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        Self::find(|place| place.id() == id)
    }

    /// The one that `entry` is.
    pub(crate) fn of(entry: &PlaceEntry) -> Option<Self> {
        Self::find(|place| place.is(entry))
    }

    fn find(is_it: impl Fn(Self) -> bool) -> Option<Self> {
        let mut all = Self::ALL.into_iter().chain([Self::Scratch]);
        all.find(|place| is_it(*place))
    }

    /// The computer it is on.
    pub(crate) const fn computer(self) -> Computer {
        match self {
            Self::Laptop => Computer::Laptop,
            Self::Home
            | Self::Steam
            | Self::SataSsd
            | Self::UsbSsd
            | Self::Stick
            | Self::HardDisk
            | Self::FPool
            | Self::FShare
            | Self::Folder
            | Self::GFull
            | Self::GReadOnly
            | Self::GNotMounted
            | Self::GNoAccess
            | Self::Scratch => Computer::Desktop,
        }
    }

    /// What the window calls it.
    pub(crate) fn name(self) -> String {
        let name = match self {
            Self::Home | Self::Laptop => return words::home(),
            Self::Steam => "Steam",
            Self::SataSsd => "Dati_ext4",
            Self::UsbSsd => "Backup",
            Self::Stick => "KINGSTON",
            Self::HardDisk => "Passport",
            Self::FPool => "tank",
            Self::FShare => "media on nas",
            Self::Folder => "Projects",
            Self::GFull => "Archive",
            Self::GReadOnly => "Photos",
            Self::GNotMounted => "ST2000DM008-2FR102",
            Self::GNoAccess => "Office",
            Self::Scratch => "Scratch",
        };
        name.to_owned()
    }

    /// Whether it is on one drive that is known, whose counters can be read.
    pub(crate) const fn is_on_known_drive(self) -> bool {
        !matches!(self, Self::FPool | Self::FShare | Self::Folder)
    }

    /// The model of its drive, or what stands for it.
    pub(crate) fn model(self) -> String {
        let model = match self {
            Self::Home | Self::Steam => "Samsung SSD 990 PRO 4TB",
            Self::SataSsd => "SanDisk SDSSDH32000G",
            Self::UsbSsd => "Extreme SSD",
            Self::Stick => "DataTraveler 2.0",
            Self::HardDisk => "My Passport 0748",
            Self::FPool => return words::model(&Storage::Zfs),
            Self::FShare => return words::model(&Storage::Network),
            // What is behind the portal cannot be told.
            Self::Folder => return words::model(&Storage::Unknown),
            Self::Laptop => "KIOXIA KBG40ZNS512G",
            Self::GFull | Self::GNoAccess => "WDC WD20EZAZ-00G",
            Self::GReadOnly => "SD Card Reader",
            Self::GNotMounted => "ST2000DM008-2FR102",
            Self::Scratch => "Samsung SSD 9100 PRO 4TB",
        };
        model.to_owned()
    }

    /// Whether the states of every test are shown there: it can be tested, and is in all of them.
    pub(crate) const fn is_testable(self) -> bool {
        !matches!(
            self,
            Self::GFull | Self::GReadOnly | Self::GNotMounted | Self::GNoAccess | Self::Scratch
        )
    }

    /// Whether `entry` is it.
    pub(crate) fn is(self, entry: &PlaceEntry) -> bool {
        let at = |path: &str| entry.place.as_ref().is_some_and(|place| place.path == path);
        match self {
            Self::Home | Self::Laptop => entry.key == PlaceKey::OwnStorage,
            Self::Folder => entry.key == PlaceKey::Folder,
            Self::GNotMounted => matches!(entry.key, PlaceKey::Drive(_)),
            Self::Steam => at("/mnt/Steam"),
            Self::SataSsd => at("/mnt/Dati_ext4"),
            Self::UsbSsd => at("/run/media/alex/Backup"),
            Self::Stick => at("/run/media/alex/KINGSTON"),
            Self::HardDisk => at("/run/media/alex/Passport"),
            Self::FPool => at("/mnt/tank"),
            Self::FShare => at("/mnt/media on nas"),
            Self::GFull => at("/mnt/Archive"),
            Self::GReadOnly => at("/run/media/alex/Photos"),
            Self::GNoAccess => at("/mnt/Office"),
            Self::Scratch => at("/mnt/Scratch"),
        }
    }

    /// The drive to plug in and out for it.
    pub(crate) const fn usb(self) -> Option<Usb> {
        match self {
            Self::UsbSsd => Some(Usb::Ssd),
            Self::Stick => Some(Usb::Stick),
            Self::HardDisk => Some(Usb::HardDisk),
            Self::GReadOnly => Some(Usb::Card),
            Self::Home
            | Self::Steam
            | Self::SataSsd
            | Self::FPool
            | Self::FShare
            | Self::Folder
            | Self::Laptop
            | Self::GFull
            | Self::GNotMounted
            | Self::GNoAccess
            | Self::Scratch => None,
        }
    }
}

/// A USB drive of the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Usb {
    /// C.
    Ssd,
    /// D.
    Stick,
    /// E.
    HardDisk,
    /// The read-only card of G.
    Card,
}

impl Usb {
    pub(crate) const ALL: [Self; 4] = [Self::Ssd, Self::Stick, Self::HardDisk, Self::Card];
}

/// The computer as it is at the moment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Hardware {
    /// Which one.
    pub(crate) computer: Computer,
    /// What is plugged into the desktop.
    pub(crate) plugged_in: BTreeSet<Usb>,
    /// Whether the folder below which the desktop mounts drives came later than the sandbox, so that it
    /// does not see what is mounted there.
    pub(crate) needs_restart: bool,
    /// Whether the laptop runs on its battery.
    pub(crate) on_battery: bool,
    /// Whether the desktop has the drive of [`PlaceId::Scratch`].
    pub(crate) has_scratch: bool,
    pub(crate) load: Load,
}

/// What other programs do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Load {
    /// Whether they use the drives.
    pub(crate) drives: bool,
    /// Whether they keep the processor busy.
    pub(crate) processor: bool,
    /// How often the computer was looked at: they did more each time.
    pub(crate) looks: u64,
}

impl Hardware {
    /// `computer` with everything plugged in.
    pub(crate) fn new(computer: Computer) -> Self {
        Self {
            computer,
            plugged_in: Usb::ALL.into(),
            needs_restart: false,
            on_battery: false,
            has_scratch: false,
            load: Load::default(),
        }
    }

    /// The computer with `place`, and with everything plugged in.
    pub(crate) fn with(place: PlaceId) -> Self {
        Self {
            has_scratch: place == PlaceId::Scratch,
            ..Self::new(place.computer())
        }
    }

    /// Whether the drive of `place` is not plugged in.
    pub(crate) fn lacks(&self, place: PlaceId) -> bool {
        place
            .usb()
            .is_some_and(|usb| !self.plugged_in.contains(&usb))
    }

    /// Its files.
    pub(crate) fn root(&self) -> Root {
        let mut machine = Machine::new().in_flatpak();
        match self.computer {
            Computer::Desktop => self.desktop(&mut machine),
            Computer::Laptop => {
                laptop_drive(&mut machine, 211 * GB);
                let status = if self.on_battery {
                    "Discharging"
                } else {
                    "Charging"
                };
                let battery = "/sys/class/power_supply/BAT0";
                machine.file(&format!("{battery}/type"), "Battery\n");
                machine.file(&format!("{battery}/status"), format!("{status}\n"));
            }
            Computer::None => {
                laptop_drive(&mut machine, 600_000_000);
                machine.disk(&windows_drive());
                self.usb_drive(&mut machine, Usb::Card, 2);
            }
        }
        // What the support report says of it.
        machine.file("/proc/sys/kernel/osrelease", "6.18.0\n");
        machine.file(
            "/.flatpak-info",
            "[Application]\nruntime=runtime/org.gnome.Platform/x86_64/51\n\n[Instance]\nflatpak-version=1.16.1\n",
        );
        machine.file(
            "/run/host/os-release",
            "ID=fedora\nPRETTY_NAME=\"Fedora Linux 44 (Workstation Edition)\"\n",
        );
        // Who uses it: what is shared of a result is compared with these names.
        machine.file("/proc/sys/kernel/hostname", "workbench\n");
        machine.file("/proc/self/status", "Uid:\t1000\t1000\t1000\t1000\n");
        machine.file(
            "/etc/passwd",
            "alex:x:1000:1000:Alex:/home/alex:/bin/bash\n",
        );
        if !self.needs_restart {
            machine.folder("/run/media/alex");
        }
        // The folder that can be picked, on every computer.
        machine.mount(&Volume {
            file_system: "fuse.portal",
            ..volume(PORTAL, On::Elsewhere("portal"), 771 * GB, 115 * GB, 90)
        });
        machine.folder_on(FOLDER, PORTAL);
        let looks = self.load.looks;
        if self.load.drives {
            for disk in 0..MOST_DISKS {
                machine.moved(disk, looks * GB, 0);
            }
        }
        // A tenth of the time, or nine.
        let busy = if self.load.processor { 90 } else { 10 };
        machine.processor(looks * busy, looks * (100 - busy));
        machine.root()
    }

    fn desktop(&self, machine: &mut Machine) {
        let nvme = Connection::Nvme {
            drive: pcie(PcieGeneration::Gen4),
            slot: pcie(PcieGeneration::Gen3),
        };
        machine.disk(&disk(
            "Samsung SSD 990 PRO 4TB",
            "MADE-UP-A",
            4 * TB,
            nvme,
            3,
        ));
        machine.disk(&disk(
            "SanDisk SDSSDH32000G",
            "MADE-UP-B",
            2 * TB,
            Connection::Sata,
            1,
        ));
        machine.disk(&disk(
            "WDC WD20EZAZ-00G",
            "MADE-UP-G1",
            2 * TB,
            Connection::Sata,
            2,
        ));
        machine.disk(&windows_drive());
        let partition = |disk, number, is_encrypted| On::Partition {
            disk,
            number,
            is_encrypted,
        };
        machine.mount(&volume(
            "/home",
            partition(0, 2, true),
            771 * GB,
            115 * GB,
            1,
        ));
        machine.folder_on(OWN_STORAGE, "/home");
        for (point, on, total, free, id) in [
            (
                "/mnt/Steam",
                partition(0, 3, false),
                2_600 * GB,
                456 * GB,
                2,
            ),
            (
                "/mnt/Dati_ext4",
                partition(1, 1, false),
                762 * GB,
                360 * GB,
                3,
            ),
            (
                "/mnt/Archive",
                partition(2, 1, false),
                1_800 * GB,
                400_000_000,
                4,
            ),
        ] {
            machine.mount(&volume(point, on, total, free, id));
        }
        machine.mount(&Volume {
            is_writable: false,
            ..volume("/mnt/Office", partition(2, 2, false), 100 * GB, 40 * GB, 5)
        });
        for (index, usb) in Usb::ALL.into_iter().enumerate() {
            self.usb_drive(machine, usb, 4 + index);
        }
        if self.has_scratch {
            let nvme = Connection::Nvme {
                drive: pcie(PcieGeneration::Gen5),
                slot: pcie(PcieGeneration::Gen5),
            };
            machine.disk(&disk(
                "Samsung SSD 9100 PRO 4TB",
                "MADE-UP-X",
                4 * TB,
                nvme,
                1,
            ));
            let on = partition(4 + Usb::ALL.len(), 1, false);
            machine.mount(&volume("/mnt/Scratch", on, 3_700 * GB, 3_100 * GB, 8));
        }
        machine.mount(&Volume {
            file_system: "zfs",
            ..volume("/mnt/tank", On::Elsewhere("tank"), 8 * TB, 3_100 * GB, 6)
        });
        machine.mount(&Volume {
            file_system: "cifs",
            ..volume(
                "/mnt/media on nas",
                On::Elsewhere("//nas/media"),
                12 * TB,
                4_200 * GB,
                7,
            )
        });
    }

    /// Adds `usb` as the disk number `disk`, or leaves its place free.
    fn usb_drive(&self, machine: &mut Machine, usb: Usb, disk_number: usize) {
        if !self.plugged_in.contains(&usb) {
            machine.no_disk();
            return;
        }
        let connected = |speed, port| Connection::Usb { speed, port };
        let (drive, mounted) = match usb {
            Usb::Ssd => (
                disk("Extreme SSD", "MADE-UP-C", TB, connected(5_000, 10_000), 1),
                ("Backup", "btrfs", TB, 612 * GB),
            ),
            Usb::Stick => (
                disk(
                    "DataTraveler 2.0",
                    "MADE-UP-D",
                    16 * GB,
                    connected(480, 480),
                    1,
                ),
                ("KINGSTON", "exfat", 15_500_000_000, 9_800_000_000),
            ),
            Usb::HardDisk => (
                disk(
                    "My Passport 0748",
                    "MADE-UP-E",
                    TB,
                    connected(5_000, 5_000),
                    1,
                ),
                ("Passport", "ext4", TB, 480 * GB),
            ),
            Usb::Card => (
                disk(
                    "SD Card Reader",
                    "MADE-UP-G2",
                    64 * GB,
                    connected(480, 480),
                    1,
                ),
                ("Photos", "exfat", 64 * GB, 22 * GB),
            ),
        };
        machine.disk(&drive);
        if self.needs_restart {
            return;
        }
        let (label, file_system, total, free) = mounted;
        let on = On::Partition {
            disk: disk_number,
            number: 1,
            is_encrypted: false,
        };
        let id = 10 + disk_number;
        machine.mount(&Volume {
            file_system,
            label: Some(label),
            is_read_only: usb == Usb::Card,
            ..volume(&format!("/run/media/alex/{label}"), on, total, free, id)
        });
    }
}

/// The drive H with the home, of which `free` bytes are free.
fn laptop_drive(machine: &mut Machine, free: u64) {
    let nvme = Connection::Nvme {
        drive: pcie(PcieGeneration::Gen3),
        slot: pcie(PcieGeneration::Gen3),
    };
    machine.disk(&disk("KIOXIA KBG40ZNS512G", "MADE-UP-H", 512 * GB, nvme, 2));
    let on = On::Partition {
        disk: 0,
        number: 2,
        is_encrypted: false,
    };
    machine.mount(&volume("/home", on, 476 * GB, free, 1));
    machine.folder_on(OWN_STORAGE, "/home");
}

const fn windows_drive() -> Disk {
    Disk {
        from_windows: true,
        ..disk(
            "ST2000DM008-2FR102",
            "MADE-UP-G3",
            2 * TB,
            Connection::Sata,
            4,
        )
    }
}

const fn pcie(generation: PcieGeneration) -> PcieLink {
    PcieLink {
        generation,
        lanes: 4,
    }
}

const fn disk(
    model: &'static str,
    serial: &'static str,
    bytes: u64,
    connection: Connection,
    partitions: u8,
) -> Disk {
    Disk {
        model,
        serial,
        bytes,
        connection,
        partitions,
        from_windows: false,
    }
}

/// An ext4 volume. It keeps the UUID of its number `id` whatever is plugged in beside it.
fn volume(point: &str, on: On, total: u64, free: u64, id: usize) -> Volume {
    Volume {
        point: point.to_owned(),
        file_system: "ext4",
        on,
        label: None,
        uuid: Some(format!("de300000-0000-4000-8000-{id:012}")),
        total,
        free,
        is_read_only: false,
        is_writable: true,
    }
}
