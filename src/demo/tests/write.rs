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

//! The page of a sustained write while it runs: what it says of the seconds that the drive has counted, and how often
//! its card is made.

use std::rc::Rc;

use bench::{
    event::{EndedBy, EventKind, RunEvent, StopFor, WriteEnd},
    schedule::{Action, Folder, Job, Step, Work},
    test::{Amount, SustainedWrite},
};

use super::*;
use crate::{
    answer::Answer,
    history::History as Past,
    live_run::LiveRun,
    live_write::WriteCurve,
    place_view::facts_of,
    run_view::{Card, Doing, Progress, RunView},
};

const MB: u64 = 1_000_000;
const GB: u64 = 1_000 * MB;
const SECOND: Duration = Duration::from_secs(1);
const TWO_MINUTES: Duration = Duration::from_mins(2);
/// When fio is started, in the time of the test.
const START: Duration = Duration::from_millis(1_300);

fn write(bytes: u64) -> Test {
    let write = SustainedWrite::new(TWO_MINUTES, Amount::Bytes(bytes));
    Test {
        kind: Kind::SustainedWrite(write.expect("a test")),
        limit: None,
    }
}

/// `test` in `place`, before it begins.
fn started(place: PlaceId, test: Test) -> LiveRun {
    let entries = entries_of(&Hardware::with(place));
    let entry = entries.iter().find(|entry| place.is(entry));
    let entry = entry.expect("the place");
    let past = Past::default();
    LiveRun::new(entry, test, &past.of(entry).runs, NOW_MS).expect("a test that can run")
}

/// What the runner tells when fio starts to write up to `amount` in `at_most`.
fn step(at: Duration, amount: u64, at_most: Duration) -> RunEvent {
    let job = Job {
        folder: Folder::Drive,
        shape: SustainedWrite::SHAPE,
        file_bytes: amount,
        work: Work::Write { amount, at_most },
    };
    let step = Step {
        round: 1,
        action: Action::Run(job),
    };
    RunEvent {
        at,
        kind: EventKind::Step { number: 1, step },
    }
}

fn view(run: &LiveRun) -> RunView {
    RunView::of(run, false, NOW_MS, true)
}

fn progress(run: &LiveRun) -> Progress {
    match view(run).card {
        Card::Running(progress) => *progress,
        Card::Over(answer) => panic!("{answer:?}"),
    }
}

fn curve(run: &LiveRun) -> Rc<WriteCurve> {
    view(run).write.expect("the card of a sustained write")
}

/// Where the curve ends, along the axis up to the limit.
fn now(run: &LiveRun) -> f64 {
    let curve = curve(run);
    curve.graph.curve.as_ref().expect("a curve").now
}

fn is_near(one: f64, other: f64) -> bool {
    (one - other).abs() < 1e-6
}

/// Tells `run` that `kind` has happened `milliseconds` after the start of fio, and gives whether its card was made anew.
fn tell(run: &mut LiveRun, milliseconds: u64, kind: EventKind) -> bool {
    let before = curve(run);
    let at = START + Duration::from_millis(milliseconds);
    run.apply(&[RunEvent { at, kind }]);
    !Rc::ptr_eq(&before, &curve(run))
}

const fn unseen(milliseconds: u64) -> EventKind {
    EventKind::Unseen {
        time: Duration::from_millis(milliseconds),
        bytes: None,
    }
}

