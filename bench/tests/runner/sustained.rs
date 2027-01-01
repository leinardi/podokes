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

//! Sustained writes on a drive whose counters are made up: the gaps in them, and what ended the write.

use std::{
    fs,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use bench::{
    analysis::{Course, course},
    event::{EndedBy, EventKind, Failure, How, RunEvent, StopFor},
    record::{Status, load_from},
    runner::{Finished, Stop},
    state::{Coverage, Gap, RunState, Sustained},
    test::{Amount, Kind, MIB, SustainedWrite, Test},
    time::Clock,
    verify::Trust,
};

use super::{Bed, STAT, STUBBORN, how, is_job, limited, repeats, whole_file};

const SECOND: Duration = Duration::from_secs(1);
/// The bytes the drive takes in a millisecond at first, and after the 20 s in which its fast memory
/// is full, both in whole sectors.
const FAST: u64 = 400 * 1024;
const SLOW: u64 = 100 * 1024;
const FULL_AFTER: u64 = 20_000;
/// The real milliseconds for which time stands so that a script gets on.
const STANDS: u64 = 300;

/// What the counters of the drive are at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stat {
    /// They have this many bytes written.
    Bytes(u64),
    /// They cannot be read.
    Unreadable,
    /// The drive is gone.
    Gone,
}

/// What the drive has written after some milliseconds of a job.
const fn written(milliseconds: u64) -> u64 {
    if milliseconds < FULL_AFTER {
        milliseconds * FAST
    } else {
        FULL_AFTER * FAST + (milliseconds - FULL_AFTER) * SLOW
    }
}

/// A computer whose drive does what a function of the time of the job says.
struct Drive<'env> {
    bed: Bed,
    stat: Box<dyn Fn(u64) -> Stat + Send + Sync + 'env>,
    /// When this process is held up, in milliseconds of the job, and for how long.
    held_up: Option<(u64, u64)>,
    /// When the script may go on that waits for a time with `until`.
    until: Option<u64>,
}

/// The clock of a [`Drive`]: it moves the counters as it goes.
struct DriveClock<'env> {
    drive: &'env Drive<'env>,
    now: Mutex<Duration>,
    /// When the job started.
    started: Mutex<Option<Duration>>,
    /// How often it is still waited for without any time passing.
    stands: AtomicU64,
    /// What the counters are from now on, whatever the drive does.
    fixed: Mutex<Option<Stat>>,
}

impl DriveClock<'_> {
    /// A job starts now.
    fn start(&self) {
        *self.started.lock().unwrap() = Some(self.now());
        self.stands.store(0, Ordering::Release);
        fs::write(self.drive.bed.path("fio/now"), "0").unwrap();
        self.move_counters(0);
    }

    /// Something happens to the counters.
    fn fix(&self, stat: Stat) {
        *self.fixed.lock().unwrap() = Some(stat);
        self.move_counters(0);
    }

    fn move_counters(&self, milliseconds: u64) {
        let bed = &self.drive.bed;
        if bed.path("fio/lost").exists() {
            return;
        }
        let fixed = *self.fixed.lock().unwrap();
        let path = bed.tree.path().join(STAT.trim_start_matches('/'));
        match fixed.unwrap_or_else(|| (self.drive.stat)(milliseconds)) {
            Stat::Bytes(bytes) => {
                let sectors = bytes / 512;
                fs::write(path, format!("0 0 0 0 0 0 {sectors} 0 0 0 0\n")).unwrap();
            }
            Stat::Unreadable => fs::write(path, "something else\n").unwrap(),
            Stat::Gone => {
                let _ = fs::remove_file(path);
            }
        }
    }
}

