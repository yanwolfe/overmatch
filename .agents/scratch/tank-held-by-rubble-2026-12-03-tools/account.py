"""Force account of one tank over time windows: weight split and forward split (N), drive state.

    account.py TRACE TANK_INDEX T0 T1 [WINDOW_S]
TANK_INDEX: 0 = first spawn pose's tank (lowest-x spawn ordering is not assumed: the tank whose
first position is nearest the first spawn pose in the workload).
Forward is the hull's local -z; up is world y. Forces on the tank.
"""
import sys, os, math
from collections import defaultdict
sys.path.insert(0, os.path.dirname(__file__))
from load import load

T = load(sys.argv[1])
spawns = [(-388.987, 159.726), (137.568, -301.732)]
idx = int(sys.argv[2])
t0, t1 = float(sys.argv[3]), float(sys.argv[4])
win = float(sys.argv[5]) if len(sys.argv) > 5 else 2.0
tank = min(T, key=lambda e: math.dist((T[e][0]['pos'][0], T[e][0]['pos'][2]), spawns[idx]))
rs = [r for r in T[tank] if t0 <= r['t'] < t1]


def mean(xs):
    xs = list(xs)
    return sum(xs) / len(xs) if xs else 0.0


bins = defaultdict(list)
for r in rs:
    bins[int((r['t'] - t0) // win)].append(r)
for b in sorted(bins):
    w = bins[b]
    up = defaultdict(float)
    fwd = defaultdict(float)
    lat = defaultdict(float)
    norm = defaultdict(float)
    tang = defaultdict(float)
    sat = defaultdict(float)
    pts = defaultdict(float)
    mu = defaultdict(list)
    nb = defaultdict(float)
    for r in w:
        for s in r['samp']:
            key = f"samp{'LR'[s['side']]}-{s['on']}"
            up[key] += s['fy'] / len(w)
            fwd[key] += -(s['fn'][2] + s['ft'][2]) / len(w)
            lat[key] += (s['fn'][0] + s['ft'][0]) / len(w)
            norm[key] += s['load'] / len(w)
            tang[key] += math.hypot(s['ft'][0], s['ft'][2]) / len(w)
            mu[key].append(s['mu'])
        for part, kind, face, n, jn, loc, wy, jt, m, saturated, bodies in r['hull']:
            p = part if not part.startswith('stop') else 'stop'
            key = f"{p}-{kind}"
            up[key] += wy / len(w)
            fwd[key] += -loc[2] / len(w)
            lat[key] += loc[0] / len(w)
            norm[key] += jn / len(w)
            tang[key] += jt / len(w)
            sat[key] += saturated / len(w)
            pts[key] += n / len(w)
            nb[key] += bodies / len(w)
            mu[key].append(m)
    weight = w[0]['m'] * 9.81
    print(f"--- t {t0 + b * win:5.1f}-{t0 + (b + 1) * win:5.1f}  d={mean(r['d'] for r in w):.2f} v_fwd={mean(-r['lv'][2] for r in w):.3f} belt={mean(r['belt'][0] for r in w):.2f}/{mean(r['belt'][1] for r in w):.2f} gear={w[-1]['gear']} rpm={mean(r['rpm'] for r in w):.0f} cmd={mean(r['cmd'][0] for r in w):.2f} clear={mean(r['clear'] for r in w):.3f} pitch={mean(r['ypr'][1] for r in w):.2f} roll={mean(r['ypr'][2] for r in w):.2f}")
    pr = lambda k: mean(r['pr'][k] for r in w)
    print(f"    drive: forces L/R {mean(r['pr']['forces'][0] for r in w):.0f}/{mean(r['pr']['forces'][1] for r in w):.0f} N, sampled reactions L/R {mean(r['pr']['reactions'][0] for r in w):.0f}/{mean(r['pr']['reactions'][1] for r in w):.0f} N, delivered {pr('delivered'):.0f}, clutch_n {pr('clutch_n'):.0f}, locked {mean(r['pr']['locked'] for r in w):.2f} driving {mean(r['pr']['driving'] for r in w):.2f} slide {mean(r['pr']['brakes_slide'] for r in w):.2f}; grip cap {mean(r['grip']['cap'] for r in w):.0f}")
    print(f"    weight {weight:.0f} N; sum up {sum(up.values()):.0f}; sum fwd {sum(fwd.values()):.0f}")
    print(f"    {'source':22s} {'up N':>9s} {'up %':>6s} {'fwd N':>9s} {'lat N':>9s} {'normal':>9s} {'tang':>9s} {'pts':>5s} {'sat':>5s} {'bod':>5s} {'mu':>5s}")
    for key in sorted(up, key=lambda k: -abs(up[k]) - abs(fwd[k])):
        print(f"    {key:22s} {up[key]:9.0f} {100 * up[key] / weight:6.1f} {fwd[key]:9.0f} {lat[key]:9.0f} {norm[key]:9.0f} {tang[key]:9.0f} {pts[key]:5.1f} {sat[key]:5.1f} {nb[key]:5.1f} {mean(mu[key]):5.3f}")
    chains = [r['chain'] for r in w if r['chain']]
    if chains:
        print(f"    chain (forces on the set, fwd = tank forward, N): k n weight | tank_fwd out_fwd standing_fwd ground_fwd | tank_up out_up standing_up ground_up")
        for k in range(9):
            rows = [c[k] for c in chains if len(c) > k]
            print(f"      k={k} n={mean(c['n'] for c in rows):5.1f} w={mean(c['w'] for c in rows):8.0f} | {mean(-c['tank'][2] for c in rows):9.0f} {mean(-c['out'][2] for c in rows):9.0f} {mean(-c['standing'][2] for c in rows):9.0f} {mean(-c['ground'][2] for c in rows):9.0f} | {mean(c['y'][0] for c in rows):9.0f} {mean(c['y'][1] for c in rows):9.0f} {mean(c['y'][2] for c in rows):9.0f} {mean(c['y'][3] for c in rows):9.0f}")
