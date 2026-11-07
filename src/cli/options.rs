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

//! The options of `podokes run`.

use std::time::Duration;

use bench::{
    limit::RunLimit,
    test::{
        Amount, Directions, FileSize, FileSizeSetting, GIB, Kind, MIB, Quick, Rounds,
        SustainedWrite, Test, Workload, Workloads,
    },
};

use crate::words::cli as words;

/// What `podokes run` was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Options {
    /// The test, with its settings.
    pub(crate) test: Test,
    /// The path of the place; the application's own storage without.
    pub(crate) place: Option<String>,
    /// How the run is told.
    pub(crate) output: Output,
}

/// How a run is told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Output {
    /// For people.
    #[default]
    Text,
    /// Lines of JSON.
    Json,
}

/// The settings of all tests, as far as they were given.
#[derive(Default)]
struct Given {
    file_size: Option<FileSizeSetting>,
    rounds: Option<Rounds>,
    directions: Option<Directions>,
    workload: Option<Workload>,
    time: Option<Duration>,
    amount: Option<Amount>,
}

impl Options {
    /// The options in `arguments`.
    ///
    /// # Errors
    ///
    /// What is wrong with them, translated.
    pub(crate) fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut arguments = arguments.iter().map(String::as_str);
        let name = arguments
            .next()
            .filter(|name| !name.starts_with('-'))
            .ok_or_else(words::test_missing)?;
        let (mut place, mut limit, mut output) = (None, None, Output::default());
        let mut given = Given::default();
        while let Some(option) = arguments.next() {
            match option {
                "--json" => output = Output::Json,
                "--reading-only" => given.directions = Some(Directions::ReadingOnly),
                "--place" => place = Some(value(option, arguments.next(), some)?.to_owned()),
                "--limit" => limit = Some(value(option, arguments.next(), run_limit)?),
                "--file-size" => {
                    given.file_size = Some(value(option, arguments.next(), file_size)?);
                }
                "--rounds" => given.rounds = Some(value(option, arguments.next(), rounds)?),
                "--workload" => {
                    given.workload = Some(value(option, arguments.next(), workload)?);
                }
                "--time" => given.time = Some(value(option, arguments.next(), time)?),
                "--amount" => given.amount = Some(value(option, arguments.next(), amount)?),
                _ => return Err(words::unknown(option)),
            }
        }
        Ok(Self {
            test: Test {
                kind: given.kind(name)?,
                limit,
            },
            place,
            output,
        })
    }
}

impl Given {
    /// The test `name` with these settings, which all have to be its own.
    fn kind(self, name: &str) -> Result<Kind, String> {
        let is_for_quick = [
            ("--file-size", self.file_size.is_some()),
            ("--rounds", self.rounds.is_some()),
            ("--reading-only", self.directions.is_some()),
            ("--workload", self.workload.is_some()),
        ];
        let is_for_sustained = [
            ("--time", self.time.is_some()),
            ("--amount", self.amount.is_some()),
        ];
        let refuse = |options: &[(&str, bool)]| {
            options
                .iter()
                .find(|(_, is_given)| *is_given)
                .map_or(Ok(()), |(option, _)| Err(words::not_for(option, name)))
        };
        match name {
            "quick" => {
                refuse(&is_for_sustained)?;
                let usual = Quick::default();
                Ok(Kind::Quick(Quick {
                    file_size: self.file_size.unwrap_or(usual.file_size),
                    rounds: self.rounds.unwrap_or(usual.rounds),
                    directions: self.directions.unwrap_or(usual.directions),
                    workloads: self.workload.map_or(usual.workloads, Workloads::One),
                }))
            }
            "block-sizes" => {
                refuse(&is_for_quick)?;
                refuse(&is_for_sustained)?;
                Ok(Kind::BlockSizes)
            }
            "sustained-write" => {
                refuse(&is_for_quick)?;
                let usual = SustainedWrite::default();
                let write = SustainedWrite::new(
                    self.time.unwrap_or(usual.time()),
                    self.amount.unwrap_or(usual.amount()),
                );
                Ok(Kind::SustainedWrite(write.map_err(words::sustained_write)?))
            }
            _ => Err(words::unknown(name)),
        }
    }
}

/// The value of `option`, read by `read`.
fn value<'text, T>(
    option: &str,
    text: Option<&'text str>,
    read: impl FnOnce(&'text str) -> Option<T>,
) -> Result<T, String> {
    let text = text.ok_or_else(|| words::value_missing(option))?;
    read(text).ok_or_else(|| words::value_wrong(option, text))
}

fn some(text: &str) -> Option<&str> {
    (!text.is_empty()).then_some(text)
}

