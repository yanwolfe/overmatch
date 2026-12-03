"""Per tank: each leg of the shuttle (a run of one command sign), its time span, the distance
reached, and the longest stretch under 0.2 m/s inside it.

    laps.py TRACE [TRACE...]
"""
import sys, os, math
sys.path.insert(0, os.path.dirname(__file__))
from load import load

spawns = [(-388.987, 159.726), (137.568, -301.732)]
for path in sys.argv[1:]:
    T = load(path)
    print('==', os.path.basename(os.path.dirname(path)))
    for idx, name in enumerate(['hall', 'house']):
        rs = T[min(T, key=lambda e: math.dist((T[e][0]['pos'][0], T[e][0]['pos'][2]), spawns[idx]))]
        legs, cur = [], None
        for r in rs:
            sign = (r['cmd'][0] > 0) - (r['cmd'][0] < 0)
            if sign == 0:
                continue
            if cur is None or sign != cur[0]:
                cur = [sign, []]
                legs.append(cur)
            cur[1].append(r)
        out = []
        for sign, rows in legs:
            run, best = 0.0, 0.0
            for a, b in zip(rows, rows[1:]):
                run = run + (b['t'] - a['t']) if math.hypot(b['wv'][0], b['wv'][2]) < 0.2 else 0.0
                best = max(best, run)
            far = max(r['d'] for r in rows) if sign > 0 else min(r['d'] for r in rows)
            out.append(f"{'F' if sign > 0 else 'R'} {rows[0]['t']:.0f}-{rows[-1]['t']:.0f}s to {far:.1f} m (still {best:.1f} s)")
        print(f"  {name}: " + '; '.join(out))
