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

use std::{ffi::OsString, os::unix::ffi::OsStringExt as _, path::Path, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{
    schedule::{Job, Work},
    test::{Access, KIB, MIB},
};

/// The name of every job.
pub(super) const JOB_NAME: &str = "podokes";

/// How fio gives its requests to the kernel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    /// `io_uring`, the first choice.
    IoUring,
    /// libaio, where the system refuses `io_uring`.
    Libaio,
}

impl Engine {
    /// The name fio has for it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::IoUring => "io_uring",
            Self::Libaio => "libaio",
        }
    }
}

/// The file of a job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target<'a> {
    /// What this descriptor of fio is open on, whatever became of its name: to run the job.
    Descriptor(u32),
    /// What has this path: to show the job.
    Path(&'a Path),
}

/// The arguments of `job` for fio, after the name of the program. The runner and Copy Commands both
/// take them from here.
#[must_use]
pub fn arguments(job: &Job, engine: Engine, target: Target<'_>) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = vec![format!("--name={JOB_NAME}").into(), filename(target)];
    arguments.extend(options(job, engine).into_iter().map(OsString::from));
    arguments
}

/// The arguments of `job` but for its name and file.
pub(super) fn options(job: &Job, engine: Engine) -> Vec<String> {
    let access = match (job.shape.access, job.work) {
        (Access::Sequential, Work::Read { .. }) => "read",
        (Access::Sequential, Work::Write { .. }) => "write",
        (Access::Random, Work::Read { .. }) => "randread",
        (Access::Random, Work::Write { .. }) => "randwrite",
    };
    let mut options = vec![
        format!("--size={}", size(job.file_bytes)),
        // The file is the application's: fio neither makes it nor lays it out.
        "--allow_file_create=0".to_owned(),
        "--fallocate=none".to_owned(),
        "--direct=1".to_owned(),
        "--thread".to_owned(),
        format!("--ioengine={}", engine.name()),
        format!("--rw={access}"),
        format!("--bs={}", size(job.shape.block_size)),
        format!("--iodepth={}", job.shape.depth),
        // Another order of the random requests each time, without a map of what was visited.
        "--randrepeat=0".to_owned(),
        "--norandommap".to_owned(),
    ];
    match job.work {
        Work::Read { warm_up, time } => {
            options.push("--time_based".to_owned());
            if !warm_up.is_zero() {
                options.push(format!("--ramp_time={}", seconds(warm_up)));
            }
            options.push(format!("--runtime={}", seconds(time)));
        }
        Work::Write { amount, at_most } => {
            options.push(format!("--io_size={}", size(amount)));
            options.push(format!("--runtime={}", seconds(at_most)));
        }
    }
    // The time of a request from when it is handed over: an engine may do the work already there, as
    // libaio does on files with copy-on-write, and fio's default leaves that out.
    options.push("--lat_percentiles=1".to_owned());
    options.push("--output-format=json".to_owned());
    options
}

fn filename(target: Target<'_>) -> OsString {
    match target {
        Target::Descriptor(number) => format!("--filename=/proc/self/fd/{number}").into(),
        Target::Path(path) => {
            // fio takes a colon for the start of another file name.
            let mut name = b"--filename=".to_vec();
            for byte in path.as_os_str().as_encoded_bytes() {
                if *byte == b':' {
                    name.push(b'\\');
                }
                name.push(*byte);
            }
            OsString::from_vec(name)
        }
    }
}

/// An amount in the largest unit that keeps it whole.
fn size(bytes: u64) -> String {
    if bytes >= MIB && bytes.is_multiple_of(MIB) {
        format!("{}m", bytes / MIB)
    } else if bytes >= KIB && bytes.is_multiple_of(KIB) {
        format!("{}k", bytes / KIB)
    } else {
        bytes.to_string()
    }
}

