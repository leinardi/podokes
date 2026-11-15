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

//! What the page of the history shows (ui.md, "History view"), made without GTK: the tests of the past by their
//! drives, each as a row that the page of a place has too.

use bench::file::RunId;

use crate::{
    history::{By, Ending, History, Matching, OfWhat, PastRun},
    place_entry::PlaceEntry,
    subject::model_of,
    words::{
        format::capacity,
        history as words,
        place::{self, Tag, line},
        places,
    },
};

/// How many tests of a drive are listed before the others are asked for.
pub(crate) const LISTED: usize = 5;

/// A test of the past, as a row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PastRow {
    /// The record that the row opens.
    pub(crate) id: RunId,
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) tags: Vec<Tag>,
}

/// Whether a row says in which place its test was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Where {
    Said,
    /// It is the place that the row stands with.
    Known,
}

impl PastRow {
    pub(crate) fn of(run: &PastRun, place: Where, now_ms: u64) -> Self {
        let mut parts = vec![place::main_result(run)];
        if place == Where::Said {
            parts.push(place::on_place(&run.place_name()));
        }
        Self {
            id: run.id.clone(),
            title: place::past_title(run, now_ms),
            subtitle: line(&parts),
            tags: tags(run),
        }
    }
}

fn tags(run: &PastRun) -> Vec<Tag> {
    let of_ending = match run.ending {
        Ending::Stopped => Some(Tag::Stopped),
        Ending::Failed(_) => Some(Tag::Failed),
        Ending::Finished | Ending::AtLimit => None,
    };
    of_ending
        .into_iter()
        .chain(run.is_damaged.then_some(Tag::Damaged))
        .chain(run.is_through_portal().then_some(Tag::Indirect))
        .chain(run.has_values_from_memory().then_some(Tag::NotFromDrive))
        .collect()
}

/// The tests on a drive, or in a place whose drive is not known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GroupView {
    pub(crate) of_what: OfWhat,
    pub(crate) title: String,
    pub(crate) description: String,
    pub(crate) rows: Vec<PastRow>,
    /// What brings the rows after the first [`LISTED`], if there are any.
    pub(crate) show_all: Option<String>,
}

/// Records that cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UnreadableView {
    pub(crate) title: String,
    /// How many of a kind there are, and what that means.
    pub(crate) rows: Vec<(String, String)>,
}

/// The page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HistoryView {
    pub(crate) count: String,
    pub(crate) groups: Vec<GroupView>,
    pub(crate) unreadable: Option<UnreadableView>,
}

impl HistoryView {
    /// The page of `history` on a computer with the places `entries`; None when there is nothing in it.
    pub(crate) fn of(history: &History, entries: &[PlaceEntry], now_ms: u64) -> Option<Self> {
        let unreadable = history.unreadable;
        let rows: Vec<(String, String)> = [
            (unreadable.newer > 0).then(|| words::newer(unreadable.newer)),
            (unreadable.damaged > 0).then(|| words::damaged(unreadable.damaged)),
        ]
        .into_iter()
        .flatten()
        .collect();
        if history.count() == 0 && rows.is_empty() {
            return None;
        }
        let groups = history.groups(entries);
        let titles = titles(&groups);
        Some(Self {
            count: words::newest_first(history.count()),
            groups: groups
                .iter()
                .zip(titles)
                .filter_map(|(group, title)| group_view(group, title, now_ms))
                .collect(),
            unreadable: (!rows.is_empty()).then(|| UnreadableView {
                title: words::unreadable(),
                rows,
            }),
        })
    }
}

fn group_view(group: &Matching<'_>, title: String, now_ms: u64) -> Option<GroupView> {
    let place = if group.has_several_places() {
        Where::Said
    } else {
        Where::Known
    };
    let count = group.runs.len();
    Some(GroupView {
        of_what: group.runs.first()?.of_what(),
        title,
        description: places::results(count),
        rows: group
            .runs
            .iter()
            .map(|run| PastRow::of(run, place, now_ms))
            .collect(),
        show_all: (count > LISTED).then(|| words::show_all(count)),
    })
}

/// The title of each of `groups`. Drives of one model tell their size too, and where that is the same, their places.
fn titles(groups: &[Matching<'_>]) -> Vec<String> {
    let mut titles: Vec<String> = groups
        .iter()
        .map(|group| {
            group.runs.first().map_or_else(String::new, |run| {
                let model = model_of(&run.place, run.drive.as_ref());
                match group.by {
                    By::Drive => model,
                    By::Place => line(&[run.place_name(), model]),
                }
            })
        })
        .collect();
    let by_size = |run: &PastRun| {
        let size = run.drive.as_ref()?.size.value().copied()?;
        Some(capacity(size))
    };
    tell_apart(&mut titles, groups, by_size);
    tell_apart(&mut titles, groups, |run| Some(run.place_name()));
    titles
}

/// Adds what `more` says of the newest test to each of the `titles` that is not the only one of its kind.
fn tell_apart(
    titles: &mut [String],
    groups: &[Matching<'_>],
    more: impl Fn(&PastRun) -> Option<String>,
) {
    let before = titles.to_vec();
    for (title, group) in titles.iter_mut().zip(groups) {
        let is_shared = before.iter().filter(|other| *other == title).count() > 1;
        if is_shared && let Some(more) = group.runs.first().and_then(|run| more(run)) {
            *title = line(&[title.clone(), more]);
        }
    }
}

#[cfg(test)]
mod tests;
