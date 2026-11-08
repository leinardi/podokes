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

//! The monitors of GIO that say when a drive or a mount comes or goes: the one of the desktop, which knows
//! the drives, and the one of the kernel's mount table. They only say that something changed; the worker
//! of the places finds out what.

use std::rc::Rc;

use gtk::{gio, glib, prelude::*};

/// Calls a function at every change, until it is dropped.
#[derive(Debug)]
pub(crate) struct MountWatch {
    volumes: gio::VolumeMonitor,
    mounts: gio_unix::MountMonitor,
    on_volumes: Vec<glib::SignalHandlerId>,
    on_mounts: Option<glib::SignalHandlerId>,
}

impl MountWatch {
    pub(crate) fn new(changed: impl Fn() + 'static) -> Self {
        let changed = Rc::new(changed);
        let volumes = gio::VolumeMonitor::get();
        let mounts = gio_unix::MountMonitor::get();
        let on_volumes = [
            "drive-connected",
            "drive-disconnected",
            "drive-changed",
            "volume-added",
            "volume-removed",
            "mount-added",
            "mount-removed",
            "mount-changed",
        ]
        .into_iter()
        .map(|signal| {
            let changed = Rc::clone(&changed);
            volumes.connect_local(signal, false, move |_| {
                changed();
                None
            })
        })
        .collect();
        let on_mounts = mounts.connect_mounts_changed(move |_| changed());
        Self {
            volumes,
            mounts,
            on_volumes,
            on_mounts: Some(on_mounts),
        }
    }
}

impl Drop for MountWatch {
    fn drop(&mut self) {
        for handler in self.on_volumes.drain(..) {
            self.volumes.disconnect(handler);
        }
        if let Some(handler) = self.on_mounts.take() {
            self.mounts.disconnect(handler);
        }
    }
}
