"""Spike 4: how repeatable are the quick-test rows on an unchanged drive.

Usage: repeat.py <folder> <result.json> [--smoke]
Ten tests (three runs of each read row, one of each write row), then reads capped at 95 % and 90 %
of their median, then a block-size curve. Every test starts with a new file, because random writes
slow down later reads of the same file (scatter.py). Stops before it has written more than LIMIT
bytes of its own. What other programs wrote during a run is in "others", to find disturbed runs.
Refuses to start on battery, unless it is a smoke run. The rules are tried on the result afterwards.
"""

import json
import os
import statistics
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))
from fiolib import JOBS, counters, drives, fio, workdir  # noqa: E402

base, out = sys.argv[1], Path(sys.argv[2])
smoke = "--smoke" in sys.argv
LIMIT = (1 if smoke else 30) * 10**9
TESTS, READS, CAPPED = (1, 1, 1) if smoke else (10, 3, 5)
SIZE = "128M" if smoke else "1G"
CURVE = [4 * 2**i for i in range(13)]  # KiB, 4 KiB to 16 MiB


def short(options):
    """The options of a row, cut down for a smoke run."""
    if not smoke:
        return options
    for a, b in (("runtime=5", "runtime=1"), ("io_size=512M", "io_size=64M"), ("io_size=128M", "io_size=16M"),
                 ("io_size=32M", "io_size=4M")):
        options = options.replace(a, b)
    return options


def supply():
    """True on mains, False on battery, None where the machine has no such supply."""
    mains = [p for p in Path("/sys/class/power_supply").glob("*") if (p / "type").read_text().strip() == "Mains"]
    return any((p / "online").read_text().strip() == "1" for p in mains) if mains else None


def temperature(disk):
    for f in Path(f"/sys/block/{disk}/device").glob("**/temp1_input"):
        try:
            return int(f.read_text()) / 1000
        except OSError:
            return None
    return None


def trace(folder):
    """The bandwidth log of the last job as (ms, KiB/s), and its file removed."""
    rows = []
    for f in folder.glob("bw_bw.*.log"):
        rows += [tuple(int(x) for x in line.split(",")[:2]) for line in f.read_text().splitlines()]
        f.unlink()
    return rows


if supply() is False and not smoke:
    raise SystemExit("on battery: not started")
runs, own = [], 0
with workdir(base) as d:
    disk = drives(d)[0]

    def save():
        out.write_text(json.dumps({"base": base, "disk": disk, "smoke": smoke, "runs": runs,
                                   "host": os.uname().nodename, "cpus": os.cpu_count()}))

    def room(need):
        if own + need > LIMIT:
            save()
            raise SystemExit("write limit reached")

    def fresh():
        """A new test file in place of the last one."""
        global own
        size = int(SIZE[:-1]) * (1024 if SIZE[-1] == "G" else 1)
        room(size * 2**20)
        (d / "test.dat").unlink(missing_ok=True)
        with open(d / "test.dat", "wb") as f:
            for _ in range(size):
                f.write(os.urandom(2**20))
            os.fsync(f.fileno())
        own += size * 2**20

    def job(phase, row, number, options):
        global own
        room(600 * 10**6 if "write" in row and not smoke else 0)
        before = time.monotonic()
        r = fio("host", d, f"{options} --write_bw_log={d}/bw --log_avg_msec=100", size=SIZE)
        wrote = r["fio_bytes"] if "write" in row else 0
        own += wrote
        r.update(phase=phase, row=row, number=number, took=time.monotonic() - before, trace=trace(d),
                 mains=supply(), temperature=temperature(disk), others=r["drive_written"] - wrote)
        runs.append(r)
        return r

    for n in range(TESTS):
        fresh()
        for row, options in JOBS.items():
            for _ in range(READS if "read" in row else 1):
                job("test", row, n, short(options))
        save()
        print("test", n + 1, {row: round(runs_[-1]["mbps"]) for row in JOBS
                              if (runs_ := [r for r in runs if r["row"] == row])}, flush=True)
    fresh()
    for n in range(CAPPED):
        for row, options in JOBS.items():
            if "read" in row:
                median = statistics.median(r["mbps"] for r in runs if r["row"] == row and r["phase"] == "test")
                for cap in (95, 90):
                    job(f"cap{cap}", row, n, f"{short(options)} --rate={int(median * 1e4 * cap)}")
    save()
    began = time.monotonic()
    for way, limit in (("read", "--runtime=2 --time_based"), ("write", "--io_size=256M --runtime=2")):
        for kib in CURVE:
            options = f"--rw={way} --bs={kib}k --iodepth=8 {limit}"
            job("curve", f"{way}-{kib}k", 0, options.replace("256M", "16M").replace("=2", "=1") if smoke else options)
    save()
    print("curve took", round(time.monotonic() - began), "s")
    print("written by this test", round(own / 1e9, 1), "GB; by others during the runs",
          round(sum(r["others"] for r in runs) / 1e9, 1), "GB")
for row in JOBS:
    v = sorted(r["mbps"] for r in runs if r["row"] == row and r["phase"] == "test")
    print(f"{row:18} median {statistics.median(v):8.1f}  range {v[0]:8.1f} to {v[-1]:8.1f} MB/s")
