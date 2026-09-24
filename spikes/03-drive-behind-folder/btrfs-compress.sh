#!/usr/bin/env bash
# Spike 3: does Btrfs compression change what reaches the drive? PODBTRFS must be mounted with
# compress=zstd (btrfs.sh leaves it so). 256 MiB for each combination; the drive's counter is the judge.
set -euo pipefail
APP=com.leinardi.Podokes.FioSpike
dev="$(lsblk -nrpo NAME,LABEL | awk '$2 == "PODBTRFS" {print $1}')"
mnt="$(lsblk -nro MOUNTPOINTS "$dev" | head -1)"
grep -q "$mnt .*compress=zstd" /proc/self/mounts
disk="$(lsblk -nro PKNAME "$dev" | head -1)"
d="$(mktemp -d "$mnt/podokes-spike-XXXX")"
trap 'rm -r "$d"' EXIT
for falloc in native none; do
	for direct in 0 1; do
		for buf in --zero_buffers --norandommap --refill_buffers; do
			sync -f "$d"
			before="$(awk '{print $7}' "/sys/block/$disk/stat")"
			flatpak run --die-with-parent "$APP" --filename="$d/c.dat" --name=c --size=256M --rw=write --bs=1M \
				--ioengine=psync --direct="$direct" --fallocate="$falloc" --end_fsync=1 "$buf" --output=/dev/null
			sync -f "$d"
			after="$(awk '{print $7}' "/sys/block/$disk/stat")"
			echo "fallocate=$falloc direct=$direct ${buf/--norandommap/default data}: $(((after - before) * 100 / 524288)) %"
			rm "$d/c.dat"
		done
	done
done
