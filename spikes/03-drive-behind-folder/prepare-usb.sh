#!/usr/bin/env bash
# Spike 3, USB session: test partitions made through udisks as the user, never asking for a password.
# SSD (checked by serial): one NTFS partition in the unused space after the last partition.
# Stick (checked by serial): its first partition becomes exFAT. Nothing else is touched.
set -euo pipefail
: "${SSD_SERIAL:?the serial of the USB SSD, from lsblk -o NAME,SERIAL}"
: "${STICK_SERIAL:?the serial of the USB stick}"
MIB=1048576
by_serial() { lsblk -dnro NAME,SERIAL | awk -v s="$1" '$2 == s {print $1}'; }
ssd="$(by_serial "$SSD_SERIAL")"
stick="$(by_serial "$STICK_SERIAL")"
[ -n "$ssd" ] && [ -n "$stick" ]
u() { busctl call --timeout=120 org.freedesktop.UDisks2 "/org/freedesktop/UDisks2/block_devices/$1" "${@:2}"; }

if ! lsblk -nro LABEL "/dev/$ssd" | grep -qx PODNTFS; then
	end=0
	for p in "/sys/block/$ssd/$ssd"*; do
		e=$(($(cat "$p/start") + $(cat "$p/size")))
		[ "$e" -le "$end" ] || end="$e"
	done
	offset=$(((end * 512 / MIB + 64) * MIB))
	size=$((40 * 1024 * MIB))
	[ $((offset + size)) -lt $(($(cat "/sys/block/$ssd/size") * 512 - 64 * MIB)) ]
	echo "new partition on $ssd at $offset, $size bytes"
	u "$ssd" org.freedesktop.UDisks2.PartitionTable CreatePartitionAndFormat 'ttssa{sv}sa{sv}' \
		"$offset" "$size" "" podokes 1 auth.no_user_interaction b true ntfs 2 label s PODNTFS auth.no_user_interaction b true
fi
if [ "$(lsblk -nro LABEL "/dev/${stick}1")" = K_FAT32 ]; then
	udisksctl unmount --no-user-interaction -b "/dev/${stick}1" || true
	u "${stick}1" org.freedesktop.UDisks2.Block Format 'sa{sv}' exfat 2 label s PODEXFAT auth.no_user_interaction b true
fi
sleep 2
for label in PODNTFS PODEXFAT; do
	dev="$(lsblk -nrpo NAME,LABEL "/dev/$ssd" "/dev/$stick" | awk -v l="$label" '$2 == l {print $1}')"
	udisksctl mount --no-user-interaction -b "$dev" 2>/dev/null || true
done
lsblk -o NAME,SIZE,FSTYPE,LABEL,MOUNTPOINTS "/dev/$ssd" "/dev/$stick"