/// Another program writes 2 GB beside the 3 GB of the test: the 5 GB are the drive's, and the test is as far as its time.
#[test]
fn the_header_gives_what_was_counted_to_the_drive() {
    let mut run = started(PlaceId::SataSsd, write(5 * GB));
    let before = progress(&run);
    assert_eq!((before.doing, &*before.elapsed), (Doing::Preparing, "0 s"));
    assert_eq!(before.left, "Stops after 2 min, or at 5 GB");
    let blocks = 5 * GB - 5 * GB % SustainedWrite::SHAPE.block_size;
    run.apply(&[step(START, blocks, TWO_MINUTES)]);
    let first = progress(&run);
    assert_eq!(first.sentence, "Writing one long stream.");
    assert!(is_near(first.fraction, 0.0) && first.speed.is_none());
    for second in 1..=10 {
        tell(&mut run, second * 1_000, EventKind::Live(Some(500 * MB)));
        assert!(tell(&mut run, second * 1_000, EventKind::Second(500 * MB)));
    }
    let page = progress(&run);
    assert_eq!(page.title, "Sustained Write");
    assert_eq!(page.doing, Doing::Measuring);
    assert!(
        page.caption.ends_with(" · for 2 min, up to 5 GB"),
        "{}",
        page.caption
    );
    assert_eq!(
        page.sentence,
        "Writing one long stream. The drive has written 5.0 GB so far."
    );
    assert!(is_near(page.fraction, 10.0 / 120.0), "{}", page.fraction);
    assert_eq!(page.elapsed, "10 s");
    assert_eq!(page.left, "Stops after 2 min, or at 5 GB");
    assert_eq!(
        (&*page.now, page.speed.as_deref()),
        ("Now, writing", Some("500"))
    );
    assert!(!page.has_sparkline && page.spark.is_none());
    assert_eq!((page.limited, page.note), (None, None));
    // The amount seems reached, so the box ends at the time again.
    assert!(is_near(now(&run), 10.0 / 120.0));
    let card = curve(&run);
    assert_eq!(card.notes, []);
    assert!(card.graph.summary.contains("The drive wrote 5.0 GB."));
    let view = view(&run);
    assert!(view.table.is_none() && view.block_sizes.is_none());
}

/// The runner has found less room than the window knew of: the page says so, and its limits are those of the runner.
/// That a job is of whole blocks is no reason to.
#[test]
fn the_limits_are_those_that_the_runner_tells() {
    let blocks = |bytes: u64| bytes - bytes % SustainedWrite::SHAPE.block_size;
    let mut run = started(PlaceId::SataSsd, write(12 * GB));
    run.apply(&[step(START, blocks(12 * GB), TWO_MINUTES)]);
    assert!(progress(&run).limited.is_none() && curve(&run).notes.is_empty());

    // The file is reserved first, and is not written.
    let mut run = started(PlaceId::SataSsd, write(12 * GB));
    let reserve = Step {
        round: 1,
        action: Action::ReserveFile {
            folder: Folder::Drive,
            bytes: blocks(9 * GB),
        },
    };
    run.apply(&[RunEvent {
        at: Duration::ZERO,
        kind: EventKind::Step {
            number: 0,
            step: reserve,
        },
    }]);
    let page = progress(&run);
    assert_eq!(page.doing, Doing::Preparing);
    assert_eq!(page.sentence, "Preparing the test.");
    assert_eq!(page.left, "Stops after 2 min, or at 9 GB");
    run.apply(&[step(START, blocks(9 * GB), TWO_MINUTES)]);
    let page = progress(&run);
    assert!(
        page.caption.ends_with(" · for 2 min, up to 9 GB"),
        "{}",
        page.caption
    );
    assert_eq!(
        page.limited.as_deref(),
        Some("At most 9 GB, to keep 10 % of the free space")
    );
    let card = curve(&run);
    let [note] = &card.notes[..] else {
        panic!("{:?}", card.notes);
    };
    assert_eq!(note.lead.as_deref(), Some("Limited by the free space:"));
    assert_eq!(
        note.text,
        "Dati_ext4 has 10 GB free, so the test writes at most 9 GB, keeping 10 % of it free."
    );
}

