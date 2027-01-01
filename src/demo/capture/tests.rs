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

use super::{manifest::On, *};

fn shot(state: State, on: On, width: Width) -> Shot {
    Shot {
        state,
        on,
        width,
        style: manifest::Style::Light,
    }
}

fn texts(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|&text| text.to_owned()).collect()
}

/// The sidebar of the desktop with 17 results.
fn sidebar() -> Vec<String> {
    let mut sidebar = texts(&["History", "17 results"]);
    sidebar.extend(places(Computer::Desktop).into_iter().map(PlaceId::name));
    sidebar
}

fn full() -> Shown {
    Shown {
        dialog: Vec::new(),
        content: texts(&["Archive", "Not Enough Free Space"]),
        sidebar: sidebar(),
        toasts: Vec::new(),
        highlighted: texts(&["Archive"]),
        selected: Some("Full: WDC WD20EZAZ-00G, 2 TB".to_owned()),
    }
}

const FULL: On = On::Place(PlaceId::GFull);

#[test]
fn a_shot_is_ready_when_its_own_page_is_shown() {
    let wide = shot(State::Untestable, FULL, Width::Wide);
    assert_eq!(shows(wide, &full()), Ok(()));
    let narrow = shot(State::Untestable, FULL, Width::Narrow);
    assert_eq!(shows(narrow, &full()), Err("the sidebar is away"));
    let without = Shown {
        sidebar: Vec::new(),
        highlighted: Vec::new(),
        ..full()
    };
    assert_eq!(shows(narrow, &without), Ok(()));
}

/// The page of another place, another drive, another computer or an older history is no page of the shot.
#[test]
fn a_shot_is_not_ready_on_what_is_like_it() {
    let wide = shot(State::Untestable, FULL, Width::Wide);
    for (shown, condition) in [
        (
            Shown {
                content: texts(&["Archive", "No Access"]),
                ..full()
            },
            "the page says why the place cannot be tested",
        ),
        (
            Shown {
                selected: Some("Full: KIOXIA KBG40ZNS512G, 512 GB".to_owned()),
                ..full()
            },
            "the place that is selected is on the drive of the shot",
        ),
        (
            Shown {
                selected: None,
                ..full()
            },
            "the place that is selected is on the drive of the shot",
        ),
        (
            Shown {
                content: texts(&["Home", "Not Enough Free Space"]),
                ..full()
            },
            "the page has the name of the place",
        ),
        (
            Shown {
                sidebar: texts(&["History", "17 results", "Home"]),
                ..full()
            },
            "the sidebar lists the places of the computer",
        ),
        (
            Shown {
                sidebar: sidebar()
                    .into_iter()
                    .filter(|text| text != "17 results")
                    .chain(["8 results".to_owned()])
                    .collect(),
                ..full()
            },
            "the sidebar counts the results of the history",
        ),
        (
            Shown {
                highlighted: texts(&["History"]),
                ..full()
            },
            "the place of the shot or the history is selected in the sidebar, or nothing where it has none",
        ),
    ] {
        assert_eq!(shows(wide, &shown), Err(condition));
    }
}

#[test]
fn an_unplugged_drive_is_off_the_sidebar_and_named_on_the_page() {
    let gone = shot(State::Gone, On::Place(PlaceId::Stick), Width::Wide);
    let page = words::unplugged("KINGSTON", "DataTraveler 2.0");
    let mut shown = Shown {
        dialog: Vec::new(),
        content: vec![page.title, page.description],
        sidebar: sidebar(),
        toasts: Vec::new(),
        highlighted: Vec::new(),
        selected: None,
    };
    assert_eq!(
        shows(gone, &shown),
        Err("the sidebar lists the places of the computer")
    );
    shown.sidebar.retain(|text| text != "KINGSTON");
    assert_eq!(shows(gone, &shown), Ok(()));
    shown.highlighted = texts(&["History"]);
    assert_eq!(
        shows(gone, &shown),
        Err(
            "the place of the shot or the history is selected in the sidebar, or nothing where it has none"
        )
    );
    let other = shot(State::Gone, On::Place(PlaceId::UsbSsd), Width::Wide);
    assert_eq!(
        shows(other, &shown),
        Err("the page of the unplugged drive is shown, with its place and its model")
    );
}

