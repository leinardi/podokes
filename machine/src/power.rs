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
// From machine/src/power.rs of Cautes at f5f54ab, adapted.

//! Whether the computer runs on mains power or on its battery (`/sys/class/power_supply`).

use serde::Serialize;

use crate::{
    reading::{Reading, Reason, read_string},
    root::Root,
};

const SUPPLIES: &str = "/sys/class/power_supply";

/// What the computer runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerSource {
    /// Mains power, also through USB. A computer without a battery is on it.
    Mains,
    /// Its battery.
    Battery,
}

/// What the computer runs on. The battery of a mouse or a headset is not the computer's.
#[must_use]
pub fn read(root: &Root) -> Reading<PowerSource> {
    let names = match root.read_dir(SUPPLIES) {
        Ok(names) => names,
        Err(failure) => return Reading::NoValue(failure.into()),
    };
    let mut batteries = Vec::new();
    // Why something that could decide has no value.
    let mut unknown = None;
    for name in names {
        let attribute = |file: &str| read_string(root, &format!("{SUPPLIES}/{name}/{file}"));
        if attribute("scope")
            .value()
            .is_some_and(|scope| scope == "Device")
        {
            continue;
        }
        match attribute("type") {
            Reading::Value(kind) if kind == "Battery" => batteries.push(attribute("status")),
            // What a backup supply feeds is on mains as far as this computer can tell.
            Reading::Value(kind) if kind == "UPS" => {}
            Reading::Value(_) => match attribute("online") {
                // 2 is a supply whose voltage can be chosen, as some USB-C chargers are.
                Reading::Value(online) if matches!(online.as_str(), "1" | "2") => {
                    return Reading::Value(PowerSource::Mains);
                }
                Reading::Value(_) => {}
                Reading::NoValue(reason) => unknown = Some(reason),
            },
            Reading::NoValue(reason) => unknown = Some(reason),
        }
    }
    // No mains supply is known to be connected: the batteries decide.
    let mut is_charged = false;
    for status in &batteries {
        match status {
            Reading::Value(status) => match status.as_str() {
                "Discharging" => return Reading::Value(PowerSource::Battery),
                "Charging" | "Full" | "Not charging" => is_charged = true,
                _ => unknown = Some(Reason::NoValueNow),
            },
            Reading::NoValue(reason) => unknown = Some(*reason),
        }
    }
    match unknown {
        Some(reason) if !is_charged => Reading::NoValue(reason),
        Some(_) | None => Reading::Value(PowerSource::Mains),
    }
}
