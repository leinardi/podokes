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

//! The page of a test, on every place that can be tested and in every state of a run.

use bench::test::{Directions, FileSizeSetting, Rounds, Workloads};

use super::*;
use crate::{
    demo::seed::seed,
    history::History as Past,
    live_run::LiveRun,
    run_view::{Doing, Ending, Notification, Progress, RunView},
};

struct Bed {
    run: LiveRun,
    player: Player,
}

/// `test` in `place`, with the history of a state, before it begins.
fn bed(place: PlaceId, test: Test, history: History) -> Bed {
    let computer = place.computer();
    let directory = tempfile::tempdir().expect("a directory");
    let paths = Paths {
        data: directory.path().join("data"),
        state: directory.path().join("state"),
        own_storage: OWN_STORAGE.into(),
    };
    seed(&paths, computer, history).expect("the history");
    let past = Past::read(&paths);
    let entries = entries_of(&Hardware::new(computer));
    let entry = entries
        .iter()
        .find(|entry| place.is(entry))
        .expect("the place");
    Bed {
        run: LiveRun::new(entry, test, &past.of(entry).runs).expect("a test that can run"),
        player: run(place, test, Evidence::Counted),
    }
}

impl Bed {
    /// Lets what `change` does with the player happen in the test.
    fn play(&mut self, change: impl FnOnce(&mut Player)) {
        change(&mut self.player);
        self.run.apply(&self.player.news());
    }

    fn progress(&self) -> Progress {
        match RunView::of(&self.run, false, true) {
            RunView::Running(progress) => *progress,
            RunView::Over(ending) => panic!("{ending:?}"),
        }
    }

    fn ending(&self) -> Ending {
        match RunView::of(&self.run, true, true) {
            RunView::Over(ending) => ending,
            RunView::Running(progress) => panic!("{progress:?}"),
        }
    }
}

fn testable() -> impl Iterator<Item = PlaceId> {
    PlaceId::ALL.into_iter().filter(|place| place.is_testable())
}

const QUARTER: Duration = Duration::from_millis(250);

/// From the start to the end: every moment has its words, the line starts over with every measurement, and
/// the time is corrected until it is right.
#[test]
fn the_page_follows_a_test_from_its_start_to_its_end() {
    for place in testable() {
        let name = place.id();
        let mut bed = bed(place, usual_test(), History::WithoutDrive(place));
        let start = bed.progress();
        assert_eq!(start.doing, Doing::Preparing, "{name}");
        assert_eq!(start.sentence, "Preparing the test.");
        assert!(start.can_stop && start.speed.is_none() && start.spark.is_none());
        assert!(start.left.starts_with("Estimate: "), "{}", start.left);
        assert!(start.caption.ends_with(" · 5 rounds"), "{}", start.caption);

        let mut said = std::collections::BTreeSet::new();
        let (mut last, mut drawn, mut after_first_round) = (String::new(), 0, None);
        while !bed.player.is_over() {
            bed.play(|player| player.advance(QUARTER));
            let page = bed.progress();
            assert!((0.0..=1.0).contains(&page.fraction), "{name}");
            // The time goes on during every step, also where the drive has no counters to tell a speed.
            let behind = bed.player.now().saturating_sub(bed.run.now());
            assert!(behind < 3 * QUARTER, "{name}: {behind:?} behind");
            assert!(
                place.is_on_known_drive() || page.speed.is_none() && page.spark.is_none(),
                "{name}"
            );
            let is_first_file = page.sentence.starts_with("Round 1 of 5: writing a new");
            // It is written before anything is known of the drive; a Btrfs place has a second one then.
            let is_guess = page.left.starts_with("Estimate: ");
            assert_eq!(
                is_guess || place == PlaceId::UsbSsd && is_first_file,
                is_first_file || page.doing == Doing::Preparing,
                "{name}: {} {}",
                page.sentence,
                page.left
            );
            assert!(page.note.is_none() || is_first_file, "{name}");
            let now_drawn = page.spark.as_ref().map_or(0, |spark| {
                assert!(spark.heights.len() <= spark.most && spark.most <= 80);
                assert!(
                    spark
                        .heights
                        .iter()
                        .all(|height| (0.0..=1.0).contains(height))
                );
                spark.heights.len()
            });
            // The size of the first file is settled while it is written.
            let writing = "Round 1 of 5: writing";
            if page.sentence == last
                || page.sentence.starts_with(writing) && last.starts_with(writing)
            {
                assert!(now_drawn >= drawn || page.spark.is_none(), "{name}");
            } else {
                assert!(
                    now_drawn <= 1,
                    "{name}: {} draws {now_drawn}",
                    page.sentence
                );
            }
            if page.sentence.starts_with("Round 2") && after_first_round.is_none() {
                after_first_round = Some(bed.run.length());
            }
            drawn = now_drawn;
            last.clone_from(&page.sentence);
            said.insert(page.sentence);
        }
        // Four workloads and a file in each round, and the writes of a Btrfs place twice.
        let is_btrfs = place == PlaceId::UsbSsd;
        let sentences = 5 * if is_btrfs { 13 } else { 9 };
        assert!(
            said.len() >= sentences && said.contains("Removing the test file."),
            "{name}: {} {said:#?}",
            said.len()
        );
        assert_eq!(
            said.iter()
                .any(|sentence| sentence.ends_with("writing, normal files.")),
            is_btrfs
        );
        let took = bed.run.now().as_secs_f64();
        let expected = after_first_round.expect("a second round").as_secs_f64();
        assert!(
            (0.75..1.35).contains(&(expected / took)),
            "{name}: {expected} s instead of {took} s"
        );
        // What is over is still not left behind while the worker has not returned.
        assert_eq!(bed.progress().doing, Doing::Finishing);
        assert!(!bed.progress().can_stop);
        assert_eq!(bed.ending().title, "Quick Test Finished");
    }
}

