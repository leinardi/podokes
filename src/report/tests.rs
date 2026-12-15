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

use std::fs;

use bench::record::Runs;
use machine::{
    places::PlaceIdentity,
    synthetic::{Machine, On, Volume},
};
use tempfile::TempDir;

use super::*;
use crate::{
    log::Ring,
    share::tests::{DRIVE, HOST, LABEL, SERIAL, SERVER, SHARE, USER, UUID, data, machine},
    test_machine::volume,
    test_records::copy_into,
};

const NOW_MS: u64 = 1_773_480_000_000;

/// A computer with private names wherever one can be.
fn planted() -> Machine {
    let mut machine = machine(DRIVE);
    machine.file("/proc/sys/kernel/osrelease", "7.0.0-48-generic\n");
    machine.file(
        "/etc/os-release",
        "ID=fedora\nPRETTY_NAME=\"Fedora Linux 44\"\n",
    );
    machine.mount(&Volume {
        label: Some(LABEL),
        uuid: Some(UUID.to_owned()),
        ..volume(
            &format!("/run/media/{USER}/{LABEL}"),
            On::Partition {
                disk: 0,
                number: 1,
                is_encrypted: false,
            },
        )
    });
    machine.mount(&Volume {
        file_system: "cifs",
        ..volume(
            &format!("/mnt/{SHARE}"),
            On::Elsewhere("//driftwood.example.org/ledger-2019"),
        )
    });
    machine
}

/// The report of `machine`, whose files are in `folder`, with the results that `data` has.
fn request(machine: &Machine, folder: &TempDir, data: &TempDir) -> Request {
    let own_storage = format!("/home/{USER}/.local/share/podokes");
    let source = Source::new(folder.path(), &own_storage).without_place_names();
    let results = Runs::new(data.path()).list().expect("the results");
    Request {
        root: machine.build_in(folder.path()).expect("its files"),
        source: Some(source),
        user: User::default(),
        paths: Paths {
            data: data.path().to_owned(),
            state: data.path().to_owned(),
            own_storage: own_storage.into(),
        },
        version: "1.2.3",
        fio: Ok(FioVersion {
            major: 3,
            minor: 43,
        }),
        results: results.into_iter().map(|entry| entry.id).collect(),
        now_ms: NOW_MS,
        ring: Arc::new(Ring::new()),
    }
}

/// The results of real tests, each with private names in its description.
fn results() -> TempDir {
    let data = data();
    for record in copy_into(&data.path().join("runs")).into_values() {
        let description = record.join("run.json");
        let text = fs::read(&description).expect("a description");
        let mut info: bench::record::RunInfo = serde_json::from_slice(&text).expect("it");
        info.versions.kernel = Some(format!("7.0.0-{HOST}"));
        info.place.label = Some(LABEL.to_owned());
        info.place.path = format!("/run/media/{USER}/{LABEL}");
        info.place.identity = PlaceIdentity::FileSystem(UUID.to_owned());
        fs::write(&description, serde_json::to_vec(&info).expect("JSON")).expect("written");
    }
    data
}

fn text(files: &[(String, Vec<u8>)], name: &str) -> String {
    let file = files.iter().find(|(path, _)| path.ends_with(name));
    let (_, contents) = file.unwrap_or_else(|| panic!("no {name}"));
    String::from_utf8_lossy(contents).into_owned()
}

#[test]
fn no_private_name_is_in_a_file_of_the_report() {
    let (folder, data) = (tempfile::tempdir().expect("a folder"), results());
    let request = request(&planted(), &folder, &data);
    let report = build(&request).expect("a report");
    assert!(
        report.name.starts_with("podokes-report-2026-03-1"),
        "{report:?}"
    );
    let files = archive::unpack(&report.bytes);
    assert!(files.len() > 20, "{}", files.len());
    for (path, contents) in &files {
        let contents = String::from_utf8_lossy(contents).to_lowercase();
        for word in [HOST, USER, LABEL, SERVER, SHARE, SERIAL, UUID] {
            let word = word.to_lowercase();
            assert!(!contents.contains(&word), "{word} is in {path}");
            assert!(!path.to_lowercase().contains(&word), "{word} is in {path}");
        }
        for id in &request.results {
            assert!(!contents.contains(id.as_str()), "an ID is in {path}");
        }
    }
    // The control: the computer has them.
    let table = fs::read_to_string(folder.path().join("proc/self/mountinfo")).expect("mounts");
    for word in [USER, LABEL, SERVER, SHARE] {
        assert!(table.contains(word), "{word} is not in {table}");
    }

    let readme = text(&files, "/README.txt");
    for line in [
        "Podokes 1.2.3 (",
        "fio: 3.43\n",
        "Flatpak: no\n",
        "Kernel: 7.0.0-48-generic\n",
        "Distribution: Fedora Linux 44\n",
        &format!("- {DRIVE} · USB, 5000 Mb/s · 1000.0 GB · ext4"),
        "- network share · SMB",
    ] {
        assert!(readme.contains(line), "{line:?} is not in {readme}");
    }
    let summary = preview(&request);
    assert!(readme.contains(&summary), "{summary}");
    // It says what was looked for where: serial number, UUID and the like in every file, but no names.
    let computer = Computer::read(&request.root, data.path());
    let identifiers = computer.identifiers();
    assert!(identifiers > 0 && !computer.is_identified_in(HOST.as_bytes()));
    assert!(
        readme.contains(&format!(
            "searched for the {identifiers} serial numbers, other identifiers and home folders"
        )),
        "{readme}"
    );
    let last = files.iter().filter(|(path, _)| path.contains("/results/"));
    assert_eq!(last.count(), RUNS);
    let result = text(&files, "/results/result-1.json");
    let result: serde_json::Value = serde_json::from_str(&result).expect("JSON");
    assert_eq!(result["format"], 1);
    assert!(result.get("note").is_none());
}

