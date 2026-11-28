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
use crate::test::{GIB, Rounds, Workloads};

const SECOND: Duration = Duration::from_secs(1);
const FIO: Option<FioVersion> = Some(FioVersion {
    major: 3,
    minor: 43,
});
const GB: u64 = 1_000_000_000;

/// A drive of 500 GB with one filesystem and 200 GB free.
fn place(file_system: &str) -> PlaceFacts {
    PlaceFacts {
        file_system: file_system.to_owned(),
        total_bytes: 490 * GB,
        free_bytes: 200 * GB,
        drive_bytes: Some(500 * GB),
        obstacle: None,
        counters: DriveCounters::Readable,
    }
}

fn test(kind: Kind) -> Test {
    Test { kind, limit: None }
}

fn quick() -> Test {
    test(Kind::Quick(Quick::default()))
}

fn limited(kind: Kind, bytes: u64, time: Duration) -> Test {
    Test {
        kind,
        limit: Some(RunLimit::new(bytes, time).expect("a valid limit")),
    }
}

fn schedule(test: Test, place: &PlaceFacts) -> Schedule {
    Schedule::new(test, place, FIO).expect("the test can run")
}

fn mb_per_second(speed: u64) -> Speed {
    Speed::new(speed * 1_000_000).expect("not zero")
}

/// A step in short: "file", "read seq 1024k q8 1+3s", "write rnd 4k q1 32M 5s", with the folder
/// when it is that of normal files.
fn short(action: Action) -> String {
    let normal = |folder| match folder {
        Folder::Drive => "",
        Folder::NormalFiles => " normal",
    };
    match action {
        Action::WriteFile { folder, bytes } => format!("file {}M{}", bytes / MIB, normal(folder)),
        Action::ReserveFile { folder, bytes } => {
            format!("reserve {}M{}", bytes / MIB, normal(folder))
        }
        Action::Run(job) => {
            let access = match job.shape.access {
                Access::Sequential => "seq",
                Access::Random => "rnd",
            };
            let shape = format!(
                "{access} {}k q{}",
                job.shape.block_size / KIB,
                job.shape.depth
            );
            let folder = normal(job.folder);
            match job.work {
                Work::Read { warm_up, time } => format!(
                    "read {shape} {}+{}s{folder}",
                    warm_up.as_secs(),
                    time.as_secs()
                ),
                Work::Write { amount, at_most } => format!(
                    "write {shape} {}M {}s{folder}",
                    amount / MIB,
                    at_most.as_secs()
                ),
            }
        }
    }
}

/// The steps of a round, in short.
fn round(schedule: &Schedule, round: u8) -> Vec<String> {
    schedule
        .steps()
        .iter()
        .filter(|step| step.round == round)
        .map(|step| short(step.action))
        .collect()
}

fn rounds(schedule: &Schedule) -> u8 {
    schedule.steps().last().expect("a step").round
}

#[test]
fn the_quick_test_has_five_rounds_with_random_writes_last() {
    let schedule = schedule(quick(), &place("ext4"));
    assert_eq!(rounds(&schedule), 5);
    for number in 1..=5 {
        assert_eq!(
            round(&schedule, number),
            [
                "file 1024M",
                "read seq 1024k q8 1+3s",
                "read seq 1024k q1 1+3s",
                "read rnd 4k q32 1+3s",
                "read rnd 4k q1 1+3s",
                "write seq 1024k q8 512M 5s",
                "write seq 1024k q1 512M 5s",
                "write rnd 4k q32 128M 5s",
                "write rnd 4k q1 32M 5s",
            ]
        );
    }
    // "About 12 GB written on a fast drive".
    assert_eq!(schedule.writes_at_most(), 5 * (1024 + 1184) * MIB);
}

