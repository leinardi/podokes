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
# Copies records of real runs into test data without their private values.
#
# Usage: scripts/redact-records.sh OUT NAME=RECORD...
#   OUT     the folder of the test data, bench/tests/testdata/records
#   NAME    the folder of the copy below OUT
#   RECORD  the directory of a record, as the history keeps it below runs/
#
# The path of the place becomes /media/drive-<n>, its folder within the filesystem /, its identity and every UUID
# REDACTED-UUID, the hash of a drive's serial number null and the version of Podokes 0.0.0; the lock of a live run is
# not copied. Volume labels and drive models stay, as in the recordings of machine (machine/src/redact.rs).
# bench/tests/real_records.rs checks the result for what must not be there.

set -euo pipefail

if [[ $# -lt 2 ]]; then
	sed -n '/^# Usage/,/^$/p' "$0" >&2
	exit 64
fi

python3 -I - "$@" <<'EOF'
import json
import pathlib
import re
import sys

out = pathlib.Path(sys.argv[1])
# A UUID, and the volume serial of FAT and exFAT, which stands for one.
UUID = re.compile(
    r"[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}"
    r"|\b[0-9A-F]{4}-[0-9A-F]{4}\b"
)
for number, argument in enumerate(sys.argv[2:], start=1):
    name, _, record = argument.partition("=")
    record = pathlib.Path(record)
    place = json.loads((record / "run.json").read_text())["place"]
    target = out / name
    target.mkdir(parents=True, exist_ok=True)
    for source in sorted(record.iterdir()):
        if source.name == "live.lock":
            continue
        text = source.read_text().replace(place["path"], f"/media/drive-{number}")
        for value in place["identity"].values():
            if isinstance(value, str):
                text = text.replace(value, "REDACTED-UUID")
        text = UUID.sub("REDACTED-UUID", text)
        text = re.sub(r'"serial_hash":\s*"[0-9a-f]+"', '"serial_hash": null', text)
        # That of a place is a path, that of a job the name of a kind.
        text = re.sub(r'"folder":\s*"/(?:[^"\\]|\\.)*"', '"folder": "/"', text)
        text = re.sub(r'"podokes":\s*"[^"]*"', '"podokes": "0.0.0"', text)
        (target / source.name).write_text(text)
    print(name, record.name)
EOF
