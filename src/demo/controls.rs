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

// From src/demo/controls.rs of Cautes at f5f54ab, adapted.

//! The review controls of the demo (ui.md, "Review controls"): properties that the "Demo" section of the
//! primary menu changes through actions, and that [`super::stage`] follows.

use gettextrs::gettext;
use gtk::{gio, glib, prelude::*};

use super::{
    Args,
    hardware::{Computer, PlaceId, Usb},
    scene::{State, Target},
};
use crate::i18n::gettext_f;

/// The name of the computer without a place that can be tested, among those of the places.
const NO_PLACE: &str = "none";
/// How much faster than real the time of a run can go.
const SPEEDS: [u32; 3] = [1, 10, 60];

mod imp {
    use std::cell::{Cell, RefCell};

    use adw::subclass::prelude::*;
    use gtk::{glib, prelude::*};

    #[derive(Debug, glib::Properties)]
    #[properties(wrapper_type = super::Controls)]
    pub struct Controls {
        /// The place, or "none".
        #[property(get, set)]
        place: RefCell<String>,
        #[property(get, set)]
        state: RefCell<String>,
        /// "light" or "dark".
        #[property(get, set)]
        style: RefCell<String>,
        #[property(get, set)]
        narrow: Cell<bool>,
        #[property(get, set)]
        right_to_left: Cell<bool>,
        #[property(get, set)]
        large_text: Cell<bool>,
        #[property(get, set)]
        plugged_c: Cell<bool>,
        #[property(get, set)]
        plugged_d: Cell<bool>,
        #[property(get, set)]
        plugged_e: Cell<bool>,
        #[property(get, set)]
        plugged_g: Cell<bool>,
        #[property(get, set)]
        needs_restart: Cell<bool>,
        /// Whether other programs use the drive.
        #[property(get, set)]
        shared: Cell<bool>,
        /// Whether other programs keep the processor busy.
        #[property(get, set)]
        processor: Cell<bool>,
        /// Whether the laptop runs on its battery.
        #[property(get, set)]
        battery: Cell<bool>,
        /// Whether memory answers small reads.
        #[property(get, set)]
        memory: Cell<bool>,
        /// Whether the program that measures is missing.
        #[property(get, set)]
        start_fails: Cell<bool>,
        /// Whether the user has the window before them.
        #[property(get, set)]
        front: Cell<bool>,
        #[property(get, set)]
        speed: Cell<u32>,
    }

    impl Default for Controls {
        fn default() -> Self {
            Self {
                place: RefCell::default(),
                state: RefCell::default(),
                style: RefCell::new("light".to_owned()),
                narrow: Cell::default(),
                right_to_left: Cell::default(),
                large_text: Cell::default(),
                plugged_c: Cell::new(true),
                plugged_d: Cell::new(true),
                plugged_e: Cell::new(true),
                plugged_g: Cell::new(true),
                needs_restart: Cell::default(),
                shared: Cell::default(),
                processor: Cell::default(),
                battery: Cell::default(),
                memory: Cell::default(),
                start_fails: Cell::default(),
                front: Cell::new(true),
                speed: Cell::new(1),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Controls {
        const NAME: &'static str = "PodokesDemoControls";
        type Type = super::Controls;
    }

    #[glib::derived_properties]
    impl ObjectImpl for Controls {}
}

glib::wrapper! {
    /// The review controls.
    pub struct Controls(ObjectSubclass<imp::Controls>);
}

/// The property that says whether `usb` is plugged in.
pub(super) const fn plugged(usb: Usb) -> &'static str {
    match usb {
        Usb::Ssd => "plugged-c",
        Usb::Stick => "plugged-d",
        Usb::HardDisk => "plugged-e",
        Usb::Card => "plugged-g",
    }
}

/// The properties that are switches, with the ones of the USB drives.
const SWITCHES: [&str; 14] = [
    "narrow",
    "right-to-left",
    "large-text",
    "plugged-c",
    "plugged-d",
    "plugged-e",
    "plugged-g",
    "needs-restart",
    "shared",
    "processor",
    "battery",
    "memory",
    "start-fails",
    "front",
];
/// The properties with several values.
const CHOICES: [&str; 4] = ["place", "state", "style", "speed"];

impl Controls {
    pub(super) fn new(args: Args) -> Self {
        let controls: Self = glib::Object::builder()
            .property("state", args.state().id())
            .build();
        controls.set_target(args.target);
        controls
    }

    /// What is selected under "Drive".
    pub(super) fn target(&self) -> Target {
        PlaceId::from_id(&self.place())
            .map_or_else(|| Target::computer(Computer::None), Target::place)
    }

    pub(super) fn set_target(&self, target: Target) {
        self.set_place(target.place.map_or(NO_PLACE, PlaceId::id));
    }

    pub(super) fn state_value(&self) -> State {
        State::from_id(&self.state()).unwrap_or_default()
    }

