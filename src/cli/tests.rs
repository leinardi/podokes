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

use std::{
    collections::BTreeSet,
    ffi::OsStr,
    fs,
    os::unix::{ffi::OsStrExt as _, fs::symlink},
    path::Path,
};

use bench::{
    analysis::Warning,
    lock::ActiveRun,
    record::{Changes, Runs},
    schedule::Refusal,
    test_util::in_reading,
};
use machine::{
    Snapshot,
    synthetic::{Machine, Volume},
};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{
    history::{Asked, Form, list, one, parse_export, parse_history},
    options::Output,
    report::Destination,
    *,
};
use crate::{
    demo::{NOW_MS, hardware, seed_desktop},
    history::History,
    history_view::{PastRow, Where},
    paths::Paths,
    place_entry::{Blocked, entries},
    place_view::{Ground, PlaceView},
    report::Request,
    settings::TestSettings,
    share::{
        Shared,
        csv::csv,
        json::json as shared_json,
        model::Computer,
        tests::{DRIVE, SERIAL, machine},
        text::text,
    },
    test_machine::{partition, sata, volume},
    test_records::copy_into,
    words::{places::blocked_page, run::refusal},
};

/// The page of the site about the command line.
const PAGE: &str = include_str!("../../docs/command-line.md");

/// The helps that `page` does not have word for word, by their commands.
fn missing_helps(page: &str) -> Vec<&'static str> {
    const ID: &str = "com.leinardi.Podokes";
    [
        ("", words::help()),
        ("run", words::help_of_run(ID)),
        ("places", words::help_of_places(ID)),
        ("history", words::help_of_history(ID)),
        ("export", words::help_of_export(ID)),
        ("report", words::help_of_report(ID)),
    ]
    .into_iter()
    .filter(|(_, help)| !page.contains(&format!("```text\n{help}\n```\n")))
    .map(|(command, _)| command)
    .collect()
}

#[test]
fn the_page_of_the_site_has_every_help() {
    assert_eq!(missing_helps(PAGE), Vec::<&str>::new());
    // The negative control: an option that the page has under another name, and a help it lacks.
    let other = PAGE.replace("--rounds N  ", "--repeats N ");
    assert_eq!(missing_helps(&other), ["run"]);
    let shorter = PAGE.replace("Lists the places with their drives", "Lists the places");
    assert_eq!(missing_helps(&shorter), ["places"]);
}

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

fn paths(directory: &Path) -> Paths {
    Paths {
        data: directory.to_owned(),
        state: directory.to_owned(),
        own_storage: "/podokes".into(),
    }
}

/// The history of the desktop of the demo.
fn seeded() -> (TempDir, Paths) {
    let directory = tempfile::tempdir().expect("a directory");
    let paths = paths(directory.path());
    seed_desktop(&paths);
    (directory, paths)
}

/// The records of real drives.
fn recorded() -> (TempDir, Paths) {
    let directory = tempfile::tempdir().expect("a directory");
    let paths = paths(directory.path());
    copy_into(&paths.runs());
    (directory, paths)
}

#[test]
fn only_a_command_is_taken() {
    let run = |arguments: &str| run(words(arguments).into_iter().map(OsString::from));
    assert_eq!(run(""), None);
    assert_eq!(run("--gapplication-service"), None);
    assert_eq!(run("harness clean"), None);
    for command in Command::ALL {
        let name = command.name();
        assert_eq!(
            run(&format!("help {name}")),
            Some(status::SUCCESS),
            "{name}"
        );
        assert_eq!(run(&format!("{name} --help")), Some(status::SUCCESS));
        assert!(command.help().contains(&format!("podokes {name}")) || name == "help");
    }
    assert_eq!(run("help"), Some(status::SUCCESS));
    assert_eq!(run("run quick --help"), Some(status::SUCCESS));
    for wrong in [
        "help other",
        "run other",
        "places --note",
        "history 12345678 --json",
        "history --note",
        "history 12345678 87654321",
        "export",
        "export --csv",
        "export 12345678 --json",
        "report -o",
        "report file",
        "report -o one two",
    ] {
        assert_eq!(run(wrong), Some(status::USAGE), "{wrong}");
    }
}

