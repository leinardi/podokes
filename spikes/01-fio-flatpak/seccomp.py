"""Spike 1: does a system call filter alone explain the sandbox's cost at high IOPS?

The host's fio with and without a filter that blocks one call fio never makes, against the Flatpak.
Usage: seccomp.py <folder> <repeats>
"""

import json
import os
import statistics
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent.parent))
from fiolib import APP, BUILD, JOBS, fio, workdir  # noqa: E402

UNIT = ["systemd-run", "--user", "--wait", "--pipe", "--quiet", f"--setenv=LD_LIBRARY_PATH={BUILD}/lib"]
FIO = [str(BUILD / "bin/fio")]
VARIANTS = {
    "unit": UNIT + FIO,
    "unit+filter": UNIT + ["-p", "SystemCallFilter=~reboot"] + FIO,
    "flatpak": ["flatpak", "run", "--die-with-parent", APP],
}
got = {v: [] for v in VARIANTS}
cpu = {v: [] for v in VARIANTS}
with workdir(sys.argv[1]) as folder:
    fio("host", folder, "--rw=write --bs=1M --iodepth=8")
    for rep in range(int(sys.argv[2])):
        names = list(VARIANTS)
        for v in names[rep % 3:] + names[:rep % 3]:
            run = subprocess.run(VARIANTS[v] + ["--name=j", f"--filename={folder}/test.dat", "--size=1G",
                "--direct=1", "--ioengine=io_uring", "--randrepeat=0", "--norandommap", "--thread",
                "--output-format=json", *JOBS["rnd-read-4k-q32"].split()],
                capture_output=True, text=True, check=True)
            job = json.loads(run.stdout[run.stdout.index("{"):])["jobs"][0]
            got[v].append(job["read"]["bw_bytes"] / 1e6)
            cpu[v].append(job["sys_cpu"])
for v in VARIANTS:
    s = sorted(got[v])
    print(f"{v:12} {statistics.median(s):.1f} [{s[0]:.1f}..{s[-1]:.1f}] sys {statistics.median(cpu[v]):.1f} %")
print("load", os.getloadavg()[0])
