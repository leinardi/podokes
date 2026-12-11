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

//! What is left of the history when a change of it is cut off, and what readers get meanwhile.

use std::{collections::BTreeMap, fs, path::PathBuf, time::Duration};

use machine::{
    Reading, Reason,
    drives::Behind,
    places::{Kind as PlaceKind, PlaceIdentity},
};
use tempfile::TempDir;

use super::*;
use crate::{
    crash::{
        Point,
        tests::{dying_at, failing_at, failing_at_each, happening_at},
    },
    file::RunId,
    lock::{AcquireError, ActiveRun, HistoryLockError, Lock},
    runner::RUNS,
    test::{Kind, Test},
};

const AT_ONCE: Duration = Duration::ZERO;

/// Every point of a change of the history.
const POINTS: [Point; 19] = [
    Point::TemporaryWritten,
    Point::Renamed,
    Point::DeletionMade,
    Point::DeletionListed,
    Point::RecordTaken,
    Point::DeletionDone,
    Point::UndoBegun,
    Point::UndoNoted,
    Point::RecordBack,
    Point::MarksForgotten,
    Point::RecordRemoved,
    Point::DeletionEmptied,
    Point::DeletionRemoved,
    Point::ClearingNoted,
    Point::RecordCleared,
    Point::MarksCleared,
    Point::DeletionCleared,
    Point::ClearingDone,
    Point::ClearingRemoved,
];

/// A data directory, and what its windows do.
struct History {
    _dir: TempDir,
    data: PathBuf,
}

fn place() -> PlaceInfo {
    PlaceInfo {
        identity: PlaceIdentity::FileSystem("home".to_owned()),
        path: "/home".to_owned(),
        folder: None,
        is_own_storage: false,
        label: None,
        file_system: "ext4".to_owned(),
        kind: PlaceKind::Local,
        total_bytes: Reading::NoValue(Reason::NoSuchFile),
        free_bytes: Reading::NoValue(Reason::NoSuchFile),
        behind: Behind::Unknown(Reason::NoSuchFile),
    }
}

impl History {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("podokes");
        Self { _dir: dir, data }
    }

    /// One with an old result that is the baseline and has a note, and one that has a note.
    fn with_two() -> (Self, [RunId; 2]) {
        let history = Self::new();
        let ids = [history.add(1), history.add(2)];
        history.mark(&ids[0], "first");
        history.changes().set_note(&ids[1], "second").unwrap();
        (history, ids)
    }

    /// Adds the record of a test that began at `started` and died.
    fn add(&self, started: u64) -> RunId {
        let info = RunInfo::new(
            RunId::random().unwrap(),
            started,
            Test {
                kind: Kind::BlockSizes,
                limit: None,
            },
            place(),
            None,
            Versions {
                podokes: "0.0.0".to_owned(),
                fio: None,
                kernel: None,
            },
        );
        drop(Recorder::create(&self.data.join(RUNS), &info, Timing::Always).unwrap());
        info.id
    }

    fn changes(&self) -> Changes {
        Changes::begin_within(&self.data, AT_ONCE).unwrap()
    }

    /// Gives `id` a note, and makes it the baseline.
    fn mark(&self, id: &RunId, note: &str) {
        let changes = self.changes();
        changes.set_note(id, note).unwrap();
        changes
            .set_baseline(id, &place(), Kind::BlockSizes)
            .unwrap();
    }

    /// What the start of a window does.
    fn start(&self) -> Result<(), ChangeError> {
        Changes::begin_within(&self.data, AT_ONCE)?.recover()
    }

    fn delete(&self, ids: &[RunId]) -> Deleted {
        self.changes().delete(ids).unwrap()
    }

    fn marks(&self) -> Marks {
        Marks::read(&self.data).unwrap().unwrap()
    }

    fn has(&self, id: &RunId) -> bool {
        match Runs::new(&self.data).load(id) {
            Ok(loaded) => {
                assert_eq!(loaded.info.id, *id);
                true
            }
            Err(LoadError::NotFound) => false,
            Err(error) => panic!("{error}"),
        }
    }

    fn listed(&self) -> Vec<RunId> {
        let entries = Runs::new(&self.data).list().unwrap();
        entries.into_iter().map(|entry| entry.id).collect()
    }

    /// Every file with its bytes, but for the locks.
    fn files(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut directories = vec![self.data.clone()];
        while let Some(directory) = directories.pop() {
            for entry in fs::read_dir(directory).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    directories.push(path);
                } else if path.extension().is_none_or(|extension| extension != "lock") {
                    files.insert(path.clone(), fs::read(path).unwrap());
                }
            }
        }
        files
    }

    /// Whether nothing but records is in their directory.
    fn is_tidy(&self) -> bool {
        let is_tidy = self.looks_tidy();
        assert_eq!(Changes::has_leftovers(&self.data).unwrap(), !is_tidy);
        is_tidy
    }

    fn looks_tidy(&self) -> bool {
        let names = fs::read_dir(self.data.join(RUNS)).unwrap();
        names
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .all(|name| name.parse::<RunId>().is_ok())
            && !self.data.join("clearing.json").exists()
    }

    /// Whether each of `ids` is there with its marks or gone with them. Gives which are there.
    fn whole(&self, ids: &[RunId; 2], context: &str) -> [bool; 2] {
        let marks = Marks::read(&self.data)
            .unwrap()
            .unwrap_or_else(|| Marks::new(true));
        let there = [0, 1].map(|at| self.has(&ids[at]));
        assert_eq!(marks.note(&ids[0]).is_some(), there[0], "{context}");
        assert_eq!(marks.is_baseline(&ids[0]), there[0], "{context}");
        assert_eq!(marks.note(&ids[1]).is_some(), there[1], "{context}");
        assert_eq!(
            self.listed().len(),
            there.iter().filter(|there| **there).count()
        );
        there
    }
}

