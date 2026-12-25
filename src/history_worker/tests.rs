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

use std::fs;

use bench::{
    lock::ActiveRun,
    record::{Marks, Runs},
};
use gtk::glib;
use tempfile::TempDir;

use super::*;
use crate::{paths::Paths, test_records::copy_into};

/// A worker, and a history of real records.
fn bed() -> (TempDir, Paths, HistoryWorker) {
    let dir = tempfile::tempdir().expect("a directory");
    let paths = Paths {
        data: dir.path().join("data"),
        state: dir.path().join("state"),
        own_storage: dir.path().join("data"),
    };
    copy_into(&paths.runs());
    let worker = HistoryWorker::start(paths.data.clone()).expect("a thread");
    (dir, paths, worker)
}

fn ask(worker: &HistoryWorker, change: Change) -> Answer {
    glib::MainContext::new().block_on(worker.change(change))
}

fn ids(paths: &Paths) -> Vec<RunId> {
    let entries = Runs::new(&paths.data).list().expect("the records");
    entries.into_iter().map(|entry| entry.id).collect()
}

fn ticket(answer: Answer) -> Ticket {
    match answer {
        Ok(Changed::Deleted(ticket, _)) => ticket,
        other => panic!("not deleted: {other:?}"),
    }
}

#[test]
fn a_deletion_is_undone_or_finished() {
    let (_dir, paths, worker) = bed();
    let before = ids(&paths);
    let first = ticket(ask(&worker, Change::Delete(before[..2].to_vec())));
    let second = ticket(ask(&worker, Change::Delete(before[2..3].to_vec())));
    assert_eq!(ids(&paths), before[3..]);
    assert_eq!(ask(&worker, Change::Undo(first)).ok(), Some(Changed::Done));
    assert_eq!(
        ask(&worker, Change::Forget(second)).ok(),
        Some(Changed::Done)
    );
    // Both are over.
    assert_eq!(
        ask(&worker, Change::Undo(second)).ok(),
        Some(Changed::Nothing)
    );
    assert_eq!(ids(&paths).len(), before.len() - 1);
    assert!(!Changes::has_leftovers(&paths.data).expect("a look"));
}

#[test]
fn what_was_refused_for_a_test_is_done_after_it() {
    let (dir, paths, worker) = bed();
    let before = ids(&paths);
    let undone = ticket(ask(&worker, Change::Delete(before[..1].to_vec())));
    let gone = ticket(ask(&worker, Change::Delete(before[1..2].to_vec())));
    let saved = dir.path().join("saved.png");
    let run = ActiveRun::acquire(&paths.data).expect("no other run");
    for change in [
        Change::Undo(undone),
        Change::Forget(gone),
        Change::Save {
            path: saved.clone(),
            contents: b"a picture".to_vec(),
        },
        Change::Settle { older_than: None },
    ] {
        let refused = ask(&worker, change).expect_err("a test runs");
        assert!(is_busy(&refused), "{refused}");
    }
    assert!(!saved.exists());
    assert_eq!(ids(&paths), before[2..]);
    drop(run);
    let settled = ask(&worker, Change::Settle { older_than: None });
    assert_eq!(settled.ok(), Some(Changed::Done));
    let after = ids(&paths);
    assert!(after.contains(&before[0]) && !after.contains(&before[1]));
    let settled = ask(&worker, Change::Settle { older_than: None });
    assert_eq!(settled.ok(), Some(Changed::Nothing));
    let save = Change::Save {
        path: saved.clone(),
        contents: b"a picture".to_vec(),
    };
    assert_eq!(ask(&worker, save).ok(), Some(Changed::Done));
    assert_eq!(fs::read(saved).expect("the file"), b"a picture");
}