impl Clock for DriveClock<'_> {
    fn now(&self) -> Duration {
        *self.now.lock().unwrap()
    }

    fn unix_ms(&self) -> u64 {
        1_800_000_000_000
    }

    fn wait(&self, time: Duration) {
        // Long enough for the other processes to get on.
        thread::sleep(Duration::from_millis(1));
        let bed = &self.drive.bed;
        let Some(started) = *self.started.lock().unwrap() else {
            *self.now.lock().unwrap() += time;
            return;
        };
        let stands = self.stands.load(Ordering::Acquire);
        if stands > 0 {
            self.stands.store(stands - 1, Ordering::Release);
            return;
        }
        let script = fs::read_to_string(bed.path("fio/script")).unwrap();
        if script.contains("ready") && !bed.path("fio/ready").exists() {
            return;
        }
        let of_job =
            |now: Duration| u64::try_from(now.saturating_sub(started).as_millis()).unwrap();
        let (before, after) = {
            let mut now = self.now.lock().unwrap();
            let before = of_job(*now);
            *now += time;
            if let Some((at, held_up)) = self.drive.held_up
                && before < at
                && of_job(*now) >= at
            {
                *now += Duration::from_millis(held_up);
            }
            (before, of_job(*now))
        };
        if let Some(until) = self.drive.until
            && before < until
            && after >= until
        {
            fs::write(bed.path("fio/now"), "1").unwrap();
            self.stands.store(STANDS, Ordering::Release);
        }
        self.move_counters(after);
    }
}

/// A run on a [`Drive`], with everything it told.
struct Ran {
    bed: Bed,
    finished: Finished,
    events: Vec<RunEvent>,
}

impl Ran {
    fn state(&self) -> &RunState {
        &self.finished.state
    }

    /// What the state says. The record says the same, in its result and when it is replayed.
    fn sustained(&self) -> Sustained {
        let results = self.state().results();
        let loaded = load_from(self.finished.record.as_ref().unwrap()).unwrap();
        assert!(!loaded.is_damaged);
        assert_eq!(loaded.results, results);
        assert_eq!(loaded.state.results(), results);
        assert_eq!(loaded.state.coverage, self.state().coverage);
        assert_eq!(loaded.state.stop_asked, self.state().stop_asked);
        results.sustained.unwrap()
    }

    fn course(&self) -> Option<Course> {
        self.sustained().course
    }

    fn has_dropped(&self) -> bool {
        matches!(self.course(), Some(Course::Dropped(_)))
    }

    fn ended_by(&self) -> Option<EndedBy> {
        self.state().write_end.map(|end| end.by)
    }

    fn asked_for(&self) -> Option<StopFor> {
        self.state().stop_asked.map(|asked| asked.what_for)
    }

    /// The only gap.
    fn gap(&self) -> Gap {
        let [gap] = self.state().gaps[..] else {
            panic!("{:?}", self.state().gaps);
        };
        gap
    }
}

/// What may be done at an event.
struct Hand<'run, 'env> {
    clock: &'run DriveClock<'env>,
    stop: &'run Stop,
}

impl<'env> Drive<'env> {
    /// One that slows down, with a script for fio. It has `until`, which waits for the time that
    /// [`Drive::until`] gives.
    fn new(script: &str) -> Self {
        let until = "until_then() { until [[ $(cat \"$here/now\") == 1 ]]; do sleep 0.005; done; }";
        Self {
            bed: Bed::new(&format!("{until}\n{script}")),
            stat: Box::new(|time| Stat::Bytes(written(time))),
            held_up: None,
            until: None,
        }
    }

    fn with(self, stat: impl Fn(u64) -> Stat + Send + Sync + 'env) -> Self {
        Self {
            stat: Box::new(stat),
            ..self
        }
    }

    fn until(self, milliseconds: u64) -> Self {
        Self {
            until: Some(milliseconds),
            ..self
        }
    }

    fn run(self, test: Test) -> Ran {
        self.run_and(test, |_, _| ())
    }

