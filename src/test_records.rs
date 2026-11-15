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

//! The records of real drives that `bench` has as test data, put where a history is read from.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

/// Copies the records into the directory `runs`, each under the name of its run, as Podokes keeps them. Gives where
/// each is, by its name in the test data.
pub(crate) fn copy_into(runs: &Path) -> BTreeMap<String, PathBuf> {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("bench/tests/testdata/records");
    let mut copies = BTreeMap::new();
    for record in fs::read_dir(source).expect("the records") {
        let record = record.expect("a record");
        let text = fs::read(record.path().join("run.json")).expect("its description");
        let info: serde_json::Value = serde_json::from_slice(&text).expect("a description");
        let copy = runs.join(info["id"].as_str().expect("an ID"));
        fs::create_dir_all(&copy).expect("a folder");
        for file in fs::read_dir(record.path()).expect("its files") {
            let file = file.expect("a file");
            fs::copy(file.path(), copy.join(file.file_name())).expect("a copy");
        }
        let name = record.file_name().into_string().expect("a name");
        copies.insert(name, copy);
    }
    copies
}