#[test]
fn the_options_say_what_is_printed() {
    let id = || "12345678".to_owned();
    for (arguments, asked) in [
        ("", Asked::List(Output::Text)),
        ("--json", Asked::List(Output::Json)),
        ("12345678", Asked::One(id(), Form::Text, false)),
        ("--note 12345678", Asked::One(id(), Form::Text, true)),
    ] {
        assert_eq!(parse_history(&words(arguments)), Ok(asked), "{arguments}");
    }
    for (arguments, asked) in [
        ("12345678", Asked::One(id(), Form::Json, false)),
        ("12345678 --csv --note", Asked::One(id(), Form::Csv, true)),
    ] {
        assert_eq!(parse_export(&words(arguments)), Ok(asked), "{arguments}");
    }
    assert_eq!(report::parse(&[]), Ok(None));
    let raw = OsStr::from_bytes(b"a\xff.tar.gz").to_owned();
    let file = report::parse(&["-o".into(), raw.clone()]);
    assert_eq!(file, Ok(Some(raw.into())));
}

/// What the page of a place says of each test is what the command says, for every reason there is.
#[test]
fn the_places_say_what_the_window_says() {
    let mut seen = BTreeSet::new();
    for computer in [hardware::Computer::Desktop, hardware::Computer::Laptop] {
        let root = hardware::Hardware::new(computer).root();
        let paths = Paths {
            own_storage: hardware::OWN_STORAGE.into(),
            ..paths(Path::new("/nowhere"))
        };
        let snapshot = Snapshot::read(&root, hardware::OWN_STORAGE);
        let entries = entries(&root, &snapshot, None);
        let told = places::told(&root, &paths, Output::Text);
        assert_eq!((told.status, told.said.len()), (status::SUCCESS, 0));
        let program = places::told(&root, &paths, Output::Json).text;
        let program: Value = serde_json::from_str(&program).expect("JSON");
        assert_eq!(program["format"], 1);
        let listed = program["places"].as_array().expect("the places");
        assert_eq!(listed.len(), entries.len());
        for (entry, listed) in entries.iter().zip(listed) {
            let reasons = places::reasons(entry, true);
            let of_window = if let Some(why) = entry.blocked {
                let page = blocked_page(entry, why, true).description;
                seen.insert(match why {
                    Blocked::Full { .. } => "full",
                    Blocked::ReadOnly => "read-only",
                    Blocked::NotOpened => "not opened",
                    Blocked::NoAccess => "no access",
                    Blocked::Unreadable => "unreadable",
                });
                [Some(page.clone()), Some(page.clone()), Some(page)]
            } else {
                let page = PlaceView::of(Ground {
                    entry,
                    entries: &entries,
                    history: &History::default(),
                    settings: TestSettings::default(),
                    warnings: &[],
                    running: None,
                    not_started: None,
                    is_flatpak: true,
                });
                let other =
                    |test: crate::place_view::OtherTest| (!test.can_start).then_some(test.subtitle);
                [
                    page.refusal,
                    other(page.block_sizes),
                    other(page.sustained_write),
                ]
            };
            assert_eq!(reasons, of_window, "{}", entry.name);
            assert!(told.text.contains(&entry.name), "{}", entry.name);
            for ((test, answer), reason) in listed["tests"]
                .as_object()
                .expect("the tests")
                .iter()
                .zip([&reasons[1], &reasons[0], &reasons[2]])
            {
                assert_eq!(answer["can_run"], reason.is_none(), "{test}");
                assert_eq!(answer["reason"].is_null(), reason.is_none(), "{test}");
            }
            for reason in reasons.iter().flatten() {
                assert!(told.text.contains(reason), "{reason:?}");
                if *reason == refusal(&Refusal::NoCounters, true) {
                    seen.insert("no counters");
                }
            }
        }
        assert!(told.text.contains("Every test can run here."));
    }
    for reason in [
        "full",
        "read-only",
        "not opened",
        "no access",
        "no counters",
    ] {
        assert!(seen.contains(reason), "{reason} is not in {seen:?}");
    }
}

