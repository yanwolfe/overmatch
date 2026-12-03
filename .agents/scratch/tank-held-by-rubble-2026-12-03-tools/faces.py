"""Hull contacts by face (the local direction of the normal into the tank) for one tank, window.

    faces.py TRACE TANK_INDEX T0 T1
Faces: +y belly (pushed up), +z nose (pushed back; forward is local -z), -z rear, +-x sides,
-y roof. Forces on the tank, N, mean over the window; up is world y, fwd is local -z.
"""
import sys, os, math
from collections import defaultdict
sys.path.insert(0, os.path.dirname(__file__))
from load import load

T = load(sys.argv[1])
spawns = [(-388.987, 159.726), (137.568, -301.732)]
idx = int(sys.argv[2])
t0, t1 = float(sys.argv[3]), float(sys.argv[4])
tank = min(T, key=lambda e: math.dist((T[e][0]['pos'][0], T[e][0]['pos'][2]), spawns[idx]))
rs = [r for r in T[tank] if t0 <= r['t'] < t1]
n = len(rs)
acc = defaultdict(lambda: [0.0] * 8)
for r in rs:
    for part, kind, face, pts, jn, loc, wy, jt, m, sat, bodies in r['hull']:
        a = acc[(part, kind, face)]
        for i, v in enumerate([pts, jn, wy, -loc[2], loc[0], jt, sat, bodies]):
            a[i] += v / n
print(f"{'part':6s} {'kind':9s} {'face':4s} {'pts':>6s} {'normal':>9s} {'up':>9s} {'fwd':>9s} {'lat':>9s} {'tang':>9s} {'sat':>5s} {'bodies':>6s}")
for key in sorted(acc, key=lambda k: -acc[k][1]):
    a = acc[key]
    if a[1] < 200:
        continue
    print(f"{key[0]:6s} {key[1]:9s} {key[2]:4s} {a[0]:6.1f} {a[1]:9.0f} {a[2]:9.0f} {a[3]:9.0f} {a[4]:9.0f} {a[5]:9.0f} {a[6]:5.1f} {a[7]:6.1f}")
