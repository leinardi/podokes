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

//! The history of the demo (ui.md, "Seeded history"): records of runs that are made up, written as real ones
//! are, into the temporary directory of the demo.

use std::{
    ffi::OsString,
    fs, io,
    path::Path,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use bench::{
    file::RunId,
    lock::ActiveRun,
    record::{Changes, DriveInfo, PlaceInfo, Recorder, RunInfo, Timing, Versions, identity_key},
    schedule::{FioVersion, Schedule},
    state::Direction,
    test::{FileSize, FileSizeSetting, Kind, Quick, SustainedWrite, Test},
};
use machine::{Root, Snapshot, drives::IdentityKey, places::read_folder};

use super::{
    hardware::{Computer, FOLDER, Hardware, OWN_STORAGE, PlaceId},
    performance::{self, Performance},
    player::Player,
    scene::{Comparison, History, Manner},
    script::{AS_USUAL, Evidence, FIO, Script},
};
use crate::{
    config,
    paths::Paths,
    place_entry::{PlaceEntry, entries},
    place_view::facts_of,
    settings::TestSettings,
    write_limit::Offer,
};

/// What the clocks of the demo show: Sunday 20 December 2026, 12:20 UTC.
pub(crate) const NOW_MS: u64 = 1_797_769_200_000;
const HOUR_MS: u64 = 3_600_000;

/// The files of a record that the demo damages.
const JOURNAL: &str = "journal.jsonl";
const RESULT: &str = "result.json";
/// The notes and baselines beside the records.
const MARKS: &str = "history.json";

/// The records of the tests that end in the demo are numbered from here.
const FIRST_ENDED: usize = 0x9000_0000;

/// Notes that more than one run has.
const NEW: &str = "New drive";
const BEFORE: &str = "Before the firmware update";
pub(super) const AFTER: &str = "After the firmware update";

/// A run of the history.
struct Past {
    place: PlaceId,
    kind: Kind,
    days_ago: u64,
    factors: [[u64; 2]; 4],
    /// The round in which it was stopped, if it was.
    stopped_in: Option<u8>,
    note: Option<&'static str>,
    is_baseline: bool,
}

impl Past {
    const fn noted(self, note: &'static str) -> Self {
        Self {
            note: Some(note),
            ..self
        }
    }

    const fn marked(self) -> Self {
        Self {
            is_baseline: true,
            ..self
        }
    }
}

fn past(place: PlaceId, kind: Kind, days_ago: u64) -> Past {
    Past {
        place,
        kind,
        days_ago,
        factors: AS_USUAL,
        stopped_in: None,
        note: None,
        is_baseline: false,
    }
}

/// How many runs more there are in "Hundreds of runs".
pub(super) const MANY: usize = 236;

/// The runs on `computer` that make hundreds of them: every third or fourth day one, in one place after the other.
fn many(computer: Computer) -> Vec<Past> {
    use PlaceId::{FPool, HardDisk, Home, Laptop, SataSsd, Steam, Stick, UsbSsd};
    let places = match computer {
        Computer::Desktop => &[Home, Steam, SataSsd, UsbSsd, Stick, HardDisk, FPool][..],
        Computer::Laptop => &[Laptop],
        Computer::None => return Vec::new(),
    };
    let days = (0_u64..).map(|index| 4 + index * 7 / 2);
    let numbered = places.iter().cycle().zip(days).enumerate().take(MANY);
    numbered
        .map(|(number, (place, days_ago))| {
            let kind = if number % 5 == 4 {
                Kind::BlockSizes
            } else {
                Kind::Quick(Quick::default())
            };
            // No two after each other are the same.
            let factor = 960 + days_ago * 7 % 81;
            Past {
                factors: [[factor; 2]; 4],
                ..past(*place, kind, days_ago)
            }
        })
        .collect()
}

/// The runs on `computer`.
fn runs(computer: Computer) -> Vec<Past> {
    use PlaceId::{FPool, Folder, HardDisk, Home, Laptop, SataSsd, Steam, Stick, UsbSsd};
    let quick = Kind::Quick(Quick::default());
    let large_file = Kind::Quick(Quick {
        file_size: FileSizeSetting::Fixed(FileSize::Gib1),
        ..Quick::default()
    });
    let sustained = Kind::SustainedWrite(SustainedWrite::default());
    match computer {
        Computer::None => Vec::new(),
        Computer::Laptop => vec![
            past(Laptop, quick, 232).noted(BEFORE).marked(),
            Past {
                factors: [[1_120, 1_000], [1_000; 2], [1_000, 900], [1_000; 2]],
                ..past(Laptop, quick, 30).noted(AFTER)
            },
            past(Laptop, sustained, 231).noted(BEFORE),
            // It falls after 28 GB instead of 20.
            Past {
                factors: [[1_000, 1_400], [1_000; 2], [1_000; 2], [1_000; 2]],
                ..past(Laptop, sustained, 29).noted(AFTER)
            },
            past(Laptop, Kind::BlockSizes, 230),
        ],
        Computer::Desktop => vec![
            Past {
                factors: [[990; 2]; 4],
                ..past(Home, quick, 281).noted(AFTER)
            },
            Past {
                factors: [[1_010; 2]; 4],
                ..past(Home, quick, 413).noted(NEW).marked()
            },
            Past {
                factors: [[930, 890], [1_000; 2], [1_000; 2], [1_000; 2]],
                ..past(Home, Kind::BlockSizes, 281).noted(AFTER)
            },
            past(Home, Kind::BlockSizes, 413).noted(NEW).marked(),
            past(Steam, sustained, 300),
            past(Steam, quick, 120),
            past(SataSsd, quick, 173),
            past(SataSsd, sustained, 170),
            Past {
                stopped_in: Some(4),
                ..past(UsbSsd, quick, 60).noted("Old cable")
            },
            past(Stick, quick, 465).marked(),
            past(Stick, large_file, 470).noted("With a 1 GB test file"),
            past(Stick, sustained, 460),
            past(HardDisk, quick, 334).noted("Old cable").marked(),
            Past {
                factors: [[1_000, 1_120], [1_150, 1_000], [940, 1_000], [1_000; 2]],
                ..past(HardDisk, quick, 300).noted("New cable")
            },
            Past {
                factors: [[1_000, 800], [1_000, 850], [1_000; 2], [1_000; 2]],
                ..past(HardDisk, quick, 250).noted("Front port")
            },
            past(FPool, quick, 90),
            past(Folder, quick, 45),
        ],
    }
}

/// The drive of `place`, by its letter.
const fn drive(place: PlaceId) -> char {
    match place {
        PlaceId::Home | PlaceId::Steam | PlaceId::Folder => 'A',
        PlaceId::SataSsd => 'B',
        PlaceId::UsbSsd => 'C',
        PlaceId::Stick => 'D',
        PlaceId::HardDisk => 'E',
        PlaceId::FPool => 'F',
        PlaceId::FShare => 'N',
        PlaceId::Laptop => 'H',
        PlaceId::Scratch => 'X',
        PlaceId::GFull | PlaceId::GReadOnly | PlaceId::GNotMounted | PlaceId::GNoAccess => 'G',
    }
}

/// What a test on a place of the demo is made from.
#[derive(Debug)]
pub(super) struct Ground {
    entries: Vec<PlaceEntry>,
}

impl Ground {
    pub(super) fn of(root: &Root) -> Self {
        let folder = read_folder(root, FOLDER);
        Self {
            entries: entries(root, &Snapshot::read(root, OWN_STORAGE), folder.value()),
        }
    }

    fn entry(&self, place: PlaceId) -> Option<&PlaceEntry> {
        self.entries.iter().find(|entry| place.is(entry))
    }

    /// The schedule of `test` in `place`; `None` when it cannot run there.
    fn schedule(&self, place: PlaceId, test: Test) -> Option<Schedule> {
        let facts = facts_of(self.entry(place)?)?;
        Schedule::new(test, &facts, Some(FIO)).ok()
    }

    /// `test` as the window starts it in `place`: a sustained write with the amount that its dialog offers.
    pub(super) fn asked(&self, place: PlaceId, test: Test) -> Option<Test> {
        match test.kind {
            Kind::SustainedWrite(_) => {
                let offer = Offer::of(self.entry(place)?, TestSettings::default()).ok()?;
                offer.usual.test()
            }
            Kind::Quick(_) | Kind::BlockSizes => Some(test),
        }
    }

    /// The run of `test` in `place`, at its start.
    pub(super) fn run(
        &self,
        place: PlaceId,
        test: Test,
        evidence: Evidence,
        factors: [[u64; 2]; 4],
    ) -> Option<Player> {
        self.play(place, test, performance::of(place), evidence, factors)
    }

    /// The run of `test` in `place` that goes like `manner`, at its start. What its counters show is `evidence`,
    /// unless that is a part of the manner.
    pub(super) fn run_like(
        &self,
        manner: Manner,
        place: PlaceId,
        test: Test,
        evidence: Evidence,
    ) -> Option<Player> {
        /// Writing large files is slower.
        const SLOWER: [[u64; 2]; 4] = [[1_000, 780], [1_000, 810], [1_000; 2], [1_000; 2]];
        match manner {
            Manner::Usual => self.run(place, test, evidence, AS_USUAL),
            Manner::SlowerThanBaseline => self.run(place, test, evidence, SLOWER),
            Manner::Marked => {
                let (drive, evidence) = (&performance::VARYING_SSD, Evidence::SmallWritesShared);
                self.play(place, test, drive, evidence, AS_USUAL)
            }
        }
    }

    fn play(
        &self,
        place: PlaceId,
        test: Test,
        performance: &Performance,
        evidence: Evidence,
        factors: [[u64; 2]; 4],
    ) -> Option<Player> {
        let script = Script {
            schedule: self.schedule(place, test)?,
            performance,
            evidence: if place.is_on_known_drive() {
                evidence
            } else {
                Evidence::Unknown
            },
            factors,
        };
        Some(Player::new(script.events()))
    }
}

/// Makes the histories one after the other, however fast the states follow each other.
#[derive(Debug, Default)]
pub(super) struct Seeder {
    last: Mutex<Last>,
}

/// The history that was made last.
#[derive(Debug, Default)]
struct Last {
    /// The state it was for, counted from the first.
    number: u64,
    /// None when it was not finished.
    history: Option<(Computer, History)>,
    /// What there was once it was made. A test that ended and what the user changed are not in it.
    content: Content,
    /// How many tests have ended in the demo.
    ended: usize,
}

/// The names of the records, in their order, and the notes and baselines as they are written.
type Content = (Vec<OsString>, Option<Vec<u8>>);

fn content(paths: &Paths) -> Content {
    let records = fs::read_dir(paths.runs()).into_iter().flatten();
    let mut names: Vec<OsString> = records.flatten().map(|entry| entry.file_name()).collect();
    names.sort_unstable();
    (names, fs::read(paths.data.join(MARKS)).ok())
}

impl Seeder {
    /// Makes the history of the state `number`, unless it is there as it was made, or a later state has its own.
    pub(super) fn seed(
        &self,
        paths: &Paths,
        number: u64,
        computer: Computer,
        history: History,
    ) -> io::Result<()> {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if number < last.number {
            return Ok(());
        }
        last.number = number;
        if last.history == Some((computer, history)) && last.content == content(paths) {
            return Ok(());
        }
        last.history = None;
        seed(paths, computer, history)?;
        last.content = content(paths);
        last.history = Some((computer, history));
        Ok(())
    }

    /// Writes the record of `run`, a `test` in `place` that is over and began just now, into the history of the state
    /// `number`, with the version of fio that it `names`. None when a later state has its own.
    pub(super) fn add(
        &self,
        paths: &Paths,
        number: u64,
        (place, test): (PlaceId, Test),
        names: Option<FioVersion>,
        run: Player,
    ) -> io::Result<Option<RunId>> {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if number < last.number {
            return Ok(None);
        }
        let ground = Ground::of(&Hardware::with(place).root());
        let entry = ground
            .entry(place)
            .ok_or_else(|| io::Error::other(format!("no place {}", place.id())))?;
        // It is none of the tests before, whose records may still be known.
        last.ended += 1;
        let lock = ActiveRun::acquire(&paths.data).map_err(io::Error::other)?;
        let key = identity_key(&paths.data, &lock)?;
        let mut info = info_of(entry, &key, FIRST_ENDED + last.ended, NOW_MS, test)?;
        info.versions.fio = names;
        record(&paths.runs(), &info, run)?;
        Ok(Some(info.id))
    }

    /// Waits for the history that is being made; there is no other after it.
    pub(super) fn end(&self) {
        self.last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .number = u64::MAX;
    }
}

/// Makes the history of `paths` the one of `history` on `computer`. What was there is removed.
pub(super) fn seed(paths: &Paths, computer: Computer, history: History) -> io::Result<()> {
    let directory = paths.runs();
    // A deletion of the state before may still be finished.
    let lock = ActiveRun::acquire(&paths.data).map_err(io::Error::other)?;
    for removed in [
        fs::remove_dir_all(&directory),
        fs::remove_file(paths.data.join(MARKS)),
    ] {
        match removed {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            Ok(()) | Err(_) => {}
        }
    }
    let ground = Ground::of(&Hardware::new(computer).root());
    let key = identity_key(&paths.data, &lock)?;
    let mut runs = runs(computer);
    if history == History::Many {
        runs.extend(many(computer));
    }
    let mut marked = Vec::new();
    for (number, past) in runs.iter().enumerate() {
        let is_left_out = match history {
            History::Empty => true,
            History::Seeded | History::Many | History::Damaged => false,
            History::WithoutDrive(place) => drive(place) == drive(past.place),
            History::WithoutPlace(place) => place == past.place,
        };
        if is_left_out {
            continue;
        }
        let refused = || io::Error::other(format!("no test in {}", past.place.id()));
        let test = Test {
            kind: past.kind,
            limit: None,
        };
        let test = ground.asked(past.place, test).ok_or_else(refused)?;
        let entry = ground.entry(past.place).ok_or_else(refused)?;
        let mut run = ground
            .run(past.place, test, Evidence::Counted, past.factors)
            .ok_or_else(refused)?;
        if let Some(stopped_in) = past.stopped_in {
            run.go_to_step(0, |round, _| round == stopped_in);
            run.stop();
        }
        run.finish();
        let started = NOW_MS - past.days_ago * 24 * HOUR_MS - past.days_ago % 7 * HOUR_MS;
        let info = info_of(entry, &key, number, started, test)?;
        record(&directory, &info, run)?;
        if history == History::Damaged {
            damage(&directory.join(info.id.as_str()), number)?;
        }
        if past.note.is_some() || past.is_baseline {
            marked.push((past, info));
        }
    }
    drop(lock);
    let changes = Changes::begin(&paths.data).map_err(io::Error::other)?;
    for (past, info) in marked {
        if let Some(note) = past.note {
            changes.set_note(&info.id, note).map_err(io::Error::other)?;
        }
        if past.is_baseline {
            changes
                .set_baseline(&info.id, &info.place, info.test.kind)
                .map_err(io::Error::other)?;
        }
    }
    Ok(())
}

/// The runs of A that "Selecting runs to compare" has selected: its quick tests.
pub(super) fn selected(computer: Computer) -> Vec<RunId> {
    let numbers: &[usize] = match computer {
        Computer::Desktop => &[1, 0],
        Computer::Laptop | Computer::None => &[],
    };
    numbers
        .iter()
        .filter_map(|number| id(*number).ok())
        .collect()
}

/// The runs that a state compares, and the direction it shows. "Three runs" are those of E.
pub(super) fn compared(comparison: Comparison) -> (Vec<RunId>, Direction) {
    let (numbers, direction): (&[usize], _) = match comparison {
        // No run has the second number.
        Comparison::Nothing => (&[1, FIRST_ENDED], Direction::Reading),
        Comparison::Same | Comparison::Mixed => (&[1, 0], Direction::Reading),
        Comparison::Three => (&[12, 13, 14], Direction::Writing),
        Comparison::Unlike => (&[9, 10], Direction::Reading),
        Comparison::BlockSizes => (&[3, 2], Direction::Reading),
        Comparison::Sustained => (&[2, 3], Direction::Writing),
    };
    let ids = numbers.iter().filter_map(|number| id(*number).ok());
    (ids.collect(), direction)
}

/// What the record of the run `number` is called.
fn id(number: usize) -> io::Result<RunId> {
    format!("{number:032x}").parse().map_err(io::Error::other)
}

/// What the record of the run `number` in `entry` begins with.
pub(super) fn info_of(
    entry: &PlaceEntry,
    key: &IdentityKey,
    number: usize,
    started_ms: u64,
    test: Test,
) -> io::Result<RunInfo> {
    let unreadable = || io::Error::other("nothing is known of the place");
    let place = entry.place.as_ref().ok_or_else(unreadable)?;
    let mount = place.mount.value().ok_or_else(unreadable)?;
    Ok(RunInfo::new(
        id(number)?,
        started_ms,
        test,
        PlaceInfo::new(place, mount),
        entry
            .storage
            .drive()
            .map(|drive| DriveInfo::new(drive, Some(key))),
        Versions {
            podokes: config::VERSION.to_owned(),
            fio: Some(FIO),
            kernel: Some("7.0.0".to_owned()),
        },
    ))
}

/// Writes the record of `run`, which is over, into `directory`.
pub(super) fn record(directory: &Path, info: &RunInfo, run: Player) -> io::Result<()> {
    let mut recorder = Recorder::create(directory, info, Timing::Always)?;
    for event in run.into_past() {
        recorder.record(&event)?;
    }
    recorder.finish().1.map(|_| ())
}

/// Cuts the journal of the first and of the third run in the middle, and takes the end of the first one away, as when
/// the application was closed during it.
fn damage(record: &Path, number: usize) -> io::Result<()> {
    if number != 0 && number != 2 {
        return Ok(());
    }
    let journal = record.join(JOURNAL);
    let text = fs::read_to_string(&journal)?;
    fs::write(&journal, &text[..text.len() / 2])?;
    if number == 0 {
        fs::remove_file(record.join(RESULT))?;
    }
    Ok(())
}

/// How long a run of the demo that is shown goes on between two looks.
pub(super) const TICK: Duration = Duration::from_millis(250);
