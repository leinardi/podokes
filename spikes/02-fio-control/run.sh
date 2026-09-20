#!/usr/bin/env bash
# Spike 2: control.py inside the sandbox, with a small filesystem to fill up.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP=com.leinardi.Podokes.FioSpike
base="$HOME/.var/app/$APP/cache"
dir="$(mktemp -d "$base/podokes-spike-XXXXXX")"
loop=""
cleanup() {
	[ -z "$loop" ] || udisksctl unmount --no-user-interaction -b "$loop" || true
	chmod -R u+w "$dir"
	rm -r "$dir"
}
trap cleanup EXIT
truncate -s 64M "$dir/img"
mkfs.ext4 -q -L PODSPIKE -E "root_owner=$(id -u):$(id -g)" "$dir/img"
loop="$(udisksctl loop-setup --no-user-interaction -f "$dir/img" | sed -E 's/.* as (.*)\.$/\1/')"
sleep 2
udisksctl mount --no-user-interaction -b "$loop" >/dev/null 2>&1 || true
full="$(lsblk -no MOUNTPOINTS "$loop" | head -1)"
mkdir "$dir/w"
flatpak run --die-with-parent --filesystem="$here":ro --env=FULL="$full" --command=python3 "$APP" "$here/control.py" "$dir/w"
