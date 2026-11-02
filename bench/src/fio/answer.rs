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

use std::{collections::BTreeMap, time::Duration};

use serde::{Deserialize, Serialize};

use super::arguments::{Engine, JOB_NAME, options};
use crate::schedule::{Job, Work};

/// The most that is read of an answer. One job has about 7 KiB.
pub(super) const CAP: usize = 1 << 20;

/// What fio reported about one job.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// The version of fio, as it writes it.
    pub fio: String,
    /// The error number the job ended with, 0 for none.
    pub error: i32,
    /// The bytes read or written.
    pub bytes: u64,
    /// The time they took.
    pub time: Duration,
    /// The bytes per second.
    pub bytes_per_second: u64,
    /// The requests per second.
    pub requests_per_second: f64,
    /// The mean time of a request, from when it is handed over to its end; `None` when no request was
    /// measured, as in a job that was stopped while it warmed up. The rest is then of the warm-up.
    pub latency: Option<Duration>,
    /// The time 99 % of the requests stay below, if fio measured it.
    pub latency_99: Option<Duration>,
    /// The time fio used a processor core, in percent of the job's time: in its own code and in the
    /// kernel.
    pub processor: Processor,
}

/// The share of one processor core, in percent.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Processor {
    /// In fio's own code.
    pub user: f64,
    /// In the kernel.
    pub system: f64,
}

/// Why an answer is not used.
#[derive(Debug, thiserror::Error)]
pub enum AnswerError {
    /// It is longer than any answer is.
    #[error("the answer of fio is too long")]
    TooLong,
    /// It is not complete, or not what fio writes.
    #[error("the answer of fio is not understood: {0}")]
    NotUnderstood(#[from] serde_json::Error),
    /// It has no job or several.
    #[error("the answer of fio is about {0} jobs")]
    Jobs(usize),
    /// It is about another job than the one that was asked for.
    #[error("the answer of fio is about another job: {0} differs")]
    AnotherJob(String),
    /// A number cannot be right.
    #[error("the answer of fio has an impossible {0}")]
    Impossible(&'static str),
}

#[derive(Deserialize)]
struct Answer {
    #[serde(rename = "fio version")]
    version: String,
    jobs: Vec<JobAnswer>,
}

#[derive(Deserialize)]
struct JobAnswer {
    jobname: String,
    error: i32,
    #[serde(rename = "job options")]
    options: BTreeMap<String, String>,
    read: Side,
    write: Side,
    usr_cpu: f64,
    sys_cpu: f64,
}

#[derive(Deserialize)]
struct Side {
    io_bytes: u64,
    bw_bytes: u64,
    iops: f64,
    /// Milliseconds.
    runtime: u64,
    /// From when a request is handed over to its end.
    lat_ns: Latency,
}

#[derive(Deserialize)]
struct Latency {
    #[serde(rename = "N")]
    count: u64,
    mean: f64,
    #[serde(default)]
    percentile: BTreeMap<String, u64>,
}

impl Report {
    /// Reads fio's answer about `job`, run with `engine`. Only what is used is read, and only of the
    /// job that was asked for.
    ///
    /// # Errors
    ///
    /// The text is too long, cut short, about something else, or has impossible numbers.
    pub fn parse(text: &[u8], job: &Job, engine: Engine) -> Result<Self, AnswerError> {
        if text.len() > CAP {
            return Err(AnswerError::TooLong);
        }
        let start = before_answer(text).len();
        let answer: Answer = serde_json::from_slice(&text[start..])?;
        let count = answer.jobs.len();
        let [found]: [JobAnswer; 1] = answer
            .jobs
            .try_into()
            .map_err(|_| AnswerError::Jobs(count))?;
        check(&found, job, engine)?;
        let side = match job.work {
            Work::Read { .. } => found.read,
            Work::Write { .. } => found.write,
        };
        let share = |percent: f64, name| {
            if percent.is_finite() && percent >= 0.0 {
                Ok(percent)
            } else {
                Err(AnswerError::Impossible(name))
            }
        };
        Ok(Self {
            fio: answer.version,
            error: found.error,
            bytes: side.io_bytes,
            time: Duration::from_millis(side.runtime),
            bytes_per_second: side.bw_bytes,
            requests_per_second: share(side.iops, "number of requests")?,
            latency: (side.lat_ns.count > 0)
                .then(|| Duration::try_from_secs_f64(side.lat_ns.mean / 1e9))
                .transpose()
                .map_err(|_| AnswerError::Impossible("latency"))?,
            latency_99: side
                .lat_ns
                .percentile
                .get("99.000000")
                .copied()
                .map(Duration::from_nanos),
            processor: Processor {
                user: share(found.usr_cpu, "processor time")?,
                system: share(found.sys_cpu, "processor time")?,
            },
        })
    }
}

/// The lines fio writes before its answer: that it was stopped, or an error.
pub(super) fn before_answer(text: &[u8]) -> &[u8] {
    let end = text.iter().position(|byte| *byte == b'{');
    &text[..end.unwrap_or(text.len())]
}

/// Whether the answer names the job and every option it was started with.
fn check(found: &JobAnswer, job: &Job, engine: Engine) -> Result<(), AnswerError> {
    if found.jobname != JOB_NAME {
        return Err(AnswerError::AnotherJob("name".to_owned()));
    }
    for option in options(job, engine) {
        let option = option.trim_start_matches('-');
        let (name, value) = option.split_once('=').unwrap_or((option, ""));
        // An option of the answer, not of the job.
        if name == "output-format" {
            continue;
        }
        if found.options.get(name).map(String::as_str) != Some(value) {
            return Err(AnswerError::AnotherJob(name.to_owned()));
        }
    }
    Ok(())
}
