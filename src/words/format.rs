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

//! Numbers as Podokes writes them (docs/internal/ui.md, "Number and duration formats").

use std::time::Duration;

use bench::speed::Speed;

use crate::i18n::gettext_f;

/// What stands for a value that is missing.
pub(crate) const NOTHING: &str = "—";

/// `text` that comes from outside, such as the path of a place, as it can stand in a sentence: a
/// character that would move the cursor, start a new line or turn the direction of the text around is
/// written as its escape, so a name never changes what is said around it.
pub(crate) fn printable(text: &str) -> String {
    text.chars().fold(
        String::with_capacity(text.len()),
        |mut printed, character| {
            if is_disruptive(character) {
                printed.extend(character.escape_default());
            } else {
                printed.push(character);
            }
            printed
        },
    )
}

/// `text` whose units are not torn apart at their slash when a line ends there.
pub(crate) fn unbroken(text: &str) -> String {
    text.replace("B/s", "B/\u{2060}s")
        .replace("b/s", "b/\u{2060}s")
}

/// `text` that is read from left to right in every language, as two numbers with a dash between them.
pub(crate) fn left_to_right(text: &str) -> String {
    format!("\u{2066}{text}\u{2069}")
}

/// Whether `character` controls a terminal, a line or the direction of the text.
fn is_disruptive(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{61c}'
                | '\u{200e}'
                | '\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}'
        )
}

/// A speed in MB/s, without the unit: whole from 100 on, one decimal from 1 on, two significant digits
/// below.
pub(crate) fn speed(bytes_per_second: u64) -> String {
    match bytes_per_second {
        0 => "0".to_owned(),
        1..9_950 => format!("0.{:04}", (bytes_per_second + 50) / 100),
        9_950..99_500 => format!("0.{:03}", (bytes_per_second + 500) / 1_000),
        99_500..995_000 => format!("0.{:02}", (bytes_per_second + 5_000) / 10_000),
        995_000..99_950_000 => tenths((bytes_per_second + 50_000) / 100_000),
        _ => grouped((bytes_per_second.saturating_add(500_000)) / 1_000_000),
    }
}

/// An amount of data: two significant digits below 1 GB, one decimal below 10 GB, whole from there on.
pub(crate) fn amount(bytes: u64) -> String {
    match bytes {
        0..950_000 => format!("{} kB", bytes.div_ceil(1_000)),
        950_000..9_950_000 => format!("{} MB", tenths((bytes + 50_000) / 100_000)),
        9_950_000..99_500_000 => format!("{} MB", (bytes + 500_000) / 1_000_000),
        99_500_000..995_000_000 => format!("{} MB", (bytes + 5_000_000) / 10_000_000 * 10),
        995_000_000..9_950_000_000 => {
            format!("{} GB", tenths((bytes + 50_000_000) / 100_000_000))
        }
        _ => format!(
            "{} GB",
            grouped((bytes.saturating_add(500_000_000)) / 1_000_000_000)
        ),
    }
}

/// The size of a test file or of a request, which are powers of two.
pub(crate) fn binary_size(bytes: u64) -> String {
    const KIB: u64 = 1 << 10;
    const MIB: u64 = 1 << 20;
    const GIB: u64 = 1 << 30;
    match bytes {
        GIB.. if bytes.is_multiple_of(GIB) => format!("{} GiB", bytes / GIB),
        MIB.. if bytes.is_multiple_of(MIB) => format!("{} MiB", bytes / MIB),
        _ => format!("{} KiB", bytes / KIB),
    }
}

/// The size of a test file, which may have been cut short.
pub(crate) fn file_size(bytes: u64) -> String {
    if bytes >= 1 << 20 && bytes.is_multiple_of(1 << 20) {
        binary_size(bytes)
    } else {
        amount(bytes)
    }
}

/// The size of a drive or a filesystem, or what is free there: in GB from 100 MB on, in TB from 1 TB on,
/// with one decimal below 100 unless it is zero.
pub(crate) fn capacity(bytes: u64) -> String {
    capacity_by(bytes, |bytes, unit| bytes.saturating_add(unit / 2) / unit)
}

