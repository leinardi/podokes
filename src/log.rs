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

// From src/log.rs of Cautes at 474500f, adapted.

//! The log in memory (docs/architecture.md, "Errors and logging"): a `tracing` layer beside the one that writes standard
//! error, which keeps the last [`CAPACITY`] diagnostic events and nothing else. The message of a log can have a path or
//! the text of an error in it, so none is kept: only the events of the target [`TARGET`], which the [`diagnostic!`] macro
//! writes with a fixed name and fields of the types that are [`Safe`]: counts, durations, the version of Podokes and
//! kinds. A path, a name or a message is not, so a field of one does not compile. Nothing else writes the target (the
//! `diagnostics` meta-test), and an event of it that does not have the shape of the macro is dropped whole. The
//! `log.txt` of the support report has this alone.

use std::{
    collections::VecDeque,
    fmt::{self, Write as _},
    io,
    sync::{Arc, LazyLock, Mutex, PoisonError},
    time::Duration,
};

use bench::{
    event::{Failure, How},
    fio::VersionError,
    lock::{AcquireError, HistoryLockError},
    record::ChangeError,
    runner::StartError,
    schedule::Refusal,
    test::Kind,
    time::{Clock as _, SystemClock},
};
use tracing::{
    Event, Subscriber,
    field::{Field, Visit},
};
use tracing_subscriber::{Layer, layer::Context};

/// The target of the diagnostic events, the only ones that are kept.
const TARGET: &str = "podokes::diagnostic";

/// How many diagnostic events are kept: the last ones.
const CAPACITY: usize = 2_000;

/// The field that has the name of a diagnostic.
const NAME: &str = "diagnostic";

/// Writes the diagnostic event `$name`, a string literal, with fields whose values are [`Safe`]:
/// `diagnostic!("places_read", places = 11_usize)`. A value of another type, such as a `String`, does not compile. Its
/// level is debug, so standard error has it only with `RUST_LOG=podokes=debug`; the log in memory always has it.
macro_rules! diagnostic {
    ($name:literal $(, $field:ident = $value:expr)* $(,)?) => {
        ::tracing::debug!(
            target: "podokes::diagnostic",
            diagnostic = $name,
            $($field = ::tracing::field::display($crate::log::Safe::shown(&$value)),)*
        )
    };
}
pub(crate) use diagnostic;

/// A value that a diagnostic can have: one that cannot hold free text. Only this module implements it, for the types that
/// it lists.
pub(crate) trait Safe: sealed::Sealed {
    /// The value as the log has it.
    fn shown(&self) -> Shown;
}

mod sealed {
    /// Implemented only in the module around this one.
    pub(crate) trait Sealed {}
}

/// A value of a diagnostic, written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Shown(String);

impl fmt::Display for Shown {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

macro_rules! counts {
    ($($type:ty),*) => {$(
        impl sealed::Sealed for $type {}
        impl Safe for $type {
            fn shown(&self) -> Shown {
                Shown(self.to_string())
            }
        }
    )*};
}
counts!(usize, bool);

impl sealed::Sealed for Duration {}
impl Safe for Duration {
    fn shown(&self) -> Shown {
        Shown(format!("{} ms", self.as_millis()))
    }
}

/// The version of Podokes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Version(&'static str);

impl Version {
    /// That of this build.
    pub(crate) const APP: Self = Self(crate::config::VERSION);
}

impl sealed::Sealed for Version {}
impl Safe for Version {
    fn shown(&self) -> Shown {
        Shown(self.0.to_owned())
    }
}

/// An enum, whose `Debug` has nothing but names of the source and numbers.
macro_rules! enums {
    ($($type:ty),*) => {$(
        impl sealed::Sealed for $type {}
        impl Safe for $type {
            fn shown(&self) -> Shown {
                Shown(format!("{self:?}"))
            }
        }
    )*};
}
enums!(Kind, NotStarted, End, NotChanged, NoReport);

/// Why a test did not start: a [`StartError`] without its texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NotStarted {
    AnotherRuns,
    PreviousEnding,
    Saving,
    Lock(io::ErrorKind),
    Refused(Refusal),
    PlaceUnknown,
    PlaceChanged,
    FioMissing,
    FioDoesNotStart(io::ErrorKind),
    FioSaysNoVersion,
    Files(io::ErrorKind),
}

