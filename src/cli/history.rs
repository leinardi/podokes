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

//! `podokes history` and `podokes export`: the results of the past, and one of them as the window shares it. They change
//! nothing.

use bench::{
    file::RunId,
    record::{ListError, LoadError, Loaded, Marks, Runs, Status},
    time::{Clock as _, SystemClock},
};
use machine::Root;
use serde_json::{Value, json};

use super::{Command, Told, options::Output, status};
use crate::{
    history::{History, Past, Unreadable},
    history_view::{PastRow, Where},
    paths::Paths,
    share::{
        self, Shared,
        csv::csv,
        json::{failure, how, json},
        model::Computer,
        text::text,
    },
    subject::model_of,
    words::{
        cli as words,
        format::printable,
        history as history_words,
        place::{self, line},
        share as share_words,
    },
};

/// The version of the JSON of the list.
const FORMAT: u32 = 1;
/// The fewest digits of an ID that name a result.
const SHORTEST: usize = 8;

/// In what form a result is printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    /// The text for forums.
    Text,
    Json,
    Csv,
}

/// What was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    /// The list of the results.
    List(Output),
    /// One of them, by the first digits of its ID, and whether with its note.
    One(String, Form, bool),
}

/// The options of `podokes history` in `arguments`.
///
/// # Errors
///
/// What is wrong with them, translated.
pub(super) fn parse_history(arguments: &[String]) -> Result<Asked, String> {
    let (mut id, mut is_json, mut has_note) = (None, false, false);
    for argument in arguments {
        match argument.as_str() {
            "--json" => is_json = true,
            "--note" => has_note = true,
            other => put(&mut id, other)?,
        }
    }
    match (id, is_json, has_note) {
        (Some(_), true, _) => Err(words::not_for("--json", "history ID")),
        (Some(id), false, has_note) => Ok(Asked::One(id, Form::Text, has_note)),
        (None, _, true) => Err(words::not_for("--note", "history")),
        (None, true, false) => Ok(Asked::List(Output::Json)),
        (None, false, false) => Ok(Asked::List(Output::Text)),
    }
}

/// The options of `podokes export` in `arguments`.
///
/// # Errors
///
/// What is wrong with them, translated.
pub(super) fn parse_export(arguments: &[String]) -> Result<Asked, String> {
    let (mut id, mut form, mut has_note) = (None, Form::Json, false);
    for argument in arguments {
        match argument.as_str() {
            "--csv" => form = Form::Csv,
            "--note" => has_note = true,
            other => put(&mut id, other)?,
        }
    }
    let id = id.ok_or_else(words::result_missing)?;
    Ok(Asked::One(id, form, has_note))
}

/// Takes `argument` as the one ID there is.
fn put(id: &mut Option<String>, argument: &str) -> Result<(), String> {
    if argument.starts_with('-') || id.is_some() {
        return Err(words::unknown(argument));
    }
    *id = Some(argument.to_owned());
    Ok(())
}

/// Runs `command` as it was `asked` for, and gives the exit status.
pub(super) fn run(command: Command, asked: Result<Asked, String>) -> u8 {
    let told = match asked {
        Err(message) => return super::usage_error(command, &message),
        Ok(Asked::List(output)) => list(&Paths::live(), output, SystemClock::new().unix_ms()),
        Ok(Asked::One(id, form, has_note)) => {
            one(&Root::live("/"), &Paths::live(), &id, form, has_note)
        }
    };
    super::tell(command, &told)
}

/// The pair of a note as a sentence.
fn sentence((lead, text): (String, String)) -> String {
    format!("{lead} {text}")
}

/// The IDs of the results of `paths`, also of those that cannot be read.
fn ids(paths: &Paths) -> Result<Vec<RunId>, Told> {
    let scanned = Runs::new(&paths.data).scan(|_, _| true);
    let scanned = scanned.map_err(|error| {
        Told::error(match error {
            ListError::Clearing(error) => {
                sentence(history_words::not_cleared(&printable(&error.to_string())))
            }
            ListError::Io(error) => words::no_history(&error.to_string()),
        })
    })?;
    Ok(scanned.into_iter().map(|scanned| scanned.id).collect())
}

/// As many digits of `id` as tell it from the other `ids`.
fn short<'id>(id: &'id RunId, ids: &[RunId]) -> &'id str {
    let digits = id.as_str();
    (SHORTEST..digits.len())
        .filter_map(|length| digits.get(..length))
        .find(|start| {
            let with = ids.iter().filter(|other| other.as_str().starts_with(start));
            with.count() == 1
        })
        .unwrap_or(digits)
}

