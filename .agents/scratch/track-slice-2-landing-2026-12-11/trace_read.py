"""Reads tmp/carry-trace.jsonl: per case, the fastest ticks, and the ticks around chosen ones.

trace_read.py <jsonl> summary
trace_read.py <jsonl> window "<case>" <from> <to>
"""
import json
import sys
from collections import defaultdict

DT = 1 / 32
rows = defaultdict(list)
for line in open(sys.argv[1]):
    r = json.loads(line)
    rows[r["case"]].append(r)


def fmt_manifold(m):
    face = m["face"] or m["with"]
    n = m["n"]
    law = m["law"]
    law_s = f' k{law[0] / 1e3:.0f}k r{law[2]:.3f}' if law else ""
    imp = sum(m["imp"])
    return (
        f'{face}[n {n[0]:+.2f},{n[1]:+.2f},{n[2]:+.2f} pts {len(m["pen"])} pen {max(m["pen"]):+.3f}'
        f' F {imp / DT / 1e3:.2f}kN{law_s}]'
    )


def line(r):
    p, v = r["p"], r["v"]
    ms = " ".join(fmt_manifold(m) for m in r["m"] if m["touching"])
    return (
        f'{r["t"]:4d} s{r["speed"]:6.3f} p {p[0]:+.3f},{p[1]:+.3f},{p[2]:+.3f} '
        f'v {v[0]:+.2f},{v[1]:+.2f},{v[2]:+.2f} w|{sum(x * x for x in r["w"]) ** 0.5:5.2f}| {ms}'
    )


if sys.argv[2] == "summary":
    for case, rs in rows.items():
        top = sorted(rs, key=lambda r: -r["speed"])[:6]
        print(f"== {case}")
        faces = defaultdict(int)
        for r in rs:
            for m in r["m"]:
                if m["with"] == "run" and m["touching"]:
                    faces[m["face"]] += 1
        print("   run manifold faces over all ticks:", dict(faces))
        first_cap = next((r["t"] for r in rs if any(m["face"] == "Cap" and m["touching"] for m in r["m"])), None)
        print("   first Cap tick:", first_cap)
        for r in sorted(top, key=lambda r: r["t"]):
            print("  ", line(r))
else:
    case, lo, hi = sys.argv[3], int(sys.argv[4]), int(sys.argv[5])
    for r in rows[case][lo:hi]:
        print(line(r))
