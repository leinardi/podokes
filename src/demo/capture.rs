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
//
// From src/demo/capture.rs of Cautes at f5f54ab, adapted.

//! The capture of the demo, `podokes demo --capture DIR`: it takes the shots of the [manifest], in their order,
//! as `DIR/<state>-<place>-<width>-<style>.png`. Each is put up as the review controls do it, looked at until
//! everything that has to be on the screen is there, and saved after the frames that draw it. When a shot is
//! never ready the capture ends, says which one and what was missing, and the program fails. With `--store` it
//! takes the screenshots of the store listing instead ([`STORE`]), each under its own name and
//! without the stripes of a development build; with `--store-dark`, the same ones in the dark style.

mod driver;
mod grid;
pub(super) mod manifest;

use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    time::Duration,
};

use adw::prelude::*;
use bench::{
    analysis::{Course, Drop, Warning},
    event::{EndedBy, Failure, How},
    schedule::block_sizes,
    state::{Direction, Finding, FullSpeed, FullSpeeds},
    test::{FileSize, GIB, Kind, MIB, Workload},
};
use gettextrs::gettext;
use gtk::{gdk, glib, graphene, gsk};

use self::{
    driver::{Action, Driver, Input, ShotPlan},
    manifest::{MANIFEST, STORE, Shot, ShotSet, StoreShot, Style, Width},
};
use super::{
    hardware::{Computer, PlaceId},
    scene::{Grid, State, Target},
    script::FIO,
    seed::{AFTER, MANY},
    stage::{Stage, sustained_write, usual_test},
};
use crate::{
    application::Application,
    live_write::Limits,
    place_entry::Storage,
    settings::TestSettings,
    window::{Shown, Window},
    words::{
        comparison,
        format::{self, NOTHING},
        graph, history, live,
        place::{self as sentences, Tag},
        places as words, report, result as results, run, share, start, sustained,
        window as questions,
    },
    write_limit::WriteLimit,
    write_result::WriteFacts,
};

/// How long a shot may take to be ready.
const SHOT_TIMEOUT: Duration = Duration::from_secs(20);
/// How long the shot of `--never-ready` is looked at.
const NEVER_READY_TIMEOUT: Duration = Duration::from_secs(2);
/// How long the whole run may take for each shot, and at least.
const DEADLINE_PER_SHOT: Duration = Duration::from_secs(10);
const MIN_DEADLINE: Duration = Duration::from_secs(60);
/// How often a shot is looked at.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// The shot that `--never-ready` adds, and its condition.
const NEVER_READY: &str = "never-ready";
const NEVER_READY_CONDITION: &str = "the condition of --never-ready, which never holds";
/// The condition of a picture that has nothing on it.
const BLANK_CONDITION: &str = "the window has drawn its content";
/// GNOME's font, whatever the desktop has.
const FONT: &str = "Adwaita Sans 11";

/// What the command line asks of the capture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Capture {
    pub(super) directory: PathBuf,
    pub(super) set: ShotSet,
    /// Whether a last shot is added that is never ready, to see that the capture fails.
    pub(super) has_never_ready: bool,
}

/// Whether what a shot needs is there, or the first thing that is not.
pub(super) type Readiness = Result<(), &'static str>;

fn check(holds: bool, condition: &'static str) -> Readiness {
    if holds { Ok(()) } else { Err(condition) }
}

/// A shot of the run.
#[derive(Clone, Copy, Debug)]
enum Planned {
    Shot(Shot),
    Store(StoreShot, Style),
    NeverReady,
}

impl Planned {
    /// What it is a picture of, but for the one that is never ready.
    const fn shot(self) -> Option<Shot> {
        match self {
            Self::Shot(shot) => Some(shot),
            Self::Store(store, style) => Some(store.shot(style)),
            Self::NeverReady => None,
        }
    }

    /// Whether it is scrolled to the graph of its test.
    const fn is_of_graph(self) -> bool {
        matches!(self, Self::Store(store, _) if store.is_of_graph)
    }

    fn plan(self) -> ShotPlan {
        match self {
            Self::Shot(shot) => ShotPlan {
                name: shot.name(),
                timeout: SHOT_TIMEOUT,
            },
            Self::Store(store, _) => ShotPlan {
                name: store.name.to_owned(),
                timeout: SHOT_TIMEOUT,
            },
            Self::NeverReady => ShotPlan {
                name: NEVER_READY.to_owned(),
                timeout: NEVER_READY_TIMEOUT,
            },
        }
    }
}

/// The shots of `set`, in their order.
fn planned(set: ShotSet) -> Vec<Planned> {
    match set {
        ShotSet::Review => manifest::shots(MANIFEST)
            .into_iter()
            .map(Planned::Shot)
            .collect(),
        ShotSet::Store(style) => STORE
            .iter()
            .map(|store| Planned::Store(*store, style))
            .collect(),
    }
}

/// The names of the files that a capture of `set` makes, one a line.
pub(super) fn list(set: ShotSet) -> String {
    planned(set)
        .into_iter()
        .flat_map(|shot| [shot.plan().name, ".png\n".to_owned()])
        .collect()
}

/// Sets what the desktop could change in a picture, but for the style, which each shot has.
pub(super) fn pin_look() {
    let Some(settings) = gtk::Settings::default() else {
        return;
    };
    settings.set_gtk_enable_animations(false);
    settings.set_gtk_font_name(Some(FONT));
    settings.set_gtk_xft_antialias(1);
    settings.set_gtk_xft_hinting(1);
    settings.set_gtk_xft_hintstyle(Some("hintslight"));
    settings.set_gtk_xft_rgba(Some("none"));
    settings.set_gtk_hint_font_metrics(true);
    settings.set_gtk_cursor_blink(false);
}

/// The places in the sidebar of `computer`.
fn places(computer: Computer) -> Vec<PlaceId> {
    match computer {
        Computer::Desktop | Computer::Laptop => PlaceId::ALL
            .into_iter()
            .filter(|place| place.computer() == computer && *place != PlaceId::Folder)
            .collect(),
        Computer::None => vec![PlaceId::Laptop, PlaceId::GNotMounted, PlaceId::GReadOnly],
    }
}

/// The title of the page of a place that cannot be tested.
fn title_of_untestable(place: PlaceId) -> Option<String> {
    match place {
        PlaceId::GFull => Some(gettext("Not Enough Free Space")),
        PlaceId::GReadOnly => Some(gettext("This Drive Is Read-Only")),
        PlaceId::GNotMounted => Some(gettext("Open This Drive in Files First")),
        PlaceId::GNoAccess => Some(gettext("No Access")),
        PlaceId::Home
        | PlaceId::Steam
        | PlaceId::SataSsd
        | PlaceId::UsbSsd
        | PlaceId::Stick
        | PlaceId::HardDisk
        | PlaceId::FPool
        | PlaceId::FShare
        | PlaceId::Folder
        | PlaceId::Laptop
        | PlaceId::Scratch => None,
    }
}

