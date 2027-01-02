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

//
// From src/cli/run.rs of Cautes at f5f54ab, adapted.

//! `podokes run`: a test in the terminal.

use std::{
    fs,
    io::{self, IsTerminal as _},
    path::{Path, PathBuf},
    time::Duration,
};

use bench::{
    analysis::{Load, Power, Warning, warnings},
    event::{EventKind, How, Measurement, RunEvent},
    lock::AcquireError,
    runner::{self, Environment, Finished, Request, StartError, Stop},
    schedule::Action,
    state::{Direction, ValueId},
    test::{Kind, Test},
    time::SystemClock,
    verify::Trust,
};
use machine::{
    Reading, Reason, Root, drives,
    places::{self, Place},
    power,
};
use serde_json::json;

use super::{
    Command,
    options::{Options, Output},
    printer::{DRAIN, Printer},
    status,
};
use crate::{
    conditions::is_saving_power,
    config,
    i18n::gettext_f,
    paths::Paths,
    run_worker::Bench,
    words::{cli as words, format, place as place_words, run as run_words, summary},
};

/// The version of the JSON.
const FORMAT: u32 = 2;

/// Runs `podokes run` with `arguments` and gives the exit status.
pub(super) fn run(arguments: &[String]) -> u8 {
    let options = match Options::parse(arguments) {
        Ok(options) => options,
        Err(message) => return super::usage_error(Command::Run, &message),
    };
    match start(&options) {
        Ok(status) => status,
        Err(reason) => {
            match options.output {
                Output::Json => {
                    super::print(&reason.json());
                }
                Output::Text => super::complain(Command::Run, &reason.message),
            }
            reason.status
        }
    }
}

/// Why a test did not begin.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NotBegun {
    /// The exit status.
    status: u8,
    /// Why, for a program: in English.
    reason: String,
    /// Why, for people.
    message: String,
}

impl NotBegun {
    fn no_places(reason: Reason) -> Self {
        Self {
            status: status::ERROR,
            reason: format!("the places cannot be read: {reason}"),
            message: words::no_places(&reason.to_string()),
        }
    }

    fn no_such_place(path: &str, places: &[Place]) -> Self {
        Self {
            status: status::ERROR,
            reason: format!("{path} is not a place that can be tested"),
            message: words::no_such_place(path, places),
        }
    }

    fn of(error: &StartError, is_flatpak: bool) -> Self {
        let status = match error {
            StartError::Refused(_)
            | StartError::Locked(
                AcquireError::AlreadyRunning | AcquireError::PreviousEnding | AcquireError::Saving,
            ) => status::REFUSED,
            StartError::Locked(AcquireError::Io { .. })
            | StartError::PlaceUnknown
            | StartError::PlaceChanged
            | StartError::Fio(_)
            | StartError::Files(_) => status::ERROR,
        };
        Self {
            status,
            reason: error.to_string(),
            message: run_words::not_started(error, is_flatpak),
        }
    }

    /// The only line of JSON there is.
    fn json(&self) -> String {
        let key = if self.status == status::REFUSED {
            "refused"
        } else {
            "error"
        };
        json!({ "format": FORMAT, key: self.reason }).to_string()
    }
}

impl From<io::Error> for NotBegun {
    fn from(error: io::Error) -> Self {
        let reason = error.to_string();
        Self {
            status: status::ERROR,
            message: format::printable(&reason),
            reason,
        }
    }
}

/// The place at `path`, or the application's own storage without one.
fn find<'places>(places: &'places [Place], path: Option<&str>) -> Result<&'places Place, NotBegun> {
    let found = match path {
        None => places.iter().find(|place| place.is_own_storage),
        Some(path) => {
            let path = fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path));
            places.iter().find(|place| Path::new(&place.path) == path)
        }
    };
    found.ok_or_else(|| NotBegun::no_such_place(path.unwrap_or_default(), places))
}

/// Runs the test on this computer and gives the exit status.
fn start(options: &Options) -> Result<u8, NotBegun> {
    let stop = Stop::on_signals()?;
    // Ctrl+C as a key: under `flatpak run` a SIGINT would end the sandbox's wrapper too, and the shell
    // would have the terminal back before the test has ended.
    let keys = stop.on_terminal_keys(io::stdin())?;
    let bench = Bench::live();
    // On standard error, so that what reads the output, as text or JSON, finds nothing new in it.
    for warning in power_warnings(&bench.root, is_saving_power()) {
        super::complain(Command::Run, &place_words::warning(warning));
    }
    start_on(&bench, &Paths::live(), options, &stop, keys)
}