    /// Runs `test`, and does `act` at each event.
    fn run_and(self, test: Test, mut act: impl FnMut(&EventKind, &Hand<'_, '_>)) -> Ran {
        let stop = Stop::new();
        let mut events = Vec::new();
        let finished = {
            let clock = DriveClock {
                drive: &self,
                now: Mutex::new(100 * SECOND),
                started: Mutex::new(None),
                stands: AtomicU64::new(0),
                fixed: Mutex::new(None),
            };
            let hand = Hand {
                clock: &clock,
                stop: &stop,
            };
            self.bed
                .run_with(test, &clock, &whole_file, &stop, &mut |event| {
                    if is_job(&event.kind) {
                        clock.start();
                    }
                    act(&event.kind, &hand);
                    events.push(event.clone());
                })
                .unwrap()
        };
        assert!(self.bed.is_clean());
        Ran {
            bed: self.bed,
            finished,
            events,
        }
    }
}

fn sustained_of(bytes: u64, time: Duration) -> Test {
    Test {
        kind: Kind::SustainedWrite(SustainedWrite::new(time, Amount::Bytes(bytes)).unwrap()),
        limit: None,
    }
}

fn sustained() -> Test {
    sustained_of(8 * MIB, 120 * SECOND)
}

/// fio is done by itself at the time `until`, with all that the drive counted until then.
fn done_at(milliseconds: u64) -> String {
    format!(
        "trap 'answer 8388608 9000; exit 128' TERM; until_then; answer {} {milliseconds}",
        written(milliseconds)
    )
}

/// The counters of the drive, but for a time in which they cannot be read.
fn outage(from: u64, to: u64) -> impl Fn(u64) -> Stat {
    move |time| {
        if (from..to).contains(&time) {
            Stat::Unreadable
        } else {
            Stat::Bytes(written(time))
        }
    }
}

/// How many seconds it takes until a drop of the drive is certain.
fn seconds_of_a_drop() -> u64 {
    let seconds: Vec<u64> = (0..100)
        .map(|second| written((second + 1) * 1000) - written(second * 1000))
        .collect();
    let count = (1..=seconds.len())
        .find(|count| matches!(course(&seconds[..*count]), Course::Dropped(_)))
        .unwrap();
    u64::try_from(count).unwrap()
}

fn milliseconds(time: Duration) -> u64 {
    u64::try_from(time.as_millis()).unwrap()
}

#[test]
fn an_outage_that_is_over_leaves_a_gap_and_no_course() {
    let end = 60_000;
    let ran = Drive::new(&done_at(end))
        .with(outage(10_300, 15_300))
        .until(end)
        .run(sustained());
    assert_eq!(how(&ran.finished), How::Finished);
    // Nothing is wrong with the bytes from the start to the end.
    let value = &ran.state().values[0];
    assert_eq!(value.trust(), Some(Trust::Verified));
    assert_eq!((ran.course(), ran.asked_for()), (None, None));
    assert_eq!(ran.state().coverage, Coverage::WithGap);
    assert_eq!(ran.ended_by(), Some(EndedBy::Amount));
    let gap = ran.gap();
    assert_eq!(gap.after, 10);
    let time = milliseconds(gap.time);
    assert!((5300..5700).contains(&time), "{gap:?}");
    assert_eq!(gap.bytes, Some(written(10_000 + time) - written(10_000)));
    // It was told while it went on.
    let told: Vec<Duration> = ran
        .events
        .iter()
        .filter(|event| matches!(event.kind, EventKind::Unseen { .. }))
        .map(|event| event.at)
        .collect();
    assert_eq!(told.len(), 6, "{told:?}");
    assert!(
        told[..5].windows(2).all(|pair| {
            let apart = pair[1].saturating_sub(pair[0]);
            apart.abs_diff(SECOND) <= Duration::from_millis(50)
        }),
        "{told:?}"
    );
    // The seconds and the gap are all the time there was.
    let seconds = ran.state().seconds.len();
    let all = Duration::from_secs(u64::try_from(seconds).unwrap()) + gap.time;
    assert!(all.abs_diff(60 * SECOND) <= SECOND, "{all:?}");

    // The same bytes without the outage.
    let ran = Drive::new(&done_at(end)).until(end).run(sustained());
    assert!(ran.has_dropped());
    assert_eq!(ran.asked_for(), Some(StopFor::Drop));
    assert_eq!(ran.state().gaps, []);

    // A journal that ends in the gap has the part until then.
    let ran = Drive::new(&done_at(end))
        .with(outage(10_300, 15_300))
        .until(end)
        .run(sustained());
    let directory = ran.finished.record.as_ref().unwrap();
    let journal = fs::read_to_string(directory.join("journal.jsonl")).unwrap();
    let mut left = 3;
    let cut: String = journal
        .split_inclusive('\n')
        .take_while(|line| {
            let goes_on = left > 0;
            left -= i32::from(line.contains("unseen"));
            goes_on
        })
        .collect();
    fs::write(directory.join("journal.jsonl"), cut).unwrap();
    fs::remove_file(directory.join("result.json")).unwrap();
    let loaded = load_from(directory).unwrap();
    assert_eq!(loaded.status, Status::Died);
    assert_eq!(
        loaded.state.gaps,
        [Gap {
            after: 10,
            time: 3 * SECOND,
            bytes: None
        }]
    );
    assert_eq!(loaded.results.sustained.unwrap().course, None);
}

