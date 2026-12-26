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

//! What is said of a sustained write that has ended, at each place that says it: they agree, and none claims more
//! than was measured.

use std::{collections::BTreeMap, fs, path::Path};

use bench::{
    analysis::{Course, course},
    event::{
        End, EndedBy, EventKind, Failure, How, Leftover, Measurement, RunEvent, StopFor, WriteEnd,
        Written,
    },
    fio::{Engine, Processor, Report},
    record::{Recorder, RunInfo, Timing, load_from},
    runner::Finished,
    schedule::{Action, Folder, Job, Step, Work},
    test::{Amount, GIB, MIB, SustainedWrite, Test},
    verify::{Check, Counted, Trust, Unverified},
};
use machine::{Snapshot, counters::Counters};

use super::*;
use crate::{
    answer::Answer,
    cli::last_line_of_json,
    history::{History, PastRun},
    live_run::LiveRun,
    place_entry::entries,
    result_view::ResultView,
    run_view::{Card, Notification, RunView},
    subject::Subject,
    test_machine::{computer, plug_in},
    test_records::copy_into,
    words::{place::main_result, summary::lines},
};

const MB: u64 = 1_000_000;
const GB: u64 = 1_000 * MB;
const SECOND: Duration = Duration::from_secs(1);
const NOW_MS: u64 = 1_798_000_000_000;

/// A sustained write as the runner tells it.
#[derive(Clone, Debug)]
struct Write {
    asked: u64,
    limits: Limits,
    /// What is told until fio is asked to end, or ends.
    until: Vec<EventKind>,
    stop: Option<StopFor>,
    /// What is told after that.
    then: Vec<EventKind>,
    by: EndedBy,
    /// Whether fio gave a report, and what the counters say of it.
    report: Option<Trust>,
    how: How,
}

fn seconds(speeds: &[u64]) -> Vec<EventKind> {
    speeds.iter().copied().map(EventKind::Second).collect()
}

const fn gap(milliseconds: u64, bytes: Option<u64>) -> EventKind {
    EventKind::Unseen {
        time: Duration::from_millis(milliseconds),
        bytes,
    }
}

const fn blocks(bytes: u64) -> u64 {
    bytes - bytes % MIB
}

impl Write {
    /// One of `speeds` that ended `by` one of its own ends.
    fn new(speeds: &[u64], amount: u64, by: EndedBy) -> Self {
        Self {
            asked: amount,
            limits: Limits {
                time: Duration::from_mins(2),
                bytes: blocks(amount),
            },
            until: seconds(speeds),
            stop: None,
            then: Vec::new(),
            by,
            report: Some(Trust::Verified),
            how: How::Finished,
        }
    }

    /// The one of the recorded curve `name`, which is asked to end as soon as its drop is certain.
    fn with_drop(name: &str) -> Self {
        let curves: BTreeMap<String, Vec<u64>> =
            serde_json::from_str(include_str!("../../bench/tests/testdata/runs/curves.json"))
                .expect("the curves");
        let curve = &curves[name];
        let is_certain = |end: &usize| matches!(course(&curve[..*end]), Course::Dropped(_));
        let end = (0..curve.len()).find(is_certain).expect("a drop");
        Self {
            stop: Some(StopFor::Drop),
            ..Self::new(&curve[..end], 1_600 * MB, EndedBy::Drop)
        }
    }

    fn steady() -> Self {
        Self::new(&[460 * MB; 120], 200 * GB, EndedBy::Time)
    }

    fn stopped(self) -> Self {
        Self {
            stop: Some(StopFor::User),
            by: EndedBy::User,
            how: How::Stopped,
            ..self
        }
    }

    fn failed(self) -> Self {
        Self {
            by: EndedBy::Error,
            report: None,
            how: How::Failed(Failure::Unplugged),
            ..self
        }
    }

    fn test(&self) -> Test {
        let write = SustainedWrite::new(self.limits.time, Amount::Bytes(self.asked));
        Test {
            kind: Kind::SustainedWrite(write.expect("a test")),
            limit: None,
        }
    }