/// What the power of the computer at `root` can do to a test that is started now. The window also warns
/// of a busy drive and a busy processor, which takes two looks and the wait between them; here a test
/// starts at once.
pub(super) fn power_warnings(root: &Root, is_saving: bool) -> Vec<Warning> {
    let power = Power {
        source: power::read(root).value().copied(),
        is_saving,
    };
    warnings(Load::default(), Load::default(), Duration::ZERO, power)
}

/// Runs the test on `bench` with the files of `paths`. The `keys` of the terminal are given back when it is over.
pub(crate) fn start_on<Keys>(
    bench: &Bench,
    paths: &Paths,
    options: &Options,
    stop: &Stop,
    keys: Keys,
) -> Result<u8, NotBegun> {
    let root = &bench.root;
    let places = match places::read(root, &paths.own_storage.to_string_lossy()) {
        Reading::Value(places) => places,
        Reading::NoValue(reason) => return Err(NotBegun::no_places(reason)),
    };
    let place = find(&places, options.place.as_deref())?;
    let drives = drives::read(root);
    let printer = Printer::stdout()?;
    let mut progress = Progress {
        output: options.output,
        is_terminal: io::stdout().is_terminal(),
        test: options.test,
        place: &place.path,
        has_begun: false,
        round: 0,
        step: None,
    };
    let ran = runner::run(
        &Environment {
            clock: &SystemClock::new(),
            root,
            fio: &bench.fio,
            writer: &bench.writer,
            data: &paths.data,
            state: &paths.state,
            version: config::VERSION,
        },
        &Request {
            test: options.test,
            place,
            places: &places,
            drives: drives.value().map_or(&[], Vec::as_slice),
        },
        stop,
        &mut |event| progress.event(event, &printer),
    );
    drop(keys);
    // What did not begin has told nothing, so the printer has nothing to write.
    let finished = ran.map_err(|error| NotBegun::of(&error, root.is_flatpak()))?;
    let last = last_lines(
        &finished,
        options.output,
        printer.dropped(),
        root.is_flatpak(),
    );
    let output = printer.finish(last, DRAIN);
    if !output.complete {
        tracing::warn!(
            "Standard output did not take the last lines within {} s",
            DRAIN.as_secs()
        );
    }
    Ok(status_of(&finished))
}

fn status_of(finished: &Finished) -> u8 {
    if is_lost(finished) {
        return status::NOT_SAVED;
    }
    match finished.state.end.as_ref().map(|end| &end.how) {
        Some(How::Finished) => status::SUCCESS,
        Some(How::Stopped | How::LimitReached) => status::ENDED_EARLY,
        Some(How::Failed(_)) | None => status::FAILED,
    }
}

/// Whether there are results and no record of them.
fn is_lost(finished: &Finished) -> bool {
    finished.record.is_none() && finished.state.has_values()
}

fn last_lines(finished: &Finished, output: Output, dropped: u64, is_flatpak: bool) -> Vec<String> {
    match output {
        Output::Json => vec![
            json!({
                "format": FORMAT,
                "end": {
                    "run": finished.info,
                    "directory": finished.record,
                    "not_saved": is_lost(finished),
                    "end": finished.state.end,
                    "leftover": finished.state.leftover,
                    "results": finished.state.results(),
                    "dropped_lines": dropped,
                }
            })
            .to_string(),
        ],
        Output::Text => {
            let mut lines = summary::lines(finished, is_flatpak);
            if dropped > 0 {
                lines.push(words::lines_dropped(dropped));
            }
            lines
        }
    }
}

/// The line of JSON at the end of `finished`.
#[cfg(test)]
pub(crate) fn last_line_of_json(finished: &Finished) -> String {
    last_lines(finished, Output::Json, 0, false).concat()
}

