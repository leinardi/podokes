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

//! The support report on the main thread: what the dialog says of it, and the reading and the building, which are done on
//! another thread.

use std::{collections::BTreeSet, io};

use adw::subclass::prelude::*;
use gtk::gio;

use super::Application;
use crate::{
    log::{NoReport, diagnostic},
    place_entry::PlaceKey,
    report::{self, RUNS, Report, ReportError, Request},
    words::report as words,
};

/// What the dialog says of the parts of a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Overview {
    pub(crate) drives: String,
    pub(crate) last_test: String,
    pub(crate) last_results: String,
    /// A test runs, which nothing may disturb.
    pub(crate) is_testing: bool,
}

impl Application {
    /// What a report has now.
    pub(crate) fn report_overview(&self) -> Overview {
        let shell = self.shell();
        // The report has the places of the system.
        let entries = shell.seen().entries.iter();
        let entries: Vec<_> = entries
            .filter(|entry| entry.key != PlaceKey::Folder)
            .collect();
        let drives: BTreeSet<_> = entries
            .iter()
            .filter_map(|entry| entry.drive_key())
            .collect();
        let history = self.imp().history.borrow();
        Overview {
            drives: words::drives(entries.len(), drives.len()),
            last_test: words::last_test(history.runs().first().map(|past| &*past.run)),
            last_results: words::last_results(history.count().min(RUNS)),
            is_testing: self.is_testing(),
        }
    }

    /// What makes the request of a report. It reads files and starts fio, so it is not called on the main thread.
    fn report_request(&self) -> impl FnOnce() -> Request + Send + 'static {
        let results = self.imp().history.borrow();
        let results = results.runs().iter().take(RUNS);
        let results = results.map(|past| past.run.id.clone()).collect();
        let (paths, now_ms) = (self.paths().clone(), self.now_ms());
        let made_up = self.imp().stage.get().map(|stage| stage.root());
        let bench = self.bench().clone();
        move || match made_up {
            Some(root) => Request::of_demo(root, paths, results, now_ms),
            None => Request::live(&bench, paths, results, now_ms),
        }
    }

    /// The summary of a report. None while a test runs, or when it cannot be made.
    pub(crate) async fn preview_report(&self) -> Option<String> {
        if self.is_testing() {
            return None;
        }
        let request = self.report_request();
        let summary = gio::spawn_blocking(move || report::preview(&request())).await;
        summary
            .inspect_err(|_| tracing::error!("Reading the summary of the report panicked"))
            .ok()
    }

    /// Makes a report.
    pub(crate) async fn make_report(&self) -> Result<Report, ReportError> {
        let request = self.report_request();
        let report = gio::spawn_blocking(move || report::build(&request())).await;
        let report = report.unwrap_or_else(|_| {
            let error = io::Error::other("the thread that made it panicked");
            Err(ReportError::Archive(error))
        });
        if let Err(error) = &report {
            tracing::error!("There is no support report: {error}");
            diagnostic!("report_refused", why = NoReport::from(error));
        }
        report
    }
}
