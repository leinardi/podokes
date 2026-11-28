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

use std::time::Duration;

use bench::test::{Kind, Test};

use crate::{
    history::written_at,
    note::{Glyph, Note, Tint},
    place_view::{Ground, estimate, schedule, warnings},
    words::{format::capacity, run, start},
    write_limit::{Offer, WriteLimit},
};

/// The test of block sizes, which has no settings.
pub(crate) const BLOCK_SIZES: Test = Test {
    kind: Kind::BlockSizes,
    limit: None,
};

/// What a dialog is opened for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Setup {
    BlockSizes,
    /// A sustained write with these limits, or with those of the settings.
    SustainedWrite(Option<WriteLimit>),
}

/// The dialog before a test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StartView {
    pub(crate) title: String,
    /// What the test answers.
    pub(crate) text: String,
    /// The rows of a sustained write.
    pub(crate) limits: Option<LimitRows>,
    pub(crate) notes: Vec<Note>,
    /// How long it takes and what it writes.
    pub(crate) caption: String,
    /// The button that starts it.
    pub(crate) button: String,
    pub(crate) can_start: bool,
    /// What the button starts.
    pub(crate) test: Test,
}

/// What the rows of a sustained write have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LimitRows {
    pub(crate) asked: WriteLimit,
    /// The most that can be asked for, in bytes.
    pub(crate) most: u64,
    /// Whether the amount in force is one of tenths of a gigabyte.
    pub(crate) is_in_tenths: bool,
}

impl StartView {
    /// That of `setup`; `None` where the test cannot run.
    pub(crate) fn of(ground: Ground<'_>, setup: Setup) -> Option<Self> {
        match setup {
            Setup::BlockSizes => Self::block_sizes(ground),
            Setup::SustainedWrite(asked) => Self::sustained_write(ground, asked),
        }
    }

    fn block_sizes(ground: Ground<'_>) -> Option<Self> {
        let schedule = schedule(ground.entry, BLOCK_SIZES).ok()?;
        let past = ground.history.of(ground.entry);
        Some(Self {
            title: run::test(BLOCK_SIZES.kind),
            text: start::block_sizes_text(),
            limits: None,
            notes: warnings(ground.warnings),
            caption: estimate(&schedule, ground.entry, &past.runs)
                .map_or_else(String::new, |(time, bytes)| start::caption(time, bytes)),
            button: start::start_block_sizes(),
            can_start: ground.running.is_none(),
            test: BLOCK_SIZES,
        })
    }

    fn sustained_write(ground: Ground<'_>, asked: Option<WriteLimit>) -> Option<Self> {
        let offer = Offer::of(ground.entry, ground.settings).ok()?;
        let asked = asked.unwrap_or(offer.usual).rounded();
        let limit = offer.in_force(asked);
        let test = limit.test()?;
        let mut notes = warnings(ground.warnings);
        notes.push(Note::plain(
            Glyph::Info,
            start::cap(
                ground.settings.sustained_share,
                offer.usual.bytes,
                offer.most,
            ),
        ));
        if asked.bytes > offer.most {
            notes.push(Note::plain(
                Glyph::Info,
                start::less_space(&ground.entry.name, &capacity(offer.free), offer.most),
            ));
        }
        if let Some(percent) = offer.wears(limit.bytes) {
            notes.push(Note {
                tint: Tint::Warning,
                ..Note::plain(Glyph::Warning, start::wear(percent))
            });
        }
        let past = ground.history.of(ground.entry);
        // As long as the amount takes at the speed of the last time, when that is less than the time.
        let time = written_at(&past.runs)
            .map(|speed| speed.time_for(limit.bytes))
            .filter(|time| *time < Duration::from_secs(limit.minutes * 60));
        Some(Self {
            title: run::test(test.kind),
            text: start::sustained_text(),
            limits: Some(LimitRows {
                asked,
                most: offer.most,
                is_in_tenths: limit.is_in_tenths(),
            }),
            notes,
            caption: start::sustained_caption(time, limit),
            button: start::start_sustained(limit),
            can_start: ground.running.is_none(),
            test,
        })
    }
}