/// The page of the stick as it is before a test, with 17 results in the history.
fn stick(state: State) -> Shown {
    let settings = TestSettings::default();
    let is_new = matches!(state, State::First | State::ReadyNew);
    let mut content = texts(&[
        "KINGSTON",
        "DataTraveler 2.0",
        "Start Quick Test",
        "More Tests",
        "Block Sizes",
        "Sustained Write",
    ]);
    content.push(sentences::body(settings, is_new));
    if !is_new {
        content.push("Earlier Results".to_owned());
    }
    if state == State::Warnings {
        content.push(sentences::warning(Warning::BusyDrive));
    }
    let mut sidebar = sidebar();
    let results = results(state, Target::place(PlaceId::Stick));
    sidebar[1] = format!("{results} results");
    Shown {
        dialog: Vec::new(),
        content,
        sidebar,
        toasts: if state == State::Leftover {
            vec![words::removed(256 * MIB, "KINGSTON")]
        } else {
            Vec::new()
        },
        highlighted: texts(&["KINGSTON"]),
        selected: Some("DataTraveler 2.0, 16 GB".to_owned()),
    }
}

/// Every state of the page of a place is told from every other one but itself.
#[test]
fn the_states_before_a_test_are_told_apart() {
    let states = [
        State::First,
        State::Ready,
        State::ReadyNew,
        State::Warnings,
        State::Leftover,
    ];
    for state in states {
        let shot = shot(state, On::Place(PlaceId::Stick), Width::Wide);
        for shown in states {
            assert_eq!(
                shows(shot, &stick(shown)).is_ok(),
                shown == state,
                "{} while {} is shown",
                state.id(),
                shown.id()
            );
        }
        let without_button = Shown {
            content: stick(state)
                .content
                .into_iter()
                .filter(|text| text != "Start Quick Test")
                .collect(),
            ..stick(state)
        };
        assert_eq!(
            shows(shot, &without_button),
            Err("the page has the button of the quick test")
        );
    }
}

/// The page of a test on the stick.
fn tested(state: State) -> Shown {
    let (doing, button, sentence) = if state == State::WritingFile {
        (
            "Writing test file",
            "Stop",
            live::writing_sentence(3, 5, 256 * MIB),
        )
    } else if state == State::Stopping {
        ("Stopping", "Stopping…", live::stopping_sentence())
    } else {
        let sentence = "Round 3 of 5: small pieces, many at once, writing.";
        ("Measuring", "Stop", sentence.to_owned())
    };
    let mut content = texts(&["KINGSTON", "Quick Test", doing, button]);
    content.push("KINGSTON · DataTraveler 2.0 · 5 rounds, 256 MiB test file".to_owned());
    content.extend(Workload::ALL.map(results::workload));
    content.push(sentence);
    content.push(
        if state == State::Stopping {
            "—"
        } else {
            "7.5"
        }
        .to_owned(),
    );
    Shown {
        content,
        dialog: if state == State::Closing {
            texts(&["Stop the Test?", "Keep Testing"])
        } else {
            Vec::new()
        },
        ..stick(State::Ready)
    }
}

#[test]
fn the_states_of_a_test_are_told_apart() {
    let states = [
        State::WritingFile,
        State::Running,
        State::Stopping,
        State::Closing,
    ];
    for state in states {
        let shot = shot(state, On::Place(PlaceId::Stick), Width::Wide);
        for shown in states {
            assert_eq!(
                shows(shot, &tested(shown)).is_ok(),
                shown == state,
                "{} while {} is shown",
                state.id(),
                shown.id()
            );
        }
        assert!(shows(shot, &stick(State::Ready)).is_err());
        let elsewhere = Shown {
            selected: Some("Home: Samsung SSD 990 PRO 4TB, 4 TB".to_owned()),
            ..tested(state)
        };
        assert_eq!(
            shows(shot, &elsewhere),
            Err("the place that is selected is on the drive of the shot")
        );
    }
}