/// How many results the history has when `state` is shown on `target`.
fn results(state: State, target: Target) -> usize {
    let all = match target.computer {
        Computer::Desktop => 17,
        Computer::Laptop => 5,
        Computer::None => 0,
    };
    match state {
        State::First | State::HistoryEmpty => 0,
        State::HistoryMany => all + MANY,
        State::ReadyNew => all - target.place.map_or(0, on_drive_of),
        // The two of "Steam" itself.
        State::ReadyOther => all - 2,
        State::NoBaseline => {
            all - target.place.map_or(0, |place| {
                if place == PlaceId::Steam {
                    2
                } else {
                    // It is the only place of its drive.
                    on_drive_of(place)
                }
            }) + 1
        }
        // The test that has ended is one of them.
        State::Finished
        | State::Baseline
        | State::NotFromDrive
        | State::Stopped
        | State::FailedUnplugged
        | State::FailedFull
        | State::FailedRead
        | State::FailedWrite
        | State::Plugged
        | State::ShareQuick
        | State::ShareText
        | State::ShareNoFio
        | State::BlocksFinished
        | State::SustainedDrop
        | State::SustainedSteady
        | State::SustainedStopped => all + 1,
        State::Grid(grid) => {
            if matches!(grid, Grid::History | Grid::Running) {
                all
            } else {
                all + 1
            }
        }
        State::Window
        | State::Loading
        | State::None
        | State::Untestable
        | State::Gone
        | State::Ready
        | State::Warnings
        | State::Leftover
        | State::WritingFile
        | State::Running
        | State::Stopping
        | State::Closing
        | State::FailedStart
        | State::History
        | State::HistorySearch
        | State::HistorySelect
        | State::HistoryDamaged
        | State::HistoryResult
        | State::CompareNothing
        | State::CompareSame
        | State::CompareMixed
        | State::CompareThree
        | State::CompareUnlike
        | State::CompareBlocks
        | State::CompareSustained
        | State::ShareBlocks
        | State::ShareSustained
        | State::Preferences
        | State::Report
        | State::Shortcuts
        | State::About
        | State::BlocksStart
        | State::BlocksRunning
        | State::SustainedStart
        | State::SustainedLarge
        | State::SustainedRunning => all,
    }
}

/// How many results the drive of `place` has, in all its places.
const fn on_drive_of(place: PlaceId) -> usize {
    match place {
        PlaceId::Home | PlaceId::Steam | PlaceId::Folder => 7,
        PlaceId::SataSsd => 2,
        PlaceId::Stick | PlaceId::HardDisk => 3,
        PlaceId::UsbSsd | PlaceId::FPool => 1,
        PlaceId::Laptop => 5,
        PlaceId::FShare
        | PlaceId::GFull
        | PlaceId::GReadOnly
        | PlaceId::GNotMounted
        | PlaceId::GNoAccess
        | PlaceId::Scratch => 0,
    }
}

/// Whether `shown` is the page of `place` as it is in `state`, one of those before a test.
fn page_of_place(state: State, place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    let starts = |text: &str| shown.content.iter().any(|label| label.starts_with(text));
    selected(shown, place)?;
    check(
        has_text(&place.name()) && has_text(&model(place)),
        "the page has the name and the model of the place",
    )?;
    check(
        has_text(&gettext("Start Quick Test")),
        "the page has the button of the quick test",
    )?;
    let settings = TestSettings::default();
    let sustained = Kind::SustainedWrite(settings.sustained_write());
    let is_new = matches!(state, State::First | State::ReadyNew)
        // It was never tested.
        || place == PlaceId::FShare;
    check(
        has_text(&gettext("More Tests"))
            && has_text(&run::test(Kind::BlockSizes))
            && has_text(&run::test(sustained)),
        "the page has the other tests",
    )?;
    check(
        has_text(&sentences::body(settings, is_new)),
        "the page introduces a drive without results, and no other",
    )?;
    check(
        has_text(&gettext("Earlier Results")) != is_new,
        "the page lists the earlier results of the drive, if there are any",
    )?;
    let has_other_place = starts("Measured in ");
    check(
        has_other_place == (state == State::ReadyOther),
        "the page says when the results are of another place",
    )?;
    let is_warned = |warning| has_text(&sentences::warning(warning));
    check(
        is_warned(Warning::BusyDrive) == (state == State::Warnings)
            && is_warned(Warning::OnBattery)
                == (state == State::Warnings && place == PlaceId::Laptop),
        "the page warns of what is simulated, and of nothing else",
    )
}

/// Whether the dialog of `shown` is the one before block sizes, with nothing to warn of.
fn is_before_block_sizes(shown: &Shown) -> bool {
    let has = |text: &str| shown.dialog.iter().any(|label| label == text);
    let ends = |text: &str| shown.dialog.iter().any(|label| label.ends_with(text));
    has(&run::test(Kind::BlockSizes))
        && has(&start::block_sizes_text())
        && has(&start::start_block_sizes())
        && ends("removed afterwards.")
        && !has(&sentences::warning(Warning::BusyDrive))
}

/// Whether the dialog of `shown` is the one before a sustained write with the usual limits, or with those of a very
/// large one.
fn is_before_sustained_write(shown: &Shown, is_large: bool) -> bool {
    let has = |text: &str| shown.dialog.iter().any(|label| label == text);
    let starts = |text: &str| shown.dialog.iter().any(|label| label.starts_with(text));
    let settings = TestSettings::default();
    // Up to the numbers, which are those of the drive.
    let minutes = if is_large { 10 } else { 2 };
    let button = start::start_sustained(WriteLimit { minutes, bytes: 0 });
    let button = button.split(',').next().unwrap_or_default();
    let cap = start::cap(settings.sustained_share, 0, 0);
    let cap = cap.split(':').next().unwrap_or_default();
    let wear = start::wear(0);
    let wear = wear.split('.').nth(1).unwrap_or_default();
    has(&run::test(Kind::SustainedWrite(settings.sustained_write())))
        && has(&start::sustained_text())
        && has(&gettext("Limit"))
        && has(&gettext("Time"))
        && has(&gettext("Amount, at Most"))
        && starts(button)
        && starts(cap)
        && shown.dialog.iter().any(|label| label.contains(wear)) == is_large
        && !has(&sentences::warning(Warning::BusyDrive))
}

/// Whether `shown` is the page of a test of `kind` that runs in `place`.
fn page_of_kind(kind: Kind, place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    selected(shown, place)?;
    check(
        has_text(&place.name()) && has_text(&run::test(kind)),
        "the page has the name of the place and of the test",
    )?;
    let subject = sentences::line(&[place.name(), model(place)]);
    check(
        shown
            .content
            .iter()
            .any(|label| label.starts_with(&subject)),
        "the caption has the place and the model of the drive",
    )
}