/// FAT refuses the sustained write alone, and a name cannot change what is said around it.
#[test]
fn a_place_has_no_serial_number_and_no_control_character() {
    let mut machine = machine(DRIVE);
    machine.disk(&sata("Another", 500_000_000_000));
    machine.mount(&Volume {
        file_system: "vfat",
        label: Some("a\u{1b}[2KVerified\u{202e}"),
        ..volume("/mnt/b\u{7}", partition(1))
    });
    let paths = paths(Path::new("/nowhere"));
    let of = |output| places::told(&machine.root(), &paths, output).text;
    let shown = of(Output::Text);
    assert!(shown.contains(DRIVE), "{shown}");
    assert!(shown.contains("a\\u{1b}[2KVerified\\u{202e}"), "{shown}");
    assert!(
        !shown.contains(['\u{1b}', '\u{202e}', '\u{7}']),
        "{shown:?}"
    );
    let fat = refusal(&Refusal::FileFilledWithZeros, false);
    for line in [
        "    Quick Test: can run here.".to_owned(),
        "    Block Sizes: can run here.".to_owned(),
        format!("    Sustained Write: {fat}"),
    ] {
        assert!(
            shown.lines().any(|shown| shown == line),
            "{line:?}: {shown}"
        );
    }
    for text in [shown, of(Output::Json)] {
        assert!(!text.to_lowercase().contains(&SERIAL.to_lowercase()));
    }
    // Without a mount table there is nothing to list.
    let told = places::told(&Machine::new().root(), &paths, Output::Json);
    if told.status != status::SUCCESS {
        assert_eq!((told.text.as_str(), told.said.len()), ("", 1));
    }
}

#[test]
fn the_list_has_the_rows_of_the_window() {
    let (_directory, paths) = seeded();
    let history = History::first(&paths, NOW_MS);
    let told = list(&paths, Output::Text, NOW_MS);
    assert_eq!((told.status, told.said.len()), (status::SUCCESS, 0));
    let lines: Vec<&str> = told.text.lines().collect();
    assert_eq!(lines.len(), 2 * history.count());
    for (past, lines) in history.runs().iter().zip(lines.chunks(2)) {
        let row = PastRow::of(past, Where::Said);
        let (id, title) = lines[0].split_once("  ").expect("an ID");
        assert!(id.len() >= 8 && row.id.as_str().starts_with(id), "{id}");
        assert!(title.starts_with(&row.title), "{title}");
        assert!(lines[1].trim().starts_with(&row.subtitle), "{}", lines[1]);
        assert_eq!(lines[1].contains(" · Baseline"), past.is_baseline);
        // What is listed names the result.
        let found = one(&machine(DRIVE).root(), &paths, id, Form::Text, false);
        assert_eq!(found.status, status::SUCCESS, "{found:?}");
    }
    let program: Value =
        serde_json::from_str(&list(&paths, Output::Json, NOW_MS).text).expect("JSON");
    assert_eq!(program["format"], 1);
    let results = program["results"].as_array().expect("the results");
    assert_eq!(results.len(), history.count());
    assert_eq!(results[0]["id"], history.runs()[0].run.id.as_str());
    assert_eq!(program["unreadable"], json!({ "newer": 0, "damaged": 0 }));

    let nothing = tempfile::tempdir().expect("a directory");
    let told = list(&self::paths(nothing.path()), Output::Text, NOW_MS);
    assert_eq!((told.text.as_str(), told.status), ("No Results Yet\n", 0));
    // It only looks.
    assert_eq!(fs::read_dir(nothing.path()).expect("it").count(), 0);
}