    fn events(&self) -> Vec<RunEvent> {
        let job = Job {
            folder: Folder::Drive,
            shape: SustainedWrite::SHAPE,
            file_bytes: self.limits.bytes,
            work: Work::Write {
                amount: self.limits.bytes,
                at_most: self.limits.time,
            },
        };
        let mut events = Vec::new();
        let mut at = Duration::ZERO;
        let mut say = |after: Duration, kind| {
            at += after;
            events.push(RunEvent { at, kind });
        };
        say(
            Duration::ZERO,
            EventKind::Step {
                number: 1,
                step: Step {
                    round: 1,
                    action: Action::Run(job),
                },
            },
        );
        let (mut took, mut counted) = (Duration::ZERO, 0);
        for (is_last, part) in [(false, &self.until), (true, &self.then)] {
            for kind in part {
                let after = if let EventKind::Second(bytes) = kind {
                    counted += bytes;
                    SECOND
                } else if let EventKind::Unseen { time, .. } = kind {
                    *time
                } else {
                    panic!("{kind:?}")
                };
                took += after;
                say(after, kind.clone());
            }
            if !is_last && let Some(what_for) = self.stop {
                if what_for == StopFor::User {
                    say(Duration::ZERO, EventKind::Stopping);
                }
                say(Duration::ZERO, EventKind::StopAsked(what_for));
            }
        }
        let ended = WriteEnd {
            by: self.by,
            after: took,
        };
        say(Duration::ZERO, EventKind::WriteEnded(ended));
        let bytes = blocks(counted);
        if let Some(trust) = self.report {
            say(
                Duration::ZERO,
                EventKind::Measured(Box::new(measured(job, bytes, took, trust))),
            );
        }
        say(Duration::ZERO, EventKind::CleaningUp);
        say(Duration::ZERO, EventKind::CleanedUp(Leftover::None));
        let end = End {
            how: self.how.clone(),
            after: took,
            written: Written {
                bytes: if self.report.is_some() { bytes } else { 0 },
                is_incomplete: self.report.is_none(),
            },
            limit: None,
            on_drive: None,
        };
        say(Duration::ZERO, EventKind::Ended(end));
        events
    }

    /// Its record in the directory `runs`, on the stick of a real one.
    fn record(&self, runs: &Path) -> std::path::PathBuf {
        let real = tempfile::tempdir().expect("a directory");
        let real = load_from(&copy_into(real.path())["stick-sustained"]).expect("a record");
        let mut place = real.info.place;
        place.label = Some("KINGSTON".to_owned());
        let info = RunInfo::new(
            real.info.id,
            real.info.started_unix_ms,
            self.test(),
            place,
            real.info.drive,
            real.info.versions,
        );
        let mut recorder = Recorder::create(runs, &info, Timing::Always).expect("a record");
        for event in self.events() {
            recorder.record(&event).expect("a line");
        }
        recorder
            .finish()
            .1
            .expect("its end")
            .expect("a record that is kept")
    }
}

fn measured(job: Job, bytes: u64, time: Duration, trust: Trust) -> Measurement {
    let moved = Counters {
        read_bytes: 0,
        written_bytes: bytes,
        busy_milliseconds: 0,
    };
    Measurement {
        round: 1,
        job,
        engine: Engine::IoUring,
        report: Report {
            fio: "fio-3.43".to_owned(),
            error: 0,
            bytes,
            time,
            bytes_per_second: bytes / time.as_secs().max(1),
            requests_per_second: 100.0,
            latency: Some(Duration::from_millis(70)),
            latency_99: None,
            processor: Processor {
                user: 1.0,
                system: 2.0,
            },
        },
        counted: Ok(Counted {
            moved,
            elapsed: time,
        }),
        check: Check {
            trust,
            other_activity: false,
            limited_by_processor: false,
        },
    }
}

/// What each place says of a write.
#[derive(Debug)]
struct Said {
    page: Answer,
    /// The card with the graph, which needs a second.
    card: Option<WriteCurve>,
    row: String,
    notification: String,
    text: Vec<String>,
    json: serde_json::Value,
}

