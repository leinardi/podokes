"""Spike 1: the same fio in the Flatpak and on the host, alternating, on the same file.

Usage: compare.py <folder> <repeats> <write repeats> <result.json>
"""

import json
import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))
from fiolib import JOBS, drives, fio, workdir  # noqa: E402

base, repeats, write_repeats, out = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
VARIANTS = ["host", "flatpak", "distro"]
rows = []
with workdir(base) as folder:
    print(base, drives(folder), flush=True)
    fio("host", folder, "--rw=write --bs=1M --iodepth=8")
    for rep in range(repeats):
        for job, options in JOBS.items():
            writes = "write" in job
            if writes and rep >= write_repeats:
                continue
            order = VARIANTS[rep % 3:] + VARIANTS[:rep % 3]
            for variant in order:
                if writes and variant == "distro":
                    continue
                rows.append({"job": job, "rep": rep, **fio(variant, folder, options)})
Path(out).write_text(json.dumps(rows, indent=1))
for job in JOBS:
    line = [f"{job:17}"]
    for variant in VARIANTS:
        got = sorted(r["mbps"] for r in rows if r["job"] == job and r["variant"] == variant)
        if got:
            line.append(f"{variant} {statistics.median(got):7.1f} [{got[0]:.1f}..{got[-1]:.1f}]")
    print("  ".join(line))
print("drive/fio bytes", min(max(r["drive_read"], r["drive_written"]) / r["fio_bytes"] for r in rows),
      "load max", max(r["load"] for r in rows))
