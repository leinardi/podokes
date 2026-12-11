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

//! The page of a place and the history behind it, on the computers of the demo: together they have every kind
//! of drive, hint and result.

use bench::{
    analysis::Warning,
    fio::VersionError,
    lock::AcquireError,
    runner::StartError,
    schedule::{OLDEST_FIO, Refusal},
    test::{Directions, FileSize, FileSizeSetting, Rounds},
};

use bench::{lock::ActiveRun, record::identity_key};
use machine::{
    Reading,
    synthetic::{Connection, Disk, Machine, On},
};

use super::*;
use crate::{
    demo::NOW_MS,
    demo::seed::{info_of, record},
    history::{History as Past, PastRun},
    note::Glyph,
    place_view::{Ground, NotStarted, PlaceTag, PlaceView},
    settings::TestSettings,
    start_view::{Setup, StartView},
    test_machine::{STICK, volume},
    words::{place::Tag, run},
};

/// The dialog that starts block sizes at the place of `ground`.
fn block_sizes_dialog(ground: Ground<'_>) -> Option<StartView> {
    StartView::of(ground, Setup::BlockSizes)
}

/// The places of a computer, with the history of a state.
pub(super) struct Computers {
    entries: Vec<PlaceEntry>,
    history: Past,
    _directory: tempfile::TempDir,
}

impl Computers {
    pub(super) fn new(computer: Computer, history: History) -> Self {
        let directory = tempfile::tempdir().expect("a directory");
        let paths = Paths {
            data: directory.path().join("data"),
            state: directory.path().join("state"),
            own_storage: OWN_STORAGE.into(),
        };
        seed(&paths, computer, history).expect("the history");
        Self {
            entries: entries_of(&Hardware::new(computer)),
            history: Past::first(&paths, NOW_MS),
            _directory: directory,
        }
    }

    pub(super) fn ground(&self, place: PlaceId) -> Ground<'_> {
        Ground {
            entry: self
                .entries
                .iter()
                .find(|entry| place.is(entry))
                .expect("the place"),
            entries: &self.entries,
            history: &self.history,
            settings: TestSettings::default(),
            warnings: &[],
            running: None,
            not_started: None,
            is_flatpak: true,
        }
    }

    pub(super) fn page(&self, place: PlaceId) -> PlaceView {
        PlaceView::of(self.ground(place))
    }
}

fn desktop() -> Computers {
    Computers::new(Computer::Desktop, History::Seeded)
}

#[test]
fn a_page_has_the_facts_of_its_place() {
    let desktop = desktop();
    for (place, facts) in [
        (
            PlaceId::Home,
            "NVMe, PCIe 3.0 · 4 TB drive · ext4, encrypted · 115 GB free of 771 GB",
        ),
        (
            PlaceId::SataSsd,
            "SATA, 6 Gb/s · 2 TB drive · ext4 · 360 GB free of 762 GB",
        ),
        (
            PlaceId::Stick,
            "USB 2.0, 480 Mb/s · 16 GB drive · exFAT · 9.8 GB free of 15.5 GB",
        ),
    ] {
        assert_eq!(desktop.page(place).facts, facts, "{}", place.id());
    }
    let share = desktop.page(PlaceId::FShare).facts;
    assert!(share.starts_with("SMB · "), "{share}");
    // The path and the filesystem of the service say nothing of the folder.
    let folder = desktop.page(PlaceId::Folder);
    assert!(!folder.facts.contains("fuse"), "{}", folder.facts);
    assert!(!folder.facts.contains("/run/user"), "{}", folder.facts);
    assert_eq!(folder.name, "Projects");
}