impl Said {
    fn of(write: &Write) -> Self {
        let directory = tempfile::tempdir().expect("a directory");
        let record = write.record(directory.path());
        let loaded = load_from(&record).expect("a record");
        assert!(!loaded.is_damaged, "{write:?}");
        let finished = Finished {
            info: loaded.info,
            state: loaded.state,
            record: None,
        };

        // The page, from the events alone.
        let mut machine = computer("/home/alex/podokes".as_ref());
        plug_in(&mut machine, true);
        let base = tempfile::tempdir().expect("a directory");
        let root = machine.build_in(base.path()).expect("the computer");
        let places = entries(&root, &Snapshot::read(&root, "/home/alex/podokes"), None);
        let stick = places.iter().find(|entry| entry.name == "KINGSTON");
        let past = History::default();
        let stick = stick.expect("the stick");
        let run = LiveRun::new(stick, write.test(), &past.of(stick).runs, NOW_MS);
        let mut run = run.expect("a test that can run");
        run.apply(&write.events());
        let page = RunView::of(&run, true, NOW_MS, true);
        let Card::Over(answer) = page.card else {
            panic!("it goes on");
        };
        let page_card = page.write;

        // The dialog of the history, from the record.
        let dialog = ResultView::of(load_from(&record).expect("a record"), NOW_MS, true);
        let dialog = dialog.expect("it has ended");
        assert_eq!(dialog.answer.sentence, answer.sentence);
        assert_eq!(dialog.answer.figures, answer.figures);
        assert_eq!(dialog.answer.title, answer.title);
        // The hints are of the two drives, which are not the same one.
        let of_the_test = |answer: &Answer| {
            let mut notes = answer.notes.clone();
            notes.retain(|note| !matches!(note.glyph, Glyph::Plug | Glyph::Lock));
            notes
        };
        assert_eq!(of_the_test(&dialog.answer), of_the_test(&answer));
        assert_eq!(dialog.write.as_ref(), page_card.as_deref());
        Self {
            page: *answer,
            card: dialog.write,
            row: row(&record),
            notification: Notification::of(&run).body,
            text: lines(&finished, false),
            json: serde_json::from_str(&last_line_of_json(&finished)).expect("JSON"),
        }
    }

    fn card(&self) -> &WriteCurve {
        self.card.as_ref().expect("its card")
    }

    /// The course by the JSON of the command line.
    fn course(&self) -> &serde_json::Value {
        &self.json["end"]["results"]["sustained"]["course"]
    }

    /// Whether any place names a drop or its absence. They all do or none.
    fn names_course(&self) -> bool {
        const NAMES: [&str; 6] = [
            "No slowdown",
            " the speed fell from ",
            " before the drop",
            "Shaded after the drop",
            "; the ",
            "too short to see",
        ];
        let says = |text: &str| NAMES.iter().any(|name| text.contains(name));
        let page = format!("{:?}", self.page);
        let is_named = says(&page);
        assert_eq!(self.page.sentence.is_some(), is_named, "{page}");
        assert_eq!(says(&self.row), is_named, "{}", self.row);
        assert_eq!(says(&self.notification), is_named, "{}", self.notification);
        assert_eq!(says(&self.text.join(" ")), is_named, "{:?}", self.text);
        assert_eq!(!self.course().is_null(), is_named, "{}", self.json);
        if let Some(card) = &self.card {
            let graph = &card.graph;
            let has_fall = graph
                .curve
                .as_ref()
                .is_some_and(|curve| curve.fall.is_some());
            assert!(is_named || !has_fall && !says(&graph.summary) && !says(&card.caption));
        }
        is_named
    }

    fn notes(&self) -> Vec<&str> {
        self.card().notes.iter().map(|note| &*note.text).collect()
    }

    /// The numbers and the lines of the three figures.
    fn figures(&self) -> Vec<(String, &str)> {
        let figures = self.page.figures.iter();
        figures
            .map(|figure| {
                let unit = figure.unit.iter().map(|unit| format!(" {unit}"));
                (
                    figure.number.clone() + &unit.collect::<String>(),
                    &*figure.line,
                )
            })
            .collect()
    }
}

fn row(record: &Path) -> String {
    main_result(&PastRun::of(load_from(record).expect("a record")).expect("it has ended"))
}