impl From<&StartError> for NotStarted {
    fn from(error: &StartError) -> Self {
        match error {
            StartError::Locked(AcquireError::AlreadyRunning) => Self::AnotherRuns,
            StartError::Locked(AcquireError::PreviousEnding) => Self::PreviousEnding,
            StartError::Locked(AcquireError::Saving) => Self::Saving,
            StartError::Locked(AcquireError::Io { source, .. }) => Self::Lock(source.kind()),
            StartError::Refused(refusal) => Self::Refused(*refusal),
            StartError::PlaceUnknown => Self::PlaceUnknown,
            StartError::PlaceChanged => Self::PlaceChanged,
            StartError::Fio(VersionError::Missing) => Self::FioMissing,
            StartError::Fio(VersionError::Io(error)) => Self::FioDoesNotStart(error.kind()),
            StartError::Fio(VersionError::Parse(_)) => Self::FioSaysNoVersion,
            StartError::Files(error) => Self::Files(error.kind()),
        }
    }
}

/// How a test ended: a [`How`] without its texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Finished,
    Stopped,
    LimitReached,
    FioMissing,
    FioFailed,
    NoEngine,
    Folder,
    Unplugged,
    NoCounters,
    Full,
    ReadOnly,
    ReadError,
    WriteError,
    Closed,
}

impl From<&How> for End {
    fn from(how: &How) -> Self {
        let failure = match how {
            How::Finished => return Self::Finished,
            How::Stopped => return Self::Stopped,
            How::LimitReached => return Self::LimitReached,
            How::Failed(failure) => failure,
        };
        match failure {
            Failure::FioMissing => Self::FioMissing,
            Failure::FioFailed(_) => Self::FioFailed,
            Failure::NoEngine => Self::NoEngine,
            Failure::Folder(_) => Self::Folder,
            Failure::Unplugged => Self::Unplugged,
            Failure::NoCounters => Self::NoCounters,
            Failure::Full => Self::Full,
            Failure::ReadOnly => Self::ReadOnly,
            Failure::ReadError => Self::ReadError,
            Failure::WriteError => Self::WriteError,
            Failure::Closed => Self::Closed,
        }
    }
}

/// Why the history was not changed or a file not saved: a [`ChangeError`] without its texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NotChanged {
    Busy,
    Lock(io::ErrorKind),
    Clearing,
    Unfinished(io::ErrorKind),
    Marks,
    NotFound,
    Live,
    Cleared,
    Files(io::ErrorKind),
}

impl From<&ChangeError> for NotChanged {
    fn from(error: &ChangeError) -> Self {
        match error {
            ChangeError::Locked(HistoryLockError::Busy) => Self::Busy,
            ChangeError::Locked(HistoryLockError::Io { source, .. }) => Self::Lock(source.kind()),
            ChangeError::Clearing(_) => Self::Clearing,
            ChangeError::Unfinished(error) => Self::Unfinished(error.kind()),
            ChangeError::Marks(_) => Self::Marks,
            ChangeError::NotFound => Self::NotFound,
            ChangeError::Live => Self::Live,
            ChangeError::Cleared => Self::Cleared,
            ChangeError::Io(error) => Self::Files(error.kind()),
        }
    }
}

/// Why a support report was not made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoReport {
    NamesUnknown,
    Recording,
    PrivateValue,
    TooLarge,
    Files,
}

/// A diagnostic: its name and its fields, each written by [`Safe::shown`].
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    /// Since Podokes was started.
    at: Duration,
    name: String,
    fields: Vec<(&'static str, String)>,
}

/// The last [`CAPACITY`] diagnostics.
#[derive(Debug)]
pub(crate) struct Ring {
    /// It begins with the ring, which is made at the start.
    clock: SystemClock,
    entries: Mutex<VecDeque<Entry>>,
}

