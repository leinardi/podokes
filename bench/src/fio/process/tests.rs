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

use super::*;
use crate::{
    schedule::{Folder, Work},
    test::{MIB, Workload},
};

const ANSWER: &str = include_str!("../../../tests/testdata/answers/fio-3.43-write.out");
const ERROR: &str = include_str!("../../../tests/testdata/answers/fio-3.43-error.out");
/// Recorded where the system call that sets up `io_uring` is refused.
const REFUSED: [&str; 4] = [
    include_str!("../../../tests/testdata/answers/fio-3.41-refused-eperm.out"),
    include_str!("../../../tests/testdata/answers/fio-3.41-refused-enosys.out"),
    include_str!("../../../tests/testdata/answers/fio-3.43-refused-eperm.out"),
    include_str!("../../../tests/testdata/answers/fio-3.43-refused-enosys.out"),
];

fn write(workload: Workload) -> Job {
    Job {
        folder: Folder::Drive,
        shape: workload.shape(),
        file_bytes: 64 * MIB,
        work: Work::Write {
            amount: workload.write_amount(),
            at_most: std::time::Duration::from_secs(5),
        },
    }
}

fn ended(outcome: Option<Outcome>, answer: &str, messages: &str) -> Ended {
    Ended {
        outcome,
        answer: answer.as_bytes().to_vec(),
        messages: messages.to_owned(),
    }
}

/// The error of a small random write that ended like this, in words.
fn error(outcome: Option<Outcome>, answer: &str, messages: &str) -> String {
    ended(outcome, answer, messages)
        .report(&write(Workload::SmallMany), Engine::Libaio)
        .unwrap_err()
        .to_string()
}

#[test]
fn a_job_that_ran_has_a_report() {
    for status in [0, STOPPED] {
        let ended = ended(Some(Outcome::Exited(status)), ANSWER, "");
        let report = ended.report(&write(Workload::SmallMany), Engine::Libaio);
        assert_eq!(report.unwrap().bytes, 128 * MIB);
        assert_eq!(ended.was_stopped(), status == STOPPED);
    }
}

#[test]
fn an_error_of_the_drive_is_told_by_its_number() {
    let ended = ended(Some(Outcome::Exited(1)), ERROR, "fio: io_u error on file");
    let report = ended.report(&write(Workload::LargeOne), Engine::IoUring);
    assert!(matches!(report, Err(JobError::Failed { error: 27, .. })));
}

#[test]
fn only_an_engine_that_cannot_be_set_up_is_refused() {
    let read = Job {
        work: Work::Read {
            warm_up: std::time::Duration::from_secs(1),
            time: std::time::Duration::from_secs(3),
        },
        ..write(Workload::LargeMany)
    };
    let told = |status, answer: &str| {
        ended(Some(Outcome::Exited(status)), answer, "")
            .report(&read, Engine::IoUring)
            .unwrap_err()
    };
    for answer in REFUSED {
        assert!(matches!(told(1, answer), JobError::EngineRefused));
        // The same error of a request is one of the job, and no memory for the engine is another.
        let request = answer.replace("func=io_queue_init", "func=io_u error");
        assert_ne!(request, answer);
        assert!(matches!(
            told(1, &request),
            JobError::Failed { error: 1 | 38, .. }
        ));
        let memory = answer
            .replace("err=1/", "err=12/")
            .replace("err=38/", "err=12/");
        assert_ne!(memory, answer);
        assert!(matches!(told(1, &memory), JobError::Failed { .. }));
    }
    // One that ran was not refused.
    let line = REFUSED[0].lines().next().unwrap();
    let ran = ended(Some(Outcome::Exited(0)), &format!("{line}\n{ANSWER}"), "");
    ran.report(&write(Workload::SmallMany), Engine::Libaio)
        .unwrap();
}

#[test]
fn a_job_without_a_result_says_why() {
    assert_eq!(
        error(Some(Outcome::Killed(9)), ANSWER, ""),
        "fio was ended by signal 9"
    );
    assert_eq!(error(None, ANSWER, ""), "the guard failed: None");
    assert_eq!(
        error(Some(Outcome::NotStarted(2)), "", ""),
        "the guard failed: Some(NotStarted(2))"
    );
    assert_eq!(
        error(Some(Outcome::Exited(1)), "", "\nfio: bad option\nmore"),
        "fio refused the job: fio: bad option"
    );
    // A status without an error is not enough.
    assert!(error(Some(Outcome::Exited(0)), "", "").contains("not understood"));
    assert!(error(Some(Outcome::Exited(0)), &ANSWER[..3000], "").contains("not understood"));
}
