#!/usr/bin/env bash
# Spike 1: is a drive that is mounted after the application started visible inside the sandbox?
# Mounts an ext4 image through udisks as the user; no root. Detaches and deletes it at the end.
set -euo pipefail
APP=com.leinardi.Podokes.FioSpike
work="$(mktemp -d "$HOME/.cache/podokes-spike/late-XXXXXX")"
loop=""
cleanup() {
	[ -z "$loop" ] || udisksctl unmount --no-user-interaction -b "$loop" || true
	[ -z "$loop" ] || udisksctl loop-delete --no-user-interaction -b "$loop" || true
	rm -r "$work"
}
trap cleanup EXIT
truncate -s 64M "$work/img"
mkfs.ext4 -q -L PODSPIKE -E "root_owner=$(id -u):$(id -g)" "$work/img"

echo "host before: $(ls -d /media /run/media 2>/dev/null | tr '\n' ' ')"
flatpak run --filesystem="$work" --command=sh "$APP" -c "
	for i in \$(seq 60); do
		p=\$(awk '\$5 ~ /PODSPIKE/ {print \$5}' /proc/self/mountinfo)
		[ -z \"\$p\" ] || { echo \"sandbox sees \$p\"; echo hi > \"\$p/w\" && echo writable; exit 0; }
		[ -e '$work/mounted' ] && { i=\$((i)); sleep 3; p=\$(awk '\$5 ~ /PODSPIKE/ {print \$5}' /proc/self/mountinfo); [ -n \"\$p\" ] || { echo 'sandbox does NOT see it'; exit 1; }; }
		sleep 0.5
	done" &
app=$!
sleep 3
loop="$(udisksctl loop-setup --no-user-interaction -f "$work/img" | sed -E 's/.* as (.*)\.$/\1/')"
sleep 1
udisksctl mount --no-user-interaction -b "$loop" || udisksctl info -b "$loop" | awk '/MountPoints/'
touch "$work/mounted"
wait "$app" || true