/// The three ends of the test, its other ends, and what every place says of each.
#[test]
fn every_ending_has_its_sentence_everywhere() {
    let limits = "The limit was 2 minutes, up to ";
    let steady = [460 * MB; 120];
    let by = |by| Write::new(&steady[..90], 100 * GB, by);
    let late = [[500 * MB; 100].as_slice(), &[100 * MB; 20]].concat();
    for (write, sentence, about) in [
        (
            Write::with_drop("stick"),
            "After about 170 MB the speed fell from 19.9 to 7.1 MB/s.",
            Some(format!("{limits}1.6 GB; the slowdown was certain first.")),
        ),
        (
            Write::steady(),
            "No slowdown within 2 minutes (55 GB).",
            Some(format!("{limits}200 GB; the time came first.")),
        ),
        (
            Write::new(&[544 * MB; 94], 51 * GB, EndedBy::Amount),
            "No slowdown within 51 GB (1 min 34 s).",
            Some(format!("{limits}51 GB; the amount came first.")),
        ),
        (
            by(EndedBy::AmountAndTime),
            "No slowdown within 1 min 30 s (41 GB).",
            Some(format!("{limits}100 GB.")),
        ),
        (
            by(EndedBy::Unknown),
            "No slowdown within 1 min 30 s (41 GB).",
            Some(format!("{limits}100 GB.")),
        ),
        (
            Write {
                how: How::LimitReached,
                ..by(EndedBy::RunLimit)
            },
            "No slowdown within 1 min 30 s (41 GB).",
            Some(format!("{limits}100 GB.")),
        ),
        (
            Write::new(&[500 * MB; 5], 2_500 * MB, EndedBy::Amount),
            "The test was too short to see a slowdown.",
            Some(format!("{limits}2.5 GB; the amount came first.")),
        ),
        (
            Write::new(&late, 200 * GB, EndedBy::Time),
            "No slowdown within 2 minutes (52 GB).",
            Some(format!("{limits}200 GB; the time came first.")),
        ),
        (
            Write::new(&steady[..48], 200 * GB, EndedBy::User).stopped(),
            "Stopped after 48 s and 22 GB. No slowdown until then.",
            None,
        ),
        (
            Write {
                report: None,
                ..Write::steady().stopped()
            },
            "Stopped after 2 min. No slowdown until then.",
            None,
        ),
        (
            Write::new(&steady[..5], 200 * GB, EndedBy::User).stopped(),
            "Stopped after 5 s and 2.3 GB. The test was too short to see a slowdown.",
            None,
        ),
        (
            Write::with_drop("stick").stopped(),
            "Stopped after 34 s and 350 MB. After about 170 MB the speed fell from 19.9 to 7.1 MB/s.",
            None,
        ),
    ] {
        let said = Said::of(&write);
        assert_eq!(said.page.sentence.as_deref(), Some(sentence));
        assert_eq!(said.page.about_figures, about, "{sentence}");
        assert!(said.names_course(), "{sentence}");
        let clause = sentence.trim_end_matches('.');
        assert_eq!(said.row, clause);
        let told = format!("KINGSTON on DataTraveler 2.0: {sentence}");
        assert_eq!(said.notification, told);
        assert!(
            said.text.iter().any(|line| line == sentence),
            "{:?}",
            said.text
        );
        assert!(said.card().graph.summary.contains(sentence));
        let has_dropped = sentence.contains(" the speed fell from ");
        assert_eq!(said.card().caption == "Shaded after the drop", has_dropped);
        let too_late = "The speed fell in the last seconds, too briefly to tell.";
        let is_late = sentence.contains("(52 GB)");
        assert_eq!(said.notes().contains(&too_late), is_late, "{sentence}");
        assert_eq!(said.text.iter().any(|line| line == too_late), is_late);
        let title = match write.how {
            How::Stopped => "Sustained Write Stopped",
            How::LimitReached => "Sustained Write Ended at Its Limit",
            How::Finished | How::Failed(_) => "Sustained Write Finished",
        };
        assert_eq!((&*said.page.title, &said.page.body), (title, &None));
    }
}

