#!/usr/bin/env bash
# Spike 3 on this machine: the mounted drives, and images of other filesystems mounted by udisks.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP=com.leinardi.Podokes.FioSpike
dirs=() loops=()
work="$(mktemp -d "$HOME/.cache/podokes-spike/images-XXXXXX")"
cleanup() {
	for d in "${dirs[@]}"; do rm -r "$d" || true; done
	for l in "${loops[@]}"; do udisksctl unmount --no-user-interaction -b "$l" >/dev/null || true; done
	rm -r "$work"
}
trap cleanup EXIT
for base in "$HOME/.var/app/$APP/cache" /media/Steam /media/Dati_ext4; do
	dirs+=("$(mktemp -d "$base/podokes-spike-XXXXXX")")
done
for fs in exfat ntfs vfat; do
	img="$work/$fs"
	truncate -s 600M "$img"
	case "$fs" in
	exfat) mkfs.exfat -q -L PODEXFAT "$img" >/dev/null ;;
	ntfs) mkfs.ntfs -q -F -f -L PODNTFS "$img" >/dev/null ;;
	vfat) mkfs.vfat -F 32 -n PODVFAT "$img" >/dev/null ;;
	esac
	loop="$(udisksctl loop-setup --no-user-interaction -f "$img" | sed -E 's/.* as (.*)\.$/\1/')"
	loops+=("$loop")
	sleep 2
	udisksctl mount --no-user-interaction -b "$loop" >/dev/null 2>&1 || true
	mnt="$(lsblk -no MOUNTPOINTS "$loop" | head -1)"
	[ -n "$mnt" ] || { echo "$fs: not mounted"; continue; }
	d="$mnt/podokes-spike-$$"
	mkdir "$d"
	dirs+=("$d")
done
flatpak run --die-with-parent --filesystem="$here":ro --command=python3 "$APP" "$here/identify.py" "${dirs[@]}"