/// The names are looked for in what others wrote: the texts of the kernel, the distribution, the sandbox and the drives.
#[test]
fn a_name_in_a_text_of_others_is_left_out() {
    let (folder, data) = (tempfile::tempdir().expect("a folder"), results());
    let mut machine = planted();
    machine.file("/proc/sys/kernel/osrelease", format!("7.0.0-{HOST}\n"));
    machine.file(
        "/run/host/os-release",
        format!("ID=other\nPRETTY_NAME=\"The system of {USER}\"\n"),
    );
    machine.file(
        "/.flatpak-info",
        format!("runtime={SERVER}\nflatpak-version=1-{USER}\n"),
    );
    let request = Request {
        source: None,
        ..request(&machine, &folder, &data)
    };
    let readme = text(
        &archive::unpack(&build(&request).expect("a report").bytes),
        "/README.txt",
    );
    let left_out = "left out, a private name is in it";
    for line in [
        format!("Kernel: {left_out}\n"),
        format!("Distribution: {left_out}\n"),
        format!("Flatpak: runtime {left_out}, Flatpak {left_out}\n"),
    ] {
        assert!(readme.contains(&line), "{line:?} is not in {readme}");
    }
    for word in [HOST, USER, SERVER] {
        assert!(!readme.contains(word), "{word} is in {readme}");
    }
}

/// What identifies the computer refuses the report wherever it is.
#[test]
fn a_private_value_in_a_file_refuses_the_report() {
    let data = data();
    let computer = Computer::read(&planted().root(), data.path());
    let file = |contents: String| [("log.txt".to_owned(), contents.into_bytes())];
    assert!(search(&file("places_read places=3\n".to_owned()), &computer).is_ok());
    for private in [
        SERIAL.to_owned(),
        SERIAL.to_lowercase(),
        UUID.to_owned(),
        format!("/home/{USER}/x"),
    ] {
        let found = search(&file(format!("a {private} b")), &computer);
        assert!(
            matches!(&found, Err(ReportError::PrivateValue(path)) if path == "log.txt"),
            "{private}: {found:?}"
        );
        let named = [(format!("results/{private}"), Vec::new())];
        let found = search(&named, &computer).expect_err("its name is private");
        assert!(!found.to_string().contains(&private), "{found}");
    }
}

/// A name that is not known cannot be found, so there is no report. The desktop can know the user where the list of
/// accounts does not.
#[test]
fn there_is_no_report_without_the_names() {
    let data = data();
    let build_on = |change: fn(&mut Machine), user: User| {
        let mut machine = planted();
        change(&mut machine);
        let folder = tempfile::tempdir().expect("a folder");
        let request = Request {
            source: None,
            user,
            ..request(&machine, &folder, &data)
        };
        build(&request)
    };
    let nobody = |machine: &mut Machine| machine.file("/etc/passwd", "");
    let nameless = |machine: &mut Machine| machine.file("/proc/sys/kernel/hostname", "\n");
    for change in [nobody, nameless] {
        let report = build_on(change, User::default());
        assert!(
            matches!(report, Err(ReportError::NamesUnknown)),
            "{report:?}"
        );
    }
    let user = User {
        login: Some(USER.to_owned()),
        home: Some(format!("/home/{USER}")),
    };
    assert!(build_on(nobody, user.clone()).is_ok());
    assert!(build_on(nameless, user).is_err());
}
