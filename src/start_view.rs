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

//! What the dialog before a test shows (ui.md, "Start dialogs"), made of the same as the page of its place,
//! without GTK.

use bench::test::{Kind, Test};

use crate::{
    note::Note,
    place_view::{Ground, estimate, schedule, warnings},
    words::{run, start},
};

/// The test of block sizes, which has no settings.
pub(crate) const BLOCK_SIZES: Test = Test {
    kind: Kind::BlockSizes,
    limit: None,
};

/// The dialog before a test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StartView {
    pub(crate) title: String,
    /// What the test answers.
    pub(crate) text: String,
    pub(crate) notes: Vec<Note>,
    /// How long it takes and what it writes.
    pub(crate) caption: String,
    /// The button that starts it.
    pub(crate) button: String,
    pub(crate) can_start: bool,
}

impl StartView {
    /// That of block sizes; `None` where the test cannot run.
    pub(crate) fn block_sizes(ground: Ground<'_>) -> Option<Self> {
        let schedule = schedule(ground.entry, BLOCK_SIZES).ok()?;
        let past = ground.history.of(ground.entry);
        Some(Self {
            title: run::test(BLOCK_SIZES.kind),
            text: start::block_sizes_text(),
            notes: warnings(ground.warnings),
            caption: estimate(&schedule, ground.entry, &past.runs)
                .map_or_else(String::new, |(time, bytes)| start::caption(time, bytes)),
            button: start::start_block_sizes(),
            can_start: ground.running.is_none(),
        })
    }
}
