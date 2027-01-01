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

use bench::{
    analysis::Summary,
    event::{Failure, How, Leftover},
    record::{Runs, Status},
    state::{Direction, Phase, RunState},
    test::{FileSize, Kind, Quick, Test, Workload},
    verify::{Trust, Unverified},
};
use gtk::prelude::*;
use machine::{Root, Snapshot};

use std::{cell::RefCell, rc::Rc, time::Duration};

use super::{
    controls::Controls,
    hardware::{Hardware, Usb},
    player::Player,
    scene::{Grid, History, Manner, RunScene},
    script::{AS_USUAL, Evidence},
    seed::{Ground, Seeder, seed},
    stage::{begin, run_of, sustained_write, usual_test},
    *,
};
use crate::{
    paths::Paths,
    place_entry::{Blocked, PlaceEntry, PlaceKey, entries},
    places_worker::{PlacesWorker, Timing},
    test_machine::abandon,
    words::places::model,
};

fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

fn asked(line: &str) -> Result<Args, Refusal> {
    session(&words(line), true, Some(OsStr::new("memory")))
        .expect("the demo is asked for")
        .map(|session| session.args())
}

#[test]
fn every_computer_place_and_state_can_be_asked_for() {
    assert_eq!(asked("demo").expect("a demo"), Args::default());
    for computer in Computer::ALL {
        let args = asked(&format!("demo --machine {}", computer.id())).expect("a demo");
        assert_eq!(args.target.computer, computer);
    }
    for place in PlaceId::ALL {
        let args = asked(&format!("demo --place {}", place.id())).expect("a demo");
        assert_eq!(args.target, Target::place(place));
    }
    for state in State::ALL {
        let args = asked(&format!("demo --place b --state {}", state.id())).expect("a demo");
        assert_eq!(
            (args.state, args.target.place),
            (Some(state), Some(PlaceId::SataSsd))
        );
    }
}

#[test]
fn a_demo_that_is_not_understood_or_not_allowed_is_refused() {
    let memory = Some(OsStr::new("memory"));
    assert!(session(&words("run quick"), true, memory).is_none());
    assert!(session(&[], true, memory).is_none());
    for (line, is_devel, backend) in [
        ("demo", false, memory),
        ("demo", true, None),
        ("demo", true, Some(OsStr::new("dconf"))),
        ("demo --state lost", true, memory),
        ("demo --state", true, memory),
        ("demo --place 7", true, memory),
        ("demo --machine toaster", true, memory),
        ("demo --speed 9", true, memory),
        ("demo --capture", true, memory),
        ("demo --never-ready", true, memory),
        ("demo --store", true, memory),
        ("demo --store-dark", true, memory),
        ("demo --capture --store", true, memory),
        ("demo --capture --never-ready", true, memory),
        ("demo --capture /nowhere --place d", true, memory),
        ("demo --capture /proc/nowhere", true, memory),
        ("demo --capture /proc/nowhere", true, None),
        ("demo --list-shots", false, memory),
    ] {
        assert!(
            session(&words(line), is_devel, backend).is_some_and(|session| session.is_err()),
            "{line}"
        );
    }
}

#[test]
fn a_capture_makes_its_folder_and_starts_as_no_state_was_asked_for() {
    let root = tempfile::tempdir().expect("a directory");
    let folder = root.path().join("some/pictures");
    let capture = |more: &str| {
        session(
            &words(&format!("demo --capture {}{more}", folder.display())),
            true,
            Some(OsStr::new("memory")),
        )
        .expect("the demo is asked for")
        .expect("a demo")
        .capture()
        .cloned()
        .expect("a capture")
    };
    assert_eq!(
        capture(""),
        Capture {
            directory: folder.clone(),
            set: ShotSet::Review,
            has_never_ready: false
        }
    );
    assert_eq!(
        capture(" --store"),
        Capture {
            directory: folder.clone(),
            set: ShotSet::Store(Style::Light),
            has_never_ready: false
        }
    );
    assert_eq!(capture(" --store-dark").set, ShotSet::Store(Style::Dark));
    assert!(folder.is_dir());
    assert!(capture(" --never-ready").has_never_ready);

    assert!(list_shots(&words("demo --list-shots"), true).is_some());
    assert!(list_shots(&words("demo --list-shots"), false).is_none());
    assert!(list_shots(&words("demo"), true).is_none());
    let store = list_shots(&words("demo --list-shots --store"), true).expect("a list");
    assert!(store.starts_with("quick-test.png\n"), "{store}");
    assert_eq!(
        list_shots(&words("demo --list-shots --store-dark"), true),
        Some(store)
    );
    assert!(list_shots(&words("demo --list-shots --stores"), true).is_none());
}

