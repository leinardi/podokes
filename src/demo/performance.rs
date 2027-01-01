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

//! How fast the drives of the demo are: the values of the prototype (`DRV` in
//! `art/prototype/Main.dc.html`), in whole kB/s and thousandths, so that every run of the demo gives the
//! same.

use bench::{state::Direction, test::Workload};

use super::hardware::PlaceId;

/// The repeats of a value.
#[derive(Clone, Copy, Debug)]
pub(super) enum Repeats {
    /// Around a median in kB/s, at most so many thousandths of it away.
    Around(u64, u64),
    /// Five that lie apart, in kB/s.
    These([u64; 5]),
}

impl Repeats {
    /// The repeat of `round`, from 1, in kB/s. That of the third is the median of five.
    pub(super) fn of(self, round: u8) -> u64 {
        /// Where the repeats lie, in thousandths of the way from the median to its bounds.
        const PATTERN: [i64; 5] = [-400, 700, 0, -1_000, 1_000];
        let index = usize::from(round.saturating_sub(1)) % 5;
        match self {
            Self::Around(median, spread) => sway(median, spread, PATTERN[index]),
            Self::These(repeats) => repeats[index],
        }
    }
}

/// `speed` moved by `share` thousandths of `spread` thousandths.
pub(super) fn sway(speed: u64, spread: u64, share: i64) -> u64 {
    let part = speed.saturating_mul(spread) / 1_000 * share.unsigned_abs() / 1_000;
    if share < 0 {
        speed.saturating_sub(part)
    } else {
        speed.saturating_add(part)
    }
}

/// A workload.
#[derive(Clone, Copy, Debug)]
pub(super) struct Cell {
    pub(super) reading: Repeats,
    pub(super) writing: Repeats,
    /// Writing to a normal file of Btrfs, in kB/s.
    pub(super) normal_files: Option<u64>,
}

const fn cell(reading: Repeats, writing: Repeats) -> Cell {
    Cell {
        reading,
        writing,
        normal_files: None,
    }
}

/// The speed over the block size.
#[derive(Clone, Copy, Debug)]
pub(super) struct Curve {
    /// With 4 KiB, in kB/s.
    pub(super) least: u64,
    /// At most, in kB/s.
    pub(super) most: u64,
    /// The block size in KiB with which two thirds of the way are done.
    pub(super) two_thirds: u64,
}

impl Curve {
    const fn new(least: u64, most: u64, two_thirds: u64) -> Self {
        Self {
            least,
            most,
            two_thirds,
        }
    }

    /// The speed with blocks of `block_size` bytes, in kB/s.
    pub(super) const fn at(self, block_size: u64) -> u64 {
        let way = block_size / 1_024 - 4;
        // Twice the way, so that the half of the two thirds is whole.
        self.least + (self.most - self.least) * 2 * way / (2 * way + self.two_thirds)
    }
}

/// How the speed of a sustained write goes.
#[derive(Clone, Copy, Debug)]
pub(super) enum Course {
    /// It stays, in kB/s.
    Steady(u64),
    /// It falls after an amount in MB, from one speed to another in kB/s.
    Drops(u64, u64, u64),
}

/// How fast a drive is.
#[derive(Clone, Copy, Debug)]
pub(super) struct Performance {
    /// The writing of the test file, in kB/s.
    pub(super) file: u64,
    /// The workloads in the order of [`Workload::LargeMany`] to [`Workload::SmallOne`].
    pub(super) cells: [Cell; 4],
    pub(super) curve_reading: Curve,
    pub(super) curve_writing: Curve,
    /// How far the repeats of a block size are apart, in thousandths.
    pub(super) curve_spread: u64,
    pub(super) sustained: Course,
    /// How far the live value swings, in thousandths.
    pub(super) swing: u64,
    /// How much longer than the mean 99 % of the requests take at most, in tenths.
    pub(super) latency_99: u32,
    /// Where the processor limits "small pieces, many at once".
    pub(super) limited_by_processor: &'static [Direction],
}

impl Performance {
    pub(super) const fn cell(&self, workload: Workload) -> &Cell {
        let [large_many, large_one, small_many, small_one] = &self.cells;
        match workload {
            Workload::LargeMany => large_many,
            Workload::LargeOne => large_one,
            Workload::SmallMany => small_many,
            Workload::SmallOne => small_one,
        }
    }
}

