"""Where and how long each tank is held, and the force account over its final hold.

    stop.py TRACE [TRACE...]
A hold: the hull's speed (|world velocity| in the ground plane) stays under 0.2 m/s with the
drive commanding motion; the final hold runs from the last tick above 0.2 m/s to the trace's end.
Shares are of the tank's weight, mean over the final hold; forward is the hull's local -z.
"""
import sys, os, math
sys.path.insert(0, os.path.dirname(__file__))
from load import load

spawns = [(-388.987, 159.726), (137.568, -301.732)]
names = ['hall', 'house']
for path in sys.argv[1:]:
    T = load(path)
    print('==', path)
    for idx, name in enumerate(names):
        tank = min(T, key=lambda e: math.dist((T[e][0]['pos'][0], T[e][0]['pos'][2]), spawns[idx]))
        rs = T[tank]
        speed = lambda r: math.hypot(r['wv'][0], r['wv'][2])
        end = rs[-1]['t']
        moving = [r for r in rs if speed(r) > 0.2 and r['t'] > 8]
        last = moving[-1]['t'] if moving else None
        # Longest hold anywhere (speed < 0.2 with |cmd| > 0.5) after the first contact.
        best, cur, start = 0.0, 0.0, None
        holds = []
        for r in rs:
            if r['t'] < 8:
                continue
            if speed(r) < 0.2 and abs(r['cmd'][0]) > 0.5:
                if start is None:
                    start = r
            else:
                if start is not None:
                    holds.append((start['t'], r['t'], start['d']))
                start = None
        if start is not None:
            holds.append((start['t'], end, start['d']))
        long = [h for h in holds if h[1] - h[0] >= 3.0]
        hold = [r for r in rs if last is not None and r['t'] > last] if last else rs
        def share(pred):
            tot = 0.0
            for r in hold:
                for part, kind, face, n, jn, loc, wy, jt, m, sat, bodies in r['hull']:
                    if pred(part, kind):
                        tot += wy
            return tot / len(hold) / (hold[0]['m'] * 9.81) * 100 if hold else 0
        samp = (sum(s['fy'] for r in hold for s in r['samp']) / len(hold) / (hold[0]['m'] * 9.81) * 100) if hold else 0
        mean = lambda f: sum(f(r) for r in hold) / len(hold) if hold else 0
        print(f"  {name}: trace end {end:.1f} s; last above 0.2 m/s at {last}; final hold {end - last if last else 0:.1f} s at d={hold[0]['d'] if hold else 0:.2f} m; holds >= 3 s: {[(round(a, 1), round(b - a, 1), round(d, 2)) for a, b, d in long]}")
        if last is not None and end - last > 3:
            print(f"     weight on: belly/hull proxies on pieces {share(lambda p, k: p == 'proxy' and k == 'piece'):.1f} %, runs on pieces {share(lambda p, k: p.startswith('run') and k == 'piece'):.1f} %, stops on pieces {share(lambda p, k: p.startswith('stop') and k == 'piece'):.1f} %, sampled terrain+standing {samp:.1f} %, solver on ground {share(lambda p, k: k == 'ground'):.1f} %, on standing {share(lambda p, k: k == 'standing'):.1f} %")
            print(f"     belts {mean(lambda r: r['belt'][0]):.2f}/{mean(lambda r: r['belt'][1]):.2f} m/s, hull {mean(lambda r: -r['lv'][2]):.3f} m/s fwd, clearance {mean(lambda r: r['clear']):.3f} m, pitch {mean(lambda r: r['ypr'][1]):.2f}, roll {mean(lambda r: r['ypr'][2]):.2f}, delivered {mean(lambda r: r['pr']['delivered']):.0f} N, pieces touching {mean(lambda r: r['chain'][0]['n'] if r['chain'] else 0):.1f}")