#[test]
fn a_page_says_what_holds_the_drive_back_and_what_cannot_be_verified() {
    let desktop = desktop();
    for (place, glyphs, tag) in [
        (PlaceId::Home, vec![Glyph::Plug, Glyph::Lock], None),
        (PlaceId::Steam, vec![Glyph::Plug], None),
        (PlaceId::SataSsd, vec![], None),
        (PlaceId::UsbSsd, vec![Glyph::Plug, Glyph::FileSystem], None),
        (PlaceId::Stick, vec![Glyph::Plug], None),
        (PlaceId::HardDisk, vec![], None),
        (
            PlaceId::FPool,
            vec![Glyph::Question],
            Some(PlaceTag::NotVerified),
        ),
        (
            PlaceId::FShare,
            vec![Glyph::Question],
            Some(PlaceTag::NotVerified),
        ),
        (
            PlaceId::Folder,
            vec![Glyph::Question, Glyph::Indirect],
            Some(PlaceTag::Indirect),
        ),
    ] {
        let page = desktop.page(place);
        let found: Vec<Glyph> = page.hints.iter().map(|hint| hint.glyph).collect();
        assert_eq!((found, page.tag), (glyphs, tag), "{}", place.id());
    }
    let hints = |place| -> Vec<String> {
        desktop
            .page(place)
            .hints
            .into_iter()
            .map(|hint| hint.text)
            .collect()
    };
    assert_eq!(
        hints(PlaceId::Steam),
        [
            "This drive supports PCIe 4.0, but its slot only offers PCIe 3.0. That limits it to about 3,900 MB/s."
        ]
    );
    assert_eq!(
        hints(PlaceId::Stick),
        ["Connected at 480 Mb/s (USB 2.0). That limits it to about 40 MB/s."]
    );
    assert_eq!(
        hints(PlaceId::UsbSsd)[0],
        "Connected at 5 Gb/s. This port supports 10 Gb/s."
    );
}

/// The estimate of a drive that was measured is one time; of another it is a range, by what is known.
#[test]
fn the_caption_says_how_long_the_test_takes_and_what_it_writes() {
    let known = desktop();
    let new = Computers::new(Computer::Desktop, History::Empty);
    for (computers, place, start) in [
        (&known, PlaceId::Home, "About 2 min · writes up to 12 GB "),
        (&known, PlaceId::Steam, "About 2 min · writes up to 12 GB "),
        (
            &new,
            PlaceId::Home,
            "Estimated 1–5 min from its connection · writes up to 12 GB ",
        ),
        (&new, PlaceId::FShare, "Estimated 1–5 min · writes up to "),
        // Its only quick test was stopped, which says too little.
        (
            &known,
            PlaceId::UsbSsd,
            "Estimated 2–8 min from its connection · writes up to 23 GB ",
        ),
    ] {
        let caption = computers.page(place).caption;
        assert!(caption.starts_with(start), "{}: {caption}", place.id());
        assert!(caption.ends_with("Your own files are not touched."));
    }
    // The stick gets a small file, and that is known after its first test.
    let amount = |computers: &Computers| {
        let caption = computers.page(PlaceId::Stick).caption;
        let (_, rest) = caption.split_once("writes up to ").expect("an amount");
        let (amount, _) = rest.split_once(" to a").expect("its end");
        amount.to_owned()
    };
    assert_ne!(amount(&known), amount(&new));
}

/// The row of the page and the dialog that it opens say the same, by the schedule of the test.
#[test]
fn block_sizes_say_what_they_take_before_they_start() {
    let known = desktop();
    let new = Computers::new(Computer::Desktop, History::Empty);
    for (computers, place, estimate) in [
        (&known, PlaceId::Home, "About 2 min, writes up to 8.5 GB"),
        (
            &new,
            PlaceId::Home,
            "Estimated 1–5 min from its connection, writes up to 8.5 GB",
        ),
        (
            &new,
            PlaceId::FShare,
            "Estimated 1–5 min, writes up to 8.5 GB",
        ),
    ] {
        let row = computers.page(place).block_sizes;
        assert_eq!(
            row.subtitle,
            format!("At which block size the drive reaches its full speed. {estimate}."),
            "{}",
            place.id()
        );
        assert!(row.can_start);
        let dialog = block_sizes_dialog(computers.ground(place)).expect("the dialog");
        let caption = estimate.replace(", writes", " · writes");
        assert_eq!(
            dialog.caption,
            format!("{caption} to a temporary file, removed afterwards.")
        );
        assert_eq!(
            (dialog.title.as_str(), dialog.can_start),
            ("Block Sizes", true)
        );
        assert_eq!(dialog.notes, []);
    }

    // The settings are those of the quick test.
    let ground = known.ground(PlaceId::Home);
    let short = Ground {
        settings: TestSettings {
            directions: Directions::ReadingOnly,
            file_size: FileSizeSetting::Fixed(FileSize::Mib64),
            ..TestSettings::default()
        },
        ..ground
    };
    assert_eq!(block_sizes_dialog(short), block_sizes_dialog(ground));

    // A warning blocks nothing, and another test does.
    let warned = block_sizes_dialog(Ground {
        warnings: &[Warning::BusyDrive, Warning::OnBattery],
        ..ground
    })
    .expect("the dialog");
    assert_eq!((warned.notes.len(), warned.can_start), (2, true));
    let busy = Ground {
        running: Some("KINGSTON"),
        ..ground
    };
    assert!(!PlaceView::of(busy).block_sizes.can_start);
    assert!(block_sizes_dialog(busy).is_some_and(|dialog| !dialog.can_start));

    // Where it does not fit there is no dialog, and the row has the reason.
    let full = Computers::new(Computer::None, History::Empty);
    let ground = full.ground(PlaceId::Laptop);
    let row = PlaceView::of(ground).block_sizes;
    assert!(row.subtitle.contains("600 MB free"), "{}", row.subtitle);
    assert!(!row.can_start);
    assert_eq!(block_sizes_dialog(ground), None);
}

