#!/usr/bin/env bash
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
#
# From scripts/demo-check.sh of Cautes at f5f54ab, adapted.

# Runs the check of the demo (src/demo/stage/check.rs) on the real application and window, which need a display,
# the compiled schema and the resource bundle of a Meson build: on a private headless weston, in a private D-Bus
# session that activates nothing, with a runtime directory and a home of its own. The checks of the keyboard and of
# what a screen reader is told run on a second weston, on a private X server whose keys are pressed, and with the
# accessibility bus of that session. With --planted the checks plant a fault each: another page over the one that is
# looked for, a button that keeps the focus, one without a name, and a text without room. This script then succeeds
# when each check fails and names its fault.
#
# Usage: scripts/demo-check.sh [--planted] <meson build directory>
#
# DEMO_CHECK_PICTURES names a directory for the pictures of the graph and of the large and the mirrored text, for who
# wants to look at them. DEMO_CHECK_ONLY names one check to run alone: demo, window, settings, graph, grid, layout, keyboard or reader.

set -euo pipefail

readonly TEST=demo::stage::check::the_demo_shows_what_its_menu_says
# The checks of the application itself (src/window/check.rs): with a fio that is not there, and with one that
# follows a script.
readonly WINDOW_TESTS=(
	a_test_that_cannot_begin_says_why
	a_stop_ends_the_test_and_can_be_followed_by_the_question_of_closing
	a_test_ends_with_its_drive
	the_history_lists_what_podokes_run_wrote
	the_window_closes_after_the_test_and_its_values_are_kept
	the_window_closes_after_a_test_that_was_stopping_already
	the_window_closes_after_a_test_without_a_value_and_nothing_is_kept
	block_sizes_that_are_stopped_in_round_2_keep_their_values
	the_window_closes_after_block_sizes_and_their_values_are_kept
	block_sizes_start_from_their_dialog_and_again_without_it
	a_sustained_write_starts_with_what_was_typed_and_fits
	a_sustained_write_takes_no_more_than_the_runner_finds
	the_dialog_before_a_test_has_room_for_its_button
	a_dialog_starts_nothing_in_another_place
	block_sizes_do_not_start_on_a_filesystem_that_was_not_shown
	a_sustained_write_does_not_start_on_a_filesystem_that_was_not_shown
	a_quick_test_does_not_start_on_a_filesystem_that_was_not_shown
	write::the_graph_is_drawn_once_a_second_after_an_hour
	write::a_sustained_write_that_is_stopped_keeps_its_seconds
	write::a_sustained_write_ends_with_its_drop
	write::the_window_closes_after_a_sustained_write_and_its_seconds_are_kept
)
# Those that look at the file of the settings (src/window/check/settings.rs), each in a profile of its own.
readonly SETTINGS_TESTS=(
	what_is_chosen_during_a_test_is_written_after_it
	a_test_waits_for_the_settings_on_their_way
	a_stop_does_not_wait_for_the_settings
	a_locked_setting_leaves_the_other_choices
	what_was_chosen_outlives_the_window
)
# The check of the look of the graph (src/window/check/graph.rs), which runs in both contrasts.
readonly GRAPH_TEST=graph::the_graph_is_drawn_as_it_has_to_be
# Large and mirrored text, in every state (src/demo/stage/check/layout.rs).
readonly LAYOUT_TEST=demo::stage::check::layout::large_and_mirrored_text_has_its_room
# The grid of a quick test (src/demo/stage/check/grid.rs).
readonly GRID_TEST=demo::stage::check::grid::the_grid_is_a_second_view_of_a_quick_test
# What needs keys or the accessibility bus (src/demo/stage/check/keyboard.rs and reader.rs).
readonly KEYBOARD_TEST=demo::stage::check::keyboard::everything_is_done_with_the_keyboard
readonly READER_TEST=demo::stage::check::reader::a_screen_reader_is_told_what_is_shown
# How long a check may take, in seconds, and how long those that go through every state may.
readonly LIMIT=120
readonly LONG_LIMIT=600

die() {
	printf 'demo-check: %s\n' "$*" >&2
	exit 1
}

planted=
if [[ ${1:-} == --planted ]]; then
	planted=--planted
	shift
