"""Spike 3: the drive behind a folder, and whether a result came from it.

Runs inside the sandbox or on the host (FIO set). Usage: identify.py <folder>...
Each folder must already be a directory of our own: test.dat is written there and removed.
"""

import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

FIO = os.environ.get("FIO", "fio")


def text(path):
    try:
        return Path(path).read_text().strip()
    except OSError as e:
        return f"({e.strerror})"


def mount(folder):
    """The mount of a folder, by its device number in mountinfo, longest mount point first."""
    dev = os.stat(folder).st_dev
    key, best = f"{os.major(dev)}:{os.minor(dev)}", None
    for line in open("/proc/self/mountinfo"):
        left, right = line.rstrip("\n").split(" - ")
        l, r = left.split(), right.split()
        if l[2] == key and str(folder).startswith(l[4]) and (best is None or len(l[4]) > len(best[0])):
            best = (l[4], r[0], r[1], r[2] if len(r) > 2 else "")
    return key, best


def longest(folder):
    """The mount a folder is below, by path alone."""
    best = None
    for line in open("/proc/self/mountinfo"):
        left, right = line.rstrip("\n").split(" - ")
        l, r = left.split(), right.split()
        if (str(folder) + "/").startswith(l[4].rstrip("/") + "/") and (best is None or len(l[4]) >= len(best[0])):
            best = (l[4], r[0], r[1], r[2] if len(r) > 2 else "")
    return best


def by_source(source):
    """The block device named by a mount, /dev/mapper names included. Says nothing of a second drive."""
    for d in Path("/sys/class/block").iterdir():
        if d.name == Path(source).name or text(d / "dm/name") == Path(source).name:
            return d
    return Path("/nonexistent")


def walk(node):
    """(steps, physical disks) from a block device down."""
    steps, below = [], list((node / "slaves").iterdir()) if (node / "slaves").is_dir() else []
    if below:
        steps.append(f"{text(node / 'dm/name')} [{text(node / 'dm/uuid').split('-')[0]}]")
        disks = []
        for b in below:
            s, d = walk(b.resolve())
            steps += s
            disks += d
        return steps, disks
    if (node / "partition").exists():
        return [node.name], [node.parent]
    if (node / "loop/backing_file").exists():
        return [f"{node.name} <- {text(node / 'loop/backing_file')}"], [node]
    return [node.name], [node]


def link(disk):
    """Link speed and width of the drive and of the port above it (PCIe), or the USB or SATA speed."""
    out, at = [], (disk / "device").resolve()
    while at != Path("/sys/devices") and at != Path("/"):
        if (at / "current_link_speed").exists():
            out.append(f"{at.name}: {text(at / 'current_link_speed')} x{text(at / 'current_link_width')}"
                       f" (max {text(at / 'max_link_speed')} x{text(at / 'max_link_width')})")
        if (at / "speed").exists() and (at / "bMaxPacketSize0").exists():
            out.append(f"USB {at.name}: {text(at / 'speed')} Mb/s")
        if at.name.startswith("ata"):
            for s in at.glob("link*/ata_link/link*/sata_spd"):
                out.append(f"SATA {text(s)}")
        at = at.parent
    return out[:3]


def sectors(disks):
    f = [(d / "stat").read_text().split() for d in disks]
    return sum(int(x[2]) for x in f), sum(int(x[6]) for x in f)


def measure(folder, disks, name, *options):
    a = sectors(disks)
    p = subprocess.run([FIO, f"--filename={folder}/test.dat", "--name=x", "--size=256M", "--bs=1M", "--thread",
                        "--output-format=json", *options], capture_output=True, text=True)
    b = sectors(disks)
    try:
        job = json.loads(p.stdout[p.stdout.index("{"):])["jobs"][0]
    except ValueError:
        return f"{name}: no result, {p.stderr.strip()[:100]}"
    side = job["write" if "--rw=write" in options else "read"]
    if job["error"]:
        return f"{name}: error {job['error']} {os.strerror(job['error'])}"
    ratio = max(b[0] - a[0], b[1] - a[1]) * 512 / side["io_bytes"] if disks else None
    verdict = "cannot be verified" if ratio is None else "verified" if ratio > 0.9 else "NOT from the drive"
    return f"{name}: {side['bw_bytes'] / 1e6:.0f} MB/s, ratio {ratio if ratio is None else round(ratio, 2)}, {verdict}"


for arg in sys.argv[1:]:
    folder = Path(arg)
    key, m = mount(folder)
    node = Path(f"/sys/dev/block/{key}")
    if not node.exists():  # Btrfs: its device numbers are anonymous, the mount's source is the way in
        m = m or longest(folder)
        node = by_source(m[2]) if m else node
    steps, disks = walk(node.resolve()) if node.exists() else ([], [])
    print(f"\n## {arg}\nmount {m} device {key}")
    print("chain", " > ".join(steps), "| drive", [(d.name, text(d / "device/model"), "rotational " + text(d / "queue/rotational"),
          "removable " + text(d / "removable")) for d in disks])
    for d in disks:
        print("link idle", link(d))
    f = folder / "test.dat"
    print(measure(folder, disks, "direct write", "--rw=write", "--direct=1", "--ioengine=io_uring", "--iodepth=8"))
    seen = []
    t = threading.Timer(1, lambda: seen.extend(link(d) for d in disks))
    t.start()
    print(measure(folder, disks, "direct read", "--rw=read", "--direct=1", "--ioengine=io_uring", "--iodepth=8",
                  "--runtime=2", "--time_based"))
    t.join()
    print("link under load", seen)
    print(measure(folder, disks, "cached read", "--rw=read", "--direct=0", "--ioengine=psync", "--invalidate=0",
                  "--pre_read=1", "--runtime=2", "--time_based"))
    f.unlink(missing_ok=True)