/// The page of block sizes on the stick, in the second round.
fn tested_blocks() -> Shown {
    let mut content = texts(&["KINGSTON", "Block Sizes", "Measuring", "Stop", "7.5"]);
    content.push("KINGSTON · DataTraveler 2.0 · 3 rounds, 256 MiB test file".to_owned());
    content.push("Round 2 of 3: 64 KiB blocks, writing.".to_owned());
    content.extend(block_sizes().map(format::binary_size));
    content.extend(texts(&["1 of 3", "2 of 3"]));
    Shown {
        content,
        ..stick(State::Ready)
    }
}

/// The running block sizes are told from a quick test and from their dialog, and each part of them is looked for.
#[test]
fn the_page_of_block_sizes_is_looked_for() {
    let on = On::Place(PlaceId::Stick);
    let wide = shot(State::BlocksRunning, on, Width::Wide);
    assert_eq!(shows(wide, &tested_blocks()), Ok(()));
    assert!(shows(wide, &tested(State::Running)).is_err());
    assert!(shows(wide, &stick(State::BlocksStart)).is_err());
    let quick = shot(State::Running, on, Width::Wide);
    assert!(shows(quick, &tested_blocks()).is_err());
    for part in 0..tested_blocks().content.len() {
        let mut without = tested_blocks();
        let text = without.content.remove(part);
        // Of these any will do: the speed of the moment is a number like others.
        assert_eq!(shows(wide, &without).is_ok(), text == "7.5", "{text}");
    }
    let mut still = tested_blocks();
    still.content.push(NOTHING.to_owned());
    assert!(shows(wide, &still).is_err(), "it has no speed");
}

/// The page of a sustained write on the stick, with its card.
fn tested_write() -> Shown {
    let mut content = texts(&["KINGSTON", "Sustained Write", "Measuring", "Stop", "21.1"]);
    content.push("KINGSTON · DataTraveler 2.0 · for 2 min, up to 1.6 GB".to_owned());
    content.push("Writing one long stream. The drive has written 200 MB so far.".to_owned());
    content.push("Stops after 2 min, or at 1.6 GB".to_owned());
    content.extend(texts(&[
        "Speed Over Time",
        "The dashed box is what is left up to the limit",
    ]));
    Shown {
        content,
        ..stick(State::Ready)
    }
}

/// The sustained write that runs is told from the other tests and from its dialog, and each part of it is looked for.
#[test]
fn the_page_of_a_sustained_write_is_looked_for() {
    let on = On::Place(PlaceId::Stick);
    let wide = shot(State::SustainedRunning, on, Width::Wide);
    assert_eq!(shows(wide, &tested_write()), Ok(()));
    assert!(shows(wide, &tested_blocks()).is_err());
    assert!(shows(wide, &stick(State::SustainedStart)).is_err());
    let blocks = shot(State::BlocksRunning, on, Width::Wide);
    assert!(shows(blocks, &tested_write()).is_err());
    for part in 0..tested_write().content.len() {
        let mut without = tested_write();
        let text = without.content.remove(part);
        // Of these any will do: the speed of the moment is a number like others.
        assert_eq!(shows(wide, &without).is_ok(), text == "21.1", "{text}");
    }
    // The write on the stick has not gone on for long enough to call its curve uneven.
    let uneven = "An uneven curve: the speed swings a lot from one second to the next.";
    for more in [NOTHING, "The speed fell after about 180 MB.", uneven] {
        let mut other = tested_write();
        other.content.push(more.to_owned());
        assert!(shows(wide, &other).is_err(), "{more}");
    }
}

/// The sidebar with the results that there are in `state` on the stick.
fn counted(state: State) -> Vec<String> {
    let mut sidebar = sidebar();
    sidebar[1] = format!("{} results", results(state, Target::place(PlaceId::Stick)));
    sidebar
}