#[test]
fn one_reading_decides_whether_a_drop_is_certain() {
    let needed = seconds_of_a_drop() * 1000;
    // A little after the last second it takes, and after the one before.
    let ends_at = |end: u64, drive: Drive<'static>| {
        let drive = drive.until(end);
        fs::write(
            drive.bed.path("fio/script"),
            fs::read_to_string(drive.bed.path("fio/script"))
                .unwrap()
                .replace("END", &format!("answer {} {end}", written(end))),
        )
        .unwrap();
        drive.run(sustained())
    };
    let drive = || Drive::new("trap 'answer 8388608 9000; exit 128' TERM; until_then; END");
    let whole = ends_at(needed + 900, drive());
    assert!(whole.has_dropped());
    assert_eq!(whole.asked_for(), Some(StopFor::Drop));
    let short = ends_at(needed - 100, drive());
    assert_eq!(short.course(), Some(Course::TooLate));

    let late = |by| Drive {
        held_up: Some((9000, by)),
        ..drive()
    };
    let punctual = ends_at(needed + 900, late(200));
    assert!(punctual.has_dropped());
    assert_eq!(punctual.state().gaps, []);
    let back = |time| {
        let offset = if time < 9400 { 0 } else { written(9400) };
        Stat::Bytes(written(time) - offset)
    };
    for (name, drive, after, are_bytes_known) in [
        (
            "a failed reading",
            drive().with(outage(9200, 9400)),
            9,
            true,
        ),
        ("a late reading", late(300), 8, true),
        ("a counter that went back", drive().with(back), 9, false),
        ("this process held up for 3 s", late(3000), 8, true),
    ] {
        let ran = ends_at(needed + 900, drive);
        let gap = ran.gap();
        assert_eq!(
            (gap.after, gap.bytes.is_some()),
            (after, are_bytes_known),
            "{name}"
        );
        assert_eq!((ran.course(), ran.asked_for()), (None, None), "{name}");
        assert_eq!(how(&ran.finished), How::Finished, "{name}");
        // Nothing is made up for the time of the gap.
        let seconds = &ran.state().seconds;
        assert!(
            seconds.iter().all(|bytes| *bytes >= SLOW * 990),
            "{name}: {seconds:?}"
        );
        assert!(
            seconds.iter().all(|bytes| *bytes <= FAST * 1300),
            "{name}: {seconds:?}"
        );
    }
}