#[test]
fn the_quick_test_writes_in_both_folders_of_btrfs() {
    let schedule = schedule(quick(), &place("btrfs"));
    assert_eq!(rounds(&schedule), 5);
    assert_eq!(
        round(&schedule, 5),
        [
            "file 1024M",
            "file 1024M normal",
            "read seq 1024k q8 1+3s",
            "read seq 1024k q1 1+3s",
            "read rnd 4k q32 1+3s",
            "read rnd 4k q1 1+3s",
            "write seq 1024k q8 512M 5s",
            "write seq 1024k q1 512M 5s",
            "write seq 1024k q8 512M 5s normal",
            "write seq 1024k q1 512M 5s normal",
            "write rnd 4k q32 128M 5s",
            "write rnd 4k q1 32M 5s",
            "write rnd 4k q32 128M 5s normal",
            "write rnd 4k q1 32M 5s normal",
        ]
    );
}

#[test]
fn reading_only_still_writes_its_file() {
    let kind = Kind::Quick(Quick {
        directions: Directions::ReadingOnly,
        rounds: Rounds::new(2).expect("a valid number"),
        ..Quick::default()
    });
    // On Btrfs too it needs one file: only writes differ between the folders.
    for file_system in ["ext4", "btrfs"] {
        let schedule = schedule(test(kind), &place(file_system));
        assert_eq!(rounds(&schedule), 2);
        assert_eq!(
            round(&schedule, 1),
            [
                "file 1024M",
                "read seq 1024k q8 1+3s",
                "read seq 1024k q1 1+3s",
                "read rnd 4k q32 1+3s",
                "read rnd 4k q1 1+3s",
            ]
        );
        assert_eq!(schedule.writes_at_most(), 2 * GIB);
    }
}

#[test]
fn one_workload_is_measured_alone() {
    let kind = Kind::Quick(Quick {
        workloads: Workloads::One(Workload::SmallOne),
        ..Quick::default()
    });
    let schedule = schedule(test(kind), &place("ext4"));
    assert_eq!(
        round(&schedule, 1),
        [
            "file 1024M",
            "read rnd 4k q1 1+3s",
            "write rnd 4k q1 32M 5s",
        ]
    );
}

#[test]
fn block_sizes_have_three_rounds_in_one_folder() {
    let sizes = [
        "4k", "8k", "16k", "32k", "64k", "128k", "256k", "512k", "1024k", "2048k", "4096k",
        "8192k", "16384k",
    ];
    let reads = sizes.map(|size| format!("read seq {size} q8 0+2s"));
    let writes = sizes.map(|size| format!("write seq {size} q8 128M 2s"));
    let expected: Vec<String> = std::iter::once("file 1024M".to_owned())
        .chain(reads)
        .chain(writes)
        .collect();
    for file_system in ["ext4", "btrfs"] {
        let schedule = schedule(test(Kind::BlockSizes), &place(file_system));
        assert_eq!(rounds(&schedule), 3);
        for number in 1..=3 {
            assert_eq!(round(&schedule, number), expected);
        }
    }
}

/// The limits of a sustained write with `write` in `place`.
fn sustained(write: SustainedWrite, place: &PlaceFacts) -> SustainedLimit {
    schedule(test(Kind::SustainedWrite(write)), place)
        .sustained_limit()
        .expect("a sustained write")
}

/// `bytes` in whole MiB.
fn whole(bytes: u64) -> u64 {
    bytes / MIB * MIB
}

#[test]
fn a_sustained_write_is_one_job_in_one_folder() {
    for file_system in ["ext4", "btrfs"] {
        let schedule = schedule(
            test(Kind::SustainedWrite(SustainedWrite::default())),
            &place(file_system),
        );
        let amount = 50 * GB / MIB;
        assert_eq!(
            round(&schedule, 1),
            [
                format!("reserve {amount}M"),
                format!("write seq 1024k q8 {amount}M 120s"),
            ]
        );
        assert_eq!(rounds(&schedule), 1);
        assert_eq!(schedule.writes_at_most(), whole(50 * GB));
    }
}

#[test]
fn a_sustained_write_takes_the_smallest_amount() {
    let default = SustainedWrite::default();
    let by_capacity = sustained(default, &place("ext4"));
    assert_eq!(
        by_capacity,
        SustainedLimit {
            time: 120 * SECOND,
            bytes: whole(50 * GB),
            bytes_from: AmountFrom::Setting,
        }
    );
    let nearly_full = PlaceFacts {
        free_bytes: 10 * GB,
        ..place("ext4")
    };
    let by_space = sustained(default, &nearly_full);
    assert_eq!(by_space.bytes, whole(9 * GB));
    assert_eq!(by_space.bytes_from, AmountFrom::FreeSpace);
    let unknown_drive = PlaceFacts {
        drive_bytes: None,
        ..place("ext4")
    };
    assert_eq!(sustained(default, &unknown_drive).bytes, whole(49 * GB));
}