/// Does `work` on a new history with two results once for each time it passes a point, dies there, and looks at
/// what is left with `check`. `prepare` gives `work` what it needs.
fn dying_everywhere<T>(
    prepare: impl Fn(&History, &[RunId; 2]) -> T,
    work: impl Fn(&History, &[RunId; 2], T) -> Result<(), ChangeError>,
    mut check: impl FnMut(&History, &[RunId; 2], Point, &str),
) -> usize {
    let mut deaths = 0;
    for point in POINTS {
        for passes in 0.. {
            let (history, ids) = History::with_two();
            let prepared = prepare(&history, &ids);
            let (result, has_died) = dying_at(point, passes, || work(&history, &ids, prepared));
            if !has_died {
                result.unwrap();
                break;
            }
            // A deletion is made before its last step, which it does not need.
            assert!(result.is_err() || point == Point::DeletionDone);
            deaths += 1;
            check(&history, &ids, point, &format!("{point:?} after {passes}"));
        }
    }
    deaths
}

#[test]
fn a_deletion_that_is_undone_gives_the_same_bytes() {
    let (history, ids) = History::with_two();
    let before = history.files();
    let deleted = history.delete(&ids);
    assert_eq!(history.whole_after_deletion(&ids), [false; 2]);
    history.changes().undo(&deleted).unwrap();
    drop(deleted);
    assert_eq!(history.files(), before);
    assert!(history.is_tidy());
    assert_eq!(history.whole(&ids, "undone"), [true; 2]);
}

impl History {
    /// Which are there while the deletion can be undone: their marks still are.
    fn whole_after_deletion(&self, ids: &[RunId; 2]) -> [bool; 2] {
        [0, 1].map(|at| self.has(&ids[at]))
    }
}

#[test]
fn another_baseline_that_was_marked_meanwhile_wins() {
    let (history, ids) = History::with_two();
    let deleted = history.delete(&ids[..1]);
    history
        .changes()
        .set_baseline(&ids[1], &place(), Kind::BlockSizes)
        .unwrap();
    history.changes().undo(&deleted).unwrap();
    let marks = history.marks();
    assert!(history.has(&ids[0]));
    assert_eq!(marks.note(&ids[0]), Some("first"));
    assert!(!marks.is_baseline(&ids[0]));
    let its_place = MarkedPlace::from(&place());
    assert_eq!(
        marks.baseline(&its_place, MarkedKind::BlockSizes),
        Some(&ids[1])
    );
    assert_eq!(marks.baseline(&its_place, MarkedKind::Quick), None);
}