impl Ring {
    pub(crate) fn new() -> Self {
        Self {
            clock: SystemClock::new(),
            entries: Mutex::default(),
        }
    }

    fn push(&self, entry: Entry) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.len() == CAPACITY {
            entries.pop_front();
        }
        entries.push_back(entry);
    }

    /// The diagnostics, the oldest first, a line each: the seconds since the start, the name and the fields.
    pub(crate) fn text(&self) -> String {
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        let mut text = String::new();
        for entry in entries.iter() {
            let (seconds, millis) = (entry.at.as_secs(), entry.at.subsec_millis());
            // Writing into a string cannot fail.
            let _ = write!(text, "{seconds:>10}.{millis:03} {}", entry.name);
            for (field, value) in &entry.fields {
                let _ = write!(text, " {field}={value}");
            }
            text.push('\n');
        }
        text
    }
}

static RING: LazyLock<Arc<Ring>> = LazyLock::new(|| Arc::new(Ring::new()));

/// The diagnostics of this process.
pub(crate) fn ring() -> Arc<Ring> {
    Arc::clone(&RING)
}

/// Whether `metadata` is that of a diagnostic event.
pub(crate) fn is_diagnostic(metadata: &tracing::Metadata<'_>) -> bool {
    metadata.target() == TARGET
}

/// The layer that fills a ring with the diagnostic events, and with nothing else.
#[derive(Debug)]
pub(crate) struct DiagnosticLayer {
    ring: Arc<Ring>,
}

impl DiagnosticLayer {
    /// That of the ring of this process.
    pub(crate) fn new() -> Self {
        Self { ring: ring() }
    }
}

