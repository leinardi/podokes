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
            "the place of the shot is selected in the sidebar, or nothing where it has none",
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
        Err("the place of the shot is selected in the sidebar, or nothing where it has none")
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
    let mut content = texts(&["KINGSTON", "DataTraveler 2.0", "Start Quick Test"]);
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

/// A picture of a page that is not there yet would be one of something else.
#[test]
fn a_state_without_a_page_is_never_ready() {
    let finished = shot(State::Finished, On::Place(PlaceId::Home), Width::Wide);
    assert_eq!(
        shows(finished, &full()),
        Err("the capture knows what the state shows")
    );
}

#[test]
fn the_files_are_listed_in_the_order_of_the_shots() {
    let list = list();
    assert_eq!(list.lines().next(), Some("window-desktop-wide-light.png"));
    assert_eq!(list.lines().count(), manifest::shots(MANIFEST).len());
}
