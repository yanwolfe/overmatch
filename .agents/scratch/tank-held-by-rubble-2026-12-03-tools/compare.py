"""One row per run for the hall tank: crossings (forward legs that reached the turn), time high-
centred (hull proxies carry over half the weight on pieces), mean forward speed while so, the
longest stretch under 0.2 m/s, and the share of driven time under 0.2 m/s after first contact.

    compare.py TRACE [TRACE...]
"""
import sys, os, math
sys.path.insert(0, os.path.dirname(__file__))
from load import load

spawn = (-388.987, 159.726)
print(f"{'run':14s} {'turns':>5s} {'highc s':>8s} {'v_hc m/s':>9s} {'still s':>8s} {'slow %':>7s} {'end s':>6s}")
for path in sys.argv[1:]:
    T = load(path)
    rs = T[min(T, key=lambda e: math.dist((T[e][0]['pos'][0], T[e][0]['pos'][2]), spawn))]
    W = rs[0]['m'] * 9.81
    turns, sign = 0, 0
    hc_t, hc_v, still, best, slow, driven = 0.0, 0.0, 0.0, 0.0, 0.0, 0.0
    contact = next(r['t'] for r in rs if r['chain'] and r['chain'][0]['n'] > 0)
    for a, b in zip(rs, rs[1:]):
        dt = b['t'] - a['t']
        s = (b['cmd'][0] > 0) - (b['cmd'][0] < 0)
        if s < 0 and sign > 0:
            turns += 1
        if s:
            sign = s
        belly = sum(h[6] for h in b['hull'] if h[0] == 'proxy' and h[1] == 'piece') / W
        speed = math.hypot(b['wv'][0], b['wv'][2])
        if belly > 0.5:
            hc_t += dt
            hc_v += -b['lv'][2] * dt
        still = still + dt if speed < 0.2 and b["t"] > contact else 0.0
        best = max(best, still)
        if b['t'] > contact and abs(b['cmd'][0]) > 0.5:
            driven += dt
            if speed < 0.2:
                slow += dt
    print(f"{os.path.basename(os.path.dirname(path)):14s} {turns:5d} {hc_t:8.1f} {hc_v / hc_t if hc_t else 0:9.3f} {best:8.1f} {slow / driven * 100:7.1f} {rs[-1]['t']:6.1f}")
