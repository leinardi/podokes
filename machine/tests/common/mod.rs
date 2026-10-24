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

//! What the integration tests share: a synthetic machine full of private values, and a reader of it.

use std::collections::BTreeMap;

use machine::{Bound, Failure, Fakes, Outcome, Root, Space, test_util::Tree};
use serde::Serialize;

/// The mount table of the running process.
pub const MOUNTINFO: &str = "/proc/self/mountinfo";
/// The drive's place in `/sys`.
pub const DRIVE: &str = "/sys/devices/pci0000:00/0000:00:01.1/0000:01:00.0/nvme/nvme0/nvme0n1";
/// Where a drive is mounted, by its user.
pub const STICK: &str = "/run/media/alexandra/1A2B-3C4D";

const FIRST: &str = "\
22 1 259:2 / / rw,relatime shared:1 - ext4 /dev/nvme0n1p2 rw,errors=remount-ro
40 22 8:1 / /run/media/alexandra/1A2B-3C4D rw,nosuid shared:9 - vfat /dev/sda1 rw,uid=1000
41 22 0:50 / /mnt/share rw - cifs //fileserver/films rw,username=alexandra,addr=192.0.2.7
";

/// A machine with an encrypted NVMe drive, a stick and a network share.
pub fn machine_tree() -> Tree {
    let tree = Tree::new();
    tree.file("/proc/sys/kernel/hostname", "tuxedo-tower\n")
        .file("/proc/sys/kernel/osrelease", "7.0.0-48-generic\n")
        .file(
            "/proc/self/status",
            "Name:\tcapture\nUid:\t1000\t1000\t1000\t1000\n",
        )
        .file(
            "/etc/passwd",
            "root:x:0:0:root:/root:/bin/sh\nalexandra:x:1000:1000:A:/home/alexandra:/bin/sh\n",
        )
        .file(MOUNTINFO, FIRST)
        .file(&format!("{DRIVE}/wwid"), "eui.0025385b21404321\n")
        .file(&format!("{DRIVE}/stat"), "1 0 8 0 1 0 8 0 0 0 0\n")
        .file(&format!("{DRIVE}/../serial"), "S7KGNX0W123456      \n")
        .file(&format!("{DRIVE}/../model"), "Samsung SSD 990 PRO 2TB   \n")
        .link("/sys/block/nvme0n1", &DRIVE.replacen("/sys", "..", 1))
        .link(
            "/sys/class/nvme/nvme0",
            "../../devices/pci0000:00/0000:00:01.1/0000:01:00.0/nvme/nvme0",
        )
        .file(
            "/sys/devices/virtual/block/dm-0/dm/uuid",
            "CRYPT-LUKS2-0a1b2c3d111142228333444455556666-home\n",
        )
        .link("/sys/block/dm-0", "../devices/virtual/block/dm-0")
        .dir("/sys/fs/btrfs/ffffaaaa-1111-4222-8333-444455557777/devices")
        .file(
            "/run/udev/data/b8:1",
            "S:disk/by-uuid/1A2B-3C4D\nE:ID_FS_UUID=1A2B-3C4D\nE:ID_FS_LABEL=Holiday\n\
             E:ID_PART_ENTRY_TYPE=ebd0a0a2-b9e5-4433-87c0-68b6b72699c7\nE:ID_VENDOR=other\n",
        )
        .file(
            "/run/udev/data/b259:1",
            "E:ID_FS_UUID=0a1b2c3d-1111-4222-8333-444455556666\nE:ID_SERIAL_SHORT=S7KGNX0W123456\n",
        );
    tree
}

/// The space of the stick, `free` bytes of it free.
pub const fn space(free: u64) -> Space {
    Space {
        total: 1 << 30,
        free,
        available: free,
        read_only: false,
    }
}

/// What a plain directory cannot show of [`machine_tree`]: the stick is probed twice and changes in
/// between, and one attribute has no value now.
pub fn machine_fakes() -> Fakes {
    let second = FIRST.replace("40 22 8:1", "77 22 8:1");
    Fakes::new()
        .fresh(MOUNTINFO, [Ok(FIRST.to_owned()), Ok(second)])
        .space(
            STICK,
            [Ok(space(500)), Ok(space(400)), Err(Failure::Denied)],
        )
        .writable(STICK, [Ok(true), Ok(false)])
        .mount_ids(STICK, [Ok(40), Ok(77)])
        .failure("/sys/block/none/stat", Failure::NoValueNow)
}

/// Everything the test reader saw.
#[derive(Debug, PartialEq, Serialize)]
pub struct Seen {
    flatpak: bool,
    own_storage: String,
    texts: BTreeMap<String, Outcome<String>>,
    listings: BTreeMap<String, Outcome<Vec<String>>>,
    fresh: Vec<Outcome<Vec<String>>>,
    space: Vec<Outcome<Space>>,
    writable: Vec<Outcome<bool>>,
    mount_ids: Vec<Outcome<u64>>,
    exists: bool,
}

/// Uses every operation of a root, on what [`machine_tree`] has and on what it does not.
pub fn read_all(root: &Root, own_storage: &str) -> Seen {
    let texts = [
        "/sys/block/nvme0n1/stat",
        "/sys/block/nvme0n1/wwid",
        "/sys/class/nvme/nvme0/serial",
        "/sys/class/nvme/nvme0/model",
        "/sys/block/dm-0/dm/uuid",
        "/sys/block/none/stat",
        "/sys/block/none/size",
        "/run/udev/data/b8:1",
        "/run/udev/data/b259:1",
    ];
    // The mount point of the stick, as the mount table says, and nothing learned beforehand.
    let mounts = |root: &Root| {
        root.read_fresh(MOUNTINFO, Bound::MOUNTINFO).map(|bytes| {
            let text = String::from_utf8_lossy(&bytes).into_owned();
            text.lines()
                .map(|line| line.split(' ').take(5).collect::<Vec<_>>().join(" "))
                .collect::<Vec<String>>()
        })
    };
    let first = mounts(root);
    let stick = first
        .as_ref()
        .ok()
        .and_then(|lines| lines.iter().find(|line| line.contains(" 8:1 ")))
        .and_then(|line| line.rsplit(' ').next())
        .unwrap_or("/nothing")
        .to_owned();
    // Of a udev file only what a recording keeps and a snapshot can hold.
    let kept = |text: String| {
        text.lines()
            .filter(|line| {
                !line.starts_with("S:")
                    && !line.contains("ID_VENDOR")
                    && !line.contains("ENTRY_TYPE")
            })
            .map(str::trim_end)
            .collect::<Vec<_>>()
            .join("\n")
    };
    Seen {
        flatpak: root.is_flatpak(),
        own_storage: own_storage.to_owned(),
        texts: texts
            .into_iter()
            .map(|path| {
                let text = root.read_text(path, Bound::UDEV_DATA).map(kept);
                (path.to_owned(), text)
            })
            .collect(),
        listings: ["/sys/fs/btrfs", "/sys/class/none"]
            .into_iter()
            .map(|path| (path.to_owned(), root.read_dir(path)))
            .collect(),
        fresh: vec![
            first,
            mounts(root),
            root.read_fresh("/proc/self/none", Bound::ATTRIBUTE)
                .map(|_| Vec::new()),
        ],
        space: (0..3).map(|_| root.statvfs(&stick)).collect(),
        writable: (0..2).map(|_| root.writable(&stick)).collect(),
        mount_ids: (0..2).map(|_| root.mount_id_of(&stick)).collect(),
        exists: root.exists("/sys/block/nvme0n1/stat"),
    }
}