#[test]
fn the_page_follows_the_settings() {
    let desktop = desktop();
    let page = |settings| {
        PlaceView::of(Ground {
            settings,
            ..desktop.ground(PlaceId::Home)
        })
    };
    let usual = TestSettings::default();
    assert_eq!(
        page(usual).body,
        "The quick test measures four ways of working, 5 times each."
    );
    let short = page(TestSettings {
        repeats: Rounds::new(1).expect("a number of rounds"),
        directions: Directions::ReadingOnly,
        ..usual
    });
    assert_eq!(
        short.body,
        "The quick test measures four ways of working, 1 time each, reading only."
    );
    assert_ne!(short.caption, page(usual).caption);
    // 4 GiB have room on the stick, but no quick test of nine rounds needs more than its file.
    let large = TestSettings {
        file_size: FileSizeSetting::Fixed(FileSize::Gib4),
        ..usual
    };
    assert!(page(large).can_start);
}

/// The entries of the desktop with the folder at `path` picked, and the one of that folder.
fn with_folder(path: &str) -> PlaceEntry {
    let root = Hardware::new(Computer::Desktop).root();
    let folder = machine::places::read_folder(&root, path);
    entries(&root, &Snapshot::read(&root, OWN_STORAGE), folder.value())
        .into_iter()
        .find(|entry| entry.key == PlaceKey::Folder)
        .expect("the folder")
}

/// There is one folder at a time, and what happened in the one before is not said of the next.
#[test]
fn a_folder_is_not_taken_for_the_one_before() {
    let first = with_folder(hardware::FOLDER);
    let second = with_folder("/run/media/alex/KINGSTON");
    assert_eq!(first.key, second.key);
    let refused = NotStarted::new(first.spot(), &StartError::PlaceUnknown, true);
    assert!(refused.in_entry(&first).is_some());
    assert_eq!(refused.in_entry(&second), None);

    // Another filesystem at the same path has another key, and its page has to say why nothing was tested.
    let stick = |entries: Vec<PlaceEntry>| {
        let mut entries = entries.into_iter();
        entries
            .find(|entry| PlaceId::Stick.is(entry))
            .expect("the stick")
    };
    let before = stick(entries_of(&Hardware::new(Computer::Desktop)));
    let mut now = before.clone();
    now.key = PlaceKey::Path(STICK.to_owned());
    let refused = NotStarted::new(before.spot(), &StartError::PlaceChanged, true);
    assert!(refused.in_entry(&before).is_some());
    assert!(refused.in_entry(&now).is_some());
    assert_eq!(refused.in_entry(&second), None, "the folder at its path");
    assert_eq!(refused.in_entry(&first), None);
}

/// What the new reading of a place contradicts is not said any more, and what it knows nothing of is.
#[test]
fn a_refusal_ends_with_what_it_was_about() {
    let spot = with_folder(hardware::FOLDER).spot();
    let outlives = |error| NotStarted::new(spot.clone(), &error, true).outlives_reading();
    assert!(!outlives(StartError::Refused(Refusal::NotEnoughSpace {
        free: 1,
        needed: 2
    })));
    assert!(!outlives(StartError::Refused(Refusal::NoCounters)));
    assert!(!outlives(StartError::PlaceUnknown));
    // The page shows what is there now, and not that nothing was tested.
    assert!(outlives(StartError::PlaceChanged));
    assert!(outlives(StartError::Refused(Refusal::FioMissing)));
    assert!(outlives(StartError::Locked(AcquireError::AlreadyRunning)));
}