#[test]
fn the_figures_are_those_of_the_test() {
    let drop = Said::of(&Write::with_drop("stick"));
    assert_eq!(
        drop.figures(),
        [
            ("10.4 MB/s".to_owned(), "19.9 before the drop, 7.1 after"),
            ("350 MB".to_owned(), "Limit 1.6 GB"),
            ("34 s".to_owned(), "Limit 2 min"),
        ]
    );
    let trust = "The drive’s own counters confirm that the data went to the drive.";
    assert_eq!(drop.page.notes[0].text, trust);
    let steady = Said::of(&Write::steady());
    assert_eq!(
        steady.figures(),
        [
            ("460 MB/s".to_owned(), "Over the whole run"),
            ("55 GB".to_owned(), "Limit 200 GB"),
            ("2 min".to_owned(), "Limit 2 min"),
        ]
    );
    let doubted = Said::of(&Write {
        report: Some(Trust::NotVerified(Unverified::NoCounters)),
        ..Write::steady()
    });
    assert_eq!(doubted.figures()[0].1, "Over the whole run · not verified");
    assert!(doubted.notification.ends_with("(55 GB). Not verified."));

    // Only fio knows what is the test's own.
    let without = Said::of(&Write {
        report: None,
        ..Write::steady().stopped()
    });
    assert_eq!(
        without.figures(),
        [
            ("—".to_owned(), ""),
            ("—".to_owned(), "Limit 200 GB"),
            ("2 min".to_owned(), "Limit 2 min"),
        ]
    );
    let note = "The drive counted 55 GB in this time, from every program. Writes of other programs would be in the curve.";
    assert_eq!(without.notes(), [note]);
    assert!(without.text.iter().any(|line| line == note));
    assert!(steady.notes().is_empty(), "{:?}", steady.notes());
}

/// A gap in the middle of the first 40 s of `write`, whose bytes are known or not.
fn with_gap(write: Write, bytes: Option<u64>) -> Write {
    let mut until = write.until;
    until.insert(20, gap(1_400, None));
    until.insert(21, gap(1_300, bytes));
    Write { until, ..write }
}

/// A value from memory, and a gap before the request to end: no place names a drop, nor that there was none.
#[test]
fn nothing_is_concluded_without_the_evidence() {
    for control in [
        Write::with_drop("stick"),
        Write::steady(),
        Write::with_drop("stick").stopped(),
        Write::steady().stopped(),
    ] {
        assert!(Said::of(&control).names_course(), "the control");
        let from_memory = Write {
            report: Some(Trust::NotFromDrive),
            ..control.clone()
        };
        let said = Said::of(&from_memory);
        assert!(!said.names_course());
        assert_eq!(said.row, "Slowdown not known");
        let figure = &said.page.figures[0];
        assert!(figure.is_struck);
        assert_eq!(figure.line, "Not from the drive");
        assert!(!said.page.notes[0].text.contains("table"));

        for bytes in [None, Some(50 * MB)] {
            let said = Said::of(&with_gap(control.clone(), bytes));
            assert!(!said.names_course());
            assert_eq!(said.row, "Slowdown not known");
            let note = "The drive’s counters could not be read for 3 seconds, so whether the speed fell is not known.";
            assert_eq!(said.notes(), [note]);
            assert!(said.text.iter().any(|line| line == note), "{:?}", said.text);
            let end = if control.how == How::Stopped {
                "KINGSTON on DataTraveler 2.0: stopped early."
            } else {
                "KINGSTON on DataTraveler 2.0: finished, but whether the speed fell is not known."
            };
            assert_eq!(said.notification, end);
            assert_eq!(said.page.figures[0].line, "Over the whole run");
        }
    }
}