/// What the answer of a test on the stick, which has a baseline for quick tests alone, says and offers of it.
fn beside(is_quick: bool) -> [String; 2] {
    if is_quick {
        [
            "Compared with the baseline of 11 Sep 2025: slower in 1, no meaningful difference in 7 of 8 values.",
            "Compare With Baseline",
        ]
    } else {
        [
            "No baseline for this place yet: mark a result as the baseline.",
            "Mark as Baseline",
        ]
    }
    .map(str::to_owned)
}

/// The answer of a sustained write on the stick as it is in `state`.
fn answered_write(state: State) -> Shown {
    let is_stopped = state == State::SustainedStopped;
    let mut content = texts(&["KINGSTON", "Done", "Run Again", "Speed Over Time"]);
    content.push("KINGSTON · DataTraveler 2.0 · Today, 12:20".to_owned());
    content.push("Speed Every 10 Seconds".to_owned());
    content.extend(texts(&["Average", "Written", "Time", "Limit 2 min"]));
    content.push("Verified. The drive’s own counters confirm it.".to_owned());
    if is_stopped {
        content.push("Sustained Write Stopped".to_owned());
        content.push("Stopped after 13 s and 200 MB. No slowdown until then.".to_owned());
    } else {
        content.extend(beside(false));
        content.push("Sustained Write Finished".to_owned());
        content.push("The limit was 2 minutes, up to 1.6 GB; one came first.".to_owned());
        content.push("An uneven curve: the speed swings.".to_owned());
    }
    if state == State::SustainedDrop {
        content.push("After about 180 MB the speed fell from 20 to 7.5 MB/s.".to_owned());
        content.push("Shaded after the drop".to_owned());
    } else {
        content.push("The speed as measured, with its swings".to_owned());
    }
    if state == State::SustainedSteady {
        content.push("No slowdown within 2 minutes (1.5 GB).".to_owned());
    }
    Shown {
        content,
        sidebar: counted(state),
        ..stick(State::Ready)
    }
}

/// The three ends of a sustained write are told from each other and from its page before, and every part is looked for.
#[test]
fn the_answers_of_a_sustained_write_are_looked_for() {
    let states = [
        State::SustainedDrop,
        State::SustainedSteady,
        State::SustainedStopped,
    ];
    for state in states {
        let wide = shot(state, On::Place(PlaceId::Stick), Width::Wide);
        for shown in states {
            let is_ready = shows(wide, &answered_write(shown)).is_ok();
            assert_eq!(is_ready, shown == state, "{} {}", state.id(), shown.id());
        }
        assert!(shows(wide, &tested_write()).is_err());
        assert!(shows(wide, &answered(State::Finished)).is_err());
        for part in 0..answered_write(state).content.len() {
            let mut without = answered_write(state);
            let text = without.content.remove(part);
            assert!(shows(wide, &without).is_err(), "{text}");
        }
        let mut unknown = answered_write(state);
        unknown.content.push(NOTHING.to_owned());
        assert!(shows(wide, &unknown).is_err(), "a value is missing");
    }
}

/// The answer of block sizes is told from that of a quick test and from their page before, and its parts are looked for.
#[test]
fn the_answer_of_block_sizes_is_looked_for() {
    let on = On::Place(PlaceId::Stick);
    let wide = shot(State::BlocksFinished, on, Width::Wide);
    let full = |from| FullSpeed { highest: 0, from };
    let mut content = texts(&["KINGSTON", "Block Sizes Finished", "Done", "Run Again"]);
    content.push("KINGSTON · DataTraveler 2.0 · Today, 12:20 · 256 MiB test file".to_owned());
    content.push(results::full_speeds(FullSpeeds {
        reading: full(256 << 10),
        writing: full(1 << 20),
    }));
    content.extend([Direction::Reading, Direction::Writing].map(results::at_most));
    content.push(results::about_full_speed());
    content.push("Verified. The drive’s own counters confirm it.".to_owned());
    content.push("In bold: where reading and writing reach full speed.".to_owned());
    content.extend(block_sizes().map(format::binary_size));
    content.extend(beside(false));
    let with = |content: Vec<String>| Shown {
        content,
        sidebar: counted(State::BlocksFinished),
        ..stick(State::Ready)
    };
    assert_eq!(shows(wide, &with(content.clone())), Ok(()));
    assert!(shows(wide, &answered(State::Finished)).is_err());
    assert!(shows(wide, &tested_blocks()).is_err());
    for part in 0..content.len() {
        let mut without = content.clone();
        let text = without.remove(part);
        assert!(shows(wide, &with(without)).is_err(), "{text}");
    }
    content.push(NOTHING.to_owned());
    assert!(shows(wide, &with(content)).is_err(), "a value is missing");
}

