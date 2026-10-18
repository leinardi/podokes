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

# Checks that the fio given can run the jobs of Podokes: its version is 3.41 or later, and a direct
# random write of 16 MiB followed by a random read of it completes with io_uring, or with libaio where
# the system has no io_uring. It prints the engine used. Any I/O error fails the check: only an engine
# the system refuses to set up (ENOSYS, or EPERM from a sandbox) is passed over.
#
# Emulators such as qemu's user mode implement neither engine. PODOKES_FIO_CHECK_EMULATED=1 says that
# the check runs in one, and allows psync once both engines were refused. Never set it on a real
# machine: psync does not do what the tests need.
#
# It runs in meson test of the Devel Flatpak and, through scripts/smoke-test.sh, in the installed
# application.
#
# Usage: scripts/fio-check.sh <fio> <directory on the disk to use>

set -euo pipefail

MIN_VERSION=3.41
SIZE=16777216

die() {
	echo "fio-check: $*" >&2
	exit 1
}

[[ $# -eq 2 ]] || die "usage: fio-check.sh <fio> <directory>"
fio=$1
[[ -d $2 ]] || die "$2 is not a directory"

banner=$("$fio" --version) || die "$fio does not start"
version=${banner#fio-}
[[ $version =~ ^[0-9]+\.[0-9]+ ]] || die "cannot read the version in '$banner'"
[[ $(printf '%s\n' "$MIN_VERSION" "${BASH_REMATCH[0]}" | sort -V | head -n 1) == "$MIN_VERSION" ]] ||
	die "fio $version is older than $MIN_VERSION"

work=$(mktemp -d "$2/fio-check-XXXXXX")
trap 'rm -rf "$work"' EXIT

# One job, its output in $work/log. Status 0: done; 2: the system refuses the engine; 1: any other error.
job() {
	local engine=$1 pattern=$2 direction=$3 status=0
	"$fio" --name=check --filename="$work/data" --size="$SIZE" --direct=1 --thread \
		--ioengine="$engine" --rw="$pattern" --bs=4k --iodepth=32 --output-format=json \
		>"$work/log" 2>&1 || status=$?
	if grep -qE 'err=(1|38)/file:.*func=io_queue_init' "$work/log"; then
		return 2
	fi
	if [[ $status -ne 0 ]] || ! transferred "$direction"; then
		cat "$work/log" >&2
		return 1
	fi
}

# Whether the job's "read" or "write" section reports every byte: fio's status alone would accept a job
# that did nothing.
transferred() {
	awk -v section="\"$1\" :" -v want="$SIZE" '
		index($0, section) { inside = 1 }
		inside && /"io_bytes"/ { gsub(/[^0-9]/, ""); found = ($0 == want); exit }
		END { exit !found }' "$work/log"
}

engines=(io_uring libaio)
if [[ ${PODOKES_FIO_CHECK_EMULATED:-0} == 1 ]]; then
	engines+=(psync)
fi
for engine in "${engines[@]}"; do
	status=0
	job "$engine" randwrite write || status=$?
	if [[ $status -eq 2 ]]; then
		echo "fio-check: $engine is not available here"
		continue
	fi
	[[ $status -eq 0 ]] || die "the write with $engine failed"
	job "$engine" randread read || die "the read with $engine failed"
	echo "fio-check: fio $version wrote and read $((SIZE / 1048576)) MiB directly with $engine"
	exit 0
done
die "no engine is available: tried ${engines[*]}"
