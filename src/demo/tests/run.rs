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

use std::fs;

use bench::{
    event::EventKind,
    schedule::{Action, Folder, Work},
    state::Direction,
    test::{Directions, FileSizeSetting, Rounds, Workloads},
};

use super::*;
use crate::{
    answer::Answer,
    block_sizes::{self, BlockSizes},
    demo::seed::seed,
    history::History as Past,
    live_run::LiveRun,
    results_table::{Cell, Mark, NormalFiles, ResultsTable},
    run_view::{Card, Doing, Notification, Progress, RunView},
    start_view::BLOCK_SIZES,
    words::result as words,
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
    let past = Past::first(&paths, NOW_MS);
    let entries = entries_of(&Hardware::new(computer));
    let entry = entries
        .iter()
        .find(|entry| place.is(entry))
        .expect("the place");
    Bed {
        run: LiveRun::new(entry, test, &past.of(entry).runs, NOW_MS).expect("a test that can run"),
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
        match RunView::of(&self.run, false, NOW_MS, true).card {
            Card::Running(progress) => *progress,
            Card::Over(answer) => panic!("{answer:?}"),
        }
    }

    fn answer(&self) -> Answer {
        match RunView::of(&self.run, true, NOW_MS, true).card {
            Card::Over(answer) => *answer,
            Card::Running(progress) => panic!("{progress:?}"),
        }
    }

    fn blocks(&self) -> BlockSizes {
        let is_over = self.run.state().end.is_some();
        RunView::of(&self.run, is_over, NOW_MS, true)
            .block_sizes
            .expect("the block sizes")
    }

    fn body(&self) -> String {
        self.answer().body.expect("a text")
    }

    fn table(&self) -> ResultsTable {
        RunView::of(&self.run, true, NOW_MS, true)
            .table
            .expect("a table")
    }

    /// The lines of the cells below their values, reading before writing in each row.
    fn lines(&self) -> Vec<String> {
        let rows = self.table().rows.into_iter();
        rows.flat_map(|row| [row.reading.line, row.writing.line])
            .collect()
    }

    /// The words that the notes of the table start with.
    fn leads(&self) -> Vec<String> {
        let notes = self.table().notes.into_iter();
        notes.filter_map(|note| note.lead).collect()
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
        assert_eq!(bed.answer().title, "Quick Test Finished");
    }
}

/// What the last requests of every write take more in the two tests below, as on a slow stick.
const LAST_REQUESTS: Duration = Duration::from_secs(16);

/// Checks that `slow` is `usual` and `rounds` times four writes with their last requests, less the start and
/// end of fio, which every job counts.
fn assert_counts_the_last_requests(usual: Duration, slow: Duration, rounds: u32) {
    let more = slow.saturating_sub(usual);
    let expected = rounds * 4 * LAST_REQUESTS.saturating_sub(Duration::from_millis(400));
    assert!(
        more.abs_diff(expected) < Duration::from_secs(8),
        "{more:?} instead of {expected:?}"
    );
}

#[test]
fn the_length_counts_what_the_last_requests_took_in_the_first_round() {
    let length_after_a_round = |last_requests: Duration| {
        let place = PlaceId::Stick;
        let mut bed = bed(place, usual_test(), History::WithoutDrive(place));
        while bed.run.round() < 2 {
            bed.player.advance(QUARTER);
            let mut news = bed.player.news();
            for event in &mut news {
                if let EventKind::Measured(measurement) = &mut event.kind
                    && matches!(measurement.job.work, Work::Write { .. })
                    && let Ok(counted) = &mut measurement.counted
                {
                    counted.elapsed += last_requests;
                }
            }
            bed.run.apply(&news);
        }
        bed.run.length()
    };
    assert_counts_the_last_requests(
        length_after_a_round(Duration::ZERO),
        length_after_a_round(LAST_REQUESTS),
        4,
    );
}

