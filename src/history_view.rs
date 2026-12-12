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
//! drives, each as a row that the page of a place has too, those that a search and the filter by drive leave, and
//! what can be done with those that are selected.

use bench::{file::RunId, record::MarkedKind, test::Kind};

use crate::{
    comparison::{can_compare, most_compared},
    history::{By, Ending, Group, History, OfWhat, Past, PastRun},
    note::{Glyph, Note, Tint},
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
    pub(crate) fn of(past: &Past, place: Where) -> Self {
        let mut parts = vec![past.result.clone()];
        if place == Where::Said {
            parts.push(place::on_place(&past.place));
        }
        parts.extend(past.note.as_deref().map(place::quoted));
        Self {
            id: past.run.id.clone(),
            title: past.title.clone(),
            subtitle: line(&parts),
            tags: tags(past),
        }
    }
}

fn tags(past: &Past) -> Vec<Tag> {
    let run = &past.run;
    let of_ending = match run.ending {
        Ending::Stopped => Some(Tag::Stopped),
        Ending::Failed(_) => Some(Tag::Failed),
        Ending::Finished | Ending::AtLimit => None,
    };
    past.is_baseline
        .then_some(Tag::Baseline)
        .into_iter()
        .chain(of_ending)
        .chain(run.is_damaged.then_some(Tag::Damaged))
        .chain(run.is_through_portal().then_some(Tag::Indirect))
        .chain(run.has_values_from_memory().then_some(Tag::NotFromDrive))
        .collect()
}

/// What the user looks for in the history.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Filter {
    /// What is typed in the search.
    pub(crate) text: String,
    /// The drive, or the place whose drive is not known, whose tests alone are shown.
    pub(crate) of_what: Option<OfWhat>,
    /// The drives and places all of whose tests are listed.
    pub(crate) whole: Vec<OfWhat>,
}

/// The tests on a drive, or in a place whose drive is not known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GroupView {
    pub(crate) of_what: OfWhat,
    pub(crate) title: String,
    pub(crate) description: String,
    /// The tests that are listed.
    pub(crate) rows: Vec<PastRow>,
    /// What brings the others, if there are any.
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
    /// Whether there is a test that can be read, whatever is looked for.
    pub(crate) has_results: bool,
    pub(crate) count: String,
    /// What can be chosen in the filter: what the tests are of, with its name.
    pub(crate) choices: Vec<(OfWhat, String)>,
    /// What keeps the notes and baselines away, or the history from being changed.
    pub(crate) notes: Vec<Note>,
    pub(crate) groups: Vec<GroupView>,
    pub(crate) unreadable: Option<UnreadableView>,
}

impl HistoryView {
    /// The page of `history` on a computer with the places `entries`, with what `filter` leaves; None when there is
    /// nothing in it. `uncleared` is why a "Clear History" could not be finished.
    pub(crate) fn of(
        history: &History,
        entries: &[PlaceEntry],
        filter: &Filter,
        uncleared: Option<&str>,
    ) -> Option<Self> {
        let notes = notes(history, uncleared);
        let unreadable = unreadable(history);
        let all = history.runs().len();
        if all == 0 && unreadable.is_none() && notes.is_empty() {
            return None;
        }
        let groups = history.groups(entries);
        let titles = titles(&groups);
        // The last test of the drive that was chosen may be gone.
        let of_what = filter
            .of_what
            .as_ref()
            .filter(|chosen| groups.iter().any(|group| group.of_what == *chosen));
        let text = filter.text.trim().to_lowercase();
        let is_filtered = of_what.is_some() || !text.is_empty();
        let mut shown = 0;
        let views = groups
            .iter()
            .zip(&titles)
            .filter(|(group, _)| of_what.is_none_or(|chosen| group.of_what == chosen))
            .filter_map(|(group, title)| {
                let found: Vec<&Past> = group
                    .runs
                    .iter()
                    .copied()
                    .filter(|past| past.has(&text))
                    .collect();
                shown += found.len();
                let is_whole = !text.is_empty() || filter.whole.contains(group.of_what);
                (!found.is_empty()).then(|| {
                    let has_marks = history.marks_trouble.is_none();
                    group_view(group, title, &found, is_whole, has_marks)
                })
            })
            .collect();
        Some(Self {
            has_results: all > 0,
            count: if is_filtered {
                words::found(shown, all)
            } else {
                words::newest_first(all)
            },
            choices: groups
                .iter()
                .map(|group| group.of_what.clone())
                .zip(titles)
                .collect(),
            notes,
            groups: views,
            unreadable: unreadable.filter(|_| !is_filtered),
        })
    }

    /// Whether there are tests, and none of them is what is looked for.
    pub(crate) const fn has_no_match(&self) -> bool {
        self.has_results && self.groups.is_empty()
    }
}

fn notes(history: &History, uncleared: Option<&str>) -> Vec<Note> {
    let warning = |(lead, text)| Note::led(Glyph::Warning, Tint::Warning, lead, text);
    let uncleared = history.clearing_trouble.as_deref().or(uncleared);
    let marks = history.marks_trouble.as_ref();
    uncleared
        .map(words::not_cleared)
        .into_iter()
        .chain(marks.map(words::no_marks))
        .map(warning)
        .collect()
}

