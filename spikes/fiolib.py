"""Helpers shared by the spikes: find the drive behind a folder, read its counters, run fio.

Spike tooling, not part of the application.
"""

import json
import os
import shutil
import subprocess
import tempfile
from contextlib import contextmanager
from pathlib import Path

APP = "com.leinardi.Podokes.FioSpike"
BUILD = Path(os.environ.get("FIO_BUILD", Path.home() / ".cache/podokes-spike/01-fio/fb/build/files"))
SECTOR = 512

READ = "--runtime=5 --ramp_time=1 --time_based"
JOBS = {
    "seq-read-1m-q8": f"--rw=read --bs=1M --iodepth=8 {READ}",
    "seq-read-1m-q1": f"--rw=read --bs=1M --iodepth=1 {READ}",
    "rnd-read-4k-q32": f"--rw=randread --bs=4k --iodepth=32 {READ}",
    "rnd-read-4k-q1": f"--rw=randread --bs=4k --iodepth=1 {READ}",
    "seq-write-1m-q8": "--rw=write --bs=1M --iodepth=8 --io_size=512M",
    "seq-write-1m-q1": "--rw=write --bs=1M --iodepth=1 --io_size=512M",
    "rnd-write-4k-q32": "--rw=randwrite --bs=4k --iodepth=32 --io_size=128M",
    "rnd-write-4k-q1": "--rw=randwrite --bs=4k --iodepth=1 --io_size=32M",
}


def drives(folder):
    """The physical drives behind a folder: its block device, then down through dm and partitions."""
    dev = os.stat(folder).st_dev
    start = Path(f"/sys/dev/block/{os.major(dev)}:{os.minor(dev)}")
    if not start.exists():  # Btrfs has anonymous device numbers; its mount names one of its devices
        source = subprocess.run(["findmnt", "-nvo", "SOURCE", "-T", str(folder)], capture_output=True, text=True).stdout
        start = Path("/sys/class/block") / Path(os.path.realpath(source.strip() or "/nonexistent")).name
        if not start.exists():
            return []
    found, todo = [], [start.resolve()]
    while todo:
        node = todo.pop()
        below = list((node / "slaves").glob("*")) if (node / "slaves").is_dir() else []
        if below:
            todo += [n.resolve() for n in below]
        else:
            disk = node.parent if (node / "partition").exists() else node
            if disk.name not in found:
                found.append(disk.name)
    return found


def counters(disk):
    """Bytes read and written since boot, by the kernel's count for the whole drive."""
    f = Path(f"/sys/block/{disk}/stat").read_text().split()
    return int(f[2]) * SECTOR, int(f[6]) * SECTOR


def command(variant, folder):
    if variant == "flatpak":
        return ["flatpak", "run", "--die-with-parent", APP], None
    if variant == "host":
        return [str(BUILD / "bin/fio")], {**os.environ, "LD_LIBRARY_PATH": str(BUILD / "lib")}
    if variant == "distro":
        return ["/usr/bin/fio"], None
    raise ValueError(variant)


def fio(variant, folder, options, size="1G", engine="io_uring", name="job"):
    """Runs one job on the test file of folder; returns fio's JSON and what the drive counted."""
    cmd, env = command(variant, folder)
    args = [f"--name={name}", f"--filename={folder}/test.dat", f"--size={size}", "--direct=1",
            f"--ioengine={engine}", "--randrepeat=0", "--norandommap", "--thread",
            "--output-format=json", *options.split()]
    disk = drives(folder)[0]
    before = counters(disk)
    done = subprocess.run(cmd + args, env=env, capture_output=True, text=True)
    after = counters(disk)
    if done.returncode:
        raise RuntimeError(f"{variant} {options}: {done.returncode} {done.stderr} {done.stdout[-400:]}")
    data = json.loads(done.stdout[done.stdout.index("{"):])
    job = data["jobs"][0]
    way = "write" if "write" in options.split("--rw=")[1].split()[0] else "read"
    side = job[way]
    return {
        "variant": variant, "options": options, "mbps": side["bw_bytes"] / 1e6, "iops": side["iops"],
        "lat_us": side["clat_ns"]["mean"] / 1e3, "p99_us": side["clat_ns"]["percentile"]["99.000000"] / 1e3,
        "cpu_user": job["usr_cpu"], "cpu_sys": job["sys_cpu"], "fio_bytes": side["io_bytes"],
        "drive_read": after[0] - before[0], "drive_written": after[1] - before[1],
        "load": os.getloadavg()[0],
    }


@contextmanager
def workdir(base):
    """A directory of our own below base, removed at the end whatever happens."""
    path = Path(tempfile.mkdtemp(prefix="podokes-spike-", dir=base))
    try:
        free = shutil.disk_usage(path)
        if free.free - 4 * 2**30 < free.total / 10:
            raise RuntimeError(f"{base}: less than 10 % would stay free")
        yield path
    finally:
        shutil.rmtree(path)
