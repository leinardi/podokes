"""Spike 4: what if every repeat had its own new file?

Usage: rounds.py <result.json>...
Takes one run of a row from each recorded test, as if each test were one repeat, and splits the
tests into two results of five or three repeats in every possible way. The second result is also
scaled down, as a stand-in for a drive that is slower by that much with the same spread.
Verdict: the ranges do not overlap and the medians differ by more than 5 %. When results differ only
by chance and all values are distinct, the ranges of 5 against 5 are apart in 2 of 252 splits by
construction, and 3 against 3 in 1 of 10.
"""

import json
import statistics as st
import sys
from itertools import combinations


def verdict(a, b):
    if min(a) > max(b) and st.median(b) < st.median(a) * 0.95:
        return "slower"
    if max(a) < min(b) and st.median(b) > st.median(a) * 1.05:
        return "faster"
    return None


for name in sys.argv[1:]:
    data = json.load(open(name))
    print(f"\n# {data['host']}, {data['disk']}")
    rows = list(dict.fromkeys(r["row"] for r in data["runs"] if r["phase"] == "test"))
    for row in rows:
        one = {}
        for r in data["runs"]:
            if r["phase"] == "test" and r["row"] == row:
                one.setdefault(r["number"], r["mbps"])
        values = list(one.values())
        line = f"{row:16} halves in time: {verdict(values[:5], values[5:])}"
        for size in (5, 3):
            splits = [(a, b) for a in combinations(range(10), size)
                      for b in combinations([i for i in range(10) if i not in a], size)]
            found = []
            for factor in (1, 0.9, 0.8, 0.7, 0.5):
                said = [verdict([values[i] for i in a], [values[i] * factor for i in b]) for a, b in splits]
                found.append(sum(v is not None if factor == 1 else v == "slower" for v in said) / len(said))
            line += f" | {size} repeats: false {found[0] * 100:.1f} %, sees -10/-20/-30/-50 %: " + "/".join(
                f"{f * 100:.0f}" for f in found[1:])
        print(line)