#[test]
fn an_outage_can_be_at_the_start_or_never_end() {
    let end = 30_000;
    // Before the job, the reading that is its baseline succeeds.
    let ran = Drive::new(&done_at(end))
        .with(outage(1, 3100))
        .until(end)
        .run(sustained());
    let gap = ran.gap();
    let time = milliseconds(gap.time);
    assert!((3100..3400).contains(&time), "{gap:?}");
    assert_eq!((gap.after, gap.bytes), (0, Some(written(time))));
    assert_eq!(ran.course(), None);

    let ran = Drive::new(&done_at(end))
        .with(outage(20_100, u64::MAX))
        .until(end)
        .run(sustained());
    let gap = ran.gap();
    assert_eq!((gap.after, gap.bytes), (20, None));
    let time = milliseconds(gap.time);
    assert!((9900..10_100).contains(&time), "{gap:?}");
    assert_eq!(
        (ran.course(), ran.ended_by()),
        (None, Some(EndedBy::Amount))
    );

    // Without a report of fio either, nothing is known but the seconds before.
    let ran = Drive::new("until_then; exit 0")
        .with(outage(20_100, u64::MAX))
        .until(end)
        .run(sustained());
    assert!(matches!(
        how(&ran.finished),
        How::Failed(Failure::FioFailed(_))
    ));
    assert_eq!(
        (ran.course(), ran.ended_by()),
        (None, Some(EndedBy::Unknown))
    );
    assert_eq!(ran.gap().bytes, None);
    assert_eq!(repeats(&ran.finished), 0);
    let end = ran.state().end.as_ref().unwrap();
    assert!(end.written.is_incomplete);
    assert_eq!((end.written.bytes, end.on_drive), (0, None));
}

fn failed(text: &str) -> How {
    How::Failed(Failure::FioFailed(text.to_owned()))
}

/// Each ends once it is asked to for a drop.
#[test]
fn what_fio_and_its_guard_say_decides_what_ended_the_write() {
    for (script, by, wanted, values) in [
        (
            "answer 8388608 9000; exit 128",
            EndedBy::Drop,
            How::Finished,
            1,
        ),
        // Done by itself in that moment.
        (
            "answer 8388608 9000; exit 0",
            EndedBy::Amount,
            How::Finished,
            1,
        ),
        (
            "answer 4096000 120000; exit 0",
            EndedBy::Time,
            How::Finished,
            1,
        ),
        (
            "answer 4096 1000 5; exit 1",
            EndedBy::Error,
            How::Failed(Failure::WriteError),
            0,
        ),
        // Unplugged, with an error and without a word.
        (
            ": >$here/lost; sleep 0.05; rm $(readlink -f $here/stat); answer 4096 1000 5; exit 1",
            EndedBy::Error,
            How::Failed(Failure::Unplugged),
            0,
        ),
        (
            ": >$here/lost; sleep 0.05; rm $(readlink -f $here/stat); exit 128",
            EndedBy::Error,
            How::Failed(Failure::Unplugged),
            0,
        ),
        // Ended by somebody else before the guard would do it.
        (
            "kill -KILL $$",
            EndedBy::Unknown,
            failed("fio was ended by signal 9"),
            0,
        ),
        (
            "ulimit -c 0; kill -SEGV $$",
            EndedBy::Unknown,
            failed("fio was ended by signal 11"),
            0,
        ),
    ] {
        let ran = Drive::new(&format!("trap '{script}' TERM; hang")).run(sustained());
        assert_eq!(ran.asked_for(), Some(StopFor::Drop), "{script}");
        assert_eq!(ran.ended_by(), Some(by), "{script}");
        assert_eq!(how(&ran.finished), wanted, "{script}");
        assert_eq!(repeats(&ran.finished), values, "{script}");
        // The drop was certain before.
        assert!(ran.has_dropped(), "{script}");
    }

    // Killed by the guard: the drop counts without a report, and nothing takes its place.
    let ran = Drive::new(STUBBORN).run(sustained());
    assert_eq!(ran.ended_by(), Some(EndedBy::Drop));
    assert_eq!(
        (how(&ran.finished), repeats(&ran.finished)),
        (How::Finished, 0)
    );
    assert!(ran.has_dropped());
}

