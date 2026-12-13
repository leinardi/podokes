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

//! `po/POTFILES.in` lists exactly the sources with translatable strings, sorted, and no Rust source
//! continues a string over a line.
//!
//! A file with strings that is not listed is never extracted, so its strings are never translated; a
//! listed file that does not exist breaks the `podokes-pot` target. The template is extracted from Rust
//! as C (Meson's `glib` preset), and C keeps the indentation after a `\` line continuation that Rust
//! drops, so such a string's msgid never matches the text the application looks up. That rule covers
//! every Rust source of `src/`, listed or not, so a file that gains its first translatable string is
//! already clean. The rules of the list are those of Cautes.

use std::{collections::BTreeMap, path::Path};

use meta::repo;
use repo_meta::flatpak::string_continuation_problems;
use repo_meta::{pattern, report};

const POTFILES: &str = "po/POTFILES.in";

/// Whether the file name at `path` ends in the extension `extension`, as written.
fn has_extension(path: &str, extension: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|found| found == extension)
}

/// Whether a source holds a translatable string. The templates of the desktop file, the schema and the
/// metainfo always do; the list of the `GResource` bundle never does.
fn translatable(path: &str, content: &str) -> bool {
    if has_extension(path, "blp") {
        pattern(r#"\b(C_|_)\(\s*""#).is_match(content)
    } else if has_extension(path, "rs") {
        pattern(r"\b(gettext|pgettext|ngettext|npgettext|gettext_f|ngettext_f)\s*\(")
            .is_match(content)
    } else {
        has_extension(path, "in") && !path.ends_with(".gresource.xml.in")
    }
}

/// What is wrong with `potfiles` given the candidate sources: one with strings that is not listed, a
/// listed file that is not translatable, and a list out of order.
fn potfiles_problems(potfiles: &str, sources: &[(String, String)]) -> Vec<String> {
    let listed: Vec<&str> = potfiles
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let wanted: Vec<&str> = sources
        .iter()
        .filter(|(path, content)| translatable(path, content))
        .map(|(path, _)| path.as_str())
        .collect();
    let missing = wanted
        .iter()
        .filter(|path| !listed.contains(path))
        .map(|path| format!("{path} has translatable strings but is not in {POTFILES}"));
    let unknown = listed
        .iter()
        .filter(|path| !wanted.contains(path))
        .map(|path| format!("{POTFILES} lists {path}, which has no translatable string"));
    let order = (!listed.is_sorted()).then(|| format!("{POTFILES} is not sorted"));
    missing.chain(unknown).chain(order).collect()
}

/// The candidates: the Rust sources of the application, the Blueprint files and the data templates.
fn sources() -> Vec<(String, String)> {
    let repo = repo();
    let mut paths = repo.files_under("src", &[".rs"]);
    paths.extend(repo.files_under("data", &[".blp", ".in"]));
    repo.read_all(&paths)
}

#[test]
fn potfiles_lists_the_translatable_sources() {
    let sources = sources();
    assert!(
        sources
            .iter()
            .any(|(path, content)| has_extension(path, "blp") && translatable(path, content)),
        "no Blueprint file with a translatable string; the check would pass on nothing"
    );
    let problems = potfiles_problems(&repo().read(POTFILES), &sources);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The negative control: a file of each kind missing, one that does not exist, one without strings and
/// a list out of order.
#[test]
fn a_wrong_list_is_refused() {
    let sources = [
        ("data/a.desktop.in.in", "[Desktop Entry]\n"),
        ("data/b.gresource.xml.in", "<gresources/>\n"),
        ("data/ui/c.blp", "title: _(\"C\");\n"),
        ("src/d.rs", "gettext(\"D\")\n"),
        ("src/e.rs", "fn main() {}\n"),
    ]
    .map(|(path, content)| (path.to_owned(), content.to_owned()));
    let complete = ["data/a.desktop.in.in", "data/ui/c.blp", "src/d.rs"];
    let count = |list: &[&str]| {
        let potfiles = format!("# Sorted.\n{}\n", list.join("\n"));
        potfiles_problems(&potfiles, &sources).len()
    };
    assert_eq!(count(&complete), 0);
    for missing in 0..complete.len() {
        let mut list = complete.to_vec();
        list.remove(missing);
        assert_eq!(count(&list), 1, "without {}", complete[missing]);
    }
    for extra in ["src/e.rs", "src/gone.rs"] {
        assert_eq!(count(&[&complete[..], &[extra]].concat()), 1, "{extra}");
    }
    assert_eq!(count(&[complete[2], complete[0], complete[1]]), 1);
}

#[test]
fn rust_sources_have_no_string_continuations() {
    let mut sources = sources();
    sources.retain(|(path, _)| has_extension(path, "rs"));
    let problems = string_continuation_problems(&sources);
    assert!(problems.is_empty(), "{}", report(&problems));

    // The negative control: a continued string added to a real source.
    sources[0]
        .1
        .push_str("\nconst TEXT: &str = \"it may \\\n    never be translated\";\n");
    assert_eq!(string_continuation_problems(&sources).len(), 1);
}

/// The singulars that two calls give different plurals. A catalogue has one entry for a singular, so one of the two
/// would get the translation of the other.
fn plural_problems(sources: &[(String, String)]) -> Vec<String> {
    let calls = pattern(
        r#"\bngettext(?:_f)?\(\s*(?://[^\n]*\s*)*"((?:[^"\\]|\\.)*)",\s*(?://[^\n]*\s*)*"((?:[^"\\]|\\.)*)""#,
    );
    let mut plurals: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut problems = Vec::new();
    for (path, content) in sources {
        for call in calls.captures_iter(content) {
            let (singular, plural) = (call[1].to_owned(), call[2].to_owned());
            let (first, there) = plurals
                .entry(singular.clone())
                .or_insert_with(|| (plural.clone(), path.clone()));
            if *first != plural {
                problems.push(format!(
                    "{path}: \"{singular}\" has the plural \"{plural}\", and \"{first}\" in {there}"
                ));
            }
        }
    }
    problems
}

#[test]
fn a_singular_has_one_plural() {
    let mut sources = sources();
    sources.retain(|(path, _)| has_extension(path, "rs"));
    let problems = plural_problems(&sources);
    assert!(problems.is_empty(), "{}", problems.join("\n"));

    // The negative control: another plural of a singular that is there, with a comment for translators before it.
    let (_, results) = sources
        .iter_mut()
        .find(|(path, _)| path == "src/words/result.rs")
        .unwrap_or_else(|| panic!("src/words/result.rs is gone"));
    results.push_str(
        "\nngettext_f(\n    // Translators: a sample.\n    \"{count} repeat\",\n    \"All {count} repeats\",\n);\n",
    );
    assert_eq!(plural_problems(&sources).len(), 1);
}