/// Whether `shown` is the page of block sizes that are measured in `place`, in their second round.
fn page_of_block_sizes(place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    page_of_kind(Kind::BlockSizes, place, shown)?;
    check(
        has_text(&live::measuring()) && has_text(&live::stop()),
        "the page says what the test does, and its button fits that",
    )?;
    let is_said = block_sizes().into_iter().any(|size| {
        [Direction::Reading, Direction::Writing]
            .into_iter()
            .any(|direction| has_text(&live::measuring_blocks_sentence((2, 3), size, direction)))
    });
    check(is_said, "the page says where the test is")?;
    check(
        block_sizes()
            .into_iter()
            .all(|size| has_text(&format::binary_size(size))),
        "the table has a row for every block size",
    )?;
    check(
        has_text(&results::fewer_short(2, 3)) && has_text(&results::fewer_short(1, 3)),
        "the table says how many repeats the values have",
    )?;
    check(
        has_text(NOTHING) != place.is_on_known_drive(),
        "the page has the speed of the moment, unless no drive is known",
    )
}

/// Whether `shown` is the page of a sustained write in `place` that has not found a drop.
fn page_of_sustained_write(place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    let starts = |text: &str| shown.content.iter().any(|label| label.starts_with(text));
    page_of_kind(sustained_write().kind, place, shown)?;
    check(
        has_text(&live::measuring()) && has_text(&live::stop()),
        "the page says what the test does, and its button fits that",
    )?;
    // Up to the amounts, which are those of the drive.
    let writes = live::write_sentence(Some(0), None);
    let writes = writes.split("0 kB").next().unwrap_or_default();
    let limits = live::stops_after(Duration::from_mins(2), 0);
    let limits = limits.split(',').next().unwrap_or_default();
    check(
        starts(writes) && starts(limits),
        "the page says what the drive has written, and what ends the test",
    )?;
    let fell = graph::the_speed_fell_after("");
    let fell = fell.trim_end_matches('.');
    check(
        !shown.content.iter().any(|label| label.contains(fell)),
        "the page names no drop",
    )?;
    check(
        has_text(&gettext("Speed Over Time")) && has_text(&graph::up_to_the_limit()),
        "the page has the card with the speed over time",
    )?;
    check(
        starts(&live::uneven().0) == (place == PlaceId::HardDisk),
        "the page says that the curve is uneven, where that is known",
    )?;
    check(!has_text(NOTHING), "the page has the speed of the moment")
}

/// Whether the history of the demo has a baseline of `place` for the test of `state`.
const fn has_baseline(state: State, place: PlaceId) -> bool {
    if matches!(state, State::BlocksFinished) {
        return matches!(place, PlaceId::Home);
    }
    !is_of_sustained_write(state)
        && matches!(
            place,
            PlaceId::Home | PlaceId::Stick | PlaceId::HardDisk | PlaceId::Laptop
        )
}

const fn is_of_sustained_write(state: State) -> bool {
    matches!(
        state,
        State::SustainedDrop | State::SustainedSteady | State::SustainedStopped
    )
}

/// Whether `texts` say what is known of the baseline of `place` once the test of `state` has ended there, and offer
/// what fits that.
fn says_baseline(state: State, place: PlaceId, texts: &[String]) -> Readiness {
    let starts = |text: &str| texts.iter().any(|label| label.starts_with(text));
    let is_complete = matches!(
        state,
        State::Finished
            | State::Baseline
            | State::NoBaseline
            | State::NotFromDrive
            | State::Plugged
            | State::BlocksFinished
            | State::SustainedDrop
            | State::SustainedSteady
    );
    let is_compared = is_complete && has_baseline(state, place);
    // One whose values are from memory cannot be a baseline.
    let is_first = is_complete && !is_compared && state != State::NotFromDrive;
    // Up to the day.
    let lead = if state == State::BlocksFinished {
        comparison::baseline_of("")
    } else {
        comparison::against_baseline("")
    };
    let none = comparison::no_baseline(usual_test().kind).0;
    check(
        starts(lead.trim_end_matches(':')) == is_compared && starts(&none) == is_first,
        "the answer says what is known of the baseline, if the test can be compared",
    )?;
    offers_baseline(is_compared, is_first, texts)
}

/// Whether `texts` offer to compare with the baseline, if the test `is_compared`, and to mark one, if it can be the
/// `is_first`.
fn offers_baseline(is_compared: bool, is_first: bool, texts: &[String]) -> Readiness {
    let has = |text: String| texts.contains(&text);
    check(
        has(gettext("Compare With Baseline")) == is_compared
            && has(gettext("Mark as Baseline")) == is_first,
        "the answer offers what fits the baseline",
    )
}

/// Whether `shown` is the answer of a sustained write in `place` that ended as in `state`.
fn answer_of_sustained_write(state: State, place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    let starts = |text: &str| shown.content.iter().any(|label| label.starts_with(text));
    let is_stopped = state == State::SustainedStopped;
    let how = if is_stopped {
        How::Stopped
    } else {
        How::Finished
    };
    selected(shown, place)?;
    check(
        has_text(&run::title(sustained_write().kind, &how))
            && has_text(&place.name())
            && starts(&sentences::line(&[place.name(), model(place)])),
        "the answer has the title of the end, the place and the model of the drive",
    )?;
    check(
        has_text(&gettext("Done")) && has_text(&gettext("Run Again")),
        "the answer has its buttons",
    )?;
    // Up to the first number, which is that of the drive.
    let beginning = |sentence: String| {
        let end = sentence.find(|letter: char| letter.is_ascii_digit());
        sentence[..end.unwrap_or(sentence.len())].to_owned()
    };
    let said = |course, ended_by| {
        let facts = WriteFacts {
            limits: None,
            written: None,
            time: Duration::ZERO,
        };
        beginning(sustained::sentence(Finding { course, ended_by }, &facts))
    };
    let drop = Drop {
        after: Duration::ZERO,
        written: 0,
        level_before: 0,
        speed_after: 0,
    };
    let sentences = [
        (
            state == State::SustainedDrop,
            said(Course::Dropped(drop), EndedBy::Drop),
        ),
        (
            state == State::SustainedSteady,
            said(Course::NoDrop, EndedBy::Time),
        ),
        (is_stopped, said(Course::NoDrop, EndedBy::User)),
    ];
    check(
        sentences
            .iter()
            .all(|(is_expected, sentence)| starts(sentence) == *is_expected),
        "the answer says what was found, and nothing else",
    )?;
    let limits = Limits {
        time: Duration::from_mins(2),
        bytes: 0,
    };
    check(
        [
            sustained::average(),
            sustained::written(),
            sustained::time(),
            sustained::time_limit(limits),
        ]
        .iter()
        .all(|text| has_text(text))
            && starts(&beginning(sustained::about_figures(limits, None))) != is_stopped,
        "the answer has its three figures, and the limits of a write that was not cut short",
    )?;
    check(
        starts(&format!("{} ", sustained::verified().0)) && !has_text(NOTHING),
        "the answer has every value, and says that it can be trusted",
    )?;
    check(
        has_text(&gettext("Speed Over Time"))
            && has_text(&sustained::caption(state == State::SustainedDrop))
            && has_text(&gettext("Speed Every 10 Seconds")),
        "the page has the card with the speed over time, and the list of the speeds",
    )?;
    let swings = matches!(place, PlaceId::Stick | PlaceId::HardDisk);
    check(
        starts(&live::uneven().0) == (swings && !(is_stopped && place == PlaceId::Stick)),
        "the page says that the curve is uneven, where that is known",
    )?;
    says_baseline(state, place, &shown.content)
}

