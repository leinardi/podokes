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

# Launch smoke test of a Devel bundle (make smoke-test): installs the given .flatpak file into a fresh
# user installation of its own, starts it on a private headless weston inside a private D-Bus session,
# waits for the window to map, quits it through app.quit and requires exit status 0. Then it runs
# scripts/fio-check.sh with the bundled fio in the application's sandbox, on a file in its private data
# directory. It tests the bundle just built, never what is installed on the machine. The GNOME runtime
# comes from the system installation, or is installed from Flathub into the temporary one when it is
# absent. Everything temporary is removed on exit.
#
# Adapted from scripts/smoke-test.sh of Cautes at ea415f4.
#
# Usage: scripts/smoke-test.sh <bundle.flatpak>

set -euo pipefail

APP_ID=com.leinardi.Podokes.Devel
FLATHUB_REPO_FILE=https://dl.flathub.org/repo/flathub.flatpakrepo
RUNTIME=org.gnome.Platform//51
# How long the window gets to map, in seconds.
MAP_TIMEOUT=60
# How long the application gets to exit after app.quit, in seconds.
EXIT_TIMEOUT=20

die() {
	echo "smoke-test: $*" >&2
	exit 1
}

[[ $# -eq 1 && $1 != -* ]] || {
	echo "Usage: scripts/smoke-test.sh <bundle.flatpak>" >&2
	exit 2
}
bundle=$(realpath "$1")
[[ -f $bundle ]] || die "$bundle does not exist"
for tool in flatpak weston dbus-run-session gdbus; do
	command -v "$tool" >/dev/null || die "$tool is not installed"
done

# The inner part runs inside dbus-run-session, so the application, gdbus and flatpak share a
# private session bus that ends with the test. Nothing of the user's session may be touched: the bus
# has no service directories, so nothing (a portal, gvfs) is activated on it, and the inner part has
# a runtime directory of its own, where weston's socket lives too.
if [[ ${SMOKE_TEST_INNER:-0} != 1 ]]; then
	work=$(mktemp -d)
	# The home of the test, with its Flatpak installation, is next to the bundle, on a disk: the
	# temporary directory is often in memory, too small for a runtime, and a direct job of fio says
	# nothing there.
	home=$(mktemp -d "$(dirname "$bundle")/smoke-home-XXXXXX")
	trap 'rm -rf "$work" "$home"' EXIT
	mkdir -m 700 "$work/runtime"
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
	SMOKE_TEST_INNER=1 SMOKE_TEST_WORK=$work HOME=$home XDG_RUNTIME_DIR=$work/runtime \
		dbus-run-session --config-file="$work/session.conf" -- "$0" "$bundle"
	exit
fi

work=$SMOKE_TEST_WORK
export FLATPAK_USER_DIR=$HOME/flatpak
mkdir -p "$FLATPAK_USER_DIR"

if ! flatpak info --system "$RUNTIME" >/dev/null 2>&1; then
	echo "smoke-test: $RUNTIME is not in the system installation; installing it into the temporary one"
	flatpak remote-add --user --if-not-exists flathub "$FLATHUB_REPO_FILE"
	flatpak install --user --noninteractive flathub "$RUNTIME"
fi
flatpak install --user --noninteractive --bundle "$bundle"

socket=podokes-smoke-$$
weston_log=$work/weston.log
app_log=$work/app.log
weston --no-config --backend=headless --renderer=pixman --socket="$socket" >"$weston_log" 2>&1 &
weston_pid=$!
app_pid=

cleanup() {
	if [[ -n $app_pid ]]; then
		kill "$app_pid" 2>/dev/null || true
	fi
	kill "$weston_pid" 2>/dev/null || true
	wait 2>/dev/null || true
}
trap cleanup EXIT

runtime_dir=${XDG_RUNTIME_DIR:?XDG_RUNTIME_DIR is not set}
for _ in $(seq 1 100); do
	[[ -S $runtime_dir/$socket ]] && break
	kill -0 "$weston_pid" 2>/dev/null || { cat "$weston_log" >&2; die "weston exited"; }
	sleep 0.1
done
[[ -S $runtime_dir/$socket ]] || { cat "$weston_log" >&2; die "weston did not create its socket"; }

WAYLAND_DISPLAY=$socket flatpak run --user --die-with-parent --no-documents-portal \
	--env=RUST_LOG=podokes=debug --nosocket=x11 --nosocket=fallback-x11 "$APP_ID" >"$app_log" 2>&1 &
app_pid=$!

mapped=false
for _ in $(seq 1 $((MAP_TIMEOUT * 10))); do
	if grep -q 'window mapped' "$app_log"; then
		mapped=true
		break
	fi
	kill -0 "$app_pid" 2>/dev/null || break
	sleep 0.1
done
if ! $mapped; then
	cat "$app_log" >&2
	die "the window did not map within $MAP_TIMEOUT s"
fi

object_path=/$(tr . / <<<"$APP_ID")
gdbus call --session --dest "$APP_ID" --object-path "$object_path" \
	--method org.gtk.Actions.Activate quit '[]' '{}' >/dev/null

status=
for _ in $(seq 1 $((EXIT_TIMEOUT * 10))); do
	if ! kill -0 "$app_pid" 2>/dev/null; then
		status=0
		wait "$app_pid" || status=$?
		break
	fi
	sleep 0.1
done
app_pid_was=$app_pid
app_pid=
if [[ -z $status ]]; then
	app_pid=$app_pid_was
	cat "$app_log" >&2
	die "the application did not exit within $EXIT_TIMEOUT s of app.quit"
fi
if [[ $status -ne 0 ]]; then
	cat "$app_log" >&2
	die "the application exited with status $status"
fi
echo "smoke-test: the window mapped and the application quit with status 0"

# The script comes on standard input, because the application does not ship it.
# shellcheck disable=SC2016 # XDG_DATA_HOME is the sandbox's, so the shell inside expands it
flatpak run --user --die-with-parent --no-documents-portal --command=bash "$APP_ID" \
	-c 'mkdir -p "$XDG_DATA_HOME" && exec bash -s -- /app/bin/fio "$XDG_DATA_HOME"' \
	<"$(dirname "$0")/fio-check.sh"