/// An amount that is needed: as [`capacity`], but never rounded down.
pub(crate) fn capacity_at_least(bytes: u64) -> String {
    capacity_by(bytes, u64::div_ceil)
}

fn capacity_by(bytes: u64, count: fn(u64, u64) -> u64) -> String {
    const GB: u64 = 1_000_000_000;
    let (unit, name) = match bytes {
        0..100_000_000 => return amount(bytes),
        100_000_000..999_500_000_000 => (GB, "GB"),
        _ => (1_000 * GB, "TB"),
    };
    let in_tenths = count(bytes, unit / 10);
    let number = if in_tenths >= 1_000 {
        grouped(count(bytes, unit))
    } else if in_tenths.is_multiple_of(10) {
        (in_tenths / 10).to_string()
    } else {
        tenths(in_tenths)
    };
    format!("{number} {name}")
}

/// A time in seconds and minutes.
pub(crate) fn duration(time: Duration) -> String {
    let seconds = (time + Duration::from_millis(500)).as_secs();
    let (minutes, rest) = (seconds / 60, seconds % 60);
    let (minutes, padded) = (minutes.to_string(), format!("{rest:02}"));
    if seconds < 60 {
        // Translators: a time in seconds.
        gettext_f("{seconds} s", &[("seconds", &rest.to_string())])
    } else if rest == 0 {
        // Translators: a time in minutes.
        gettext_f("{minutes} min", &[("minutes", &minutes)])
    } else {
        // Translators: a time in minutes and seconds.
        gettext_f(
            "{minutes} min {seconds} s",
            &[("minutes", &minutes), ("seconds", &padded)],
        )
    }
}

/// How many requests there are in a second: whole from 100 on, with one decimal below.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "it is no negative number, and one too large for a u64 is no answer of fio"
)]
pub(crate) fn operations(per_second: f64) -> String {
    if per_second < 99.95 {
        tenths((per_second * 10.0).round() as u64)
    } else {
        grouped(per_second.round() as u64)
    }
}

/// How long a request takes: at most three digits, in the unit that fits.
pub(crate) fn latency(seconds: f64) -> String {
    let micros = seconds * 1e6;
    if micros < 9.95 {
        format!("{micros:.1} µs")
    } else if micros < 999.5 {
        format!("{micros:.0} µs")
    } else if micros < 99_950.0 {
        format!("{:.1} ms", micros / 1e3)
    } else if micros < 999_500.0 {
        format!("{:.0} ms", micros / 1e3)
    } else {
        format!("{seconds:.1} s")
    }
}

/// The half minutes that are nearest to `time`.
pub(crate) const fn half_minutes(time: Duration) -> u64 {
    (time.as_secs() + 15) / 30
}

/// The mean speed of `bytes` in `time`, without the unit.
pub(crate) fn mean_speed(bytes: u64, time: Duration) -> String {
    Speed::of(bytes, time).map_or_else(|| NOTHING.to_owned(), |mean| speed(mean.bytes_per_second()))
}

/// The number of an amount on an axis in GB or in MB, of which it is a tenth or a whole one.
pub(crate) fn count_of(bytes: u64, is_in_gb: bool) -> String {
    if !is_in_gb {
        return grouped(bytes / 1_000_000);
    }
    let in_tenths = bytes / 100_000_000;
    if in_tenths.is_multiple_of(10) {
        grouped(in_tenths / 10)
    } else {
        tenths(in_tenths)
    }
}

/// An amount that is a round number of MB, which is not rounded: "250 MB", "1.25 GB", "10 GB".
pub(crate) fn round_amount(bytes: u64) -> String {
    let megabytes = bytes / 1_000_000;
    if megabytes < 1_000 {
        return format!("{megabytes} MB");
    }
    let (whole, rest) = (megabytes / 1_000, megabytes % 1_000);
    let rest = format!("{rest:03}");
    let rest = rest.trim_end_matches('0');
    if rest.is_empty() {
        format!("{} GB", grouped(whole))
    } else {
        format!("{}.{rest} GB", grouped(whole))
    }
}

fn tenths(tenths: u64) -> String {
    format!("{}.{}", tenths / 10, tenths % 10)
}