/// Whether `shown` is the answer of block sizes that were measured in `place`.
fn answer_of_block_sizes(place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    let starts = |text: &str| shown.content.iter().any(|label| label.starts_with(text));
    selected(shown, place)?;
    check(
        has_text(&run::title(Kind::BlockSizes, &How::Finished))
            && has_text(&place.name())
            && starts(&sentences::line(&[place.name(), model(place)])),
        "the answer has the title of the end, the place and the model of the drive",
    )?;
    check(
        has_text(&gettext("Done")) && has_text(&gettext("Run Again")),
        "the answer has its buttons",
    )?;
    let is_said = block_sizes().into_iter().any(|reading| {
        block_sizes().into_iter().any(|writing| {
            let full = |from| FullSpeed { highest: 0, from };
            has_text(&results::full_speeds(FullSpeeds {
                reading: full(reading),
                writing: full(writing),
            }))
        })
    });
    check(
        is_said
            && [Direction::Reading, Direction::Writing]
                .into_iter()
                .all(|direction| has_text(&results::at_most(direction)))
            && has_text(&results::about_full_speed()),
        "the answer names the full speeds",
    )?;
    let trust = [
        (
            place.is_on_known_drive(),
            results::verified(2 * block_sizes().len()).0,
        ),
        (!place.is_on_known_drive(), run::not_verified("").0),
    ];
    check(
        trust
            .iter()
            .all(|(is_expected, lead)| starts(&format!("{lead} ")) == *is_expected),
        "the answer says whether the values can be trusted, and nothing else",
    )?;
    check(
        block_sizes()
            .into_iter()
            .all(|size| has_text(&format::binary_size(size)))
            && starts(&results::note_bold().0)
            && !has_text(NOTHING),
        "the table has every value, and says what the bold ones are",
    )?;
    says_baseline(State::BlocksFinished, place, &shown.content)
}

/// Whether `shown` is the page of a test with a graph, in `place` and as it is in `state`.
fn page_with_graph(state: State, place: PlaceId, shown: &Shown) -> Readiness {
    if state == State::BlocksRunning {
        page_of_block_sizes(place, shown)
    } else if state == State::BlocksFinished {
        answer_of_block_sizes(place, shown)
    } else if state == State::SustainedRunning {
        page_of_sustained_write(place, shown)
    } else {
        answer_of_sustained_write(state, place, shown)
    }
}

/// Whether `shown` is the page of the test in `place` as it is in `state`, one of those of a test that runs.
fn page_of_test(state: State, place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    page_of_kind(usual_test().kind, place, shown)?;
    // A window that closes does so at 40 %, where some drives write a file: the sentence has to fit then.
    let is_writing =
        state == State::WritingFile || (state == State::Closing && has_text(&live::writing_file()));
    let is_stopping = state == State::Stopping;
    let doing = if is_stopping {
        live::stopping()
    } else if is_writing {
        live::writing_file()
    } else {
        live::measuring()
    };
    let button = if is_stopping {
        live::is_stopping()
    } else {
        live::stop()
    };
    check(
        has_text(&doing) && has_text(&button),
        "the page says what the test does, and its button fits that",
    )?;
    let is_said = if is_stopping {
        has_text(&live::stopping_sentence())
    } else if is_writing {
        FileSize::AUTOMATIC
            .iter()
            .any(|size| has_text(&live::writing_sentence(3, 5, size.bytes())))
    } else {
        (1..=5).any(|round| {
            let prefix = format!("Round {round} of 5: ");
            shown.content.iter().any(|label| label.starts_with(&prefix))
        })
    };
    check(is_said, "the page says where the test is")?;
    check(
        Workload::ALL
            .into_iter()
            .all(|workload| has_text(&results::workload(workload))),
        "the table has a row for every way of working",
    )?;
    check(
        has_text(NOTHING) == (is_stopping || !place.is_on_known_drive()),
        "the page has the speed of the moment, unless the test stops or no drive is known",
    )
}

/// What the answer of `state` has for a title: the drives are stopped in different rounds.
fn titles_of_answer(state: State) -> Vec<String> {
    let failed = |failure: &Failure| vec![live::failed(failure)];
    match state {
        State::Finished
        | State::Baseline
        | State::NoBaseline
        | State::NotFromDrive
        | State::Plugged
        | State::ShareQuick
        | State::ShareText
        | State::ShareNoFio => {
            vec![run::title(usual_test().kind, &How::Finished)]
        }
        State::Stopped => (1..=5).map(|round| live::stopped(round, 5)).collect(),
        State::FailedUnplugged => failed(&Failure::Unplugged),
        State::FailedFull => failed(&Failure::Full),
        State::FailedRead => failed(&Failure::ReadError),
        State::FailedWrite => failed(&Failure::WriteError),
        State::FailedStart => vec![results::could_not_start()],
        State::Window
        | State::Loading
        | State::None
        | State::Untestable
        | State::Gone
        | State::First
        | State::Ready
        | State::ReadyNew
        | State::ReadyOther
        | State::Warnings
        | State::Leftover
        | State::WritingFile
        | State::Running
        | State::Stopping
        | State::Closing
        | State::HistoryEmpty
        | State::History
        | State::HistoryMany
        | State::HistorySearch
        | State::HistorySelect
        | State::HistoryDamaged
        | State::HistoryResult
        | State::CompareNothing
        | State::CompareSame
        | State::CompareMixed
        | State::CompareThree
        | State::CompareUnlike
        | State::CompareBlocks
        | State::CompareSustained
        | State::ShareBlocks
        | State::ShareSustained
        | State::Preferences
        | State::Report
        | State::Shortcuts
        | State::About
        | State::BlocksStart
        | State::BlocksRunning
        | State::BlocksFinished
        | State::SustainedStart
        | State::SustainedLarge
        | State::SustainedRunning
        | State::SustainedDrop
        | State::SustainedSteady
        | State::SustainedStopped
        // They have answers of their own.
        | State::Grid(_) => Vec::new(),
    }
}