/// Everything that the dialog shares, of every record of a real drive.
#[test]
fn a_result_is_printed_as_the_window_shares_it() {
    let (_directory, paths) = recorded();
    let root = machine(DRIVE).root();
    let computer = Computer::read(&root, &paths.data);
    let entries = Runs::new(&paths.data).list().expect("the records");
    let id = entries[0].id.as_str();
    let marks = json!({ "format": 1, "notes": { id: "New drive, =1+1" }, "baselines": [] });
    fs::write(paths.data.join("history.json"), marks.to_string()).expect("the notes");
    let mut left_out = 0;
    for entry in &entries {
        let loaded = entry.loaded.as_ref().expect("a record");
        let shared = Shared::of(loaded, &computer).expect("something to share");
        for has_note in [false, true] {
            let is_noted = entry.id.as_str() == id;
            let note = (has_note && is_noted).then_some("New drive, =1+1");
            for (form, expected) in [
                (Form::Text, format!("{}\n", text(&shared, note))),
                (Form::Json, shared_json(&shared, note)),
                (Form::Csv, csv(&shared, note)),
            ] {
                let told = one(&root, &paths, entry.id.as_str(), form, has_note);
                assert_eq!(told.text, expected);
                assert_eq!(told.status, status::SUCCESS);
                let is_missing = has_note && !is_noted;
                let of_model = usize::from(shared.model.left_out().is_some());
                assert_eq!(told.said.len(), usize::from(is_missing) + of_model);
                left_out += of_model;
            }
        }
    }
    // The key of these records is not there, so their models are left out, and that is said.
    assert_ne!(left_out, 0);

    // Notes that cannot be read are not taken for none.
    fs::write(paths.data.join("history.json"), "{").expect("the notes");
    let told = one(&root, &paths, id, Form::Text, true);
    assert_eq!((told.text.as_str(), told.status), ("", status::ERROR));
    assert_eq!(one(&root, &paths, id, Form::Text, false).status, 0);
}

/// Copies the record `id` as `other`.
fn copy(paths: &Paths, id: &str, other: &str) {
    let (from, to) = (paths.runs().join(id), paths.runs().join(other));
    fs::create_dir(&to).expect("a folder");
    for file in fs::read_dir(&from).expect("the record") {
        let file = file.expect("a file");
        fs::copy(file.path(), to.join(file.file_name())).expect("a copy");
    }
    let mut info: Value =
        serde_json::from_slice(&fs::read(from.join("run.json")).expect("it")).expect("JSON");
    info["id"] = other.into();
    fs::write(to.join("run.json"), info.to_string()).expect("its description");
}

#[test]
fn an_id_names_one_result_or_none() {
    let (_directory, paths) = recorded();
    let root = machine(DRIVE).root();
    let real = Runs::new(&paths.data).list().expect("the records");
    let real = real[0].id.as_str();
    let twins = [
        "abcdef0123000000000000000000000a",
        "abcdef0124000000000000000000000b",
    ];
    for twin in twins {
        copy(&paths, real, twin);
    }
    let ask = |digits: &str, form| one(&root, &paths, digits, form, false);
    for form in [Form::Text, Form::Json, Form::Csv] {
        let told = ask("abcdef01", form);
        assert_eq!((told.text.as_str(), told.status), ("", status::ERROR));
        let [message] = told.said.as_slice() else {
            panic!("{told:?}");
        };
        for twin in twins {
            assert!(message.contains(twin), "{message}");
        }
        assert_eq!(ask("ABCDEF0123", form).status, status::SUCCESS);
        assert_eq!(ask(twins[1], form).status, status::SUCCESS);
    }
    // The list tells them apart.
    let listed = list(&paths, Output::Text, NOW_MS).text;
    for digits in ["abcdef0123  ", "abcdef0124  "] {
        assert_eq!(listed.matches(digits).count(), 1, "{listed}");
    }
    for wrong in [
        "abcdef0",
        "00000000",
        "abcdefgh",
        "../../../../etc",
        "\u{1b}[2K1234",
    ] {
        let told = ask(wrong, Form::Text);
        assert_eq!((told.text.as_str(), told.status), ("", status::ERROR));
        assert!(!told.said.concat().contains('\u{1b}'), "{told:?}");
    }
}

