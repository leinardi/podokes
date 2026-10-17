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

//! One item lifts `unsafe_code`, which both workspaces deny: the application's `set_locale`
//! (docs/architecture.md, "Workspace"). This test finds every attribute that names `unsafe_code` in
//! the Rust sources, whatever its level (`allow`, `expect`, `warn`, inside `cfg_attr` or not), and
//! fails on any other. The scanner is the one of `cautes/meta/tests/unsafe_items.rs` at a9a0c81
//! (GPL-3.0-or-later), with nested comments and comments inside an attribute.
//!
//! The check is a function of the sources, so it also runs on sources built to break it.

use meta::{edited, repo};

/// The one exception: `set_locale`, which sets the locale before any thread starts, with `expect`, on
/// that function and nothing else.
const ALLOWED_ITEM: (&str, &str) = ("src/main.rs", "fn set_locale()");

/// Every attribute of `text` (outer or inner) outside comments and literals, with the 1-based
/// line it starts on, its text with the contents of its string literals left out, and the index
/// just past it.
fn attributes(text: &str) -> Vec<(usize, String, usize)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        match (bytes[index], bytes.get(index + 1), bytes.get(index + 2)) {
            (b'/', Some(b'/' | b'*'), _) => {
                index = skip_comment(text, index).unwrap_or(index + 1);
            }
            (b'"', _, _) => index = skip_string(bytes, index),
            (b'r', Some(b'"' | b'#'), _) if starts_raw_string(bytes, index) => {
                index = skip_raw_string(text, index);
            }
            (b'\'', Some(b'\\'), _) => {
                // An escaped character: its closing quote comes after the escaped one.
                index = text[index + 3..]
                    .find('\'')
                    .map_or(bytes.len(), |end| index + 3 + end + 1);
            }
            (b'\'', _, Some(b'\'')) => index += 3,
            (b'#', Some(b'['), _) | (b'#', Some(b'!'), Some(b'[')) => {
                let start = index;
                let mut kept = String::new();
                let mut depth = 0_usize;
                while index < bytes.len() {
                    if let Some(end) = skip_comment(text, index) {
                        index = end;
                        continue;
                    }
                    match bytes[index] {
                        b'"' => {
                            index = skip_string(bytes, index);
                            kept.push_str("\"\"");
                            continue;
                        }
                        b'[' => depth += 1,
                        b']' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                    let closed = bytes[index] == b']' && depth == 0;
                    kept.push(char::from(bytes[index]));
                    index += 1;
                    if closed {
                        break;
                    }
                }
                found.push((text[..start].matches('\n').count() + 1, kept, index));
            }
            _ => index += 1,
        }
    }
    found
}

/// The index just past the comment that opens at `start`, if one does; block comments nest.
fn skip_comment(text: &str, start: usize) -> Option<usize> {
    let rest = &text.as_bytes()[start..];
    if rest.starts_with(b"//") {
        let line = rest.iter().position(|byte| *byte == b'\n');
        return Some(start + line.unwrap_or(rest.len()));
    }
    if !rest.starts_with(b"/*") {
        return None;
    }
    let (mut depth, mut at) = (0_usize, 0);
    while at < rest.len() {
        if rest[at..].starts_with(b"/*") {
            depth += 1;
            at += 2;
        } else if rest[at..].starts_with(b"*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return Some(start + at);
            }
        } else {
            at += 1;
        }
    }
    Some(text.len())
}

/// Whether the `r` at `index` opens a raw string (`r"`, `r#"`, `br"`...), not ends an identifier.
fn starts_raw_string(bytes: &[u8], index: usize) -> bool {
    let identifier = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let before = index.checked_sub(1).map(|at| bytes[at]);
    let prefix_ok = match before {
        None => true,
        Some(b'b' | b'c') => index.checked_sub(2).is_none_or(|at| !identifier(bytes[at])),
        Some(byte) => !identifier(byte),
    };
    let hashes = bytes[index + 1..]
        .iter()
        .take_while(|byte| **byte == b'#')
        .count();
    prefix_ok && bytes.get(index + 1 + hashes) == Some(&b'"')
}

/// The index just past the raw string that opens at `start` (its `r`).
fn skip_raw_string(text: &str, start: usize) -> usize {
    let hashes = text[start + 1..]
        .bytes()
        .take_while(|byte| *byte == b'#')
        .count();
    let body = start + 1 + hashes + 1;
    let closing = format!("\"{}", "#".repeat(hashes));
    text[body..]
        .find(&closing)
        .map_or(text.len(), |end| body + end + closing.len())
}

/// The index just past the string literal that opens at `start`.
fn skip_string(bytes: &[u8], start: usize) -> usize {
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'"' => return index + 1,
            _ => index += 1,
        }
    }
    index
}

/// The attributes that change the level of `unsafe_code`, except [`ALLOWED_ITEM`]'s, as `path:line`.
fn exceptions<'files>(files: impl IntoIterator<Item = (&'files str, &'files str)>) -> Vec<String> {
    let mut found = Vec::new();
    for (path, text) in files {
        for (line, attribute, end) in attributes(text) {
            let lifts = ["allow(", "expect(", "warn("]
                .iter()
                .any(|level| attribute.contains(level));
            if lifts
                && attribute.contains("unsafe_code")
                && !allowed_item(path, &attribute, &text[end..])
            {
                found.push(format!("{path}:{line}"));
            }
        }
    }
    found
}

