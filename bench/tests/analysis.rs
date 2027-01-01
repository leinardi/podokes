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

//! What the values say: the rounds recorded in spike 4 (`testdata/runs/rounds.json`, the first run of
//! each row in ten tests), the curves of spike 5 with its made-up ones (`testdata/runs/curves.json`),
//! and both sides of every threshold.

use std::{collections::BTreeMap, time::Duration};

use bench::{
    analysis::{
        Course, Drop, JUDGED_FROM, Load, Power, Summary, Verdict, WATCHED, Warning, compare,
        course, ends_slow, full_speed, is_uneven, warnings,
    },
    event::{EndedBy, Failure, How, WriteEnd},
    schedule::{Folder, block_sizes},
    state::{Direction, Finding, FullSpeed, FullSpeeds, Results, Sustained, ValueId, ValueResult},
    test::Shape,
    verify::{Trust, Unverified},
};
use machine::{counters::Counters, load::CpuTimes, power::PowerSource};

const MB: u64 = 1_000_000;

fn summary(values: &[u64]) -> Summary {
    Summary::of(values).unwrap_or_else(|| panic!("no values"))
}

#[test]
fn a_summary_has_the_middle_and_the_range() {
    assert_eq!(Summary::of(&[]), None);
    assert_eq!(
        summary(&[5, 1, 9]),
        Summary {
            median: 5,
            lowest: 1,
            highest: 9,
            repeats: 3
        }
    );
    assert_eq!(summary(&[4, 1, 9, 8]).median, 6);
    assert_eq!(summary(&[7]).median, 7);
}

#[test]
fn three_repeats_more_than_a_quarter_apart_varied_a_lot() {
    assert!(!summary(&[100, 100, 125]).varied_a_lot());
    assert!(summary(&[100, 100, 126]).varied_a_lot());
    assert!(summary(&[90, 100, 116]).varied_a_lot());
    assert!(!summary(&[100, 200]).varied_a_lot());
}

#[test]
fn a_difference_needs_ranges_apart_and_more_than_5_percent() {
    let reference = summary(&[98, 100, 102]);
    let verdict = |values: &[u64]| compare(&reference, &summary(values)).verdict;
    assert_eq!(verdict(&[103, 106, 107]), Verdict::Faster);
    assert_eq!(verdict(&[103, 105, 107]), Verdict::NoMeaningfulDifference);
    assert_eq!(verdict(&[102, 106, 107]), Verdict::NoMeaningfulDifference);
    assert_eq!(verdict(&[90, 94, 97]), Verdict::Slower);
    assert_eq!(verdict(&[90, 95, 97]), Verdict::NoMeaningfulDifference);
    assert_eq!(verdict(&[90, 94, 98]), Verdict::NoMeaningfulDifference);
    let change = compare(&reference, &summary(&[110])).change;
    assert!((change - 10.0).abs() < 1e-9, "{change}");
}