/// The drive does not take the undo: the records are not removed for it, and come back once it does.
#[test]
fn an_undo_that_fails_is_tried_again_and_deletes_nothing() {
    let (_dir, paths, worker) = bed();
    let before = ids(&paths);
    let deletion = ticket(ask(&worker, Change::Delete(before[..2].to_vec())));
    let folder = fs::read_dir(paths.runs())
        .expect("the records")
        .map(|entry| entry.expect("an entry").path())
        .find(|path| path.to_string_lossy().contains(".deleted-"))
        .expect("the folder of the deletion");
    // An undo first gives its list this name. Permissions would not stop root, which runs the tests in
    // CI's container; a directory in the way stops everyone.
    let in_the_way = folder.join("undone");
    fs::create_dir(&in_the_way).expect("a directory");
    let failed = ask(&worker, Change::Undo(deletion)).expect_err("nothing can be moved");
    assert!(matches!(failed, ChangeError::Io(_)), "{failed}");
    // The toast goes with its button, and nothing is deleted for that.
    let forgotten = ask(&worker, Change::Forget(deletion));
    assert_eq!(forgotten.ok(), Some(Changed::Nothing));
    let settled = ask(&worker, Change::Settle { older_than: None });
    assert_eq!(settled.ok(), Some(Changed::Done));
    assert!(
        before[..2]
            .iter()
            .all(|id| folder.join(id.as_str()).is_dir())
    );
    fs::remove_dir(&in_the_way).expect("the way is free");
    let settled = ask(&worker, Change::Settle { older_than: None });
    assert_eq!(settled.ok(), Some(Changed::Done));
    assert_eq!(ids(&paths), before);
    assert!(!folder.exists());
}

#[test]
fn a_history_that_was_cleared_has_nothing_to_undo() {
    for is_other_window in [true, false] {
        let (_dir, paths, worker) = bed();
        let other = HistoryWorker::start(paths.data.clone()).expect("a thread");
        let all = ids(&paths);
        let deletion = ticket(ask(&worker, Change::Delete(all[..1].to_vec())));
        let let_go = ticket(ask(&worker, Change::Delete(all[1..2].to_vec())));
        let clearing = if is_other_window { &other } else { &worker };
        assert_eq!(ask(clearing, Change::Clear).ok(), Some(Changed::Done));
        assert!(matches!(
            ask(&worker, Change::Undo(deletion)),
            Err(ChangeError::Cleared)
        ));
        let forgotten = ask(&worker, Change::Forget(let_go));
        assert_eq!(forgotten.ok(), Some(Changed::Done));
        assert_eq!(ids(&paths), []);
    }
}

#[test]
fn marks_are_made_in_their_order_and_old_results_go() {
    let (_dir, paths, worker) = bed();
    let runs = Runs::new(&paths.data);
    let all = ids(&paths);
    let id = &all[0];
    let info = runs.load(id).expect("a record").info;
    let note = |text: &str| Change::Note {
        id: id.clone(),
        text: text.to_owned(),
    };
    let answers = [
        note("first"),
        note("second"),
        Change::KnowEveryBaseline,
        Change::Mark {
            id: id.clone(),
            place: Box::new(info.place),
            kind: info.test.kind,
        },
    ]
    .map(|change| ask(&worker, change).ok());
    assert_eq!(answers, [Some(Changed::Done); 4]);
    let marks = || {
        Marks::read(&paths.data)
            .expect("the marks")
            .expect("a file")
    };
    assert_eq!(marks().note(id), Some("second"));
    assert!(marks().is_baseline(id));
    let readable = runs.list().expect("the records");
    let whole = |entry: &bench::record::Entry| {
        let loaded = entry.loaded.as_ref();
        loaded.is_ok_and(|loaded| !loaded.is_damaged)
    };
    let old = readable.iter().filter(|entry| whole(entry)).count() - 1;
    let settle = Change::Settle {
        older_than: Some(u64::MAX),
    };
    let settled = ask(&worker, settle).ok();
    assert_eq!(settled, Some(Changed::Kept(Retention::Deleted(old))));
    assert!(ids(&paths).contains(id));
    assert_eq!(
        ask(&worker, Change::Unmark(id.clone())).ok(),
        Some(Changed::Done)
    );
    assert!(!marks().is_baseline(id));
}
