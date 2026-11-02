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

//! The verdicts about jobs: those that the drives of spike 3 have to give, and the jobs recorded in
//! spike 4. `testdata/runs/quiet.json` has all 372 tests and curves of its second series, on two idle
//! laptops. `testdata/runs/disturbed.json` has 12 of the 407 jobs of its first series: those in which
//! the rule finds other programs, so they show what it marks and do not prove its threshold. The
//! cause is known for laptop 1 around test 9 only, where the system installed updates.

use std::time::Duration;

use bench::{
    fio::{Processor, Report},
    schedule::{Folder, Job, Work},
    test::Workload,
    verify::{Check, Counted, Trust, Unverified},
};
use machine::{
    Reason,
    counters::Counters,
    drives::{Behind, NotOneDrive},
};
use serde_json::Value;

const SECOND: Duration = Duration::from_secs(1);
const GB: u64 = 1_000_000_000;

fn read(warm_up: Duration) -> Job {
    job(Work::Read {
        warm_up,
        time: 5 * SECOND,
    })
}

fn write() -> Job {
    job(Work::Write {
        amount: GB,
        at_most: 5 * SECOND,
    })
}

fn job(work: Work) -> Job {
    Job {
        folder: Folder::Drive,
        shape: Workload::LargeMany.shape(),
        file_bytes: GB,
        work,
    }
}

fn report(bytes: u64, bytes_per_second: u64, time: Duration) -> Report {
    Report {
        fio: "fio-3.43".to_owned(),
        error: 0,
        bytes,
        time,
        bytes_per_second,
        requests_per_second: 1.0,
        latency: None,
        latency_99: None,
        processor: Processor {
            user: 10.0,
            system: 20.0,
        },
    }
}

const fn counters(read_bytes: u64, written_bytes: u64) -> Counters {
    Counters {
        read_bytes,
        written_bytes,
        busy_milliseconds: 0,
    }
}

fn drive() -> Behind {
    Behind::Drive {
        name: "sda".to_owned(),
        layers: Vec::new(),
    }
}

/// The check of 1 GB that `job` moved in 1 s while the drive counted this.
fn check(job: &Job, counted_read: u64, counted_written: u64) -> Check {
    let before = counters(7 * GB, 3 * GB);
    let after = counters(7 * GB + counted_read, 3 * GB + counted_written);
    let counted = Counted::between(&drive(), Some(before), Some(after), SECOND);
    Check::of(job, &report(GB, GB, SECOND), counted)
}

#[test]
fn the_folders_of_spike_3_get_their_verdicts() {
    // Direct reads on every drive, those of Btrfs at 100 to 102 %, and a ZFS mirror's writes.
    for share in [100, 102, 201] {
        let check = check(&read(Duration::ZERO), GB / 100 * share, 0);
        assert_eq!(check.trust, Trust::Verified, "{share} %");
    }
    // Cached reads.
    for share in [0, 1, 2, 3, 4, 5, 10] {
        let check = check(&read(Duration::ZERO), GB / 100 * share, 0);
        assert_eq!(check.trust, Trust::NotFromDrive, "{share} %");
    }
}

#[test]
fn nine_tenths_have_to_reach_the_drive() {
    let tenths = GB / 10 * 9;
    assert_eq!(check(&write(), 0, tenths).trust, Trust::Verified);
    assert_eq!(check(&write(), 0, tenths - 1).trust, Trust::NotFromDrive);
    // What it counts in the other direction is not the job's.
    assert_eq!(check(&write(), GB, 0).trust, Trust::NotFromDrive);
    assert_eq!(
        check(&read(Duration::ZERO), 0, GB).trust,
        Trust::NotFromDrive
    );
}

/// 3 GB in 3 s after a warm-up of 1 s, as in the quick test.
#[test]
fn a_warm_up_does_not_vouch_for_what_came_from_memory() {
    let trust = |counted_read| {
        let counted = Counted::between(
            &drive(),
            Some(counters(0, 0)),
            Some(counters(counted_read, 0)),
            5 * SECOND,
        );
        Check::of(&read(SECOND), &report(3 * GB, GB, 3 * SECOND), counted).trust
    };
    // Half of it from memory, and more than nine tenths of the 3 GB on the counters.
    assert_eq!(trust(GB / 100 * 275), Trust::NotFromDrive);
    assert_eq!(trust(GB / 10 * 37 - 1), Trust::NotFromDrive);
    assert_eq!(trust(GB / 10 * 37), Trust::Verified);
}

