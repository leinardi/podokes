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

//! The lines of `/proc/self/mountinfo` (`proc_pid_mountinfo(5)`).

use std::fmt;

use crate::{
    block::DeviceNumber,
    root::{Bound, Outcome, Root},
};

/// The mount table of this process.
pub(crate) const PATH: &str = "/proc/self/mountinfo";

/// The filesystems whose data is on another computer.
const NETWORK: [&str; 7] = ["cifs", "smb3", "nfs", "nfs4", "fuse.sshfs", "9p", "ceph"];

/// The folders at the top of a file system that every computer has, so that their names say nothing.
const SYSTEM_FOLDERS: [&str; 20] = [
    "bin", "boot", "dev", "efi", "etc", "home", "lib", "lib64", "media", "mnt", "opt", "proc",
    "root", "run", "sbin", "srv", "sys", "tmp", "usr", "var",
];

/// The options of a filesystem that say how it stores data, and so the only ones that are used. The
/// others can hold an address, a user name or the folders of a container.
const SUPER_OPTIONS: [&str; 20] = [
    "ro",
    "rw",
    "autodefrag",
    "barrier",
    "commit",
    "compress",
    "compress-force",
    "data",
    "datacow",
    "datasum",
    "discard",
    "dirsync",
    "flushoncommit",
    "nobarrier",
    "nodatacow",
    "nodatasum",
    "nossd",
    "ssd",
    "subvol",
    "sync",
];

/// One mount, its fields as they are in the line, still escaped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Line<'text> {
    pub(crate) mount_id: &'text str,
    pub(crate) parent: &'text str,
    pub(crate) device: &'text str,
    pub(crate) root: &'text str,
    pub(crate) mount_point: &'text str,
    pub(crate) options: &'text str,
    /// The optional fields (`shared:1`), separated by spaces.
    pub(crate) propagation: &'text str,
    pub(crate) fs_type: &'text str,
    pub(crate) source: &'text str,
    pub(crate) super_options: &'text str,
}

impl<'text> Line<'text> {
    /// The fields of `line`; `None` if it does not have the form of a mount.
    pub(crate) fn parse(line: &'text str) -> Option<Self> {
        // The separator is a field of its own: a hyphen in a name has no spaces around it, since
        // the kernel escapes them.
        let (mount, filesystem) = line.split_once(" - ")?;
        let mut fields = mount.splitn(7, ' ');
        let mut filesystem = filesystem.splitn(3, ' ');
        Some(Self {
            mount_id: fields.next()?,
            parent: fields.next()?,
            device: fields.next()?,
            root: fields.next()?,
            mount_point: fields.next()?,
            options: fields.next()?,
            propagation: fields.next().unwrap_or_default(),
            fs_type: filesystem.next()?,
            source: filesystem.next()?,
            super_options: filesystem.next()?,
        })
    }

    /// Whether the data is on another computer.
    pub(crate) fn is_network(&self) -> bool {
        NETWORK.contains(&self.fs_type)
    }
}

impl fmt::Display for Line<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} {} {} {} {} {} ",
            self.mount_id, self.parent, self.device, self.root, self.mount_point, self.options
        )?;
        if !self.propagation.is_empty() {
            write!(formatter, "{} ", self.propagation)?;
        }
        write!(
            formatter,
            "- {} {} {}",
            self.fs_type, self.source, self.super_options
        )
    }
}

/// One mount, its fields resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Mount {
    pub(crate) id: u64,
    pub(crate) parent: u64,
    pub(crate) device: DeviceNumber,
    /// The folder of the filesystem that is mounted.
    pub(crate) root: String,
    /// The mount point.
    pub(crate) point: String,
    pub(crate) options: Vec<String>,
    pub(crate) fs_type: String,
    pub(crate) source: String,
    /// The options of the filesystem that are used.
    pub(crate) super_options: Vec<String>,
    pub(crate) is_network: bool,
}

impl Mount {
    pub(crate) fn new(line: &Line) -> Option<Self> {
        Some(Self {
            id: line.mount_id.parse().ok()?,
            parent: line.parent.parse().ok()?,
            device: line.device.parse().ok()?,
            root: unescape(line.root),
            point: unescape(line.mount_point),
            options: line.options.split(',').map(str::to_owned).collect(),
            fs_type: line.fs_type.to_owned(),
            source: unescape(line.source),
            super_options: used_super_options(line.super_options)
                .into_iter()
                .map(unescape)
                .collect(),
            is_network: line.is_network(),
        })
    }

    /// Whether it is of a filesystem that stores data: on a block device, in a ZFS pool or on another
    /// computer. The kernel's own filesystems and those in memory name no device.
    pub(crate) fn stores_data(&self) -> bool {
        self.is_network
            || self.fs_type == "zfs"
            || !self.device.is_anonymous()
            || self.source.starts_with("/dev/")
    }

    /// Whether the mount or its filesystem is read-only.
    pub(crate) fn is_read_only(&self) -> bool {
        self.options
            .iter()
            .chain(&self.super_options)
            .any(|option| option == "ro")
    }
}

