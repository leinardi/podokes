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

//! The recorded answers of fio 3.41 and 3.43, and answers that are none.

#![expect(
    clippy::unwrap_used,
    reason = "a helper has no #[test], and its failure is the test's"
)]

use std::time::Duration;

use bench::{
    fio::{AnswerError, Engine, Report},
    schedule::{Folder, Job, Work},
    test::{MIB, Shape, Workload},
};

macro_rules! answer {
    ($version:literal, $name:literal) => {
        include_str!(concat!(
            "testdata/answers/fio-",
            $version,
            "-",
            $name,
            ".out"
        ))
    };
}

const SECOND: Duration = Duration::from_secs(1);

fn job(shape: Shape, work: Work) -> Job {
    Job {
        folder: Folder::Drive,
        shape,
        file_bytes: 64 * MIB,
        work,
    }
}

fn read(workload: Workload) -> Job {
    job(
        workload.shape(),
        Work::Read {
            warm_up: SECOND,
            time: 3 * SECOND,
        },
    )
}

fn write(workload: Workload) -> Job {
    job(
        workload.shape(),
        Work::Write {
            amount: workload.write_amount(),
            at_most: 5 * SECOND,
        },
    )
}

fn parse(text: &str, job: &Job, engine: Engine) -> Report {
    Report::parse(text.as_bytes(), job, engine).unwrap()
}

#[test]
fn a_read_is_understood() {
    for (version, text) in [
        ("fio-3.41", answer!("3.41", "read")),
        ("fio-3.43", answer!("3.43", "read")),
    ] {
        let report = parse(text, &read(Workload::LargeMany), Engine::IoUring);
        assert_eq!(report.fio, version);
        assert_eq!(report.error, 0);
        assert!(report.bytes > 1 << 30);
        // 3 s of measurement, without the second of warm-up.
        assert!(report.time.abs_diff(3 * SECOND) < SECOND / 10);
        let speed = u128::from(report.bytes) * 1000 / report.time.as_millis();
        assert!(speed.abs_diff(u128::from(report.bytes_per_second)) < speed / 100);
        assert!(report.requests_per_second > 100.0);
        assert!(report.latency_99.unwrap() >= report.latency.unwrap() / 2);
        assert!(report.processor.user + report.processor.system > 0.0);
    }
}

#[test]
fn a_write_has_its_whole_amount() {
    for text in [answer!("3.41", "write"), answer!("3.43", "write")] {
        let report = parse(text, &write(Workload::SmallMany), Engine::Libaio);
        assert_eq!(report.bytes, 128 * MIB);
        assert_eq!(report.error, 0);
    }
}

/// As many requests wait at once as the job asks for, so their number a second times their latency is
/// the depth. On Btrfs with copy-on-write, libaio does the work while a request is handed over: the
/// completion latency of fio, 1.7 µs there, would miss all of it.
#[test]
fn the_latency_is_of_the_whole_request() {
    let copy_on_write = Job {
        work: Work::Write {
            amount: 512 * MIB,
            at_most: 5 * SECOND,
        },
        ..write(Workload::LargeOne)
    };
    let many = read(Workload::LargeMany);
    let small = write(Workload::SmallMany);
    for (text, job, engine) in [
        (answer!("3.41", "read"), many, Engine::IoUring),
        (answer!("3.43", "read"), many, Engine::IoUring),
        (answer!("3.41", "write"), small, Engine::Libaio),
        (answer!("3.43", "write"), small, Engine::Libaio),
        (
            answer!("3.41", "copy-on-write"),
            copy_on_write,
            Engine::Libaio,
        ),
        (
            answer!("3.43", "copy-on-write"),
            copy_on_write,
            Engine::Libaio,
        ),
    ] {
        let report = parse(text, &job, engine);
        let waiting = report.latency.unwrap().as_secs_f64() * report.requests_per_second;
        let depth = f64::from(job.shape.depth);
        assert!(
            (waiting - depth).abs() < depth / 20.0,
            "{waiting} of {depth}"
        );
    }
}