fn entries_of(hardware: &Hardware) -> Vec<PlaceEntry> {
    let root = hardware.root();
    let folder = machine::places::read_folder(&root, hardware::FOLDER);
    entries(&root, &Snapshot::read(&root, OWN_STORAGE), folder.value())
}

#[test]
fn every_place_is_one_entry_of_its_computer() {
    for computer in [Computer::Desktop, Computer::Laptop] {
        let entries = entries_of(&Hardware::new(computer));
        let places = PlaceId::ALL
            .into_iter()
            .filter(|place| place.computer() == computer || *place == PlaceId::Folder);
        let mut count = 0;
        for place in places {
            // "Home" of the desktop and of the laptop are the same place of two computers.
            let found: Vec<_> = entries.iter().filter(|entry| place.is(entry)).collect();
            let [entry] = found.as_slice() else {
                panic!("{} is {} entries", place.id(), found.len());
            };
            assert_eq!(entry.can_be_tested(), place.is_testable(), "{}", place.id());
            assert_eq!(entry.name, place.name(), "{}", place.id());
            assert_eq!(model(&entry.storage), place.model(), "{}", place.id());
            count += 1;
        }
        assert_eq!(count, entries.len(), "{}", computer.id());
    }
    let why: Vec<Blocked> = entries_of(&Hardware::new(Computer::None))
        .iter()
        .filter(|entry| entry.key != PlaceKey::Folder)
        .map(|entry| entry.blocked.expect("nothing can be tested"))
        .collect();
    assert!(
        matches!(
            why.as_slice(),
            [Blocked::Full { .. }, Blocked::NotOpened, Blocked::ReadOnly]
        ),
        "{why:?}"
    );
}

#[test]
fn a_drive_that_is_unplugged_leaves_the_others_as_they_are() {
    let all = Hardware::new(Computer::Desktop);
    let keys = |hardware: &Hardware| -> Vec<PlaceKey> {
        entries_of(hardware)
            .into_iter()
            .map(|entry| entry.key)
            .collect()
    };
    for usb in Usb::ALL {
        let mut without = all.clone();
        without.plugged_in.remove(&usb);
        let gone: Vec<_> = entries_of(&all)
            .into_iter()
            .filter(|entry| {
                PlaceId::ALL
                    .iter()
                    .any(|place| place.usb() == Some(usb) && place.is(entry))
            })
            .map(|entry| entry.key)
            .collect();
        assert_eq!(gone.len(), 1);
        let left: Vec<_> = keys(&all)
            .into_iter()
            .filter(|key| !gone.contains(key))
            .collect();
        assert_eq!(keys(&without), left);
    }
    let restart = Hardware {
        needs_restart: true,
        ..all
    };
    assert!(
        entries_of(&restart)
            .iter()
            .all(|entry| !PlaceId::Stick.is(entry))
    );
}

fn quick() -> Test {
    Test {
        kind: Kind::Quick(Quick::default()),
        limit: None,
    }
}

fn run(place: PlaceId, test: Test, evidence: Evidence) -> Player {
    Ground::of(&Hardware::with(place).root())
        .run(place, test, evidence, AS_USUAL)
        .unwrap_or_else(|| panic!("a test can run in {}", place.id()))
}

fn finished(place: PlaceId, evidence: Evidence) -> RunState {
    let mut run = run(place, quick(), evidence);
    run.finish();
    run.state().clone()
}

fn value(state: &RunState, workload: Workload, direction: Direction) -> (Summary, Trust, bool) {
    let results = state.results();
    let value = results
        .values
        .iter()
        .find(|value| value.id.shape == workload.shape() && value.id.direction == direction)
        .expect("the value was measured");
    (value.summary, value.trust, value.limited_by_processor)
}