    /// The actions `demo-<property>` of the application.
    pub(super) fn actions(&self) -> Vec<gio::PropertyAction> {
        SWITCHES
            .iter()
            .chain(&CHOICES)
            .map(|property| gio::PropertyAction::new(&format!("demo-{property}"), self, property))
            .collect()
    }
}

/// The failures that end the running test, by the target of the action `demo-fail`.
pub(super) const FAILURES: [&str; 5] = [
    "unplugged",
    "full",
    "read-only",
    "read-error",
    "write-error",
];

fn failure(id: &str) -> String {
    match id {
        "unplugged" => gettext("Unplug the Drive"),
        "full" => gettext("Drive Becomes Full"),
        "read-only" => gettext("Drive Becomes Read-Only"),
        "read-error" => gettext("Read Error"),
        _ => gettext("Write Error"),
    }
}

/// The item of `place` under "Drive".
fn place_title(place: PlaceId) -> String {
    match place {
        PlaceId::Home => gettext("A · Fast internal SSD, encrypted home"),
        PlaceId::Steam => gettext("A · Same SSD, “Steam”"),
        PlaceId::SataSsd => gettext("B · Internal SATA SSD"),
        PlaceId::UsbSsd => gettext("C · External USB SSD, Btrfs"),
        PlaceId::Stick => gettext("D · Slow USB stick"),
        PlaceId::HardDisk => gettext("E · External hard disk"),
        PlaceId::FPool => gettext("F · ZFS pool, cannot be verified"),
        PlaceId::FShare => gettext("F · Network share"),
        PlaceId::GFull => gettext("G · Full drive"),
        PlaceId::GReadOnly => gettext("G · Read-only drive"),
        PlaceId::GNotMounted => gettext("G · Drive that is not mounted"),
        PlaceId::GNoAccess => gettext("G · Drive without access"),
        PlaceId::Folder => gettext("Another folder, reached indirectly"),
        PlaceId::Laptop => gettext("H · Laptop, nothing plugged in"),
        // It is no item: its state puts it up.
        PlaceId::Scratch => place.name(),
    }
}

/// The section "Demo" of the primary menu.
pub(super) fn menu() -> gio::Menu {
    let choices = |action: &str, items: Vec<(String, glib::Variant)>| {
        let menu = gio::Menu::new();
        for (label, target) in items {
            let item = gio::MenuItem::new(Some(&label), None);
            item.set_action_and_target_value(Some(action), Some(&target));
            menu.append_item(&item);
        }
        menu
    };
    let switches = |items: Vec<(String, &str)>| {
        let menu = gio::Menu::new();
        for (label, action) in items {
            menu.append(Some(&label), Some(&format!("app.demo-{action}")));
        }
        menu
    };
    let mut places: Vec<_> = PlaceId::ALL
        .into_iter()
        .map(|place| (place_title(place), place.id().to_variant()))
        .collect();
    places.push((
        gettext("No drive that can be tested"),
        NO_PLACE.to_variant(),
    ));
    let states = State::ALL
        .into_iter()
        .map(|state| (state.title(), state.id().to_variant()))
        .collect();
    let speeds = SPEEDS
        .into_iter()
        .map(|speed| {
            let label = gettext_f("{speed}×", &[("speed", &speed.to_string())]);
            (label, speed.to_variant())
        })
        .collect();
    let window = switches(vec![
        (gettext("Narrow Window"), "narrow"),
        (gettext("Right-to-Left"), "right-to-left"),
        (gettext("Large Text"), "large-text"),
        (gettext("Window in Front"), "front"),
        (gettext("Close the Window"), "close-window"),
    ]);
    window.prepend_submenu(
        Some(&gettext("Style")),
        &choices(
            "app.demo-style",
            vec![
                (gettext("Light"), "light".to_variant()),
                (gettext("Dark"), "dark".to_variant()),
            ],
        ),
    );
    let simulation = switches(vec![(gettext("Start Podokes Again"), "start-again")]);
    simulation.prepend_submenu(Some(&gettext("Speed")), &choices("app.demo-speed", speeds));

    let failures = choices(
        "app.demo-fail",
        FAILURES
            .into_iter()
            .map(|id| (failure(id), id.to_variant()))
            .collect(),
    );
    failures.prepend(
        Some(&gettext("Starting Fails")),
        Some("app.demo-start-fails"),
    );

    let demo = gio::Menu::new();
    for (label, submenu) in [
        (gettext("Drive"), choices("app.demo-place", places)),
        (gettext("Show"), choices("app.demo-state", states)),
        (gettext("Window and Desktop"), window),
        (
            gettext("Plugged In"),
            switches(vec![
                (gettext("C · Extreme SSD"), "plugged-c"),
                (gettext("D · DataTraveler 2.0"), "plugged-d"),
                (gettext("E · My Passport 0748"), "plugged-e"),
                (gettext("G · SD card, read-only"), "plugged-g"),
                (gettext("New Drives Need a Restart"), "needs-restart"),
            ]),
        ),
        (
            gettext("Before and During a Test"),
            switches(vec![
                (gettext("Other Programs Use the Drive"), "shared"),
                (gettext("Other Programs Load the Processor"), "processor"),
                (gettext("On Battery (Laptop H Only)"), "battery"),
                (gettext("Memory Answers Small Reads"), "memory"),
            ]),
        ),
        (gettext("Failures"), failures),
        (gettext("Simulation"), simulation),
    ] {
        demo.append_submenu(Some(&label), &submenu);
    }
    demo
}