#[test]
fn a_filesystem_that_fills_files_with_zeros_takes_no_sustained_write() {
    let test = test(Kind::SustainedWrite(SustainedWrite::default()));
    for (file_system, refusal) in [
        ("vfat", Some(Refusal::FileFilledWithZeros)),
        ("msdos", Some(Refusal::FileFilledWithZeros)),
        ("exfat", None),
        ("ntfs3", None),
    ] {
        assert_eq!(
            Schedule::new(test, &place(file_system), FIO).err(),
            refusal,
            "{file_system}"
        );
    }
}

#[test]
fn a_raised_amount_still_leaves_a_tenth_of_the_free_space() {
    let write = SustainedWrite::new(600 * SECOND, Amount::Bytes(1000 * GB)).expect("valid");
    assert_eq!(
        sustained(write, &place("ext4")),
        SustainedLimit {
            time: 600 * SECOND,
            bytes: whole(180 * GB),
            bytes_from: AmountFrom::FreeSpace,
        }
    );
}

#[test]
fn the_limit_of_a_run_only_shortens_a_sustained_write() {
    let kind = Kind::SustainedWrite(SustainedWrite::default());
    let shorter = schedule(limited(kind, 4 * GIB, 30 * SECOND), &place("ext4"));
    assert_eq!(
        shorter.sustained_limit(),
        Some(SustainedLimit {
            time: 30 * SECOND,
            bytes: 4 * GIB,
            bytes_from: AmountFrom::RunLimit,
        })
    );
    let longer = schedule(limited(kind, 900 * GB, 9000 * SECOND), &place("ext4"));
    let without = schedule(test(kind), &place("ext4"));
    assert_eq!(longer.sustained_limit(), without.sustained_limit());
}

#[test]
fn the_limit_of_a_run_bounds_the_files_and_the_amount() {
    let kind = Kind::Quick(Quick::default());
    let schedule = schedule(limited(kind, 512 * MIB, 30 * SECOND), &place("ext4"));
    assert_eq!(
        schedule.file_size(),
        Some(ScheduledSize::Provisional(FileSize::Mib256))
    );
    assert_eq!(schedule.writes_at_most(), 512 * MIB);
    let estimate = schedule.estimate(&Speeds::new(mb_per_second(500)));
    assert_eq!(estimate.longest, 30 * SECOND);
    // A fast drive does not bring back the larger file.
    let settled = schedule.settle(mb_per_second(3000));
    assert_eq!(
        settled.file_size(),
        Some(ScheduledSize::Settled(FileSize::Mib256))
    );
}

#[test]
fn a_limit_below_the_first_file_is_refused() {
    let refusal = |file_size, bytes| {
        let kind = Kind::Quick(Quick {
            file_size,
            ..Quick::default()
        });
        Schedule::new(limited(kind, bytes, 30 * SECOND), &place("ext4"), FIO).err()
    };
    assert_eq!(
        refusal(FileSizeSetting::Automatic, 63 * MIB),
        Some(Refusal::LimitTooSmall { needed: 64 * MIB })
    );
    assert_eq!(
        refusal(FileSizeSetting::Fixed(FileSize::Gib1), GIB - 1),
        Some(Refusal::LimitTooSmall { needed: GIB })
    );
    assert_eq!(refusal(FileSizeSetting::Fixed(FileSize::Gib1), GIB), None);
}

