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

//! What Podokes knows about the computer, read without privileges: the places a test can run in, the
//! drives behind them, their links and counters, the power source and the processor load.
//!
//! Every read goes through a [`Root`], the directory that stands for `/`, so that a recorded tree
//! ([`recording`]) is as good as a live one. Every item is a [`Reading`]: a value, or no value with
//! the [`Reason`]. Serial numbers are [`Private`]. The crate starts no process, writes nothing (but the
//! temporary trees of the `test-util` feature, for tests), and depends on neither GLib nor GTK
//! (docs/architecture.md, "The `machine` crate").

mod block;
pub mod capture;
pub mod compare;
pub mod counters;
mod drive_id;
pub mod drives;
pub mod identity;
pub mod inventory;
pub mod links;
pub mod load;
mod mountinfo;
pub mod places;
pub mod power;
mod private;
mod reading;
pub mod recording;
pub mod redact;
mod root;
mod snapshot;
pub mod synthetic;
#[cfg(feature = "test-util")]
pub mod test_util;
mod udev;
pub mod validate;

#[cfg(feature = "test-util")]
pub use crate::root::Fakes;
pub use crate::{
    block::{DeviceNumber, ParseDeviceNumberError},
    private::Private,
    reading::{Reading, Reason},
    root::{Bound, Failure, Outcome, Root, Space},
    snapshot::Snapshot,
    udev::DATA as UDEV_DATA,
};