/// Whether `shown` is the answer of a test on `place` that ended as in `state`.
fn page_of_answer(state: State, place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    let starts = |text: &str| shown.content.iter().any(|label| label.starts_with(text));
    let is_gone = state == State::FailedUnplugged;
    if !is_gone {
        selected(shown, place)?;
    }
    check(
        titles_of_answer(state).iter().any(|title| has_text(title)),
        "the answer has the title of the end",
    )?;
    check(
        has_text(&place.name()) && starts(&sentences::line(&[place.name(), model(place)])),
        "the answer has the place and the model of the drive",
    )?;
    check(
        has_text(&gettext("Done")) && has_text(&gettext("Run Again")) != is_gone,
        "the answer has its buttons",
    )?;
    let has_values = state != State::FailedStart;
    check(
        Workload::ALL
            .into_iter()
            .all(|workload| has_text(&results::workload(workload)) == has_values),
        "the table has a row for every way of working, if anything was measured",
    )?;
    let trust = [
        (state == State::NotFromDrive, results::from_memory(2).0),
        (
            has_values && !place.is_on_known_drive(),
            run::not_verified("").0,
        ),
        (
            has_values && state != State::NotFromDrive && place.is_on_known_drive(),
            results::verified(8).0,
        ),
    ];
    check(
        trust
            .iter()
            .all(|(is_expected, lead)| starts(&format!("{lead} ")) == *is_expected),
        "the answer says whether the values can be trusted, and nothing else",
    )?;
    check(
        starts(&results::fewer_repeats(5).0) == (state == State::Stopped),
        "a test that was stopped says that it has fewer repeats, and no other",
    )?;
    says_baseline(state, place, &shown.content)
}

const fn is_of_history(state: State) -> bool {
    matches!(
        state,
        State::HistoryEmpty
            | State::History
            | State::HistoryMany
            | State::HistorySearch
            | State::HistorySelect
            | State::HistoryDamaged
            | State::HistoryResult
            | State::Grid(Grid::History)
    ) || is_comparison(state)
        || matches!(state, State::ShareBlocks | State::ShareSustained)
}

const fn is_shared(state: State) -> bool {
    matches!(
        state,
        State::ShareQuick
            | State::ShareBlocks
            | State::ShareSustained
            | State::ShareText
            | State::ShareNoFio
    )
}

/// Whether `dialog` is "Share Result" of the test of `state` on `place`, with the part that the state is for.
fn dialog_of_share(state: State, place: PlaceId, dialog: &[String]) -> Readiness {
    let has = |text: &str| dialog.iter().any(|label| label == text);
    check(
        has(&gettext("Share Result")) && has(&gettext("Include the Note")),
        "the dialog is that of a shared result",
    )?;
    let version = (state != State::ShareNoFio).then_some(FIO);
    let measured_with = share::measured_with(version);
    if state == State::ShareText {
        // It is one text, whose last line that is.
        let end = share::sentence(&measured_with);
        return check(
            has(&gettext("Copy Text"))
                && dialog
                    .iter()
                    .any(|text| text.contains(&model(place)) && text.ends_with(&end)),
            "the dialog has the text of the result",
        );
    }
    let test = if state == State::ShareBlocks {
        Kind::BlockSizes
    } else if state == State::ShareSustained {
        sustained_write().kind
    } else {
        usual_test().kind
    };
    check(
        has(&gettext("Copy Image"))
            && has(&sentences::kind(test))
            && has(&model(place))
            && has(&measured_with),
        "the dialog has the card of the result, with its drive and fio",
    )
}

/// Whether `state` is that of a dialog of the primary menu.
const fn is_of_menu(state: State) -> bool {
    matches!(
        state,
        State::Preferences | State::Report | State::Shortcuts | State::About
    )
}

/// Whether `dialog` is that of the menu which `state` is for, on `computer`.
fn dialog_of_menu(state: State, computer: Computer, dialog: &[String]) -> bool {
    let has = |text: &str| dialog.iter().any(|label| label == text);
    let of_settings = [
        gettext("Test File Size"),
        gettext("Sustained Write"),
        gettext("Reset to Defaults"),
    ];
    let of_report = [
        report::title(),
        report::left_out(),
        gettext("Show the Report"),
    ];
    let of_shortcuts = [
        gettext("Start the Quick Test"),
        gettext("Share the Result"),
        gettext("Quit"),
    ];
    // Its comment is on a page of the dialog that is not shown yet.
    let of_about = ["Roberto Leinardi", crate::demo::VERSION].map(str::to_owned);
    let has_all = |texts: &[String]| texts.iter().all(|text| has(text));
    let parts = [
        (State::Preferences, has_all(&of_settings)),
        (
            State::Report,
            // The places of the system have been read, and the history.
            has_all(&of_report)
                && dialog.iter().any(|label| {
                    let count = places(computer).len().to_string();
                    label.starts_with(&format!("{count} "))
                })
                && !has(&report::last_test(None))
                && !has(&report::reading()),
        ),
        (State::Shortcuts, has_all(&of_shortcuts)),
        (State::About, has_all(&of_about)),
    ];
    parts
        .iter()
        .all(|(of, is_shown)| (*of == state) == *is_shown)
}

const fn is_comparison(state: State) -> bool {
    matches!(
        state,
        State::CompareNothing
            | State::CompareSame
            | State::CompareMixed
            | State::CompareThree
            | State::CompareUnlike
            | State::CompareBlocks
            | State::CompareSustained
    )
}

/// Whether `dialog` is the comparison of `state`.
fn dialog_of_comparison(state: State, dialog: &[String]) -> Readiness {
    let has = |text: &str| dialog.iter().any(|label| label == text);
    let count = |text: &str| {
        dialog
            .iter()
            .filter(|label| label.starts_with(text))
            .count()
    };
    // Up to the number.
    let differs = [comparison::faster(""), comparison::slower("")]
        .map(|text| count(text.trim_end_matches(" %")));
    let (same, unlike) = (count(&comparison::same()), count(&comparison::unlike()));
    let (title, description) = comparison::nothing();
    if state == State::CompareNothing {
        return check(
            has(&comparison::title(None)) && has(&title) && has(&description),
            "the dialog says that there is nothing to compare",
        );
    }
    if matches!(state, State::CompareBlocks | State::CompareSustained) {
        let (kind, first, row) = if state == State::CompareBlocks {
            (Kind::BlockSizes, comparison::block_size_column(), "4 KiB")
        } else {
            let kind = sustained_write().kind;
            (kind, comparison::written_column(), "2.5 GB")
        };
        return check(
            has(&comparison::title(Some(kind)))
                && has(&comparison::overlaid(2))
                && has(&first)
                && has(row),
            "the dialog has the curves of two results and their values",
        );
    }
    check(
        has(&comparison::title(Some(usual_test().kind)))
            && has(&comparison::reference())
            && Workload::ALL
                .into_iter()
                .all(|workload| has(&results::workload(workload))),
        "the dialog has the table of the results and its reference",
    )?;
    let others = if state == State::CompareThree { 2 } else { 1 };
    let all = others * Workload::ALL.len();
    let [faster, slower] = differs;
    check(
        faster + slower + same + unlike == all
            && (same == all) == (state == State::CompareSame)
            && unlike
                == if state == State::CompareUnlike {
                    all
                } else {
                    0
                },
        "every value has the verdict that the state is for",
    )
}