#[test]
fn a_limit_has_to_hold_both_files_of_btrfs() {
    let with = |file_size, directions, bytes| {
        let kind = Kind::Quick(Quick {
            file_size,
            directions,
            ..Quick::default()
        });
        Schedule::new(limited(kind, bytes, 300 * SECOND), &place("btrfs"), FIO)
            .map(|schedule| schedule.file_size().expect("a file size").size())
    };
    let both = Directions::ReadingAndWriting;
    let automatic = FileSizeSetting::Automatic;
    assert_eq!(with(automatic, both, 2 * GIB), Ok(FileSize::Gib1));
    assert_eq!(with(automatic, both, 1536 * MIB), Ok(FileSize::Mib256));
    assert_eq!(
        with(automatic, both, 100 * MIB),
        Err(Refusal::LimitTooSmall { needed: 128 * MIB })
    );
    let fixed = FileSizeSetting::Fixed(FileSize::Gib1);
    assert_eq!(
        with(fixed, both, 1536 * MIB),
        Err(Refusal::LimitTooSmall { needed: 2 * GIB })
    );
    // Reading only needs one.
    assert_eq!(
        with(fixed, Directions::ReadingOnly, 1536 * MIB),
        Ok(FileSize::Gib1)
    );
}

#[test]
fn an_estimate_ends_where_the_bytes_of_the_limit_do() {
    let kind = Kind::Quick(Quick::default());
    let schedule = schedule(limited(kind, 2 * GIB, 600 * SECOND), &place("ext4"));
    let speeds = Speeds::new(Speed::new(512 * MIB).expect("not zero"));
    let estimate = schedule.estimate(&speeds);
    // A read takes its time, twice its warm-up and the start and end of fio; a write that runs its
    // amount, or its time, and the start and end too.
    let (read, overhead) = (Duration::from_millis(5400), Duration::from_millis(400));
    // The file in 2 s, four reads, and the two writes of 512 MiB that the limit leaves, at 512 MiB/s,
    // in the first round.
    let first_round = 2 * SECOND + 4 * read + 2 * (SECOND + overhead);
    assert_eq!(estimate.shortest, first_round);
    // Writes that write nothing leave the bytes for the file of a second round. Its reads still run,
    // its writes have no byte left.
    let slow_round = 2 * SECOND + 4 * read + 4 * (5 * SECOND + overhead);
    // The requests that wait when the time of the four writes is over: 8 and 1 of 1 MiB, 32 and 1 of
    // 4 KiB.
    let waiting = Duration::from_secs_f64((9.0 + 33.0 / 256.0) / 512.0);
    let longest = slow_round + waiting + 2 * SECOND + 4 * read;
    assert!(estimate.longest.abs_diff(longest) < Duration::from_micros(1));
    // Once the speeds are seen, both ends are the first round.
    let mut speeds = speeds;
    for step in schedule.steps() {
        if let Action::Run(job) = step.action {
            speeds.saw(&job, Speed::new(512 * MIB).expect("not zero"), None);
        }
    }
    let seen = schedule.estimate(&speeds);
    assert_eq!((seen.shortest, seen.longest), (first_round, first_round));
}

#[test]
fn the_first_file_settles_the_size_of_every_round() {
    let first = schedule(quick(), &place("exfat"));
    assert_eq!(
        first.file_size(),
        Some(ScheduledSize::Provisional(FileSize::Gib1))
    );
    let settled = first.settle(mb_per_second(20));
    assert_eq!(
        settled.file_size(),
        Some(ScheduledSize::Settled(FileSize::Mib256))
    );
    for number in 1..=5 {
        assert_eq!(round(&settled, number)[0], "file 256M");
    }
    // Whoever is told the size instead of the speed gets the same schedule.
    assert_eq!(
        schedule(quick(), &place("exfat")).with_size(FileSize::Mib256),
        settled
    );
    // What is settled stays, whatever is seen later.
    assert_eq!(settled.clone().settle(mb_per_second(1)), settled);
}

#[test]
fn a_fixed_size_does_not_follow_the_drive() {
    let kind = Kind::Quick(Quick {
        file_size: FileSizeSetting::Fixed(FileSize::Gib4),
        ..Quick::default()
    });
    let fixed = schedule(test(kind), &place("ext4"));
    assert_eq!(fixed.clone().settle(mb_per_second(1)), fixed);
    assert_eq!(round(&fixed, 1)[0], "file 4096M");
    assert_eq!(
        Schedule::new(test(kind), &place("vfat"), FIO),
        Err(Refusal::FileTooLarge {
            largest: 4095 * MIB
        })
    );
}