#[test]
fn a_write_nobody_ended_reached_a_limit_or_was_ended_by_something_else() {
    for (script, by, wanted) in [
        ("answer 8388608 59999", EndedBy::Amount, How::Finished),
        ("answer 4194304 60000", EndedBy::Time, How::Finished),
        (
            "answer 8388608 60000",
            EndedBy::AmountAndTime,
            How::Finished,
        ),
        (
            "answer 8388608 60000; exit 128",
            EndedBy::Unknown,
            failed("something else stopped fio"),
        ),
        (
            "trap 'answer 8388608 9000; exit 128' TERM; kill -TERM $$; sleep 1",
            EndedBy::Unknown,
            failed("something else stopped fio"),
        ),
        (
            "kill -KILL $PPID",
            EndedBy::Unknown,
            failed("the guard of fio ended before fio did"),
        ),
    ] {
        let ran = Drive::new(&format!("until_then; {script}"))
            .with(|time| Stat::Bytes(time * FAST))
            .until(60_000)
            .run(sustained_of(8 * MIB, 60 * SECOND));
        assert_eq!(
            (ran.asked_for(), ran.ended_by()),
            (None, Some(by)),
            "{script}"
        );
        assert_eq!(how(&ran.finished), wanted, "{script}");
        let took = ran.state().write_end.unwrap().after;
        assert!(
            took >= 60 * SECOND && took < 63 * SECOND,
            "{script}: {took:?}"
        );
    }
}

#[test]
fn the_limit_of_the_run_is_what_ended_the_write_it_interrupts() {
    let limited = limited(sustained(), 1 << 30, 12 * SECOND);
    for (milliseconds, values) in [(9000, 1), (900, 0)] {
        let script = format!("trap 'answer 4096000 {milliseconds}; exit 128' TERM; hang");
        let ran = Drive::new(&script).run(limited);
        assert_eq!(how(&ran.finished), How::LimitReached);
        assert_eq!(ran.asked_for(), Some(StopFor::RunLimit));
        assert_eq!(ran.ended_by(), Some(EndedBy::RunLimit));
        assert_eq!(repeats(&ran.finished), values);
        assert_eq!(ran.course(), Some(Course::NoDrop));
        let path = ran.finished.record.as_ref().unwrap().join("result.json");
        let result = fs::read_to_string(path).unwrap();
        assert!(result.contains("\"how\": \"limit_reached\""), "{result}");
        assert!(result.contains("\"by\": \"run_limit\""), "{result}");
    }
}

#[test]
fn a_second_attempt_replaces_the_first_and_has_its_own_limits() {
    // io_uring is refused after 3 s, in which the drive counted what somebody else wrote.
    let script =
        "until_then; [[ $(option ioengine) == io_uring ]] && refuse 1; answer 4096000 7000";
    let ran = Drive::new(script)
        .until(3000)
        .run(limited(sustained(), 1 << 30, 12 * SECOND));
    // fio says that it is done, with less than both limits: what it measured counts, and why it ended is not known.
    assert_eq!(how(&ran.finished), How::Finished);
    assert_eq!(ran.ended_by(), Some(EndedBy::Unknown));
    assert_eq!(repeats(&ran.finished), 1);
    let limits: Vec<Duration> = ran
        .events
        .iter()
        .filter_map(|event| {
            let EventKind::Step { step, .. } = event.kind else {
                return None;
            };
            let bench::schedule::Action::Run(job) = step.action else {
                return None;
            };
            let bench::schedule::Work::Write { at_most, .. } = job.work else {
                return None;
            };
            Some(at_most)
        })
        .collect();
    let [first, second] = limits[..] else {
        panic!("{limits:?}");
    };
    assert_eq!(first, 12 * SECOND);
    assert!(second <= 9 * SECOND && second > 8 * SECOND, "{second:?}");
    let job = ran.state().values[0].repeats[0].job;
    assert!(
        matches!(job.work, bench::schedule::Work::Write { at_most, .. } if at_most == second),
        "{job:?}"
    );
    // Three seconds were told of each attempt, and those of the first are forgotten.
    let told = ran.events.iter();
    let told = told.filter(|event| matches!(event.kind, EventKind::Second(_)));
    assert_eq!((told.count(), ran.sustained().seconds), (6, 3));
    assert_eq!(ran.bed.calls().len(), 2);
}