/// Ten values of every row, on each laptop.
fn rounds() -> BTreeMap<String, BTreeMap<String, Vec<u64>>> {
    serde_json::from_str(include_str!("testdata/runs/rounds.json"))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// The share of all ways to split ten values into two results of five that give `verdict` when the
/// second one is slowed to `percent`.
fn share(values: &[u64], percent: u64, verdict: impl Fn(Verdict) -> bool) -> f64 {
    assert_eq!(values.len(), 10);
    let (mut splits, mut given) = (0_u32, 0_u32);
    for mask in 0_u32..1 << 10 {
        if mask.count_ones() != 5 {
            continue;
        }
        let side = |bit| {
            values
                .iter()
                .enumerate()
                .filter(move |(at, _)| (mask >> at) & 1 == bit)
                .map(|(_, value)| *value)
        };
        let first: Vec<u64> = side(1).collect();
        let second: Vec<u64> = side(0).map(|value| value / 100 * percent).collect();
        splits += 1;
        given += u32::from(verdict(
            compare(&summary(&first), &summary(&second)).verdict,
        ));
    }
    assert_eq!(splits, 252);
    f64::from(given) / f64::from(splits)
}

/// The table "The rule" of spike 4, for five rounds.
#[test]
fn the_rule_does_on_the_recorded_rounds_what_spike_4_says() {
    let is_slower = |verdict| verdict == Verdict::Slower;
    let rounds = rounds();
    for (laptop, rows) in &rounds {
        assert_eq!(rows.len(), 8);
        for (row, values) in rows {
            let alarms = share(values, 100, |verdict| {
                verdict != Verdict::NoMeaningfulDifference
            });
            assert!(alarms <= 0.008, "{laptop} {row}: {alarms}");
        }
        // A steady row shows a drive that is 10 % slower.
        let seen = share(&rows["seq-read-1m-q8"], 90, is_slower);
        assert!(seen > 0.999, "{laptop}: {seen}");
    }
    let seen = share(&rounds["laptop-1"]["seq-write-1m-q8"], 70, is_slower);
    assert!((seen - 0.72).abs() < 0.01, "{seen}");
    let seen = share(&rounds["laptop-2"]["seq-write-1m-q8"], 70, is_slower);
    // One split of the 252, which the table rounds to 0 %.
    assert!(seen < 0.005, "{seen}");
}

/// The laptop that writes at one of two speeds.
#[test]
fn two_speeds_vary_a_lot_and_steady_reads_do_not() {
    let rounds = rounds();
    assert!(summary(&rounds["laptop-2"]["seq-write-1m-q8"]).varied_a_lot());
    for rows in rounds.values() {
        assert!(!summary(&rows["seq-read-1m-q8"]).varied_a_lot());
    }
}

#[test]
fn full_speed_is_the_smallest_size_at_nine_tenths_of_the_highest() {
    assert_eq!(full_speed(&[]), None);
    let curve = [(4, 100), (8, 899), (16, 900), (32, 1000), (64, 950)];
    assert_eq!(full_speed(&curve), Some(16));
    let reversed: Vec<_> = curve.iter().rev().copied().collect();
    assert_eq!(full_speed(&reversed), Some(16));
}

fn curves() -> BTreeMap<String, Vec<u64>> {
    serde_json::from_str(include_str!("testdata/runs/curves.json"))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// The table "The rule" of spike 5.
#[test]
fn the_curves_of_spike_5_get_their_verdicts() {
    let curves = curves();
    let drops = [
        ("stick", 9),
        ("made up: step to 30 %", 60),
        ("made up: step with swings", 60),
        ("made up: slow start, then step", 63),
    ];
    assert_eq!(curves.len(), 12);
    for (name, curve) in &curves {
        let expected = drops.iter().find(|(drop, _)| drop == name);
        match (course(curve), expected) {
            (Course::Dropped(drop), Some((_, seconds))) => {
                assert_eq!(drop.after, Duration::from_secs(*seconds), "{name}");
            }
            (Course::TooLate, None) => assert_eq!(name, "made up: drop 10 s before the end"),
            (Course::NoDrop, None) => {}
            (other, _) => panic!("{name}: {other:?}"),
        }
    }
    let Course::Dropped(stick) = course(&curves["stick"]) else {
        panic!("no drop");
    };
    // After 9 s and 175 MB, from 19.9 to 7.3 MB/s.
    assert_eq!(stick.written, 174_600_000);
    assert_eq!(stick.level_before, 19_900_000);
    assert_eq!(stick.speed_after, 7_299_739);
}

#[test]
fn a_drop_is_below_70_percent_for_20_levels() {
    let with = |speed: u64, seconds: usize| {
        let mut curve = vec![1000; 30];
        curve.extend(vec![speed; seconds]);
        course(&curve)
    };
    let dropped = Course::Dropped(Drop {
        after: Duration::from_secs(30),
        written: 30_000,
        level_before: 1000,
        speed_after: 699,
    });
    // The median of 10 s is below once six of them are, so 25 s have 20 levels there.
    assert_eq!(with(699, 25), dropped);
    assert_eq!(with(699, 24), Course::TooLate);
    assert_eq!(with(700, 60), Course::NoDrop);
    assert_eq!(with(699, 3), Course::NoDrop);
    // A speed that comes back was no drop.
    let mut back = vec![1000; 30];
    back.extend(vec![300; 40]);
    back.extend(vec![1000; 10]);
    assert_eq!(course(&back), Course::NoDrop);
    assert_eq!(course(&[1000; 9]), Course::TooShort);
    assert_eq!(course(&[]), Course::TooShort);
    assert_eq!(course(&[1000; 10]), Course::NoDrop);
    // A drive that stands still has no speed to fall from.
    assert_eq!(course(&[0; 60]), Course::NoDrop);
}

#[test]
fn one_slow_second_at_the_end_is_told_from_a_swing_and_a_stall() {
    let after = |end: &[u64]| [&[1000; 30], end].concat();
    assert!(ends_slow(&after(&[699])));
    assert!(ends_slow(&after(&[699, 699, 699])));
    assert!(!ends_slow(&after(&[700])));
    assert!(!ends_slow(&after(&[300, 300, 300, 1000])));
    // In a short curve the fall itself would pass for a swing.
    assert!(ends_slow(&[&[1000; 12][..], &[300; 3]].concat()));
    assert!(ends_slow(&[&[1000; 10][..], &[300]].concat()));
    // It is no course of its own.
    assert_eq!(course(&after(&[699])), Course::NoDrop);
    let swinging: Vec<u64> = (0..40)
        .map(|second| if second % 2 == 0 { 1000 } else { 500 })
        .collect();
    assert!(!ends_slow(&swinging));
    assert!(!ends_slow(&[1000; 9]));
    assert!(!ends_slow(&[0; 60]));
    assert!(!ends_slow(&[]));
}

#[test]
fn the_curves_of_the_stick_and_the_hard_disk_are_uneven() {
    let curves = curves();
    for (name, expected) in [
        ("stick", true),
        ("hard-disk", true),
        ("sata-ssd", false),
        ("usb-ssd", false),
        ("made up: slow decline to 76 %", false),
        ("made up: one stall of 4 s", false),
    ] {
        assert_eq!(is_uneven(&curves[name]), expected, "{name}");
    }
    let swinging = |by: u64| -> Vec<u64> {
        (0..40)
            .map(|second| 1000 + if second % 2 == 0 { by } else { 0 })
            .collect()
    };
    // The level is in the middle: 222 around 1111 is just under 20 %.
    assert!(!is_uneven(&swinging(222)));
    assert!(is_uneven(&swinging(223)));
    assert!(!is_uneven(&[0; 40]));
    assert!(!is_uneven(&[]));
}

fn load(moved: u64, busy: u64, idle: u64) -> Load {
    Load {
        drive: Some(Counters {
            read_bytes: moved,
            written_bytes: 0,
            busy_milliseconds: 0,
        }),
        processor: Some(CpuTimes {
            user: busy,
            idle,
            ..CpuTimes::default()
        }),
    }
}

#[test]
fn a_busy_computer_is_warned_of_before_a_start() {
    let quiet = Power::default();
    let after =
        |moved, busy, idle| warnings(load(0, 0, 0), load(moved, busy, idle), WATCHED, quiet);
    // 10 MB/s over 5 s, and half of the processor.
    assert_eq!(after(50 * MB, 50, 50), []);
    assert_eq!(after(50 * MB + 5, 50, 50), [Warning::BusyDrive]);
    assert_eq!(after(0, 51, 49), [Warning::BusyProcessor]);
    let power = Power {
        source: Some(PowerSource::Battery),
        is_saving: true,
    };
    assert_eq!(
        warnings(load(0, 0, 0), load(99 * MB, 9, 1), WATCHED, power),
        [
            Warning::BusyDrive,
            Warning::BusyProcessor,
            Warning::OnBattery,
            Warning::PowerSaver
        ]
    );
    let mains = Power {
        source: Some(PowerSource::Mains),
        is_saving: false,
    };
    assert_eq!(warnings(load(0, 0, 0), load(0, 0, 9), WATCHED, mains), []);
}

#[test]
fn what_cannot_be_read_warns_of_nothing() {
    let nothing = Load::default();
    let busy = load(99 * MB, 9, 1);
    for (before, after) in [(nothing, busy), (busy, nothing), (busy, load(0, 0, 0))] {
        assert_eq!(warnings(before, after, WATCHED, Power::default()), []);
    }
    let start = load(0, 0, 0);
    let at_once = warnings(start, load(99 * MB, 0, 1), Duration::ZERO, Power::default());
    assert_eq!(at_once, []);
}

/// The values of a finished test of block sizes, which reads and writes from 64 KiB on at full speed.
fn block_size_values() -> Results {
    let directions = [Direction::Reading, Direction::Writing];
    let values = directions.into_iter().flat_map(|direction| {
        block_sizes().map(|size| ValueResult {
            id: ValueId {
                folder: Folder::Drive,
                shape: Shape::sequential(size, 8),
                direction,
            },
            summary: summary(&[(size.min(64 << 10) >> 10) * MB; 3]),
            trust: Trust::Verified,
            varied_a_lot: false,
            other_activity: false,
            limited_by_processor: false,
        })
    });
    Results {
        values: values.collect(),
        sustained: None,
    }
}

/// Each of the things that take the full speeds away, alone.
#[test]
fn full_speeds_are_named_only_when_every_value_counts() {
    let whole = block_size_values();
    let full = FullSpeed {
        highest: 64 * MB,
        from: 64 << 10,
    };
    let found = Some(FullSpeeds {
        reading: full,
        writing: full,
    });
    assert_eq!(whole.full_speeds(&How::Finished, false), found);

    assert_eq!(whole.full_speeds(&How::Finished, true), None, "damaged");
    for how in [
        How::Stopped,
        How::LimitReached,
        How::Failed(Failure::Unplugged),
    ] {
        assert_eq!(whole.full_speeds(&how, false), None, "{how:?}");
    }
    let changed = |change: &dyn Fn(&mut Vec<ValueResult>)| {
        let mut results = whole.clone();
        change(&mut results.values);
        results.full_speeds(&How::Finished, false)
    };
    for index in [0, 12, 13, 25] {
        let missing = changed(&|values| {
            values.remove(index);
        });
        assert_eq!(missing, None, "{index} is missing");
        let fewer = changed(&|values| values[index].summary.repeats = 2);
        assert_eq!(fewer, None, "{index} has two repeats");
        let from_memory = changed(&|values| values[index].trust = Trust::NotFromDrive);
        assert_eq!(from_memory, None, "{index} is from memory");
        let not_verified = changed(&|values| {
            values[index].trust = Trust::NotVerified(Unverified::NoCounters);
        });
        assert_eq!(not_verified, found, "{index} is not verified");
    }
    // The order in which they were measured says nothing.
    assert_eq!(changed(&|values| values.reverse()), found);
}

/// What a sustained write found is not said of a damaged record, nor where its seconds have no course, and of one that
/// failed only its drop.
#[test]
fn a_finding_needs_a_course_and_a_whole_record() {
    let drop = Course::Dropped(Drop {
        after: Duration::from_secs(30),
        written: 30,
        level_before: 3,
        speed_after: 1,
    });
    let found = |course, how: &How, is_damaged| {
        let results = Results {
            values: Vec::new(),
            sustained: Some(Sustained {
                course,
                is_uneven: true,
                seconds: 40,
                after_request: 11,
                counted: 1,
                gaps: Vec::new(),
                end: Some(WriteEnd {
                    by: EndedBy::Time,
                    after: Duration::from_secs(40),
                }),
            }),
        };
        results.finding(how, is_damaged)
    };
    let failed = How::Failed(Failure::Unplugged);
    for course in [drop, Course::NoDrop, Course::TooLate, Course::TooShort] {
        let is_drop = course == drop;
        for (how, ended_by) in [
            (&How::Finished, Some(EndedBy::Time)),
            (&How::LimitReached, Some(EndedBy::Time)),
            (&How::Stopped, Some(EndedBy::User)),
            (&failed, is_drop.then_some(EndedBy::Time)),
        ] {
            let expected = ended_by.map(|ended_by| Finding { course, ended_by });
            assert_eq!(found(Some(course), how, false), expected, "{how:?}");
            assert_eq!(found(Some(course), how, true), None, "damaged");
            assert_eq!(found(None, how, false), None);
        }
        let finding = found(Some(course), &How::Finished, false).unwrap();
        assert_eq!(finding.drop().is_some(), is_drop);
    }
    assert_eq!(Results::default().finding(&How::Finished, false), None);
}

/// A fall of the speed is in as many as nine stretches of 10 s, so a short curve is not said to swing.
#[test]
fn a_curve_swings_only_when_it_is_long_enough_to_tell() {
    let swings = |seconds, after_request, is_uneven| {
        Sustained {
            course: Some(Course::NoDrop),
            is_uneven,
            seconds,
            after_request,
            counted: 0,
            gaps: Vec::new(),
            end: None,
        }
        .swings()
    };
    assert!(swings(JUDGED_FROM, 0, true));
    assert!(!swings(JUDGED_FROM, 1, true));
    assert!(!swings(JUDGED_FROM, 0, false));
}
