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

//! `podokes places`: the places with their drives, and which tests can run there.

use machine::{Reading, Root, Snapshot, places::Place};
use serde_json::{Value, json};

use super::{Command, Told, options::Output, status};
use crate::{
    connection::Connection,
    paths::Paths,
    place_entry::{Blocked, PlaceEntry, Section, Storage, entries},
    place_view::{facts, is_encrypted, refusals},
    settings::TestSettings,
    share::json::link,
    words::{cli as words, format::printable, place::line, places as place_words, run},
};

/// The version of the JSON.
const FORMAT: u32 = 1;
/// The tests, as `podokes run` names them, in the order of [`refusals`].
const TESTS: [&str; 3] = ["quick", "block-sizes", "sustained-write"];

/// Runs `podokes places` with `arguments` and gives the exit status.
pub(super) fn run(arguments: &[String]) -> u8 {
    let output = match arguments {
        [] => Output::Text,
        [option] if option == "--json" => Output::Json,
        [option, ..] => return super::usage_error(Command::Places, &words::unknown(option)),
    };
    super::tell(
        Command::Places,
        &told(&Root::live("/"), &Paths::live(), output),
    )
}

/// The places of the computer `root`.
pub(super) fn told(root: &Root, paths: &Paths, output: Output) -> Told {
    let snapshot = Snapshot::read(root, &paths.own_storage.to_string_lossy());
    if let Reading::NoValue(reason) = &snapshot.places {
        return Told::error(words::no_places(&reason.to_string()));
    }
    let entries = entries(root, &snapshot, None);
    let text = match output {
        Output::Text => text(&entries, root.is_flatpak()),
        Output::Json => {
            let places: Vec<Value> = entries.iter().map(place).collect();
            format!("{:#}\n", json!({ "format": FORMAT, "places": places }))
        }
    };
    Told {
        text,
        said: Vec::new(),
        status: status::SUCCESS,
    }
}

/// Why each test cannot run in `entry`, if it cannot, as the window says it.
pub(super) fn reasons(entry: &PlaceEntry, is_flatpak: bool) -> [Option<String>; 3] {
    // The window has a page for a place without any test.
    if let Some(why) = entry.blocked {
        let page = place_words::blocked_page(entry, why, is_flatpak);
        return [const { None }; 3].map(|_: Option<String>| Some(page.description.clone()));
    }
    refusals(entry, TestSettings::default())
        .map(|refusal| refusal.map(|refusal| run::refusal(&refusal, is_flatpak)))
}

/// The same for a program, in English.
fn reasons_in_english(entry: &PlaceEntry) -> [Option<String>; 3] {
    let of_each = refusals(entry, TestSettings::default())
        .map(|refusal| refusal.map(|refusal| refusal.to_string()));
    let why = match entry.blocked {
        None => return of_each,
        Some(Blocked::NotOpened) => {
            Some("no filesystem of the drive is mounted where Podokes sees it".to_owned())
        }
        Some(Blocked::Unreadable) => Some("what is mounted there cannot be told".to_owned()),
        Some(Blocked::Full { .. } | Blocked::ReadOnly | Blocked::NoAccess) => {
            // The window offers no test where the quick test cannot run.
            let [quick, ..] = of_each;
            quick
        }
    };
    [why.clone(), why.clone(), why]
}

fn text(entries: &[PlaceEntry], is_flatpak: bool) -> String {
    let mut lines = Vec::new();
    for section in Section::ALL {
        let of_section: Vec<&PlaceEntry> = entries
            .iter()
            .filter(|entry| entry.section == section)
            .collect();
        if of_section.is_empty() {
            continue;
        }
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(place_words::section(section));
        for entry in of_section {
            let mut head = vec![entry.name.clone(), place_words::model(&entry.storage)];
            head.extend(facts(entry));
            lines.push(format!("  {}", line(&head)));
            let path = entry.place.as_ref().map(|place| printable(&place.path));
            lines.extend(path.map(|path| format!("    {path}")));
            let answers = words::tests(&reasons(entry, is_flatpak));
            lines.extend(answers.into_iter().map(|answer| format!("    {answer}")));
        }
    }
    if lines.is_empty() {
        lines.push(place_words::none_testable().title);
    }
    lines.push(String::new());
    lines.join("\n")
}

/// `entry` for a program. The serial number of the drive is not in it.
fn place(entry: &PlaceEntry) -> Value {
    let mount = entry.place.as_ref().and_then(|place| place.mount.value());
    let space = mount.and_then(|mount| mount.space.value());
    let tests = TESTS.into_iter().zip(reasons_in_english(entry));
    let tests = tests.map(|(test, reason)| {
        let answer = json!({ "can_run": reason.is_none(), "reason": reason });
        (test.to_owned(), answer)
    });
    json!({
        "path": entry.place.as_ref().map(|place| &place.path),
        "is_own_storage": entry.place.as_ref().is_some_and(is_own_storage),
        "label": mount.and_then(|mount| mount.label.as_ref()),
        "storage": storage(&entry.storage),
        "drive": entry.storage.drive().map(|drive| {
            let connection = Connection::of(drive.transport, drive.link.value());
            json!({
                "model": drive.model.value(),
                "bytes": drive.size.value(),
                "connection": connection.transport,
                "link": connection.rate.map(link),
            })
        }),
        "file_system": mount.map(|mount| &mount.file_system),
        "is_encrypted": mount.is_some_and(|mount| is_encrypted(&mount.behind)),
        "free_bytes": space.map(|space| space.available),
        "total_bytes": space.map(|space| space.total),
        "tests": tests.collect::<serde_json::Map<String, Value>>(),
    })
}

const fn is_own_storage(place: &Place) -> bool {
    place.is_own_storage
}

/// The word for what a place is on.
const fn storage(storage: &Storage) -> &'static str {
    match storage {
        Storage::Drive(_) => "drive",
        Storage::Zfs => "zfs",
        Storage::Network => "network",
        Storage::Image => "image",
        Storage::Several => "several_drives",
        Storage::Virtual => "virtual",
        Storage::Unknown => "unknown",
    }
}