/// A time in whole seconds if it is one, else in milliseconds, rounded down: a limit is never passed.
fn seconds(time: Duration) -> String {
    if time.subsec_nanos() == 0 {
        time.as_secs().to_string()
    } else {
        format!("{}ms", time.as_millis())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        schedule::{DriveCounters, FioVersion, Folder, PlaceFacts, Schedule},
        test::{Kind, Quick, SustainedWrite, Test},
    };

    /// The options of a job that are not the same in all, joined.
    fn own(job: &Job) -> String {
        let common = [
            "--allow_file_create=0",
            "--fallocate=none",
            "--direct=1",
            "--thread",
            "--ioengine=io_uring",
            "--randrepeat=0",
            "--norandommap",
            "--lat_percentiles=1",
            "--output-format=json",
        ];
        let options = options(job, Engine::IoUring);
        for option in common {
            assert!(options.iter().any(|other| other == option), "{option}");
        }
        let own: Vec<&str> = options
            .iter()
            .map(String::as_str)
            .filter(|option| !common.contains(option))
            .collect();
        own.join(" ")
    }

    /// The jobs of the first round of a test.
    fn jobs(kind: Kind) -> Vec<Job> {
        let place = PlaceFacts {
            file_system: "ext4".to_owned(),
            total_bytes: 1 << 40,
            free_bytes: 1 << 40,
            drive_bytes: Some(100 << 30),
            obstacle: None,
            counters: DriveCounters::Readable,
        };
        let fio = Some(FioVersion {
            major: 3,
            minor: 43,
        });
        Schedule::new(Test { kind, limit: None }, &place, fio)
            .unwrap()
            .jobs(1)
    }

    #[test]
    fn the_quick_test_has_the_jobs_of_the_table() {
        let options: Vec<String> = jobs(Kind::Quick(Quick::default()))
            .iter()
            .map(own)
            .collect();
        assert_eq!(
            options,
            [
                "--size=1024m --rw=read --bs=1m --iodepth=8 --time_based --ramp_time=1 --runtime=3",
                "--size=1024m --rw=read --bs=1m --iodepth=1 --time_based --ramp_time=1 --runtime=3",
                "--size=1024m --rw=randread --bs=4k --iodepth=32 --time_based --ramp_time=1 --runtime=3",
                "--size=1024m --rw=randread --bs=4k --iodepth=1 --time_based --ramp_time=1 --runtime=3",
                "--size=1024m --rw=write --bs=1m --iodepth=8 --io_size=512m --runtime=5",
                "--size=1024m --rw=write --bs=1m --iodepth=1 --io_size=512m --runtime=5",
                "--size=1024m --rw=randwrite --bs=4k --iodepth=32 --io_size=128m --runtime=5",
                "--size=1024m --rw=randwrite --bs=4k --iodepth=1 --io_size=32m --runtime=5",
            ]
        );
    }

    #[test]
    fn block_sizes_and_the_sustained_write_have_theirs() {
        let options: Vec<String> = jobs(Kind::BlockSizes).iter().map(own).collect();
        assert_eq!(options.len(), 26);
        assert_eq!(
            options[0],
            "--size=1024m --rw=read --bs=4k --iodepth=8 --time_based --runtime=2"
        );
        assert_eq!(
            options[25],
            "--size=1024m --rw=write --bs=16m --iodepth=8 --io_size=128m --runtime=2"
        );
        let options: Vec<String> = jobs(Kind::SustainedWrite(SustainedWrite::default()))
            .iter()
            .map(own)
            .collect();
        assert_eq!(
            options,
            ["--size=10240m --rw=write --bs=1m --iodepth=8 --io_size=10240m --runtime=120"]
        );
    }

    #[test]
    fn only_the_name_of_the_file_differs_between_running_and_showing() {
        for job in jobs(Kind::Quick(Quick::default())) {
            let run = arguments(&job, Engine::Libaio, Target::Descriptor(0));
            let shown = arguments(&job, Engine::Libaio, Target::Path(Path::new("/m/a b:c/-f")));
            assert_eq!(run[1], "--filename=/proc/self/fd/0");
            assert_eq!(shown[1], "--filename=/m/a b\\:c/-f");
            assert_eq!(run[0], shown[0]);
            assert_eq!(run[2..], shown[2..]);
        }
    }

    #[test]
    fn a_time_that_was_cut_is_never_longer() {
        assert_eq!(seconds(Duration::from_secs(3)), "3");
        assert_eq!(seconds(Duration::from_micros(1_999_999)), "1999ms");
        assert_eq!(size(4095), "4095");
        assert_eq!(size(12 * KIB), "12k");
    }

    #[test]
    fn a_job_has_one_folder() {
        // Copy Commands has a file for each folder, so every job has to name its own.
        assert!(
            jobs(Kind::BlockSizes)
                .iter()
                .all(|job| job.folder == Folder::Drive)
        );
    }
}