/// A drive without a serial number is not told from another of its model, so its places have their own
/// results only, and the page says so.
#[test]
fn a_drive_without_a_serial_number_has_results_by_place() {
    let mut machine = Machine::new();
    machine.disk(&Disk {
        model: "Nameless",
        serial: "",
        bytes: 500_000_000_000,
        connection: Connection::Sata,
        partitions: 2,
        from_windows: false,
    });
    for number in 1..=2 {
        machine.mount(&volume(
            &format!("/mnt/{number}"),
            On::Partition {
                disk: 0,
                number,
                is_encrypted: false,
            },
        ));
    }
    let entries = entries(
        &machine.root(),
        &Snapshot::read(&machine.root(), OWN_STORAGE),
        None,
    );
    let directory = tempfile::tempdir().expect("a directory");
    let paths = Paths {
        data: directory.path().join("data"),
        state: directory.path().join("state"),
        own_storage: OWN_STORAGE.into(),
    };
    let lock = ActiveRun::acquire(&paths.data).expect("the lock");
    let key = identity_key(&paths.data, &lock).expect("the key");
    let place = |point: &str| {
        entries
            .iter()
            .find(|entry| {
                entry
                    .place
                    .as_ref()
                    .is_some_and(|place| place.path == point)
            })
            .expect("the place")
    };
    // Five in the first place and one in the second.
    for number in 0..6 {
        let entry = place(if number < 5 { "/mnt/1" } else { "/mnt/2" });
        let mut run = run_of(PlaceId::SataSsd, usual_test(), Evidence::Counted).expect("a run");
        run.finish();
        let info = info_of(entry, &key, number, NOW_MS, usual_test()).expect("its record");
        record(&paths.runs(), &info, run).expect("it is written");
    }
    let history = Past::first(&paths, NOW_MS);
    let earlier = |point| {
        PlaceView::of(Ground {
            entry: place(point),
            entries: &entries,
            history: &history,
            settings: TestSettings::default(),
            warnings: &[],
            running: None,
            not_started: None,
            is_flatpak: false,
        })
        .earlier
        .expect("results")
    };
    let first = earlier("/mnt/1");
    assert_eq!(first.description, "In this place · no baseline for 1 yet");
    assert_eq!(first.more.as_deref(), Some("All 5 Results in This Place"));
    let second = earlier("/mnt/2");
    assert_eq!(second.description, "In this place · no baseline for 2 yet");
    assert_eq!((second.rows.len(), second.more), (1, None));
}

/// The settings are the way out of what they prevent, so the menu that has them is closed only by a test.
#[test]
fn the_menu_of_the_page_is_there_until_a_test_runs() {
    let full = Computers::new(Computer::None, History::Empty);
    let page = full.page(PlaceId::Laptop);
    assert!(!page.can_start && !page.is_testing);
    let page = PlaceView::of(Ground {
        running: Some("Home"),
        ..full.ground(PlaceId::Laptop)
    });
    assert!(page.is_testing);
}

/// Settings that ask for too much are refused before the start, with the sentence of the runner.
#[test]
fn a_page_says_why_a_test_cannot_start() {
    let laptop = Computers::new(Computer::None, History::Empty);
    let ground = laptop.ground(PlaceId::Laptop);
    let page = PlaceView::of(ground);
    assert!(!page.can_start);
    assert_eq!(page.caption, "");
    let refusal = page.refusal.expect("a reason");
    assert!(refusal.contains("600 MB free"), "{refusal}");

    // What the runner refused at the start stays until the next one, each with a sentence of its own.
    let desktop = desktop();
    let refusals = [
        Refusal::ReadOnly,
        Refusal::NoAccess,
        Refusal::FioMissing,
        Refusal::FioTooOld(OLDEST_FIO),
        Refusal::NotEnoughSpace { free: 1, needed: 2 },
        Refusal::FileTooLarge { largest: 1 << 32 },
        Refusal::FileFilledWithZeros,
        Refusal::LimitTooSmall { needed: 1 << 30 },
    ]
    .map(StartError::Refused);
    let others = [
        StartError::Fio(VersionError::Io(std::io::Error::other("no permission"))),
        StartError::Locked(AcquireError::Io {
            path: "/data".into(),
            source: std::io::Error::other("no locks"),
        }),
        StartError::Locked(AcquireError::AlreadyRunning),
        StartError::Locked(AcquireError::PreviousEnding),
        StartError::Locked(AcquireError::Saving),
        StartError::PlaceUnknown,
        StartError::PlaceChanged,
        StartError::Files(std::io::Error::other("no room")),
    ];
    let mut said = std::collections::BTreeSet::new();
    for error in refusals.iter().chain(&others) {
        let why = run::not_started(error, true);
        let page = PlaceView::of(Ground {
            not_started: Some(&why),
            ..desktop.ground(PlaceId::Home)
        });
        assert_eq!(page.refusal, Some(why.clone()));
        assert!(page.can_start, "it can be tried again");
        assert!(said.insert(why), "{error:?}");
    }
}