/// How fast the drive of `place` is there. One that cannot be tested is like the laptop's, which never shows.
pub(super) const fn of(place: PlaceId) -> &'static Performance {
    match place {
        PlaceId::Home | PlaceId::Steam => &FAST_SSD,
        PlaceId::SataSsd => &SATA_SSD,
        PlaceId::UsbSsd => &USB_SSD,
        PlaceId::Stick => &STICK,
        PlaceId::HardDisk => &HARD_DISK,
        PlaceId::FPool => &POOL,
        PlaceId::FShare => &SHARE,
        PlaceId::Folder => &FOLDER,
        PlaceId::Scratch => &NEWEST_SSD,
        PlaceId::Laptop
        | PlaceId::GFull
        | PlaceId::GReadOnly
        | PlaceId::GNotMounted
        | PlaceId::GNoAccess => &LAPTOP,
    }
}

use Repeats::{Around, These};

const FAST_SSD: Performance = Performance {
    file: 1_074_000,
    cells: [
        cell(Around(3_325_000, 12), Around(3_532_000, 10)),
        cell(Around(2_096_000, 15), Around(2_344_000, 12)),
        cell(Around(669_000, 20), Around(303_000, 30)),
        cell(Around(70_000, 30), Around(158_000, 25)),
    ],
    curve_reading: Curve::new(180_000, 3_320_000, 300),
    curve_writing: Curve::new(160_000, 3_520_000, 260),
    curve_spread: 20,
    sustained: Course::Drops(100_000, 3_380_000, 1_550_000),
    swing: 20,
    latency_99: 22,
    limited_by_processor: &[Direction::Reading],
};

/// The fast SSD with a value that varies a lot.
pub(super) const VARYING_SSD: Performance = Performance {
    cells: [
        FAST_SSD.cells[0],
        cell(
            Around(2_096_000, 15),
            These([2_344_000, 1_180_000, 2_351_000, 1_190_000, 2_360_000]),
        ),
        FAST_SSD.cells[2],
        FAST_SSD.cells[3],
    ],
    ..FAST_SSD
};

const NEWEST_SSD: Performance = Performance {
    file: 4_300_000,
    cells: [
        cell(Around(14_722_000, 10), Around(13_408_000, 12)),
        cell(Around(9_870_000, 15), Around(10_940_000, 12)),
        cell(Around(1_184_000, 20), Around(967_000, 30)),
        cell(Around(86_900, 30), Around(230_000, 25)),
    ],
    curve_reading: Curve::new(220_000, 14_700_000, 400),
    curve_writing: Curve::new(240_000, 13_400_000, 360),
    curve_spread: 20,
    sustained: Course::Drops(400_000, 13_000_000, 1_900_000),
    swing: 20,
    latency_99: 20,
    limited_by_processor: &[Direction::Reading, Direction::Writing],
};

const SATA_SSD: Performance = Performance {
    file: 537_000,
    cells: [
        cell(Around(548_000, 10), Around(502_000, 12)),
        cell(
            Around(456_000, 15),
            These([509_000, 258_000, 512_000, 255_000, 515_000]),
        ),
        cell(Around(367_000, 20), Around(330_000, 30)),
        cell(Around(31_000, 30), Around(85_000, 40)),
    ],
    curve_reading: Curve::new(60_000, 550_000, 120),
    curve_writing: Curve::new(55_000, 505_000, 128),
    curve_spread: 20,
    sustained: Course::Steady(465_000),
    swing: 20,
    latency_99: 25,
    limited_by_processor: &[],
};

const USB_SSD: Performance = Performance {
    file: 268_000,
    cells: [
        Cell {
            normal_files: Some(260_000),
            ..cell(Around(470_000, 12), Around(463_000, 12))
        },
        Cell {
            normal_files: Some(235_000),
            ..cell(Around(414_000, 15), Around(420_000, 15))
        },
        Cell {
            normal_files: Some(40_000),
            ..cell(Around(207_000, 20), Around(178_000, 30))
        },
        Cell {
            normal_files: Some(15_000),
            ..cell(Around(25_000, 30), Around(70_000, 40))
        },
    ],
    curve_reading: Curve::new(45_000, 472_000, 140),
    curve_writing: Curve::new(40_000, 465_000, 150),
    curve_spread: 20,
    sustained: Course::Steady(465_000),
    swing: 30,
    latency_99: 28,
    limited_by_processor: &[],
};