#[test]
fn every_drive_has_a_quick_test_with_its_values() {
    for place in PlaceId::ALL.into_iter().filter(|place| place.is_testable()) {
        let state = finished(place, Evidence::Counted);
        let end = state.end.as_ref().expect("an end");
        assert_eq!(
            (&end.how, state.leftover),
            (&How::Finished, Some(Leftover::None))
        );
        assert_eq!(end.written.bytes, state.written, "{}", place.id());
        // On Btrfs, writing is measured to normal files too.
        let count = if place == PlaceId::UsbSsd { 12 } else { 8 };
        assert_eq!(state.values.len(), count, "{}", place.id());
        assert!(state.values.iter().all(|value| value.repeats.len() == 5));
        let size = if place == PlaceId::Stick {
            FileSize::Mib256
        } else {
            FileSize::Gib1
        };
        assert_eq!(state.file_size, Some(size), "{}", place.id());
        let trust = match place {
            PlaceId::FPool | PlaceId::FShare | PlaceId::Folder => {
                Trust::NotVerified(Unverified::NoDrive)
            }
            PlaceId::Scratch => panic!("it is in no state but its own"),
            PlaceId::Home
            | PlaceId::Steam
            | PlaceId::SataSsd
            | PlaceId::UsbSsd
            | PlaceId::Stick
            | PlaceId::HardDisk
            | PlaceId::Laptop
            | PlaceId::GFull
            | PlaceId::GReadOnly
            | PlaceId::GNotMounted
            | PlaceId::GNoAccess => Trust::Verified,
        };
        assert!(
            state
                .values
                .iter()
                .all(|value| value.trust() == Some(trust)),
            "{}",
            place.id()
        );
    }
    let fast = finished(PlaceId::Home, Evidence::Counted);
    let (reading, _, _) = value(&fast, Workload::LargeMany, Direction::Reading);
    assert_eq!(reading.median, 3_325_000_000);
    assert!(
        value(&fast, Workload::SmallMany, Direction::Reading).2,
        "the processor"
    );
    let sata = finished(PlaceId::SataSsd, Evidence::Counted);
    assert!(
        value(&sata, Workload::LargeOne, Direction::Writing)
            .0
            .varied_a_lot()
    );
}

/// The drive of its one state is there for that state alone, with the highest value of the demo.
#[test]
fn the_very_fast_drive_is_in_its_own_state_only() {
    let scratch = |hardware: &Hardware| {
        entries_of(hardware)
            .into_iter()
            .filter(|entry| PlaceId::of(entry) == Some(PlaceId::Scratch))
            .collect::<Vec<_>>()
    };
    assert_eq!(scratch(&Hardware::new(Computer::Desktop)), []);
    let found = scratch(&Hardware::with(PlaceId::Scratch));
    let [entry] = found.as_slice() else {
        panic!("it is {} entries", found.len());
    };
    assert!(entry.can_be_tested());
    assert_eq!(entry.name, PlaceId::Scratch.name());
    assert_eq!(model(&entry.storage), PlaceId::Scratch.model());
    for state in State::ALL {
        for place in PlaceId::ALL.into_iter().chain([PlaceId::Scratch]) {
            let shown = state.target(Target::place(place)).place;
            let is_its_own = state == State::Grid(Grid::Fast);
            assert_eq!(
                shown == Some(PlaceId::Scratch),
                is_its_own,
                "{}",
                state.id()
            );
        }
    }
    let target = Target::place(PlaceId::Scratch);
    assert_eq!(State::fitting(target), State::Grid(Grid::Fast));
    let state = finished(PlaceId::Scratch, Evidence::Counted);
    let (reading, trust, _) = value(&state, Workload::LargeMany, Direction::Reading);
    assert_eq!((reading.median, trust), (14_722_000_000, Trust::Verified));
}