/// On every place that takes one: its fio is stopped by a drop, and the page names it before that.
#[test]
fn the_page_follows_a_sustained_write_to_its_end() {
    let mut with_drop = Vec::new();
    for place in PlaceId::ALL.into_iter().filter(|place| place.is_testable()) {
        let ground = Ground::of(&Hardware::with(place).root());
        let test = ground.asked(place, sustained_write());
        assert_eq!(test.is_some(), place.is_on_known_drive(), "{}", place.id());
        let Some(test) = test else {
            continue;
        };
        let mut run = started(place, test);
        let mut player = ground
            .run(place, test, Evidence::Counted, AS_USUAL)
            .expect("a run");
        let (mut drop, mut last) = (None, 0.0);
        while !player.is_over() {
            player.advance(Duration::from_millis(250));
            run.apply(&player.news());
            let page = progress(&run);
            assert!((last..=1.0).contains(&page.fraction), "{}", place.id());
            last = page.fraction;
            if page.sentence.contains(" The speed fell after about ") {
                assert!(run.state().stop_asked.is_some(), "{}", place.id());
                drop = Some(page.sentence);
            }
            assert!(page.limited.is_none());
            // A fall of the speed is no swing.
            let is_uneven = !curve(&run).notes.is_empty();
            let swings = matches!(place, PlaceId::Stick | PlaceId::HardDisk);
            assert!(!is_uneven || swings, "{}: {}", place.id(), page.elapsed);
        }
        with_drop.extend(drop.map(|_| place));
        assert_eq!(progress(&run).doing, Doing::Finishing);
        assert_eq!(progress(&run).left, "");
        // The runner tells no second that the amount cut short, which would look like a fall.
        let [.., before, last] = run.state().seconds[..] else {
            panic!("{}: too few seconds", place.id());
        };
        assert!(last > before / 3, "{}: {before}, {last}", place.id());
        // The whole curve is drawn at the end.
        let seconds = run.state().seconds.len();
        assert_eq!(curve(&run).graph.nearest(1.0), Some(seconds - 1));
        let is_uneven = matches!(place, PlaceId::Stick | PlaceId::HardDisk);
        assert_eq!(!curve(&run).notes.is_empty(), is_uneven, "{}", place.id());
        let after = RunView::of(&run, true, NOW_MS, true);
        assert_eq!(
            after.write.expect("its card").tens.len(),
            seconds.div_ceil(10)
        );
    }
    assert_eq!(with_drop, [PlaceId::Steam, PlaceId::Stick, PlaceId::Laptop]);
}

/// The answer of the write of the demo in `place` that `end` ends.
fn answer(place: PlaceId, end: impl Fn(&mut Player)) -> (Answer, WriteCurve) {
    let ground = Ground::of(&Hardware::with(place).root());
    let test = ground.asked(place, sustained_write()).expect("a test");
    let player = ground.run(place, test, Evidence::Counted, AS_USUAL);
    let mut player = player.expect("a run");
    end(&mut player);
    player.finish();
    let mut run = started(place, test);
    run.apply(&player.news());
    let page = RunView::of(&run, true, NOW_MS, true);
    let Card::Over(answer) = page.card else {
        panic!("it goes on");
    };
    (*answer, (*page.write.expect("its card")).clone())
}

/// Nearly what the examples of ui.md say of each drive, whose speeds swing here. A write that is cut short is told as the runner tells it.
#[test]
fn every_drive_has_its_answer() {
    for (place, sentence) in [
        (PlaceId::Home, "No slowdown within 103 GB (31 s)."),
        (
            PlaceId::Steam,
            "After about 101 GB the speed fell from 3,390 to 1,550 MB/s.",
        ),
        (PlaceId::SataSsd, "No slowdown within 2 minutes (56 GB)."),
        (PlaceId::UsbSsd, "No slowdown within 2 minutes (56 GB)."),
        (
            PlaceId::Stick,
            "After about 200 MB the speed fell from 20.5 to 7.5 MB/s.",
        ),
        (PlaceId::HardDisk, "No slowdown within 2 minutes (13 GB)."),
        (
            PlaceId::Laptop,
            "After about 21 GB the speed fell from 1,605 to 380 MB/s.",
        ),
    ] {
        let (answer, card) = answer(place, |_| {});
        assert_eq!(answer.sentence.as_deref(), Some(sentence), "{}", place.id());
        let swings = matches!(place, PlaceId::Stick | PlaceId::HardDisk);
        let is_btrfs = usize::from(place == PlaceId::UsbSsd);
        // The limit comes just after its drop.
        let is_late = place == PlaceId::Home;
        let too_late = "The speed fell in the last seconds, too briefly to tell.";
        assert_eq!(card.notes.iter().any(|note| note.text == too_late), is_late);
        let notes = usize::from(swings) + is_btrfs + usize::from(is_late);
        assert_eq!(card.notes.len(), notes, "{}", place.id());
    }
    let (stopped, card) = answer(PlaceId::SataSsd, |player| {
        begin(&RunScene::StoppedAt(40), player);
    });
    assert_eq!(stopped.title, "Sustained Write Stopped");
    assert_eq!(
        stopped.sentence.as_deref(),
        Some("Stopped after 48 s and 22 GB. No slowdown until then.")
    );
    assert_eq!(stopped.figures[0].line, "Over the whole run");
    assert_eq!(card.tens.len(), 5);
    let (failed, card) = answer(PlaceId::SataSsd, |player| {
        player.go_to(40);
        player.fail(Failure::Unplugged);
    });
    assert_eq!(failed.sentence, None);
    assert_eq!(failed.figures[2].number, "48 s");
    let [note] = &card.notes[..] else {
        panic!("{:?}", card.notes);
    };
    assert!(
        note.text
            .starts_with("The drive counted 22 GB in this time")
    );
}

