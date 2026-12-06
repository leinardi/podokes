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

//! A sustained write on the window while it runs: how often its graph is drawn, and what a stop and a close leave.

use std::collections::BTreeMap;

use bench::{
    analysis::Course,
    event::{EndedBy, EventKind, RunEvent, WriteEnd},
    schedule::{Action, Folder, Job, Step, Work},
    test::Test,
};

use super::*;
use crate::words::format::{amount, unbroken};

const MB: u64 = 1_000_000;
const TWO_HOURS: Duration = Duration::from_hours(2);

/// A fio that writes 20 MB four times a second until it is stopped.
const WRITING: &str = "trap 'answer 60000000 3000; exit 128' TERM
while :; do count write 20480000; sleep 0.25; done";

/// A test that is told by hand, so that hours of it pass in a moment.
struct Told {
    bed: Bed,
    /// Its time.
    now: Duration,
    along: f64,
}

impl Told {
    /// A sustained write of two hours whose fio has just started.
    fn new() -> Self {
        let bed = Bed::new(WORK);
        let write = SustainedWrite::new(TWO_HOURS, Amount::Bytes(1_600 * MB)).expect("a test");
        let test = Test {
            kind: Kind::SustainedWrite(write),
            limit: None,
        };
        let entry = {
            let shell = bed.app.shell();
            let mut entries = shell.seen().entries.iter();
            let entry = entries.find(|entry| entry.name == "KINGSTON");
            entry.cloned().expect("the stick")
        };
        bed.app.test_started(entry, test, Box::new(|| {}));
        let job = Job {
            folder: Folder::Drive,
            shape: SustainedWrite::SHAPE,
            file_bytes: 1_600 * MB,
            work: Work::Write {
                amount: 1_600 * MB,
                at_most: TWO_HOURS,
            },
        };
        let step = Step {
            round: 1,
            action: Action::Run(job),
        };
        let mut told = Self {
            bed,
            now: Duration::ZERO,
            along: 0.0,
        };
        told.tell(0, EventKind::Step { number: 1, step });
        told
    }

    /// Tells what happened `milliseconds` after the last.
    fn tell(&mut self, milliseconds: u64, kind: EventKind) {
        self.now += Duration::from_millis(milliseconds);
        self.bed.app.test_told(&[RunEvent { at: self.now, kind }]);
    }

    /// Lets the window draw what has changed, while the pointer goes over the graph.
    fn draw(&mut self) {
        self.along = (self.along + 0.07) % 1.0;
        let graph = self.bed.window.write_graph();
        graph.move_pointer(Some(self.along));
        let clock = self
            .bed
            .window
            .frame_clock()
            .expect("a window on the screen");
        let first = clock.frame_counter();
        until("some frames", || {
            self.bed.window.queue_draw();
            clock.frame_counter() > first + 2
        });
    }

    /// Tells a second: its live speeds, and at its end what `end` is. Gives how often the graph was drawn for each.
    fn second(&mut self, end: EventKind) -> (u32, u32) {
        let graph = self.bed.window.write_graph();
        let before = graph.drawings();
        for quarter in 1..=3 {
            let live = 1_000 + 7 * quarter + u64::from(before % 5);
            self.tell(250, EventKind::Live(Some(live * MB)));
            self.draw();
        }
        let between = graph.drawings();
        self.tell(250, end);
        self.draw();
        (between - before, graph.drawings() - between)
    }
}

const fn unseen(milliseconds: u64) -> EventKind {
    EventKind::Unseen {
        time: Duration::from_millis(milliseconds),
        bytes: None,
    }
}

