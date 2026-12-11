"""Tick by tick, one traced case over a range of ticks: the piece's velocity, height and along-run
place (hull frame), spin, its long axis's rise, the ground's force on it with its number of
touching ground manifolds and their deepest point, and each touching run manifold: its normal
leaving the run (hull frame), its points' penetration range, its law's stiffness summed over its
points and its stored impulse over the step (which overstates the force, see the report).
Read-only.

trace_window.py <trace jsonl> "<case>" <from tick> <to tick>
"""
import json
import sys

DT = 1 / 32
case, lo, hi = sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
rows = [r for r in map(json.loads, open(sys.argv[1])) if r["case"] == case]
for r in rows[lo:hi]:
    run = [m for m in r["m"] if m["with"] == "run" and m["touching"]]
    gs = [m for m in r["m"] if m["with"] == "ground" and m["touching"]]
    g = sum(sum(m["imp"]) for m in gs) / DT
    gpen = max([max(m["pen"]) for m in gs] or [0])
    s = " ".join(
        f'[n {m["n"][0]:+.2f},{m["n"][1]:+.2f},{m["n"][2]:+.2f} pts {len(m["pen"])} '
        f'pen {min(m["pen"]):+.3f}..{max(m["pen"]):+.3f} '
        + (f'k {m["law"][0] * len(m["pen"]) / 1e3:.0f} ' if m["law"] else "k - ")
        + f'F {sum(m["imp"]) / DT / 1e3:.1f}]'
        for m in run
    )
    v = r["v"]
    spin = sum(x * x for x in r["w"]) ** 0.5
    print(
        f'{r["t"]} v {v[0]:+.2f},{v[1]:+.2f},{v[2]:+.2f} z {r["p"][2]:+.3f} y {r["p"][1]:.3f} '
        f'w {spin:.2f} axis {r["x_axis"][1]:+.3f} ground {g / 1e3:.1f}kN in {len(gs)} '
        f'pen {gpen:.4f} run {s}'
    )
