"""Spike 5: find the drop in recorded curves of a sustained write.

Usage: drop.py <result.json>...
The level is the median of a window of 10 s. A drop is a level below 70 % of the best level so far that
stays below it to the end of the recording, for at least 20 s and two windows. Also tried on
made-up curves that must give a drop and on some that must not.
"""

import json
import random
import statistics as st
import sys

WINDOW, SHARE, HOLD = 10, 0.7, 20


def drop(speeds):
    """(seconds until the drop, MB written before it, level before, level after), or None."""
    levels = [st.median(speeds[i:i + WINDOW]) for i in range(len(speeds) - WINDOW + 1)]
    best, since = 0, None
    for i, level in enumerate(levels):
        if level >= SHARE * best:
            since = None
        elif since is None:
            since = i
        best = max(best, level)
    if since is None or len(levels) - since < HOLD:
        return None
    at = next(i for i in range(since, len(speeds)) if speeds[i] < SHARE * best)
    return at, round(sum(speeds[:at])), round(best, 1), round(st.mean(speeds[at:]), 1)


def made_up():
    noise = random.Random(1)
    flat = [500 * noise.uniform(0.9, 1.1) for _ in range(200)]
    stall = flat[:80] + [5] * 4 + flat[84:]
    slow = [500 - i for i in range(120)]
    hdd = [105 * noise.uniform(0.65, 1.1) for _ in range(120)]
    step = flat[:60] + [150 * noise.uniform(0.8, 1.2) for _ in range(100)]
    wild = flat[:60] + [noise.choice((20, 150, 160, 300)) for _ in range(100)]
    start = [100, 200, 300] + step
    late = flat[:190] + [150] * 10
    for name, curve, expected in (("flat", flat, False), ("one stall of 4 s", stall, False),
                                  ("slow decline to 76 %", slow, False), ("hard disk", hdd, False),
                                  ("step to 30 %", step, True), ("step with swings", wild, True),
                                  ("slow start, then step", start, True), ("drop 10 s before the end", late, False)):
        found = drop(curve)
        print(f"{'ok ' if (found is not None) == expected else 'BAD'} {name:26} {found}")


made_up()
for name in sys.argv[1:]:
    data = json.load(open(name))
    speeds = [s[1] for s in data["samples"]]
    print(f"{name.rsplit('/', 1)[-1]:28} {len(speeds)} s, {sum(speeds) / 1000:.1f} GB, drop {drop(speeds)}")