/// After more than an hour the graph is drawn once for each second, and neither for the speed of the moment nor for the
/// pointer. It goes on when the counters do not come back. The control is a graph that says what is below the pointer.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_graph_is_drawn_once_a_second_after_an_hour() {
    let mut told = Told::new();
    let graph = told.bed.window.write_graph();
    for second in 1..=3_600_u64 {
        told.tell(500, EventKind::Live(Some(second * MB)));
        told.tell(500, EventKind::Second(200_000 + second % 7 * 10_000));
    }
    told.draw();
    assert!(says(
        &told.bed.window,
        "The drive has written 830 MB so far."
    ));
    assert!(says(&told.bed.window, "60 min"));

    for _ in 0..12 {
        assert_eq!(told.second(EventKind::Second(200_000)), (0, 1));
    }
    let end = |told: &Told| {
        let view = told.bed.app.run_view().expect("a test");
        let graph = view.write.expect("its card").graph.clone();
        let last = graph.nearest(1.0).expect("a second");
        graph.readout(last).expect("its values")
    };
    assert!(!end(&told).rows[0].1.contains('—'));
    // The counters are gone for good.
    for _ in 0..12 {
        assert_eq!(told.second(unseen(1_000)), (0, 1));
    }
    let readout = end(&told);
    assert_eq!(readout.title, "\u{2066}60 min 12 s–60 min 24 s\u{2069}");
    assert_eq!(readout.rows[0].1, "—");
    assert!(says(&told.bed.window, "Writing one long stream."));
    assert!(!says(&told.bed.window, "The drive has written"));

    // Three short gaps within a second are drawn once, and the last of them when the write ends.
    let drawn = graph.drawings();
    told.tell(900, unseen(300));
    told.draw();
    for _ in 0..2 {
        told.tell(250, unseen(250));
        told.draw();
    }
    assert_eq!(graph.drawings() - drawn, 1);
    let after = told.now;
    let by = EndedBy::Time;
    told.tell(100, EventKind::WriteEnded(WriteEnd { by, after }));
    told.draw();
    assert_eq!(graph.drawings() - drawn, 2);

    graph.set_reads_out(true);
    let drawn = graph.drawings();
    for _ in 0..5 {
        told.draw();
    }
    assert!(graph.drawings() - drawn >= 5, "the pointer is followed");
    told.bed.window.destroy();
}

/// Starts the write from its dialog, and waits until the page shows some of its seconds.
fn written_for_a_while() -> Bed {
    let bed = Bed::new(WRITING);
    open_sustained(&bed, "1.6 GB");
    act(&bed.window, "win.begin-test");
    until("two seconds", || {
        bed.app
            .test_state()
            .is_some_and(|run| run.seconds.len() >= 2)
    });
    assert!(says(&bed.window, "Speed Over Time"));
    assert!(says(&bed.window, "Stops after 2 min, or at 1.6 GB"));
    assert!(says(
        &bed.window,
        "Writing one long stream. The drive has written "
    ));
    bed
}