#[test]
fn a_sustained_write_needs_the_counters_of_the_drive() {
    let without = |file_system| PlaceFacts {
        counters: DriveCounters::Unreadable,
        ..place(file_system)
    };
    let refusal = |test, place: &PlaceFacts| Schedule::new(test, place, FIO).err();
    let sustained = test(Kind::SustainedWrite(SustainedWrite::default()));
    assert_eq!(
        refusal(sustained, &without("ext4")),
        Some(Refusal::NoCounters)
    );
    // Where it could not run in any case, that is what is said.
    assert_eq!(
        refusal(sustained, &without("vfat")),
        Some(Refusal::FileFilledWithZeros)
    );
    // The other tests run without, and are not verified.
    assert_eq!(refusal(quick(), &without("ext4")), None);
    assert_eq!(refusal(test(Kind::BlockSizes), &without("ext4")), None);
}

#[test]
fn a_place_or_a_fio_that_does_not_do_is_refused() {
    let refused = |obstacle| {
        let place = PlaceFacts {
            obstacle: Some(obstacle),
            ..place("ext4")
        };
        Schedule::new(quick(), &place, FIO).err()
    };
    assert_eq!(refused(Obstacle::ReadOnly), Some(Refusal::ReadOnly));
    assert_eq!(refused(Obstacle::NoAccess), Some(Refusal::NoAccess));
    let with = |fio| Schedule::new(quick(), &place("ext4"), fio).err();
    assert_eq!(with(None), Some(Refusal::FioMissing));
    let version = |major, minor| FioVersion { major, minor };
    let old = version(3, 40);
    assert_eq!(with(Some(old)), Some(Refusal::FioTooOld(old)));
    assert_eq!(with(Some(version(3, 41))), None);
    assert_eq!(with(Some(version(4, 0))), None);
}

#[test]
fn a_test_leaves_a_tenth_of_the_free_space() {
    let with = |test, file_system, free_bytes| {
        let place = PlaceFacts {
            free_bytes,
            ..place(file_system)
        };
        Schedule::new(test, &place, FIO).err()
    };
    let needed = (GIB * 10).div_ceil(9);
    assert_eq!(with(quick(), "ext4", needed), None);
    assert_eq!(
        with(quick(), "ext4", needed - 1),
        Some(Refusal::NotEnoughSpace {
            free: needed - 1,
            needed
        })
    );
    // Two files, and what copy-on-write stores beside the second.
    let needed = ((2 * 1024 + 1184) * MIB * 10).div_ceil(9);
    assert_eq!(with(quick(), "btrfs", needed), None);
    assert_eq!(
        with(quick(), "btrfs", needed - 1),
        Some(Refusal::NotEnoughSpace {
            free: needed - 1,
            needed
        })
    );
    let sustained = test(Kind::SustainedWrite(SustainedWrite::default()));
    assert!(matches!(
        with(sustained, "ext4", MIB),
        Some(Refusal::NotEnoughSpace { .. })
    ));
}

/// The estimate of a quick test in minutes, once the size of its files is settled at `first` and
/// files are written at `writing`.
fn quick_minutes(first: Speed, speeds: &Speeds) -> (f64, f64) {
    let estimate = schedule(quick(), &place("ext4"))
        .settle(first)
        .estimate(speeds);
    (
        estimate.shortest.as_secs_f64() / 60.0,
        estimate.longest.as_secs_f64() / 60.0,
    )
}

#[test]
fn slow_drives_take_what_the_research_says() {
    // The USB stick of spike 5: 20 MB/s at first, 7.5 MB/s after its drop.
    let after_the_drop = Speed::new(7_500_000).expect("not zero");
    let (shortest, longest) = quick_minutes(mb_per_second(20), &Speeds::new(after_the_drop));
    assert!((6.2..=6.9).contains(&shortest), "{shortest}");
    assert!((6.2..=6.9).contains(&longest), "{longest}");

    // The hard disk: 105 MB/s in order, 0.6 MB/s for small pieces. Its quick test took 4.6 minutes in
    // task 8 of M2.
    let mut speeds = Speeds::new(mb_per_second(105));
    for step in schedule(quick(), &place("ext4")).steps() {
        if let Action::Run(job) = step.action
            && job.shape.access == Access::Random
        {
            speeds.saw(&job, Speed::new(600_000).expect("not zero"), None);
        }
    }
    let (shortest, longest) = quick_minutes(mb_per_second(105), &speeds);
    assert!((4.2..=4.7).contains(&shortest), "{shortest}");
    assert!((4.2..=4.7).contains(&longest), "{longest}");
}

