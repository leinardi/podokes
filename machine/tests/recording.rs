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

//! A recording gives what the machine gave, from memory, from disk and from a git clone.

#[path = "common/mod.rs"]
mod common;
#[path = "../examples/capture/publish.rs"]
#[expect(dead_code, reason = "these tests use the writer only")]
mod publish;

use std::{env, fs, path::Path, process::Command};

use common::{MOUNTINFO, machine_fakes, machine_tree, read_all};
use machine::{
    Bound, Failure, Fakes, Root,
    identity::Identity,
    recording::{FRESH, LoadRecordingError, MANIFEST, Recorder, Recording},
    redact::{Mapping, Redactor},
    test_util::Tree,
};

/// The recording of what `read` read, with nothing private known.
fn recorded(recorder: Recorder) -> Recording {
    let mut redactor = Redactor::new(&Identity::default(), Mapping::default());
    recorder.finish("/data", &mut redactor)
}

/// Runs git in `directory`, and nowhere else: under a commit in a linked worktree git tells its hooks
/// where the real repository is, and a git that inherits that commits there.
fn git(directory: &Path, arguments: &[&str]) {
    let mut command = Command::new("git");
    for (name, _) in env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    let status = command
        .args(["-c", "user.name=test", "-c", "user.email=test@example.com"])
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(arguments)
        .current_dir(directory)
        .status()
        .unwrap_or_else(|error| panic!("git does not run: {error}"));
    assert!(status.success(), "git {arguments:?}");
}

#[test]
fn a_recording_replays_what_was_read() {
    let tree = machine_tree();
    let live = read_all(&Root::live_with(tree.path(), machine_fakes()), "/data");
    let recorder = Recorder::with_fakes(tree.path(), machine_fakes());
    assert_eq!(read_all(recorder.root(), "/data"), live);

    // Identifiers are replaced in what is replayed: the relations are compared by the capture tests.
    let recording = recorded(recorder);
    let replayed = read_all(&recording.clone().into_root(), "/data");

    let output = tempfile::tempdir().expect("a temporary directory");
    let written = output.path().join("written");
    fs::create_dir(&written).expect("a directory");
    publish::write_recording(&recording, &written).expect("the recording is written");
    git(&written, &["init", "--quiet"]);
    git(&written, &["add", "--all", "--force"]);
    git(&written, &["commit", "--quiet", "--message", "recording"]);
    git(output.path(), &["clone", "--quiet", "written", "cloned"]);
    for directory in ["written", "cloned"] {
        let loaded = Recording::load(&output.path().join(directory)).expect("a recording");
        assert_eq!(loaded, recording, "{directory}");
        assert_eq!(
            read_all(&loaded.into_root(), "/data"),
            replayed,
            "{directory}"
        );
    }
}

/// The control of [`git`]: the test above, started as a commit hook of a linked worktree is, leaves
/// the repository it is told of as it was.
#[test]
fn the_repository_of_a_commit_hook_is_left_alone() {
    let real = tempfile::tempdir().expect("a temporary directory");
    git(real.path(), &["init", "--quiet"]);
    let directory = real.path().join(".git");
    let config = || fs::read_to_string(directory.join("config")).expect("its settings");
    let before = config();
    let output = Command::new(env::current_exe().expect("this program"))
        .args(["--exact", "a_recording_replays_what_was_read"])
        .env("GIT_DIR", &directory)
        .env("GIT_INDEX_FILE", directory.join("index"))
        .output()
        .expect("this program starts");
    let said = String::from_utf8_lossy(&output.stdout);
    // A name that no test has any more would succeed too.
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(config(), before);
    assert!(!directory.join("index").exists());
    assert!(!directory.join("logs").exists(), "nothing was committed");
}