/// Checks that the only record has what the page had.
fn assert_kept(bed: &Bed) {
    let run = bed.app.test_state().expect("the test");
    assert!(run.seconds.len() >= 2 && run.gaps.is_empty());
    let kept = bed.kept();
    let [kept] = &kept[..] else {
        panic!("{} records", kept.len());
    };
    assert_eq!(kept.seconds, run.seconds);
    assert_eq!(kept.results(), run.results());
    assert!(bed.is_clean());
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_sustained_write_that_is_stopped_keeps_its_seconds() {
    let bed = written_for_a_while();
    act(&bed.window, "win.stop-test");
    assert!(says(
        &bed.window,
        "Stopping. What was written so far is kept."
    ));
    assert!(!says(&bed.window, "Stops after"));
    until("the end of the test", || !bed.app.is_testing());
    assert!(says(&bed.window, "Sustained Write Stopped"));
    assert!(says(&bed.window, "Stopped after 3 s and 60 MB. "));
    assert!(says(&bed.window, "Speed Over Time"));
    assert_eq!(bed.window.open_speeds(), 1);
    assert_kept(&bed);
    bed.window.destroy();
}

/// A fio that writes as the stick of spike 5 did: each second of the recorded curve in four parts.
fn as_the_stick() -> String {
    let curves = include_str!("../../../bench/tests/testdata/runs/curves.json");
    let curves: BTreeMap<String, Vec<u64>> = serde_json::from_str(curves).expect("the curves");
    let seconds: Vec<String> = curves["stick"].iter().map(u64::to_string).collect();
    format!(
        "total=0 quarters=0
trap 'answer \"$total\" $((quarters * 250)); exit 128' TERM
for second in {}; do
	for _ in 1 2 3 4; do
		count write $((second / 4))
		total=$((total + second / 4)) quarters=$((quarters + 1))
		sleep 0.24
	done
done",
        seconds.join(" ")
    )
}

/// The runner sees the drop of the curve and ends the write. The page, the history and the record say the same of it.
#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn a_sustained_write_ends_with_its_drop() {
    let bed = Bed::new(&as_the_stick());
    open_sustained(&bed, "1.6 GB");
    act(&bed.window, "win.begin-test");
    let patience = Duration::from_secs(80);
    until_within(patience, "the end of the test", || !bed.app.is_testing());
    let run = bed.app.test_state().expect("the test");
    assert_eq!(run.write_end.expect("its end").by, EndedBy::Drop);
    let Some(Course::Dropped(drop)) = run.course() else {
        panic!("{:?}", run.course());
    };
    // Nine seconds at 20 MB/s, by the recorded curve. The runner cuts them at other moments.
    assert!((7..=11).contains(&drop.after.as_secs()), "{drop:?}");
    assert!((18 * MB..=22 * MB).contains(&drop.level_before), "{drop:?}");
    assert!((5 * MB..=9 * MB).contains(&drop.speed_after), "{drop:?}");

    assert!(says(&bed.window, "Sustained Write Finished"));
    let sentence = format!(
        "After about {} the speed fell from {} to {} MB/s",
        amount(drop.written),
        speed(drop.level_before),
        speed(drop.speed_after)
    );
    let sentence = unbroken(&sentence);
    assert!(says(&bed.window, &sentence), "{:?}", bed.window.shown());
    assert!(says(&bed.window, "the slowdown was certain first."));
    assert!(says(&bed.window, "Shaded after the drop"));
    assert_eq!(bed.window.open_speeds(), run.seconds.len().div_ceil(10));
    assert_kept(&bed);

    until("the result in the history", || bed.app.results() == 1);
    act(&bed.window, "win.history");
    until("its row", || bed.window.listed() == 1);
    assert!(says(&bed.window, &sentence), "{:?}", bed.window.shown());
    bed.window.press_listed(0);
    let has = |text: &str| {
        let shown = bed.window.shown().dialog;
        shown.iter().any(|label| label.contains(text))
    };
    until("the result", || has("Sustained Write Finished"));
    assert!(has(&sentence) && has("Shaded after the drop") && has("Speed Every 10 Seconds"));
    // The first thing in it that takes the focus is that list, below the edge: the dialog does not begin there.
    until("a result that is longer than its dialog", || {
        bed.window
            .result_scrolled()
            .is_some_and(|(_, left)| left > 0.0)
    });
    let opened = glib::monotonic_time();
    until("it to settle", || glib::monotonic_time() - opened > 700_000);
    let (scrolled, _) = bed.window.result_scrolled().expect("the dialog");
    assert!(scrolled.abs() < 1.0, "{scrolled}");
    bed.window.destroy();
}

#[test]
#[ignore = "needs a display, the schema and the resources of _build: scripts/demo-check.sh runs it"]
fn the_window_closes_after_a_sustained_write_and_its_seconds_are_kept() {
    let bed = written_for_a_while();
    bed.window.close();
    until("the question", || bed.window.has_dialog());
    bed.answer(STOP);
    until("the window closed", || bed.app.window().is_none());
    assert!(!bed.app.is_testing());
    assert_kept(&bed);
}
