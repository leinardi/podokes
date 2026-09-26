"""Spike 4: do random writes to the test file slow down later sequential reads of it?

Usage: scatter.py <folder> [rounds]
Two files are written the same way. One then gets the random writes of a quick test, round after
round, and the other is never written again, as the control: heat or other load would slow both.
At the end the first file is rewritten in order, which should bring its speed back.
Writes about 3 GB, plus 160 MB a round.
"""

import os
import statistics
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))
from fiolib import fio, workdir  # noqa: E402

READ = "--rw=read --bs=1M --iodepth=8 --runtime=2 --ramp_time=0.5 --time_based"
rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 4
with workdir(sys.argv[1]) as d:
    a, b = d / "scattered", d / "control"
    for folder in (a, b):
        folder.mkdir()
        with open(folder / "test.dat", "wb") as f:
            for _ in range(1024):
                f.write(os.urandom(2**20))
            os.fsync(f.fileno())

    def show(label):
        speeds = {f.name: [fio("host", f, READ)["mbps"] for _ in range(3)] for f in (a, b, a, b)}
        print(f"{label:28}", {k: round(statistics.median(v)) for k, v in speeds.items()}, flush=True)

    show("fresh")
    for n in range(rounds):
        for options in ("--bs=4k --iodepth=32 --io_size=128M", "--bs=4k --iodepth=1 --io_size=32M"):
            fio("host", a, f"--rw=randwrite {options}")
        show(f"random writes, round {n + 1}")
    fio("host", a, "--rw=write --bs=1M --iodepth=8 --io_size=1G")
    show("rewritten in order")