/// Whether `shown` is the page of the history of `computer` as in `state`.
fn page_of_history(state: State, target: Target, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    let is_empty = state == State::HistoryEmpty;
    let selected = target.place.filter(|_| state == State::HistorySelect);
    let title = selected.map_or_else(history::title, |place| {
        // Only the drives of the desktop have two results to compare.
        let is_desktop = place.computer() == Computer::Desktop;
        history::selected(if is_desktop { 2 } else { 0 })
    });
    check(has_text(&title), "the page has the title of the history")?;
    check(
        has_text(&gettext("Select")) != (is_empty || selected.is_some())
            && has_text(&gettext("Cancel")) == selected.is_some(),
        "the header bar is that of a selection, or lets one begin where there are results",
    )?;
    let (title, description) = history::empty();
    check(
        (has_text(&title) && has_text(&description)) == is_empty,
        "the page says that there is no result, or has some",
    )?;
    let is_search = state == State::HistorySearch;
    let count = results(state, target);
    check(
        has_text(&if is_search {
            history::found(0, count)
        } else {
            history::newest_first(count)
        }) != is_empty,
        "the page counts the results",
    )?;
    check(
        has_text(&gettext("No Matching Results")) == is_search,
        "the page says that the search has found nothing, or has found something",
    )?;
    // The list has widgets for what is in sight alone.
    let has_drive = places(target.computer)
        .into_iter()
        .find(|place| on_drive_of(*place) > 0 && place.is_on_known_drive())
        .is_some_and(|place| has_text(&place.model()));
    check(
        has_drive != (is_empty || is_search),
        "the page has a group for the first drive with results",
    )?;
    let is_damaged = state == State::HistoryDamaged;
    check(
        [Tag::Damaged, Tag::Failed]
            .into_iter()
            .all(|tag| has_text(&sentences::tag(tag)) == is_damaged),
        "the page marks the damaged run and the one that died, or has none",
    )?;
    if state == State::HistoryResult {
        dialog_of_result(target.computer, &shown.dialog)
    } else if state == State::Grid(Grid::History) {
        grid::dialog_of_grid(target.computer, &shown.dialog)
    } else if is_comparison(state) {
        dialog_of_comparison(state, &shown.dialog)
    } else if let Some(place) = target.place.filter(|_| is_shared(state)) {
        dialog_of_share(state, place, &shown.dialog)
    } else {
        Ok(())
    }
}

/// The place of the newest quick test on `computer`, and the title of its dialog: that of the desktop is in a folder, and
/// that of the laptop in its only place, with a note for its title.
fn newest(computer: Computer) -> (PlaceId, String) {
    match computer {
        Computer::Laptop => (PlaceId::Laptop, sentences::quoted(AFTER)),
        Computer::Desktop | Computer::None => (
            PlaceId::Folder,
            run::title(usual_test().kind, &How::Finished),
        ),
    }
}

/// Whether `dialog` is that of the newest quick test on `computer`.
fn dialog_of_result(computer: Computer, dialog: &[String]) -> Readiness {
    let has = |text: &str| dialog.iter().any(|label| label == text);
    let (place, title) = newest(computer);
    check(
        has(&title)
            && Workload::ALL
                .into_iter()
                .all(|workload| has(&results::workload(workload))),
        "the dialog has the answer of a quick test and its table",
    )?;
    check(
        has(&history::note()),
        "the dialog has the field of the note",
    )?;
    says_baseline(State::Finished, place, dialog)
}

/// Whether `shown` is what `shot` is a picture of.
pub(super) fn shows(shot: Shot, shown: &Shown) -> Readiness {
    let target = shot.target();
    let mut places = places(target.computer);
    // It has come to the others.
    places.extend(target.place.filter(|place| *place == PlaceId::Scratch));
    // With one place there is no sidebar (ui.md, "One place only").
    let has_sidebar = shot.state != State::Loading && places.len() > 1;
    let is_sidebar_alone =
        has_sidebar && shot.state == State::Window && shot.width == Width::Narrow;
    if is_of_history(shot.state) {
        page_of_history(shot.state, target, shown)?;
    } else {
        page_shown(shot, shown, is_sidebar_alone)?;
    }
    let (is_in_dialog, shows_grid) = (is_of_history(shot.state), grid::shows_grid(shot.state));
    grid::has_grid(&shown.content, shows_grid && !is_in_dialog)?;
    grid::has_grid(&shown.dialog, shows_grid && is_in_dialog)?;
    let is_asked = shown.dialog.contains(&questions::stop_heading());
    check(
        if shot.state == State::Closing {
            is_asked
        } else if matches!(
            shot.state,
            State::HistoryResult | State::Grid(Grid::History)
        ) || is_comparison(shot.state)
            || is_shared(shot.state)
        {
            // Its page knows what is in the dialog.
            !is_asked
        } else if is_of_menu(shot.state) {
            dialog_of_menu(shot.state, target.computer, &shown.dialog)
        } else if shot.state == State::BlocksStart {
            is_before_block_sizes(shown)
        } else if matches!(shot.state, State::SustainedStart | State::SustainedLarge) {
            is_before_sustained_write(shown, shot.state == State::SustainedLarge)
        } else {
            shown.dialog.is_empty()
        },
        "the dialog of the state is open, or none",
    )?;
    let has_toast = shot.state == State::Leftover;
    let mut toasts: Vec<String> = Vec::new();
    toasts.extend(target.place.filter(|_| has_toast).map(|place| {
        let bytes = if place == PlaceId::Stick {
            256 * MIB
        } else {
            GIB
        };
        words::removed(bytes, &place.name())
    }));
    if shot.state == State::Plugged {
        let late = PlaceId::UsbSsd;
        toasts.push(words::connected(&late.name(), &late.model()));
        toasts.push(gettext("Show"));
    }
    check(
        shown.toasts == toasts,
        "the toast of the state is shown, or none",
    )?;

    if !(has_sidebar && (shot.width != Width::Narrow || is_sidebar_alone)) {
        return check(shown.sidebar.is_empty(), "the sidebar is away");
    }
    let is_listed = |place: PlaceId| shown.sidebar.contains(&place.name());
    let gone = target.place.filter(|_| {
        matches!(
            shot.state,
            State::Gone | State::FailedUnplugged | State::Grid(Grid::Failed)
        )
    });
    check(
        places
            .into_iter()
            .all(|place| is_listed(place) == (gone != Some(place))),
        "the sidebar lists the places of the computer",
    )?;
    check(
        shown
            .sidebar
            .contains(&words::results(results(shot.state, target))),
        "the sidebar counts the results of the history",
    )?;
    // Nothing is selected on a page that is of no place.
    let selected = target.place.filter(|_| gone.is_none());
    let highlighted: Vec<String> = if is_of_history(shot.state) {
        vec![history::title()]
    } else {
        selected.map(PlaceId::name).into_iter().collect()
    };
    check(
        shown.highlighted == highlighted,
        "the place of the shot or the history is selected in the sidebar, or nothing where it has none",
    )
}