/// The test of the demo has the amount that the dialog of the window offers, and it is not said to be lowered.
#[test]
fn a_run_of_the_demo_is_the_one_that_the_window_starts() {
    for place in [PlaceId::Home, PlaceId::Steam, PlaceId::Stick] {
        let ground = Ground::of(&Hardware::with(place).root());
        let test = ground.asked(place, sustained_write()).expect("a test");
        let Kind::SustainedWrite(asked) = test.kind else {
            panic!("{test:?}");
        };
        let Amount::Bytes(bytes) = asked.amount() else {
            panic!("{asked:?}");
        };
        let entries = entries_of(&Hardware::with(place));
        let entry = entries.iter().find(|entry| place.is(entry));
        let free = facts_of(entry.expect("the place")).expect("its facts");
        assert!(bytes <= free.free_bytes / 10 * 9);
        assert!(progress(&started(place, test)).limited.is_none());
    }
}

/// The card is made once for each second of more than an hour, also when some are read late, and for nothing else.
#[test]
fn the_card_is_made_once_a_second() {
    const LATE: [u64; 5] = [0, 250, 0, 120, 200];
    let mut run = started(PlaceId::SataSsd, write(100 * GB));
    run.apply(&[step(START, 100 * GB, Duration::from_hours(2))]);
    for (second, late) in (1..=3_700).zip(LATE.into_iter().cycle()) {
        for quarter in 0..3 {
            let at = (second - 1) * 1_000 + 260 + quarter * 240;
            assert!(!tell(&mut run, at, EventKind::Live(Some(second * MB))));
        }
        let at = second * 1_000 + late;
        assert!(tell(&mut run, at, EventKind::Second(20 * MB)), "{second}");
    }
    assert!(is_near(now(&run), 3_700.0 / 5_000.0), "{}", now(&run));
}

/// The counters never come back: the time and the box go on once a second, and nothing is said of the amount.
#[test]
fn a_gap_grows_while_it_goes_on() {
    let mut run = started(PlaceId::SataSsd, write(100 * GB));
    run.apply(&[step(START, 100 * GB, TWO_MINUTES)]);
    for second in 1..=12 {
        tell(&mut run, second * 1_000, EventKind::Second(500 * MB));
    }
    for second in 13..=40 {
        assert!(tell(&mut run, second * 1_000, unseen(1_000)), "{second}");
        assert!(is_near(now(&run), of_two_minutes(second)), "{second}");
    }
    let page = progress(&run);
    assert_eq!(page.sentence, "Writing one long stream.");
    assert_eq!(page.elapsed, "40 s");
    assert!(is_near(page.fraction, 40.0 / 120.0));
    let card = curve(&run);
    assert!(!card.graph.summary.contains("The drive wrote"));
    let last = card.graph.nearest(1.0).expect("the gap");
    let readout = card.graph.readout(last).expect("its values");
    assert_eq!(readout.title, "\u{2066}12 s–40 s\u{2069}");
    assert!(readout.rows.iter().all(|(_, value)| value == "—"));
}

