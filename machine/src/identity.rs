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

//! The names of the computer and of its user, which no recording may hold.

use std::{collections::BTreeSet, fmt};

use crate::root::{Bound, Failure, Root};

/// Where the kernel gives the host name.
const HOST_NAME: &str = "/proc/sys/kernel/hostname";
/// The user database: a line per account, a few hundred bytes each at most.
const PASSWD_BOUND: Bound = Bound::bytes(1024 * 1024);

/// Something that a lookup of private values did not get, so that what it gives is not all there is.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Missing {
    /// The name of the computer.
    ComputerName,
    /// The ID of the user this process runs as.
    UserId,
    /// The account of that user, which the user database does not have.
    Account,
    /// A file or a folder that is there and cannot be read, by its path.
    File(String),
}

/// What keeps the file `path` from telling its value, if `failure` does. One that is not there, or that has no value,
/// holds nothing back.
pub(crate) fn hidden_by(failure: Failure, path: &str) -> Option<Missing> {
    /// "No such device or address": what a drive without this identifier answers.
    const ENXIO: i32 = 6;
    match failure {
        Failure::Absent
        | Failure::NotRecorded
        | Failure::NoValueNow
        | Failure::Unreadable { errno: Some(ENXIO) } => None,
        Failure::Denied
        | Failure::TooLarge { .. }
        | Failure::NotText
        | Failure::Unreadable { .. } => Some(Missing::File(path.to_owned())),
    }
}

/// The names of the computer and of its user.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Identity {
    host: Option<String>,
    logins: BTreeSet<String>,
    homes: BTreeSet<String>,
    missing: BTreeSet<Missing>,
}

impl Identity {
    /// The host name, and the login name and home directory of the user this process runs as, from
    /// the user database. An account that is not in it (a directory service's) has to be added with
    /// [`Identity::add_account`]. What could not be read is in [`Identity::missing`]. `root` must be live: what is
    /// read here enters no recording.
    #[must_use]
    pub fn read(root: &Root) -> Self {
        let mut identity = Self::default();
        match root.read_text(HOST_NAME, Bound::ATTRIBUTE) {
            Ok(host) if !host.trim().is_empty() => identity.set_host(&host),
            Ok(_) | Err(_) => {
                identity.missing.insert(Missing::ComputerName);
            }
        }
        let Some(user) = user_id(root) else {
            identity.missing.insert(Missing::UserId);
            return identity;
        };
        let mut has_account = false;
        for (login, id, home) in accounts(root) {
            if id == user {
                has_account = true;
                identity.add_login(&login);
                identity.add_home(&home);
            }
        }
        if !has_account {
            identity.missing.insert(Missing::Account);
        }
        identity
    }

    /// What [`Identity::read`] could not read. A name that names no computer, such as "localhost", is not missing.
    #[must_use]
    pub const fn missing(&self) -> &BTreeSet<Missing> {
        &self.missing
    }

    /// Adds the login name `login`, and its home directory if the user database of `root` has it.
    pub fn add_account(&mut self, root: &Root, login: &str) {
        self.add_login(login);
        for (name, _, home) in accounts(root) {
            if name == login.trim() {
                self.add_home(&home);
            }
        }
    }

    /// Takes `host` as the host name, unless it is a default that names no computer.
    pub fn set_host(&mut self, host: &str) {
        let host = host.trim();
        self.host = (!["", "(none)", "localhost", "localhost.localdomain"].contains(&host))
            .then(|| host.to_owned());
    }

    /// Adds a login name; the administrator's names nobody.
    pub fn add_login(&mut self, login: &str) {
        let login = login.trim();
        if !["", "root"].contains(&login) {
            self.logins.insert(login.to_owned());
        }
    }

    /// Adds a home directory; one that belongs to no user (`/`, `/root`) is left out.
    pub fn add_home(&mut self, home: &str) {
        let home = home.trim().trim_end_matches('/');
        if !["", "/root"].contains(&home) {
            self.homes.insert(home.to_owned());
        }
    }

    /// The host name, if it names this computer.
    #[must_use]
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// The login names.
    pub fn logins(&self) -> impl Iterator<Item = &str> {
        self.logins.iter().map(String::as_str)
    }

    /// The home directories.
    pub fn homes(&self) -> impl Iterator<Item = &str> {
        self.homes.iter().map(String::as_str)
    }
}

impl fmt::Debug for Identity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Identity")
            .field("host", &self.host.is_some())
            .field("logins", &self.logins.len())
            .field("homes", &self.homes.len())
            .field("missing", &self.missing)
            .finish()
    }
}

/// The accounts of the user database: the login name, the user ID and the home directory.
fn accounts(root: &Root) -> Vec<(String, String, String)> {
    let database = root
        .read_bytes("/etc/passwd", PASSWD_BOUND)
        .unwrap_or_default();
    String::from_utf8_lossy(&database)
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split(':').collect();
            let [login, _, id, _, _, home, ..] = fields[..] else {
                return None;
            };
            Some((login.to_owned(), id.to_owned(), home.to_owned()))
        })
        .collect()
}

/// The real user ID of this process, as text.
fn user_id(root: &Root) -> Option<String> {
    let status = root
        .read_text("/proc/self/status", Bound::bytes(64 * 1024))
        .ok()?;
    status
        .lines()
        .find_map(|line| line.strip_prefix("Uid:"))
        .and_then(|ids| ids.split_whitespace().next())
        .map(str::to_owned)
}