#[test]
fn a_second_window_leaves_alone_what_the_first_can_undo() {
    let (history, ids) = History::with_two();
    let before = history.files();
    let deleted = history.delete(&ids[..1]);
    let meanwhile = history.files();
    history.start().unwrap();
    assert_eq!(history.files(), meanwhile);
    history.changes().undo(&deleted).unwrap();
    assert_eq!(history.files(), before);
    // The first window is killed: the kernel gives its lock back.
    drop(history.delete(&ids[..1]));
    history.start().unwrap();
    assert_eq!(history.whole(&ids, "killed"), [false, true]);
    assert!(history.is_tidy());
}

#[test]
fn a_deletion_that_is_cut_off_leaves_each_result_whole_or_gone() {
    let deaths = dying_everywhere(
        |_, _| (),
        |history, ids, ()| history.changes().delete(ids).map(drop),
        |history, ids, _, context| {
            history.start().unwrap();
            history.whole(ids, context);
            assert!(history.is_tidy(), "{context}");
        },
    );
    assert!(deaths >= 6, "{deaths}");
}

#[test]
fn a_removal_that_is_cut_off_is_finished() {
    let deaths = dying_everywhere(
        |history, ids| history.delete(&ids[..1]),
        |history, _, deleted| history.changes().finish(&deleted),
        |history, ids, _, context| {
            assert!(!history.has(&ids[0]), "{context}");
            history.start().unwrap();
            assert_eq!(history.whole(ids, context), [false, true]);
            assert!(history.is_tidy(), "{context}");
        },
    );
    assert!(deaths >= 6, "{deaths}");
}

#[test]
fn an_undo_that_is_cut_off_is_finished_once_it_has_begun() {
    let deaths = dying_everywhere(
        |history, ids| history.delete(ids),
        |history, _, deleted| history.changes().undo(&deleted),
        |history, ids, point, context| {
            history.start().unwrap();
            let expected = [point != Point::UndoBegun; 2];
            assert_eq!(history.whole(ids, context), expected, "{context}");
            assert!(history.is_tidy(), "{context}");
        },
    );
    assert!(deaths >= 6, "{deaths}");
}

/// The drive reports an error, and the application lives on.
#[test]
fn an_undo_that_fails_never_becomes_a_deletion() {
    for point in [Point::UndoBegun, Point::UndoNoted, Point::RecordBack] {
        let (history, ids) = History::with_two();
        let before = history.files();
        let deleted = history.delete(&ids);
        failing_at(point, || history.changes().undo(&deleted)).unwrap_err();
        // Nobody finishes the deletion while the window still wants it back.
        history.start().unwrap();
        history.changes().undo(&deleted).unwrap();
        drop(deleted);
        assert_eq!(history.files(), before, "{point:?}");
        assert!(history.is_tidy(), "{point:?}");
    }
}

#[test]
fn a_deletion_that_fails_deletes_nothing_even_when_it_cannot_be_taken_back_at_once() {
    for points in [
        [Point::RecordTaken, Point::UndoNoted],
        [Point::RecordTaken, Point::RecordBack],
        [Point::DeletionListed, Point::UndoNoted],
    ] {
        let (history, ids) = History::with_two();
        let before = history.files();
        // The first error ends the deletion, and the second what takes it back.
        failing_at_each(&points, || history.changes().delete(&ids)).unwrap_err();
        history.start().unwrap();
        assert_eq!(history.files(), before, "{points:?}");
        assert!(history.is_tidy(), "{points:?}");
    }
}

/// The folder says already that the records go: an error after that is none of the deletion.
#[test]
fn a_deletion_is_made_once_its_folder_says_so() {
    let (history, ids) = History::with_two();
    let before = history.files();
    let deleted = failing_at(Point::DeletionDone, || history.changes().delete(&ids)).unwrap();
    assert_eq!(history.whole_after_deletion(&ids), [false; 2]);
    history.changes().undo(&deleted).unwrap();
    assert_eq!(history.files(), before);
}

#[test]
fn a_mark_that_is_cut_off_leaves_the_old_marks_or_the_new() {
    dying_everywhere(
        |_, _| (),
        |history, ids, ()| history.changes().set_note(&ids[0], "changed"),
        |history, ids, point, context| {
            let expected = if point == Point::Renamed {
                "changed"
            } else {
                "first"
            };
            assert_eq!(history.marks().note(&ids[0]), Some(expected), "{context}");
            history.start().unwrap();
            assert_eq!(history.whole(ids, context), [true; 2]);
        },
    );
}