#[test]
fn the_next_test_counts_what_the_last_requests_took_in_an_earlier_one() {
    let length_of_the_next = |last_requests: Duration| {
        let place = PlaceId::Stick;
        let directory = tempfile::tempdir().expect("a directory");
        let paths = Paths {
            data: directory.path().join("data"),
            state: directory.path().join("state"),
            own_storage: OWN_STORAGE.into(),
        };
        seed(&paths, place.computer(), History::Seeded).expect("the history");
        let mut changed = 0;
        for run in fs::read_dir(paths.runs()).expect("the runs") {
            let journal = run.expect("a run").path().join("journal.jsonl");
            let lines: Vec<String> = fs::read_to_string(&journal)
                .expect("a journal")
                .lines()
                .map(|line| {
                    let mut event: serde_json::Value = serde_json::from_str(line).expect("a line");
                    let Some(measured) = event.pointer_mut("/kind/measured") else {
                        return line.to_owned();
                    };
                    if measured["job"]["work"]["write"].is_object()
                        && let Some(seconds) = measured["counted"]["Ok"]["elapsed"]["secs"].as_u64()
                    {
                        measured["counted"]["Ok"]["elapsed"]["secs"] =
                            (seconds + last_requests.as_secs()).into();
                        changed += 1;
                        return event.to_string();
                    }
                    line.to_owned()
                })
                .collect();
            fs::write(&journal, lines.join("\n") + "\n").expect("a journal");
        }
        assert!(changed > 0);
        let entries = entries_of(&Hardware::new(place.computer()));
        let entry = entries
            .iter()
            .find(|entry| place.is(entry))
            .expect("the place");
        let past = Past::first(&paths, NOW_MS);
        LiveRun::new(entry, usual_test(), &past.of(entry).runs, NOW_MS)
            .expect("a test that can run")
            .length()
    };
    assert_counts_the_last_requests(
        length_of_the_next(Duration::ZERO),
        length_of_the_next(LAST_REQUESTS),
        5,
    );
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
    bed.play(|player| begin(&RunScene::Running(47), player));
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
    assert_eq!(bed.answer().title, "Stopped in Round 3 of 5");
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
    let ending = alone.answer();
    assert_eq!(ending.title, "Quick Test Finished");
    // Between them is the time, in the zone of this computer.
    assert!(
        ending
            .caption
            .starts_with("KINGSTON · DataTraveler 2.0 · Today, ")
    );
    assert!(
        ending
            .caption
            .ends_with(" · Small pieces, one at a time · 256 MiB test file"),
        "{}",
        ending.caption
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
    let said = Notification::of(&share.run).body;
    assert!(said.ends_with(" MB/s. Not verified."), "{said}");
    let trust = &share.answer().notes[0];
    assert_eq!(trust.lead.as_deref(), Some("Not verified:"));
    assert!(trust.text.starts_with("its files are on another computer"));
    let one_there = bed(PlaceId::FShare, one, History::Seeded);
    assert_eq!(Notification::of(&one_there.run).title, "Quick Test Failed");
    let mut memory = bed(PlaceId::Home, usual_test(), History::Seeded);
    memory.player = run(PlaceId::Home, usual_test(), Evidence::SmallReadsFromMemory);
    memory.play(Player::finish);
    assert!(
        !Notification::of(&memory.run).body.contains("Not"),
        "large files did come from it"
    );
    let trust = &memory.answer().notes[0];
    assert_eq!(
        trust.lead.as_deref(),
        Some("2 values did not come from the drive.")
    );

    let mut early = bed(PlaceId::Home, usual_test(), History::Seeded);
    early.play(|player| {
        player.advance(QUARTER);
        player.stop();
        player.finish();
    });
    assert_eq!(early.answer().title, "Stopped in Round 1 of 5");
    assert_eq!(
        early.body(),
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
        let (ending, body) = (bed.answer(), bed.body());
        assert_eq!(
            body.contains(" The temporary file was removed."),
            is_removed,
            "{body}"
        );
        assert!(
            is_removed
                || body.contains(" removed when it is back.")
                || body.contains("is still on the drive."),
            "{}",
            body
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

/// What stands below the values while they are measured, and once a stop has ended that.
#[test]
fn the_table_fills_in_as_the_test_goes_on() {
    let mut bed = bed(PlaceId::Home, usual_test(), History::Seeded);
    assert_eq!(bed.lines(), ["Waiting"; 8]);
    let mut most_values = 0;
    let mut seen = std::collections::BTreeSet::new();
    while bed.player.goes_on() {
        bed.play(|player| player.advance(QUARTER));
        let cells: Vec<Cell> = bed
            .table()
            .rows
            .into_iter()
            .flat_map(|row| [row.reading, row.writing])
            .collect();
        let now: Vec<&Cell> = cells.iter().filter(|cell| cell.is_now).collect();
        let is_measuring = bed.player.goes_on() && bed.progress().doing == Doing::Measuring;
        assert_eq!(now.len(), usize::from(is_measuring));
        for cell in now {
            assert!(cell.line.starts_with("Repeat ") && cell.line.ends_with(" of 5, now"));
            // In the first round the value is that of the moment, and later the median so far.
            assert!(cell.strip.is_some() || cell.line == "Repeat 1 of 5, now");
        }
        let values = cells.iter().filter(|cell| cell.strip.is_some()).count();
        assert!(values >= most_values, "a value never goes away");
        most_values = values;
        seen.extend(cells.into_iter().map(|cell| cell.line));
    }
    assert_eq!(most_values, 8);
    for line in [
        "Waiting",
        "1 of 5 repeats",
        "4 of 5 repeats",
        "Repeat 5 of 5, now",
    ] {
        assert!(seen.contains(line), "{line}: {seen:#?}");
    }

    let mut stopped = self::bed(PlaceId::Home, usual_test(), History::Seeded);
    stopped.play(|player| {
        player.go_to_step(0, |round, action| {
            round == 1 && matches!(action, bench::schedule::Action::Run(_))
        });
    });
    assert_eq!(stopped.leads(), [] as [&str; 0]);
    stopped.play(|player| player.go_to(12));
    let is_said = stopped.leads().contains(&"Verified:".to_owned());
    assert!(is_said, "{:?}", stopped.leads());
    stopped.play(Player::stop);
    stopped.play(Player::finish);
    let lines = stopped.lines();
    assert!(lines.contains(&"1 of 5 repeats".to_owned()), "{lines:?}");
    assert!(lines.contains(&"Not measured".to_owned()), "{lines:?}");
    assert!(!stopped.leads().contains(&"Verified:".to_owned()));
    let leads: Vec<Option<String>> = stopped
        .answer()
        .notes
        .into_iter()
        .map(|note| note.lead)
        .collect();
    assert_eq!(leads[0].as_deref(), Some("Verified."));
    assert_eq!(leads[1].as_deref(), Some("Fewer repeats:"));
}

/// Each kind of value and of remark, on the place that has it.
#[test]
fn the_table_says_what_each_value_is() {
    let finished = |place, test, evidence| {
        let mut bed = bed(place, test, History::Seeded);
        bed.player = run(place, test, evidence);
        bed.play(Player::finish);
        bed
    };
    let home = finished(PlaceId::Home, usual_test(), Evidence::Counted);
    let first = &home.table().rows[0];
    assert_eq!(first.name, "Large files, many requests at once");
    assert_eq!(first.technical, "Sequential · 1 MiB · queue depth 8");
    assert!(
        first
            .reading
            .sentence
            .starts_with("Reading: 3,325 MB/s, median of 5 repeats, from "),
        "{}",
        first.reading.sentence
    );
    let figures = home.answer().figures;
    assert_eq!(figures.len(), 2);
    assert_eq!(Some(&figures[0].number), first.reading.speed.as_ref());
    assert!(figures[0].line.starts_with("From ") && figures[0].line.contains(" in 5 repeats"));
    let commands = first.commands.as_ref().expect("the commands");
    assert_eq!(commands.count, 2);
    assert!(commands.text.contains("--rw=read") && commands.text.contains("--rw=write"));
    assert!(commands.place.starts_with("fio, on /"));
    assert!(
        first
            .details
            .iter()
            .all(|line| line.reading != "—" && !line.is_doubt)
    );

    // Small reads from memory: struck through, without a strip, a command to try and a source.
    let memory = finished(PlaceId::Home, usual_test(), Evidence::SmallReadsFromMemory);
    let small = &memory.table().rows[2];
    assert!(small.reading.is_struck && small.reading.strip.is_none());
    assert_eq!(small.reading.line, "Not from the drive");
    assert_eq!(small.reading.marks[0], Mark::NotFromDrive);
    assert!(!small.writing.is_struck);
    let source = small.details.last().expect("a source");
    assert!(source.is_doubt);
    assert_eq!(
        (source.reading.as_str(), source.writing.as_str()),
        ("Not from the drive", "—")
    );
    assert_eq!(small.details[0].reading, "—");
    assert_eq!(memory.leads()[0], "Not from the drive:");

    let shared = finished(PlaceId::Home, usual_test(), Evidence::Shared);
    assert!(shared.leads().contains(&"Other activity:".to_owned()));
    let marks = &shared.table().rows[0].writing.marks;
    assert!(marks.contains(&Mark::OtherActivity), "{marks:?}");

    let share = finished(PlaceId::FShare, usual_test(), Evidence::Counted);
    for row in share.table().rows {
        for cell in [row.reading, row.writing] {
            assert_eq!(cell.marks[0], Mark::NotVerified);
            assert!(cell.line.contains('–'), "it keeps its range: {}", cell.line);
        }
    }
    assert!(share.answer().figures[0].line.ends_with(" · not verified"));

    let btrfs = finished(PlaceId::UsbSsd, usual_test(), Evidence::Counted);
    assert_eq!(btrfs.table().writing, "Writing · drive / normal files");
    assert!(btrfs.leads().contains(&"Btrfs:".to_owned()));
    for row in btrfs.table().rows {
        assert!(row.reading.normal_files.is_none());
        let normal = row.writing.normal_files.expect("a second value");
        assert_eq!(normal.doubt(), None);
        assert!(
            row.writing
                .sentence
                .contains(&format!("normal files {} MB/s", normal.speed))
        );
        assert_eq!(row.commands.expect("the commands").count, 3);
    }
    assert!(btrfs.answer().figures[1].normal_files.is_some());

    let slow = finished(PlaceId::Stick, usual_test(), Evidence::Counted);
    assert!(slow.leads().contains(&"Test file of 256 MiB:".to_owned()));
    let folder = finished(PlaceId::Folder, usual_test(), Evidence::Counted);
    let commands = folder.table().rows[0]
        .commands
        .clone()
        .expect("the commands");
    assert_eq!(commands.place, "fio, on the test folder");
    let has_note = |note: &crate::note::Note| note.lead.as_deref() == Some("Reached indirectly.");
    assert!(folder.answer().notes.iter().any(has_note));

    let one = Test {
        kind: Kind::Quick(Quick {
            directions: Directions::ReadingOnly,
            workloads: Workloads::One(Workload::SmallOne),
            ..Quick::default()
        }),
        limit: None,
    };
    let one = finished(PlaceId::Home, one, Evidence::Counted);
    let lines = one.lines();
    assert_eq!(lines[0], "Not part of this test");
    assert!(lines[6].contains('–'), "{lines:?}");
    assert_eq!([&lines[1], &lines[7]], ["Reading only"; 2]);
    assert!(one.leads().contains(&"Reading only:".to_owned()));
    assert_eq!(one.answer().figures.len(), 1);
}

/// The second value of a Btrfs place has a check of its own: the counters may say that it came from memory while
/// that of the drive did not.
#[test]
fn a_value_of_normal_files_says_why_to_doubt_it() {
    let checked_as = |trust| {
        let mut bed = bed(PlaceId::UsbSsd, usual_test(), History::Seeded);
        bed.player.finish();
        let mut events = bed.player.news();
        for event in &mut events {
            if let EventKind::Measured(measurement) = &mut event.kind
                && measurement.job.folder == Folder::NormalFiles
            {
                measurement.check.trust = trust;
            }
        }
        bed.run.apply(&events);
        bed
    };
    for (trust, doubt, in_sentence) in [
        (
            Trust::NotFromDrive,
            Mark::NotFromDrive,
            "(not from the drive, not compared)",
        ),
        (
            Trust::NotVerified(Unverified::NoCounters),
            Mark::NotVerified,
            "(not verified)",
        ),
    ] {
        let bed = checked_as(trust);
        for row in bed.table().rows {
            let cell = row.writing;
            assert!(!cell.is_struck && cell.marks.is_empty(), "{cell:?}");
            let normal = cell.normal_files.expect("a second value");
            assert_eq!(normal.doubt(), Some(doubt));
            let said = format!("normal files {} MB/s {in_sentence}", normal.speed);
            assert!(cell.sentence.contains(&said), "{}", cell.sentence);
        }
        let writing = &bed.answer().figures[1];
        assert!(!writing.is_struck);
        let normal = writing.normal_files.as_ref().expect("a second value");
        assert_eq!(normal.doubt(), Some(doubt));
        assert_eq!(normal.is_struck(), trust == Trust::NotFromDrive);
    }
    let from_memory = checked_as(Trust::NotFromDrive);
    let lead = from_memory.answer().notes[0].lead.clone();
    assert_eq!(
        lead.as_deref(),
        Some("4 values did not come from the drive.")
    );
    assert_eq!(from_memory.leads()[0], "Not from the drive:");
}

/// What takes a value away is said first, and what leaves it open last.
#[test]
fn a_sentence_says_the_marks_in_their_order() {
    let summary = Summary {
        median: 500_000_000,
        lowest: 400_000_000,
        highest: 600_000_000,
        repeats: 5,
    };
    let normal = NormalFiles {
        speed: "260".to_owned(),
        repeats: 5,
        marks: Vec::new(),
        shares_doubt: false,
    };
    let said = |marks: &[Mark]| words::value(summary, Some(&normal), marks).join(", ");
    assert_eq!(
        said(&[Mark::NotFromDrive, Mark::Processor]),
        "500 MB/s, median of 5 repeats, from 400 to 600, not from the drive, not compared, normal files 260 MB/s, limited by the processor"
    );
    assert_eq!(
        said(&[Mark::NotVerified, Mark::Varied]),
        "500 MB/s, median of 5 repeats, from 400 to 600, normal files 260 MB/s, varied a lot, not verified"
    );
    assert_eq!(words::tooltip("Reading", &[]), "Reading");
    assert_eq!(
        words::tooltip("Reading", &[Mark::Processor]),
        "Reading · Limited by the processor"
    );
}

/// The worker of a test can end by itself: what was measured until then stays.
#[test]
fn a_test_that_broke_off_keeps_its_values() {
    let mut early = bed(PlaceId::Home, usual_test(), History::Seeded);
    early.run.give_up("There is no fio.".to_owned());
    assert_eq!(early.answer().title, "The Test Could Not Start");
    assert_eq!(
        early.body(),
        "There is no fio. A support report helps the developer find out why."
    );
    assert_eq!(RunView::of(&early.run, true, NOW_MS, true).table, None);
    assert!(!early.run.can_stop());

    let mut late = bed(PlaceId::Home, usual_test(), History::Seeded);
    late.play(|player| player.advance(Duration::from_secs(50)));
    let speeds = |bed: &Bed| -> Vec<Option<String>> {
        let rows = bed.table().rows.into_iter();
        rows.flat_map(|row| [row.reading.speed, row.writing.speed])
            .collect()
    };
    let before = speeds(&late);
    assert!(before.iter().all(Option::is_some), "{before:?}");
    late.run.give_up("It ended by itself.".to_owned());
    let answer = late.answer();
    assert_eq!(answer.title, "The Test Could Not Go On");
    let body = answer.body.expect("a text");
    assert!(body.ends_with(" The values measured before are below."));
    assert_eq!(answer.figures.len(), 2);
    assert_eq!(speeds(&late), before);
    assert!(!late.run.can_stop());
    let said = Notification::of(&late.run);
    assert!(said.body.ends_with(": the test could not go on."));
}

/// The repeats lie around the median, and the farthest is at an end only when it is far away.
#[test]
fn a_strip_is_as_wide_as_its_repeats_need() {
    let mut bed = bed(PlaceId::Home, usual_test(), History::Seeded);
    bed.play(Player::finish);
    for row in bed.table().rows {
        for cell in [row.reading, row.writing] {
            let strip = cell.strip.expect("a strip");
            assert_eq!(strip.repeats.len(), 5);
            assert!(strip.repeats.contains(&0.0), "the median is one of five");
            assert!(
                strip.repeats.iter().all(|repeat| repeat.abs() < 0.9),
                "{strip:?}"
            );
            assert!(!strip.has_new);
        }
    }
}

/// The cells of `blocks` in the order of a round: all reads, then all writes.
fn in_round(blocks: &BlockSizes) -> Vec<&block_sizes::Cell> {
    let reading = blocks.rows.iter().map(|row| &row.reading);
    reading
        .chain(blocks.rows.iter().map(|row| &row.writing))
        .collect()
}

/// The page of block sizes from the start to the end: the size measured now is marked from the start of its step, the
/// first one before there is any value, and the graph is another one with each measurement and only then.
#[test]
fn block_sizes_fill_in_as_their_measurements_finish() {
    for place in testable() {
        let name = place.id();
        let mut bed = bed(place, BLOCK_SIZES, History::WithoutDrive(place));
        let start = bed.progress();
        assert_eq!(start.title, "Block Sizes");
        assert!(start.caption.ends_with(" · 3 rounds"), "{}", start.caption);
        let first = bed.blocks();
        assert_eq!(first.rows.len(), 13);
        assert!(in_round(&first).iter().all(|cell| cell.speed == "…"));
        // The scale has room for what the drive may do.
        assert_ne!(first.graph.scale[5].label, first.graph.scale[0].label);

        let measured = |bed: &Bed| -> usize {
            let values = bed.run.state().values.iter();
            values.map(|value| value.repeats.len()).sum()
        };
        let (mut before, mut done) = (first, 0);
        let mut marked: Vec<usize> = Vec::new();
        let mut said = std::collections::BTreeSet::new();
        while !bed.player.is_over() {
            bed.play(|player| player.advance(QUARTER));
            let (page, blocks, now_done) = (bed.progress(), bed.blocks(), measured(&bed));
            assert!(now_done <= done + 1, "{name}: one at a time");
            // The rings come with the answer.
            assert!(blocks.graph.rings.is_empty() || bed.player.is_over());
            assert_eq!(
                blocks.graph.series != before.graph.series,
                now_done > done,
                "{name}"
            );
            assert!(blocks.graph == before.graph || now_done > done || bed.player.is_over());
            let cells = in_round(&blocks);
            let now: Vec<usize> = (0..cells.len())
                .filter(|index| cells[*index].is_now)
                .collect();
            assert_eq!(now.len(), usize::from(page.doing == Doing::Measuring));
            if let [now] = now[..] {
                // Each has what is finished, and the marks go through them in their order.
                assert_eq!(now, now_done % 26, "{name}");
                let size = &blocks.rows[now % 13].size;
                let direction = if now < 13 { "reading" } else { "writing" };
                let round = now_done / 26 + 1;
                assert_eq!(
                    page.sentence,
                    format!("Round {round} of 3: {size} blocks, {direction}.")
                );
                assert_eq!(page.now, format!("Now, {direction} {size}"));
                assert_eq!(cells[now].has_value, round > 1);
                if marked.last() != Some(&now) {
                    marked.push(now);
                }
            }
            if blocks == before {
                assert_eq!(now_done, done);
            }
            said.insert(page.sentence);
            (before, done) = (blocks, now_done);
        }
        assert_eq!(done, 78, "{name}");
        let rounds: Vec<usize> = (0..3).flat_map(|_| 0..26).collect();
        assert_eq!(marked, rounds, "{name}: every read, then every write");
        assert!(said.iter().any(|sentence| {
            sentence.starts_with("Round 2 of 3: writing a new ")
                && sentence.ends_with(" test file.")
        }));
        assert_eq!(bed.answer().title, "Block Sizes Finished");
        let blocks = bed.blocks();
        assert!(in_round(&blocks).iter().all(|cell| {
            cell.has_value && cell.line.as_deref().is_some_and(|line| line.contains('–'))
        }));
        assert_eq!(RunView::of(&bed.run, true, NOW_MS, true).table, None);
    }
}

/// A stop in the second round: nothing is marked any more, and what was finished says how often it was measured.
#[test]
fn stopped_block_sizes_keep_their_values() {
    let mut bed = bed(PlaceId::Stick, BLOCK_SIZES, History::Seeded);
    let lines = |bed: &Bed| -> Vec<Option<String>> {
        in_round(&bed.blocks())
            .into_iter()
            .map(|cell| cell.line.clone())
            .collect()
    };
    bed.play(|player| {
        // The write of 64 KiB.
        player.go_to_step(0, |round, action| {
            round == 2
                && matches!(action, Action::Run(job) if job.shape.block_size == 64 << 10
                    && matches!(job.work, Work::Write { .. }))
        });
    });
    let expected: Vec<Option<String>> = (0..26)
        .map(|index| {
            let repeats = if index < 13 + 4 { 2 } else { 1 };
            Some(format!("{repeats} of 3"))
        })
        .collect();
    assert_eq!(lines(&bed), expected);
    assert!(bed.blocks().rows[4].writing.is_now);
    let graph = bed.blocks().graph;
    bed.run.ask_to_stop();
    bed.play(Player::stop);
    let is_marked = |bed: &Bed| in_round(&bed.blocks()).iter().any(|cell| cell.is_now);
    assert!(!is_marked(&bed) && bed.progress().doing == Doing::Stopping);
    bed.play(Player::finish);
    assert_eq!(bed.answer().title, "Stopped in Round 2 of 3");
    assert_eq!(lines(&bed), expected);
    assert!(!is_marked(&bed) && bed.blocks().graph == graph);

    // In the first round there are sizes without a value.
    let mut early = self::bed(PlaceId::Stick, BLOCK_SIZES, History::Seeded);
    early.play(|player| {
        player.go_to_step(
            0,
            |_, action| matches!(action, Action::Run(job) if job.shape.block_size == 8 << 10),
        );
    });
    assert_eq!(early.blocks().rows[1].reading.speed, "…");
    early.run.ask_to_stop();
    assert_eq!(
        early.blocks().rows[1].reading.speed,
        "—",
        "it will not come"
    );
    early.play(Player::stop);
    early.play(Player::finish);
    let blocks = early.blocks();
    assert_eq!(blocks.rows[0].reading.line.as_deref(), Some("1 of 3"));
    let missing = &blocks.rows[1].reading;
    assert_eq!((missing.speed.as_str(), &missing.line), ("—", &None));
    let sentence = blocks.rows[1].sentence(Direction::Reading);
    assert_eq!(sentence, "8 KiB blocks, reading: Not measured.");

    // Without any value there is nothing to show at the end.
    let mut none = self::bed(PlaceId::Stick, BLOCK_SIZES, History::Seeded);
    none.play(|player| {
        player.advance(QUARTER);
        player.stop();
        player.finish();
    });
    assert_eq!(RunView::of(&none.run, true, NOW_MS, true).block_sizes, None);
}

/// A value that is not from the drive, one that could not be verified and one measured beside other programs say so,
/// each with a glyph and in words.
#[test]
fn a_block_size_says_what_its_value_is() {
    let finished = |place, evidence| {
        let mut bed = bed(place, BLOCK_SIZES, History::Seeded);
        bed.player = run(place, BLOCK_SIZES, evidence);
        bed.play(Player::finish);
        bed.blocks()
    };
    let marked = |blocks: &BlockSizes, mark| {
        in_round(blocks)
            .iter()
            .filter(|cell| cell.marks.contains(&mark))
            .count()
    };
    let shared = finished(PlaceId::Home, Evidence::Shared);
    assert_eq!(marked(&shared, Mark::OtherActivity), 26);
    let sentence = shared.rows[0].sentence(Direction::Writing);
    assert!(
        sentence.starts_with("4 KiB blocks, writing: "),
        "{sentence}"
    );
    assert!(
        sentence.ends_with("other programs used the drive."),
        "{sentence}"
    );
    let leads = |blocks: &BlockSizes| -> Vec<String> {
        blocks
            .notes
            .iter()
            .filter_map(|note| note.lead.clone())
            .collect()
    };
    assert!(leads(&shared).contains(&"Other activity:".to_owned()));
    let share = finished(PlaceId::FShare, Evidence::Counted);
    assert_eq!(marked(&share, Mark::NotVerified), 26);

    let mut memory = bed(PlaceId::Home, BLOCK_SIZES, History::Seeded);
    memory.player.advance(Duration::ZERO);
    while !memory.player.is_over() {
        memory.player.advance(QUARTER);
        let mut news = memory.player.news();
        for event in &mut news {
            if let EventKind::Measured(measurement) = &mut event.kind
                && measurement.job.shape.block_size == 4 << 10
                && matches!(measurement.job.work, Work::Read { .. })
            {
                measurement.check.trust = Trust::NotFromDrive;
            }
        }
        memory.run.apply(&news);
    }
    let blocks = memory.blocks();
    let cell = &blocks.rows[0].reading;
    assert!(cell.is_struck() && cell.marks[0] == Mark::NotFromDrive);
    assert_eq!(cell.line.as_deref(), Some("Not from the drive"));
    assert_eq!(leads(&blocks)[0], "Not from the drive:");
    assert_eq!(
        blocks.graph.series[0].points[0], None,
        "it is no value there"
    );
    assert!(!blocks.rows[0].writing.is_struck());
}

/// Which values of `bed` are bold, in the order of a round.
fn bold(bed: &Bed) -> Vec<usize> {
    let blocks = bed.blocks();
    let cells = in_round(&blocks);
    (0..cells.len())
        .filter(|index| cells[*index].is_full_speed)
        .collect()
}

/// What block sizes have found is in the sentence, the figures, the rings and the bold values, and in the
/// notification.
#[test]
fn finished_block_sizes_name_the_full_speeds() {
    let finished = |place, evidence| {
        let mut bed = bed(place, BLOCK_SIZES, History::Seeded);
        bed.player = run(place, BLOCK_SIZES, evidence);
        bed.play(Player::finish);
        bed
    };
    for place in testable() {
        let name = place.id();
        let bed = finished(place, Evidence::Counted);
        let answer = bed.answer();
        let sentence = answer.sentence.expect("what it found");
        assert!(sentence.contains(" full speed from "), "{name}: {sentence}");
        assert_eq!(answer.figures.len(), 2, "{name}");
        assert_eq!(bed.blocks().graph.rings.len(), 2, "{name}");
        let [reading, writing] = bold(&bed)[..] else {
            panic!("{name}: one for each direction");
        };
        let blocks = bed.blocks();
        let from = &blocks.rows[reading].size;
        assert!(
            answer.figures[0]
                .line
                .starts_with(&format!("Full speed from {from}"))
        );
        assert!(reading < 13 && writing >= 13);
        assert_eq!(blocks.notes[0].lead.as_deref(), Some("In bold:"));

        let subject = &bed.run.subject;
        let doubt = if place.is_on_known_drive() {
            ""
        } else {
            " Not verified."
        };
        assert_eq!(
            answer.figures[0].line.ends_with(" · not verified"),
            !doubt.is_empty()
        );
        let said = Notification::of(&bed.run);
        assert_eq!(said.title, "Block Sizes Finished");
        assert_eq!(
            said.body,
            format!(
                "{}: reading reaches full speed from {from} blocks.{doubt}",
                crate::words::live::subject(&subject.place, subject.drive.as_deref())
            )
        );
        let btrfs = blocks
            .notes
            .iter()
            .find(|note| note.lead.as_deref() == Some("Btrfs:"));
        assert_eq!(btrfs.is_some(), place == PlaceId::UsbSsd, "{name}");
        assert!(btrfs.is_none_or(|note| note.text.contains("folder without copy-on-write")));
    }
}

#[test]
fn block_sizes_without_an_answer_name_no_full_speed() {
    // It finished, and one value came from memory.
    let mut memory = bed(PlaceId::Home, BLOCK_SIZES, History::Seeded);
    memory.player.finish();
    let mut news = memory.player.news();
    for event in &mut news {
        if let EventKind::Measured(measurement) = &mut event.kind
            && measurement.job.shape.block_size == 4 << 10
            && matches!(measurement.job.work, Work::Read { .. })
        {
            measurement.check.trust = Trust::NotFromDrive;
        }
    }
    memory.run.apply(&news);
    let answer = memory.answer();
    assert_eq!((answer.sentence, answer.figures.len()), (None, 0));
    assert!(bold(&memory).is_empty() && memory.blocks().graph.rings.is_empty());
    assert_eq!(
        answer.notes[0].lead.as_deref(),
        Some("1 value did not come from the drive.")
    );
    assert!(
        answer.notes[0]
            .text
            .ends_with("No full speed is named, because it would rest on it.")
    );
    assert_eq!(
        Notification::of(&memory.run).body,
        "Home on Samsung SSD 990 PRO 4TB: finished, but the full speed is not known."
    );

    let mut stopped = bed(PlaceId::Home, BLOCK_SIZES, History::Seeded);
    stopped.play(|player| begin(&RunScene::Running(58), player));
    stopped.play(Player::stop);
    stopped.play(Player::finish);
    let answer = stopped.answer();
    assert_eq!((answer.sentence, answer.figures.len()), (None, 0));
    assert!(bold(&stopped).is_empty() && stopped.blocks().graph.rings.is_empty());
    assert_eq!(
        Notification::of(&stopped.run).body,
        "Home on Samsung SSD 990 PRO 4TB: stopped early."
    );
    let mut failed = bed(PlaceId::Stick, BLOCK_SIZES, History::Seeded);
    failed.play(|player| begin(&RunScene::Failed(Failure::Full, 90), player));
    assert_eq!(failed.answer().sentence, None);
    assert!(
        Notification::of(&failed.run)
            .body
            .ends_with("the drive became full.")
    );
}
