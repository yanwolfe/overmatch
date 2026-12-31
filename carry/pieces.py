"""pieces.py <recordings> <name> <out>: a recorded drive of the video game as scenes for `ask`: per tick the building's state,
the loose pieces beside it and where each touches (game state only: blocks, joints, tons). Also the house and the first
probe's walk, as `convert.py` writes them."""
import collections, json, sys
import numpy as np
import convert as C

NO = 0xffffffff


def main(rec, name, out):
    d = C.Drive(f"{rec}/{name}.carry.gz", json.load(open(f"{rec}/{name}.recipe.json"))['instance'])
    house = C.House(d.heads[d.c]); house.write(f"{out}/{name}.house")
    C.walk(d, house, f"{out}/{name}.walk")
    states = {s['t']: s for s in d.states[d.c]}
    houses = {d.c: house}; shape = {}

    def shape_of(i, kg):
        """A piece's inertia about its centre, taken the same in every direction (its turn since it was built is not
        recorded), and its radius: ASSUMED where the piece was never named, a ball of 1,800 kg/m3."""
        if i not in shape:
            n = d.names.get(i); got = None
            if n is not None and n.get('c') in d.heads and n.get('chunks'):
                c = n['c']
                if c not in houses: houses[c] = C.House(d.heads[c])
                h = houses[c]; ks = np.array(n['chunks'], int); m = h.kg[ks]; com = (m[:, None] * h.com[ks]).sum(0) / m.sum(); r = h.com[ks] - com
                inertia = h.inertia[ks].sum(0) + (m[:, None, None] * ((r * r).sum(1)[:, None, None] * np.eye(3) - r[:, :, None] * r[:, None, :])).sum(0)
                got = (float(np.trace(inertia)) / 3 / float(m.sum()), float((np.linalg.norm(r, axis=1) + h.radius[ks]).max()))
            shape[i] = got
        if shape[i] is None:
            r = float((3 * kg / (4 * np.pi * 1800.0)) ** (1 / 3)); return 0.4 * kg * r * r, r
        return max(shape[i][0], 1e-4) * kg, max(shape[i][1], 0.01)

    kept = {}; lines = []; begun = False; seen = collections.Counter(); down = [0.0, 0]; along = [0, 0]; most = [0, 0]
    for t, bodies, points in d.ticks:
        by = {int(b['id']): b for b in bodies}
        loose = {i for i, b in by.items() if b['c'] != NO}
        mine = collections.defaultdict(list)
        for k, (kind, body) in enumerate(zip(points['kind'].tolist(), points['body'].tolist())):
            seen[kind] += 1
            if kind <= 3: mine[body].append(k)
        rows = []
        for i in sorted(loose):
            if i in mine: kept[i] = points[mine[i]].copy(); rows.append((kept[i], False))
            elif by[i]['asleep']:
                if i in kept: rows.append((kept[i], True))
            else: kept.pop(i, None)
        for i in list(kept):
            if i not in loose: del kept[i]
        touch = []; used = {}

        def idx(i):
            if i not in used: used[i] = len(used)
            return used[i]

        for q, old in rows:
            for p in q:
                kind = int(p['kind']); i = int(p['body']); n = -p['n'].astype(float); l = float(np.linalg.norm(n)); f = p['f'].astype(float)
                if l < 0.5: continue
                if not old:
                    along[1] += 1; along[0] += int(f @ p['n'].astype(float) >= 0)
                    if kind == 1 and np.linalg.norm(f) > 0: down[0] += float(p['n'][1]); down[1] += 1
                n = (n / l) @ house.R; at = (p['at'].astype(float) - house.p) @ house.R; mu = float(p['mu'])
                if kind == 2:
                    j = int(p['other'])
                    if j not in loose or j == i: continue
                    if old and not by[j]['asleep']: continue
                    touch.append((idx(i), 2, idx(j), at, n, mu))
                elif kind == 0 and int(p['c']) == d.c: touch.append((idx(i), 1, int(p['chunk']), at, n, mu))
                else: touch.append((idx(i), 0, 0, at, n, mu))
        order = sorted(used, key=used.get); text = f"{t} "; s = states.get(t)
        if not begun: text += C.state_line(s or {'gone': [], 'cracked': [], 'separated': []}, 0); begun = True
        else: text += C.state_line(s, 0) if s else '0'
        text += f" {len(order)}"
        for i in order:
            b = by[i]; kg = float(b['kg']); inertia, radius = shape_of(i, kg)
            text += f" {i} {C.num([kg])} {C.num((b['com'].astype(float) - house.p) @ house.R)} {C.num([inertia, radius])} {int(b['asleep'])}"
        text += f" {len(touch)}" + ''.join(f" {a} {to} {b} {C.num(at)} {C.num(n)} {C.num([mu])}" for a, to, b, at, n, mu in touch)
        belt = points[(points['kind'] == 5) & (points['c'] == d.c)]; sums = {}
        f = belt['f'].astype(float) @ house.R; at = (belt['at'].astype(float) - house.p) @ house.R
        for k in range(len(belt)):
            c = int(belt['chunk'][k]); sums[c] = sums.get(c, 0) + np.concatenate([f[k], np.cross(at[k] - house.com[c], f[k])])
        text += f" {len(sums)}" + ''.join(f" {c} {C.num(w)}" for c, w in sorted(sums.items()))
        lines.append(text); most = [max(most[0], len(order)), max(most[1], len(touch))]
    with open(f"{out}/{name}.scenes", 'w') as fh: fh.write(f"{len(lines)}\n" + '\n'.join(lines) + '\n')
    print(f"SCENES {name}: ticks {len(lines)}, first {d.ticks[0][0]}; most pieces touching at once {most[0]}, most touches {most[1]}; points by kind {dict(sorted(seen.items()))}; "
          f"force along the normal at {along[0]} of {along[1]} points; the ground's points, the normal's up part (from the piece into the ground, so near -1): {down[0] / max(down[1], 1):.2f} over {down[1]}; "
          f"pieces with a shape of their own {sum(v is not None for v in shape.values())} of {len(shape)}", flush=True)


if __name__ == '__main__':
    main(*sys.argv[1:4])