/// The counters failed as soon as the write began: there is no second, so no graph with its notes. The reason and the
/// other notes stand with the answer then, as on the command line.
#[test]
fn without_a_second_the_answer_has_the_notes() {
    let note = "The drive’s counters could not be read for 100 seconds, so whether the speed fell is not known.";
    let control = Write::steady();
    for trust in [Trust::Verified, Trust::NotVerified(Unverified::NoCounters)] {
        let write = Write {
            until: vec![gap(100_000, None)],
            report: Some(trust),
            ..control.clone()
        };
        for write in [write.clone(), write.stopped()] {
            let said = Said::of(&write);
            assert_eq!(said.card, None);
            assert!(!said.names_course());
            assert_eq!(said.row, "Slowdown not known");
            assert_eq!(said.page.figures.len(), 3);
            let notes = said.page.notes.iter().filter(|other| other.text == note);
            assert_eq!(notes.count(), 1, "{:?}", said.page.notes);
            assert!(said.text.iter().any(|line| line == note), "{:?}", said.text);
        }
    }
    // With its graph they stand below it, and nowhere else.
    let said = Said::of(&with_gap(control, None));
    assert!(
        said.notes()
            .iter()
            .any(|text| text.contains("could not be read"))
    );
    let of_the_page = format!("{:?}", said.page.notes);
    assert!(!of_the_page.contains("could not be read"), "{of_the_page}");
}

/// A sustained write of format 1 in a place without counters.
#[test]
fn an_old_record_without_a_second_says_why_nothing_is_known() {
    let directory = tempfile::tempdir().expect("a directory");
    let record = &copy_into(directory.path())["stick-sustained"];
    let path = record.join("journal.jsonl");
    let journal = fs::read_to_string(&path).expect("its journal");
    let lines = journal.split_inclusive('\n');
    let without: String = lines.filter(|line| !line.contains("\"second\"")).collect();
    fs::write(path, without).expect("the changed journal");
    change(record, |end| {
        end["results"]["sustained"] = serde_json::Value::Null;
    });
    let loaded = load_from(record).expect("a record");
    assert_eq!(loaded.state.coverage, Coverage::NotFollowed);
    let view = ResultView::of(loaded, NOW_MS, true).expect("it has ended");
    assert_eq!((view.answer.sentence, view.write), (None, None));
    let note = "The drive’s counters could not be read all the time, so whether the speed fell is not known.";
    let notes = view.answer.notes.iter().filter(|other| other.text == note);
    assert_eq!(notes.count(), 1, "{:?}", view.answer.notes);
}

/// The note counts the time before the request alone, also of a gap that begins right after it.
#[test]
fn a_gap_directly_after_the_request_is_not_counted() {
    let write = with_gap(Write::steady().stopped(), None);
    let before = Said::of(&write);
    let after = Said::of(&Write {
        then: vec![gap(2_000, None)],
        ..write.clone()
    });
    let mut open = write;
    open.until.push(gap(2_000, None));
    open.then = vec![gap(4_000, None)];
    let open = Said::of(&open);
    let note = |seconds| {
        format!(
            "The drive’s counters could not be read for {seconds} seconds, so whether the speed fell is not known."
        )
    };
    assert_eq!(before.notes(), [&*note(3)]);
    assert_eq!(after.notes(), [&*note(3)]);
    assert_eq!(open.notes(), [&*note(5)]);
}

/// While fio finishes its last requests the counters can fail without taking anything away: the gap is only shown.
#[test]
fn a_gap_after_the_request_takes_nothing_away() {
    for control in [Write::with_drop("stick"), Write::steady().stopped()] {
        let write = Write {
            then: vec![gap(1_500, None), EventKind::Second(5 * MB)],
            ..control.clone()
        };
        let said = Said::of(&write);
        assert!(said.names_course());
        let of_the_control = Said::of(&control).notes().len();
        assert_eq!(said.notes().len(), of_the_control, "{:?}", said.notes());
        let last = said.card().tens.last().expect("a row");
        assert_eq!((last.speed, last.written), (None, None));
        let graph = &said.card().graph;
        let whole = f64::from(u32::try_from(control.until.len()).expect("some seconds"));
        let index = graph
            .nearest((whole + 0.7) / (whole + 2.5))
            .expect("the gap");
        assert_eq!(graph.readout(index).expect("its values").rows[0].1, "—");
    }
}

