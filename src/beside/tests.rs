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

use bench::{analysis::RunReason, test::Workloads};
use machine::places::PlaceIdentity;

use super::*;
use crate::{demo::seed_desktop, paths::Paths};

/// What the demo shows.
const NOW_MS: u64 = 1_797_769_200_000;

/// The history of the demo, which has notes and baselines, and where it is.
fn seeded() -> (tempfile::TempDir, Paths, History) {
    let directory = tempfile::tempdir().expect("a directory");
    let data = directory.path().join("data");
    let paths = Paths {
        state: directory.path().join("state"),
        own_storage: data.clone(),
        data,
    };
    seed_desktop(&paths);
    let history = History::first(&paths, NOW_MS);
    (directory, paths, history)
}

/// The result whose row has `title` and is in `place`.
fn find<'history>(history: &'history History, title: &str, place: &str) -> &'history Past {
    let mut runs = history.runs().iter();
    runs.find(|past| past.title.starts_with(title) && past.place == place)
        .unwrap_or_else(|| panic!("no {title} in {place}"))
}

fn beside(history: &History, past: &Past) -> Beside {
    Beside::of(history, &past.run.id, None).expect("it is there")
}

fn said(beside: &Beside) -> String {
    let Some(note) = &beside.about_baseline else {
        return String::new();
    };
    format!("{} {}", note.lead.as_deref().unwrap_or_default(), note.text)
}

#[test]
fn a_result_is_told_against_the_baseline_of_its_place_and_kind() {
    let (_directory, _, history) = seeded();
    let after = find(&history, "Quick test · 14 Mar 2026", "Home");
    let baseline = find(&history, "Quick test · 2 Nov 2025", "Home");
    let shown = beside(&history, after);
    assert_eq!(shown.note, "After the firmware update");
    assert_eq!(shown.offer, Some(Offer::Compare(baseline.run.id.clone())));
    let text = said(&shown);
    assert_eq!(
        text,
        "Compared with the baseline of 2 Nov 2025: no meaningful difference in any of the 8 values."
    );
    assert!(shown.can_mark() && !shown.can_unmark());
    let tally = shown.tally.expect("the two can be compared");
    assert_eq!((tally.same, tally.all()), (8, 8));

    // Curves are not judged.
    let blocks = find(&history, "Block sizes · 14 Mar 2026", "Home");
    assert_eq!(beside(&history, blocks).tally, None);
    let text = said(&beside(&history, blocks));
    assert!(
        text.starts_with("The baseline of 2 Nov 2025: Full speed from "),
        "{text}"
    );
    for verdict in ["faster", "slower", "difference"] {
        assert!(!text.contains(verdict), "{text}");
    }

    // The baseline itself is compared with nothing.
    let shown = beside(&history, baseline);
    assert_eq!((said(&shown).as_str(), shown.offer.as_ref()), ("", None));
    assert!(shown.is_baseline && shown.can_unmark() && !shown.can_mark());

    // Another place on the same drive has none, nor has this one for another kind.
    for past in [
        find(&history, "Quick test", "Steam"),
        find(&history, "Sustained write", "Steam"),
    ] {
        let shown = beside(&history, past);
        assert_eq!(shown.offer, Some(Offer::Mark));
        assert!(said(&shown).starts_with("No baseline for this place yet: "));
        assert!(shown.can_mark());
    }
}

#[test]
fn a_result_that_cannot_be_compared_says_why_and_one_that_was_cut_off_says_nothing() {
    let (_directory, _, history) = seeded();
    let sizes = history
        .runs()
        .iter()
        .find(|past| past.note.as_deref() == Some("With a 1 GB test file"))
        .expect("the one with another file");
    let baseline = history
        .baseline_of(&sizes.run)
        .expect("the one of the stick");
    let reason = baseline.run.comparable.compare(&sizes.run.comparable);
    assert!(
        matches!(reason, Err(RunReason::FileSizes(..))),
        "{reason:?}"
    );
    let shown = beside(&history, sizes);
    let text = said(&shown);
    assert!(
        text.contains(": not comparable. Different test file sizes, 256 MiB and 1 GiB."),
        "{text}"
    );
    assert!(shown.can_mark(), "it is whole");

    let stopped = history
        .runs()
        .iter()
        .find(|past| !past.run.is_complete())
        .expect("the one that was stopped");
    let shown = beside(&history, stopped);
    assert_eq!((said(&shown).as_str(), &shown.offer), ("", &None));
    assert!(!shown.is_complete && !shown.can_mark());
    assert_eq!(shown.note, "Old cable");
}

#[test]
fn nothing_is_marked_while_something_is_in_the_way() {
    let (_directory, paths, history) = seeded();
    let id = &find(&history, "Quick test", "Steam").run.id;
    let shown = Beside::of(&history, id, Some(Obstacle::Test)).expect("it is there");
    assert!(shown.can_be_baseline && !shown.can_mark());

    std::fs::write(paths.data.join("history.json"), "{").expect("it is written");
    let unknown = History::first(&paths, NOW_MS);
    let shown = Beside::of(&unknown, id, None).expect("it is there");
    assert_eq!(shown.obstacle, Some(Obstacle::Marks));
    // Whether there is a baseline is not known.
    assert_eq!((said(&shown).as_str(), &shown.offer), ("", &None));
    assert!(!shown.can_mark());

    let gone = "ffffffffffffffffffffffffffffffff".parse().expect("an ID");
    assert_eq!(Beside::of(&history, &gone, None), None);
}

#[test]
fn a_test_of_one_workload_cannot_be_a_baseline() {
    let (_directory, _, history) = seeded();
    let mut run = (*find(&history, "Quick test", "Steam").run).clone();
    assert!(run.can_be_baseline());
    let Kind::Quick(quick) = &mut run.test.kind else {
        panic!("it is a quick test");
    };
    quick.workloads = Workloads::One(bench::test::Workload::SmallOne);
    assert!(!run.can_be_baseline());
    // Nor is one of the same place name on another file system told against its baseline.
    let mut elsewhere = (*find(&history, "Quick test", "Home").run).clone();
    assert!(history.baseline_of(&elsewhere).is_some());
    elsewhere.place.identity = PlaceIdentity::FileSystem("another".to_owned());
    assert!(history.baseline_of(&elsewhere).is_none());
}
