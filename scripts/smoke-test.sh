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

# Launch smoke test of a bundle (make smoke-test, make smoke-test-stable): installs the given .flatpak file into a fresh
# user installation of its own, starts it on a private headless weston inside a private D-Bus session,
# waits for the window to map, quits it through app.quit and requires exit status 0. Then it runs
# scripts/fio-check.sh with the bundled fio in the application's sandbox, on a file in its private data
# directory, and a short test with `podokes run`, whose record has to give the results it printed. The
# other commands have to work with that record, without a display. It tests the bundle just built, never what is installed on the machine. The GNOME runtime
# comes from the system installation, or is installed from Flathub into the temporary one when it is
# absent. Everything temporary is removed on exit.
#
# The bundle is one of the Devel build or, with --stable, of the application, such as one downloaded from a
# release. One that holds the other of the two is refused.
#
# Adapted from scripts/smoke-test.sh of Cautes at ea415f4.
#
# Usage: scripts/smoke-test.sh [--stable] <bundle.flatpak>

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

which=()
if [[ ${1:-} == --stable ]]; then
	which=(--stable)
	APP_ID=com.leinardi.Podokes
	shift
fi
[[ $# -eq 1 && $1 != -* ]] || {
	echo "Usage: scripts/smoke-test.sh [--stable] <bundle.flatpak>" >&2
	exit 2
}
bundle=$(realpath "$1")
[[ -f $bundle ]] || die "$bundle does not exist"
for tool in flatpak weston dbus-run-session gdbus python3; do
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
		dbus-run-session --config-file="$work/session.conf" -- "$0" "${which[@]}" "$bundle"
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
# What was installed is what is tested: the installation is this test's own, so it has one application.
installed=$(flatpak list --user --app --columns=application)
[[ $installed == "$APP_ID" ]] || die "the bundle holds ${installed//$'\n'/ }, not $APP_ID"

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

# A short quick test on the private data directory through the command line, and the replay of its
# record. It reads only, after it has written its test file of 64 MiB. Whether its value is verified
# depends on the computer, so that is only shown.
podokes() {
	flatpak run --user --die-with-parent --no-documents-portal --nosocket=wayland --nosocket=x11 \
		--nosocket=fallback-x11 "$APP_ID" "$@"
}
podokes run quick --reading-only --rounds 1 --file-size 64MiB --workload large-one --json >"$work/run.jsonl" ||
	die "podokes run ended with status $?"
status=0
podokes run quick --place /nowhere --json >"$work/refused.jsonl" || status=$?
[[ $status -eq 1 ]] || die "podokes run in no place ended with status $status"
python3 -c 'import json, sys; [line] = open(sys.argv[1]); assert set(json.loads(line)) == {"format", "error"}, line' \
	"$work/refused.jsonl" || die "podokes run in no place does not say so in JSON"
run=$(python3 -c 'import json, sys; print(json.loads(open(sys.argv[1]).readlines()[-1])["end"]["run"]["id"])' \
	"$work/run.jsonl")
# The replay is a command of the Devel build alone; what the other commands read of the record is below.
if [[ $APP_ID == *.Devel ]]; then
	podokes harness replay "$run" >"$work/replay.json" || die "the record of the run does not load"
fi
python3 - "$work/run.jsonl" "$work/replay.json" <<'EOF' || die "the record of the run gives something else"
import json
import os
import sys

lines = [json.loads(line) for line in open(sys.argv[1])]
end = lines[-1]["end"]
assert all(line["format"] == 2 for line in lines)
assert end["end"]["how"] == "finished", end["end"]
assert end["leftover"] == "none", end["leftover"]
if os.path.exists(sys.argv[2]):
    replay = json.load(open(sys.argv[2]))
    assert replay["ended"] and not replay["damaged"], replay
    assert end["results"] == replay["results"] == replay["replayed"], replay
[value] = end["results"]["values"]
print(f"smoke-test: podokes run read {value['summary']['median'] / 1e6:.0f} MB/s ({value['trust']})")
EOF

# The other commands, with the record of that test.
id=${run:0:8}
podokes places --json >"$work/places.json" || die "podokes places ended with status $?"
# /app is read-only, so nothing can be tested in a data directory there.
flatpak run --user --die-with-parent --no-documents-portal --command=env "$APP_ID" \
	XDG_DATA_HOME=/app/share podokes places --json >"$work/read-only.json" ||
	die "podokes places with a data directory that is read-only ended with status $?"
podokes history --json >"$work/history.json" || die "podokes history ended with status $?"
podokes history "$id" >"$work/result.txt" || die "podokes history $id ended with status $?"
podokes export "$id" >"$work/result.json" || die "podokes export ended with status $?"
podokes export "$id" --csv >"$work/result.csv" || die "podokes export --csv ended with status $?"
saved=$(podokes report) || die "podokes report ended with status $?"
reports=("$HOME/.var/app/$APP_ID/data"/*/podokes-report-*.tar.gz)
[[ ${#reports[@]} -eq 1 && -f ${reports[0]} ]] || die "there is no report in the data directory"
[[ $saved == *"${reports[0]}"* ]] || die "podokes report does not say where the report is: $saved"
status=0
podokes report -o /tmp/report.tar.gz >"$work/lost.txt" 2>&1 || status=$?
[[ $status -eq 1 ]] || die "podokes report into the /tmp of the sandbox ended with status $status"
python3 - "$work" "$run" "${reports[0]}" <<'EOF' || die "a command says something else than it should"
import csv
import json
import sys
import tarfile

work, run, report = sys.argv[1:]


def load(name):
    with open(f"{work}/{name}") as file:
        return json.load(file)


def own_storage(name):
    [place] = [place for place in load(name)["places"] if place["is_own_storage"]]
    return place["tests"]


assert own_storage("places.json")["quick"] == {"can_run": True, "reason": None}
read_only = {"can_run": False, "reason": "the place is read-only"}
assert all(test == read_only for test in own_storage("read-only.json").values())

history = load("history.json")
assert [result["id"] for result in history["results"]] == [run], history
result = load("result.json")
[value] = result["values"]
assert result["format"] == 1 and result["fio"], result
with open(f"{work}/run.jsonl") as lines:
    end = json.loads(lines.readlines()[-1])["end"]
assert value["summary"] == end["results"]["values"][0]["summary"], value
with open(f"{work}/result.csv", newline="") as table:
    [row] = csv.DictReader(table)
assert row["fio_version"] == result["fio"], row
with open(f"{work}/result.txt") as text:
    assert f"fio {result['fio']}" in text.read()

with tarfile.open(report) as archive:
    names = {name.split("/", 1)[1] for name in archive.getnames() if "/" in name}
expected = {"README.txt", "log.txt", "results/result-1.json", "recording/snapshot.json"}
assert expected <= names, names
print(f"smoke-test: places, history, export and report work without a display ({len(names)} files)")
EOF