/// The answer of a test on the stick.
fn answered(state: State) -> Shown {
    let title = if state == State::Stopped {
        "Stopped in Round 4 of 5"
    } else if state == State::FailedFull {
        "The Drive Became Full"
    } else if state == State::FailedRead {
        "The Drive Reported a Read Error"
    } else if state == State::FailedWrite {
        "The Drive Reported a Write Error"
    } else if state == State::FailedUnplugged {
        "The Drive Was Unplugged"
    } else if state == State::FailedStart {
        "The Test Could Not Start"
    } else {
        "Quick Test Finished"
    };
    let is_gone = state == State::FailedUnplugged;
    let mut content = texts(&["KINGSTON", title, "Done"]);
    content.push("KINGSTON · DataTraveler 2.0 · Today, 12:20 · 256 MiB test file".to_owned());
    if !is_gone {
        content.push("Run Again".to_owned());
    }
    if state != State::FailedStart {
        content.extend(Workload::ALL.map(results::workload));
        content.push(
            if state == State::NotFromDrive {
                "2 values did not come from the drive. They are struck through."
            } else {
                "Verified. The drive’s own counters confirm it."
            }
            .to_owned(),
        );
    }
    if state == State::Stopped {
        content.push("Fewer repeats: not compared.".to_owned());
    }
    if matches!(
        state,
        State::Finished | State::Baseline | State::NotFromDrive
    ) {
        content.extend(beside(true));
    }
    let mut shown = Shown {
        content,
        sidebar: counted(state),
        ..stick(State::Ready)
    };
    if is_gone {
        shown.sidebar.retain(|name| name != "KINGSTON");
        shown.highlighted.clear();
        shown.selected = None;
    }
    shown
}

#[test]
fn the_answers_are_told_apart() {
    let states = [
        State::Finished,
        State::NotFromDrive,
        State::Stopped,
        State::FailedUnplugged,
        State::FailedFull,
        State::FailedRead,
        State::FailedWrite,
        State::FailedStart,
    ];
    for state in states {
        let shot = shot(state, On::Place(PlaceId::Stick), Width::Wide);
        for shown in states {
            let readiness = shows(shot, &answered(shown));
            assert_eq!(
                readiness.is_ok(),
                shown == state,
                "{} while {} is shown: {readiness:?}",
                state.id(),
                shown.id()
            );
        }
        assert!(shows(shot, &tested(State::Running)).is_err());
    }
    // On a place without a known drive nothing is verified.
    let share = shot(State::Finished, On::Place(PlaceId::FShare), Width::Wide);
    let mut shown = answered(State::Finished);
    shown.content = shown
        .content
        .into_iter()
        .map(|text| {
            let text = text.replace("KINGSTON", "media on nas");
            text.replace("DataTraveler 2.0", "Network share")
        })
        .collect();
    shown.highlighted = texts(&["media on nas"]);
    shown.selected = Some("Network share".to_owned());
    assert_eq!(
        shows(share, &shown),
        Err("the answer says whether the values can be trusted, and nothing else")
    );
}