#[test]
fn without_its_first_reading_no_attempt_starts() {
    let is_file = |kind: &EventKind| matches!(kind, EventKind::Step { .. }) && !is_job(kind);
    for (stat, failure) in [
        (Stat::Unreadable, Failure::NoCounters),
        (Stat::Gone, Failure::Unplugged),
    ] {
        // While the file is reserved.
        let ran = Drive::new("answer 8388608 9000").run_and(sustained(), |kind, hand| {
            if is_file(kind) {
                hand.clock.fix(stat);
            }
        });
        assert_eq!(how(&ran.finished), How::Failed(failure.clone()));
        assert_eq!(ran.bed.calls(), [""; 0]);
        assert_eq!((&ran.finished.record, ran.bed.records()), (&None, 0));

        // Before the second attempt.
        let lose = match stat {
            Stat::Gone => "rm $(readlink -f $here/stat)",
            Stat::Bytes(_) | Stat::Unreadable => "echo x >$(readlink -f $here/stat)",
        };
        let ran =
            Drive::new(&format!(": >$here/lost; sleep 0.05; {lose}; refuse 1")).run(sustained());
        assert_eq!(how(&ran.finished), How::Failed(failure));
        let calls = ran.bed.calls();
        assert!(
            calls.len() == 1 && calls[0].contains("io_uring"),
            "{calls:?}"
        );
        assert_eq!((&ran.finished.record, ran.bed.records()), (&None, 0));
    }
}

#[test]
fn what_is_read_after_the_request_to_stop_changes_nothing() {
    let script = "trap 'sleep 0.2; answer 4096000 9000; exit 128' TERM; hang";
    let user_stops_at = 25;
    let limit = limited(sustained(), 1 << 30, 12 * SECOND);
    let run = |asked_for: StopFor, is_lost_before: bool| {
        let test = if asked_for == StopFor::RunLimit {
            limit
        } else {
            sustained()
        };
        let mut seconds = 0;
        let mut is_last_look = false;
        Drive::new(script).run_and(test, |kind, hand| {
            if let EventKind::Second(_) = kind {
                seconds += 1;
                let stops_after = match asked_for {
                    StopFor::User => user_stops_at,
                    // The last whole second before the limit.
                    StopFor::RunLimit => 11,
                    StopFor::Drop | StopFor::Overtime => usize::MAX,
                };
                if seconds == stops_after {
                    if is_lost_before {
                        hand.clock.fix(Stat::Unreadable);
                        is_last_look = true;
                    } else if asked_for == StopFor::User {
                        hand.stop.ask();
                    }
                }
            } else if let EventKind::Live(None) = kind
                && is_last_look
                && asked_for == StopFor::User
            {
                // The first look at counters that are lost.
                hand.stop.ask();
            } else if let EventKind::StopAsked(_) = kind {
                hand.clock.fix(Stat::Unreadable);
            }
        })
    };
    for (asked_for, by, wanted) in [
        (StopFor::Drop, EndedBy::Drop, How::Finished),
        (StopFor::User, EndedBy::User, How::Stopped),
        (StopFor::RunLimit, EndedBy::RunLimit, How::LimitReached),
    ] {
        let ran = run(asked_for, false);
        assert_eq!(ran.asked_for(), Some(asked_for));
        assert_eq!(
            (ran.ended_by(), how(&ran.finished)),
            (Some(by), wanted.clone())
        );
        assert_eq!(ran.state().coverage, Coverage::Whole, "{asked_for:?}");
        let gap = ran.gap();
        assert_eq!(gap.after, ran.state().stop_asked.unwrap().after);
        assert_eq!(ran.course(), Some(course(ran.state().course_seconds())));
        assert_eq!(ran.has_dropped(), asked_for == StopFor::Drop);
        if asked_for == StopFor::Drop {
            continue;
        }
        // The same reading, one look before the request.
        let ran = run(asked_for, true);
        assert_eq!(ran.asked_for(), Some(asked_for));
        assert_eq!((ran.ended_by(), how(&ran.finished)), (Some(by), wanted));
        assert_eq!(ran.state().coverage, Coverage::WithGap, "{asked_for:?}");
        assert_eq!(ran.course(), None, "{asked_for:?}");
        assert_eq!(ran.gap().after, ran.state().stop_asked.unwrap().after);
    }
}