/// The fields of an event as they are written. [`diagnostic!`] writes its name as a text and every other field as the
/// `Display` of a [`Shown`], never a message, a number or an error. An event with a field of any other shape, or with a
/// second name, is not of the macro.
#[derive(Default)]
struct Fields {
    name: Option<String>,
    values: Vec<(&'static str, String)>,
    is_foreign: bool,
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        match field.name() {
            NAME | "message" => self.is_foreign = true,
            name => self.values.push((name, format!("{value:?}"))),
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == NAME && self.name.is_none() {
            self.name = Some(value.to_owned());
        } else {
            self.is_foreign = true;
        }
    }

    fn record_f64(&mut self, _: &Field, _: f64) {
        self.is_foreign = true;
    }

    fn record_i64(&mut self, _: &Field, _: i64) {
        self.is_foreign = true;
    }

    fn record_u64(&mut self, _: &Field, _: u64) {
        self.is_foreign = true;
    }

    fn record_i128(&mut self, _: &Field, _: i128) {
        self.is_foreign = true;
    }

    fn record_u128(&mut self, _: &Field, _: u128) {
        self.is_foreign = true;
    }

    fn record_bool(&mut self, _: &Field, _: bool) {
        self.is_foreign = true;
    }

    fn record_bytes(&mut self, _: &Field, _: &[u8]) {
        self.is_foreign = true;
    }

    fn record_error(&mut self, _: &Field, _: &(dyn std::error::Error + 'static)) {
        self.is_foreign = true;
    }
}

impl<S: Subscriber> Layer<S> for DiagnosticLayer {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        if !is_diagnostic(event.metadata()) {
            return;
        }
        let mut fields = Fields::default();
        event.record(&mut fields);
        if let Some(name) = fields.name.filter(|_| !fields.is_foreign) {
            self.ring.push(Entry {
                at: self.ring.clock.now(),
                name,
                fields: fields.values,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use bench::test::Quick;
    use tracing_subscriber::layer::SubscriberExt as _;

    use super::*;

    /// What is kept of what `emit` writes, without the times.
    fn kept(emit: impl FnOnce()) -> Vec<String> {
        let ring = Arc::new(Ring::new());
        let layer = DiagnosticLayer {
            ring: Arc::clone(&ring),
        };
        tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), emit);
        let text = ring.text();
        let lines = text.lines().map(|line| {
            let after_time = line.trim_start().split_once(' ');
            after_time.map_or(line, |(_, rest)| rest).to_owned()
        });
        lines.collect()
    }

    #[test]
    fn only_the_diagnostics_are_kept_with_their_fields() {
        let lines = kept(|| {
            tracing::warn!("The record /home/alex/secret cannot be read");
            tracing::info!(target: "podokes::other", "free text");
            diagnostic!("places_read", places = 11_usize, is_first = true);
            diagnostic!(
                "ended",
                after = Duration::from_millis(1_500),
                version = Version::APP
            );
        });
        let ended = format!("ended after=1500 ms version={}", crate::config::VERSION);
        assert_eq!(lines, ["places_read places=11 is_first=true", &ended]);
    }

    #[test]
    fn an_event_that_the_macro_did_not_write_is_not_kept() {
        let path = "/home/alex/secret";
        let lines = kept(|| {
            tracing::debug!(target: TARGET, diagnostic = "a", "{path}");
            tracing::debug!(target: TARGET, diagnostic = "b", path);
            tracing::debug!(target: TARGET, diagnostic = "c", diagnostic = "d");
            tracing::debug!(target: TARGET, diagnostic = "e", count = 3_u64);
            tracing::debug!(target: TARGET, diagnostic = "f", flag = true);
            tracing::debug!(target: TARGET, path);
            let error = io::Error::other(path);
            let error: &(dyn std::error::Error + 'static) = &error;
            tracing::debug!(target: TARGET, diagnostic = "g", error);
            diagnostic!("kept", count = 3_usize);
        });
        assert_eq!(lines, ["kept count=3"]);
    }

    /// This does not compile when one of the types becomes [`Safe`]: then two impls fit, and which one is meant cannot be
    /// told.
    #[test]
    fn free_text_does_not_compile() {
        trait FitsOnce<Which> {
            fn fits() {}
        }
        struct ByBeingSafe;
        impl<T: ?Sized> FitsOnce<()> for T {}
        impl<T: ?Sized + Safe> FitsOnce<ByBeingSafe> for T {}
        <String as FitsOnce<_>>::fits();
        <&str as FitsOnce<_>>::fits();
        <std::path::PathBuf as FitsOnce<_>>::fits();
        <io::Error as FitsOnce<_>>::fits();
        <Failure as FitsOnce<_>>::fits();
    }

    #[test]
    fn the_last_ones_are_kept() {
        let lines = kept(|| {
            for count in 0..CAPACITY + 5 {
                diagnostic!("count", count = count);
            }
        });
        assert_eq!(lines.len(), CAPACITY);
        assert_eq!(lines.first().map(String::as_str), Some("count count=5"));
    }

    /// The errors have paths and texts in them, of which nothing is kept.
    #[test]
    fn errors_are_kept_by_their_kind() {
        let secret = || io::Error::new(io::ErrorKind::PermissionDenied, "/home/alex: denied");
        let lines = kept(|| {
            let error = StartError::Files(secret());
            diagnostic!(
                "test_not_started",
                kind = Kind::Quick(Quick::default()),
                why = NotStarted::from(&error)
            );
            let error = StartError::Refused(Refusal::NotEnoughSpace { free: 5, needed: 7 });
            diagnostic!("test_not_started", why = NotStarted::from(&error));
            let how = How::Failed(Failure::Folder("/home/alex/KINGSTON".to_owned()));
            diagnostic!("test_ended", how = End::from(&how));
            let error = ChangeError::Io(secret());
            diagnostic!("not_changed", why = NotChanged::from(&error));
        });
        assert!(lines[0].ends_with(" why=Files(PermissionDenied)"));
        assert_eq!(
            lines[1..],
            [
                "test_not_started why=Refused(NotEnoughSpace { free: 5, needed: 7 })",
                "test_ended how=Folder",
                "not_changed why=Files(PermissionDenied)",
            ]
        );
        assert!(!lines.concat().contains("alex"), "{lines:?}");
    }
}