/// The page of the history as it is in `state`.
fn past(state: State) -> Shown {
    let mut content = if state == State::HistorySelect {
        texts(&["2 Results Selected", "Cancel", "Compare"])
    } else {
        texts(&["History", "Select"])
    };
    let mut dialog = Vec::new();
    if state == State::HistoryEmpty {
        let (title, description) = history::empty();
        content = vec!["History".to_owned(), title, description];
    } else if state == State::HistorySearch {
        content.extend(texts(&["0 of 17 results", "No Matching Results"]));
    } else {
        content.push(if state == State::HistoryMany {
            "253 results, newest first".to_owned()
        } else {
            "17 results, newest first".to_owned()
        });
        content.extend(places(Computer::Desktop).into_iter().map(PlaceId::model));
    }
    if state == State::HistoryDamaged {
        content.extend(texts(&["Damaged", "Failed"]));
    }
    if state == State::HistoryResult {
        dialog.push("Quick Test Finished".to_owned());
        dialog.push("Note".to_owned());
        // It is in a folder, which has no baseline.
        dialog.extend(beside(false));
        dialog.extend(Workload::ALL.map(results::workload));
    }
    let count = |text: String| match text.as_str() {
        "17 results" if state == State::HistoryEmpty => "0 results".to_owned(),
        "17 results" if state == State::HistoryMany => "253 results".to_owned(),
        _ => text,
    };
    Shown {
        content,
        dialog,
        sidebar: sidebar().into_iter().map(count).collect(),
        highlighted: texts(&["History"]),
        ..full()
    }
}

#[test]
fn the_histories_are_told_apart() {
    let states = [
        State::HistoryEmpty,
        State::History,
        State::HistoryMany,
        State::HistorySearch,
        State::HistorySelect,
        State::HistoryDamaged,
        State::HistoryResult,
    ];
    for state in states {
        let shot = shot(state, On::Computer(Computer::Desktop), Width::Wide);
        for other in states {
            let readiness = shows(shot, &past(other));
            assert_eq!(
                readiness.is_ok(),
                other == state,
                "{} while {} is shown: {readiness:?}",
                state.id(),
                other.id()
            );
        }
        assert!(shows(shot, &full()).is_err());
    }
}

/// What the dialog of a comparison shows: its title, its table, and the verdicts of the others.
fn compared(state: State) -> Vec<String> {
    if matches!(state, State::CompareBlocks | State::CompareSustained) {
        let (test, first, rows) = if state == State::CompareBlocks {
            (
                crate::start_view::BLOCK_SIZES,
                comparison::block_size_column(),
                ["4 KiB", "8 KiB"],
            )
        } else {
            (
                sustained_write(),
                comparison::written_column(),
                ["2.5 GB", "5 GB"],
            )
        };
        let mut dialog = vec![
            comparison::title(Some(test.kind)),
            comparison::overlaid(2),
            first,
        ];
        dialog.extend(texts(&rows));
        return dialog;
    }
    let verdicts = if state == State::CompareNothing {
        let (title, description) = comparison::nothing();
        return vec![comparison::title(None), title, description];
    } else if state == State::CompareSame {
        vec![comparison::same(); 4]
    } else if state == State::CompareMixed {
        vec![
            comparison::faster("4"),
            comparison::same(),
            comparison::slower("9"),
            comparison::same(),
        ]
    } else if state == State::CompareThree {
        vec![comparison::faster("40"); 8]
    } else {
        vec![comparison::unlike(); 4]
    };
    let mut dialog = vec![
        comparison::title(Some(usual_test().kind)),
        comparison::reference(),
    ];
    dialog.extend(Workload::ALL.map(results::workload));
    dialog.extend(verdicts);
    dialog
}

