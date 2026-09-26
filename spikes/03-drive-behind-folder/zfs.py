"""Spike 3: ZFS on a server in production. Writes one file of 1 GiB below the home directory, reads it
for a few seconds and removes it. Installs nothing and changes no setting; uses the server's fio.

Usage: ssh <server> python3 - < zfs.py
"""

import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

home = Path.home()
free = shutil.disk_usage(home).free
if free < 20 * 2**30:
    raise SystemExit("too little space free")
if os.getloadavg()[0] > 4:
    raise SystemExit("the server is busy")


def mount(folder):
    best = None
    for line in open("/proc/self/mountinfo"):
        left, right = line.rstrip("\n").split(" - ")
        l, r = left.split(), right.split()
        if (str(folder) + "/").startswith(l[4].rstrip("/") + "/") and (best is None or len(l[4]) >= len(best[0])):
            best = (l[4], r[0], r[1], l[2])
    return best


m = mount(home)
dev = os.stat(home).st_dev
node = Path(f"/sys/dev/block/{os.major(dev)}:{os.minor(dev)}")
print("mount", m, "| block device in /sys:", node.exists(), "| source is a device:", Path("/sys/class/block", m[2].split("/")[-1]).exists())
pool = m[2].split("/")[0]
members = []
for line in subprocess.run(["lsblk", "-nrpo", "NAME,FSTYPE,LABEL,PKNAME"], capture_output=True, text=True).stdout.splitlines():
    f = line.split(" ")
    if len(f) == 4 and f[1] == "zfs_member" and f[2] == pool:
        members.append(Path(f[3]).name)
print("members by the udev label, without root:", members)


def count():
    f = [Path(f"/sys/block/{d}/stat").read_text().split() for d in members]
    return sum(int(x[2]) for x in f) * 512, sum(int(x[6]) for x in f) * 512


def arc():
    v = {l.split()[0]: int(l.split()[2]) for l in open("/proc/spl/kstat/zfs/arcstats").readlines()[2:]}
    return v["hits"], v["misses"]


folder = Path(tempfile.mkdtemp(prefix="podokes-spike-", dir=home))
test = folder / "test.dat"
try:
    def run(name, *options):
        a, h = count(), arc()
        p = subprocess.run(["nice", "fio", "--name=x", f"--filename={test}", "--size=1G", "--bs=1M", "--thread",
                            "--output-format=json", *options], capture_output=True, text=True, timeout=120)
        os.sync() if "--rw=write" in options else None
        b, i = count(), arc()
        job = json.loads(p.stdout[p.stdout.index("{"):])["jobs"][0]
        side = job["write" if "--rw=write" in options else "read"]
        if job["error"]:
            print(name, "error", job["error"], os.strerror(job["error"]))
            return
        got = max(b[0] - a[0], b[1] - a[1]) if "--rw=write" not in options else b[1] - a[1]
        print(f"{name}: {side['bw_bytes'] / 1e6:.0f} MB/s, fio {side['io_bytes'] >> 20} MiB, members {got >> 20} MiB, "
              f"ratio {got / side['io_bytes']:.2f}, cache hits {i[0] - h[0]} misses {i[1] - h[1]}")

    print("fio", subprocess.run(["fio", "--version"], capture_output=True, text=True).stdout.strip())
    run("write, direct asked", "--rw=write", "--direct=1", "--ioengine=libaio", "--iodepth=8", "--refill_buffers", "--end_fsync=1")
    run("read, direct asked", "--rw=read", "--direct=1", "--ioengine=libaio", "--iodepth=8", "--runtime=3", "--time_based")
    run("read, direct, io_uring", "--rw=read", "--direct=1", "--ioengine=io_uring", "--iodepth=8", "--runtime=2", "--time_based")
    run("read, buffered", "--rw=read", "--direct=0", "--ioengine=psync", "--invalidate=0", "--runtime=3", "--time_based")
    run("read 4k, direct asked", "--rw=randread", "--bs=4k", "--direct=1", "--ioengine=libaio", "--iodepth=8", "--runtime=3", "--time_based")
    print("allocated MiB", test.stat().st_blocks >> 11)
finally:
    test.unlink(missing_ok=True)
    folder.rmdir()
print("left behind:", list(home.glob("podokes-spike-*")), "load", os.getloadavg()[0])
