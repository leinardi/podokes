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

//! The note of a result while it is typed, without GTK (ui.md, "Result dialog"): when it is written, and that nothing
//! that closes the dialog drops it silently.

use bench::record::clean_note;

/// What the dialog has to do next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Next {
    /// Nothing.
    Stay,
    /// It writes this text, and says what came of it.
    Write(String),
    /// It closes.
    Leave,
    /// It asks what to do with the text, which could not be written.
    Ask,
    /// It says that the text could not be written, and stays open.
    Tell,
}

/// The note.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Draft {
    /// What is in the field.
    text: String,
    /// What is in the history.
    saved: String,
    /// What is being written.
    writing: Option<String>,
    /// Whether the text has to be written once that is done.
    is_due: bool,
    /// Whether the dialog closes once nothing is left to write.
    is_leaving: bool,
}

impl Draft {
    /// That of a result with the note `saved`.
    #[cfg(test)]
    fn new(saved: &str) -> Self {
        let mut draft = Self::default();
        draft.follow(saved);
        draft
    }

    /// Whether something would be lost if the dialog was gone now.
    pub(crate) fn is_unsaved(&self) -> bool {
        self.writing.is_some() || self.has_news()
    }

    fn has_news(&self) -> bool {
        clean_note(&self.text) != self.saved
    }

    /// The field has another text. Gives whether that is to be written a little later.
    pub(crate) fn typed(&mut self, text: &str) -> bool {
        text.clone_into(&mut self.text);
        self.has_news() || self.writing.is_some()
    }

    /// Nothing was typed for a while.
    pub(crate) fn rested(&mut self) -> Next {
        self.write()
    }

    fn write(&mut self) -> Next {
        if self.writing.is_some() {
            self.is_due = true;
            return Next::Stay;
        }
        self.is_due = false;
        if !self.has_news() {
            return if self.is_leaving {
                Next::Leave
            } else {
                Next::Stay
            };
        }
        let text = clean_note(&self.text);
        self.writing = Some(text.clone());
        Next::Write(text)
    }

    /// The text that was to be written is in the history, or is not.
    pub(crate) fn written(&mut self, is_saved: bool) -> Next {
        let Some(text) = self.writing.take() else {
            return Next::Stay;
        };
        if !is_saved {
            self.is_due = false;
            return if self.is_leaving {
                Next::Ask
            } else {
                Next::Tell
            };
        }
        self.saved = text;
        if self.is_leaving || self.is_due {
            self.write()
        } else {
            Next::Stay
        }
    }

    /// The dialog is to close.
    pub(crate) fn leave(&mut self) -> Next {
        self.is_leaving = true;
        self.write()
    }

    /// Whether it waits for the text to be written.
    pub(crate) const fn is_leaving(&self) -> bool {
        self.is_leaving
    }

    /// The dialog stays, with the text.
    pub(crate) const fn keep(&mut self) {
        self.is_leaving = false;
    }

    /// The text is given up.
    pub(crate) fn discard(&mut self) -> Next {
        self.text.clone_from(&self.saved);
        Next::Leave
    }

    /// The history says that the note is `saved`. Gives whether the field has to show that: not while there is a text
    /// that is not written.
    pub(crate) fn follow(&mut self, saved: &str) -> bool {
        if self.is_unsaved() || self.saved == saved {
            return false;
        }
        saved.clone_into(&mut self.saved);
        saved.clone_into(&mut self.text);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(text: &str) -> Next {
        Next::Write(text.to_owned())
    }

    #[test]
    fn a_text_is_written_once_nobody_types_any_more() {
        let mut draft = Draft::new("old");
        assert!(!draft.is_unsaved());
        assert!(draft.typed("new"));
        assert!(draft.is_unsaved());
        assert_eq!(draft.rested(), write("new"));
        assert!(draft.is_unsaved(), "it is not there yet");
        assert_eq!(draft.written(true), Next::Stay);
        assert!(!draft.is_unsaved());
        // What the history drops of it is no news.
        assert!(!draft.typed(" new\u{202e} "));
        assert_eq!(draft.rested(), Next::Stay);
        assert_eq!(draft.leave(), Next::Leave);
    }

    #[test]
    fn what_is_typed_while_a_text_is_written_follows_it() {
        let mut draft = Draft::new("");
        draft.typed("one");
        assert_eq!(draft.rested(), write("one"));
        assert!(draft.typed("two"));
        assert_eq!(draft.rested(), Next::Stay, "one after the other");
        assert_eq!(draft.written(true), write("two"));
        // Back to what is being written: that alone is there in the end.
        assert!(draft.typed("one"));
        assert_eq!(draft.rested(), Next::Stay);
        assert_eq!(draft.written(true), write("one"));
        assert_eq!(draft.written(true), Next::Stay);
        assert!(!draft.is_unsaved());
        // Without a rest it waits for that.
        draft.typed("three");
        assert_eq!(draft.rested(), write("three"));
        draft.typed("four");
        assert_eq!(draft.written(true), Next::Stay);
        assert!(draft.is_unsaved());
        assert_eq!(draft.rested(), write("four"));
    }

    #[test]
    fn whoever_leaves_waits_for_the_last_text() {
        let mut draft = Draft::new("");
        draft.typed("one");
        assert_eq!(draft.rested(), write("one"));
        draft.typed("two");
        assert_eq!(draft.leave(), Next::Stay);
        assert!(draft.is_leaving());
        assert_eq!(draft.written(true), write("two"));
        assert_eq!(draft.written(true), Next::Leave);
    }

    #[test]
    fn a_text_that_is_refused_is_lost_only_when_the_user_says_so() {
        let mut draft = Draft::new("old");
        draft.typed("new");
        assert_eq!(draft.rested(), write("new"));
        assert_eq!(draft.written(false), Next::Tell);
        assert!(draft.is_unsaved());
        for _ in 0..2 {
            assert_eq!(draft.leave(), write("new"));
            assert_eq!(draft.written(false), Next::Ask);
        }
        draft.keep();
        assert!(!draft.is_leaving() && draft.is_unsaved());
        assert_eq!(draft.leave(), write("new"));
        assert_eq!(draft.written(true), Next::Leave);

        let mut draft = Draft::new("old");
        draft.typed("new");
        assert_eq!(draft.leave(), write("new"));
        assert_eq!(draft.written(false), Next::Ask);
        assert_eq!(draft.discard(), Next::Leave);
        assert!(!draft.is_unsaved());
    }

    #[test]
    fn a_note_of_another_window_does_not_replace_what_is_typed() {
        let mut draft = Draft::new("old");
        assert!(!draft.follow("old"));
        assert!(draft.follow("theirs"));
        assert!(!draft.is_unsaved());
        draft.typed("mine");
        assert!(!draft.follow("again"));
        assert_eq!(draft.rested(), write("mine"));
        assert!(!draft.follow("again"));
        assert_eq!(draft.written(true), Next::Stay);
        assert!(draft.follow("again"));
    }
}