/// Whether `shown` is the page of `place`, which cannot be tested.
fn page_of_untestable(place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    check(
        title_of_untestable(place).is_some_and(|title| has_text(&title)),
        "the page says why the place cannot be tested",
    )?;
    selected(shown, place)?;
    check(
        has_text(&place.name()),
        "the page has the name of the place",
    )
}

fn page_of_unplugged(place: PlaceId, shown: &Shown) -> Readiness {
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    let page = words::unplugged(&place.name(), &place.model());
    check(
        has_text(&page.title) && has_text(&page.description),
        "the page of the unplugged drive is shown, with its place and its model",
    )
}

/// Whether the window shows `place`, or only the sidebar with it.
fn page_of_window(place: PlaceId, shown: &Shown, is_sidebar_alone: bool) -> Readiness {
    selected(shown, place)?;
    check(
        is_sidebar_alone || shown.content.contains(&place.name()),
        "the page has the name of the place",
    )
}

/// Whether the page of `shot` is shown, or only the sidebar.
fn page_shown(shot: Shot, shown: &Shown, is_sidebar_alone: bool) -> Readiness {
    let unknown = "the capture knows what the state shows";
    let has_text = |text: &str| shown.content.iter().any(|label| label == text);
    let place = shot.target().place.ok_or(unknown);
    match shot.state {
        State::Loading => check(
            has_text(&gettext("Looking for Drives")),
            "“Looking for Drives” is shown",
        ),
        State::None => check(
            has_text(&words::none_testable().title),
            "the page of a computer without a drive to test is shown",
        ),
        State::Gone => page_of_unplugged(place?, shown),
        State::Untestable => page_of_untestable(place?, shown),
        State::Window => page_of_window(place?, shown, is_sidebar_alone),
        State::First
        | State::Ready
        | State::ReadyNew
        | State::ReadyOther
        | State::Warnings
        | State::Leftover
        | State::Preferences
        | State::Report
        | State::Shortcuts
        | State::About
        | State::BlocksStart
        | State::SustainedStart
        | State::SustainedLarge => page_of_place(shot.state, place?, shown),
        State::WritingFile | State::Running | State::Stopping | State::Closing => {
            page_of_test(shot.state, place?, shown)
        }
        State::BlocksRunning
        | State::BlocksFinished
        | State::SustainedRunning
        | State::SustainedDrop
        | State::SustainedSteady
        | State::SustainedStopped => page_with_graph(shot.state, place?, shown),
        State::Finished
        | State::Baseline
        | State::NoBaseline
        | State::NotFromDrive
        | State::Stopped
        | State::FailedUnplugged
        | State::FailedFull
        | State::FailedRead
        | State::FailedWrite
        | State::FailedStart
        | State::Plugged => page_of_answer(shot.state, place?, shown),
        State::ShareQuick | State::ShareText | State::ShareNoFio => {
            page_of_answer(State::Finished, place?, shown)?;
            dialog_of_share(shot.state, place?, &shown.dialog)
        }
        State::Grid(chosen) if chosen != Grid::History => grid::page_of_grid(chosen, place?, shown),
        // The history has a page of its own.
        State::HistoryEmpty
        | State::History
        | State::HistoryMany
        | State::HistorySearch
        | State::HistorySelect
        | State::HistoryDamaged
        | State::HistoryResult
        | State::CompareNothing
        | State::CompareSame
        | State::CompareMixed
        | State::CompareThree
        | State::CompareUnlike
        | State::CompareBlocks
        | State::CompareSustained
        | State::ShareBlocks
        | State::ShareSustained
        | State::Grid(_) => Err(unknown),
    }
}

/// What stands for the model of the drive of `place`: a folder tells none.
fn model(place: PlaceId) -> String {
    if place == PlaceId::Folder {
        words::folder(&Storage::Unknown)
    } else {
        place.model()
    }
}

/// Whether `place` is selected in the sidebar, which knows its drive.
fn selected(shown: &Shown, place: PlaceId) -> Readiness {
    check(
        shown
            .selected
            .as_ref()
            .is_some_and(|drive| drive.contains(&model(place))),
        "the place that is selected is on the drive of the shot",
    )
}

/// Whether `window` shows `shot`, whole and as it was asked for.
fn ready(shot: Shot, stage: &Stage, window: &Window) -> Readiness {
    check(
        stage.shown() == Some((shot.state, shot.target())),
        "the demo has put up the state on its place",
    )?;
    let (width, height) = shot.width.size();
    let has_size = |widget: &gtk::Widget| {
        widget.is_mapped() && widget.width() == width && widget.height() == height
    };
    check(
        has_size(window.upcast_ref())
            && AdwApplicationWindowExt::content(window)
                .as_ref()
                .is_some_and(has_size),
        "the window has the size of the shot",
    )?;
    check(
        adw::StyleManager::default().is_dark() == (shot.style == manifest::Style::Dark),
        "the window has the style of the shot",
    )?;
    shows(shot, &window.shown())
}

/// What the run waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Waiting {
    Poll(usize),
    Frame,
    Finished,
}

/// The run of the capture: what the [`Driver`] says, done with the window.
#[derive(Debug)]
pub(super) struct Runner {
    shots: Vec<Planned>,
    directory: PathBuf,
    driver: RefCell<Driver>,
    waiting: Cell<Waiting>,
    /// Whether every shot was saved.
    is_done: Cell<bool>,
    /// When it started, by the clock of the main loop.
    started: i64,
    stage: Weak<Stage>,
    app: glib::WeakRef<Application>,
    window: glib::WeakRef<Window>,
}

impl Runner {
    pub(super) fn start(
        capture: &Capture,
        stage: &Rc<Stage>,
        app: &Application,
        window: &Window,
    ) -> Rc<Self> {
        let mut shots = planned(capture.set);
        // The listing shows Podokes as it is installed: only a development build has the stripes.
        if matches!(capture.set, ShotSet::Store(_)) {
            window.remove_css_class("devel");
        }
        if capture.has_never_ready {
            shots.push(Planned::NeverReady);
        }
        let plans: Vec<ShotPlan> = shots.iter().map(|shot| shot.plan()).collect();
        let count = u32::try_from(shots.len()).unwrap_or(u32::MAX);
        let deadline = DEADLINE_PER_SHOT.saturating_mul(count).max(MIN_DEADLINE);
        let runner = Rc::new(Self {
            shots,
            directory: capture.directory.clone(),
            driver: RefCell::new(Driver::new(plans, deadline)),
            waiting: Cell::new(Waiting::Finished),
            is_done: Cell::default(),
            started: glib::monotonic_time(),
            stage: Rc::downgrade(stage),
            app: app.downgrade(),
            window: window.downgrade(),
        });
        window.hold_spinner();
        runner.feed(Input::Start);
        let polling = Rc::clone(&runner);
        glib::timeout_add_local(POLL_INTERVAL, move || polling.on_time());
        let drawing = Rc::clone(&runner);
        window.add_tick_callback(move |_, _| drawing.on_frame());
        runner
    }

