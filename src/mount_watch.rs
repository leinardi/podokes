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
//! the drives but only outside the Flatpak, the one of the kernel's mount table, and one of the folder
//! where udev keeps a file for each device. They only say that something changed; the worker of the
//! places finds out what.

use std::{path::Path, rc::Rc};

use gtk::{gio, glib, prelude::*};

/// Calls a function at every change, until it is dropped.
#[derive(Debug)]
pub(crate) struct MountWatch {
    volumes: gio::VolumeMonitor,
    mounts: gio_unix::MountMonitor,
    on_volumes: Vec<glib::SignalHandlerId>,
    on_mounts: Option<glib::SignalHandlerId>,
    /// `None` where the folder cannot be watched.
    _drives: Option<DriveWatch>,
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
        let on_mounts = mounts.connect_mounts_changed({
            let changed = Rc::clone(&changed);
            move |_| changed()
        });
        let drives = DriveWatch::new(Path::new(machine::UDEV_DATA), move || changed())
            .inspect_err(|error| {
                tracing::warn!("A drive that is not mounted may come and go unseen: {error}");
            })
            .ok();
        Self {
            volumes,
            mounts,
            on_volumes,
            on_mounts: Some(on_mounts),
            _drives: drives,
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

/// Calls a function when udev learns of a block device or forgets it. In the Flatpak nothing else tells of
/// a drive that has no mount: one that was ejected before it was unplugged stayed in the window.
#[derive(Debug)]
struct DriveWatch {
    monitor: gio::FileMonitor,
}

impl DriveWatch {
    /// Watches `folder`, where the file of a block device is called `b<major>:<minor>`.
    fn new(folder: &Path, changed: impl Fn() + 'static) -> Result<Self, glib::Error> {
        let monitor = gio::File::for_path(folder)
            .monitor_directory(gio::FileMonitorFlags::NONE, gio::Cancellable::NONE)?;
        monitor.connect_changed(move |_, file, _, _| {
            let is_block_device = file
                .basename()
                .is_some_and(|name| name.to_string_lossy().starts_with('b'));
            if is_block_device {
                changed();
            }
        });
        Ok(Self { monitor })
    }
}

impl Drop for DriveWatch {
    fn drop(&mut self) {
        self.monitor.cancel();
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, fs, time::Duration};

    use super::*;

    /// Runs the main loop until `changes` is `wanted`, or for `patience`, and gives what it is then.
    fn after(changes: &Cell<u32>, wanted: u32, patience: Duration) -> u32 {
        let context = glib::MainContext::ref_thread_default();
        let is_late = Rc::new(Cell::new(false));
        let late = Rc::clone(&is_late);
        let timer = glib::timeout_source_new(patience, None, glib::Priority::DEFAULT, {
            let late = glib::thread_guard::ThreadGuard::new(late);
            move || {
                late.get_ref().set(true);
                glib::ControlFlow::Break
            }
        });
        timer.attach(Some(&context));
        while changes.get() < wanted && !is_late.get() {
            context.iteration(true);
        }
        timer.destroy();
        changes.get()
    }

    #[test]
    fn a_block_device_that_comes_or_goes_is_told() {
        let udev = tempfile::tempdir().unwrap();
        glib::MainContext::new()
            .with_thread_default(|| {
                let changes = Rc::new(Cell::new(0));
                let counted = Rc::clone(&changes);
                let watch =
                    DriveWatch::new(udev.path(), move || counted.set(counted.get() + 1)).unwrap();
                let (soon, a_moment) = (Duration::from_secs(5), Duration::from_millis(300));

                fs::write(udev.path().join("b8:0"), "").unwrap();
                assert!(after(&changes, 1, soon) >= 1);
                after(&changes, u32::MAX, a_moment);

                let before = changes.get();
                fs::remove_file(udev.path().join("b8:0")).unwrap();
                assert!(after(&changes, before + 1, soon) > before);

                // Neither a device of another kind nor anything after the end.
                after(&changes, u32::MAX, a_moment);
                let before = changes.get();
                fs::write(udev.path().join("c189:1"), "").unwrap();
                assert_eq!(after(&changes, before + 1, a_moment), before);
                drop(watch);
                fs::write(udev.path().join("b8:16"), "").unwrap();
                assert_eq!(after(&changes, before + 1, a_moment), before);
            })
            .unwrap();
    }
}
