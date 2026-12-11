"""Per traced case: the fastest tick at rest (0 to 63), in the guard's pivot window (64 to 319) and
over the whole trace, with the vertical share of that speed and the piece's place along the run
(hull-frame z); the last tick the run touched it; and how many touching run manifolds were read on
a face other than the run's ground face. Read-only.

trace_peaks.py <trace jsonl>...
"""
import json
import sys
from collections import defaultdict

rows = defaultdict(list)
for path in sys.argv[1:]:
    for r in map(json.loads, open(path)):
        rows[r["case"]].append(r)


def share(r):
    return abs(r["v"][1]) / r["speed"] if r["speed"] else 0


for case, rs in rows.items():
    top = max(rs, key=lambda r: r["speed"])
    window = max(rs[64:320], key=lambda r: r["speed"])
    rest = max(rs[0:64], key=lambda r: r["speed"])
    touched = [r["t"] for r in rs if any(m["with"] == "run" and m["touching"] for m in r["m"])]
    other = sum(
        1
        for r in rs
        for m in r["m"]
        if m["with"] == "run" and m["touching"] and m["face"] != "Ground"
    )
    print(
        f'{case:24s} rest max {rest["speed"]:.3f}@{rest["t"]} | window max {window["speed"]:.3f}'
        f'@{window["t"]} vy-share {share(window):.2f} z {window["p"][2]:+.2f} | whole max '
        f'{top["speed"]:.3f}@{top["t"]} vy-share {share(top):.2f} z {top["p"][2]:+.2f} | last run '
        f'tick {max(touched, default=None)} | non-Ground run manifolds {other}'
    )
