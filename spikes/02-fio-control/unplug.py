"""Spike 2: what fio and the kernel do when the drive is pulled out during a write.

Runs inside the sandbox. Usage: unplug.py <folder on the drive> <disk name>
"""

import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

folder, disk = Path(sys.argv[1]), sys.argv[2]
args = ["fio", f"--filename={folder}/test.dat", "--name=u", "--size=128M", "--rw=write", "--bs=1M", "--iodepth=8",
        "--direct=1", "--ioengine=io_uring", "--thread", "--runtime=290", "--time_based", "--output-format=json"]
began = time.monotonic()
p = subprocess.Popen(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
out = {}
t = threading.Thread(target=lambda: out.update(zip(("o", "e"), p.communicate())))
t.start()
gone = ended = None
last_write, last_change = None, began
while p.poll() is None or (gone and time.monotonic() - gone < 3):
    now = time.monotonic()
    try:
        w = Path(f"/sys/block/{disk}/stat").read_text().split()[6]
        if w != last_write:
            last_write, last_change = w, now
    except OSError:
        gone = gone or now
    if p.poll() is not None and ended is None:
        ended = now
    if gone and ended is None and now - gone > 40:
        print("fio still runs 40 s after the drive went; SIGKILL")
        p.kill()
    time.sleep(0.02)
t.join(5)
ended = ended or time.monotonic()
print("ran", round((gone or ended) - began, 1), "s before the drive went:", gone is not None)
if gone:
    print("last write seen", round(gone - last_change, 2), "s before; fio ended", round(ended - gone, 2), "s after")
print("exit", p.returncode)
text = out.get("o", "")
print("text before JSON:", text.split("{")[0].strip()[:400], "| stderr:", out.get("e", "").strip()[:300])
try:
    job = json.loads(text[text.index("{"):])["jobs"][0]
    print("job error", job["error"], "written MiB", job["write"]["io_bytes"] >> 20, "MB/s", round(job["write"]["bw_bytes"] / 1e6, 1))
except ValueError as e:
    print("no JSON:", e)
print("folder still there:", folder.exists(), "| mount listed:", str(folder.parent) in open("/proc/self/mountinfo").read())
try:
    print("device of the parent now", os.stat(folder.parent).st_dev)
except OSError as e:
    print("parent:", e.strerror)
again = subprocess.run([*args[:1], f"--filename={folder}/test.dat", "--name=v", "--size=1M", "--rw=write", "--bs=1M",
                        "--output-format=json"], capture_output=True, text=True)
print("the same job again: exit", again.returncode, again.stdout.split("{")[0].strip()[:300])
