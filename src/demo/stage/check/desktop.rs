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

//! What a check needs of the desktop around the window, through `scripts/demo-desktop.py`: a keyboard whose keys are
//! pressed on the X server that the compositor runs on, and the tree that assistive technology reads.

use std::{
    cell::{Cell, RefCell},
    env,
    io::{BufRead as _, BufReader, Write as _},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    rc::Rc,
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread,
    time::Duration,
};

use adw::prelude::*;
use gtk::glib;

use super::{Demo, PLANTED, check, until};

/// Names the X server that the keys are pressed on.
const KEYBOARD: &str = "PODOKES_DEMO_KEYBOARD";
const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/scripts/demo-desktop.py");
/// How long the window gets to answer a key that changes nothing.
const MOMENT: Duration = Duration::from_millis(40);

/// Whether the check has to find a fault that it plants itself.
pub(super) fn is_planted() -> bool {
    plants("1")
}

/// Whether the check has to find `fault`, which it plants itself.
pub(super) fn plants(fault: &str) -> bool {
    env::var_os(PLANTED).is_some_and(|value| value == fault)
}

/// Lets the application run for `time`.
pub(super) fn pass(time: Duration) {
    let is_over = Rc::new(Cell::new(false));
    let over = Rc::clone(&is_over);
    glib::timeout_add_local_once(time, move || over.set(true));
    while !is_over.get() {
        glib::MainContext::default().iteration(true);
    }
}

/// The keyboard.
pub(super) struct Keyboard {
    helper: Child,
    chords: ChildStdin,
    answers: BufReader<ChildStdout>,
    /// How many keys the window has seen go up, of its own surface.
    released: Rc<Cell<usize>>,
}

impl Keyboard {
    /// The one before `demo`, once the window has it.
    pub(super) fn new(demo: &Demo) -> Self {
        let mut helper = Command::new("python3")
            .args([SCRIPT, "keys"])
            .env(
                "DISPLAY",
                env::var_os(KEYBOARD).expect("the X server is named"),
            )
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the helper starts");
        let released = Rc::new(Cell::new(0));
        let keys = gtk::EventControllerKey::new();
        keys.set_propagation_phase(gtk::PropagationPhase::Capture);
        let counted = Rc::clone(&released);
        keys.connect_key_released(move |_, _, _, _| counted.set(counted.get() + 1));
        demo.window.add_controller(keys);
        until("the keyboard", || {
            check(demo.window.is_active(), "the window has the keyboard")
        });
        Self {
            chords: helper.stdin.take().expect("its input"),
            answers: BufReader::new(helper.stdout.take().expect("its output")),
            helper,
            released,
        }
    }

    /// Presses `chord`, such as `Tab` or `Control_L+h`, and lets the window answer it.
    pub(super) fn press(&mut self, chord: &str) {
        let before = self.released.get();
        writeln!(self.chords, "{chord}").expect("the helper listens");
        let mut answer = String::new();
        self.answers.read_line(&mut answer).expect("an answer");
        assert_eq!(answer, "pressed\n", "{chord}");
        // A menu or another window has the keys for itself, so this is not waited for longer.
        for _ in 0..10 {
            pass(MOMENT / 4);
            if self.released.get() > before {
                break;
            }
        }
        pass(MOMENT);
    }
}

impl Drop for Keyboard {
    fn drop(&mut self) {
        // It may have ended by itself.
        let _ = self.helper.kill();
        let _ = self.helper.wait();
    }
}

/// A widget as assistive technology is told of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Node {
    /// Its place in the list.
    pub(super) parent: Option<usize>,
    pub(super) role: String,
    pub(super) name: String,
    pub(super) description: String,
    pub(super) is_focusable: bool,
    pub(super) is_sensitive: bool,
    pub(super) has_focus: bool,
}

impl Node {
    fn read(line: &str) -> Self {
        let node: serde_json::Value = serde_json::from_str(line).expect("a widget");
        let text = |key: &str| node[key].as_str().unwrap_or_default().to_owned();
        Self {
            parent: node["parent"]
                .as_u64()
                .and_then(|parent| usize::try_from(parent).ok()),
            role: text("role"),
            name: text("name"),
            description: text("description"),
            is_focusable: node["focusable"] == true,
            is_sensitive: node["sensitive"] == true,
            has_focus: node["focused"] == true,
        }
    }
}

/// What assistive technology is told of what is on the screen. The application answers it meanwhile.
pub(super) fn tree() -> Vec<Node> {
    let (sender, receiver) = channel();
    let reader = thread::spawn(move || {
        let output = Command::new("python3").args([SCRIPT, "tree"]).output();
        // The check waits for it.
        let _ = sender.send(output);
    });
    let output = loop {
        match receiver.try_recv() {
            Ok(output) => break output.expect("the helper starts"),
            Err(TryRecvError::Empty) => pass(Duration::from_millis(5)),
            Err(TryRecvError::Disconnected) => panic!("the helper is not started"),
        }
    };
    reader.join().expect("the thread ends");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).expect("a text");
    text.lines().map(Node::read).collect()
}

/// What the application asks a screen reader to say.
pub(super) struct Announcements {
    helper: Child,
    lines: Receiver<String>,
    said: RefCell<Vec<String>>,
}

impl Announcements {
    /// Listens from now on.
    pub(super) fn new() -> Self {
        let mut helper = Command::new("python3")
            .args([SCRIPT, "listen"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the helper starts");
        let output = BufReader::new(helper.stdout.take().expect("its output"));
        let (sender, lines) = channel();
        // It ends with the output of the helper.
        thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let announcements = Self {
            helper,
            lines,
            said: RefCell::default(),
        };
        until("the listener", || {
            check(announcements.has("ready"), "it listens")
        });
        announcements
    }

    /// Whether `text` was said.
    pub(super) fn has(&self, text: &str) -> bool {
        let mut said = self.said.borrow_mut();
        said.extend(self.lines.try_iter());
        said.iter().any(|said| said == text)
    }
}

impl Drop for Announcements {
    fn drop(&mut self) {
        // It may have ended by itself.
        let _ = self.helper.kill();
        let _ = self.helper.wait();
    }
}