#[test]
fn a_test_that_failed_names_a_drop_and_nothing_else() {
    let steady = Said::of(&Write::steady().failed());
    assert_eq!(steady.page.sentence, None);
    assert_eq!(
        steady.card().caption,
        "The speed as measured, with its swings"
    );
    let drop = Said::of(&Write::with_drop("stick").failed());
    let sentence = "After about 170 MB the speed fell from 19.9 to 7.1 MB/s.";
    assert_eq!(drop.page.sentence.as_deref(), Some(sentence));
    assert!(drop.text.iter().any(|line| line == sentence));
    for said in [steady, drop] {
        assert_eq!(said.page.title, "The Drive Was Unplugged");
        assert_eq!(said.row, "Drive Was Unplugged");
        assert_eq!(
            said.notification,
            "KINGSTON on DataTraveler 2.0: the drive was unplugged."
        );
        assert_eq!(said.page.about_figures, None);
        assert!(!format!("{:?}", said.page).contains("Verified"));
        let body = said.page.body.expect("what happened");
        assert!(!body.contains("values"), "{body}");
    }
}

/// Changes the end of `record`.
fn change(record: &Path, change: impl Fn(&mut serde_json::Value)) {
    let path = record.join("result.json");
    let text = fs::read(&path).expect("its end");
    let mut end = serde_json::from_slice(&text).expect("JSON");
    change(&mut end);
    fs::write(path, end.to_string()).expect("the changed end");
}

/// An end that cannot be read or says something else than the journal: the page of the history, its row and its note
/// say that the record is damaged, and name neither a drop nor its absence.
#[test]
fn a_damaged_record_names_neither() {
    for write in [Write::with_drop("stick"), Write::steady()] {
        for damage in 0..3 {
            let directory = tempfile::tempdir().expect("a directory");
            let record = write.record(directory.path());
            assert!(!row(&record).starts_with("Slowdown not known"));
            match damage {
                0 => fs::write(record.join("result.json"), "{").expect("a cut end"),
                1 => change(&record, |end| {
                    end["results"]["sustained"]["end"]["by"] = "amount".into();
                }),
                _ => change(&record, |end| {
                    end["results"]["sustained"]["course"] = "no_drop".into();
                    end["results"]["sustained"]["seconds"] = 12.into();
                }),
            }
            assert_eq!(row(&record), "Slowdown not known", "{damage}");
            let loaded = load_from(&record).expect("a record");
            assert!(loaded.is_damaged, "{damage}");
            let view = ResultView::of(loaded, NOW_MS, true).expect("it has ended");
            assert_eq!(view.answer.sentence, None);
            let note = &view.answer.notes[0];
            assert_eq!(note.lead.as_deref(), Some("Damaged:"));
            assert!(
                note.text
                    .ends_with("So whether the speed fell is not said."),
                "{}",
                note.text
            );
            let limit = view.answer.about_figures.expect("the limits");
            assert!(limit.ends_with(" GB."), "{limit}");
            let card = view.write.expect("its card");
            assert!(card.graph.curve.expect("a curve").fall.is_none());
            assert_eq!(card.notes, []);
        }
    }
}

/// A write with its drop and one without, of which only a part of the journal is left, with its end and without: the
/// course is told of the whole alone, and what is left never has more seconds.
#[test]
fn a_record_cut_at_any_line_names_no_course() {
    for write in [Write::with_drop("stick"), Write::steady()] {
        let directory = tempfile::tempdir().expect("a directory");
        let record = write.record(directory.path());
        let journal = record.join("journal.jsonl");
        let whole = fs::read_to_string(&journal).expect("its journal");
        let lines: Vec<&str> = whole.split_inclusive('\n').collect();
        for has_end in [true, false] {
            if !has_end {
                fs::remove_file(record.join("result.json")).expect("its end is gone");
            }
            for cut in 0..=lines.len() {
                let half = lines.get(cut).map_or("", |line| &line[..line.len() / 2]);
                for rest in ["", half] {
                    fs::write(&journal, lines[..cut].concat() + rest).expect("a cut");
                    let loaded = load_from(&record).expect("a record");
                    let (is_damaged, state) = (loaded.is_damaged, loaded.state.clone());
                    let is_whole = cut == lines.len();
                    let view = ResultView::of(loaded, NOW_MS, true).expect("it has ended");
                    // Without its end the test has died: what it had found by then stands, if that is a drop.
                    let has_drop = matches!(state.course(), Some(Course::Dropped(_)));
                    let names = is_whole || !has_end && has_drop;
                    assert_eq!(
                        view.answer.sentence.is_some(),
                        names,
                        "{cut} of {}, {has_end}",
                        lines.len()
                    );
                    assert!(
                        names
                            || !is_damaged
                            || view
                                .answer
                                .about_figures
                                .is_none_or(|about| !about.contains(';'))
                    );
                    let rows = view.write.map_or(0, |card| card.tens.len());
                    assert_eq!(rows, state.seconds.len().div_ceil(10));
                    let row = row(&record);
                    assert!(is_whole || !row.contains("No slowdown within"), "{row}");
                }
            }
        }
    }
}

