"""Spike 3: is a folder without copy-on-write faster on Btrfs? Alternating order, so that a slow start
of the drive does not favour one of them.

Usage: nocow.py <folder on Btrfs>
"""

import shutil
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))
from fiolib import fio  # noqa: E402

JOBS = {
    "sequential 1M": "--rw=write --bs=1M --iodepth=8 --io_size=512M --refill_buffers",
    "random 4k q32": "--rw=randwrite --bs=4k --iodepth=32 --io_size=32M --refill_buffers",
}
KINDS = ["plain", "nocow"]
dirs = {k: tempfile.mkdtemp(prefix=f"podokes-spike-{k}-", dir=sys.argv[1]) for k in KINDS}
got = {}
try:
    subprocess.run(["chattr", "+C", dirs["nocow"]], check=True)
    for k in KINDS:
        fio("host", dirs[k], "--rw=write --bs=1M --iodepth=8 --refill_buffers")
    for i in range(6):
        for k in KINDS if i % 2 else KINDS[::-1]:
            for job, options in JOBS.items():
                got.setdefault((job, k), []).append(round(fio("host", dirs[k], options)["mbps"], 1))
finally:
    for d in dirs.values():
        shutil.rmtree(d)
for (job, k), v in sorted(got.items()):
    print(f"{job} {k}: median {statistics.median(v):.1f}, runs {v}")
