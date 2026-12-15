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

// From src/report/summary.rs of Cautes at 474500f, adapted.

//! The summary at the top of the support report, which "Show the Report" shows: what Podokes runs with and on, the places
//! and the last results. It is in English, for whoever reads the issue. Every text in it that is not of Podokes is
//! compared with the private names of the computer first.

use std::fmt::Write as _;

use bench::{fio::VersionError, record::PlaceInfo, test::Kind};
use machine::{Bound, Root, drives::Transport};

use super::{Known, Request};
use crate::{
    config,
    connection::{Connection, Rate},
    place_entry::{Blocked, PlaceEntry, Storage},
    place_view::is_encrypted,
    share::{
        Shared,
        card::shown_model,
        json::{failure, how},
        model::{Computer, Model},
    },
    words::place::known_file_system,
};

/// Where Flatpak describes the sandbox.
const FLATPAK_INFO: &str = "/.flatpak-info";
/// Where the kernel gives its release.
const KERNEL: &str = "/proc/sys/kernel/osrelease";
/// Where the distribution describes itself: the sandbox has the file of the runtime in the usual place.
const DISTRIBUTION: &str = "/etc/os-release";
const DISTRIBUTION_OF_HOST: &str = "/run/host/os-release";
/// The most characters of a text of somebody else.
const LONGEST: usize = 100;
const LEFT_OUT: &str = "left out, a private name is in it";
const UNKNOWN: &str = "not known";

/// `text`, which somebody else wrote, unless a private name of `computer` is in it.
fn checked(text: &str, computer: &Computer) -> String {
    let text: String = text
        .chars()
        .filter(|character| !character.is_control())
        .take(LONGEST)
        .collect();
    let text = text.trim();
    if text.is_empty() {
        UNKNOWN.to_owned()
    } else if computer.is_in(text) {
        LEFT_OUT.to_owned()
    } else {
        text.to_owned()
    }
}

/// The value of `key` in `text`, which has a line "KEY=value" for it.
fn value<'text>(text: &'text str, key: &str) -> Option<&'text str> {
    let mut values = text
        .lines()
        .filter_map(|line| line.trim().split_once('=')?.0.eq(key).then_some(line));
    let (_, value) = values.next()?.split_once('=')?;
    Some(value.trim().trim_matches('"')).filter(|value| !value.is_empty())
}

/// The runtime and the version of Flatpak that `info` names.
fn flatpak(info: &str, computer: &Computer) -> String {
    let of =
        |key| value(info, key).map_or_else(|| UNKNOWN.to_owned(), |text| checked(text, computer));
    format!(
        "runtime {}, Flatpak {}",
        of("runtime").trim_start_matches("runtime/"),
        of("flatpak-version")
    )
}

/// The name of the distribution that `description` gives. Many computers are called what their distribution is called,
/// which tells nothing: that word is no private name here.
fn distribution(description: &str, computer: &Computer) -> String {
    let Some(name) = value(description, "PRETTY_NAME").or_else(|| value(description, "NAME"))
    else {
        return UNKNOWN.to_owned();
    };
    let own = value(description, "ID").unwrap_or_default();
    let others: Vec<&str> = name
        .split_whitespace()
        .filter(|word| !word.eq_ignore_ascii_case(own))
        .collect();
    if !others.is_empty() && checked(&others.join(" "), computer) == LEFT_OUT {
        LEFT_OUT.to_owned()
    } else {
        let name = name.chars().filter(|character| !character.is_control());
        name.take(LONGEST).collect()
    }
}

fn fio(request: &Request) -> String {
    match &request.fio {
        Ok(version) => version.to_string(),
        Err(VersionError::Missing) => "not found".to_owned(),
        Err(VersionError::Io(error)) => format!("does not start ({:?})", error.kind()),
        Err(VersionError::Parse(_)) => "says no version that is known".to_owned(),
    }
}

/// `bytes` in GB, with one digit.
fn gigabytes(bytes: u64) -> String {
    let tenths = bytes / 100_000_000;
    format!("{}.{} GB", tenths / 10, tenths % 10)
}

fn connection(connection: Connection) -> String {
    let name = match connection.transport {
        Transport::Nvme => "NVMe",
        Transport::Sata => "SATA",
        Transport::Usb => "USB",
        Transport::Mmc => "SD or eMMC",
        Transport::Virtio => "drive of a virtual machine",
        Transport::Other => "other connection",
    };
    match connection.rate {
        Some(Rate::Pcie(generation)) => format!("{name}, PCIe {generation}.0"),
        Some(Rate::Megabits(rate)) => format!("{name}, {rate} Mb/s"),
        None => name.to_owned(),
    }
}