fn file_size(text: &str) -> Option<FileSizeSetting> {
    if text == "automatic" {
        return Some(FileSizeSetting::Automatic);
    }
    let bytes = size(text)?;
    [
        FileSize::Mib64,
        FileSize::Mib256,
        FileSize::Gib1,
        FileSize::Gib4,
    ]
    .into_iter()
    .find(|size| size.bytes() == bytes)
    .map(FileSizeSetting::Fixed)
}

fn rounds(text: &str) -> Option<Rounds> {
    Rounds::new(text.parse().ok()?)
}

fn workload(text: &str) -> Option<Workload> {
    match text {
        "large-many" => Some(Workload::LargeMany),
        "large-one" => Some(Workload::LargeOne),
        "small-many" => Some(Workload::SmallMany),
        "small-one" => Some(Workload::SmallOne),
        _ => None,
    }
}

/// An amount of a sustained write: a size, or a share of the capacity.
fn amount(text: &str) -> Option<Amount> {
    match text.strip_suffix('%') {
        Some(percent) => percent.parse().ok().map(Amount::ShareOfCapacity),
        None => size(text).map(Amount::Bytes),
    }
}

/// `<size>,<time>`.
fn run_limit(text: &str) -> Option<RunLimit> {
    let (bytes, seconds) = text.split_once(',')?;
    RunLimit::new(size(bytes)?, time(seconds)?)
}

/// A whole number of MiB or GiB.
pub(crate) fn size(text: &str) -> Option<u64> {
    let (number, unit) = [("MiB", MIB), ("GiB", GIB)]
        .into_iter()
        .find_map(|(name, unit)| Some((text.strip_suffix(name)?, unit)))?;
    number
        .parse::<u64>()
        .ok()?
        .checked_mul(unit)
        .filter(|size| *size > 0)
}

/// A whole number of seconds, minutes or hours.
fn time(text: &str) -> Option<Duration> {
    let (number, unit) = [("s", 1), ("m", 60), ("h", 3600)]
        .into_iter()
        .find_map(|(name, unit)| Some((text.strip_suffix(name)?, unit)))?;
    number
        .parse::<u64>()
        .ok()?
        .checked_mul(unit)
        .map(Duration::from_secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &str) -> Result<Options, String> {
        let arguments: Vec<String> = arguments.split_whitespace().map(str::to_owned).collect();
        Options::parse(&arguments)
    }

    fn test(arguments: &str) -> Test {
        parse(arguments).unwrap().test
    }

    #[test]
    fn a_test_has_the_usual_settings_unless_others_are_given() {
        let usual = parse("quick").unwrap();
        assert_eq!(usual.test.kind, Kind::Quick(Quick::default()));
        assert_eq!((usual.test.limit, usual.place), (None, None));
        assert_eq!(usual.output, Output::Text);
        assert_eq!(test("block-sizes").kind, Kind::BlockSizes);
        assert_eq!(
            test("sustained-write").kind,
            Kind::SustainedWrite(SustainedWrite::default())
        );
        let given = "quick --place /mnt/x --file-size 64MiB --rounds 2 --reading-only
            --workload small-one --limit 4GiB,30s --json";
        assert_eq!(
            parse(given),
            Ok(Options {
                test: Test {
                    kind: Kind::Quick(Quick {
                        file_size: FileSizeSetting::Fixed(FileSize::Mib64),
                        rounds: Rounds::new(2).unwrap(),
                        directions: Directions::ReadingOnly,
                        workloads: Workloads::One(Workload::SmallOne),
                    }),
                    limit: RunLimit::new(4 * GIB, Duration::from_secs(30)),
                },
                place: Some("/mnt/x".to_owned()),
                output: Output::Json,
            })
        );
        let write = |time, amount| SustainedWrite::new(time, amount).unwrap();
        assert_eq!(
            test("sustained-write --time 5m --amount 20%").kind,
            Kind::SustainedWrite(write(Duration::from_mins(5), Amount::ShareOfCapacity(20)))
        );
        assert_eq!(
            test("sustained-write --time 1h --amount 512MiB").kind,
            Kind::SustainedWrite(write(Duration::from_hours(1), Amount::Bytes(512 * MIB)))
        );
    }

    #[test]
    fn what_is_wrong_is_refused() {
        for wrong in [
            "",
            "--json",
            "other",
            "quick other",
            "quick --place",
            "quick --file-size 65MiB",
            "quick --file-size 1GB",
            "quick --rounds 0",
            "quick --rounds 10",
            "quick --workload large",
            "quick --time 5m",
            "quick --amount 5%",
            "block-sizes --rounds 2",
            "block-sizes --time 5m",
            "sustained-write --reading-only",
            "sustained-write --time 30s",
            "sustained-write --time 241m",
            "sustained-write --amount 95%",
            "sustained-write --amount 0%",
            "quick --limit 4GiB",
            "quick --limit 4GiB,30",
            "quick --limit 30s,4GiB",
            "quick --limit 4GiB,0s",
            "quick --limit 99999999999999GiB,30s",
            "quick --quiet",
        ] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
    }
}