#[test]
fn marks_that_cannot_be_used_do_not_hold_up_a_removal() {
    for is_unreadable in [true, false] {
        let (history, ids) = History::with_two();
        let deleted = history.delete(&ids[..1]);
        let marks = history.data.join("history.json");
        let good = fs::read(&marks).unwrap();
        let temporary = history.data.join(".history.json.tmp");
        if is_unreadable {
            fs::write(&marks, "{").unwrap();
        } else {
            fs::create_dir(&temporary).unwrap();
        }
        history.changes().finish(&deleted).unwrap_err();
        drop(deleted);
        // The record is gone, and the list waits for the marks.
        let left = |name: &str| history.files().keys().any(|path| path.ends_with(name));
        assert!(!left(&format!("{}/run.json", ids[0])));
        assert!(left("ids"));
        history.start().unwrap_err();
        assert!(left("ids"));
        if is_unreadable {
            fs::write(&marks, good).unwrap();
        } else {
            fs::remove_dir(&temporary).unwrap();
        }
        history.start().unwrap();
        assert_eq!(history.whole(&ids, "good again"), [false, true]);
        assert!(history.is_tidy());
    }
}

#[test]
fn clearing_ends_what_another_window_could_undo() {
    let (history, ids) = History::with_two();
    let deleted = history.delete(&ids[..1]);
    Changes::clear_within(&history.data, AT_ONCE).unwrap();
    assert!(matches!(
        history.changes().undo(&deleted),
        Err(ChangeError::Cleared)
    ));
    // Nor does it when its toast is gone, or with the next start of either.
    history.changes().finish(&deleted).unwrap();
    drop(deleted);
    history.start().unwrap();
    assert_eq!(history.listed(), []);
    assert_eq!(history.marks(), Marks::new(true));
    assert!(history.is_tidy());
}

/// A clearing dies at each point, a test runs after it, and its result is marked. However often a window starts,
/// it stays.
#[test]
fn a_clearing_that_is_cut_off_is_finished_and_spares_what_is_newer() {
    let deaths = dying_everywhere(
        |history, ids| {
            // Two folders, one that a window can undo and one that nobody holds.
            drop(history.delete(&ids[..1]));
            history.delete(&ids[1..])
        },
        |history, _, _deleted| Changes::clear_within(&history.data, AT_ONCE),
        |history, ids, point, context| {
            let newer = history.add(3);
            assert!(history.has(&newer), "{context}");
            if point == Point::TemporaryWritten && !history.data.join("clearing.json").exists() {
                // It had not begun: the deletions are finished instead.
                history.start().unwrap();
                assert_eq!(history.listed(), [newer], "{context}");
                return;
            }
            history.mark(&newer, "newer");
            for _ in 0..3 {
                history.start().unwrap();
                assert_eq!(history.listed(), std::slice::from_ref(&newer), "{context}");
                let marks = history.marks();
                assert_eq!(marks.note(&newer), Some("newer"), "{context}");
                assert!(marks.is_baseline(&newer), "{context}");
                assert_eq!(marks.note(&ids[0]), None, "{context}");
                assert!(history.is_tidy(), "{context}");
            }
        },
    );
    assert!(deaths >= 7, "{deaths}");
}

/// The other window undoes with no start in between.
#[test]
fn an_undo_after_a_clearing_that_was_cut_off_brings_nothing_back() {
    let mut deaths = 0;
    for point in POINTS {
        for passes in 0.. {
            let (history, ids) = History::with_two();
            let deleted = history.delete(&ids[..1]);
            let (_, has_died) = dying_at(point, passes, || {
                Changes::clear_within(&history.data, AT_ONCE)
            });
            if !has_died {
                break;
            }
            deaths += 1;
            let context = format!("{point:?} after {passes}");
            let has_begun = (point, passes) != (Point::TemporaryWritten, 0);
            match history.changes().undo(&deleted) {
                Ok(()) => assert!(!has_begun, "{context}"),
                Err(ChangeError::Cleared) => assert!(has_begun, "{context}"),
                Err(error) => panic!("{context}: {error}"),
            }
            drop(deleted);
            history.start().unwrap();
            assert_eq!(history.whole(&ids, &context), [!has_begun; 2]);
            assert!(history.is_tidy(), "{context}");
        }
    }
    assert!(deaths >= 7, "{deaths}");
}

