"""Spike 5: one long sequential write, sampled every second from the drive's counters.

Usage: sustain.py <folder> <limit in MiB> <result.json>
Stops at the limit; the rule for a drop is tried on the recorded curve afterwards.
"""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))
from fiolib import BUILD, counters, drives, workdir  # noqa: E402

base, limit, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
samples = []
with workdir(base) as d:
    free = os.statvfs(d)
    if free.f_bavail * free.f_frsize - limit * 2**20 < free.f_blocks * free.f_frsize / 10:
        raise SystemExit("less than 10 % would stay free")
    disk = drives(d)[0]
    p = subprocess.Popen([str(BUILD / "bin/fio"), f"--filename={d}/test.dat", "--name=s", f"--size={limit}M",
                          "--rw=write", "--bs=1M", "--iodepth=8", "--direct=1", "--ioengine=io_uring", "--thread",
                          "--fallocate=none", "--output-format=json"],
                         env={**os.environ, "LD_LIBRARY_PATH": str(BUILD / "lib")},
                         stdout=subprocess.PIPE, text=True)
    last, began = counters(disk)[1], time.monotonic()
    at = began
    while p.poll() is None:
        time.sleep(max(0, at + 1 - time.monotonic()))
        now, written = time.monotonic(), counters(disk)[1]
        samples.append((round(now - began, 2), round((written - last) / (now - at) / 1e6, 1)))
        at, last = now, written
    report = json.loads(p.stdout.read())
Path(out).write_text(json.dumps({"base": base, "disk": disk, "limit_mib": limit, "samples": samples,
                                 "fio_mbps": report["jobs"][0]["write"]["bw_bytes"] / 1e6,
                                 "error": report["jobs"][0]["error"]}))
v = [s[1] for s in samples]
step = max(1, len(v) // 40)
print(disk, "fio", round(report["jobs"][0]["write"]["bw_bytes"] / 1e6, 1), "MB/s in", len(v), "s; every", step, "s:")
print([round(sum(v[i:i + step]) / len(v[i:i + step]), 1) for i in range(0, len(v), step)])
