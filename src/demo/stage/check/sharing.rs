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

//! The check of what is shared, on the real window (ui.md, "Share dialog" and "Result card").

use std::{fs, time::Duration};

use adw::prelude::*;
use bench::{file::RunId, state::Direction, test::Kind};
use gtk::{gdk, gio, glib};

use super::{
    Demo, check, frames,
    history::{open, spawn},
    results::{dialog_action, find, is_closed, says_in_dialog, show},
    until, window_action,
};
use crate::{
    cli,
    demo::{capture::manifest::On, hardware::PlaceId, scene::State},
    settings::IMAGE_STYLE,
    share::{
        Evidence,
        card::{Body, Card, Cell},
        csv::csv,
        json::json,
        text::text,
    },
    window::{Format, ImageStyle, Part, ShareDialog},
    words::share as words,
};

pub(super) fn results_are_shared(demo: &Demo) {
    open(demo);
    nothing_on_a_card_touches(demo);
    the_dialog_is_as_high_as_its_part(demo);
    what_is_shown_is_copied_and_saved(demo);
    the_note_goes_with_its_switch(demo);
    the_style_of_the_image_is_kept(demo);
    nothing_is_saved_while_a_test_runs(demo);
    the_shortcut_shares_what_is_shown(demo);
}

/// Opens "Share Result" for the result `id`.
fn share(demo: &Demo, id: &RunId) -> ShareDialog {
    let (window, shared) = (demo.window.clone(), id.clone());
    spawn(demo, |_| async move { window.share(shared).await });
    wait_for_share(demo)
}

fn wait_for_share(demo: &Demo) -> ShareDialog {
    until("the dialog", || {
        check(demo.window.share_dialog().is_some(), "it is open")?;
        says_in_dialog(demo, "Share Result")
    });
    demo.window.share_dialog().expect("the dialog")
}

fn close(demo: &Demo) {
    demo.window.drop_result();
    until("no dialog", || is_closed(&demo.window));
}

/// The newest result of each kind.
fn one_of_each(demo: &Demo) -> [RunId; 3] {
    [
        find(demo, |kind, place, note| {
            matches!(kind, Kind::Quick(_)) && place == "Home" && note == "New drive"
        }),
        find(demo, |kind, _, note| {
            kind == Kind::BlockSizes && note == "New drive"
        }),
        find(demo, |kind, place, _| {
            matches!(kind, Kind::SustainedWrite(_)) && place == "KINGSTON"
        }),
    ]
}

/// `text`, a third longer, as a translation can be.
fn longer(text: &str) -> String {
    let more = text.chars().count().div_ceil(3);
    let more: String = "translation ".chars().cycle().take(more).collect();
    format!("{text} {more}")
}

fn nothing_on_a_card_touches(demo: &Demo) {
    let every = [
        Evidence::Verified,
        Evidence::FromMemory,
        Evidence::NoDrive,
        Evidence::NoCounters,
        Evidence::NotChecked,
    ];
    let note = "A note beside the date that goes on and on, for as long as it can be ".repeat(7);
    for id in one_of_each(demo) {
        let dialog = share(demo, &id);
        let shared = dialog.shared().expect("what it shares");
        let look = |card: &Card, what: &str| {
            for is_mirrored in [false, true] {
                let touching = dialog.card().touching(card, is_mirrored);
                assert!(touching.is_empty(), "{what}, {is_mirrored}: {touching:?}");
            }
        };
        let plain = Card::of(shared, None);
        look(&plain, "a card");
        assert!(!dialog.card().is_cut(&plain), "all of it is there");
        for evidence in every {
            let mut card = plain.clone();
            card.trust = evidence;
            card.evidence = longer(&words::evidence(evidence, shared.test.kind));
            look(&card, "a long line of trust");
            assert!(!dialog.card().is_cut(&card), "{}", card.evidence);
        }
        // The most that is below a value.
        let mut card = plain.clone();
        if let Body::Table { rows, .. } = &mut card.body {
            for row in rows {
                row.writing.below = "4 of 5 repeats · Normal files 12,345 (3 of 5)".to_owned();
            }
        }
        look(&card, "fewer repeats");
        assert!(!dialog.card().is_cut(&card), "fewer repeats");
        // Everything is long, and what does not fit loses its end.
        let mut card = Card::of(shared, Some(&note));
        for text in [
            &mut card.kind,
            &mut card.drive,
            &mut card.place,
            &mut card.evidence,
            &mut card.version,
            &mut card.measured_with,
        ] {
            *text = longer(&longer(&longer(text)));
        }
        match &mut card.body {
            Body::Table { rows, .. } => {
                for row in rows {
                    row.name = longer(&longer(&row.name));
                    row.writing.below =
                        "Not from the drive · Normal files: not from the drive".to_owned();
                    row.reading = Cell {
                        speed: "—".to_owned(),
                        ..Cell::default()
                    };
                }
            }
            Body::Curve {
                sentence, caption, ..
            } => {
                *sentence = longer(&longer(sentence));
                *caption = longer(&longer(caption));
            }
        }
        look(&card, "long texts");
        assert!(dialog.card().is_cut(&card), "the note does not fit");
        // The control: twice the rows do not fit.
        if let Body::Table { rows, .. } = &mut card.body {
            rows.extend(rows.clone());
            assert_ne!(dialog.card().touching(&card, false), Vec::<String>::new());
        }
        close(demo);
    }
}