#[test]
fn the_comparisons_are_told_apart() {
    let states = [
        (State::CompareNothing, PlaceId::Home),
        (State::CompareSame, PlaceId::Home),
        (State::CompareMixed, PlaceId::Laptop),
        (State::CompareThree, PlaceId::HardDisk),
        (State::CompareUnlike, PlaceId::Stick),
        (State::CompareBlocks, PlaceId::Home),
        (State::CompareSustained, PlaceId::Laptop),
    ];
    for (state, place) in states {
        let shot = shot(state, On::Place(place), Width::Wide);
        // Behind it is the history of the computer that has the drive.
        let computer = place.computer();
        let count = super::results(state, shot.target());
        let mut content = texts(&["History", "Select"]);
        content.push(history::newest_first(count));
        content.extend(places(computer).into_iter().map(PlaceId::model));
        let mut sidebar = vec!["History".to_owned(), crate::words::places::results(count)];
        sidebar.extend(places(computer).into_iter().map(PlaceId::name));
        let mut highlighted = texts(&["History"]);
        // With one place there is no sidebar.
        if places(computer).len() == 1 {
            sidebar.clear();
            highlighted.clear();
        }
        let behind = |dialog| Shown {
            content: content.clone(),
            dialog,
            sidebar: sidebar.clone(),
            highlighted: highlighted.clone(),
            ..past(State::History)
        };
        for (other, _) in states {
            let readiness = shows(shot, &behind(compared(other)));
            assert_eq!(
                readiness.is_ok(),
                other == state,
                "{} while {} is shown: {readiness:?}",
                state.id(),
                other.id()
            );
        }
        assert!(shows(shot, &behind(Vec::new())).is_err());
    }
}

/// The dialog of one shared result is no picture of another, nor of another part of it.
#[test]
fn the_shared_results_are_told_apart() {
    let states = [
        State::ShareQuick,
        State::ShareBlocks,
        State::ShareSustained,
        State::ShareText,
        State::ShareNoFio,
    ];
    let model = PlaceId::Home.model();
    let of = |state: State| {
        let kind = if state == State::ShareBlocks {
            Kind::BlockSizes
        } else if state == State::ShareSustained {
            sustained_write().kind
        } else {
            usual_test().kind
        };
        let version = (state != State::ShareNoFio).then_some(FIO);
        let measured_with = share::measured_with(version);
        let mut dialog = texts(&["Share Result", "Include the Note"]);
        if state == State::ShareText {
            dialog.push("Copy Text".to_owned());
            dialog.push(format!("{model} · NVMe\n\n{measured_with}."));
        } else {
            dialog.extend([
                "Copy Image".to_owned(),
                sentences::kind(kind),
                model.clone(),
                measured_with,
            ]);
        }
        dialog
    };
    for state in states {
        for other in states {
            let readiness = super::dialog_of_share(state, PlaceId::Home, &of(other));
            assert_eq!(
                readiness.is_ok(),
                state == other,
                "{} while {} is shown: {readiness:?}",
                state.id(),
                other.id()
            );
        }
        for part in 0..of(state).len() {
            let mut without = of(state);
            without.remove(part);
            assert!(super::dialog_of_share(state, PlaceId::Home, &without).is_err());
        }
    }
}

/// Each dialog of the primary menu is looked for with everything that tells it from the others.
#[test]
fn the_dialogs_of_the_menu_are_told_apart() {
    let states = [
        State::Preferences,
        State::Report,
        State::Shortcuts,
        State::About,
    ];
    let of = |state: State| match states.iter().position(|other| *other == state) {
        Some(0) => texts(&["Test File Size", "Sustained Write", "Reset to Defaults"]),
        Some(1) => vec![
            "Save Support Report".to_owned(),
            report::left_out(),
            "Show the Report".to_owned(),
            report::drives(places(Computer::Desktop).len(), 8),
        ],
        Some(2) => texts(&["Start the Quick Test", "Share the Result", "Quit"]),
        _ => texts(&["Roberto Leinardi", crate::demo::VERSION]),
    };
    let desktop = Computer::Desktop;
    for state in states {
        for other in states {
            assert_eq!(
                super::dialog_of_menu(state, desktop, &of(other)),
                state == other,
                "{} while {} is shown",
                state.id(),
                other.id()
            );
        }
        for part in 0..of(state).len() {
            let mut without = of(state);
            without.remove(part);
            assert!(!super::dialog_of_menu(state, desktop, &without), "{part}");
        }
    }
    for not_yet in [report::last_test(None), report::reading()] {
        let mut early = of(State::Report);
        early.push(not_yet);
        assert!(!super::dialog_of_menu(State::Report, desktop, &early));
    }
}