#[test]
fn a_clearing_in_the_middle_of_an_undo_brings_nothing_back() {
    for point in [Point::UndoNoted, Point::RecordBack] {
        let (history, ids) = History::with_two();
        let deleted = history.delete(&ids);
        let (result, has_died) = dying_at(point, 0, || history.changes().undo(&deleted));
        result.unwrap_err();
        assert!(has_died);
        drop(deleted);
        Changes::clear_within(&history.data, AT_ONCE).unwrap();
        history.start().unwrap();
        assert_eq!(history.listed(), []);
        assert!(history.is_tidy());
    }
}

#[test]
fn a_folder_that_is_left_never_clears_anything() {
    let (history, ids) = History::with_two();
    drop(history.delete(&ids[..1]));
    let newer = history.add(3);
    history.mark(&newer, "newer");
    history.start().unwrap();
    let mut listed = history.listed();
    listed.sort();
    let mut expected = vec![ids[1].clone(), newer.clone()];
    expected.sort();
    assert_eq!(listed, expected);
    assert!(history.marks().is_baseline(&newer));
}

/// The application dies right after `clearing.json` was written, and no window has started since.
fn cleared_and_cut_off() -> (History, [RunId; 2]) {
    let (history, ids) = History::with_two();
    let (result, has_died) = dying_at(Point::ClearingNoted, 0, || {
        Changes::clear_within(&history.data, AT_ONCE)
    });
    result.unwrap_err();
    assert!(has_died);
    (history, ids)
}

#[test]
fn what_is_being_cleared_is_gone_for_every_reader() {
    let (history, ids) = cleared_and_cut_off();
    let newer = history.add(3);
    let before = history.files();
    for id in &ids {
        assert!(!history.has(id));
    }
    assert_eq!(history.listed(), std::slice::from_ref(&newer));
    assert!(history.has(&newer));
    assert_eq!(history.files(), before);
    // The control: they are all still there.
    fs::remove_file(history.data.join("clearing.json")).unwrap();
    assert!(history.has(&ids[0]) && history.has(&ids[1]));
    assert_eq!(history.listed().len(), 3);
}

#[test]
fn a_list_of_the_cleared_that_cannot_be_read_gives_nothing_and_changes_nothing() {
    for text in [
        "{",
        "{\"format\": 2}",
        "{\"format\": 1, \"runs\": [\"../x\"], \"deletions\": []}",
    ] {
        let (history, ids) = History::with_two();
        fs::write(history.data.join("clearing.json"), text).unwrap();
        let before = history.files();
        let runs = Runs::new(&history.data);
        assert!(matches!(runs.load(&ids[0]), Err(LoadError::Clearing(_))));
        assert!(matches!(runs.list(), Err(ListError::Clearing(_))));
        assert!(matches!(history.start(), Err(ChangeError::Clearing(_))));
        assert_eq!(history.files(), before);
        Changes::clear_within(&history.data, AT_ONCE).unwrap();
        assert_eq!(history.listed(), []);
        assert!(history.is_tidy());
    }
}

#[test]
fn a_record_that_goes_while_it_is_read_is_not_given() {
    let clear = |data: PathBuf| Changes::clear_within(&data, AT_ONCE).unwrap();
    let delete = |data: PathBuf| {
        let id = Runs::new(&data).list().unwrap().remove(0).id;
        let changes = Changes::begin_within(&data, AT_ONCE).unwrap();
        drop(changes.delete(&[id]).unwrap());
    };
    let ways: [fn(PathBuf); 2] = [clear, delete];
    for goes in ways {
        // Between the reading and the first look, and between the two.
        for point in [Point::RecordRead, Point::ClearingLookedAt] {
            let history = History::new();
            let id = history.add(1);
            let data = history.data.clone();
            assert!(!happening_at(
                point,
                move || goes(data),
                || history.has(&id)
            ));
            let history = History::new();
            history.add(1);
            let data = history.data.clone();
            assert_eq!(
                happening_at(point, move || goes(data), || history.listed()),
                []
            );
        }
    }
}

