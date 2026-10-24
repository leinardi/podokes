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


# Compares what the readers of the machine crate say on this computer with what they say inside the
# Flatpak (make compare-machine): every place below /media, /run/media and /mnt has to be there on both
# sides, with the same drive, model, link and hint.
#
# The same static capture tool reads both sides, since the application has no command for it. The bundle
# is installed into a Flatpak installation of its own, with a home and a runtime directory of its own, in
# the user's cache, so nothing of what the user has installed or running is touched. The two reads
# share the mapping from private values to placeholders, in a directory only this user can read; it is
# removed on exit with everything else, whatever the result is. What is printed holds placeholders
# only.
#
# With --captures the two reads are also kept, as <prefix>-host and <prefix>-sandbox, whatever the result
# is: the captures of machine/tests/testdata/captures/ are made so.
#
# Exit status: 0 equal, 1 different, 3 nothing to compare, 2 anything that failed.
#
# Usage: scripts/compare-machine.sh [--captures <prefix>] <capture-binary> <bundle.flatpak> [<required.json>]
#
# <required.json> names the places both sides must have, with their real values: keep it out of the
# repository. Its form is in machine/examples/capture/main.rs.

set -Eeuo pipefail
# 1 says that the two sides differ, so what fails without a message of its own must not exit with it.
trap 'exit 2' ERR

APP_ID=com.leinardi.Podokes.Devel
FLATHUB_REPO_FILE=https://dl.flathub.org/repo/flathub.flatpakrepo
RUNTIME=org.gnome.Platform//51

die() {
	echo "compare-machine: $*" >&2
	exit 2
}

captures=
if [[ ${1:-} == --captures && $# -ge 2 ]]; then
	captures=$(realpath "$2")
	shift 2
	for side in host sandbox; do
		[[ ! -e $captures-$side ]] || die "$captures-$side exists already"
	done
	[[ -d $(dirname "$captures") ]] || die "$(dirname "$captures") does not exist"
fi
[[ ($# -eq 2 || $# -eq 3) && $1 != -* ]] || {
	echo "Usage: scripts/compare-machine.sh [--captures <prefix>] <capture-binary> <bundle.flatpak> [<required.json>]" >&2
	exit 2
}
capture=$(realpath "$1")
bundle=$(realpath "$2")
[[ -x $capture ]] || die "$capture is not an executable"
[[ -f $bundle ]] || die "$bundle does not exist"
required=()
if [[ $# -eq 3 ]]; then
	[[ -f $3 ]] || die "$3 does not exist"
	required=(--required "$(realpath "$3")")
fi
command -v flatpak >/dev/null || die "flatpak is not installed"

umask 077
# On a disk: the temporary directory is often in memory, too small for a runtime. And in the cache, whose
# path says nothing of the user's own folders: it is in the capture.
cache=${XDG_CACHE_HOME:-$HOME/.cache}
mkdir -p "$cache"
home=$(mktemp -d "$cache/podokes-compare-XXXXXX")
trap 'rm -rf "$home"' EXIT
mkdir "$home/runtime" "$home/flatpak"

# Flatpak with the home of this run. Without a session bus it starts no portal and no service of the
# user's.
private_flatpak() {
	env -u XDG_DATA_HOME -u XDG_CONFIG_HOME -u XDG_CACHE_HOME -u DISPLAY -u WAYLAND_DISPLAY \
		HOME="$home" FLATPAK_USER_DIR="$home/flatpak" XDG_RUNTIME_DIR="$home/runtime" \
		DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent flatpak "$@"
}

if ! flatpak info --system "$RUNTIME" >/dev/null 2>&1; then
	echo "compare-machine: $RUNTIME is not in the system installation; installing it into the temporary one" >&2
	private_flatpak remote-add --user --if-not-exists flathub "$FLATHUB_REPO_FILE" >&2
	private_flatpak install --user --noninteractive flathub "$RUNTIME" >&2 || die "cannot install $RUNTIME"
fi
private_flatpak install --user --noninteractive --bundle "$bundle" >&2 || die "cannot install $bundle"

# The application's data directory, which the sandbox has at the same path.
shared=$home/.var/app/$APP_ID/data/compare
mkdir -p "$shared"
cp "$capture" "$shared/capture"
echo '{}' >"$shared/mapping.json"

"$capture" "$shared/host" --mapping "$shared/mapping.json" || die "the read on the host failed"
private_flatpak run --user --die-with-parent --no-documents-portal --no-session-bus --no-a11y-bus \
	--command="$shared/capture" "$APP_ID" "$shared/sandbox" --mapping "$shared/mapping.json" ||
	die "the read in the sandbox failed"
if [[ -n $captures ]]; then
	for side in host sandbox; do
		cp -r "$shared/$side" "$captures-$side"
		chmod -R u=rwX,go=rX "$captures-$side"
	done
fi

status=0
"$capture" --compare "$shared/host/snapshot.json" "$shared/sandbox/snapshot.json" --mapping "$shared/mapping.json" \
	"${required[@]}" || status=$?
case $status in
0) echo "compare-machine: equal" ;;
1) echo "compare-machine: different" ;;
3) echo "compare-machine: inconclusive, no place below /media, /run/media or /mnt" ;;
*) die "the comparison failed" ;;
esac
exit "$status"