#[test]
fn an_estimate_counts_how_long_the_last_requests_took() {
    // A slow stick in M3's task 9: 5 s of small pieces, many at once, ended after 21.65 s.
    let schedule = schedule(quick(), &place("ext4"));
    let estimated = |took: Option<Duration>| {
        let mut speeds = Speeds::new(mb_per_second(5));
        for step in schedule.steps() {
            if let Action::Run(job) = step.action {
                let is_slow = job.shape.access == Access::Random && job.shape.depth > 1;
                speeds.saw(
                    &job,
                    Speed::new(100_000).expect("not zero"),
                    took.filter(|_| is_slow),
                );
            }
        }
        schedule.estimate(&speeds)
    };
    let usual = estimated(None);
    let slow = estimated(Some(Duration::from_millis(21_650)));
    // 16.65 s instead of 0.4 s, in five rounds.
    assert_eq!(
        slow.longest,
        usual.longest + 5 * Duration::from_millis(16_250)
    );
    assert_eq!(slow.shortest, slow.longest);
    // One that took no longer than it was to write counts the start and end of fio.
    assert_eq!(estimated(Some(SECOND)), usual);
}

#[test]
fn block_sizes_on_a_slow_stick_count_the_requests_that_wait() {
    // The slow stick in M4's task 5: its first file of 64 MiB took 11.29 s, and the test 375 s.
    let writing = Speed::of(64 * MIB, Duration::from_millis(11_288)).expect("not zero");
    let estimate = schedule(test(Kind::BlockSizes), &place("vfat"))
        .settle(writing)
        .estimate(&Speeds::new(writing));
    let took = Duration::from_secs(375);
    assert!(estimate.shortest <= estimate.longest);
    for estimated in [estimate.shortest, estimate.longest] {
        assert!(estimated.abs_diff(took) < took / 10, "{estimate:?}");
    }
}

#[test]
fn an_estimate_narrows_with_what_was_seen() {
    let schedule = schedule(quick(), &place("ext4"));
    let mut speeds = Speeds::new(mb_per_second(1000));
    let before = schedule.estimate(&speeds);
    assert!(before.shortest < before.longest);
    for step in schedule.steps() {
        if let Action::Run(job) = step.action {
            speeds.saw(&job, mb_per_second(900), None);
            speeds.saw(&job, mb_per_second(1000), None);
        }
    }
    let after = schedule.estimate(&speeds);
    assert_eq!(after.shortest, after.longest);
    assert_eq!(after.shortest, before.shortest);
    // What is left after the first round.
    let left: Vec<Step> = schedule
        .steps()
        .iter()
        .filter(|step| step.round > 1)
        .copied()
        .collect();
    let left = estimate(&left, &speeds, None, Duration::ZERO);
    assert_eq!(left.longest * 5, after.longest * 4);
}

#[test]
fn a_sustained_write_ends_at_its_amount_or_its_time() {
    let schedule = schedule(
        test(Kind::SustainedWrite(SustainedWrite::default())),
        &place("ext4"),
    );
    let mut speeds = Speeds::new(mb_per_second(100));
    let slow = schedule.estimate(&speeds);
    // The job's time, the start and end of fio, and the 8 MiB that wait at the end.
    let whole = Duration::from_millis(120_400);
    let waiting = |speed: Speed| speed.time_for(8 * MIB);
    let slowest = whole + waiting(mb_per_second(100));
    assert_eq!((slow.shortest, slow.longest), (slowest, slowest));
    // 50 GB in 10 s, if the drive keeps the speed.
    speeds.set_writing(mb_per_second(5000));
    let fast = schedule.estimate(&speeds);
    assert_eq!(fast.shortest.as_millis().div_ceil(1000), 11);
    assert_eq!(fast.longest, whole + waiting(mb_per_second(5000)));
}
