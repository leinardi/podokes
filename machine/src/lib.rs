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

//! What Podokes knows about the computer, read without privileges: the places a test can run in, the
//! drives behind them, their links and counters, the power source and the processor load.
//!
//! Every reader takes the directory that stands for `/`, so that a recorded tree is as good as a live
//! one. The crate starts no process, writes nothing, and depends on neither GLib nor GTK
//! (docs/architecture.md, "The `machine` crate").