#[test]
fn a_fresh_read_replays_every_observation_in_order() {
    let tree = Tree::new();
    let table = |id: u32| Ok(format!("{id} 1 8:1 / /mnt rw - ext4 /dev/sda1 rw\n"));
    let observed = [table(40), table(77), Err(Failure::NoValueNow), table(40)];
    let recorder =
        Recorder::with_fakes(tree.path(), Fakes::new().fresh(MOUNTINFO, observed.clone()));
    let read = |root: &Root| {
        root.read_fresh(MOUNTINFO, Bound::MOUNTINFO)
            .map(|bytes| String::from_utf8(bytes).expect("text"))
    };
    for expected in &observed {
        assert_eq!(&read(recorder.root()), expected);
    }
    let recording = recorded(recorder);
    assert_eq!(recording.files().count(), 2, "each content once");
    let replay = recording.into_root();
    // After the last one, the last one again.
    for expected in observed.iter().chain([&observed[3]]) {
        assert_eq!(&read(&replay), expected);
    }
}

#[test]
fn what_was_not_recorded_is_told() {
    let replay = recorded(Recorder::new(Tree::new().path())).into_root();
    let missing = Failure::NotRecorded;
    assert_eq!(replay.read_text("/sys/x", Bound::ATTRIBUTE), Err(missing));
    assert_eq!(replay.read_fresh("/sys/x", Bound::ATTRIBUTE), Err(missing));
    assert_eq!(replay.read_dir("/sys/x"), Err(missing));
    assert_eq!(replay.statvfs("/sys/x"), Err(missing));
    assert_eq!(replay.writable("/sys/x"), Err(missing));
    assert_eq!(replay.mount_id_of("/sys/x"), Err(missing));
    assert!(!replay.exists("/sys/x"));
}

#[test]
fn a_flatpak_is_recorded_as_one() {
    let tree = Tree::new();
    tree.file("/.flatpak-info", "[Application]\n");
    assert!(
        recorded(Recorder::new(tree.path()))
            .into_root()
            .is_flatpak()
    );
}

#[test]
fn a_bound_applies_to_the_replay() {
    let tree = Tree::new();
    tree.file("/sys/x", "12345678")
        .file("/proc/self/x", "12345678");
    let recorder = Recorder::new(tree.path());
    let small = Bound::bytes(4);
    let too_large = Err(Failure::TooLarge { bound: small });
    let read = |root: &Root| {
        assert_eq!(root.read_bytes("/sys/x", small), too_large);
        assert_eq!(root.read_fresh("/proc/self/x", small), too_large);
    };
    read(recorder.root());
    read(&recorded(recorder).into_root());
}

#[test]
fn an_invalid_manifest_is_refused() {
    let tree = Tree::new();
    tree.file("/sys/x", "1").file("/proc/self/x", "1");
    let recorder = Recorder::new(tree.path());
    recorder
        .root()
        .read_bytes("/sys/x", Bound::ATTRIBUTE)
        .expect("a file");
    recorder
        .root()
        .read_fresh("/proc/self/x", Bound::ATTRIBUTE)
        .expect("a file");
    let output = tempfile::tempdir().expect("a temporary directory");
    publish::write_recording(&recorded(recorder), output.path()).expect("written");
    let manifest = output.path().join(MANIFEST);
    let valid = fs::read_to_string(&manifest).expect("the manifest");
    let load = |text: &str| {
        fs::write(&manifest, text).expect("written");
        Recording::load(output.path())
    };
    assert!(load(&valid).is_ok());
    assert!(matches!(
        load(&valid.replace("/sys/x", "/sys/../../x")),
        Err(LoadRecordingError::Path { .. })
    ));
    assert!(matches!(
        load(&valid.replace("\"format\": 1", "\"format\": 9")),
        Err(LoadRecordingError::Format { format: 9 })
    ));
    assert!(matches!(
        load(&valid.replace("\"Ok\": 0", "\"Ok\": 3")),
        Err(LoadRecordingError::Version { .. })
    ));
    assert!(matches!(
        load("{}"),
        Err(LoadRecordingError::Manifest { .. })
    ));
    fs::remove_dir_all(output.path().join(FRESH)).expect("removed");
    assert!(matches!(load(&valid), Err(LoadRecordingError::Read { .. })));
}
