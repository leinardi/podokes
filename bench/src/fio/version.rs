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

use std::{fmt, str::FromStr};

use crate::schedule::FioVersion;

/// The text is not what `fio --version` prints.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("not a version of fio")]
pub struct ParseFioVersionError;

impl FromStr for FioVersion {
    type Err = ParseFioVersionError;

    /// Reads "fio-3.43", also with what a build between two releases adds: "fio-3.43-12-g1a2b3c".
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let numbers = text
            .trim()
            .strip_prefix("fio-")
            .and_then(|version| version.split('-').next())
            .ok_or(ParseFioVersionError)?;
        let mut numbers = numbers.split('.').map(str::parse);
        match (numbers.next(), numbers.next()) {
            (Some(Ok(major)), Some(Ok(minor))) => Ok(Self { major, minor }),
            _ => Err(ParseFioVersionError),
        }
    }
}

impl fmt::Display for FioVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}", self.major, self.minor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_version_is_read() {
        let version = |major, minor| Ok(FioVersion { major, minor });
        assert_eq!("fio-3.43\n".parse(), version(3, 43));
        assert_eq!("fio-3.41-12-g1a2b3c".parse(), version(3, 41));
        assert_eq!("fio-4.0.1".parse(), version(4, 0));
        for text in ["", "fio", "fio-", "fio-3", "3.43", "fio-x.y"] {
            assert_eq!(
                text.parse::<FioVersion>(),
                Err(ParseFioVersionError),
                "{text}"
            );
        }
    }
}
