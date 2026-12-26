#!/usr/bin/env python3
#
# Copyright 2026 Roberto Leinardi.
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program.  If not, see <https://www.gnu.org/licenses/>.

"""What the check of the demo needs of a desktop (scripts/demo-check.sh).

keys: reads one chord a line from standard input, such as "Tab" or "Shift+Control_L+s", presses it on the X server that
      DISPLAY names, as a keyboard does, and answers each with a line.
tree: prints what assistive technology is told of the only application on the accessibility bus, one widget a line as
      JSON, for what is on the screen.
listen: prints "ready", and then each text that an application asks a screen reader to say, one a line.
"""

import json
import sys


def press_keys():
    from Xlib import XK, X, display
    from Xlib.ext import xtest

    server = display.Display()
    for line in sys.stdin:
        codes = []
        for name in line.strip().split("+"):
            code = server.keysym_to_keycode(XK.string_to_keysym(name))
            if not code:
                sys.exit(f"the keyboard has no key {name}")
            codes.append(code)
        for code in codes:
            xtest.fake_input(server, X.KeyPress, code)
        for code in reversed(codes):
            xtest.fake_input(server, X.KeyRelease, code)
        server.sync()
        print("pressed", flush=True)


def print_tree():
    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi

    Atspi.init()
    desktop = Atspi.get_desktop(0)
    count = desktop.get_child_count()
    if count != 1:
        sys.exit(f"{count} applications are on the accessibility bus, not 1")
    states = {
        "focusable": Atspi.StateType.FOCUSABLE,
        "sensitive": Atspi.StateType.SENSITIVE,
        "focused": Atspi.StateType.FOCUSED,
    }

    def walk(node, parent, path):
        found = node.get_state_set()
        # The application itself is never on the screen, but its window is.
        if parent is not None and not found.contains(Atspi.StateType.SHOWING):
            return
        said = {
            "parent": parent,
            "role": node.get_role_name(),
            "name": node.get_name(),
            "description": node.get_description(),
        }
        said.update({name: found.contains(state) for name, state in states.items()})
        print(json.dumps(said))
        number = path[0]
        path[0] += 1
        for index in range(node.get_child_count()):
            child = node.get_child_at_index(index)
            if child is not None:
                walk(child, number, path)

    walk(desktop.get_child_at_index(0), None, [0])


def print_announcements():
    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi

    Atspi.init()
    listener = Atspi.EventListener.new(lambda event: print(event.any_data, flush=True))
    if not listener.register("object:announcement"):
        sys.exit("the accessibility bus does not tell of announcements")
    print("ready", flush=True)
    Atspi.event_main()


if __name__ == "__main__":
    commands = {"keys": press_keys, "tree": print_tree, "listen": print_announcements}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        sys.exit("usage: scripts/demo-desktop.py keys|tree|listen")
    commands[sys.argv[1]]()
