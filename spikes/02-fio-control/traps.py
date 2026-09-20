"""Spike 2: ways to get a wrong result from a healthy fio, and what buffers and jobs cost.

Usage: traps.py <folder on the fast drive> <folder on a slow drive>
"""

import json
import os
import signal
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))
from fiolib import BUILD, counters, drives, fio, workdir  # noqa: E402

ENV = {**os.environ, "LD_LIBRARY_PATH": str(BUILD / "lib")}
FIO = str(BUILD / "bin/fio")


def show(name, r):
    drive = max(r["drive_read"], r["drive_written"])
    print(f"{name:34} {r['mbps']:8.0f} MB/s   fio {r['fio_bytes'] / 1e6:8.0f} MB   drive {drive / 1e6:8.0f} MB"
          f"   ratio {drive / r['fio_bytes']:.2f}   cpu {r['cpu_user']:.0f}+{r['cpu_sys']:.0f} %", flush=True)


SEQ = "--rw=read --bs=1M --iodepth=8 --runtime=3 --time_based"
with workdir(sys.argv[1]) as d:
    f = d / "test.dat"
    print("## is the file really on the drive?")
    subprocess.run(["fallocate", "-l", "1G", f], check=True)
    show("allocated, never written", fio("host", d, SEQ))
    f.unlink()
    subprocess.run(["truncate", "-s", "1G", f], check=True)
    show("sparse", fio("host", d, SEQ))
    f.unlink()
    fio("host", d, "--rw=write --bs=1M --iodepth=8 --end_fsync=1")
    show("written", fio("host", d, SEQ))
    show("written, buffered and cached", fio("host", d, SEQ + " --direct=0 --invalidate=0 --pre_read=1", engine="psync"))

    print("## a folder that is gone")
    run = subprocess.run([FIO, f"--filename={d}/gone/t.dat", "--name=x", "--size=1M", "--rw=write", "--bs=1M"],
                         env=ENV, capture_output=True, text=True)
    print("exit", run.returncode, "folder created:", (d / "gone").is_dir())

    print("## buffers and jobs (two runs each, the mean)")
    for name, extra in {"default": "", "refill_buffers": " --refill_buffers", "zero_buffers": " --zero_buffers"}.items():
        got = [fio("host", d, "--rw=write --bs=1M --iodepth=8 --io_size=512M" + extra) for _ in range(2)]
        mean = {k: statistics.mean(g[k] for g in got) if isinstance(got[0][k], (int, float)) else got[0][k] for k in got[0]}
        show("seq write " + name, mean)
    for jobs in (1, 2, 4, 8):
        got = [fio("host", d, f"--rw=randread --bs=4k --iodepth=32 --runtime=3 --ramp_time=1 --time_based --numjobs={jobs}"
                   " --group_reporting") for _ in range(2)]
        mean = {k: statistics.mean(g[k] for g in got) if isinstance(got[0][k], (int, float)) else got[0][k] for k in got[0]}
        show(f"4k random read q32, {jobs} job(s)", mean)

with workdir(sys.argv[2]) as d:
    print("## stopped while the test file is being written, then used again")
    disk = drives(d)[0]
    for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGKILL):
        f = d / "test.dat"
        f.unlink(missing_ok=True)
        before = counters(disk)[1]
        args = [FIO, f"--filename={f}", "--name=a", "--size=2G", "--rw=read", "--bs=1M", "--iodepth=8", "--direct=1",
                "--ioengine=io_uring", "--thread", "--runtime=3", "--time_based", "--output-format=json"]
        p = subprocess.Popen(args, env=ENV, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        time.sleep(1.2)
        p.send_signal(sig)
        t = time.monotonic()
        p.communicate()
        took = time.monotonic() - t
        state = f"{f.stat().st_size >> 20} MiB, {f.stat().st_blocks >> 11} allocated" if f.exists() else "no file"
        print(f"{sig.name}: exit {p.returncode} after {took:.2f} s; {state}; drive wrote {(counters(disk)[1] - before) >> 20} MiB")
        if f.exists():
            show("  the same file read again", fio("host", d, SEQ, size="2G"))