/// The text is not as high as the image, and leaves no room below it.
fn the_dialog_is_as_high_as_its_part(demo: &Demo) {
    let [quick, ..] = one_of_each(demo);
    let dialog = share(demo, &quick);
    let height = || {
        frames(demo, Duration::from_millis(400), || {});
        dialog.child().expect("its content").height()
    };
    let image = height();
    dialog.open_part(Part::Files);
    let files = height();
    dialog.open_part(Part::Text);
    let text = height();
    dialog.open_part(Part::Image);
    assert!(files < text && text < image, "{files}, {text}, {image}");
    assert_eq!(height(), image);
    let width = dialog.child().expect("its content").width();
    assert_eq!(width, 620);
    close(demo);
}

/// The text on the clipboard.
fn clipboard(demo: &Demo) -> gdk::Clipboard {
    demo.window.clipboard()
}

fn what_is_shown_is_copied_and_saved(demo: &Demo) {
    let folder = tempfile::tempdir().expect("a folder");
    for id in one_of_each(demo) {
        let dialog = share(demo, &id);
        let shared = dialog.shared().expect("what it shares").clone();
        assert_eq!(dialog.text(), text(&shared, None));
        // The command line prints the same.
        let of_command = |has_note| {
            let paths = demo.stage.session.paths();
            cli::printed(&demo.stage.root(), &paths, &id, has_note)
        };
        let [printed, printed_json, printed_csv] = of_command(false);
        assert_eq!(printed, format!("{}\n", dialog.text()));
        dialog.include_note(true);
        assert_eq!(of_command(true)[0], format!("{}\n", dialog.text()));
        dialog.include_note(false);
        WidgetExt::activate_action(&dialog, "share.copy-text", None).expect("the action");
        until("the text on the clipboard", || {
            says_in_dialog(demo, "Text copied")?;
            let content = clipboard(demo).content().expect("it is ours");
            let value = content.value(glib::Type::STRING).expect("a text");
            check(
                value.get::<String>().ok() == Some(text(&shared, None)),
                "it is what is shown",
            )
        });
        for style in [ImageStyle::Light, ImageStyle::Dark] {
            dialog.show_style(style);
            WidgetExt::activate_action(&dialog, "share.copy-image", None).expect("the action");
            let content = clipboard(demo).content().expect("it is ours");
            let value = content
                .value(gdk::Texture::static_type())
                .expect("an image");
            let copied = value.get::<gdk::Texture>().expect("a texture");
            assert_eq!((copied.width(), copied.height()), (800, 450));
        }
        for (format, name) in [
            (Format::Png, "image.png"),
            (Format::Json, "result.json"),
            (Format::Csv, "result.csv"),
        ] {
            let path = folder.path().join(name);
            let (saving, to) = (dialog.clone(), path.clone());
            spawn(demo, |_| async move { saving.save_to(to, format).await });
            until("the toast", || {
                says_in_dialog(demo, &format!("Saved as {name}"))
            });
            let written = fs::read(&path).expect("the file");
            match format {
                Format::Png => {
                    let image = gdk::Texture::from_bytes(&glib::Bytes::from_owned(written));
                    let image = image.expect("an image");
                    assert_eq!((image.width(), image.height()), (800, 450));
                }
                Format::Json => {
                    assert_eq!(written, json(&shared, None).into_bytes());
                    assert_eq!(written, printed_json.as_bytes());
                }
                Format::Csv => {
                    assert_eq!(written, csv(&shared, None).into_bytes());
                    assert_eq!(written, printed_csv.as_bytes());
                }
            }
        }
        let nowhere = folder.path().join("no such folder/lost.json");
        let saving = dialog.clone();
        spawn(demo, |_| async move {
            saving.save_to(nowhere, Format::Json).await;
        });
        until("the toast of a failure", || {
            says_in_dialog(demo, "lost.json could not be saved")
        });
        close(demo);
    }
}

fn the_note_goes_with_its_switch(demo: &Demo) {
    let [quick, _, write] = one_of_each(demo);
    let dialog = share(demo, &quick);
    let has = |text: &str| dialog.text().contains(text);
    let on_card = |text: &str| {
        let texts = demo.window.shown().dialog;
        texts
            .iter()
            .any(|label| label.ends_with(&format!(" · “{text}”")))
    };
    assert!(!has("New drive") && !on_card("New drive"));
    says_in_dialog(demo, "The note stays out, unless you include it.").expect("it says so");
    dialog.include_note(true);
    assert!(has("New drive") && on_card("New drive"));
    says_in_dialog(demo, "The note is shared as you wrote it.").expect("it says so");
    // A note that is changed meanwhile is the one that is shared.
    let id = quick.clone();
    spawn(demo, |app| async move {
        app.save_note(id, "Another cable".to_owned())
            .await
            .expect("the note");
    });
    until("the new note", || {
        check(
            has("Another cable") && on_card("Another cable"),
            "it is there",
        )
    });
    dialog.include_note(false);
    assert!(!has("Another cable") && !on_card("Another cable"));
    close(demo);
    // The other parts look for the old note.
    let id = quick.clone();
    spawn(demo, |app| async move {
        app.save_note(id, "New drive".to_owned())
            .await
            .expect("the note");
    });
    until("the old note", || {
        let beside = demo.app.beside(&quick).expect("it is there");
        check(beside.note == "New drive", "it is there again")
    });
    share(demo, &write);
    says_in_dialog(demo, "This result has no note").expect("it says so");
    close(demo);
}

