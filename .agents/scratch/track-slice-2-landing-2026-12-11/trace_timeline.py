"""A coarse timeline of one traced case: per window of ticks, the fastest speed, the largest vertical
speed, where the piece is along and across the run (hull frame), and the run manifold's law and
force (mean over the ticks it touched) against the ground's.

trace_timeline.py <jsonl> "<case>" <window ticks>
"""
import json
import sys

DT = 1 / 32
case, width = sys.argv[2], int(sys.argv[3])
rows = [r for r in map(json.loads, open(sys.argv[1])) if r["case"] == case]
print(f"{'ticks':>9} {'speed':>6} {'|vy|':>6} {'|vxz|':>6} {'x':>6} {'z':>7} {'y':>6} run: touched, k total kN/m, depth m, F kN | ground F kN | faces")
for lo in range(0, len(rows), width):
    w = rows[lo:lo + width]
    speed = max(r["speed"] for r in w)
    vy = max(abs(r["v"][1]) for r in w)
    vxz = max((r["v"][0] ** 2 + r["v"][2] ** 2) ** 0.5 for r in w)
    runs = [m for r in w for m in r["m"] if m["with"] == "run" and m["touching"]]
    grounds = [sum(sum(m["imp"]) for m in r["m"] if m["with"] == "ground" and m["touching"]) / DT for r in w]
    k = [m["law"][0] * len(m["pen"]) for m in runs if m["law"]]
    depth = [max(m["pen"]) + m["law"][2] for m in runs if m["law"]]
    f = [sum(m["imp"]) / DT for m in runs]
    faces = sorted({m["face"] for m in runs})
    mean = lambda xs: sum(xs) / len(xs) if xs else float("nan")
    last = w[-1]
    print(
        f'{w[0]["t"]:4d}-{w[-1]["t"]:<4d} {speed:6.3f} {vy:6.3f} {vxz:6.3f} {last["p"][0]:6.3f} {last["p"][2]:7.3f} {last["p"][1]:6.3f}'
        f' run: {len(runs):2d}/{len(w)}, {mean(k) / 1e3:5.0f}, {mean(depth):.3f}, {mean(f) / 1e3:5.1f}'
        f' | {mean(grounds) / 1e3:5.1f} | {",".join(faces)}'
    )
