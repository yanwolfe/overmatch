"""The run law's spring on each traced piece, Σ k·(penetration + rest) over the points of every
touching run manifold with a law: its range and mean at rest (ticks 0 to 63) and over ticks 128 to
255 of the pivot (kN). Read-only.

trace_loads.py <trace jsonl>...
"""
import json
import sys
from collections import defaultdict

rows = defaultdict(list)
for path in sys.argv[1:]:
    for r in map(json.loads, open(path)):
        rows[r["case"]].append(r)


def spring(r):
    s = 0.0
    for m in r["m"]:
        if m["with"] == "run" and m["touching"] and m["law"]:
            k, c, rest = m["law"]
            s += sum(k * max(p + rest, 0) for p in m["pen"])
    return s


for case, rs in rows.items():
    rest = [spring(r) for r in rs[0:64]]
    mid = [spring(r) for r in rs[128:256]]
    print(
        f"{case:24s} rest {min(rest) / 1e3:5.1f}-{max(rest) / 1e3:5.1f} kN mean "
        f"{sum(rest) / len(rest) / 1e3:5.1f} | pivot 128-255 {min(mid) / 1e3:5.1f}-"
        f"{max(mid) / 1e3:5.1f} mean {sum(mid) / len(mid) / 1e3:5.1f}"
    )
