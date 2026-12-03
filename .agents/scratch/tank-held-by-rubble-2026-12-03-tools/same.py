"""Are two runs the same world? Align each tank's rows at its first driven tick and compare
positions tick by tick; print the first tick where they part by more than 1 mm.

    same.py TRACE_A TRACE_B
"""
import sys, os, math
sys.path.insert(0, os.path.dirname(__file__))
from load import load

A, B = load(sys.argv[1]), load(sys.argv[2])
spawns = [(-388.987, 159.726), (137.568, -301.732)]
for idx, name in enumerate(['hall', 'house']):
    pick = lambda T: T[min(T, key=lambda e: math.dist((T[e][0]['pos'][0], T[e][0]['pos'][2]), spawns[idx]))]
    a, b = pick(A), pick(B)
    sa = next(i for i, r in enumerate(a) if r['cmd'][0] != 0)
    sb = next(i for i, r in enumerate(b) if r['cmd'][0] != 0)
    n = min(len(a) - sa, len(b) - sb)
    part = None
    worst = 0.0
    for k in range(n):
        dist = math.dist(a[sa + k]['pos'], b[sb + k]['pos'])
        worst = max(worst, dist)
        if part is None and dist > 1e-3:
            part = k
    print(f"{name}: {n} aligned ticks; first parting > 1 mm at tick {part}; largest separation {worst:.4f} m")