#[test]
fn what_cannot_be_told_is_never_verified() {
    let (low, high) = (counters(0, 0), counters(9 * GB, 9 * GB));
    let trust = |behind: &Behind, before, after| {
        let counted = Counted::between(behind, before, after, SECOND);
        let check = Check::of(&write(), &report(GB, GB, SECOND), counted);
        assert!(!check.other_activity);
        check.trust
    };
    for behind in [
        Behind::NotOneDrive(NotOneDrive::Network),
        Behind::NotOneDrive(NotOneDrive::Zfs),
        Behind::NotOneDrive(NotOneDrive::Loop),
        Behind::NotOneDrive(NotOneDrive::Virtual),
        Behind::NotOneDrive(NotOneDrive::Several(vec!["sda".to_owned()])),
        Behind::Unknown(Reason::Malformed),
    ] {
        assert_eq!(
            trust(&behind, Some(low), Some(high)),
            Trust::NotVerified(Unverified::NoDrive),
            "{behind:?}"
        );
    }
    for (before, after) in [
        (None, Some(high)),
        (Some(low), None),
        (None, None),
        // Plugged in again.
        (Some(high), Some(low)),
        (Some(counters(9 * GB, 0)), Some(counters(0, 9 * GB))),
    ] {
        assert_eq!(
            trust(&drive(), before, after),
            Trust::NotVerified(Unverified::NoCounters)
        );
    }
    let counted = Counted::between(&drive(), Some(low), Some(high), SECOND);
    assert_eq!(
        Check::of(&write(), &report(0, 0, SECOND), counted),
        Check {
            trust: Trust::NotVerified(Unverified::NothingMoved),
            other_activity: false,
            limited_by_processor: false,
        }
    );
}

#[test]
fn other_programs_show_from_a_tenth_on() {
    let tenth = GB / 10;
    assert!(!check(&write(), 0, GB + tenth).other_activity);
    assert!(check(&write(), 0, GB + tenth + 1).other_activity);
    assert!(!check(&write(), tenth, GB).other_activity);
    assert!(check(&write(), tenth + 1, GB).other_activity);
    // Without a warm-up a read is as plain.
    assert!(check(&read(Duration::ZERO), GB + tenth + 1, 0).other_activity);
}

#[test]
fn a_warm_up_is_no_other_program() {
    // 5 s at 1 GB/s after a warm-up of 1 s, in 7 s in all: up to 4 GB can be the job's own.
    let activity = |read_bytes, written_bytes| {
        let counted = Counted::between(
            &drive(),
            Some(counters(0, 0)),
            Some(counters(read_bytes, written_bytes)),
            7 * SECOND,
        );
        let report = report(5 * GB, GB, 5 * SECOND);
        Check::of(&read(SECOND), &report, counted).other_activity
    };
    assert!(!activity(9 * GB + GB / 2, 0));
    assert!(activity(9 * GB + GB / 2 + 1, 0));
    // What is written is never the warm-up's.
    assert!(activity(6 * GB, GB / 2 + 1));
}

#[test]
fn the_processor_is_the_limit_from_nine_tenths_of_a_core_on() {
    let limited = |user, system| {
        let report = Report {
            processor: Processor { user, system },
            ..report(GB, GB, SECOND)
        };
        Check::of(&write(), &report, Err(Unverified::NoDrive)).limited_by_processor
    };
    assert!(limited(30.0, 60.0));
    assert!(!limited(30.0, 59.9));
}

/// A recorded job with its check.
fn recorded(run: &Value) -> Check {
    let number = |name: &str| {
        run[name]
            .as_u64()
            .unwrap_or_else(|| panic!("no {name} in {run}"))
    };
    let share = |name: &str| {
        run[name]
            .as_f64()
            .unwrap_or_else(|| panic!("no {name} in {run}"))
    };
    let job = if run["seconds"].is_null() {
        write()
    } else if run["warm_up"] == true {
        read(SECOND)
    } else {
        read(Duration::ZERO)
    };
    let bytes = number("bytes");
    let speed = number("bytes_per_second");
    let report = Report {
        processor: Processor {
            user: share("user"),
            system: share("system"),
        },
        ..report(
            bytes,
            speed,
            Duration::from_millis(bytes.saturating_mul(1000) / speed),
        )
    };
    let counted = Counted::between(
        &drive(),
        Some(counters(0, 0)),
        Some(counters(number("read"), number("written"))),
        Duration::from_millis(number("elapsed_ms")),
    );
    Check::of(&job, &report, counted)
}

fn runs(text: &str) -> Vec<Value> {
    let runs: Vec<Value> = serde_json::from_str(text).unwrap_or_else(|error| panic!("{error}"));
    assert_ne!(runs.len(), 0);
    runs
}

#[test]
fn the_jobs_on_idle_laptops_are_verified_and_alone() {
    let mut limited = 0;
    for run in runs(include_str!("testdata/runs/quiet.json")) {
        let check = recorded(&run);
        assert_eq!(check.trust, Trust::Verified, "{run}");
        assert!(!check.other_activity, "{run}");
        limited += usize::from(check.limited_by_processor);
    }
    // Small random requests, many at once, as spike 2 found.
    assert!(limited > 0);
}

#[test]
fn the_disturbed_jobs_are_not_alone() {
    for run in runs(include_str!("testdata/runs/disturbed.json")) {
        let check = recorded(&run);
        assert_eq!(check.trust, Trust::Verified, "{run}");
        assert!(check.other_activity, "{run}");
    }
}
