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

//! The glyphs and the sentences beside them (ui.md, "Marks" and "Table notes"): a shape for every state, never
//! its colour alone.

/// The shape beside a sentence or a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Glyph {
    Plug,
    Question,
    Lock,
    FileSystem,
    Indirect,
    Check,
    Cross,
    Info,
    Warning,
    File,
    Processor,
    Varied,
    Activity,
    Comparison,
    Flag,
    Bars,
    Equal,
    Up,
    Down,
    Private,
}

impl Glyph {
    /// Its icon.
    pub(crate) const fn icon(self) -> &'static str {
        match self {
            Self::Plug => "network-wired-symbolic",
            Self::Question => "dialog-question-symbolic",
            Self::Lock => "system-lock-screen-symbolic",
            Self::FileSystem => "drive-harddisk-system-symbolic",
            Self::Indirect => "insert-link-symbolic",
            Self::Check => "object-select-symbolic",
            Self::Cross => "window-close-symbolic",
            Self::Info => "dialog-information-symbolic",
            Self::Warning => "dialog-warning-symbolic",
            Self::File => "text-x-generic-symbolic",
            Self::Processor => "podokes-processor-symbolic",
            Self::Varied => "podokes-varied-symbolic",
            Self::Activity => "network-transmit-receive-symbolic",
            Self::Comparison => "view-dual-symbolic",
            Self::Flag => "bookmark-new-symbolic",
            Self::Bars => "podokes-bars-symbolic",
            Self::Equal => "podokes-equal-symbolic",
            Self::Up => "go-up-symbolic",
            Self::Down => "go-down-symbolic",
            Self::Private => "channel-secure-symbolic",
        }
    }
}

/// The colour of a glyph, beside the text that says the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tint {
    Neutral,
    Warning,
    Error,
}

impl Tint {
    /// Its style class.
    pub(crate) const fn class(self) -> Option<&'static str> {
        match self {
            Self::Neutral => None,
            Self::Warning => Some("warning"),
            Self::Error => Some("error"),
        }
    }
}

/// A sentence with a glyph before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Note {
    pub(crate) glyph: Glyph,
    pub(crate) tint: Tint,
    /// The words it starts with, in bold.
    pub(crate) lead: Option<String>,
    pub(crate) text: String,
}

impl Note {
    pub(crate) const fn plain(glyph: Glyph, text: String) -> Self {
        Self {
            glyph,
            tint: Tint::Neutral,
            lead: None,
            text,
        }
    }

    pub(crate) const fn led(glyph: Glyph, tint: Tint, lead: String, text: String) -> Self {
        Self {
            glyph,
            tint,
            lead: Some(lead),
            text,
        }
    }
}