#[test]
fn every_warning_has_its_sentence_until_a_test_runs() {
    let laptop = Computers::new(Computer::Laptop, History::Seeded);
    let warnings = [
        Warning::BusyDrive,
        Warning::BusyProcessor,
        Warning::OnBattery,
        Warning::PowerSaver,
    ];
    let ground = Ground {
        warnings: &warnings,
        ..laptop.ground(PlaceId::Laptop)
    };
    let page = PlaceView::of(ground);
    let mut sentences: Vec<&str> = page
        .warnings
        .iter()
        .map(|note| note.text.as_str())
        .collect();
    sentences.dedup();
    assert_eq!(sentences.len(), warnings.len());
    assert!(page.can_start, "a warning blocks nothing");

    let page = PlaceView::of(Ground {
        running: Some("KINGSTON"),
        ..ground
    });
    assert_eq!(
        page.caption,
        "Another test is running, on KINGSTON. One test runs at a time."
    );
    assert_eq!(page.warnings, []);
    assert!(!page.can_start);
}

#[test]
fn the_earlier_results_are_those_of_the_drive_in_all_its_places() {
    let desktop = desktop();
    let page = desktop.page(PlaceId::Home);
    let earlier = page.earlier.expect("results");
    assert_eq!(earlier.description, "On this drive, in all its places");
    let rows: Vec<(&str, &str)> = earlier
        .rows
        .iter()
        .map(|row| (row.title.as_str(), row.subtitle.as_str()))
        .collect();
    let [first, second, third, fourth] = rows.as_slice() else {
        panic!("{rows:?}");
    };
    assert!(first.0.starts_with("Quick test · 22 Aug 2026"), "{first:?}");
    assert!(first.1.ends_with("MB/s · on Steam"), "{first:?}");
    assert!(second.0.starts_with("Block sizes · "), "{second:?}");
    assert!(second.1.starts_with("Full speed from "), "{second:?}");
    assert!(
        third
            .1
            .ends_with(" · on Home · “After the firmware update”"),
        "{third:?}"
    );
    assert!(fourth.0.starts_with("Sustained write · "), "{fourth:?}");
    assert_eq!(earlier.more.as_deref(), Some("All 6 Results of This Drive"));
    // Its baselines are of another place.
    let steam = desktop.page(PlaceId::Steam).earlier.expect("results");
    assert_eq!(
        steam.description,
        "On this drive, in all its places · no baseline for Steam yet"
    );

    // A drive with one place does not name it, and four results are all there are.
    let page = desktop.page(PlaceId::HardDisk);
    let earlier = page.earlier.expect("results");
    assert_eq!(earlier.description, "On this drive");
    assert_eq!((earlier.rows.len(), earlier.more), (3, None));
    assert!(!earlier.rows[0].subtitle.contains(" on "));
}