/// The page of a place is no picture of the dialog before block sizes, and the dialog alone is none either.
#[test]
fn the_dialog_before_block_sizes_is_looked_for() {
    let on = On::Place(PlaceId::Stick);
    let wide = shot(State::BlocksStart, on, Width::Wide);
    let dialog = vec![
        run::test(Kind::BlockSizes),
        start::block_sizes_text(),
        "About 2 min · writes up to 2 GB to a temporary file, removed afterwards.".to_owned(),
        start::start_block_sizes(),
    ];
    let with = |dialog: Vec<String>| Shown {
        dialog,
        ..stick(State::BlocksStart)
    };
    assert_eq!(shows(wide, &with(dialog.clone())), Ok(()));
    let missing = Err("the dialog of the state is open, or none");
    assert_eq!(shows(wide, &with(Vec::new())), missing);
    for part in 0..dialog.len() {
        let mut without = dialog.clone();
        without.remove(part);
        assert_eq!(shows(wide, &with(without)), missing, "{part}");
    }
    let mut warned = dialog.clone();
    warned.push(sentences::warning(Warning::BusyDrive));
    assert_eq!(shows(wide, &with(warned)), missing);
    assert_eq!(
        shows(shot(State::Ready, on, Width::Wide), &with(dialog)),
        missing
    );
}

/// The two states of the dialog before a sustained write are told apart, and from the page alone.
#[test]
fn the_dialog_before_a_sustained_write_is_looked_for() {
    const GB: u64 = 1_000_000_000;
    let on = On::Place(PlaceId::Stick);
    let dialog = |minutes, bytes, wear: Option<u64>| {
        let limit = WriteLimit { minutes, bytes };
        let mut texts = texts(&["Sustained Write", "Limit", "Time", "Amount, at Most"]);
        texts.extend([
            start::sustained_text(),
            start::cap(10, 1_600_000_000, 8 * GB),
            start::start_sustained(limit),
        ]);
        texts.extend(wear.map(start::wear));
        texts
    };
    let usual = dialog(2, 1_600_000_000, None);
    let large = dialog(10, 2 * GB, Some(15));
    let with = |dialog: &[String]| Shown {
        dialog: dialog.to_vec(),
        ..stick(State::SustainedStart)
    };
    let missing = Err("the dialog of the state is open, or none");
    let start = shot(State::SustainedStart, on, Width::Wide);
    let much = shot(State::SustainedLarge, on, Width::Wide);
    assert_eq!(shows(start, &with(&usual)), Ok(()));
    assert_eq!(shows(much, &with(&large)), Ok(()));
    for (shot, other) in [(start, &large), (much, &usual)] {
        assert_eq!(shows(shot, &with(other)), missing);
        assert_eq!(shows(shot, &with(&[])), missing);
    }
    for (shot, dialog) in [(start, usual), (much, large)] {
        for part in 0..dialog.len() {
            let mut without = dialog.clone();
            without.remove(part);
            assert_eq!(shows(shot, &with(&without)), missing, "{part}");
        }
    }
    let ready = shot(State::Ready, on, Width::Wide);
    assert_eq!(shows(ready, &with(&dialog(2, GB, None))), missing);
}

#[test]
fn the_files_are_listed_in_the_order_of_the_shots() {
    let review = list(ShotSet::Review);
    assert_eq!(review.lines().next(), Some("window-desktop-wide-light.png"));
    assert_eq!(review.lines().count(), manifest::shots(MANIFEST).len());
    let store: Vec<String> = list(ShotSet::Store(Style::Light))
        .lines()
        .map(str::to_owned)
        .collect();
    let wanted: Vec<String> = STORE
        .iter()
        .map(|shot| format!("{}.png", shot.name))
        .collect();
    assert_eq!(store, wanted);
}