/// Whether the attribute `attribute` of `path`, followed by `rest`, is [`ALLOWED_ITEM`]'s: an outer
/// `#[expect(unsafe_code, ...)]`, not inside `cfg_attr`, directly on the function.
fn allowed_item(path: &str, attribute: &str, rest: &str) -> bool {
    let (allowed_path, item) = ALLOWED_ITEM;
    path == allowed_path
        && attribute.starts_with("#[expect(")
        && rest.trim_start().starts_with(item)
}

/// The Rust sources of both workspaces, tracked or new.
fn sources() -> Vec<(String, String)> {
    let repo = repo();
    let paths: Vec<String> = repo
        .tracked_or_new(&["*.rs"])
        .into_iter()
        .filter(|path| repo.path(path).exists())
        .collect();
    assert!(
        paths.iter().any(|path| path == "src/main.rs"),
        "the listing did not reach the application: {paths:?}"
    );
    repo.read_all(&paths)
}

/// Whether a root manifest denies `unsafe_code`, without which an item needs no exception.
fn denies(manifest: &str) -> bool {
    manifest
        .lines()
        .any(|line| line == "unsafe_code = \"deny\"")
}

#[test]
fn only_set_locale_lifts_unsafe_code() {
    let sources = sources();
    let found = exceptions(
        sources
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str())),
    );
    assert!(
        found.is_empty(),
        "unsafe_code is lifted (docs/architecture.md, \"Workspace\"):\n{}",
        found.join("\n")
    );
    for file in ["Cargo.toml", "meta/Cargo.toml"] {
        let manifest = repo().read(file);
        assert!(denies(&manifest), "{file} does not deny unsafe_code");
        assert!(!denies(&edited(
            &manifest,
            "unsafe_code = \"deny\"",
            "unsafe_code = \"warn\""
        )));
    }
}

/// The negative control: an exception of each form is found, and what only looks like one is not.
#[test]
fn an_exception_is_recognised() {
    for (text, line) in [
        ("//! A crate.\n#![allow(unsafe_code)]\n", 2),
        ("#[expect(unsafe_code, reason = \"x\")]\nfn f() {}\n", 1),
        (
            "#[cfg_attr(test, expect(\n    unsafe_code,\n    reason = \"]\"\n))]\nfn f() {}\n",
            1,
        ),
        (
            "#[expect(/* ] */ unsafe_code, reason = \"x\")]\nfn f() {}\n",
            1,
        ),
        (
            "#[expect( // a \" and a ]\n    unsafe_code)]\nfn f() {}\n",
            1,
        ),
        (
            "/* a /* nested */ comment */\n#[expect(unsafe_code)]\nfn f() {}\n",
            2,
        ),
        (
            "const S: &str = r#\"one \" quote\"#;\n#[warn(unsafe_code)]\nfn f() {}\n",
            2,
        ),
    ] {
        assert_eq!(
            exceptions([("bench/src/lib.rs", text)]),
            [format!("bench/src/lib.rs:{line}")],
            "{text}"
        );
    }
    for text in [
        "#[expect(clippy::cast_possible_truncation, reason = \"unsafe_code is not lifted\")]\n",
        "// #[allow(unsafe_code)]\n/* #[allow(unsafe_code)] */\n",
        "const S: &str = \"#[allow(unsafe_code)]\";\n",
    ] {
        assert_eq!(
            exceptions([("src/x.rs", text)]),
            Vec::<String>::new(),
            "{text}"
        );
    }
}

/// The exception holds for `set_locale` in src/main.rs, with `expect`, and for nothing near it; and
/// the real file has it, or this test would allow what nobody needs.
#[test]
fn the_exception_is_one_function() {
    let (path, item) = ALLOWED_ITEM;
    let main = repo().read(path);
    let lifting: Vec<String> = attributes(&main)
        .into_iter()
        .filter(|(_, attribute, end)| allowed_item(path, attribute, &main[*end..]))
        .map(|(_, attribute, _)| attribute)
        .collect();
    assert_eq!(lifting.len(), 1, "{path} has no exception on {item}");

    let own = "#[expect(\n    unsafe_code,\n    reason = \"x\"\n)]\nfn set_locale() {}\n";
    assert_eq!(exceptions([(path, own)]), Vec::<String>::new());
    assert_eq!(exceptions([("src/cli.rs", own)]), ["src/cli.rs:1"]);
    for other in [
        "#[expect(unsafe_code, reason = \"x\")]\nfn set_locale_too() {}\n",
        "#[allow(unsafe_code)]\nfn set_locale() {}\n",
        "#![expect(unsafe_code, reason = \"x\")]\nfn set_locale() {}\n",
        "#[cfg_attr(test, expect(unsafe_code))]\nfn set_locale() {}\n",
    ] {
        assert_eq!(
            exceptions([(path, other)]),
            [format!("{path}:1")],
            "{other}"
        );
    }
}
