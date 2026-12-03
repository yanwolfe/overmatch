"""K0 readings, per HOLDTRACE file, on a common horizon of H seconds after the drive's first
commanded tick (the trace's end is wall-clock, so it differs from run to run).

    k0.py H TRACE [TRACE...]

Hall tank (first spawn pose): legs completed (command sign changes), the final hold (hull ground
speed under 0.2 m/s from the last tick above it to the horizon) and where it begins (m from the
shuttle origin), holds of 3 s or more with the drive commanding motion, time with the hull
proxies on pieces carrying over half the weight, and over the final hold (or, with none, the
longest hold of 3 s or more): the weight split, belt and hull speed, the runs' push and load, delivered drive
force, the hull's height over its own pre-contact clearance. Approach: the most pitch and rise
before the first hold, and the hull's vertical acceleration (heave). What the belly rests on: the
pieces under the hull proxies' +y face carrying over 1 kN, over the hold (or the steps on the
belly). House tank: legs, longest hold and its mean speed through the 9-20 m band, out and back.
"""
import sys, os, math
sys.path.insert(0, os.path.join(os.path.dirname(__file__), '..', 'tank-held-by-rubble-2026-12-03-tools'))
from load import load

SPAWNS = [(-388.987, 159.726), (137.568, -301.732)]
H = float(sys.argv[1])


def pick(T, idx):
    return T[min(T, key=lambda e: math.dist((T[e][0]['pos'][0], T[e][0]['pos'][2]), SPAWNS[idx]))]


speed = lambda r: math.hypot(r['wv'][0], r['wv'][2])


def holds_of(rs):
    out, start = [], None
    for r in rs:
        if speed(r) < 0.2 and abs(r['cmd'][0]) > 0.5:
            start = start or r
        else:
            if start is not None:
                out.append((start['t'], r['t'], start['d']))
            start = None
    if start is not None:
        out.append((start['t'], rs[-1]['t'], start['d']))
    return out


def legs(rs):
    signs = [(r['cmd'][0] > 0) - (r['cmd'][0] < 0) for r in rs]
    signs = [s for s in signs if s]
    return sum(1 for a, b in zip(signs, signs[1:]) if a != b)


def bins(r, pred):
    return [h for h in r['hull'] if pred(h[0], h[1])]


