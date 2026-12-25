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

// From meta/tests/metainfo.rs of Cautes at a22ba0e, adapted.

//! The store listing as Flathub's quality guidelines review it (docs/internal/release.md, "The store
//! listing"), the rules `appstreamcli` does not check: a name shorter than 20 characters, a summary of at
//! most 35, a light and a dark brand colour, and for every screenshot one caption, which is one sentence
//! without a full stop.

use meta::{edited, repo};
use repo_meta::{Problem, pattern, report};

const METAINFO: &str = "data/com.leinardi.Podokes.metainfo.xml.in.in";

/// The texts of the first group of `expression` in `text`.
fn found<'text>(expression: &str, text: &'text str) -> Vec<&'text str> {
    pattern(expression)
        .captures_iter(text)
        .filter_map(|captures| captures.get(1))
        .map(|group| group.as_str())
        .collect()
}

/// What is wrong with the one `<element>` of the component, which has at most `most` characters.
fn length_problem(metainfo: &str, element: &str, most: usize) -> Option<String> {
    let texts = found(&format!("(?m)^  <{element}>([^<]*)</{element}>$"), metainfo);
    match texts.as_slice() {
        [text] if (1..=most).contains(&text.chars().count()) => None,
        _ => Some(format!(
            "<{element}> is {texts:?}, want one of at most {most} characters"
        )),
    }
}

/// What is wrong with the caption of the screenshot `number`.
fn caption_problem(number: usize, screenshot: &str) -> Option<String> {
    let captions = found("<caption>([^<]*)</caption>", screenshot);
    match captions.as_slice() {
        [caption]
            if !caption.trim().is_empty() && !caption.ends_with('.') && !caption.contains(". ") =>
        {
            None
        }
        _ => Some(format!(
            "screenshot {number} has the captions {captions:?}, want one sentence without a full stop"
        )),
    }
}

/// Every rule of the listing that `metainfo` breaks.
fn problems(metainfo: &str) -> Vec<Problem> {
    let mut problems: Vec<String> = [("name", 19), ("summary", 35)]
        .into_iter()
        .filter_map(|(element, most)| length_problem(metainfo, element, most))
        .collect();
    let schemes = found(
        r#"<color type="primary" scheme_preference="(light|dark)">#[0-9a-f]{6}</color>"#,
        metainfo,
    );
    if schemes != ["light", "dark"] {
        problems.push(format!(
            "the brand colours are {schemes:?}, want a light and a dark one"
        ));
    }
    let screenshots = found("(?s)<screenshot(?: [^>]*)?>(.*?)</screenshot>", metainfo);
    if screenshots.is_empty() {
        problems.push("there is no screenshot".to_owned());
    }
    problems.extend(
        (1..)
            .zip(screenshots)
            .filter_map(|(number, screenshot)| caption_problem(number, screenshot)),
    );
    problems
        .into_iter()
        .map(|problem| Problem::at(METAINFO, problem))
        .collect()
}

#[test]
fn the_listing_follows_the_quality_guidelines() {
    let problems = problems(&repo().read(METAINFO));
    assert!(problems.is_empty(), "{}", report(&problems));
}

/// The negative control, on the real listing: each rule broken once.
#[test]
fn each_fault_of_a_listing_is_found() {
    let metainfo = repo().read(METAINFO);
    let summary = found("(?m)^  <summary>([^<]*)</summary>$", &metainfo).concat();
    let caption = found("<caption>([^<]*)</caption>", &metainfo)
        .first()
        .copied()
        .expect("a caption")
        .to_owned();
    for (from, to) in [
        (
            "<name>Podokes</name>",
            format!("<name>{}</name>", "n".repeat(20)),
        ),
        ("<name>Podokes</name>", String::new()),
        (summary.as_str(), "s".repeat(36)),
        (
            "scheme_preference=\"dark\">#",
            "scheme_preference=\"dark\">".to_owned(),
        ),
        (
            "scheme_preference=\"dark\"",
            "scheme_preference=\"light\"".to_owned(),
        ),
        (caption.as_str(), format!("{caption}.")),
        (caption.as_str(), format!("{caption}. And more")),
        (caption.as_str(), String::new()),
        ("<caption>", "<!-- caption -->".to_owned()),
    ] {
        let problems = problems(&edited(&metainfo, from, &to));
        assert_eq!(
            problems.len(),
            1,
            "{from:?} -> {to:?}: {}",
            report(&problems)
        );
    }
    let (before, rest) = metainfo.split_once("<screenshots>").expect("screenshots");
    let (_, after) = rest.split_once("</screenshots>").expect("their end");
    assert_eq!(problems(&format!("{before}{after}")).len(), 1);
}