/// The grid is shown with every mark, and against a baseline that was faster.
#[test]
fn a_run_goes_as_its_state_says() {
    let ended = |manner| {
        let ground = Ground::of(&Hardware::with(PlaceId::Home).root());
        let run = ground.run_like(manner, PlaceId::Home, quick(), Evidence::Counted);
        let mut run = run.expect("a run");
        run.finish();
        run.state().clone()
    };
    let marked = ended(Manner::Marked);
    for value in &marked.values {
        let is_small_write = value.id.direction == Direction::Writing
            && [Workload::SmallMany, Workload::SmallOne]
                .map(Workload::shape)
                .contains(&value.id.shape);
        assert_eq!(value.has_other_activity(), is_small_write, "{:?}", value.id);
    }
    let (writing, ..) = value(&marked, Workload::LargeOne, Direction::Writing);
    assert!(writing.varied_a_lot());
    let (usual, slower) = (ended(Manner::Usual), ended(Manner::SlowerThanBaseline));
    for workload in Workload::ALL {
        for direction in [Direction::Reading, Direction::Writing] {
            let median = |state| value(state, workload, direction).0.median;
            let is_large = matches!(workload, Workload::LargeMany | Workload::LargeOne);
            let is_slower = is_large && direction == Direction::Writing;
            assert_eq!(median(&slower) < median(&usual), is_slower, "{workload:?}");
        }
    }
}

#[test]
fn what_the_drive_does_not_count_is_not_from_it() {
    let state = finished(PlaceId::Home, Evidence::SmallReadsFromMemory);
    for (workload, direction, trust) in [
        (Workload::SmallOne, Direction::Reading, Trust::NotFromDrive),
        (Workload::SmallOne, Direction::Writing, Trust::Verified),
        (Workload::LargeOne, Direction::Reading, Trust::Verified),
    ] {
        assert_eq!(value(&state, workload, direction).1, trust, "{workload:?}");
    }
    let shared = finished(PlaceId::Home, Evidence::Shared);
    assert!(
        shared
            .values
            .iter()
            .all(bench::state::Value::has_other_activity)
    );
}

/// Every state with a run stands where it says, and a run that goes on can still be stopped or fail.
#[test]
fn every_scripted_run_can_be_shown() {
    for state in State::ALL {
        let scene = state.scene(Target::default());
        let (Some(run_scene), Some(place)) = (scene.run, scene.target.place) else {
            continue;
        };
        let mut player = run(place, scene.test, Evidence::Counted);
        begin(&run_scene, &mut player);
        let shown = player.state();
        let how = shown.end.as_ref().map(|end| end.how.clone());
        let phase = match &run_scene {
            RunScene::WritingFile => {
                let step = shown.step.expect("a step").step;
                assert!(
                    step.round == 3
                        && matches!(step.action, bench::schedule::Action::WriteFile { .. })
                );
                Phase::Working
            }
            RunScene::Running(_) | RunScene::Closing => Phase::Working,
            RunScene::Stopping => Phase::Stopping,
            RunScene::NotStarted => Phase::Starting,
            RunScene::Finished => {
                assert_eq!(how, Some(How::Finished));
                Phase::Over
            }
            RunScene::Stopped | RunScene::StoppedAt(_) => {
                assert_eq!(how, Some(How::Stopped));
                assert!(shown.has_values());
                Phase::Over
            }
            RunScene::Failed(failure, _) => {
                assert_eq!(how, Some(How::Failed(failure.clone())));
                Phase::Over
            }
        };
        assert_eq!(shown.phase, phase, "{}", state.id());
        if player.is_over() {
            continue;
        }
        let mut failing = player.clone();
        failing.fail(Failure::Full);
        player.stop();
        for ending in [&mut player, &mut failing] {
            ending.finish();
            assert!(ending.is_over(), "{}", state.id());
        }
    }
}

