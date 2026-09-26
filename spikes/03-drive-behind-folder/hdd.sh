#!/usr/bin/env bash
# USB session: the hard disk (checked by serial; it has a partition table and no partitions). Makes one
# 40 GiB ext4 partition through udisks, then identify.py, the read comparison and a sustained write.
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP=com.leinardi.Podokes.FioSpike
: "${SERIAL:?the serial of the hard disk, from lsblk -o NAME,SERIAL}"
OUT="$HOME/.cache/podokes-spike"
disk="$(lsblk -dnro NAME,SERIAL | awk -v s="$SERIAL" '$2 == s {print $1}')"
[ -n "$disk" ]
find_dev() { lsblk -nrpo NAME,LABEL "/dev/$disk" | awk '$2 == "PODHDD" {print $1}'; }
if [ -z "$(find_dev)" ]; then
	! compgen -G "/sys/block/$disk/$disk*" >/dev/null || { echo "the disk has partitions: stopping"; exit 1; }
	busctl call --timeout=200 org.freedesktop.UDisks2 "/org/freedesktop/UDisks2/block_devices/$disk" \
		org.freedesktop.UDisks2.PartitionTable CreatePartitionAndFormat 'ttssa{sv}sa{sv}' \
		1048576 42949672960 "" "" 1 auth.no_user_interaction b true \
		ext4 3 label s PODHDD take-ownership b true auth.no_user_interaction b true
	sleep 2
fi
dev="$(find_dev)"
udisksctl mount --no-user-interaction -b "$dev" >/dev/null 2>&1 || true
mnt="$(lsblk -nro MOUNTPOINTS "$dev" | head -1)"
[ -n "$mnt" ]
d="$(mktemp -d "$mnt/podokes-spike-XXXX")"
flatpak run --die-with-parent --filesystem="$here":ro --command=python3 "$APP" "$here/identify.py" "$d"
rm -r "$d"
python3 -B "$here/../01-fio-flatpak/compare.py" "$mnt" 2 0 "$OUT/01-fio/usb-hdd.json"
python3 -B "$here/../05-sustained-write/sustain.py" "$mnt" 10240 "$OUT/05/usb-hdd-ext4.json"