#[test]
fn a_scan_reads_only_what_is_not_known_as_it_is() {
    let (history, ids) = History::with_two();
    let runs = Runs::new(&history.data);
    let first = runs.scan(|_, _| false).unwrap();
    assert!(first.iter().all(|scanned| scanned.loaded.is_some()));
    let is_known = |id: &RunId, stamp: &Stamp| {
        first
            .iter()
            .any(|scanned| scanned.id == *id && scanned.stamp == *stamp)
    };
    let read = || -> BTreeMap<RunId, bool> {
        let scanned = runs.scan(is_known).unwrap().into_iter();
        scanned
            .map(|scanned| (scanned.id, scanned.loaded.is_some()))
            .collect()
    };
    assert_eq!(
        read(),
        [(ids[0].clone(), false), (ids[1].clone(), false)].into()
    );
    // Another size is another record.
    let journal = history
        .data
        .join(RUNS)
        .join(ids[0].as_str())
        .join("journal.jsonl");
    fs::write(journal, "{}\n").unwrap();
    assert_eq!(
        read(),
        [(ids[0].clone(), true), (ids[1].clone(), false)].into()
    );
    // What is known is not given any more once it is deleted.
    drop(history.delete(&ids[1..]));
    assert_eq!(read(), [(ids[0].clone(), true)].into());
}

#[test]
fn a_record_is_given_only_before_its_clearing_has_begun() {
    for point in POINTS {
        let history = History::new();
        let id = history.add(1);
        let data = history.data.clone();
        let is_given = happening_at(
            Point::RecordRead,
            move || {
                let _ = dying_at(point, 0, || Changes::clear_within(&data, AT_ONCE));
            },
            || history.has(&id),
        );
        assert_eq!(is_given, point == Point::TemporaryWritten, "{point:?}");
    }
    // One that begins after the first look leaves what is given.
    let history = History::new();
    let id = history.add(1);
    let data = history.data.clone();
    assert!(happening_at(
        Point::ClearingLookedAt,
        move || {
            let _ = dying_at(Point::ClearingNoted, 0, || {
                Changes::clear_within(&data, AT_ONCE)
            });
        },
        || history.has(&id),
    ));
}

#[test]
fn marks_that_are_not_understood_keep_their_bytes_until_the_history_is_cleared() {
    let too_large = " ".repeat((16 << 20) + 1);
    for text in ["{", "{\"format\": 2, \"notes\": 7}", &too_large] {
        let (history, ids) = History::with_two();
        let marks = history.data.join("history.json");
        fs::write(&marks, text).unwrap();
        Marks::read(&history.data).unwrap_err();
        let changes = history.changes();
        for refused in [
            changes.set_note(&ids[0], "changed"),
            changes.set_baseline(&ids[1], &place(), Kind::BlockSizes),
            changes.remove_baseline(&ids[0]),
            changes.know_every_baseline(),
            changes.delete_older(u64::MAX).map(drop),
        ] {
            assert!(matches!(refused, Err(ChangeError::Marks(_))));
        }
        let deleted = changes.delete(&ids).unwrap();
        changes.undo(&deleted).unwrap();
        changes.recover().unwrap();
        drop((deleted, changes));
        assert_eq!(fs::read_to_string(&marks).unwrap(), text);
        assert_eq!(history.listed().len(), 2);
        Changes::clear_within(&history.data, AT_ONCE).unwrap();
        assert_eq!(history.marks(), Marks::new(true));
    }
}

#[test]
fn old_results_go_only_when_every_baseline_is_known() {
    let (history, ids) = History::with_two();
    let older = |unix_ms| history.changes().delete_older(unix_ms).unwrap();
    // The file was made beside a record, so another one may have been lost before.
    assert_eq!(older(u64::MAX), Retention::NotCertain);
    fs::remove_file(history.data.join("history.json")).unwrap();
    assert_eq!(older(u64::MAX), Retention::NotCertain);
    history.mark(&ids[0], "again");
    assert_eq!(older(u64::MAX), Retention::NotCertain);
    assert_eq!(history.listed().len(), 2);
    let text = fs::read_to_string(history.data.join("history.json")).unwrap();
    let without = text.replace("  \"knows_every_baseline\": false,\n", "");
    assert_ne!(without, text);
    fs::write(history.data.join("history.json"), without).unwrap();
    assert_eq!(older(u64::MAX), Retention::NotCertain);
    // The user chooses a period.
    history.changes().know_every_baseline().unwrap();
    let unreadable = RunId::random().unwrap();
    fs::create_dir(history.data.join(RUNS).join(unreadable.as_str())).unwrap();
    let live = history.add(1);
    let held = Lock::exclusive(&history.data.join(RUNS).join(live.as_str()).join(LIVE)).unwrap();
    assert_eq!(older(2), Retention::Deleted(0));
    assert_eq!(older(3), Retention::Deleted(1));
    let mut left = history.listed();
    left.sort();
    let mut expected = vec![ids[0].clone(), unreadable, live.clone()];
    expected.sort();
    assert_eq!(left, expected);
    assert!(history.is_tidy());
    assert!(matches!(
        history.changes().delete(&[live]),
        Err(ChangeError::Live)
    ));
    drop(held);
    // The control: a file that knows every baseline, and has none.
    history.changes().remove_baseline(&ids[0]).unwrap();
    assert_eq!(older(u64::MAX), Retention::Deleted(2));
}