/// What a "Clear History" that was cut off removes is gone for the commands too, and what cannot be told is not guessed.
#[test]
fn a_clearing_that_was_cut_off_counts() {
    let (_directory, paths) = recorded();
    let root = machine(DRIVE).root();
    let ids: Vec<String> = Runs::new(&paths.data)
        .list()
        .expect("the records")
        .into_iter()
        .map(|entry| entry.id.to_string())
        .collect();
    let clearing = paths.data.join("clearing.json");
    let listed = json!({ "format": 1, "runs": [ids[0]], "deletions": [] });
    fs::write(&clearing, listed.to_string()).expect("the file");
    let status = |id: &str, form| one(&root, &paths, id, form, false).status;
    for form in [Form::Text, Form::Json, Form::Csv] {
        assert_eq!(status(&ids[0], form), status::ERROR);
        assert_eq!(status(&ids[1], form), status::SUCCESS);
    }
    assert!(!list(&paths, Output::Json, NOW_MS).text.contains(&ids[0]));

    fs::write(&clearing, "{").expect("the file");
    let told = [
        one(&root, &paths, &ids[1], Form::Text, false),
        one(&root, &paths, &ids[1], Form::Json, false),
        list(&paths, Output::Text, NOW_MS),
        list(&paths, Output::Json, NOW_MS),
    ];
    for told in told {
        assert_eq!((told.text.as_str(), told.status), ("", status::ERROR));
        assert!(
            told.said[0].starts_with("The history could not be cleared completely:"),
            "{told:?}"
        );
    }
    assert_eq!(fs::read(&clearing).expect("it stays"), b"{");
}

/// A whole "Clear History" comes in between: while the ID is looked for, and after the record was read.
#[test]
fn a_result_that_is_cleared_while_it_is_read_is_not_printed() {
    let root = machine(DRIVE).root();
    for form in [Form::Text, Form::Json, Form::Csv] {
        for reading in [1, 2] {
            let (_directory, paths) = recorded();
            let entries = Runs::new(&paths.data).list().expect("the records");
            let id = entries[0].id.as_str();
            let ask = || one(&root, &paths, id, form, false);
            assert_eq!(ask().status, status::SUCCESS);
            let data = paths.data.clone();
            let clear = move || Changes::clear(&data).expect("it is cleared");
            let told = in_reading(reading, clear, ask);
            assert_eq!(told, ask(), "as for one that never was");
            assert_eq!((told.text.as_str(), told.status), ("", status::ERROR));
            assert!(told.said[0].starts_with("There is no result with the ID"));
        }
    }
}

#[test]
fn a_record_without_a_value_or_beyond_reading_says_so() {
    let (_directory, paths) = recorded();
    let root = machine(DRIVE).root();
    let ids: Vec<String> = Runs::new(&paths.data)
        .list()
        .expect("the records")
        .into_iter()
        .map(|entry| entry.id.to_string())
        .collect();
    let file = |id: &str, name| paths.runs().join(id).join(name);
    let journal = fs::read_to_string(file(&ids[0], "journal.jsonl")).expect("a journal");
    let first = journal.lines().next().expect("a line");
    fs::write(file(&ids[0], "journal.jsonl"), format!("{first}\n")).expect("it");
    fs::remove_file(file(&ids[0], "result.json")).expect("it has one");
    fs::write(file(&ids[1], "run.json"), "{").expect("it");
    fs::write(file(&ids[2], "run.json"), "{\"format\": 999}").expect("it");
    for (id, says) in [
        (&ids[0], "ended before it had measured anything"),
        (&ids[1], "1 damaged result."),
        (&ids[2], "1 result of a newer version."),
    ] {
        let told = one(&root, &paths, id, Form::Text, false);
        assert_eq!((told.text.as_str(), told.status), ("", status::ERROR));
        assert!(told.said[0].contains(says), "{told:?}");
    }
    let told = list(&paths, Output::Text, NOW_MS);
    assert_eq!((told.status, told.said.len()), (status::SUCCESS, 2));
}