/// What is told while the test runs.
struct Progress<'run> {
    output: Output,
    is_terminal: bool,
    test: Test,
    /// The path of the place.
    place: &'run str,
    /// Whether the headline is told: a test that is refused has none.
    has_begun: bool,
    round: u8,
    /// The number of the step that was told: another attempt at it is not told again.
    step: Option<usize>,
}

impl Progress<'_> {
    /// Hands `event` on: it only queues what is told of it, and never waits for standard output.
    fn event(&mut self, event: &RunEvent, printer: &Printer) {
        if let EventKind::Settling(_) = event.kind {
            return;
        }
        if let EventKind::Live(speed) = event.kind {
            // It is of no use afterwards.
            if let Some(speed) = speed
                && self.output == Output::Text
                && self.is_terminal
            {
                printer.status(status_line(event.at, speed));
            }
            return;
        }
        for line in self.lines(event) {
            printer.line(line);
        }
    }

    /// The lines that tell `event`.
    fn lines(&mut self, event: &RunEvent) -> Vec<String> {
        if self.output == Output::Json {
            return vec![json!({ "format": FORMAT, "event": event }).to_string()];
        }
        let mut lines = Vec::new();
        if !self.has_begun {
            self.has_begun = true;
            lines.push(gettext_f(
                "{test} in {place}",
                &[
                    ("test", &run_words::test(self.test.kind)),
                    ("place", &format::printable(self.place)),
                ],
            ));
        }
        match &event.kind {
            EventKind::Step { number, step } => {
                let is_new = self.step.replace(*number) != Some(*number);
                let is_sustained = matches!(self.test.kind, Kind::SustainedWrite(_));
                if step.round != self.round && !is_sustained {
                    self.round = step.round;
                    lines.push(gettext_f(
                        "Round {number}",
                        &[("number", &step.round.to_string())],
                    ));
                }
                if let (Action::Run(_), true) = (step.action, is_sustained && is_new) {
                    lines.push(gettext_f("Writing…", &[]));
                }
            }
            EventKind::FileWritten { bytes, time, .. } => lines.push(format!(
                "  {}",
                gettext_f(
                    "Test file: {amount} in {time}, {speed} MB/s",
                    &[
                        ("amount", &format::amount(*bytes)),
                        ("time", &format::duration(*time)),
                        ("speed", &format::mean_speed(*bytes, *time)),
                    ],
                )
            )),
            EventKind::SizeSettled(size) => lines.push(format!(
                "  {}",
                gettext_f(
                    "The test files have {size}, chosen by the speed of the drive",
                    &[("size", &format::binary_size(size.bytes()))],
                )
            )),
            EventKind::Measured(measurement) => {
                lines.push(format!("  {}", self.measured(measurement)));
            }
            EventKind::Stopping => lines.push(gettext_f("Stopping…", &[])),
            EventKind::Live(_)
            | EventKind::Settling(_)
            | EventKind::Second(_)
            | EventKind::Unseen { .. }
            | EventKind::StopAsked(_)
            | EventKind::WriteEnded(_)
            | EventKind::CleaningUp
            | EventKind::CleanedUp(_)
            | EventKind::Ended(_) => {}
        }
        lines
    }

    fn measured(&self, measurement: &Measurement) -> String {
        let id = ValueId {
            folder: measurement.job.folder,
            shape: measurement.job.shape,
            direction: Direction::of(measurement.job.work),
        };
        let value = run_words::value(self.test.kind, id);
        let speed = format::speed(measurement.report.bytes_per_second);
        let named = [("value", value.as_str()), ("speed", speed.as_str())];
        match measurement.check.trust {
            Trust::Verified => gettext_f("{value}: {speed} MB/s", &named),
            Trust::NotFromDrive => gettext_f("{value}: {speed} MB/s, not from the drive", &named),
            Trust::NotVerified(_) => gettext_f("{value}: {speed} MB/s, not verified", &named),
        }
    }
}

fn status_line(at: Duration, speed: u64) -> String {
    gettext_f(
        "{time}, now {speed} MB/s",
        &[
            ("time", &format::duration(at)),
            ("speed", &format::speed(speed)),
        ],
    )
}