#[test]
fn a_file_that_is_made_before_any_result_knows_every_baseline() {
    let history = History::new();
    let id = RunId::random().unwrap();
    history.changes().remove_baseline(&id).unwrap();
    assert!(history.marks().knows_every_baseline());
    assert!(matches!(
        history.changes().set_note(&id, "nothing has it"),
        Err(ChangeError::NotFound)
    ));
}

#[test]
fn a_note_is_one_line_of_plain_text() {
    let (history, ids) = History::with_two();
    let note = |text: &str| {
        history.changes().set_note(&ids[0], text).unwrap();
        history.marks().note(&ids[0]).map(str::to_owned)
    };
    assert_eq!(
        note(" a\u{202e}b\u{1b}[1mc\u{2066} é ").as_deref(),
        Some("ab[1mc é")
    );
    assert_eq!(note("slow\r\n\tcable\n").as_deref(), Some("slow cable"));
    assert_eq!(note(&"é".repeat(600)), Some("é".repeat(LONGEST_NOTE)));
    assert_eq!(note("\u{200f} \t"), None);
}

/// At every point of every change a test does not begin.
#[test]
fn no_test_begins_before_the_last_byte_is_written() {
    type Work = fn(&History, &[RunId; 2]);
    let works: [Work; 4] = [
        |history, ids| history.changes().set_note(&ids[0], "changed").unwrap(),
        |history, ids| {
            let deleted = history.changes().delete(ids).unwrap();
            history.changes().undo(&deleted).unwrap();
        },
        |history, ids| {
            let deleted = history.changes().delete(ids).unwrap();
            history.changes().finish(&deleted).unwrap();
        },
        |history, _| Changes::clear_within(&history.data, AT_ONCE).unwrap(),
    ];
    let mut looks = 0;
    for work in works {
        for point in POINTS {
            // Whether the work passes the point at all.
            let (history, ids) = History::with_two();
            let has_passed = dying_at(point, 0, || {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| work(&history, &ids)))
            })
            .1;
            if !has_passed {
                continue;
            }
            let (history, ids) = History::with_two();
            let data = history.data.clone();
            happening_at(
                point,
                move || {
                    assert!(matches!(
                        ActiveRun::acquire_within(&data, AT_ONCE),
                        Err(AcquireError::Saving)
                    ));
                },
                || work(&history, &ids),
            );
            looks += 1;
            ActiveRun::acquire_within(&history.data, AT_ONCE).unwrap();
        }
    }
    assert!(looks >= 20, "{looks}");
}

#[test]
fn nothing_is_written_while_a_test_runs() {
    let (history, ids) = History::with_two();
    let deleted = history.delete(&ids[..1]);
    let before = history.files();
    let run = ActiveRun::acquire_within(&history.data, AT_ONCE).unwrap();
    assert!(matches!(
        Changes::begin_within(&history.data, AT_ONCE),
        Err(ChangeError::Locked(HistoryLockError::Busy))
    ));
    assert!(matches!(
        Changes::clear_within(&history.data, AT_ONCE),
        Err(ChangeError::Locked(HistoryLockError::Busy))
    ));
    assert_eq!(history.files(), before);
    drop(run);
    // The removal that was refused is done after the test.
    history.changes().finish(&deleted).unwrap();
    assert_eq!(history.whole(&ids, "after the test"), [false, true]);
}
