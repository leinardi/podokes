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
    fs,
    os::unix::fs::{MetadataExt as _, symlink},
    path::PathBuf,
    process::{Command, Output},
    time::Duration,
};

use tempfile::TempDir;

use super::*;
use crate::{
    schedule::Work,
    test::{MIB, Workload},
};

/// A "fio" that prints what it is given.
const FIO: &str = "fio() { echo \"$@\"; }\n";

/// A directory whose name needs every care.
struct Bed {
    dir: TempDir,
}

impl Bed {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("a b:c'$d")).unwrap();
        Self { dir }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join("a b:c'$d").join(name)
    }

    fn file(&self, name: &str, size: u64) -> PathBuf {
        let path = self.path(name);
        fs::File::create(&path).unwrap().set_len(size).unwrap();
        path
    }

    /// Runs the text in a shell with nothing of this one's environment, in the directory.
    fn run(&self, text: &str) -> Output {
        Command::new("sh")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .current_dir(self.dir.path())
            .arg("-c")
            .arg(format!("{FIO}{text}"))
            .output()
            .unwrap()
    }
}

fn job(folder: Folder) -> Job {
    Job {
        folder,
        shape: Workload::SmallOne.shape(),
        file_bytes: MIB,
        work: Work::Write {
            amount: MIB,
            at_most: Duration::from_secs(5),
        },
    }
}

fn of_one(path: &Path) -> String {
    let files = TestFiles {
        drive: path,
        normal: None,
    };
    snippet(&[job(Folder::Drive)], Engine::IoUring, files)
}

#[test]
fn a_prepared_file_is_given_to_fio() {
    let bed = Bed::new();
    let path = bed.file("f", MIB);
    let output = bed.run(&of_one(&path));
    assert!(output.status.success(), "{output:?}");
    let printed = String::from_utf8(output.stdout).unwrap();
    let name = path.to_str().unwrap().replace(':', "\\:");
    assert!(
        printed.starts_with(&format!(
            "--name=podokes --filename={name} --size=1m --allow_file_create=0"
        )),
        "{printed}"
    );
    assert!(printed.trim_end().ends_with("--output-format=json"));
    assert_eq!(printed.lines().count(), 1);
}

#[test]
fn a_path_that_starts_with_a_dash_is_no_option() {
    let bed = Bed::new();
    let file = fs::File::create(bed.dir.path().join("-f")).unwrap();
    file.set_len(MIB).unwrap();
    let output = bed.run(&of_one(Path::new("-f")));
    assert!(output.status.success(), "{output:?}");
    let printed = String::from_utf8(output.stdout).unwrap();
    assert!(printed.contains("--filename=-f "), "{printed}");
}

#[test]
fn a_path_that_does_not_do_is_refused_before_fio() {
    let bed = Bed::new();
    let small = bed.file("small", MIB - 1);
    let whole = bed.file("whole", MIB);
    symlink(&whole, bed.path("link")).unwrap();
    let before = fs::metadata(&small).unwrap();
    for (name, why) in [
        ("gone", "is not a file"),
        ("small", "is too small"),
        ("link", "is a link"),
        ("", "is not a file"),
    ] {
        let output = bed.run(&of_one(&bed.path(name)));
        assert!(!output.status.success(), "{name}");
        assert_eq!(output.stdout, b"", "{name}: fio was not run");
        let words = String::from_utf8(output.stderr).unwrap();
        assert!(words.trim_end().ends_with(why), "{words}");
    }
    assert!(!bed.path("gone").exists());
    let after = fs::metadata(&small).unwrap();
    assert_eq!((after.ino(), after.len()), (before.ino(), before.len()));
}

#[test]
fn both_folders_of_btrfs_have_a_file() {
    let bed = Bed::new();
    let (drive, normal) = (bed.file("drive", MIB), bed.file("normal", MIB));
    let jobs = [job(Folder::Drive), job(Folder::NormalFiles)];
    let files = TestFiles {
        drive: &drive,
        normal: Some(&normal),
    };
    let text = snippet(&jobs, Engine::IoUring, files);
    assert_eq!(text.matches("chattr +C").count(), 1);
    let output = bed.run(&text);
    assert!(output.status.success(), "{output:?}");
    let printed = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = printed.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("/drive --size"));
    assert!(lines[1].contains("/normal --size"));
    // The second is checked too, before the first job.
    fs::remove_file(&normal).unwrap();
    assert_eq!(bed.run(&text).stdout, b"");
}

#[test]
fn a_refusal_does_not_end_the_shell_it_is_pasted_into() {
    let bed = Bed::new();
    let text = format!("{}echo still here", of_one(&bed.path("gone")));
    assert_eq!(bed.run(&text).stdout, b"still here\n");
}