def hall(rs, t0):
    W = rs[0]['m'] * 9.81
    end = t0 + H
    rs = [r for r in rs if r["t"] <= end]
    end = rs[-1]["t"]
    flat = sorted(r['clear'] for r in rs if t0 <= r['t'] < t0 + 2)
    flat = flat[len(flat) // 2]
    driven = [r for r in rs if r['t'] >= t0]
    contact = next((r['t'] for r in driven if r['chain'] and r['chain'][0]['n'] > 0), None)
    moving = [r for r in driven if speed(r) > 0.2]
    last = moving[-1]['t'] if moving else t0
    final = end - last
    long = [(round(a - t0, 1), round(b - a, 1), round(d, 2)) for a, b, d in holds_of(driven) if b - a >= 3.0]
    belly_t = 0.0
    for a, b in zip(driven, driven[1:]):
        wy = sum(h[6] for h in bins(b, lambda p, k: p == 'proxy' and k == 'piece'))
        if wy / W > 0.5:
            belly_t += b['t'] - a['t']
    if final >= 3.0:
        win = [r for r in driven if r['t'] > last]
    else:
        hs = sorted((h for h in holds_of(driven) if h[1] - h[0] >= 3.0), key=lambda h: h[1] - h[0])
        win = [r for r in driven if hs[-1][0] <= r['t'] < hs[-1][1]] if hs else []
    n = len(win)
    m = lambda f: sum(f(r) for r in win) / n if n else float('nan')
    share = lambda pred: m(lambda r: sum(h[6] for h in bins(r, pred))) / W * 100
    samp = m(lambda r: sum(s['fy'] for s in r['samp'])) / W * 100
    runs = lambda f: m(lambda r: sum(f(h) for h in bins(r, lambda p, k: p.startswith('run'))))
    first_hold = next((a for a, b, d in holds_of(driven) if b - a >= 3.0), end)
    appr = [r for r in driven if contact is not None and contact <= r['t'] < first_hold]
    acc = [abs(b['wv'][1] - a['wv'][1]) / (b['t'] - a['t']) for a, b in zip(driven, driven[1:]) if b['t'] > a['t']]
    acc_appr = [abs(b['wv'][1] - a['wv'][1]) / (b['t'] - a['t']) for a, b in zip(appr, appr[1:]) if b['t'] > a['t']]
    pct = lambda xs, q: sorted(xs)[min(len(xs) - 1, int(q * len(xs)))] if xs else float('nan')
    # What the belly rests on, over the hold window (or, with no window, the steps on the belly):
    # pieces under the hull proxies' +y face with their chunk count, mass (kg) and load (N).
    rest = win or [r for r in driven if sum(h[6] for h in bins(r, lambda p, k: p == 'proxy' and k == 'piece')) / W > 0.5]
    loaded = [[u for u in r['under'] if u[2] > 1000.0] for r in rest]
    per = [u for us in loaded for u in us]
    total = sum(u[2] for u in per)
    masses = sorted(u[1] for u in per)
    tops = sorted(max(u[2] for u in us) for us in loaded if us)
    under = dict(
        steps=len(rest), count=(sum(len(us) for us in loaded) / len(loaded) if loaded else 0.0),
        one=(sum(u[2] for u in per if u[0] == 1) / total * 100 if total else float('nan')),
        chunks=max((u[0] for u in per), default=0),
        mass=(masses[len(masses) // 2], masses[0], masses[-1]) if masses else None,
        top=(tops[len(tops) // 2] / 1e3) if tops else float('nan'),
    )
    return dict(
        under=under,
        legs=legs(driven), stop_d=(win[0]['d'] if n and final >= 3.0 else None), final=final,
        holds=long, longest=max((b - a for a, b, d in holds_of(driven)), default=0.0), belly=belly_t, window=('final hold' if final >= 3.0 else 'longest hold >= 3 s' if win else 'no hold >= 3 s'), n=n,
        w_belly=share(lambda p, k: p == 'proxy' and k == 'piece'),
        w_runs=share(lambda p, k: p.startswith('run') and k == 'piece'),
        w_stops=share(lambda p, k: p.startswith('stop') and k == 'piece'),
        w_terrain=samp, w_ground=share(lambda p, k: k == 'ground'),
        belt=m(lambda r: (r['belt'][0] + r['belt'][1]) / 2), hull_v=m(lambda r: -r['lv'][2]),
        run_push=runs(lambda h: -h[5][2]) / 1e3, run_load=runs(lambda h: h[4]) / 1e3,
        run_sat=runs(lambda h: h[9]), run_pts=runs(lambda h: h[3]),
        delivered=m(lambda r: r['pr']['delivered']) / 1e3,
        rise=m(lambda r: r['clear']) - flat, flat=flat, pitch=m(lambda r: r['ypr'][1]),
        touching=m(lambda r: r['chain'][0]['n'] if r['chain'] else 0),
        contact=(contact - t0 if contact else None),
        appr_pitch=max((abs(r['ypr'][1]) for r in appr), default=float('nan')),
        appr_rise=max((r['clear'] - flat for r in appr), default=float('nan')),
        appr_runs=(sum(sum(h[6] for h in bins(r, lambda p, k: p.startswith('run') and k == 'piece')) for r in appr) / len(appr) / W * 100) if appr else float('nan'),
        heave99=pct(acc_appr, 0.99), heave_max=max(acc_appr, default=float('nan')),
        heave99_all=pct(acc, 0.99), end=rs[-1]['t'] - t0,
    )


def house(rs, t0):
    end = t0 + H
    driven = [r for r in rs if t0 <= r['t'] <= end]
    out, back = [], []
    for r in driven:
        if 9 <= r['d'] <= 20:
            (out if r['cmd'][0] > 0 else back if r['cmd'][0] < 0 else []).append(speed(r))
    mean = lambda xs: sum(xs) / len(xs) if xs else float('nan')
    hs = [b - a for a, b, d in holds_of(driven)]
    return dict(legs=legs(driven), out=mean(out), back=mean(back), longest=max(hs, default=0.0))


for path in sys.argv[2:]:
    T = load(path)
    h_rs, o_rs = pick(T, 0), pick(T, 1)
    t0 = next(r['t'] for r in h_rs if r['cmd'][0] != 0)
    a, b = hall(h_rs, t0), house(o_rs, t0)
    name = os.path.basename(os.path.dirname(path))
    print(f"== {name}  (trace covers {a['end']:.1f} s after the first command; horizon {H} s)")
    print(f"  hall: legs {a['legs']}, final hold {a['final']:.1f} s" + (f" from {a['stop_d']:.2f} m" if a['stop_d'] is not None else "") +
          f", holds>=3 s [start after t0, length, d] {a['holds']}, longest hold {a['longest']:.1f} s, belly time {a['belly']:.1f} s, first contact {a['contact']}")
    print(f"     {a['window']} ({a['n']} steps): belly {a['w_belly']:.1f} %, runs {a['w_runs']:.1f} %, stops {a['w_stops']:.1f} %, sampled terrain {a['w_terrain']:.1f} %, solver ground {a['w_ground']:.1f} %")
    print(f"     belts {a['belt']:.2f} m/s, hull {a['hull_v']:.3f} m/s fwd, runs push {a['run_push']:.1f} kN on load {a['run_load']:.1f} kN ({a['run_sat']:.1f} of {a['run_pts']:.1f} points at the friction limit), delivered {a['delivered']:.1f} kN")
    print(f"     hull over its pre-contact clearance ({a['flat']:.3f} m): {a['rise']:.3f} m, pitch {a['pitch']:.2f} deg, pieces touching {a['touching']:.1f}")
    u = a['under']
    if u['steps']:
        print(f"     rests on ({u['steps']} steps; pieces under the hull carrying over 1 kN): {u['count']:.1f} pieces, one-chunk pieces carry {u['one']:.1f} % of that load, at most {u['chunks']} chunks, mass median {u['mass'][0]:.0f} kg (range {u['mass'][1]:.0f}-{u['mass'][2]:.0f}), most-loaded piece median {u['top']:.0f} kN")
    print(f"     approach (first contact to first 3 s hold): most |pitch| {a['appr_pitch']:.1f} deg, most rise {a['appr_rise']:.3f} m, runs carry {a['appr_runs']:.1f} % mean; heave |a_y| p99 {a['heave99']:.1f}, max {a['heave_max']:.1f} m/s^2; whole drive p99 {a['heave99_all']:.1f}")
    print(f"  house: legs {b['legs']}, 9-20 m mean speed out {b['out']:.2f} / back {b['back']:.2f} m/s, longest hold {b['longest']:.1f} s")