fn the_style_of_the_image_is_kept(demo: &Demo) {
    let [quick, ..] = one_of_each(demo);
    let settings: &gio::Settings = demo.app.settings();
    let style = adw::StyleManager::default();
    let dialog = share(demo, &quick);
    assert_eq!(dialog.style(), ImageStyle::Light);
    style.set_color_scheme(adw::ColorScheme::ForceDark);
    assert_eq!(dialog.style(), ImageStyle::Dark, "it is that of the window");
    assert_eq!(settings.string(IMAGE_STYLE), "window");
    dialog.press_style(ImageStyle::Light);
    close(demo);
    let dialog = share(demo, &quick);
    assert_eq!(dialog.style(), ImageStyle::Light, "it was chosen");
    style.set_color_scheme(adw::ColorScheme::ForceLight);
    dialog.press_style(ImageStyle::Dark);
    assert_eq!(settings.string(IMAGE_STYLE), "dark");
    assert_eq!(dialog.style(), ImageStyle::Dark);
    settings.reset(IMAGE_STYLE);
    close(demo);
}

/// Files are saved only while no test runs: the file can be on the drive that is measured.
fn nothing_is_saved_while_a_test_runs(demo: &Demo) {
    let on = On::Place(PlaceId::Stick);
    demo.act("place", Some(PlaceId::Stick.id()));
    demo.act("state", Some(State::Running.id()));
    demo.wait_for_run(State::Running, PlaceId::Stick);
    let [quick, ..] = one_of_each(demo);
    let dialog = share(demo, &quick);
    let why = Some("Not while a test runs".to_owned());
    until("a dialog that saves nothing", || {
        check(
            dialog
                .saves()
                .iter()
                .all(|save| *save == (false, why.clone())),
            "its buttons say why",
        )
    });
    // What is copied is on no drive.
    WidgetExt::activate_action(&dialog, "share.copy-text", None).expect("the action");
    until("the copy", || says_in_dialog(demo, "Text copied"));
    demo.stage.controls.set_speed(60);
    until("the test that ends", || {
        check(!demo.app.is_testing(), "the application tests no more")?;
        check(
            dialog.saves().iter().all(|save| *save == (true, None)),
            "the dialog saves again",
        )
    });
    demo.stage.controls.set_speed(1);
    close(demo);
    demo.act("state", Some(State::Ready.id()));
    demo.wait_for_wide(State::Ready, on);
}

fn the_shortcut_shares_what_is_shown(demo: &Demo) {
    let opens_nothing = || {
        window_action(demo, "win.share", None);
        frames(demo, Duration::from_millis(300), || {});
        assert!(demo.window.share_dialog().is_none());
    };
    // On the page of a place there is no result.
    opens_nothing();
    let on = On::Place(PlaceId::Home);
    demo.act("place", Some(PlaceId::Home.id()));
    demo.act("state", Some(State::Finished.id()));
    demo.wait_for_wide(State::Finished, on);
    window_action(demo, "win.share", None);
    let shared = wait_for_share(demo).shared().expect("the result").clone();
    assert!(matches!(shared.test.kind, Kind::Quick(_)));
    close(demo);
    // One that did not start has nothing to share.
    demo.act("state", Some(State::FailedStart.id()));
    demo.wait_for_wide(State::FailedStart, on);
    opens_nothing();

    open(demo);
    opens_nothing();
    let [_, blocks, _] = one_of_each(demo);
    show(demo, &blocks);
    window_action(demo, "win.share", None);
    let dialog = wait_for_share(demo);
    let shared = dialog.shared().expect("the result");
    assert_eq!(shared.test.kind, Kind::BlockSizes);
    assert!(
        shared
            .results()
            .iter()
            .any(|value| value.id.direction == Direction::Writing)
    );
    // It is over the result, which is there again when it closes.
    dialog.force_close();
    until("the result below", || {
        let result = demo.window.open_result().map(Cast::upcast::<adw::Dialog>);
        check(
            result.is_some() && demo.window.visible_dialog() == result,
            "its dialog is on top",
        )
    });
    // Nor is it lost that a note is still typed.
    let result = demo.window.open_result().expect("the result");
    result.type_note("Typed just now");
    dialog_action(demo, "result.share");
    let dialog = wait_for_share(demo);
    dialog.include_note(true);
    until("the note", || {
        dialog.include_note(true);
        check(dialog.text().contains("Typed just now"), "it is shared")
    });
    close(demo);
}
