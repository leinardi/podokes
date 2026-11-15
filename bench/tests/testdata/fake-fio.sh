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


# A fio that does what a script says, for the tests of the runner.
#
# It is started through a link beside the files it uses: `script`, shell code that is run for a job
# with the functions below, and `stat`, a link to the counters of the drive the job is on. It appends
# the arguments of every job to `calls`.

set -euo pipefail

here=$(dirname "$0")

if [[ ${1-} == --version ]]; then
	cat "$here/version"
	exit
fi
printf '%s\n' "$*" >>"$here/calls"

# The value of an option of the job, or nothing.
option() {
	local argument
	for argument in "${arguments[@]}"; do
		[[ $argument == "--$1="* ]] && printf '%s' "${argument#*=}"
	done
	return 0
}
arguments=("$@")

side='write'
[[ $(option rw) == *read ]] && side='read'

# count <read|write> <bytes>: the drive counts this many bytes more.
count() {
	local fields field=2 file
	[[ $1 == write ]] && field=6
	file=$(readlink -f "$here/stat")
	read -r -a fields <"$file"
	fields[field]=$((fields[field] + $2 / 512))
	printf '%s\n' "${fields[*]}" >"$file.new"
	mv "$file.new" "$file"
}

# numbers <bytes> <milliseconds>: one direction of the answer.
numbers() {
	local requests=0 speed=0
	if [[ $1 -gt 0 ]]; then
		requests=$(($1 / 4096))
		# fio gives no speed for no time.
		[[ $2 -gt 0 ]] && speed=$(($1 * 1000 / $2))
	fi
	printf '{"io_bytes": %d, "bw_bytes": %d, "iops": %d, "runtime": %d, "lat_ns": {"N": %d, "mean": 1000}}' \
		"$1" "$speed" "$((speed / 4096))" "$2" "$requests"
}

# answer <bytes> <milliseconds> [<error>]: what fio writes at the end of a job.
answer() {
	local argument name options='' read write
	for argument in "${arguments[@]}"; do
		argument=${argument#--}
		name=${argument%%=*}
		[[ $name == output-format ]] && continue
		[[ $argument == *=* ]] && argument=${argument#*=} || argument=
		options+="${options:+, }\"$name\": \"$argument\""
	done
	read=$(numbers 0 0)
	write=$read
	if [[ $side == read ]]; then
		read=$(numbers "$1" "$2")
	else
		write=$(numbers "$1" "$2")
	fi
	printf '{"fio version": "%s", "jobs": [{"jobname": "podokes", "error": %d, "job options": {%s}, "read": %s, "write": %s, "usr_cpu": 1.5, "sys_cpu": 2.5}]}\n' \
		"$(cat "$here/version")" "${3-0}" "$options" "$read" "$write"
}

# work <bytes> <milliseconds>: a job that the drive did, with the warm-up fio does not tell of.
work() {
	local warm_up
	warm_up=$(option ramp_time)
	count "$side" "$(($1 + $1 * ${warm_up:-0} * 1000 / $2))"
	answer "$1" "$2"
}

# refuse <error>: the system does not let fio use io_uring, in the words of fio.
refuse() {
	printf 'fio: pid=0, err=%d/file:engines/io_uring.c:1059, func=io_queue_init, error=refused\n' "$1"
	answer 0 0 "$1"
	exit 1
}

# hang: until something ends it.
hang() {
	while :; do
		sleep 0.01
	done
}

# shellcheck source=/dev/null
source "$here/script"