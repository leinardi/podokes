"""Spike 4: try simple rules for "faster" and "slower" on recorded tests.

Usage: rules.py <result.json>...
Same against same: every pair of tests of the unchanged drive; any verdict is a false alarm.
Same against slower: every test against runs capped at 95 % and 90 % of the median; no verdict, or
the wrong one, is a miss. A capped run is steadier than a slower drive would be.
"""

import json
import statistics as st
import sys
from itertools import combinations


def seconds(run, limit):
    """The speed over the first seconds of a run, from its trace; None if the trace is too short."""
    rows = [(ms, kib) for ms, kib in run["trace"] if ms <= limit * 1000]
    if not rows or rows[-1][0] < limit * 800:
        return None
    total = last = 0
    for ms, kib in rows:
        total += kib * 1.024e-3 * (ms - last)
        last = ms
    return total / last


def percent(p):
    return lambda a, b: abs(st.median(b) / st.median(a) - 1) * 100 > p


def apart(a, b):
    return max(a) < min(b) or max(b) < min(a)


RULES = {
    "over 3 %": percent(3), "over 5 %": percent(5), "over 10 %": percent(10), "ranges apart": apart,
    "apart and over 3 %": lambda a, b: apart(a, b) and percent(3)(a, b),
    "apart and over 5 %": lambda a, b: apart(a, b) and percent(5)(a, b),
}

for name in sys.argv[1:]:
    data = json.load(open(name))
    runs = data["runs"]
    print(f"\n# {data['host']}, {data['disk']}, {len(runs)} runs, on mains {all(r['mains'] for r in runs)}")
    noisy = [(r["phase"], r["row"], r["number"], round(r["others"] / 1e6)) for r in runs if r["others"] > 50e6]
    print("runs with more than 50 MB written by others:", noisy or "none")
    rows = list(dict.fromkeys(r["row"] for r in runs if r["phase"] == "test"))
    for row in rows:
        tests = {}
        for r in runs:
            if r["phase"] == "test" and r["row"] == row:
                tests.setdefault(r["number"], []).append(r)
        speed = [[r["mbps"] for r in t] for t in tests.values()]
        mid = [st.median(v) for v in speed]
        print(f"\n## {row}: tests {[round(m, 1) for m in mid]}")
        print(f"   largest distance between two tests {(max(mid) / min(mid) - 1) * 100:.1f} %", end="")
        if len(speed[0]) > 1:
            print(f", inside one test {max(max(v) / min(v) - 1 for v in speed) * 100:.1f} %", end="")
        print()
        pairs = list(combinations(speed, 2))
        if len(speed[0]) == 1:  # one write a test: five tests stand for five repeats
            pairs = [([speed[i][0] for i in c], [speed[i][0] for i in range(len(speed)) if i not in c])
                     for c in combinations(range(len(speed)), 5) if 0 in c]
        capped = {p: [r["mbps"] for r in runs if r["phase"] == p and r["row"] == row] for p in ("cap95", "cap90")}
        for rule, differs in RULES.items():
            line = f"   {rule:20} false alarms {sum(differs(a, b) for a, b in pairs):3} of {len(pairs)}"
            for p, v in capped.items():
                if v:
                    tries = [(a, b) for a in speed for b in combinations(v, 3)]
                    miss = sum(not (differs(a, b) and st.median(b) < st.median(a)) for a, b in tries)
                    line += f", {p} missed {miss / len(tries) * 100:3.0f} %"
            print(line)
        if len(speed[0]) > 1:
            for limit in (1, 2, 3, 5):
                cut = [[seconds(r, limit) for r in t] for t in tests.values()]
                if all(x for t in cut for x in t):
                    m = [st.median(t) for t in cut]
                    off = max(abs(a / b - 1) for a, b in zip(m, mid)) * 100
                    alarms = sum(RULES["apart and over 5 %"](a, b) for a, b in combinations(cut, 2))
                    print(f"   first {limit} s: tests spread {(max(m) / min(m) - 1) * 100:.1f} %, off the full run by"
                          f" {off:.1f} % at most, false alarms (apart and over 5 %) {alarms}")
