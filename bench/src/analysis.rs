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

//! What the values of a test say: their median and range, how two results compare, the full speed of
//! a curve of block sizes, the course of a sustained write, and what may disturb a test that has not
//! started (docs/architecture.md, "Verification and analysis").

mod comparison;
mod course;
mod repeats;
mod warnings;

pub(crate) use self::course::total;
pub use self::{
    comparison::{Comparable, ComparedValue, RunReason, Tally, ValueReason},
    course::{Course, Drop, JUDGED_FROM, course, ends_slow, is_uneven},
    repeats::{Comparison, Summary, Verdict, compare, full_speed},
    warnings::{Load, Power, WATCHED, Warning, warnings},
};