fi
[[ $# -eq 1 && $1 != -* ]] || die "usage: scripts/demo-check.sh [--planted] <meson build directory>"
build=$(realpath "$1")
self=$(realpath "$0")
for tool in weston dbus-run-session cargo python3 Xvfb; do
	command -v "$tool" >/dev/null || die "$tool is not installed"
done
python3 -c 'import Xlib.ext.xtest' 2>/dev/null || die "python3-xlib is not installed"
python3 -c 'import gi; gi.require_version("Atspi", "2.0"); from gi.repository import Atspi' 2>/dev/null ||
	die "Atspi for Python (gir1.2-atspi-2.0 and python3-gi) is not installed"
accessibility=
for launcher in /usr/libexec/at-spi-bus-launcher /usr/lib/at-spi2-core/at-spi-bus-launcher /usr/lib/at-spi-bus-launcher; do
	[[ ! -x $launcher ]] || accessibility=$launcher
done
[[ -n $accessibility ]] || die "at-spi2-core is not installed"
only=${DEMO_CHECK_ONLY:-}
[[ $only =~ ^(|demo|window|settings|graph|grid|layout|keyboard|reader)$ ]] || die "there is no check $only"
[[ -f $build/data/resources/resources.gresource ]] || die "$build is not built: run make meson-compile"
cd "$(dirname "$self")/.."

# The outer part builds the test, with the user's environment, and starts the private session.
if [[ ${DEMO_CHECK_INNER:-0} != 1 ]]; then
	# The executable of the target $1, among the messages of cargo. A test if $2 is true.
	built() {
		python3 -c '
import json, sys
name, is_test = sys.argv[1], sys.argv[2] == "true"
for line in sys.stdin:
    message = json.loads(line)
    if message.get("executable") and message["target"]["name"] == name and message["profile"]["test"] == is_test:
        print(message["executable"])
' "$1" "$2"
	}
	binary=$(cargo test --locked -p podokes --no-run --message-format=json | built podokes true)
	[[ -x $binary ]] || die "the tests of podokes were not built"
	guard=$(cargo build --locked -p bench --bin podokes-fio-guard --message-format=json | built podokes-fio-guard false)
	[[ -x $guard ]] || die "the guard of fio was not built"
	work=$(mktemp -d)
	trap 'rm -rf "$work"' EXIT
	mkdir -m 700 "$work/runtime"
	mkdir "$work/home"
	cat >"$work/session.conf" <<EOF
<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <type>session</type>
  <listen>unix:dir=$work/runtime</listen>
  <auth>EXTERNAL</auth>
  <policy context="default">
    <allow send_destination="*" eavesdrop="true"/>
    <allow eavesdrop="true"/>
    <allow own="*"/>
  </policy>
</busconfig>
EOF
	DEMO_CHECK_INNER=1 DEMO_CHECK_BINARY=$binary DEMO_CHECK_GUARD=$guard HOME=$work/home XDG_RUNTIME_DIR=$work/runtime \
		dbus-run-session --config-file="$work/session.conf" -- "$self" ${planted:+"$planted"} "$build"
	exit
fi

: "${XDG_RUNTIME_DIR:?XDG_RUNTIME_DIR must be set}"
readonly SOCKET=podokes-demo-check
base_env=(
	"HOME=$HOME"
	"PATH=$PATH"
	"XDG_RUNTIME_DIR=$XDG_RUNTIME_DIR"
	"DBUS_SESSION_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS"
)
started=()
# shellcheck disable=SC2329 # the trap calls it
stop() {
	local pid
	for pid in "${started[@]}"; do
		kill "$pid" 2>/dev/null || true
		wait "$pid" 2>/dev/null || true
	done
}
trap stop EXIT
# Starts weston with the socket $1 and the options that follow, in the environment of base_env and DISPLAY.
start_weston() {
	local socket=$1 weston_log=$XDG_RUNTIME_DIR/$1.log weston_pid
	shift
	env -i "${base_env[@]}" "${x_server[@]}" weston --no-config --renderer=pixman --socket="$socket" \
		--width=1600 --height=1200 --scale=1 --idle-time=0 "$@" >"$weston_log" 2>&1 &
	weston_pid=$!
	started=("$weston_pid" "${started[@]}")
	for _ in $(seq 100); do
		[[ -S $XDG_RUNTIME_DIR/$socket ]] && return
		kill -0 "$weston_pid" 2>/dev/null || { cat "$weston_log" >&2; die "weston exited"; }
		sleep 0.1
	done
	cat "$weston_log" >&2
	die "weston did not create its socket"
}
x_server=()
start_weston "$SOCKET" --backend=headless

log=$XDG_RUNTIME_DIR/check.log
# Runs the test $1, with the variables that follow. The files of a demo that fails stay where they are: below the directory that the outer part
# removes.
limit=$LIMIT
run_test() {
	local name=$1
	shift
	env -i "${base_env[@]}" WAYLAND_DISPLAY="$SOCKET" GDK_BACKEND=wayland GSK_RENDERER=cairo GTK_A11Y=none \
		TMPDIR="$XDG_RUNTIME_DIR" \
		LC_ALL=C.UTF-8 GSETTINGS_BACKEND=memory GSETTINGS_SCHEMA_DIR="$build/data" \
		PODOKES_TEST_RESOURCES="$build/data/resources/resources.gresource" \
		PODOKES_DEMO_CHECK_PLANTED="${planted:+1}" PODOKES_TEST_GUARD="$DEMO_CHECK_GUARD" "$@" \
		timeout --kill-after=10 "$limit" "$DEMO_CHECK_BINARY" --ignored --exact --nocapture "$name" 2>&1 |
		tee "$log"
}
# Starts what the keyboard and the screen reader need, once: an X server, a weston on it and the accessibility bus.
readonly DESK_SOCKET=podokes-demo-desk
start_desk() {
	[[ ${#desk[@]} -eq 0 ]] || return 0
	local number=$XDG_RUNTIME_DIR/x-server
	env -i "${base_env[@]}" Xvfb -displayfd 3 -screen 0 1700x1300x24 -nolisten tcp \
		3>"$number" >"$XDG_RUNTIME_DIR/xvfb.log" 2>&1 &
	started=("$!" "${started[@]}")
	for _ in $(seq 100); do
		[[ ! -s $number ]] || break
		sleep 0.1
	done
	[[ -s $number ]] || { cat "$XDG_RUNTIME_DIR/xvfb.log" >&2; die "Xvfb did not start"; }
	x_server=("DISPLAY=:$(<"$number")")
	start_weston "$DESK_SOCKET" --backend=x11
	env -i "${base_env[@]}" "$accessibility" --launch-immediately >"$XDG_RUNTIME_DIR/accessibility.log" 2>&1 &
	started=("$!" "${started[@]}")
	desk=(WAYLAND_DISPLAY="$DESK_SOCKET" "PODOKES_DEMO_KEYBOARD=${x_server[0]#DISPLAY=}" GTK_A11Y=atspi)
}
desk=()
# Whether the check $1 is to run.
wanted() {
	[[ -z $only || $only == "$1" ]]
}
status=0
if [[ -n $planted ]]; then
	# Runs the test $1, which has to fail and to say $2.
	fails() {
		local name=$1 fault=$2
		shift 2
		status=0
		run_test "$name" "$@" || status=$?
		[[ $status -ne 0 ]] || die "the check passed with a fault planted: $name"
		grep -qF -- "$fault" "$log" || die "the check failed for another reason: see the log above"
	}
	if wanted demo; then
		fails "$TEST" 'gone-d-wide-light: not met: the page of the unplugged drive is shown'
	fi
	if wanted grid; then
		fails "$GRID_TEST" 'the pointer does not reach “Grid”' PODOKES_DEMO_CHECK_PLANTED=pointer
		fails "$GRID_TEST" 'the grid in a dialog: not met' PODOKES_DEMO_CHECK_PLANTED=choice
		fails "$GRID_TEST" 'a test that runs has no switch' PODOKES_DEMO_CHECK_PLANTED=running
		fails "$GRID_TEST" 'the bar of 14722 MB/s fills' PODOKES_DEMO_CHECK_PLANTED=bars
		fails "$GRID_TEST" 'the tile 4 is out of its column' PODOKES_DEMO_CHECK_PLANTED=columns
		fails "$GRID_TEST" 'is scrolled down by' PODOKES_DEMO_CHECK_PLANTED=top
	fi
	limit=$LONG_LIMIT
	if wanted layout; then
		fails "$LAYOUT_TEST" 'far too long for the header bar'
	fi
	if wanted keyboard; then
		start_desk
		fails "$KEYBOARD_TEST" 'the focus does not leave GtkButton “Start Quick Test”' "${desk[@]}"
		fails "$KEYBOARD_TEST" 'Tab does not come to “Details”' "${desk[@]}" PODOKES_DEMO_CHECK_PLANTED=switch
	fi
	if wanted reader; then
		start_desk
		fails "$READER_TEST" 'a button that takes the focus has no name' "${desk[@]}"
		fails "$READER_TEST" 'a cell is read once' "${desk[@]}" PODOKES_DEMO_CHECK_PLANTED=tile
	fi
	if [[ $only == window || $only == settings || $only == graph ]]; then
		echo "demo-check: no fault is planted in the check $only, so nothing ran"
	else
		echo "demo-check: each check failed for the fault that was planted, as it has to"
	fi
	exit
fi
# Whether the test $1, which ended with $status, passed without a complaint of GTK.
passed() {
	[[ $status -eq 0 ]] || die "the check failed: see the log above"
	grep -q '^test result: ok. 1 passed' "$log" || die "the check did not run: $1"
	if grep -E '(Gtk|Gdk|GLib|GLib-GObject|Adwaita)-(CRITICAL|WARNING)' "$log"; then
		die "GTK complains: see the log above"
	fi
}
if wanted demo; then
	run_test "$TEST" || status=$?
	passed "$TEST"
fi
if wanted grid; then
	run_test "$GRID_TEST" || status=$?
	passed "$GRID_TEST"
	echo "demo-check: the grid is a second view of a quick test"
fi
limit=$LONG_LIMIT
if wanted layout; then
	pictures=$XDG_RUNTIME_DIR/layout
	mkdir "$pictures"
	variables=()
	[[ -z ${DEMO_CHECK_PICTURES:-} ]] || variables=("PODOKES_TEST_PICTURES=$pictures")
	run_test "$LAYOUT_TEST" "${variables[@]}" || status=$?
	if [[ -n ${DEMO_CHECK_PICTURES:-} ]]; then
		mkdir -p "$DEMO_CHECK_PICTURES"
		cp -R "$pictures" "$DEMO_CHECK_PICTURES/"
	fi
	passed "$LAYOUT_TEST"
	echo "demo-check: large and mirrored text has its room in every state"
fi
if wanted keyboard; then
	start_desk
	run_test "$KEYBOARD_TEST" "${desk[@]}" || status=$?
	passed "$KEYBOARD_TEST"
	echo "demo-check: everything is reached and done with the keyboard"
fi
if wanted reader; then
	start_desk
	run_test "$READER_TEST" "${desk[@]}" || status=$?
	passed "$READER_TEST"
	echo "demo-check: a screen reader is told what is on the screen"
fi
limit=$LIMIT
for name in "${WINDOW_TESTS[@]}"; do
	wanted window || break
	run_test "window::check::$name" || status=$?
	passed "$name"
done
for name in "${SETTINGS_TESTS[@]}"; do
	wanted settings || break
	profile=$XDG_RUNTIME_DIR/profile-$name
	mkdir -p "$profile/config" "$profile/data"
	run_test "window::check::settings::$name" GSETTINGS_BACKEND=keyfile \
		"XDG_CONFIG_HOME=$profile/config" "XDG_DATA_HOME=$profile/data" || status=$?
	passed "$name"
done
for contrast in normal high; do
	wanted graph || break
	pictures=$XDG_RUNTIME_DIR/graph-$contrast
	mkdir "$pictures"
	# It looks at what assistive technology is told, too.
	variables=("PODOKES_TEST_PICTURES=$pictures" GTK_A11Y=test)
	[[ $contrast == normal ]] || variables+=(ADW_DEBUG_HIGH_CONTRAST=1)
	run_test "window::check::$GRAPH_TEST" "${variables[@]}" || status=$?
	if [[ -n ${DEMO_CHECK_PICTURES:-} ]]; then
		mkdir -p "$DEMO_CHECK_PICTURES"
		cp -R "$pictures" "$DEMO_CHECK_PICTURES/"
	fi
	passed "$GRAPH_TEST in $contrast contrast"
done
for picture in "$XDG_RUNTIME_DIR"/graph-normal/*.png; do
	wanted graph || break
	name=${picture##*/}
	[[ -f $picture && -f $XDG_RUNTIME_DIR/graph-high/$name ]] || die "$name was not saved in both contrasts"
	! cmp -s "$picture" "$XDG_RUNTIME_DIR/graph-high/$name" || die "$name is the same in high contrast"
done
if [[ -n $only ]]; then
	echo "demo-check: only the check $only ran"
	exit
fi
echo "demo-check: the graph follows its values, the pointer, the width, the style and the contrast"
echo "demo-check: a test that cannot begin, is stopped, loses its drive or its window ends as it has to"
echo "demo-check: no setting is written during a test, and none is on its way when one starts"
echo "demo-check: the menu, the places, the history, the window and the runs follow the demo's controls"
