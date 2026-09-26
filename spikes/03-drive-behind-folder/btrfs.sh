#!/usr/bin/env bash
# Spike 3, USB session: Btrfs on the USB SSD. Makes a 40 GiB partition in the unused space after the
# last partition (udisks, no password asked), then runs identify.py on folders with and without
# copy-on-write, with and without compression.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP=com.leinardi.Podokes.FioSpike
: "${SSD_SERIAL:?the serial of the USB SSD, from lsblk -o NAME,SERIAL}"
MIB=1048576
ssd="$(lsblk -dnro NAME,SERIAL | awk -v s="$SSD_SERIAL" '$2 == s {print $1}')"
[ -n "$ssd" ]
find_dev() { lsblk -nrpo NAME,LABEL "/dev/$ssd" | awk '$2 == "PODBTRFS" {print $1}'; }
if [ -z "$(find_dev)" ]; then
	end=0
	for p in "/sys/block/$ssd/$ssd"*; do
		e=$(($(cat "$p/start") + $(cat "$p/size")))
		[ "$e" -le "$end" ] || end="$e"
	done
	offset=$(((end * 512 / MIB + 64) * MIB))
	size=$((40 * 1024 * MIB))
	[ $((offset + size)) -lt $(($(cat "/sys/block/$ssd/size") * 512 - 64 * MIB)) ]
	busctl call --timeout=120 org.freedesktop.UDisks2 "/org/freedesktop/UDisks2/block_devices/$ssd" \
		org.freedesktop.UDisks2.PartitionTable CreatePartitionAndFormat 'ttssa{sv}sa{sv}' \
		"$offset" "$size" "" podokes 1 auth.no_user_interaction b true \
		btrfs 3 label s PODBTRFS take-ownership b true auth.no_user_interaction b true
	sleep 2
fi
dev="$(find_dev)"
run() {
	local mnt d kind buf before after dirs=()
	udisksctl unmount --no-user-interaction -b "$dev" >/dev/null 2>&1 || true
	udisksctl mount --no-user-interaction -b "$dev" "$@" >/dev/null
	mnt="$(lsblk -nro MOUNTPOINTS "$dev" | head -1)"
	for kind in plain nocow; do
		d="$(mktemp -d "$mnt/podokes-spike-$kind-XXXX")"
		[ "$kind" = plain ] || chattr +C "$d"
		dirs+=("$d")
	done
	echo "=== mount options: $*"
	flatpak run --die-with-parent --filesystem="$here":ro --command=python3 "$APP" "$here/identify.py" "${dirs[@]}"
	echo "--- 512 MiB through the page cache on the plain folder: how much reached the drive"
	for buf in --buffer_compress_percentage=0 --refill_buffers --zero_buffers; do
		sync -f "${dirs[0]}"
		before="$(awk '{print $7}' "/sys/block/$ssd/stat")"
		flatpak run --die-with-parent "$APP" --filename="${dirs[0]}/c.dat" --name=c --size=512M --rw=write --bs=1M \
			--ioengine=psync --end_fsync=1 "$buf" --output=/dev/null
		sync -f "${dirs[0]}"
		after="$(awk '{print $7}' "/sys/block/$ssd/stat")"
		echo "$buf: $(((after - before) * 100 / 1048576)) %"
		rm "${dirs[0]}/c.dat"
	done
	rm -r "${dirs[@]}"
}
run
run -o compress=zstd