/// The curve of a real hard disk, which swings, and one that falls after 10 s: with fewer than 30 s that is no swing.
#[test]
fn a_curve_that_swings_is_called_uneven() {
    let swings: Vec<u64> = (0..120).map(|second| (70 + second % 7 * 10) * MB).collect();
    let uneven = "the speed swings a lot from one second to the next.";
    let said = Said::of(&Write::new(&swings, 100 * GB, EndedBy::Time));
    assert_eq!(said.notes(), [uneven]);
    let drop = Said::of(&Write::with_drop("stick"));
    let with_levels = format!("{uneven} The sentence gives the level around which it moves.");
    assert_eq!(drop.notes(), [&*with_levels]);
    let said_there = "The speed went up and down during the test.";
    assert!(drop.text.iter().any(|line| line == said_there));

    let short = Said::of(&Write::new(&swings[..29], 100 * GB, EndedBy::User).stopped());
    assert_eq!(short.notes(), Vec::<&str>::new());
    assert!(!short.text.iter().any(|line| line == said_there));
}

/// The runner had less room than was asked for. That a job is of whole blocks is no reason to say so.
#[test]
fn the_card_says_what_limited_the_amount_and_where_it_was_written() {
    let less = Write {
        limits: Limits {
            time: Duration::from_mins(2),
            bytes: blocks(9 * GB),
        },
        ..Write::new(&[90 * MB; 100], 12 * GB, EndedBy::Amount)
    };
    let text = "KINGSTON had 10 GB free, so the test wrote at most 9 GB, keeping 10 % of it free.";
    assert_eq!(Said::of(&less).notes(), [text]);

    let directory = tempfile::tempdir().expect("a directory");
    let mut loaded = load_from(&less.record(directory.path())).expect("a record");
    let mut subject = Subject::of_record(&loaded.info);
    subject.is_btrfs = true;
    loaded.info.test.limit = Some(bench::limit::RunLimit::new(GIB, SECOND).expect("a limit"));
    let card = curve(Measured {
        subject: &subject,
        test: loaded.info.test,
        state: &loaded.state,
        is_running: false,
        is_damaged: false,
    });
    let notes = card.expect("the card").notes;
    let leads: Vec<Option<&str>> = notes.iter().map(|note| note.lead.as_deref()).collect();
    assert_eq!(
        leads,
        [Some("Btrfs:")],
        "the limit of the run has its own note"
    );
}

/// Those of format 1 say which limit ended them, and that nothing is known of gaps.
#[test]
fn the_writes_of_real_drives_have_their_answer() {
    let directory = tempfile::tempdir().expect("a directory");
    let records = copy_into(directory.path());
    for (name, sentence) in [
        ("stick-sustained", "No slowdown within 2 minutes (15 GB)."),
        ("hdd-sustained", "No slowdown within 2 minutes (13 GB)."),
    ] {
        assert_eq!(row(&records[name]), sentence.trim_end_matches('.'));
        let loaded = load_from(&records[name]).expect("a record");
        let view = ResultView::of(loaded, NOW_MS, true).expect("it has ended");
        assert_eq!(view.answer.sentence.as_deref(), Some(sentence));
        let about = view.answer.about_figures.expect("the limits");
        assert!(about.ends_with(" GB; the time came first."), "{about}");
        let card = view.write.expect("its card");
        assert_eq!(card.tens.len(), 12);
        let notes: Vec<&str> = card.notes.iter().map(|note| &*note.text).collect();
        assert_eq!(
            notes,
            [
                "This result is from an older version, which did not record whether the drive’s counters could be read all the time."
            ]
        );
    }
}