/// A result finds its place by the filesystem and by the folder of it: the subvolumes of one Btrfs share the first.
#[test]
fn a_result_finds_its_own_folder_and_no_other() {
    let desktop = desktop();
    let runs = desktop.history.runs();
    let run = runs
        .iter()
        .find(|past| past.place == "Steam")
        .map(|past| (*past.run).clone())
        .expect("a result");
    let steam = run.place_now(&desktop.entries).expect("its place").clone();
    assert_eq!(steam.name, "Steam");
    // The same filesystem, mounted at `path` from its folder `root`.
    let mounted = |path: &str, root: &str| {
        let mut entry = steam.clone();
        let place = entry.place.as_mut().expect("its place");
        place.path = path.to_owned();
        let Reading::Value(mount) = &mut place.mount else {
            panic!("it is mounted");
        };
        mount.mount_point = path.to_owned();
        mount.root = root.to_owned();
        entry
    };
    let path_of = |run: &PastRun, entries: &[PlaceEntry]| {
        let entry = run.place_now(entries)?;
        Some(entry.place.as_ref()?.path.clone())
    };
    let here = steam.place.as_ref().expect("its place").path.clone();
    let elsewhere = mounted("/media/again", "/");
    let games = mounted("/media/games", "/@games");
    // It was mounted again somewhere else, and another folder of it is no match, alone or beside others.
    for (entries, expected) in [
        (vec![elsewhere.clone()], Some("/media/again")),
        (vec![games.clone()], None),
        (vec![games.clone(), elsewhere.clone()], Some("/media/again")),
        (vec![elsewhere.clone(), steam.clone()], Some(&*here)),
        (vec![mounted(&here, "/@games")], None),
        (vec![], None),
    ] {
        assert_eq!(path_of(&run, &entries).as_deref(), expected, "{entries:?}");
    }
    // A folder below the mount point is another one than all of it.
    let mut below = elsewhere.clone();
    below.place.as_mut().expect("its place").path = "/media/again/below".to_owned();
    assert_eq!(path_of(&run, &[below]), None);
    // An older record does not know its folder: only the same path is certain enough.
    let mut old = run;
    old.place.folder = None;
    assert_eq!(path_of(&old, &[elsewhere]), None);
    assert_eq!(
        path_of(&old, std::slice::from_ref(&steam)).as_deref(),
        Some(&*here)
    );
}

#[test]
fn a_drive_without_results_of_its_own_is_introduced() {
    let introduction = "Podokes measures how fast this drive";
    let other = Computers::new(Computer::Desktop, History::WithoutPlace(PlaceId::Steam));
    let page = other.page(PlaceId::Steam);
    assert!(!page.body.starts_with(introduction));
    assert_eq!(
        page.earlier.expect("those of Home").description,
        "Measured in Home, another place on this drive. They are not a reference for Steam, which has no results of its own yet."
    );

    let new = Computers::new(Computer::Desktop, History::WithoutDrive(PlaceId::Steam));
    for place in [PlaceId::Steam, PlaceId::Home] {
        let page = new.page(place);
        assert!(page.body.starts_with(introduction), "{}", place.id());
        assert_eq!(page.earlier, None, "{}", place.id());
    }
    assert!(new.page(PlaceId::Stick).earlier.is_some());
}

#[test]
fn a_result_is_marked_with_what_is_special_about_it() {
    let desktop = desktop();
    let tags = |place| -> Vec<Vec<Tag>> {
        let earlier = desktop.page(place).earlier.expect("results");
        earlier.rows.into_iter().map(|row| row.tags).collect()
    };
    assert_eq!(tags(PlaceId::UsbSsd), [vec![Tag::Stopped]]);
    assert_eq!(tags(PlaceId::Folder), [vec![Tag::Indirect]]);
    assert_eq!(tags(PlaceId::FPool), [Vec::new()]);

    // The first run of the desktop is one of Home that has no end, and the third a damaged one.
    let damaged = Computers::new(Computer::Desktop, History::Damaged);
    let earlier = damaged.page(PlaceId::Home).earlier.expect("results");
    let died = earlier
        .rows
        .iter()
        .find(|row| row.tags == [Tag::Failed])
        .expect("the one that died");
    assert!(
        died.subtitle.starts_with("Podokes Was Closed"),
        "{}",
        died.subtitle
    );
    assert!(earlier.rows.iter().any(|row| row.tags == [Tag::Damaged]));
}

#[test]
fn a_time_of_today_is_said_without_its_day() {
    let hour = 3_600_000;
    let said = crate::words::place::when(NOW_MS, NOW_MS);
    assert!(said.starts_with("Today, "), "{said}");
    let said = crate::words::place::when(NOW_MS - 48 * hour, NOW_MS);
    assert!(said.starts_with("18 Dec 2026, "), "{said}");
}