fn unreadable(history: &History) -> Option<UnreadableView> {
    let unreadable = history.unreadable;
    let rows: Vec<(String, String)> = [
        (unreadable.newer > 0).then(|| words::newer(unreadable.newer)),
        (unreadable.damaged > 0).then(|| words::damaged(unreadable.damaged)),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!rows.is_empty()).then(|| UnreadableView {
        title: words::unreadable(),
        rows,
    })
}

/// `group` with the tests `found` in it: all of them, or the first [`LISTED`].
fn group_view(
    group: &Group<'_>,
    title: &str,
    found: &[&Past],
    is_whole: bool,
    has_marks: bool,
) -> GroupView {
    let has_several_places = group.has_several_places();
    let place = if has_several_places {
        Where::Said
    } else {
        Where::Known
    };
    let count = found.len();
    let listed = if is_whole { count } else { LISTED };
    let mut description = vec![places::results(count)];
    if has_marks {
        // They are those of the drive, whatever a search leaves out.
        let mut baselines: Vec<&Past> = group
            .runs
            .iter()
            .copied()
            .filter(|past| past.is_baseline)
            .collect();
        baselines.sort_by_key(|past| match past.run.test.kind {
            Kind::Quick(_) => 0,
            Kind::BlockSizes => 1,
            Kind::SustainedWrite(_) => 2,
        });
        let baselines: Vec<String> = baselines
            .into_iter()
            .map(|past| {
                let place = has_several_places.then_some(past.place.as_str());
                words::baseline(past.run.test.kind, past.run.started_ms, place)
            })
            .collect();
        description.push(words::baselines(&baselines));
    }
    GroupView {
        of_what: group.of_what.clone(),
        title: title.to_owned(),
        description: line(&description),
        rows: found
            .iter()
            .take(listed)
            .map(|past| PastRow::of(past, place))
            .collect(),
        show_all: (count > listed).then(|| words::show_all(count)),
    }
}

/// The title of each of `groups`. Drives of one model tell their size too, and where that is the same, their places.
fn titles(groups: &[Group<'_>]) -> Vec<String> {
    let mut titles: Vec<String> = groups
        .iter()
        .map(|group| {
            group.runs.first().map_or_else(String::new, |past| {
                let run = &past.run;
                let model = model_of(&run.place, run.drive.as_ref());
                match group.of_what.by() {
                    By::Drive => model,
                    By::Place => line(&[past.place.clone(), model]),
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
    groups: &[Group<'_>],
    more: impl Fn(&PastRun) -> Option<String>,
) {
    let before = titles.to_vec();
    for (title, group) in titles.iter_mut().zip(groups) {
        let is_shared = before.iter().filter(|other| *other == title).count() > 1;
        if is_shared && let Some(more) = group.runs.first().and_then(|past| more(&past.run)) {
            *title = line(&[title.clone(), more]);
        }
    }
}

/// What the header bar says while results are selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SelectionView {
    pub(crate) title: String,
    /// Whether they are of more than one kind, so that they cannot be compared.
    pub(crate) is_mixed: bool,
    pub(crate) can_compare: bool,
    pub(crate) compare_tooltip: String,
    pub(crate) can_delete: bool,
    pub(crate) delete_tooltip: String,
}

/// What keeps the history from being changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Obstacle {
    /// A test runs.
    Test,
    /// A "Clear History" is not finished.
    Clearing,
    /// The notes and baselines cannot be read, so they cannot be changed either.
    Marks,
}

impl Obstacle {
    /// What says so.
    pub(crate) fn why(self) -> String {
        match self {
            Self::Test => words::not_while_testing(),
            Self::Clearing => words::not_until_cleared(),
            Self::Marks => words::not_without_marks(),
        }
    }
}

impl SelectionView {
    /// That of the results `selected` of `history`.
    pub(crate) fn of(history: &History, selected: &[RunId], obstacle: Option<Obstacle>) -> Self {
        let kinds: Vec<Kind> = selected
            .iter()
            .filter_map(|id| Some(history.get(id)?.run.test.kind))
            .collect();
        let is_mixed = kinds
            .windows(2)
            .any(|pair| MarkedKind::from(pair[0]) != MarkedKind::from(pair[1]));
        let first = kinds.first().filter(|_| !is_mixed);
        Self {
            title: words::selected(selected.len()),
            is_mixed,
            can_compare: first.is_some_and(|kind| can_compare(*kind, kinds.len())),
            compare_tooltip: match first {
                Some(kind) if kinds.len() > most_compared(*kind) => {
                    words::too_many_to_compare(most_compared(*kind))
                }
                Some(_) if kinds.len() > 1 => words::compare_selected(),
                Some(_) | None => words::select_to_compare(),
            },
            can_delete: !selected.is_empty() && obstacle.is_none(),
            delete_tooltip: obstacle.map_or_else(words::delete_selected, Obstacle::why),
        }
    }
}

#[cfg(test)]
mod tests;
