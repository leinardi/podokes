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

use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use machine::synthetic::{Connection, Disk, Machine as Synthetic};

use super::*;

const INTERVAL: Duration = Duration::from_millis(20);
const PATIENCE: Duration = Duration::from_secs(10);

/// A computer whose drive has written `step` bytes more, and whose processor was busy, at each look.
fn busy(step: u64) -> Machine {
    let looks = Arc::new(AtomicU64::new(0));
    Box::new(move || {
        let look = looks.fetch_add(1, Ordering::Relaxed);
        let mut machine = Synthetic::new();
        machine.disk(&Disk {
            model: "Internal",
            serial: "1",
            bytes: 500_000_000_000,
            connection: Connection::Sata,
            partitions: 1,
            from_windows: false,
        });
        machine.moved(0, 0, look * step);
        machine.processor(look * 90, look * 10);
        machine.root()
    })
}

fn next(seen: &async_channel::Receiver<Observed>) -> Observed {
    let clock = SystemClock::new();
    while clock.now() < PATIENCE {
        if let Ok(observed) = seen.try_recv() {
            return observed;
        }
        clock.wait(Duration::from_millis(5));
    }
    panic!("nothing was seen");
}

fn drive(name: &str) -> Watched {
    Watched {
        drive: Some(name.to_owned()),
    }
}

#[test]
fn a_busy_computer_is_warned_of_while_it_is_watched() {
    let (worker, seen) = ConditionsWorker::start(busy(1_000_000_000), INTERVAL).unwrap();
    assert!(seen.is_empty(), "nothing is watched yet");
    worker.watch(Some(drive("sda")));
    let observed = next(&seen);
    assert!(observed.is_of(&drive("sda")));
    assert_eq!(
        observed.warnings(false),
        [Warning::BusyDrive, Warning::BusyProcessor]
    );
    assert_eq!(observed.warnings(true).last(), Some(&Warning::PowerSaver));

    // A share has no drive that could be watched.
    worker.watch(Some(Watched { drive: None }));
    let of_share = loop {
        let observed = next(&seen);
        if !observed.is_of(&drive("sda")) {
            break observed;
        }
    };
    assert_eq!(of_share.warnings(false), [Warning::BusyProcessor]);
}

#[test]
fn nothing_is_read_when_nothing_is_watched() {
    let (worker, seen) = ConditionsWorker::start(busy(0), INTERVAL).unwrap();
    worker.watch(Some(drive("sda")));
    assert_eq!(next(&seen).warnings(false), [Warning::BusyProcessor]);
    worker.watch(None);
    // What was asked is taken up within an interval, and the look before it may still come.
    SystemClock::new().wait(INTERVAL * 5);
    while seen.try_recv().is_ok() {}
    SystemClock::new().wait(INTERVAL * 5);
    assert!(seen.is_empty());
    drop(worker);
    let clock = SystemClock::new();
    while !seen.is_closed() && clock.now() < PATIENCE {
        clock.wait(Duration::from_millis(5));
    }
    assert!(seen.is_closed(), "the thread ends with its worker");
}