/// The table of the roadmap: a state that needs another place goes there, and stays there.
#[test]
fn a_state_goes_to_the_place_it_needs() {
    let target = |state: State, place| state.target(Target::place(place)).place;
    assert_eq!(target(State::Gone, PlaceId::Home), Some(PlaceId::Stick));
    assert_eq!(
        target(State::Gone, PlaceId::HardDisk),
        Some(PlaceId::HardDisk)
    );
    assert_eq!(
        target(State::NoBaseline, PlaceId::Home),
        Some(PlaceId::SataSsd)
    );
    assert_eq!(target(State::Running, PlaceId::GFull), Some(PlaceId::Home));
    assert_eq!(
        target(State::Untestable, PlaceId::Home),
        Some(PlaceId::GFull)
    );
    assert_eq!(target(State::None, PlaceId::Home), None);
    for state in State::ALL {
        for asked in Computer::ALL
            .map(Target::computer)
            .into_iter()
            .chain(PlaceId::ALL.map(Target::place))
        {
            let target = state.target(asked);
            assert_eq!(state.target(target), target, "{}", state.id());
        }
    }
}

/// The files below `directory` with their contents.
fn files(directory: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut directories = vec![directory.to_owned()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(&directory).expect("a directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                directories.push(path);
            } else {
                files.push((path.clone(), std::fs::read(&path).expect("a file")));
            }
        }
    }
    files.sort();
    files
}

/// The states of the demo can be put up faster than their histories are made: the last one is the one there is.
#[test]
fn the_history_is_that_of_the_last_state() {
    let session = session(&words("demo"), true, Some(OsStr::new("memory")))
        .expect("the demo is asked for")
        .expect("a demo");
    let paths = session.paths();
    let seeder = Seeder::default();
    let count = || Runs::new(&paths.data).list().expect("the records").len();
    std::thread::scope(|scope| {
        for (number, computer) in [
            (1, Computer::Laptop),
            (2, Computer::Desktop),
            (3, Computer::Laptop),
            (4, Computer::Desktop),
        ] {
            let (seeder, paths) = (&seeder, &paths);
            scope.spawn(move || seeder.seed(paths, number, computer, History::Seeded));
        }
    });
    assert_eq!(count(), 17);
    // One that comes too late.
    seeder
        .seed(&paths, 3, Computer::Laptop, History::Seeded)
        .expect("nothing to do");
    assert_eq!(count(), 17);
    seeder.end();
    seeder
        .seed(&paths, 5, Computer::Laptop, History::Seeded)
        .expect("nothing to do");
    assert_eq!(count(), 17);

    session.remove();
    assert!(!session.directory.exists());
}

#[test]
fn the_history_is_seeded_as_it_is_asked_for() {
    let session = session(&words("demo"), true, Some(OsStr::new("memory")))
        .expect("the demo is asked for")
        .expect("a demo");
    let paths = session.paths();
    let count = |computer, history| {
        seed(&paths, computer, history).expect("the records are written");
        let entries = Runs::new(&paths.data)
            .list()
            .expect("the records are listed");
        let loaded: Vec<_> = entries
            .iter()
            .map(|entry| entry.loaded.as_ref().expect("the record loads"))
            .collect();
        (
            loaded.len(),
            loaded.iter().filter(|run| run.is_damaged).count(),
            loaded
                .iter()
                .filter(|run| run.status == Status::Died)
                .count(),
        )
    };
    assert_eq!(count(Computer::Desktop, History::Seeded), (17, 0, 0));
    assert_eq!(count(Computer::Desktop, History::Empty), (0, 0, 0));
    assert_eq!(count(Computer::Laptop, History::Seeded), (5, 0, 0));
    assert_eq!(
        count(Computer::Desktop, History::WithoutDrive(PlaceId::Home)),
        (10, 0, 0)
    );
    assert_eq!(
        count(Computer::Desktop, History::WithoutPlace(PlaceId::Steam)),
        (15, 0, 0)
    );
    assert_eq!(count(Computer::Desktop, History::Damaged), (17, 1, 1));
}

/// What the test below runs in a process of its own, whose user directories are planted ones.
#[test]
#[ignore = "started by the_demo_leaves_the_data_of_the_application_alone"]
fn a_demo_beside_planted_data() {
    let session = session(&words("demo"), true, Some(OsStr::new("memory")))
        .expect("the demo is asked for")
        .expect("a demo");
    let root = session.directory.clone();
    let paths = Paths {
        // The folder that the recovery removes is a real one.
        own_storage: session.paths().data,
        ..session.paths()
    };
    seed(&paths, Computer::Desktop, History::Damaged).expect("a history");
    let left = abandon(&paths);
    let (worker, seen) = PlacesWorker::start(
        Box::new(|| Root::live("/")),
        paths,
        Timing {
            quiet: Duration::from_millis(20),
            settle: Duration::from_millis(40),
        },
    )
    .expect("a thread");
    let first = seen.recv_blocking().expect("the first look");
    assert_eq!(first.removed.len(), 1);
    assert!(!left.exists());
    drop((worker, seen, session));
    assert!(!root.exists());
}