const STICK: Performance = Performance {
    file: 19_500,
    cells: [
        cell(Around(19_000, 40), Around(13_000, 50)),
        cell(Around(18_000, 40), Around(12_000, 60)),
        cell(Around(4_200, 60), Around(31, 100)),
        cell(Around(3_100, 50), Around(22, 120)),
    ],
    curve_reading: Curve::new(3_800, 19_500, 64),
    curve_writing: Curve::new(1_200, 13_500, 192),
    curve_spread: 50,
    sustained: Course::Drops(180, 20_000, 7_500),
    swing: 160,
    latency_99: 40,
    limited_by_processor: &[],
};

const HARD_DISK: Performance = Performance {
    file: 107_000,
    cells: [
        cell(Around(95_000, 180), Around(111_000, 60)),
        cell(Around(111_000, 100), Around(108_000, 60)),
        cell(Around(600, 50), Around(1_200, 80)),
        cell(Around(600, 50), Around(1_100, 80)),
    ],
    curve_reading: Curve::new(28_000, 108_000, 48),
    curve_writing: Curve::new(30_000, 110_000, 40),
    curve_spread: 80,
    sustained: Course::Steady(105_000),
    swing: 140,
    latency_99: 35,
    limited_by_processor: &[],
};

const POOL: Performance = Performance {
    file: 1_074_000,
    cells: [
        cell(Around(2_970_000, 20), Around(1_400_000, 30)),
        cell(Around(1_850_000, 20), Around(1_100_000, 30)),
        cell(Around(567_000, 20), Around(160_000, 40)),
        cell(Around(410_000, 30), Around(45_000, 50)),
    ],
    curve_reading: Curve::new(160_000, 2_980_000, 320),
    curve_writing: Curve::new(120_000, 1_400_000, 300),
    curve_spread: 30,
    sustained: Course::Steady(1_350_000),
    swing: 30,
    latency_99: 25,
    limited_by_processor: &[],
};

const SHARE: Performance = Performance {
    file: 107_000,
    cells: [
        cell(Around(112_000, 30), Around(108_000, 30)),
        cell(Around(105_000, 40), Around(98_000, 40)),
        cell(Around(9_500, 60), Around(4_800, 60)),
        cell(Around(2_100, 60), Around(1_300, 80)),
    ],
    curve_reading: Curve::new(12_000, 112_000, 96),
    curve_writing: Curve::new(8_000, 108_000, 96),
    curve_spread: 40,
    sustained: Course::Steady(108_000),
    swing: 60,
    latency_99: 30,
    limited_by_processor: &[],
};

/// A's home through the service that shows a picked folder, which slows small transfers down by more than
/// half.
const FOLDER: Performance = Performance {
    cells: [
        cell(Around(3_160_000, 15), Around(3_350_000, 15)),
        cell(Around(1_680_000, 20), Around(1_870_000, 20)),
        cell(Around(230_000, 30), Around(118_000, 40)),
        cell(Around(24_000, 40), Around(41_000, 40)),
    ],
    limited_by_processor: &[],
    ..FAST_SSD
};

const LAPTOP: Performance = Performance {
    file: 1_074_000,
    cells: [
        cell(Around(2_280_000, 15), Around(1_640_000, 20)),
        cell(Around(1_510_000, 20), Around(1_390_000, 20)),
        cell(Around(498_000, 30), Around(356_000, 30)),
        cell(Around(52_000, 30), Around(131_000, 30)),
    ],
    curve_reading: Curve::new(150_000, 2_290_000, 260),
    curve_writing: Curve::new(130_000, 1_650_000, 240),
    curve_spread: 20,
    sustained: Course::Drops(20_000, 1_600_000, 380_000),
    swing: 20,
    latency_99: 22,
    limited_by_processor: &[Direction::Reading],
};