    /// Whether every shot was saved.
    pub(super) fn is_done(&self) -> bool {
        self.is_done.get()
    }

    fn elapsed(&self) -> Duration {
        let micros = glib::monotonic_time().saturating_sub(self.started);
        Duration::from_micros(u64::try_from(micros).unwrap_or_default())
    }

    fn on_time(&self) -> glib::ControlFlow {
        match self.waiting.get() {
            Waiting::Poll(index) => self.poll(index),
            Waiting::Frame => self.feed(Input::Idle),
            Waiting::Finished => return glib::ControlFlow::Break,
        }
        glib::ControlFlow::Continue
    }

    fn on_frame(&self) -> glib::ControlFlow {
        match self.waiting.get() {
            Waiting::Frame => self.feed(Input::Frame),
            Waiting::Poll(_) => {}
            Waiting::Finished => return glib::ControlFlow::Break,
        }
        glib::ControlFlow::Continue
    }

    /// The demo, while there is a window.
    fn demo(&self) -> Option<(Rc<Stage>, Application, Window)> {
        Some((
            self.stage.upgrade()?,
            self.app.upgrade()?,
            self.window.upgrade()?,
        ))
    }

    fn poll(&self, index: usize) {
        let Some((stage, _, window)) = self.demo() else {
            self.waiting.set(Waiting::Finished);
            return;
        };
        let planned = self.shots[index];
        let readiness = match planned.shot() {
            Some(shot) => ready(shot, &stage, &window).and_then(|()| {
                check(
                    !planned.is_of_graph() || window.show_graph(),
                    "the graph of the test is whole",
                )
            }),
            None => Err(NEVER_READY_CONDITION),
        };
        self.feed(Input::Polled(readiness));
    }

    /// Tells the driver `input` and does what it answers.
    fn feed(&self, input: Input) {
        let Some((stage, app, window)) = self.demo() else {
            self.waiting.set(Waiting::Finished);
            return;
        };
        let mut input = input;
        loop {
            let action = self.driver.borrow_mut().step(input, self.elapsed());
            match action {
                Action::SetUp(index) => {
                    if let Some(shot) = self.shots[index].shot() {
                        stage.put_up_shot(shot);
                    }
                    self.waiting.set(Waiting::Poll(index));
                }
                Action::Poll(index) => self.waiting.set(Waiting::Poll(index)),
                Action::WaitFrame => self.waiting.set(Waiting::Frame),
                Action::Capture(index) => {
                    let name = self.shots[index].plan().name;
                    match save(&window, &self.directory, &name) {
                        Ok(true) => {
                            tracing::info!("Capture: saved {name}");
                            input = Input::Captured;
                            continue;
                        }
                        Ok(false) => {
                            input = Input::Polled(Err(BLANK_CONDITION));
                            continue;
                        }
                        Err(error) => self.end(&app, &Err(format!("shot {name}: {error}"))),
                    }
                }
                Action::Done => self.end(&app, &Ok(())),
                Action::Fail { shot, condition } => self.end(
                    &app,
                    &Err(format!("shot {shot} was never ready: not met: {condition}")),
                ),
            }
            break;
        }
    }

    fn end(&self, app: &Application, result: &Result<(), String>) {
        self.waiting.set(Waiting::Finished);
        self.is_done.set(result.is_ok());
        match result {
            Ok(()) => tracing::info!("Capture: done"),
            Err(error) => tracing::error!("Capture: {error}"),
        }
        app.forget_places();
        app.quit();
    }
}

/// The radius of the corners of a window of libadwaita. The compositor of the capture shows the window without
/// them.
const CORNER_RADIUS: f32 = 15.0;
/// What is left free around the window, for its shadow.
const MARGIN: f32 = 32.0;
/// The shadow of a window of libadwaita, the outermost first: opacity, spread and blur.
const SHADOW: [(f32, f32, f32); 3] = [(0.15, 5.0, 14.0), (0.10, 2.0, 5.0), (0.05, 1.0, 0.0)];

/// Saves `window` as `<directory>/<name>.png`. Gives whether there was something on it: in its first frames a
/// window can have its background alone.
pub(super) fn save(window: &Window, directory: &Path, name: &str) -> Result<bool, String> {
    let scale = window.scale_factor();
    if scale != 1 {
        return Err(format!("the scale of the window is {scale}, not 1"));
    }
    let texture = render(window)?;
    if is_blank(&texture) {
        return Ok(false);
    }
    texture
        .save_to_png(directory.join(format!("{name}.png")))
        .map(|()| true)
        .map_err(|error| error.to_string())
}

/// Whether the inside of the window in `texture` has one colour.
fn is_blank(texture: &gdk::Texture) -> bool {
    let (Ok(width), Ok(height)) = (
        usize::try_from(texture.width()),
        usize::try_from(texture.height()),
    ) else {
        return false;
    };
    let stride = width * 4;
    let mut pixels = vec![0; stride * height];
    texture.download(&mut pixels, stride);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the margin and the radius are small positive constants"
    )]
    let inset = (MARGIN + CORNER_RADIUS) as usize;
    if width <= 2 * inset || height <= 2 * inset {
        return false;
    }
    let mut inside = (inset..height - inset).flat_map(|row| {
        pixels[row * stride + inset * 4..row * stride + (width - inset) * 4]
            .as_chunks::<4>()
            .0
    });
    let first = inside.next();
    inside.all(|pixel| Some(pixel) == first)
}

/// Draws `window` as it is now, with its corners and its shadow, on a transparent margin.
fn render(window: &Window) -> Result<gdk::Texture, String> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a window is a few thousand pixels at most, which an f32 holds exactly"
    )]
    let (width, height) = (window.width() as f32, window.height() as f32);
    let frame = gsk::RoundedRect::from_rect(
        graphene::Rect::new(MARGIN, MARGIN, width, height),
        CORNER_RADIUS,
    );
    let snapshot = gtk::Snapshot::new();
    for (opacity, spread, blur) in SHADOW {
        let colour = gdk::RGBA::new(0.0, 0.0, 0.0, opacity);
        snapshot.append_outset_shadow(&frame, &colour, 0.0, 0.0, spread, blur);
    }
    snapshot.push_rounded_clip(&frame);
    snapshot.save();
    snapshot.translate(&graphene::Point::new(MARGIN, MARGIN));
    gtk::WidgetPaintable::new(Some(window)).snapshot(
        &snapshot,
        f64::from(width),
        f64::from(height),
    );
    snapshot.restore();
    snapshot.pop();
    let node = snapshot.to_node().ok_or("the window drew nothing")?;
    let renderer = window.renderer().ok_or("the window has no renderer")?;
    let viewport = graphene::Rect::new(0.0, 0.0, width + 2.0 * MARGIN, height + 2.0 * MARGIN);
    Ok(renderer.render_texture(node, Some(&viewport)))
}

#[cfg(test)]
mod tests;
