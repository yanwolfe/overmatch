"""Per traced case, over the pivot (tick 64 on): the fastest speed and largest vertical speed while
the piece's centre is in the carried middle of the run (hull-frame z above -1.9 m), with the range
of the run manifold's stiffness there (kN/m); and the same speeds at the rear end (z at or below
-1.9 m) while the run still touches it. Read-only.

trace_split.py <trace jsonl>...
"""
import json
import sys
from collections import defaultdict

rows = defaultdict(list)
for path in sys.argv[1:]:
    for r in map(json.loads, open(path)):
        rows[r["case"]].append(r)


def most(xs, key):
    return max((key(r) for r in xs), default=float("nan"))


for case, rs in rows.items():
    mid = [r for r in rs[64:] if r["p"][2] > -1.9]
    end = [
        r
        for r in rs[64:]
        if r["p"][2] <= -1.9 and any(m["with"] == "run" and m["touching"] for m in r["m"])
    ]
    ks = [
        m["law"][0] * len(m["pen"])
        for r in mid
        for m in r["m"]
        if m["with"] == "run" and m["touching"] and m["law"]
    ]
    print(
        f'{case:24s} mid: speed {most(mid, lambda r: r["speed"]):.3f} |vy| '
        f'{most(mid, lambda r: abs(r["v"][1])):.3f} k {min(ks) / 1e3:.0f}-{max(ks) / 1e3:.0f} | '
        f'end: speed {most(end, lambda r: r["speed"]):.3f} |vy| {most(end, lambda r: abs(r["v"][1])):.3f}'
    )