/// The list of the results of `paths` at `now_ms`.
pub(super) fn list(paths: &Paths, output: Output, now_ms: u64) -> Told {
    let ids = match ids(paths) {
        Ok(ids) => ids,
        Err(told) => return told,
    };
    let history = History::read(paths, &History::default(), now_ms);
    let Unreadable { newer, damaged } = history.unreadable;
    let mut said = Vec::new();
    said.extend(
        history
            .marks_trouble
            .as_ref()
            .map(|trouble| sentence(history_words::no_marks(trouble))),
    );
    let text = match output {
        Output::Json => {
            let results: Vec<Value> = history.runs().iter().map(result).collect();
            let unreadable = json!({ "newer": newer, "damaged": damaged });
            let list = json!({
                "format": FORMAT,
                "results": results,
                "unreadable": unreadable,
            });
            format!("{list:#}\n")
        }
        Output::Text => {
            let of = [
                (newer, history_words::newer as fn(usize) -> (String, String)),
                (damaged, history_words::damaged),
            ];
            let of = of.into_iter().filter(|(count, _)| *count > 0);
            said.extend(of.map(|(count, words)| {
                let (what, meaning) = words(count);
                format!("{what}. {meaning}")
            }));
            if history.runs().is_empty() {
                format!("{}\n", history_words::empty().0)
            } else {
                history.runs().iter().map(|past| row(past, &ids)).collect()
            }
        }
    };
    Told {
        text,
        said,
        status: status::SUCCESS,
    }
}

/// The two lines of `past`: what the rows of the window say of it, and the drive.
fn row(past: &Past, ids: &[RunId]) -> String {
    let row = PastRow::of(past, Where::Said);
    let id = short(&row.id, ids);
    let model = model_of(&past.run.place, past.run.drive.as_ref());
    let mut below = vec![row.subtitle];
    below.extend(row.tags.into_iter().map(place::tag));
    format!(
        "{id}  {}\n{:width$}  {}\n",
        printable(&line(&[row.title, model])),
        "",
        printable(&line(&below)),
        width = id.len(),
    )
}

/// `past` for a program.
fn result(past: &Past) -> Value {
    let run = &past.run;
    let end = run.ending.how();
    json!({
        "id": run.id,
        "started": share::started(run.started_ms),
        "test": run.test,
        "model": run.drive.as_ref().and_then(|drive| drive.id.model.as_ref()),
        "path": run.place.path,
        "label": run.place.label,
        "is_own_storage": run.place.is_own_storage,
        "how": how(&end),
        "failure": failure(&end),
        "is_damaged": run.is_damaged,
        "is_baseline": past.is_baseline,
        "note": past.note,
    })
}

/// The one result of `paths` whose ID begins with `digits`.
fn find(paths: &Paths, digits: &str) -> Result<RunId, Told> {
    let start = digits.to_ascii_lowercase();
    if start.len() < SHORTEST || !start.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Told::error(words::no_id(digits)));
    }
    let mut found = ids(paths)?;
    found.retain(|id| id.as_str().starts_with(&start));
    found.sort_unstable();
    match found.as_slice() {
        [] => Err(Told::error(words::no_such_result(digits))),
        [id] => Ok(id.clone()),
        several => Err(Told::error(words::several_results(digits, several))),
    }
}

fn load(paths: &Paths, id: &RunId, digits: &str) -> Result<Loaded, Told> {
    let of_one = |(what, meaning): (String, String)| format!("{what}. {meaning}");
    Runs::new(&paths.data).load(id).map_err(|error| {
        Told::error(match error {
            LoadError::NotFound => words::no_such_result(digits),
            LoadError::Newer(_) => of_one(history_words::newer(1)),
            LoadError::Read(_) | LoadError::NotUnderstood(_) | LoadError::AnotherRun => {
                of_one(history_words::damaged(1))
            }
            LoadError::Clearing(error) => {
                sentence(history_words::not_cleared(&printable(&error.to_string())))
            }
        })
    })
}

/// What `podokes history ID` and `podokes export ID`, without and with `--csv`, print of the result `id`.
#[cfg(test)]
pub(crate) fn printed(root: &Root, paths: &Paths, id: &RunId, has_note: bool) -> [String; 3] {
    [Form::Text, Form::Json, Form::Csv]
        .map(|form| one(root, paths, id.as_str(), form, has_note).text)
}

/// The result of `paths` whose ID begins with `digits`, as `form`, with its note if `has_note`. Its model is compared
/// with the names of the computer `root`.
pub(super) fn one(root: &Root, paths: &Paths, digits: &str, form: Form, has_note: bool) -> Told {
    let made = find(paths, digits).and_then(|id| {
        let loaded = load(paths, &id, digits)?;
        if loaded.status == Status::Live {
            return Err(Told::error(words::still_runs()));
        }
        let shared = Shared::of(&loaded, &Computer::read(root, &paths.data));
        let shared = shared.ok_or_else(|| Told::error(words::nothing_measured()))?;
        Ok((id, shared))
    });
    let (id, shared) = match made {
        Ok(made) => made,
        Err(told) => return told,
    };
    let mut said = Vec::new();
    let mut note = None;
    if has_note {
        match Marks::read(&paths.data) {
            Ok(marks) => {
                note = marks.and_then(|marks| marks.note(&id).map(str::to_owned));
                if note.is_none() {
                    said.push(words::no_note());
                }
            }
            // It was asked for, so nothing is printed as if there were none.
            Err(error) => {
                return Told::error(sentence(history_words::no_marks(&error.into())));
            }
        }
    }
    said.extend(shared.model.left_out().map(share_words::left_out));
    let note = note.as_deref();
    Told {
        text: match form {
            // A line of a terminal has an end.
            Form::Text => format!("{}\n", text(&shared, note)),
            Form::Json => json(&shared, note),
            Form::Csv => csv(&shared, note),
        },
        said,
        status: status::SUCCESS,
    }
}
