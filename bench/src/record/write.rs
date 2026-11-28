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

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write as _},
    path::{Path, PathBuf},
    time::Duration,
};

use super::{FORMAT, JOURNAL, LIVE, RESULT, RUN, ResultFile, RunInfo, TRACE, TRACE_HEADER};
use crate::{
    event::{EventKind, RunEvent},
    files::{make_directory, replace},
    lock::Lock,
    state::RunState,
};

/// How long the speeds wait before they are written, unless a step ends first.
const TRACE_FLUSH: Duration = Duration::from_secs(5);

/// When a recorder may write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timing {
    /// Always: the record is not on the drive under test.
    Always,
    /// Only between two steps: the record is on the drive under test, or that is not known. What
    /// happens during a step waits in memory.
    BetweenSteps,
}

/// The record of the run that goes on.
#[derive(Debug)]
pub struct Recorder {
    directory: PathBuf,
    timing: Timing,
    journal: File,
    trace: File,
    /// Lines that are not written yet.
    waiting_journal: Vec<u8>,
    waiting_trace: Vec<u8>,
    trace_written: Duration,
    step: Option<usize>,
    state: RunState,
    _live: Lock,
}

impl Recorder {
    /// Makes the record of the run `info` in the directory `runs`, which is made if needed.
    ///
    /// # Errors
    ///
    /// The I/O error of any step, also when there is a record of this run.
    pub fn create(runs: &Path, info: &RunInfo, timing: Timing) -> io::Result<Self> {
        make_directory(runs)?;
        let directory = runs.join(info.id.as_str());
        fs::create_dir(&directory)?;
        let live = Lock::exclusive(&directory.join(LIVE))?;
        let append = |name| {
            OpenOptions::new()
                .append(true)
                .create_new(true)
                .open(directory.join(name))
        };
        let journal = append(JOURNAL)?;
        let trace = append(TRACE)?;
        // Last, so that a record that can be read has all its files. It syncs the directory.
        replace(&directory.join(RUN), &serde_json::to_vec_pretty(info)?)?;
        File::open(runs)?.sync_all()?;
        Ok(Self {
            directory,
            timing,
            journal,
            trace,
            waiting_journal: Vec::new(),
            waiting_trace: TRACE_HEADER.as_bytes().to_vec(),
            trace_written: Duration::ZERO,
            step: None,
            state: RunState::default(),
            _live: live,
        })
    }

    /// The run so far.
    #[must_use]
    pub const fn state(&self) -> &RunState {
        &self.state
    }

    /// Takes what happened. When a step ends, everything until then is on the disk.
    ///
    /// # Errors
    ///
    /// The I/O error of a write. The state has the event in any case, and what was not written is
    /// tried again with the next one.
    pub fn record(&mut self, event: &RunEvent) -> io::Result<()> {
        self.state.apply(event);
        let is_in_step = match &event.kind {
            EventKind::Step { number, .. } => {
                self.step = Some(*number);
                true
            }
            EventKind::Live(Some(speed)) => {
                let step = self.step.map_or_default(|step| step.to_string());
                writeln!(
                    self.waiting_trace,
                    "{},{step},{speed}",
                    event.at.as_millis()
                )?;
                true
            }
            EventKind::Live(None)
            | EventKind::Second(_)
            | EventKind::Unseen { .. }
            | EventKind::StopAsked(_)
            | EventKind::Settling(_)
            | EventKind::SizeSettled(_)
            | EventKind::Stopping => true,
            EventKind::FileWritten { .. }
            | EventKind::Measured(_)
            | EventKind::WriteEnded(_)
            | EventKind::CleaningUp
            | EventKind::CleanedUp(_)
            | EventKind::Ended(_) => false,
        };
        if !matches!(event.kind, EventKind::Live(_) | EventKind::Settling(_)) {
            let mut line = serde_json::to_vec(event)?;
            line.push(b'\n');
            self.waiting_journal.append(&mut line);
        }
        if !is_in_step {
            write_waiting(&mut self.journal, &mut self.waiting_journal)?;
            self.journal.sync_data()?;
            write_waiting(&mut self.trace, &mut self.waiting_trace)?;
            self.trace_written = event.at;
        } else if self.timing == Timing::Always {
            write_waiting(&mut self.journal, &mut self.waiting_journal)?;
            if event.at.saturating_sub(self.trace_written) >= TRACE_FLUSH {
                write_waiting(&mut self.trace, &mut self.waiting_trace)?;
                self.trace_written = event.at;
            }
        }
        Ok(())
    }

    /// Closes the record of a run that has ended: writes its result, or removes the record of a run
    /// that measured nothing. Gives the state, and the directory of a record that is kept.
    ///
    /// # Errors
    ///
    /// The I/O error of any step, and a run that has not ended.
    pub fn finish(mut self) -> (RunState, io::Result<Option<PathBuf>>) {
        let kept = self.close();
        (self.state, kept)
    }

    fn close(&mut self) -> io::Result<Option<PathBuf>> {
        if !self.state.has_values() {
            fs::remove_dir_all(&self.directory)?;
            return Ok(None);
        }
        let end = self
            .state
            .end
            .clone()
            .ok_or_else(|| io::Error::other("the run has not ended"))?;
        // What an earlier error left waiting has no later event that would try it again.
        write_waiting(&mut self.journal, &mut self.waiting_journal)?;
        self.journal.sync_data()?;
        write_waiting(&mut self.trace, &mut self.waiting_trace)?;
        self.trace.sync_data()?;
        let result = ResultFile {
            format: FORMAT,
            end,
            results: self.state.results(),
        };
        replace(
            &self.directory.join(RESULT),
            &serde_json::to_vec_pretty(&result)?,
        )?;
        Ok(Some(self.directory.clone()))
    }
}

/// Appends what waits to `file`. What was written is not written again after an error.
fn write_waiting(file: &mut File, waiting: &mut Vec<u8>) -> io::Result<()> {
    while !waiting.is_empty() {
        match file.write(waiting) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(written) => {
                waiting.drain(..written);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