/// The first file says how long a test takes as soon as its size is settled, also without a live speed.
#[test]
fn the_length_follows_the_first_file_without_a_live_speed() {
    let mut bed = bed(
        PlaceId::FShare,
        usual_test(),
        History::WithoutDrive(PlaceId::FShare),
    );
    let mut length_when = |is_it: fn(&LiveRun) -> bool| {
        while !is_it(&bed.run) {
            bed.play(|player| player.advance(QUARTER));
        }
        bed.run.length()
    };
    let first = length_when(|run| run.state().file_size.is_some());
    let then = length_when(|run| run.state().writing.is_some());
    assert!(
        first.abs_diff(then) < Duration::from_secs(2),
        "{first:?}, then {then:?}"
    );
}

/// A slow drive gets a small test file, which is said while the first one is written, and only when nobody chose
/// the size.
#[test]
fn a_slow_drive_is_told_its_test_file() {
    let notes = |place, test| {
        let mut bed = bed(place, test, History::WithoutDrive(place));
        let mut notes = std::collections::BTreeSet::new();
        while !bed.player.is_over() {
            bed.play(|player| player.advance(QUARTER));
            let page = bed.progress();
            assert!(page.note.is_none() || page.caption.contains("256 MiB test file"));
            notes.extend(page.note);
        }
        notes
    };
    let slow = notes(PlaceId::Stick, usual_test());
    let [note] = &slow.iter().collect::<Vec<_>>()[..] else {
        panic!("{slow:?}");
    };
    assert!(
        note.starts_with("This drive writes slowly, so Podokes uses a 256 MiB test file. The test then takes about "),
        "{note}"
    );
    assert!(notes(PlaceId::Home, usual_test()).is_empty());
    let chosen = Test {
        kind: Kind::Quick(Quick {
            file_size: FileSizeSetting::Fixed(FileSize::Mib256),
            ..Quick::default()
        }),
        limit: None,
    };
    assert!(notes(PlaceId::Stick, chosen).is_empty());
}

/// The page says at once that a test stops, before its events do, and there is one stop.
#[test]
fn a_stop_is_said_at_once() {
    let mut bed = bed(PlaceId::Home, usual_test(), History::Seeded);
    bed.play(|player| begin(&RunScene::Running, player));
    assert!(bed.progress().can_stop && bed.progress().spark.is_some());
    bed.run.ask_to_stop();
    let check = |page: &Progress| {
        assert_eq!(page.doing, Doing::Stopping);
        assert_eq!(
            page.sentence,
            "Stopping. The values measured so far are kept."
        );
        assert_eq!((page.stop.as_str(), page.can_stop), ("Stopping…", false));
        assert_eq!(
            (page.left.as_str(), &page.speed, &page.spark),
            ("", &None, &None)
        );
    };
    check(&bed.progress());
    bed.play(Player::stop);
    while !bed.player.is_over() {
        check(&bed.progress());
        bed.play(|player| player.advance(QUARTER));
    }
    assert_eq!(bed.ending().title, "Stopped in Round 3 of 5");
    assert_eq!(
        Notification::of(&bed.run).body,
        "Home on Samsung SSD 990 PRO 4TB: large files read at 3,325 MB/s, written at 3,537 MB/s. Stopped early."
    );
}