fn grouped(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_have_the_digits_that_say_something() {
        for (count, text) in [
            (0.0, "0.0"),
            (7.24, "7.2"),
            (99.94, "99.9"),
            (99.96, "100"),
            (163_204.4, "163,204"),
        ] {
            assert_eq!(operations(count), text);
        }
        for (seconds, text) in [
            (0.000_004_2, "4.2 µs"),
            (0.000_195_7, "196 µs"),
            (0.000_999_6, "1.0 ms"),
            (0.002_14, "2.1 ms"),
            (0.248, "248 ms"),
            (1.24, "1.2 s"),
        ] {
            assert_eq!(latency(seconds), text);
        }
    }

    #[test]
    fn a_unit_stays_in_one_line() {
        assert_eq!(
            unbroken("5 Gb/s, 40 MB/s"),
            "5 Gb/\u{2060}s, 40 MB/\u{2060}s"
        );
        assert_eq!(unbroken("and/so"), "and/so");
    }

    #[test]
    fn a_name_cannot_change_the_text_around_it() {
        assert_eq!(printable("/media/Dati è 数"), "/media/Dati è 数");
        assert_eq!(
            printable("a\u{1b}[2Kb\nVerified\u{202e}c\u{2069}\u{9b}"),
            "a\\u{1b}[2Kb\\nVerified\\u{202e}c\\u{2069}\\u{9b}"
        );
    }

    #[test]
    fn a_speed_has_the_digits_that_say_something() {
        for (bytes, text) in [
            (0, "0"),
            (3_100, "0.0031"),
            (31_000, "0.031"),
            (620_000, "0.62"),
            (994_999, "0.99"),
            (995_000, "1.0"),
            (55_300_000, "55.3"),
            (99_949_999, "99.9"),
            (99_950_000, "100"),
            (3_325_400_000, "3,325"),
            (12_345_678_000_000, "12,345,678"),
        ] {
            assert_eq!(speed(bytes), text, "{bytes}");
        }
    }

    #[test]
    fn an_amount_is_as_long_as_it_has_to_be() {
        for (bytes, text) in [
            (0, "0 kB"),
            (4_096, "5 kB"),
            (1_048_576, "1.0 MB"),
            (33_554_432, "34 MB"),
            (184_000_000, "180 MB"),
            (994_999_999, "990 MB"),
            (995_000_000, "1.0 GB"),
            (1_600_000_000, "1.6 GB"),
            (9_950_000_000, "10 GB"),
            (1_234_000_000_000, "1,234 GB"),
        ] {
            assert_eq!(amount(bytes), text, "{bytes}");
        }
        assert_eq!(binary_size(4 << 10), "4 KiB");
        assert_eq!(binary_size(16 << 20), "16 MiB");
        assert_eq!(binary_size(1 << 30), "1 GiB");
    }

    #[test]
    fn a_capacity_is_short_and_what_is_needed_is_not_rounded_down() {
        for (bytes, text) in [
            (34_000_000, "34 MB"),
            (400_000_000, "0.4 GB"),
            (15_510_000_000, "15.5 GB"),
            (64_000_000_000, "64 GB"),
            (99_960_000_000, "100 GB"),
            (771_200_000_000, "771 GB"),
            (999_700_000_000, "1 TB"),
            (2_600_000_000_000, "2.6 TB"),
            (4_000_787_030_016, "4 TB"),
        ] {
            assert_eq!(capacity(bytes), text, "{bytes}");
        }
        assert_eq!(capacity(1_310_000_000), "1.3 GB");
        assert_eq!(capacity_at_least(1_310_000_000), "1.4 GB");
        assert_eq!(capacity_at_least(99_910_000_000), "100 GB");
        assert_eq!(file_size(1 << 30), "1 GiB");
        assert_eq!(file_size(4), "1 kB");
    }

    #[test]
    fn a_time_is_rounded_to_seconds() {
        for (milliseconds, text) in [
            (400, "0 s"),
            (48_000, "48 s"),
            (59_600, "1 min"),
            (94_000, "1 min 34 s"),
            (125_000, "2 min 05 s"),
        ] {
            assert_eq!(duration(Duration::from_millis(milliseconds)), text);
        }
    }
}