/// The files of the development build are planted where a process finds those of its user: a history, and
/// the folder of an interrupted test with its list, which the recovery would remove. The demo seeds and
/// recovers beside them, and they stay byte for byte.
#[test]
fn the_demo_leaves_the_data_of_the_application_alone() {
    let user = TempDir::new().expect("a temporary directory");
    let live = Paths::live();
    let name = live.data.file_name().expect("a name");
    let planted = Paths {
        data: user.path().join("data").join(name),
        state: user.path().join("state").join(name),
        own_storage: user.path().join("data").join(name),
    };
    std::fs::create_dir_all(&planted.data).expect("a directory");
    std::fs::create_dir_all(&planted.state).expect("a directory");
    seed(&planted, Computer::Laptop, History::Seeded).expect("a history");
    let left = abandon(&planted);
    let before = files(user.path());
    assert!(before.len() > 20 && left.exists());

    let output = std::process::Command::new(std::env::current_exe().expect("this program"))
        .args([
            "--ignored",
            "--exact",
            "demo::tests::a_demo_beside_planted_data",
        ])
        .env("XDG_DATA_HOME", user.path().join("data"))
        .env("XDG_STATE_HOME", user.path().join("state"))
        .output()
        .expect("the process of the demo");
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(files(user.path()), before);
}

/// The items of the menu change the properties, and each change is told, also of a state that is chosen
/// again.
#[test]
fn every_control_is_told_when_its_item_is_chosen() {
    let controls = Controls::new(Args::default());
    assert_eq!(controls.state_value(), State::Ready);
    let group = gio::SimpleActionGroup::new();
    for action in controls.actions() {
        group.add_action(&action);
    }
    let told = Rc::new(RefCell::new(Vec::new()));
    controls.connect_notify_local(None, {
        let told = Rc::clone(&told);
        move |_, property| told.borrow_mut().push(property.name().to_owned())
    });
    for (action, target) in [
        ("place", Some("d".to_variant())),
        ("state", Some("loading".to_variant())),
        ("state", Some("loading".to_variant())),
        ("style", Some("dark".to_variant())),
        ("speed", Some(60_u32.to_variant())),
        ("narrow", None),
        ("right-to-left", None),
        ("large-text", None),
        ("plugged-c", None),
        ("plugged-d", None),
        ("plugged-e", None),
        ("plugged-g", None),
        ("needs-restart", None),
        ("shared", None),
        ("battery", None),
        ("memory", None),
    ] {
        group.activate_action(&format!("demo-{action}"), target.as_ref());
        assert_eq!(*told.borrow(), [action], "{action}");
        told.borrow_mut().clear();
    }
    assert_eq!(controls.target(), Target::place(PlaceId::Stick));
    assert_eq!(controls.state_value(), State::Loading);
    assert!(controls.narrow() && !controls.plugged_c() && controls.speed() == 60);
}

/// Without a state, and after another one, every computer and place is shown.
#[test]
fn every_computer_and_place_has_a_state_of_its_own() {
    for asked in Computer::ALL
        .map(Target::computer)
        .into_iter()
        .chain(PlaceId::ALL.map(Target::place))
    {
        let args = Args {
            state: None,
            target: asked,
        };
        assert_eq!(args.state().scene(asked).target, asked, "{asked:?}");
        for state in State::ALL {
            assert_eq!(state.on(asked).scene(asked).target, asked, "{asked:?}");
        }
    }
    let stick = Target::place(PlaceId::Stick);
    assert_eq!(State::Running.on(stick), State::Running);
    assert_eq!(State::Plugged.on(stick), State::Ready);
}