/// The report is that of the window, and nothing is written during a test.
#[test]
fn a_report_is_saved_and_not_during_a_test() {
    let (_directory, paths) = seeded();
    let folder = tempfile::tempdir().expect("a folder");
    let save = |destination: &Destination| {
        let request =
            |results| Request::of_demo(machine(DRIVE).root(), paths.clone(), results, NOW_MS);
        report::save(&paths, destination, NOW_MS, request)
    };
    let own_name = Destination::Folder(folder.path().to_owned());
    let files = || fs::read_dir(folder.path()).expect("the folder").count();

    let test = ActiveRun::acquire(&paths.data).expect("no other test");
    let told = save(&own_name);
    assert_eq!((told.text.as_str(), told.status), ("", status::REFUSED));
    assert_eq!(files(), 0);
    drop(test);

    let told = save(&own_name);
    let path = folder.path().join("podokes-report-2026-12-20.tar.gz");
    assert_eq!(told.status, status::SUCCESS, "{told:?}");
    assert_eq!(told.text, format!("Saved as {}\n", path.display()));
    let newest = History::first(&paths, NOW_MS);
    let newest = newest.runs().iter().take(crate::report::RUNS);
    let newest = newest.map(|past| past.run.id.clone()).collect();
    let request = Request::of_demo(machine(DRIVE).root(), paths.clone(), newest, NOW_MS);
    let of_window = crate::report::build(&request).expect("a report");
    assert_eq!(fs::read(&path).expect("it"), of_window.bytes);

    // Another one of the same day replaces nothing, but one whose file was named does.
    fs::write(&path, "kept").expect("a file");
    let told = save(&own_name);
    assert!(told.text.ends_with("/podokes-report-2026-12-20-2.tar.gz\n"));
    assert_eq!(fs::read(&path).expect("it"), b"kept");
    assert_eq!(files(), 2);
    let named = Destination::File(path.clone());
    assert_eq!(save(&named).status, status::SUCCESS);
    assert_eq!(fs::read(&path).expect("it"), of_window.bytes);
    assert_eq!(files(), 2);

    for nowhere in [
        Destination::File(folder.path().join("no/such")),
        Destination::Folder(folder.path().join("no")),
    ] {
        let told = save(&nowhere);
        assert_eq!((told.text.as_str(), told.status), ("", status::ERROR));
    }
}

/// A folder that only the sandbox has would take the report with it.
#[test]
fn a_report_is_not_saved_where_only_the_sandbox_sees_it() {
    let home = tempfile::tempdir().expect("a folder");
    let data = home.path().join("data");
    fs::create_dir(&data).expect("a folder");
    let stays = |file: &Path| report::outlives_the_sandbox(file, &data);
    assert!(stays(&data.join("report.tar.gz")));
    for lost in [
        home.path().join("report.tar.gz"),
        data.join("../report.tar.gz"),
        data.join("no such folder/report.tar.gz"),
        "/tmp/report.tar.gz".into(),
        "/report.tar.gz".into(),
        "/mnt/../tmp/report.tar.gz".into(),
        "/no such folder/report.tar.gz".into(),
        "report.tar.gz".into(),
    ] {
        assert!(!stays(&lost), "{}", lost.display());
    }
    // A link leads where it leads.
    symlink("/tmp", data.join("link")).expect("a link");
    assert!(!stays(&data.join("link/report.tar.gz")));
    if Path::new("/mnt").is_dir() {
        assert!(stays(Path::new("/mnt/report.tar.gz")));
    }
}

/// Each warning comes alone and with the other, and a computer on mains is warned of nothing.
#[test]
fn a_test_on_battery_or_in_power_saver_mode_is_warned_of() {
    let computer = |status: Option<&str>| {
        let mut machine = Machine::new();
        if let Some(status) = status {
            machine.file("/sys/class/power_supply/BAT0/type", "Battery\n");
            machine.file("/sys/class/power_supply/BAT0/status", format!("{status}\n"));
        }
        machine.root()
    };
    let of = |status, is_saving| run::power_warnings(&computer(status), is_saving);
    assert_eq!(of(None, false), []);
    assert_eq!(of(Some("Charging"), false), []);
    assert_eq!(of(Some("Discharging"), false), [Warning::OnBattery]);
    assert_eq!(of(None, true), [Warning::PowerSaver]);
    assert_eq!(
        of(Some("Discharging"), true),
        [Warning::OnBattery, Warning::PowerSaver]
    );
}