fn of_two_minutes(second: u64) -> f64 {
    f64::from(u32::try_from(second).expect("a small number")) / 120.0
}

/// Gaps of less than a second that follow each other fast: one is drawn, the others wait for the next second, and what
/// waits is drawn when the write ends.
#[test]
fn what_comes_within_a_second_waits() {
    let mut run = started(PlaceId::SataSsd, write(100 * GB));
    run.apply(&[step(START, 100 * GB, TWO_MINUTES)]);
    for second in 1..=3 {
        assert!(tell(&mut run, second * 1_000, EventKind::Second(500 * MB)));
    }
    let made = [3_900, 4_150, 4_400, 4_650].map(|at| tell(&mut run, at, unseen(250)));
    assert_eq!(made, [true, false, false, false]);
    let drawn = curve(&run).graph.summary.clone();
    assert!(tell(&mut run, 5_700, EventKind::Second(500 * MB)));
    assert_ne!(curve(&run).graph.summary, drawn);

    assert!(!tell(&mut run, 5_900, unseen(200)));
    let waits = now(&run);
    let end = WriteEnd {
        by: EndedBy::Time,
        after: Duration::from_millis(5_950),
    };
    assert!(tell(&mut run, 5_950, EventKind::WriteEnded(end)));
    assert!(now(&run) > waits);
    // From here on the time is the one that the runner took.
    tell(&mut run, 6_700, EventKind::CleaningUp);
    assert_eq!(progress(&run).elapsed, "6 s");
}

/// A second attempt has its own limits, time and seconds.
#[test]
fn another_attempt_starts_over() {
    let mut run = started(PlaceId::SataSsd, write(5 * GB));
    run.apply(&[step(START, 5 * GB, TWO_MINUTES)]);
    tell(&mut run, 1_000, EventKind::Second(500 * MB));
    assert!(is_near(progress(&run).fraction, 1.0 / 120.0));
    let again = START + 2 * SECOND;
    run.apply(&[step(again, 5 * GB, Duration::from_secs(90))]);
    let page = progress(&run);
    assert!(is_near(page.fraction, 0.0) && is_near(now(&run), 0.0));
    assert_eq!(page.sentence, "Writing one long stream.");
    assert_eq!(page.left, "Stops after 1 min 30 s, or at 5 GB");
    assert!(tell(&mut run, 3_000, EventKind::Second(500 * MB)));
}

/// A stop is said at once, and no longer what ends the test.
#[test]
fn a_sustained_write_that_stops_keeps_what_was_written() {
    let mut run = started(PlaceId::SataSsd, write(5 * GB));
    run.apply(&[step(START, 5 * GB, TWO_MINUTES)]);
    tell(&mut run, 1_000, EventKind::Second(500 * MB));
    run.ask_to_stop();
    let page = progress(&run);
    assert_eq!(page.doing, Doing::Stopping);
    assert_eq!(page.sentence, "Stopping. What was written so far is kept.");
    assert_eq!((&*page.left, &*page.now), ("", "Stopping"));
    assert_eq!(page.speed, None);
    // What fio still writes is drawn.
    tell(&mut run, 1_100, EventKind::StopAsked(StopFor::User));
    assert!(tell(&mut run, 2_000, EventKind::Second(100 * MB)));
    assert_eq!(curve(&run).graph.nearest(1.0), Some(1));
}

/// Without the counters of the drive the demo makes up no seconds.
#[test]
fn a_run_without_counters_has_no_seconds() {
    let ground = Ground::of(&Hardware::new(Computer::Desktop).root());
    let place = PlaceId::SataSsd;
    let seconds = |evidence| {
        let run = ground.run(place, sustained_write(), evidence, AS_USUAL);
        let mut run = run.expect("a run");
        run.finish();
        run.state().seconds.clone()
    };
    assert_eq!(seconds(Evidence::Unknown), Vec::<u64>::new());
    let (alone, shared) = (seconds(Evidence::Counted), seconds(Evidence::Shared));
    assert_eq!(alone.len(), 120);
    assert_eq!(shared.len(), 120);
    // The drive counts what others write, too.
    assert_eq!(shared[0], alone[0] + alone[0] / 4);
}