#[test]
fn a_run_goes_on_in_other_conditions_or_fails_with_its_drive() {
    let mut player = run_of(PlaceId::Stick, usual_test(), Evidence::Counted).expect("a run");
    player.go_to(50);
    let before = player.state().clone();
    let mut unplugged = player.clone();
    let other = run_of(PlaceId::Stick, usual_test(), Evidence::Shared).expect("a run");
    player.go_on_as(other);
    assert_eq!(*player.state(), before);
    player.finish();
    let is_shared: Vec<bool> = player
        .state()
        .values
        .iter()
        .flat_map(|value| &value.repeats)
        .map(|repeat| repeat.check.other_activity)
        .collect();
    assert!(is_shared.contains(&true) && is_shared.contains(&false));

    let mut hardware = Hardware::new(Computer::Desktop);
    assert!(!hardware.lacks(PlaceId::Stick));
    hardware.plugged_in.remove(&Usb::Stick);
    assert!(hardware.lacks(PlaceId::Stick) && !hardware.lacks(PlaceId::Home));
    unplugged.fail(Failure::Unplugged);
    unplugged.finish();
    let state = unplugged.state();
    let end = state.end.as_ref().expect("an end");
    assert_eq!(end.how, How::Failed(Failure::Unplugged));
    assert_eq!(state.leftover, Some(Leftover::Folder));
}

/// Every label of `menu` and of the menus in it.
fn labels(menu: &gio::MenuModel, labels: &mut Vec<String>) {
    for index in 0..menu.n_items() {
        labels.extend(
            menu.item_attribute_value(index, gio::MENU_ATTRIBUTE_LABEL, None)
                .and_then(|label| label.get()),
        );
        for link in [gio::MENU_LINK_SUBMENU, gio::MENU_LINK_SECTION] {
            if let Some(menu) = menu.item_link(index, link) {
                self::labels(&menu, labels);
            }
        }
    }
}

/// The first string in the arguments of every call of gettext in `source`.
fn messages(source: &str) -> Vec<&str> {
    source
        .split("gettext")
        .skip(1)
        .filter_map(|after| {
            let after = after.trim_start_matches("_f").strip_prefix('(')?;
            after.trim_start().strip_prefix('"')?.split_once('"')
        })
        .map(|(message, _)| message)
        .collect()
}

/// Whether `text` is `message` with something in the place of its placeholders.
fn is_of(text: &str, message: &str) -> bool {
    let mut rest = text;
    let mut parts = message.split(['{', '}']).step_by(2);
    let Some(after) = parts.next().and_then(|first| rest.strip_prefix(first)) else {
        return false;
    };
    rest = after;
    let mut is_whole = !message.contains('{');
    for part in parts {
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
        is_whole = part.is_empty();
    }
    is_whole || rest.is_empty()
}

/// Those of `texts` that are no message of the demo's sources.
fn untranslatable(texts: &[String]) -> Vec<&String> {
    let messages: Vec<&str> = [
        include_str!("../demo.rs"),
        include_str!("controls.rs"),
        include_str!("scene.rs"),
        include_str!("scene/grid.rs"),
    ]
    .into_iter()
    .flat_map(messages)
    .collect();
    texts
        .iter()
        .filter(|text| !messages.iter().any(|message| is_of(text, message)))
        .collect()
}

#[test]
fn every_text_of_the_demo_can_be_translated() {
    let (title, menu) = menu();
    let mut texts = vec![title];
    labels(menu.upcast_ref(), &mut texts);
    assert!(texts.len() > 60, "{}", texts.len());
    texts.extend(
        [
            Refusal::Release,
            Refusal::NotInMemory,
            Refusal::Option("--lost".to_owned()),
            Refusal::Value("--state", "lost".to_owned(), vec!["ready"]),
            Refusal::Io(io::Error::other("no space")),
        ]
        .iter()
        .map(Refusal::text),
    );
    assert_eq!(untranslatable(&texts), Vec::<&String>::new());
    // The negative control.
    let planted = "Fake Drive".to_owned();
    assert_eq!(untranslatable(std::slice::from_ref(&planted)), [&planted]);
}

mod page;
mod run;
mod start;
mod write;
