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
# session that activates nothing, with a runtime directory and a home of its own. With --planted the check
# opens another page over the one it looks for, and this script succeeds when the check fails and names what is
# missing on the screen.
#
# Usage: scripts/demo-check.sh [--planted] <meson build directory>

set -euo pipefail

readonly TEST=demo::stage::check::the_demo_shows_what_its_menu_says
# The check of the application itself (src/window/check.rs), with a fio that is not there.
readonly START_TEST=window::check::a_test_that_cannot_begin_says_why
# How long the check may take, in seconds.
readonly LIMIT=60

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
for tool in weston dbus-run-session cargo python3; do
	command -v "$tool" >/dev/null || die "$tool is not installed"
done
[[ -f $build/data/resources/resources.gresource ]] || die "$build is not built: run make meson-compile"
cd "$(dirname "$self")/.."

# The outer part builds the test, with the user's environment, and starts the private session.
if [[ ${DEMO_CHECK_INNER:-0} != 1 ]]; then
	binary=$(cargo test --locked -p podokes --no-run --message-format=json | python3 -c '
import json, sys
for line in sys.stdin:
    message = json.loads(line)
    if message.get("executable") and message["target"]["name"] == "podokes" and message["profile"]["test"]:
        print(message["executable"])
')
	[[ -x $binary ]] || die "the tests of podokes were not built"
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
	DEMO_CHECK_INNER=1 DEMO_CHECK_BINARY=$binary HOME=$work/home XDG_RUNTIME_DIR=$work/runtime \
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
weston_log=$XDG_RUNTIME_DIR/weston.log
env -i "${base_env[@]}" weston --no-config --backend=headless --renderer=pixman --socket="$SOCKET" \
	--width=1600 --height=1200 --scale=1 --idle-time=0 >"$weston_log" 2>&1 &
weston_pid=$!
trap 'kill "$weston_pid" 2>/dev/null || true; wait "$weston_pid" 2>/dev/null || true' EXIT
for _ in $(seq 100); do
	[[ -S $XDG_RUNTIME_DIR/$SOCKET ]] && break
	kill -0 "$weston_pid" 2>/dev/null || { cat "$weston_log" >&2; die "weston exited"; }
	sleep 0.1
done
[[ -S $XDG_RUNTIME_DIR/$SOCKET ]] || { cat "$weston_log" >&2; die "weston did not create its socket"; }

log=$XDG_RUNTIME_DIR/check.log
# Runs the test $1. The files of a demo that fails stay where they are: below the directory that the outer part
# removes.
run_test() {
	env -i "${base_env[@]}" WAYLAND_DISPLAY="$SOCKET" GDK_BACKEND=wayland GSK_RENDERER=cairo GTK_A11Y=none \
		TMPDIR="$XDG_RUNTIME_DIR" \
		LC_ALL=C.UTF-8 GSETTINGS_BACKEND=memory GSETTINGS_SCHEMA_DIR="$build/data" \
		PODOKES_TEST_RESOURCES="$build/data/resources/resources.gresource" \
		PODOKES_DEMO_CHECK_PLANTED="${planted:+1}" PODOKES_FIO=/nowhere/fio \
		timeout --kill-after=10 "$LIMIT" "$DEMO_CHECK_BINARY" --ignored --exact --nocapture "$1" 2>&1 |
		tee "$log"
}
status=0
run_test "$TEST" || status=$?
if [[ -n $planted ]]; then
	[[ $status -ne 0 ]] || die "the check passed with a wrong page planted"
	grep -q 'gone-d-wide-light: not met: the page of the unplugged drive is shown' "$log" ||
		die "the check failed for another reason: see the log above"
	echo "demo-check: the check failed for the wrong page that was planted, as it has to"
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
passed "$TEST"
run_test "$START_TEST" || status=$?
passed "$START_TEST"
echo "demo-check: a test that cannot begin says why on the page of a real place"
echo "demo-check: the menu, the places, the history, the window and the runs follow the demo's controls"
