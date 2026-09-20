"""Spike 2: live values, stopping and errors of fio, run where the application would run it.

Runs inside the sandbox (or on the host with FIO set). Usage: control.py <folder>
"""

import json
import os
import re
import signal
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

FIO = os.environ.get("FIO", "fio")
folder = Path(sys.argv[1])
base = [FIO, f"--filename={folder}/test.dat", "--direct=1", "--ioengine=io_uring", "--thread",
        "--output-format=json", "--randrepeat=0", "--norandommap"]


def disk():
    dev = os.stat(folder).st_dev
    node = Path(f"/sys/dev/block/{os.major(dev)}:{os.minor(dev)}").resolve()
    while (node / "slaves").is_dir() and list((node / "slaves").iterdir()):
        node = next((node / "slaves").iterdir()).resolve()
    return node.parent if (node / "partition").exists() else node


DISK = disk()


def sectors():
    f = (DISK / "stat").read_text().split()
    return int(f[2]), int(f[6])


def documents(text):
    """Every JSON document in a stream that also holds fio's plain error lines."""
    out, at, dec = [], 0, json.JSONDecoder()
    while (at := text.find("{", at)) >= 0:
        try:
            doc, at = dec.raw_decode(text, at)
            out.append(doc)
        except ValueError:
            out.append(None)
            break
    return out


def live():
    print("## live values")
    subprocess.run(base + ["--name=l", "--size=1G", "--rw=write", "--bs=1M", "--iodepth=8"], check=True,
                   stdout=subprocess.DEVNULL)
    p = subprocess.Popen(base + ["--name=r", "--size=1G", "--rw=read", "--bs=1M", "--iodepth=8",
                                 "--runtime=8", "--time_based", "--status-interval=1"],
                         stdout=subprocess.PIPE, text=True)
    arrived, text = [], []

    def reader():
        for line in p.stdout:
            text.append(line)
            if line.startswith("}"):
                arrived.append(time.monotonic())

    t = threading.Thread(target=reader)
    t.start()
    began, samples = time.monotonic(), []
    while p.poll() is None:
        samples.append((time.monotonic(), sectors()[0]))
        time.sleep(0.25)
    t.join()
    docs = documents("".join(text))
    print("status documents", len(docs), "arrived at", [round(a - began, 2) for a in arrived])
    print("running averages MB/s", [round(d["jobs"][0]["read"]["bw_bytes"] / 1e6) for d in docs if d])
    rates = [(b[1] - a[1]) * 512 / (b[0] - a[0]) / 1e6 for a, b in zip(samples, samples[1:])][2:-2]
    print("counters at 4 Hz MB/s", [round(r) for r in rates])
    print("spread of the counters", round(100 * statistics.pstdev(rates) / statistics.mean(rates), 1), "%")


def stop():
    print("## stopping")
    phases = {
        "layout": (["--name=a", "--size=4G", "--rw=read", "--bs=1M", "--runtime=8", "--time_based"], 0.15),
        "run": (["--name=a", "--size=1G", "--rw=randread", "--bs=4k", "--iodepth=32", "--runtime=8", "--time_based"], 2),
        "second job": (["--name=a", "--size=1G", "--rw=read", "--bs=1M", "--runtime=1", "--time_based",
                        "--name=b", "--stonewall", "--size=1G", "--rw=read", "--bs=1M", "--runtime=8", "--time_based"], 2.5),
    }
    for phase, (args, after) in phases.items():
        for sig in (signal.SIGINT, signal.SIGTERM, signal.SIGKILL):
            if phase == "layout":
                (folder / "test.dat").unlink(missing_ok=True)
            p = subprocess.Popen(base + args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
            time.sleep(after)
            p.send_signal(sig)
            t = time.monotonic()
            out, err = p.communicate()
            took = time.monotonic() - t
            docs = documents(out)
            jobs = docs[-1]["jobs"] if docs and docs[-1] else []
            said = [(j["jobname"], j["error"], j["read"]["io_bytes"] >> 20) for j in jobs]
            size = (folder / "test.dat").stat().st_size >> 20 if (folder / "test.dat").exists() else None
            left = sorted(x.name for x in folder.iterdir())
            print(f"{phase:10} {sig.name:8} exit {p.returncode:4} after {took * 1000:5.0f} ms  jobs {said}  "
                  f"file {size} MiB  left {left}  stderr {err.strip()[:80]!r}")
            if phase == "layout":
                subprocess.run(base + ["--name=l", "--size=1G", "--rw=read", "--bs=1M", "--runtime=1"],
                               stdout=subprocess.DEVNULL)


def errors():
    print("## errors")
    ro = folder / "readonly"
    ro.mkdir()
    ro.chmod(0o555)
    cases = {
        "read-only folder": ([FIO, f"--filename={ro}/t.dat"], None),
        "missing folder": ([FIO, f"--filename={folder}/none/t.dat"], None),
        "few open files": ([FIO, f"--filename={folder}/few.dat"], "ulimit -n 5"),
        "file size limit": ([FIO, f"--filename={folder}/big.dat"], "ulimit -f 16384; trap '' XFSZ"),
        "unknown option": ([FIO, "--nosuchoption=1", f"--filename={folder}/u.dat"], None),
    }
    if os.environ.get("FULL"):
        cases["full disk"] = ([FIO, f"--filename={os.environ['FULL']}/t.dat"], None)
    for name, (cmd, limit) in cases.items():
        cmd = cmd + ["--name=e", "--size=128M", "--rw=write", "--bs=1M", "--direct=1", "--ioengine=io_uring",
                     "--output-format=json"]
        if limit:
            cmd = ["bash", "-c", limit + '; exec "$@"', "x", *cmd]
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
        docs = documents(p.stdout)
        errs = [j["error"] for d in docs if d for j in d["jobs"]]
        lines = [x for x in (p.stdout.split("{")[0] + p.stderr).splitlines() if x.strip()]
        print(f"{name:17} exit {p.returncode}  job error {errs}  text {re.sub(str(folder), '<dir>', ' | '.join(lines))[:230]!r}")


live()
stop()
errors()