#[cfg(test)]
mod tests {
    use bench::{
        event::{End, EndedBy, Failure, Leftover, StopFor, WriteEnd, Written},
        file::RunId,
        fio::{Engine, Processor, Report},
        limit::RunLimit,
        record::{PlaceInfo, RunInfo, Versions},
        schedule::{Folder, Job, Refusal, Step, Work},
        state::RunState,
        test::{MIB, Quick, Shape, SustainedWrite},
        verify::{Check, Unverified},
    };
    use machine::{
        drives::{Behind, NotOneDrive},
        places::PlaceIdentity,
    };
    use serde_json::Value;

    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn quick() -> Test {
        Test {
            kind: Kind::Quick(Quick::default()),
            limit: RunLimit::new(4096 * MIB, 30 * SECOND),
        }
    }

    fn measured() -> EventKind {
        EventKind::Measured(Box::new(Measurement {
            round: 1,
            job: Job {
                folder: Folder::Drive,
                shape: Shape::sequential(MIB, 8),
                file_bytes: 64 * MIB,
                work: Work::Read {
                    warm_up: SECOND,
                    time: 3 * SECOND,
                },
            },
            engine: Engine::IoUring,
            report: Report {
                fio: "fio-3.43".to_owned(),
                error: 0,
                bytes: 1_500_000_000,
                time: 3 * SECOND,
                bytes_per_second: 500_000_000,
                requests_per_second: 476.8,
                latency: None,
                latency_99: None,
                processor: Processor {
                    user: 1.0,
                    system: 2.0,
                },
            },
            counted: Err(Unverified::NoDrive),
            check: Check {
                trust: Trust::NotVerified(Unverified::NoDrive),
                other_activity: false,
                limited_by_processor: false,
            },
        }))
    }

    /// A run on a share that ended with `how` after one value.
    fn finished(how: How, record: Option<&str>) -> Finished {
        let mut state = RunState::default();
        for kind in [
            measured(),
            EventKind::CleanedUp(Leftover::None),
            EventKind::Ended(End {
                how,
                after: 9 * SECOND,
                written: Written {
                    bytes: 64 * MIB,
                    is_incomplete: false,
                },
                limit: None,
                on_drive: None,
            }),
        ] {
            state.apply(&RunEvent { at: SECOND, kind });
        }
        Finished {
            info: RunInfo::new(
                RunId::random().unwrap(),
                1,
                quick(),
                PlaceInfo {
                    identity: PlaceIdentity::Mount {
                        source: "server:/share".to_owned(),
                        mount_point: "/mnt/share".to_owned(),
                    },
                    path: "/mnt/share".to_owned(),
                    folder: None,
                    is_own_storage: false,
                    label: None,
                    file_system: "nfs4".to_owned(),
                    kind: machine::places::Kind::Network,
                    total_bytes: Reading::Value(1 << 40),
                    free_bytes: Reading::Value(1 << 39),
                    behind: Behind::NotOneDrive(NotOneDrive::Network),
                },
                None,
                Versions {
                    podokes: "0.0.0".to_owned(),
                    fio: None,
                    kernel: None,
                },
            ),
            state,
            record: record.map(PathBuf::from),
        }
    }