#[test]
fn a_stopped_job_has_an_answer_after_what_fio_says() {
    for text in [answer!("3.41", "stopped"), answer!("3.43", "stopped")] {
        assert!(!text.starts_with('{'));
        let report = parse(text, &read(Workload::SmallOne), Engine::IoUring);
        assert_eq!(report.error, 0);
        assert!(report.time < 3 * SECOND);
        assert!(report.latency.is_some());
    }
}

#[test]
fn a_job_stopped_while_it_warmed_up_has_no_latency() {
    let text = answer!("3.43", "stopped-early");
    let report = parse(text, &read(Workload::SmallOne), Engine::IoUring);
    assert!(report.bytes > 0);
    assert_eq!((report.latency, report.latency_99), (None, None));
}

#[test]
fn a_failed_job_says_its_error() {
    for text in [answer!("3.41", "error"), answer!("3.43", "error")] {
        let report = parse(text, &write(Workload::LargeOne), Engine::IoUring);
        // EFBIG, after 20 MiB.
        assert_eq!(report.error, 27);
        assert_eq!(report.bytes, 20 * MIB);
    }
}

#[test]
fn an_answer_cut_short_anywhere_is_refused() {
    let text = answer!("3.43", "read");
    let whole = text.trim_end().len();
    for end in 0..whole {
        let cut = Report::parse(
            &text.as_bytes()[..end],
            &read(Workload::LargeMany),
            Engine::IoUring,
        );
        assert!(
            matches!(cut, Err(AnswerError::NotUnderstood(_))),
            "{end} of {whole}"
        );
    }
}

#[test]
fn an_answer_about_another_job_is_refused() {
    let text = answer!("3.43", "read");
    let refused = |text: &str, job: &Job, engine| match Report::parse(text.as_bytes(), job, engine)
    {
        Err(AnswerError::AnotherJob(option)) => option,
        other => panic!("{other:?}"),
    };
    let asked = read(Workload::LargeMany);
    let io_uring = Engine::IoUring;
    assert_eq!(refused(text, &asked, Engine::Libaio), "ioengine");
    assert_eq!(
        refused(text, &read(Workload::LargeOne), io_uring),
        "iodepth"
    );
    assert_eq!(refused(text, &read(Workload::SmallMany), io_uring), "rw");
    assert_eq!(refused(text, &write(Workload::LargeMany), io_uring), "rw");
    let larger = Job {
        file_bytes: 128 * MIB,
        ..asked
    };
    assert_eq!(refused(text, &larger, io_uring), "size");
    let renamed = text.replace(r#""jobname" : "podokes""#, r#""jobname" : "other""#);
    assert_eq!(refused(&renamed, &asked, io_uring), "name");
}

#[test]
fn what_is_no_answer_is_refused() {
    let asked = read(Workload::LargeMany);
    let parse = |text: &str| Report::parse(text.as_bytes(), &asked, Engine::IoUring);
    for text in [
        "",
        "fio: nothing",
        "{}",
        "[]",
        r#"{"fio version":"x","jobs":3}"#,
    ] {
        assert!(
            matches!(parse(text), Err(AnswerError::NotUnderstood(_))),
            "{text}"
        );
    }
    assert!(matches!(
        parse(r#"{"fio version":"x","jobs":[]}"#),
        Err(AnswerError::Jobs(0))
    ));
    let long = format!("{}{}", answer!("3.43", "read"), " ".repeat(1 << 20));
    assert!(matches!(parse(&long), Err(AnswerError::TooLong)));
    let text = answer!("3.43", "read");
    let start = text.find(r#""usr_cpu" : "#).unwrap() + r#""usr_cpu" : "#.len();
    let negative = format!("{}-{}", &text[..start], &text[start..]);
    assert!(matches!(
        parse(&negative),
        Err(AnswerError::Impossible("processor time"))
    ));
}