/// What the page and the desktop say of an end, by what was tested and how it ended.
#[test]
fn every_end_is_said() {
    let one = Test {
        kind: Kind::Quick(Quick {
            rounds: Rounds::new(1).expect("a round"),
            directions: Directions::ReadingOnly,
            workloads: Workloads::One(Workload::SmallOne),
            ..Quick::default()
        }),
        limit: None,
    };
    let mut alone = bed(PlaceId::Stick, one, History::Seeded);
    assert_eq!(alone.progress().title, "Quick Test, One Workload");
    alone.play(Player::finish);
    let ending = alone.ending();
    assert_eq!(ending.title, "Quick Test Finished");
    assert_eq!(
        ending.caption,
        "KINGSTON · DataTraveler 2.0 · Small pieces, one at a time"
    );
    let said = Notification::of(&alone.run);
    assert_eq!(said.title, "Quick Test Finished");
    assert!(
        said.body
            .starts_with("KINGSTON on DataTraveler 2.0: small pieces (one at a time) read at ")
            && !said.body.contains("written"),
        "{}",
        said.body
    );

    // What was not verified is never said without that.
    let mut share = bed(PlaceId::FShare, usual_test(), History::Seeded);
    share.play(Player::finish);
    for text in [share.ending().body, Notification::of(&share.run).body] {
        assert!(text.ends_with(" MB/s. Not verified."), "{text}");
    }
    let one_there = bed(PlaceId::FShare, one, History::Seeded);
    assert_eq!(Notification::of(&one_there.run).title, "Quick Test Failed");
    let mut memory = bed(PlaceId::Home, usual_test(), History::Seeded);
    memory.player = run(PlaceId::Home, usual_test(), Evidence::SmallReadsFromMemory);
    memory.play(Player::finish);
    assert!(
        !memory.ending().body.contains("Not"),
        "large files did come from it"
    );

    let mut early = bed(PlaceId::Home, usual_test(), History::Seeded);
    early.play(|player| {
        player.advance(QUARTER);
        player.stop();
        player.finish();
    });
    assert_eq!(early.ending().title, "Stopped in Round 1 of 5");
    assert_eq!(
        early.ending().body,
        "Nothing was measured yet, so this test is not kept."
    );
    assert_eq!(
        Notification::of(&early.run).body,
        "Home on Samsung SSD 990 PRO 4TB: stopped early."
    );

    let before = bed(PlaceId::Home, usual_test(), History::Seeded);
    let said = Notification::of(&before.run);
    assert_eq!(said.title, "Quick Test Failed");
    assert_eq!(
        said.body,
        "Home on Samsung SSD 990 PRO 4TB: the test could not start."
    );
}

#[test]
fn every_failure_has_its_title_and_says_what_became_of_the_test_file() {
    let mut titles = std::collections::BTreeSet::new();
    for (failure, sentence, is_removed) in [
        (Failure::Unplugged, "the drive was unplugged.", false),
        (Failure::Full, "the drive became full.", true),
        (Failure::ReadOnly, "the drive became read-only.", false),
        (Failure::ReadError, "the drive reported a read error.", true),
        (
            Failure::WriteError,
            "the drive reported a write error.",
            true,
        ),
        (Failure::NoEngine, "the test could not go on.", true),
    ] {
        let mut bed = bed(PlaceId::Stick, usual_test(), History::Seeded);
        bed.play(|player| begin(&RunScene::Failed(failure.clone(), 40), player));
        let ending = bed.ending();
        assert_eq!(
            ending.body.ends_with("The temporary file was removed."),
            is_removed,
            "{}",
            ending.body
        );
        assert!(
            is_removed
                || ending.body.contains(" removed when it is back.")
                || ending.body.contains("is still on the drive."),
            "{}",
            ending.body
        );
        assert!(titles.insert(ending.title), "{failure:?}");
        let said = Notification::of(&bed.run);
        assert_eq!(said.title, "Quick Test Failed");
        assert_eq!(
            said.body,
            format!("KINGSTON on DataTraveler 2.0: {sentence}")
        );
    }
}