    fn progress(output: Output, place: &str) -> Progress<'_> {
        Progress {
            output,
            is_terminal: false,
            test: quick(),
            place,
            has_begun: false,
            round: 0,
            step: None,
        }
    }

    fn parsed(line: &str) -> Value {
        assert!(!line.contains('\n'), "{line}");
        serde_json::from_str(line).unwrap()
    }

    #[test]
    fn the_exit_status_says_how_the_run_ended() {
        for (how, status) in [
            (How::Finished, 0),
            (How::Failed(Failure::Unplugged), 2),
            (How::Stopped, 3),
            (How::LimitReached, 3),
        ] {
            assert_eq!(
                status_of(&finished(how.clone(), Some("/r"))),
                status,
                "{how:?}"
            );
            // Whatever the end, results without a record are said first.
            assert_eq!(status_of(&finished(how, None)), 5);
        }
        let mut nothing = finished(How::Stopped, None);
        nothing.state.values.clear();
        assert_eq!(status_of(&nothing), 3);
    }

    #[test]
    fn the_last_line_of_json_has_the_run_its_end_and_its_results() {
        for (record, is_lost) in [(Some("/runs/1"), false), (None, true)] {
            let finished = finished(How::Stopped, record);
            let lines = last_lines(&finished, Output::Json, 7, false);
            let [line] = lines.as_slice() else {
                panic!("{lines:?}");
            };
            let line = parsed(line);
            assert_eq!(line["format"], 2);
            let end = &line["end"];
            let mut keys: Vec<&str> = end
                .as_object()
                .unwrap()
                .keys()
                .map(String::as_str)
                .collect();
            keys.sort_unstable();
            assert_eq!(
                keys,
                [
                    "directory",
                    "dropped_lines",
                    "end",
                    "leftover",
                    "not_saved",
                    "results",
                    "run"
                ]
            );
            assert_eq!(end["run"]["id"], finished.info.id.as_str());
            assert_eq!(end["directory"], json!(record));
            assert_eq!(end["not_saved"], is_lost);
            assert_eq!(end["end"]["how"], "stopped");
            assert_eq!(end["leftover"], "none");
            assert_eq!(end["results"]["values"].as_array().unwrap().len(), 1);
            assert_eq!(end["dropped_lines"], 7);
        }
    }

    #[test]
    fn the_text_ends_with_the_lines_that_were_left_out() {
        let finished = finished(How::Finished, Some("/runs/1"));
        let lines = last_lines(&finished, Output::Text, 0, false);
        assert_eq!(
            lines.last().unwrap(),
            &format!("Recorded as {}.", finished.info.id.as_str())
        );
        assert!(lines.iter().any(|line| line.starts_with("Not verified: ")));
        let more = last_lines(&finished, Output::Text, 7, false);
        assert_eq!(more.len(), lines.len() + 1);
        assert!(more.last().unwrap().ends_with(": 7"));
    }

    #[test]
    fn a_test_that_does_not_begin_gives_one_line_of_json() {
        let refused = |error: StartError| NotBegun::of(&error, false);
        let mount_failed = || io::Error::other("no such device");
        for (reason, status, key) in [
            (find(&[], Some("/none")).unwrap_err(), 1, "error"),
            (NotBegun::no_places(Reason::NoSuchFile), 1, "error"),
            (NotBegun::from(mount_failed()), 1, "error"),
            (refused(StartError::PlaceUnknown), 1, "error"),
            (refused(StartError::PlaceChanged), 1, "error"),
            (
                refused(StartError::Locked(AcquireError::AlreadyRunning)),
                4,
                "refused",
            ),
            (
                refused(StartError::Locked(AcquireError::Saving)),
                4,
                "refused",
            ),
            (
                refused(StartError::Refused(Refusal::ReadOnly)),
                4,
                "refused",
            ),
            (
                refused(StartError::Refused(Refusal::NoCounters)),
                4,
                "refused",
            ),
        ] {
            assert_eq!(reason.status, status, "{reason:?}");
            let line = parsed(&reason.json());
            assert_eq!(line["format"], 2);
            assert_eq!(line[key], reason.reason);
            assert_eq!(line.as_object().unwrap().len(), 2, "{line}");
            assert_ne!(reason.message, "");
        }
    }

    #[test]
    fn a_path_cannot_change_what_is_said_around_it() {
        let path = "/mnt/a\u{1b}[2K\nVerified\u{202e}";
        let place = Place {
            path: path.to_owned(),
            is_own_storage: false,
            mount: Reading::NoValue(Reason::NoSuchFile),
        };
        let told = NotBegun::no_such_place(path, std::slice::from_ref(&place)).message;
        assert_eq!(told.lines().count(), 2, "{told:?}");
        let event = RunEvent {
            at: SECOND,
            kind: EventKind::Stopping,
        };
        let lines = progress(Output::Text, path).lines(&event);
        assert_eq!(
            lines,
            [
                "Quick Test in /mnt/a\\u{1b}[2K\\nVerified\\u{202e}",
                "Stopping…"
            ]
        );
        for text in [told, lines.concat()] {
            assert!(!text.contains(['\u{1b}', '\u{202e}']), "{text:?}");
        }
    }

    #[test]
    fn the_events_are_told_in_lines() {
        let mut text = progress(Output::Text, "/mnt/share");
        let mut tell = |kind| text.lines(&RunEvent { at: SECOND, kind });
        let step = |round| EventKind::Step {
            number: 0,
            step: Step {
                round,
                action: Action::Run(Job {
                    folder: Folder::Drive,
                    shape: Shape::sequential(MIB, 8),
                    file_bytes: 64 * MIB,
                    work: Work::Write {
                        amount: MIB,
                        at_most: SECOND,
                    },
                }),
            },
        };
        assert_eq!(tell(step(1)), ["Quick Test in /mnt/share", "Round 1"]);
        assert_eq!(tell(step(1)), Vec::<String>::new());
        assert_eq!(tell(step(2)), ["Round 2"]);
        assert_eq!(
            tell(measured()),
            ["  Large files, many at once, reading: 500 MB/s, not verified"]
        );
        assert_eq!(tell(EventKind::CleaningUp), Vec::<String>::new());

        let lines = progress(Output::Json, "/mnt/share").lines(&RunEvent {
            at: SECOND,
            kind: EventKind::CleaningUp,
        });
        let [line] = lines.as_slice() else {
            panic!("{lines:?}");
        };
        let line = parsed(line);
        assert_eq!(line["format"], 2);
        assert_eq!(line["event"]["kind"], "cleaning_up");
    }

    /// The job of a sustained write.
    fn write(amount: u64, at_most: Duration) -> Job {
        Job {
            folder: Folder::Drive,
            shape: Shape::sequential(MIB, 8),
            file_bytes: amount,
            work: Work::Write { amount, at_most },
        }
    }

    /// The step of a sustained write that writes `amount`.
    const fn writing(job: Job) -> EventKind {
        EventKind::Step {
            number: 1,
            step: Step {
                round: 1,
                action: Action::Run(job),
            },
        }
    }

    /// A job that is started again with another engine is told once, and has no round.
    #[test]
    fn a_sustained_write_is_told_once_for_both_attempts() {
        let mut progress = Progress {
            test: Test {
                kind: Kind::SustainedWrite(SustainedWrite::default()),
                limit: None,
            },
            ..progress(Output::Text, "/mnt/share")
        };
        let mut tell = |kind| progress.lines(&RunEvent { at: SECOND, kind });
        assert_eq!(
            tell(writing(write(64 * MIB, 60 * SECOND))),
            ["Sustained Write in /mnt/share", "Writing…"]
        );
        let again = writing(write(64 * MIB, 59 * SECOND));
        assert_eq!(tell(again), Vec::<String>::new());
        assert_eq!(
            tell(EventKind::StopAsked(StopFor::RunLimit)),
            Vec::<String>::new()
        );
    }

    /// A limit of the run that interrupts the write: the run is not finished, and what ended the write is said.
    #[test]
    fn a_write_that_the_limit_of_the_run_ended_says_so() {
        let mut finished = finished(How::LimitReached, Some("/runs/1"));
        let job = write(1024 * MIB, 60 * SECOND);
        let end = finished.state.end.clone().unwrap();
        finished.state = RunState::default();
        // Three seconds of which nothing is told, since fio was to end by then.
        let seconds = |count| vec![EventKind::Second(20 * MIB); count];
        let mut kinds = vec![writing(job)];
        kinds.extend(seconds(30));
        kinds.push(EventKind::StopAsked(StopFor::RunLimit));
        kinds.extend(seconds(3));
        kinds.extend([
            EventKind::WriteEnded(WriteEnd {
                by: EndedBy::RunLimit,
                after: 33 * SECOND,
            }),
            EventKind::Ended(end),
        ]);
        for kind in kinds {
            finished.state.apply(&RunEvent { at: SECOND, kind });
        }
        finished.info.test.kind = Kind::SustainedWrite(SustainedWrite::default());
        assert_eq!(status_of(&finished), status::ENDED_EARLY);
        let text = last_lines(&finished, Output::Text, 0, false);
        assert!(
            text.contains(&"No slowdown within 33 s.".to_owned()),
            "{text:?}"
        );
        let lines = last_lines(&finished, Output::Json, 0, false);
        let line = parsed(&lines[0]);
        assert_eq!(line["end"]["end"]["how"], "limit_reached", "{line}");
        let write = &line["end"]["results"]["sustained"];
        assert_eq!(write["end"]["by"], "run_limit", "{line}");
        assert_eq!(write["seconds"], 33);
        assert_eq!(write["after_request"], 3);
        assert_eq!(write["counted"], 33 * 20 * MIB);
    }
}
