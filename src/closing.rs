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

//! Closing the window while a test runs, without GTK (ui.md, "Closing the window"). The window closes at
//! once when nothing runs. Else it asks, also while the test is stopping, and after "Stop and Close" it
//! stays until the worker of the test has returned: only then is the test file removed and the record
//! complete.

/// What a request to close the window leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Close {
    /// It closes.
    Now,
    /// "Stop the Test?" is asked.
    Ask,
    /// Nothing: it is asked already, or closes once the test has ended.
    Wait,
}

/// What the user answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// "Keep Testing".
    KeepTesting,
    /// "Stop and Close".
    StopAndClose,
}

/// Where closing the window stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Closing {
    /// Nobody wants to close it.
    #[default]
    Open,
    /// The question is on the screen.
    Asked,
    /// It closes once the test has ended.
    WhenEnded,
}

impl Closing {
    /// The window was asked to close, while the worker of a test `is_testing` or while none is there.
    pub(crate) fn request(&mut self, is_testing: bool) -> Close {
        if !is_testing {
            return Close::Now;
        }
        match self {
            Self::Open => {
                *self = Self::Asked;
                Close::Ask
            }
            Self::Asked | Self::WhenEnded => Close::Wait,
        }
    }

    /// The question was answered. Gives whether the test has to be stopped.
    pub(crate) fn answer(&mut self, answer: Answer) -> bool {
        *self = match answer {
            Answer::KeepTesting => Self::Open,
            Answer::StopAndClose => Self::WhenEnded,
        };
        *self == Self::WhenEnded
    }

    /// The worker of the test has returned. Gives whether the window closes now. A question that is still
    /// on the screen has nothing left to ask.
    pub(crate) fn test_ended(&mut self) -> bool {
        std::mem::take(self) == Self::WhenEnded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_test_the_window_closes() {
        assert_eq!(Closing::default().request(false), Close::Now);
    }

    #[test]
    fn stop_and_close_waits_for_the_worker() {
        let mut closing = Closing::default();
        assert_eq!(closing.request(true), Close::Ask);
        assert_eq!(closing.request(true), Close::Wait, "asked already");
        assert!(closing.answer(Answer::StopAndClose));
        assert_eq!(closing.request(true), Close::Wait, "not asked twice");
        assert!(closing.test_ended());
        assert_eq!(closing.request(false), Close::Now);
    }

    #[test]
    fn keep_testing_leaves_the_window_open_after_the_test() {
        let mut closing = Closing::default();
        assert_eq!(closing.request(true), Close::Ask);
        assert!(!closing.answer(Answer::KeepTesting));
        assert_eq!(
            closing.request(true),
            Close::Ask,
            "a later request asks again"
        );
        assert!(!closing.answer(Answer::KeepTesting));
        assert!(!closing.test_ended());
    }

    #[test]
    fn a_test_that_ends_before_the_answer_leaves_the_window_open() {
        let mut closing = Closing::default();
        assert_eq!(closing.request(true), Close::Ask);
        assert!(!closing.test_ended());
        assert_eq!(closing, Closing::Open);
    }
}
