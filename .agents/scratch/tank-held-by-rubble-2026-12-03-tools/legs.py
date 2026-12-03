"""Each tank's legs: per second, distance from the shuttle origin, hull and belt speed, weight
shares (belly/hull proxies on pieces, runs on pieces, stops, sampled terrain), clearance, pitch.

    legs.py TRACE TANK_INDEX [EVERY_S]
"""
import sys, os, math
sys.path.insert(0, os.path.dirname(__file__))
from load import load

T = load(sys.argv[1])
spawns = [(-388.987, 159.726), (137.568, -301.732)]
idx = int(sys.argv[2])
every = float(sys.argv[3]) if len(sys.argv) > 3 else 1.0
tank = min(T, key=lambda e: math.dist((T[e][0]['pos'][0], T[e][0]['pos'][2]), spawns[idx]))
rs = T[tank]
W = rs[0]['m'] * 9.81
nxt = 0.0
win = []
for r in rs:
    win.append(r)
    if r['t'] < nxt:
        continue
    nxt = r['t'] + every
    n = len(win)
    def share(pred):
        return sum(wy for x in win for part, kind, face, pts, jn, loc, wy, jt, m, sat, b in x['hull'] if pred(part, kind)) / n / W * 100
    samp = sum(s['fy'] for x in win for s in x['samp']) / n / W * 100
    m = lambda f: sum(f(x) for x in win) / n
    print(f"t={r['t']:5.1f} d={r['d']:6.2f} v={m(lambda x: -x['lv'][2]):6.2f} belt={m(lambda x: (x['belt'][0] + x['belt'][1]) / 2):6.2f} cmd={m(lambda x: x['cmd'][0]):5.2f} g={r['gear']}{'R' if r['rev'] else ''} "
          f"belly={share(lambda p, k: p == 'proxy' and k == 'piece'):5.1f} runs={share(lambda p, k: p.startswith('run')):5.1f} stops={share(lambda p, k: p.startswith('stop')):5.1f} samp={samp:5.1f} "
          f"clr={m(lambda x: x['clear']):6.3f} pitch={m(lambda x: x['ypr'][1]):6.2f} roll={m(lambda x: x['ypr'][2]):6.2f} p0={m(lambda x: x['chain'][0]['n'] if x['chain'] else 0):5.1f} del={m(lambda x: x['pr']['delivered']):7.0f}")
    win = []
