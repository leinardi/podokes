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

use bench::{
    schedule::Refusal,
    test::{Kind, Quick},
};

use super::*;

fn quick() -> Test {
    Test {
        kind: Kind::Quick(Quick::default()),
        limit: None,
    }
}

fn paths(root: &Path) -> Paths {
    Paths {
        data: root.join("data"),
        state: root.join("state"),
        own_storage: root.join("data"),
    }
}

/// Nothing is written: neither place takes a test.
#[test]
fn a_test_that_cannot_begin_says_why() {
    let directory = tempfile::tempdir().unwrap();
    let paths = paths(directory.path());
    let site = |path: &str, is_folder| Site {
        path: path.to_owned(),
        is_folder,
    };
    let end = |site| {
        let (_stop, told) = start(Bench::live(), paths.clone(), quick(), site).unwrap();
        match told.recv_blocking().unwrap() {
            Told::Ended(ended) => ended,
            Told::Events(events) => panic!("it began: {events:?}"),
        }
    };
    assert!(matches!(
        end(site("/nowhere/at/all", false)),
        Err(StartError::PlaceUnknown)
    ));
    assert!(matches!(
        end(site("/nowhere/at/all", true)),
        Err(StartError::PlaceUnknown)
    ));
    // The kernel's own filesystem, where nobody can make a file.
    assert!(matches!(
        end(site("/proc", true)),
        Err(StartError::Refused(
            Refusal::NoAccess
                | Refusal::ReadOnly
                | Refusal::FioMissing
                | Refusal::NotEnoughSpace { .. }
        ))
    ));
}