/// The mounts of this process now, in the order of the kernel. A line that is not a mount in UTF-8
/// is left out: a folder it could not name could not be tested either.
pub(crate) fn read(root: &Root) -> Outcome<Vec<Mount>> {
    let table = root.read_fresh(PATH, Bound::MOUNTINFO)?;
    Ok(table
        .split(|byte| *byte == b'\n')
        .filter_map(|line| {
            let line = std::str::from_utf8(line).ok()?;
            let mount = Line::parse(line).and_then(|line| Mount::new(&line));
            if mount.is_none() && !line.is_empty() {
                tracing::warn!("Skipping a line of {PATH} that is not a mount");
            }
            mount
        })
        .collect())
}

/// The options of `super_options` that are used, in their order.
pub(crate) fn used_super_options(super_options: &str) -> Vec<&str> {
    // Btrfs ends its options with the subvolume, whose name can have a comma.
    let (options, subvolume) = match super_options.find(",subvol=") {
        Some(at) => super_options.split_at(at),
        None => (super_options, ""),
    };
    options
        .split(',')
        .filter(|option| {
            let name = option.split_once('=').map_or(*option, |(name, _)| name);
            SUPER_OPTIONS.contains(&name)
        })
        .chain(subvolume.strip_prefix(','))
        .collect()
}

/// The computer a network filesystem's `source` names: of `//server/share`, `server:/export`,
/// `user@server:folder` or `[address]:/export`.
pub(crate) fn server(source: &str) -> Option<&str> {
    let host = if let Some(rest) = source.strip_prefix("//") {
        rest.split('/').next()?
    } else {
        // The folder can have an @ too, the user cannot have a colon.
        let (user, rest) = source.split_once('@').unwrap_or(("", source));
        let rest = if user.contains([':', '/']) {
            source
        } else {
            rest
        };
        match rest.strip_prefix('[') {
            Some(address) => address.split_once("]:")?.0,
            None => rest.split_once(':')?.0,
        }
    };
    (!host.is_empty()).then_some(host)
}

/// Whether `name` is a folder that every computer has at the top.
pub(crate) fn is_system_folder(name: &str) -> bool {
    SYSTEM_FOLDERS.contains(&name)
}

/// `text` as a field of the mount table: the inverse of [`unescape`].
pub(crate) fn escape(text: &str) -> String {
    // In octal digits, and the backslash first: the others add some.
    [
        ("\\", "\\134"),
        (" ", "\\040"),
        ("\t", "\\011"),
        ("\n", "\\012"),
    ]
    .iter()
    .fold(text.to_owned(), |text, (character, escape)| {
        text.replace(character, escape)
    })
}

/// `field` with the kernel's octal escapes (`\040` for a space) resolved.
pub(crate) fn unescape(field: &str) -> String {
    let bytes = field.as_bytes();
    let mut unescaped = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(byte) = bytes.get(index) {
        let escape = (*byte == b'\\')
            .then(|| field.get(index + 1..index + 4))
            .flatten()
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        if let Some(escaped) = escape {
            unescaped.push(escaped);
            index += 4;
        } else {
            unescaped.push(*byte);
            index += 1;
        }
    }
    String::from_utf8(unescaped).unwrap_or_else(|_| field.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISK: &str = "36 25 8:1 / /mnt/My\\040Disk rw,noatime shared:1 master:2 - ext4 /dev/sda1 rw,errors=remount-ro";

    #[test]
    fn a_line_has_its_fields_and_is_written_back() {
        let line = Line::parse(DISK).expect("a mount");
        assert_eq!(line.device, "8:1");
        assert_eq!(unescape(line.mount_point), "/mnt/My Disk");
        assert_eq!(line.propagation, "shared:1 master:2");
        assert_eq!(line.fs_type, "ext4");
        assert_eq!(line.to_string(), DISK);
        let private = DISK.replace(" shared:1 master:2", "");
        let line = Line::parse(&private).expect("a mount without optional fields");
        assert_eq!(line.propagation, "");
        assert_eq!(line.to_string(), private);
    }

    #[test]
    fn what_is_not_a_mount_is_refused() {
        for line in [
            "",
            "36 25 8:1 / /mnt rw",
            "36 25 - ext4 /dev/sda1 rw",
            "a - b",
        ] {
            assert_eq!(Line::parse(line), None, "{line:?}");
        }
    }

    #[test]
    fn an_unfinished_escape_stays() {
        for field in ["\\", "a\\04", "\\999", "\\é"] {
            assert_eq!(unescape(field), field);
        }
        assert_eq!(unescape("\\303\\251"), "é");
    }

    #[test]
    fn a_server_is_found_in_each_form() {
        for (source, host) in [
            ("//nas/share", Some("nas")),
            ("nas.local:/export/media", Some("nas.local")),
            ("[fe80::1]:/export", Some("fe80::1")),
            ("someone@nas:/home", Some("nas")),
            ("someone@nas:", Some("nas")),
            ("nas:films", Some("nas")),
            ("nas:films@home:x", Some("nas")),
            ("someone@[fe80::1]:films", Some("fe80::1")),
            ("/dev/sda1", None),
            ("//", None),
        ] {
            assert_eq!(server(source), host, "{source}");
        }
    }

    #[test]
    fn only_the_used_options_are_given() {
        let options = "rw,username=someone,compress=zstd:3,addr=192.0.2.1,subvol=/@home";
        assert_eq!(
            used_super_options(options),
            ["rw", "compress=zstd:3", "subvol=/@home"]
        );
        assert_eq!(
            used_super_options("rw,space_cache=v2,subvolid=256,subvol=/a,b"),
            ["rw", "subvol=/a,b"]
        );
    }
}