/// The line of a place, without its name.
fn place(entry: &PlaceEntry, computer: &Computer) -> String {
    let mount = entry.place.as_ref().and_then(|place| place.mount.value());
    let info = entry.place.as_ref().zip(mount);
    let info = info.map(|(place, mount)| PlaceInfo::new(place, mount));
    let mut parts = Vec::new();
    match &entry.storage {
        Storage::Drive(drive) => {
            let model = Model::of_drive(drive, info.as_ref(), computer);
            parts.push(shown_model(&model).to_owned());
            let link = Connection::of(drive.transport, drive.link.value());
            parts.push(connection(link));
            if let Some(size) = drive.size.value() {
                parts.push(gigabytes(*size));
            }
        }
        Storage::Zfs => parts.push("ZFS pool".to_owned()),
        Storage::Network => parts.push("network share".to_owned()),
        Storage::Image => parts.push("file that acts as a drive".to_owned()),
        Storage::Several => parts.push("several drives".to_owned()),
        Storage::Virtual => parts.push("made up by the kernel".to_owned()),
        Storage::Unknown => parts.push("drive not known".to_owned()),
    }
    if let Some(mount) = mount {
        let file_system = known_file_system(&mount.file_system).unwrap_or("other filesystem");
        let is_encrypted = is_encrypted(&mount.behind);
        parts.push(format!(
            "{file_system}{}",
            if is_encrypted { ", encrypted" } else { "" }
        ));
        if let Some(space) = mount.space.value() {
            parts.push(format!(
                "{} of {} free",
                gigabytes(space.available),
                gigabytes(space.total)
            ));
        }
    }
    if let Some(why) = entry.blocked {
        parts.push(format!(
            "cannot be tested: {}",
            match why {
                Blocked::Full { needed, .. } => format!("needs {} free", gigabytes(needed)),
                Blocked::ReadOnly => "read-only".to_owned(),
                Blocked::NotOpened => "not mounted".to_owned(),
                Blocked::NoAccess => "no permission to write".to_owned(),
                Blocked::Unreadable => "what is mounted cannot be told".to_owned(),
            }
        ));
    }
    parts.join(" · ")
}

/// The line of a result.
fn result(shared: &Shared) -> String {
    let kind = match shared.test.kind {
        Kind::Quick(_) => "Quick test",
        Kind::BlockSizes => "Block sizes",
        Kind::SustainedWrite(_) => "Sustained write",
    };
    let day = crate::share::started(shared.started_ms).unwrap_or_else(|| UNKNOWN.to_owned());
    let mut end = how(&shared.end.how).replace('_', " ");
    if let Some(failure) = failure(&shared.end.how) {
        end = format!("{end} ({})", failure.replace('_', " "));
    }
    let model = Some(shown_model(&shared.model)).filter(|model| !model.is_empty());
    let parts = [Some(kind), Some(&day), model, Some(&end)];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

/// The text of the file `path`. None when there is none, or when it cannot be read.
fn read(root: &Root, path: &str) -> Option<String> {
    root.read_text(path, Bound::UDEV_DATA).ok()
}

/// The summary, a line for each fact.
pub(super) fn text(request: &Request, known: &Known) -> String {
    let (root, computer) = (&request.root, &known.computer);
    let build = if config::is_devel() {
        "development build"
    } else {
        "release build"
    };
    let sandbox = read(root, FLATPAK_INFO);
    let description = if sandbox.is_some() {
        read(root, DISTRIBUTION_OF_HOST)
    } else {
        read(root, DISTRIBUTION)
    };
    let mut lines = vec![
        format!("Podokes {} ({build})", request.version),
        format!("fio: {}", fio(request)),
        format!(
            "Flatpak: {}",
            sandbox.map_or_else(|| "no".to_owned(), |info| flatpak(&info, computer))
        ),
        format!("Architecture: {}", std::env::consts::ARCH),
        format!(
            "Kernel: {}",
            checked(&read(root, KERNEL).unwrap_or_default(), computer)
        ),
        format!(
            "Distribution: {}",
            distribution(&description.unwrap_or_default(), computer)
        ),
        String::new(),
        "Places:".to_owned(),
    ];
    let has_places = !known.entries.is_empty();
    lines.extend(
        known
            .entries
            .iter()
            .map(|entry| format!("- {}", place(entry, computer))),
    );
    if !has_places {
        lines.push("- none".to_owned());
    }
    lines.extend([String::new(), "Last results, the newest first:".to_owned()]);
    lines.extend(
        known
            .results
            .iter()
            .map(|shared| format!("- {}", result(shared))),
    );
    if known.results.is_empty() {
        lines.push("- none".to_owned());
    }
    let mut text = String::new();
    for line in lines {
        // Writing into a string cannot fail.
        let _ = writeln!(text, "{line}");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::share::tests::{HOST, USER, data, machine};

    /// Many installations name the computer after the distribution. Any other name of it is not told.
    #[test]
    fn a_text_with_a_private_name_is_left_out() {
        let data = data();
        let computer = |host: &str| {
            let mut machine = machine("Acme Fast 1TB");
            machine.file("/proc/sys/kernel/hostname", format!("{host}\n"));
            Computer::read(&machine.root(), data.path())
        };
        let known = computer("fedora");
        let described =
            "NAME=\"Fedora Linux\"\nID=fedora\nPRETTY_NAME=\"Fedora Linux 44 (Workstation)\"\n";
        assert_eq!(
            distribution(described, &known),
            "Fedora Linux 44 (Workstation)"
        );
        assert_eq!(checked("6.18.0-fedora", &known), LEFT_OUT);
        let known = computer(HOST);
        assert_eq!(checked("6.18.0-1.fc44\n", &known), "6.18.0-1.fc44");
        assert_eq!(checked(&format!("6.18.0-{HOST}"), &known), LEFT_OUT);
        let described = format!("ID=other\nPRETTY_NAME=\"The system of {USER}\"\n");
        assert_eq!(distribution(&described, &known), LEFT_OUT);
        assert_eq!(distribution("", &known), UNKNOWN);
    }

    #[test]
    fn the_sandbox_is_named() {
        let computer = Computer::read(&machine("Acme Fast 1TB").root(), data().path());
        let info = "[Application]\nname=com.leinardi.Podokes\nruntime=runtime/org.gnome.Platform/x86_64/51\n\n[Instance]\nflatpak-version=1.16.1\n";
        assert_eq!(
            flatpak(info, &computer),
            "runtime org.gnome.Platform/x86_64/51, Flatpak 1.16.1"
        );
        assert_eq!(gigabytes(4_000_787_030_016), "4000.7 GB");
    }
}
