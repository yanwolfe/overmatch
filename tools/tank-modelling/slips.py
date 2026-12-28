"""Slips in a finished tank model that a player's eye finds at once: moves every joint to both its ends and says what is wrong.

    bl.sh slips.py <tank.json> [--beside <another tank.json>] [--sheet sheet.png]

The tank is in the form the browser viewer reads, packed or not, its .bin beside the .json. The report is worst first; a line
names part, node, driver, position and millimetres. `--beside` compares detail with another tank. `--sheet` draws what only an
eye can judge: each layer alone, then each joint at rest and at both ends, what moves in orange; it needs ImageMagick's `magick`.
No window, no graphics card. A minute or two a tank, the sheet included.

It knows no tank and no part. People are the parts of the layer `crew` that have a shape for rounds: they bend, so nothing is
held by them or runs into them.
"""
import argparse, json, subprocess, sys, tempfile
from collections import defaultdict
from pathlib import Path
sys.dont_write_bytecode = True; HERE = Path(__file__).resolve().parent; sys.path.insert(0, str(HERE))
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

# Resolution, metres: what counts as touching, and what an eye sees as apart. Parts are built with 2 mm of air between them.
TOUCH, HELD, SEEN = .0015, .004, .005


def tree(V, T): return BVHTree.FromPolygons(V.tolist(), T.tolist(), all_triangles=True)


def bodies(T, n):
    """One number per corner: corners joined through triangles, or through pairs, have the same."""
    L = np.arange(n)
    while True:
        M = L.copy(); np.minimum.at(M, T.ravel(), np.repeat(L[T].min(1), T.shape[1])); M = M[M]
        if (M == L).all(): return L
        L = M


class Piece:
    """One closed body of a mesh, in the tank at rest. A fastener counts as a piece of the part it is `with`."""
    def __init__(self, mesh, node, V, T):
        self.part, self.layer, self.mat, self.on, self.V, self.T = mesh.get('with') or mesh['part'], mesh['group'], mesh['mat'], node, V, T
        self.lo, self.hi, self.tree = V.min(0), V.max(0), tree(V, T)
        t = V[T]; a = np.linalg.norm(np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]), axis=1); g = np.random.default_rng(0)
        k = g.choice(len(T), 400, p=a / a.sum()); u = np.sort(g.random((400, 2)), axis=1)     # points spread over its surface
        self.points = np.r_[V, np.einsum('ij,ijk->ik', np.c_[u[:, 0], u[:, 1] - u[:, 0], 1 - u[:, 1]], t[k])]


class Tank:
    def __init__(self, path):
        d = json.loads(path.read_text()); blob = path.with_suffix('.bin').read_bytes(); self.parts = d['parts']
        self.nodes, self.drivers = d['rig']['nodes'], d['rig']['drivers']; self.P, self.unseen = [], defaultdict(set)
        self.low, self.open = d['rig'].get('low') or [self.drivers['pitch']['min']] * 72, d['rig'].get('open', {}); self.lids = self.open.keys() - {'pitch'}
        self.layers = defaultdict(set, {k: set(v.get('also', ())) for k, v in d['parts'].items()}); passing = d['rig'].get('shown', {})     # there only for a moment of the shot
        for m in d['meshes']:
            if not m.get('with'): self.layers[m['part']].add(m['group'])
        self.people = {m['part'] for m in d['meshes'] if m['group'] == 'crew' and m['layer'] == 'round'}
        for m in d['meshes']:
            if m['layer'] == 'round':
                for n in m['on']: self.unseen[n].add(m['part'])
            elif m.get('kind') is None and m['part'] not in d['belt']['links'] and not passing.keys() & set(m['on']): self.read(m, blob)      # the viewer lays shells and links itself
        self.on = np.array([p.on for p in self.P]); self.lo, self.hi = (np.array([getattr(p, k) for p in self.P]) for k in ('lo', 'hi'))
        self.all = np.array([i for i, p in enumerate(self.P) if p.part not in self.people]); self.rest = self.pose({})
        self.touching = {(i, j) for i, j in self.close(self.all, self.all, self.rest, TOUCH) if i < j and self.gap(i, j, self.rest, TOUCH) < TOUCH}
    def read(self, m, blob):
        n = m.get('v') or m['n']; V = np.frombuffer(blob, '<i2', n * 4, m['at']).reshape(-1, 4)[:, :3] * m['scale'] / 32767
        I = np.frombuffer(blob, '<u4' if m['wide'] else '<u2', m['i'], m['at'] + n * 12).astype(int) if 'v' in m else np.arange(n)
        V, same = np.unique(V.round(6), axis=0, return_inverse=True); T = same.ravel()[I].reshape(-1, 3)
        T = T[(T[:, 0] != T[:, 1]) & (T[:, 1] != T[:, 2]) & (T[:, 2] != T[:, 0])]; body = bodies(T, len(V))[T[:, 0]]
        for place, node in zip(m['inst'], m['on']):
            M = np.array(place).reshape(4, 4).T; W = V @ M[:3, :3].T + M[:3, 3]
            for b in np.unique(body): k, t = np.unique(T[body == b], return_inverse=True); self.P.append(Piece(m, node, W[k], t.reshape(-1, 3)))
    def above(self, n):
        while n != 'Hull': yield n; n = self.nodes[n]['up']
    def pose(self, at):
        """Every node's matrix with the drivers `at` these values and the rest at 0."""
        M = {'Hull': Matrix()}
        for name in self.nodes:
            for n in reversed(list(self.above(name))):
                if n in M: continue
                a = self.nodes[n]; v = sum(f * at.get(k, 0) for k, f in a['by'].items()); u, c = Vector(a['axis']).normalized(), Vector(a['at'])
                M[n] = M[a['up']] @ (Matrix.Translation(u * v) if a['how'] == 'slide' else Matrix.Translation(c) @ Matrix.Rotation(np.radians(v), 4, u) @ Matrix.Translation(-c))
        return M
    def moved(self, test):
        """The pieces that hang on a node for which `test` holds, or on one below it."""
        good = {n for n in set(self.on) if any(test(q) for q in self.above(n))}; return np.array([i for i in self.all if self.on[i] in good], int)
    def rows(self, k): return np.array(self.open[k] if 'pitch' in self.open else [self.open[k]])
    def clear(self, k):
        """A heading at which the rig lets this driver go furthest: a lid is not judged under the gun."""
        return {'yaw': int(self.rows(k).min(0).argmax()) * 5} if k in self.lids else {}
    def free(self, k, yaw, pitch):
        """How far the rig opens a lid there: the smallest of the numbers round that heading and height, as the viewer reads them."""
        H = np.array(self.open.get('pitch', [0])); T = self.rows(k); up = min(np.searchsorted(H, pitch), len(H) - 1); down = max(np.searchsorted(H, pitch, 'right') - 1, 0)
        return min(T[a][int(b) % 72] for a in (down, up) for b in (np.floor(yaw / 5), np.ceil(yaw / 5)))
    def ends(self, n, k):
        """Where to look at a node: both ends of the driver, or three quarters of a turn when it spins."""
        a, d = self.nodes[n], self.drivers[k]; f = abs(a['by'][k])
        return [q * 90 / f for q in (1, 2, 3)] if a['how'] == 'turn' and f * (d['max'] - d['min']) >= 360 else [v for v in (d['min'], d['max']) if v]
    def close(self, A, B, M, air=0.):
        """Pairs whose boxes come within `air` of each other."""
        def boxes(I):
            c, h = (self.lo[I] + self.hi[I]) / 2, (self.hi[I] - self.lo[I]) / 2
            for n in set(self.on[I]): m = np.array(M[n]); k = self.on[I] == n; c[k] = c[k] @ m[:3, :3].T + m[:3, 3]; h[k] = h[k] @ abs(m[:3, :3]).T
            return c - h, c + h
        if not len(A) or not len(B): return []
        (la, ha), (lb, hb) = boxes(A), boxes(B); return [(int(A[x]), int(B[y])) for x, y in np.argwhere(((la[:, None] < hb + air) & (ha[:, None] > lb - air)).all(2))]
    def seen_from(self, i, j, M, X):
        """Points of piece i as they stand to piece j."""
        m = np.array(M[self.on[j]].inverted() @ M[self.on[i]]); return X @ m[:3, :3].T + m[:3, 3]
    def cross(self, i, j, M):
        a, b = self.P[i], self.P[j]; V = self.seen_from(i, j, M, a.V); t = tree(V, a.T) if self.on[i] != self.on[j] else a.tree; return V, t, t.overlap(b.tree)
    def gap(self, i, j, M, most):
        """The air between two pieces, up to `most`."""
        if self.cross(i, j, M)[2]: return 0
        for a, b in ((i, j), (j, i)):
            X = self.seen_from(a, b, M, self.P[a].points); X = X[((X > self.lo[b] - most) & (X < self.hi[b] + most)).all(1)]
            for x in X.tolist():
                r = self.P[b].tree.find_nearest(x, most)[3]
                if r is not None: most = min(most, r)
        return most
    def air(self, L, others, M, most=.3):
        """The air round a group of pieces, and the piece that is nearest."""
        who = None
        for reach in (HELD, .03, most):                                                         # the near ones first
            for i, j in self.close(np.array(L), others, M, reach):
                g = self.gap(i, j, M, most)
                if g < most: most, who = g, j
                if most < HELD: return most, who
            if most <= reach: break
        return most, who
    def deep(self, i, j, M):
        """How far one of two crossing pieces stands inside the other."""
        V, t, both = self.cross(i, j, M); a, b = self.P[i], self.P[j]; most = 0; w = np.array([(x, y, 5 - x - y) for x in range(6) for y in range(6 - x)]) / 5
        for X, tri, other in ((V[a.T], {x for x, _ in both}, b.tree), (b.V[b.T], {y for _, y in both}, t)) if both else ():
            for x in (w @ X[sorted(tri)]).reshape(-1, 3).tolist():
                at, n, _, r = other.find_nearest(x)
                if r > most and (Vector(x) - at).dot(n) < 0: most = r
        return most
    def groups(self, I, links):
        """The pieces I in groups that `links` hold together."""
        I = set(map(int, I)); E = np.array([e for e in links if I.issuperset(e)], int).reshape(-1, 2); L = bodies(E, len(self.P)); out = defaultdict(list)
        for i in sorted(I): out[L[i]].append(i)
        return list(out.values())
    def span(self, L): return (self.hi[L].max(0) - self.lo[L].min(0)).max()
    def name(self, L):
        parts = sorted({self.P[i].part for i in L}); n = '/'.join(sorted({self.on[i] for i in L})[:2]); c = ((self.lo[L].min(0) + self.hi[L].max(0)) * 500).round().astype(int).tolist()
        return f'{", ".join(parts[:3])}{" and more" if len(parts) > 3 else ""} on {n} ({len(L)} piece{"s" * (len(L) > 1)} round {c})'


# ---------------------------------------------------------------------------------------------- the checks: (millimetres, words)
mm = lambda v: round(float(v) * 1000)
more = lambda F: f', and {len(F) - 1} more like it' if len(F) > 1 else ''


def undrawn(t):
    """A node that moves only the shape a round meets: the drawn part stands still."""
    for n in t.unseen:
        if n != 'Hull' and not len(t.moved(lambda q: q == n)):
            for k, f in t.nodes[n]['by'].items():
                d = t.drivers[k]; far = f * (d['max'] - d['min'])
                yield (abs(mm(far)) if t.nodes[n]['how'] == 'slide' else 0), f'{", ".join(sorted(t.unseen[n]))} on {n}: `{k}` moves only the shape a round meets, nothing drawn goes with it'


def joints(t):
    """What touched across a joint and touches nothing it was held by at one of its ends; two halves of one part that no longer meet."""
    for n, a in t.nodes.items():
        B = t.moved(lambda q: q == n); inside = set(B.tolist()); over = {e for e in t.touching if len(inside.intersection(e)) == 1}; across = {i for e in over for i in e}
        still = [i for i in t.all if i not in inside and t.on[i] in {'Hull', *t.above(a['up'])}]
        for k in a['by']:
            at = [(v, t.pose({**t.clear(k), k: v})) for v in t.ends(n, k)]; loose = defaultdict(list)
            for L in t.groups(t.all, t.touching - over):
                if len(L) > len(t.all) / 4 or not across.intersection(L): continue
                parts = {t.P[i].part for i in L}; rest = np.setdiff1d(t.all, L)
                hold = {j for i, j in t.close(np.array(L), rest, t.rest, HELD) if t.gap(i, j, t.rest, HELD) < HELD} | {j for j in rest if t.P[j].part in parts}
                g, v = max((t.air(L, np.array(sorted(hold)), M)[0], v) for v, M in at)
                if g >= HELD: loose[t.P[L[0]].part, L[0] in inside].append((g, v, L))
            for (_, goes), F in loose.items(): g, v, L = max(F, key=lambda f: f[0]); yield mm(g), f'{t.name(L)}{more(F)}: {"goes with" if goes else "stays behind"} `{k}` {v:.3g} and touches nothing there that held it'
            if a['how'] == 'slide' or len(at) > 2 or loose: continue
            for part in {t.P[i].part for i in B} & {t.P[i].part for i in still}:
                own = lambda I: np.array([i for i in I if t.P[i].part == part]); F = [h for i, j in t.close(own(B), own(still), t.rest, .05) if (h := halves(t, i, j, at))]
                g, v, rest, shift, i, j = min((h for h in F if h[2] < min(h[2] for h in F) + TOUCH), default=(0,) * 6)
                if g >= HELD: yield mm(shift), f'{part}: its half on {t.on[i]} and its half on {t.on[j]} {"meet" if rest < HELD else f"stand {mm(rest)} mm apart"} at rest and shift against each other at `{k}` {v:.3g}'


def halves(t, i, j, at):
    """How badly two pieces that meet at rest fit when the joint moves. A ball in its socket or a pin in its eye fits as before."""
    worst = (9e9,)
    for a, b in ((i, j), (j, i)):
        X = t.P[a].points; X = X[((X > t.lo[b] - .05) & (X < t.hi[b] + .05)).all(1)]; r = np.array([t.P[b].tree.find_nearest(x)[3] for x in X.tolist()])
        if not len(r) or r.min() > .05: continue
        X = X[r < r.min() + .003]; c = X.mean(0); moved = []
        for v, M in at:
            Y = t.seen_from(a, b, M, X); moved.append((np.median([t.P[b].tree.find_nearest(y)[3] for y in Y.tolist()]) - r.min(), v, r.min(), np.linalg.norm(Y.mean(0) - c), a, b))
        worst = min(worst, max(moved))
    return worst if len(worst) > 1 else None


def floats(t):
    """What touches nothing at all; and bolts, brackets and clamps that hold on to another layer only, so they hang in the air when their own is shown alone."""
    found = defaultdict(list)
    for L in t.groups(t.all, t.touching):
        g, who = t.air(L, np.setdiff1d(t.all, L), t.rest) if len(L) < 100 else (0, None)
        if g >= max(SEEN, .02 * t.span(L)): found[t.P[L[0]].part, 0].append((g, L, 'touches nothing; nearest is ' + (t.P[who].part if who is not None else 'far off')))
    touches = defaultdict(set)
    for i, j in t.touching: touches[i].add(j); touches[j].add(i)
    for layer in {p.layer for p in t.P}:
        own = np.array([i for i in t.all if layer in t.layers[t.P[i].part]], int); G = t.groups(own, t.touching)
        for L in G:
            parts = {t.P[i].part for i in L}; whole = max(t.span(g) for g in G if parts & {t.P[i].part for i in g}); held = {j for i in L for j in touches[i]} - set(L)
            if t.span(L) > whole / 8 or not held: continue           # Resolution: a larger piece is a thing of its own, a wheel or a seat, and may hang on the hull
            g, _ = t.air(L, np.setdiff1d(own, L), t.rest)
            if g >= SEEN: found[t.P[L[0]].part, layer].append((g, L, f'hangs in the air when `{layer}` is shown alone: it holds on to {", ".join(sorted({t.P[j].part + " in " + t.P[j].layer for j in held})[:2])}'))
    for (part, _), F in found.items():
        g, L, why = max(F, key=lambda f: f[0]); yield mm(g), f'{t.name(L)}{more(F)}: {why}'


def fasteners(t):
    """A named part that is nothing but many small loose pieces: bolts belong to what they hold."""
    for part in sorted({t.P[i].part for i in t.all}):
        I = [i for i in t.all if t.P[i].part == part]; S = sorted(map(t.span, t.groups(I, t.touching))); held = {t.P[j].part for e in t.touching for j in e if part in (t.P[e[0]].part, t.P[e[1]].part)} - {part}
        if len(S) >= 20 and S[-1] <= t.span(I) / 8 and S[len(S) // 2] < .05: yield 0, f'{part}: only small loose pieces, {len(S)} of them, on {", ".join(sorted(held)[:4])}: do they belong to what they hold?'        # Resolution: tells a bag of bolts from a set of wheels


def closed(t):
    """Looks down every round mouth that points forward out of the tank, on a node that both turns and tilts."""
    def aims(n): U = [Vector(t.nodes[q]['axis']).normalized() for q in t.above(n) if t.nodes[q]['how'] == 'turn']; return any(abs(u.z) > .9 for u in U) and any(abs(u.x) > .9 for u in U)
    aiming = {n for n in set(t.on) if aims(n)}; seen, found = set(), defaultdict(list)
    for i in t.all:
        p = t.P[i]
        if p.layer != 'gun' or t.on[i] not in aiming or p.hi[1] < max(t.hi[j][1] for j in t.all if t.P[j].part == p.part) - .002: continue
        rim = p.V[p.V[:, 1] > p.hi[1] - .003]; w = np.ptp(rim, axis=0)[[0, 2]]; mouth = w.max(); o = Vector((rim[:, 0].min() + w[0] / 2, p.hi[1] + .001, rim[:, 2].min() + w[1] / 2)); key = tuple(np.round(o, 2))
        if mouth < .01 or w.min() < .9 * mouth or key in seen or any(t.P[j].tree.ray_cast(o, Vector((0, 1, 0)))[0] for j in t.all): continue
        seen.add(key); d, j = min((r[3], j) for j in t.all if (r := t.P[j].tree.ray_cast(o, Vector((0, -1, 0))))[0]); q = t.P[j]
        if 'Glass' in q.mat: pass
        elif q.layer == 'armour': found[p.part].append((d, f'{p.part} on {t.on[i]}: its line of fire ends {mm(d)} mm behind the mouth, at {q.part}, which is solid there'))
        elif d < 2 * mouth: found[p.part].append((mouth, f'{p.part} on {t.on[i]}: a mouth {mm(mouth)} mm wide is closed {mm(d)} mm in'))
    for F in found.values(): yield mm(max(F)[0]), max(F)[1] + more(F)


def run_into(t):
    """What the rig allows and steel does not: hatches and hull under the turret and the gun at every heading and height, and every other driver at its ends."""
    D = t.drivers; up = max(D['pitch']['max'], 0); by = lambda k: t.moved(lambda q: k in t.nodes[q]['by']); turret = by('yaw'); known = t.touching | {(j, i) for i, j in t.touching}
    def sweep(A, B, places, words):
        hits, level, worst = set(), False, (0,)
        for at in places:
            M = t.pose(at)
            for i, j in t.close(A, B, M):
                if (i, j) in known or (g := t.deep(i, j, M)) < SEEN: continue
                hits.add(tuple(at.items())); level |= at.get('pitch', 0) == 0; worst = max(worst, (g, i, j, sorted(at.items())))
        if hits:
            g, i, j, at = worst; many = f'; {len(hits)} of {len(places)} positions, {"some" if level else "none"} with the gun level' if len(places) > 9 else ''
            yield mm(g), f'{t.P[i].part} on {t.on[i]} and {t.P[j].part} on {t.on[j]} stand in each other at {", ".join(f"`{k}` {v:.3g}" for k, v in at)}{words}{many}'
    turns = lambda more=(): [dict(yaw=5 * k, pitch=q) for k, low in enumerate(t.low) for q in sorted({low, 0, up / 2, up} | {h for h in more if h > low})]
    for k in sorted(t.lids): A = by(k); yield from sweep(A, np.setdiff1d(t.all, turret) if set(A) <= set(turret) else turret, [{**at, k: t.free(k, **at)} for at in turns(t.open.get('pitch', ()))], ', opened as far as the rig allows there')
    yield from sweep(turret, np.setdiff1d(t.all, turret), turns(), '')
    for k in D:
        A = by(k); heights = sorted({D['pitch']['min'], 0, up / 2, up}) if k == 'recoil' else [0]
        if k == 'yaw' or k in t.lids or not len(A) or any(len(t.ends(n, k)) > 2 for n in t.nodes if k in t.nodes[n]['by']): continue
        yield from sweep(A, np.setdiff1d(t.all, A), [{'pitch': q, k: v} for q in heights for v in (D[k]['min'], D[k]['max']) if v], '')


def plainer(t, o):
    """The same kind of part, by the words before the comma in its name: which tank's is drawn with a quarter of the triangles and half the pieces, or less."""
    def kinds(x):
        out = defaultdict(lambda: [0, 0])
        for p in x.P: k = out[x.parts[p.part]['name'].split(',')[0].rstrip('s')]; k[0] += len(p.T) * (p.layer != 'armour'); k[1] += 1
        return out
    a, b = kinds(t), kinds(o)
    for k in a.keys() & b.keys():
        if 0 < a[k][0] <= b[k][0] / 4 and a[k][1] <= b[k][1] / 2: yield 0, f'{k}: {a[k][0]} triangles in {a[k][1]} pieces, the other tank\'s has {b[k][0]} in {b[k][1]}: look at both'


# ---------------------------------------------------------------------------------------------- the sheet for the eye
def draw(tris, colours, at, look, width, size):
    """A picture without a renderer: points strewn over the triangles, the nearest one wins each pixel."""
    d = Vector(look).normalized(); x = Vector((0, 0, 1)).cross(d).normalized() if abs(d.z) < .99 else Vector((1, 0, 0)); y = d.cross(x); w, h = size; s = w / width
    q = (tris - at) @ (np.array([x, y, d]).T * s) + (w / 2, h / 2, 0); k = ((q.max(1) > 0) & (q.min(1) < (w, h, np.inf)))[:, :2].all(1); q, colours = q[k], colours[k]
    e, f = q[:, 1] - q[:, 0], q[:, 2] - q[:, 0]; n = np.cross(e, f); n /= np.maximum(np.linalg.norm(n, axis=1), 1e-9)[:, None]; shade = .35 + .65 * abs(n @ (.3, .5, .81))
    k = np.repeat(np.arange(len(q)), np.minimum(abs(e[:, 0] * f[:, 1] - e[:, 1] * f[:, 0]), w * h).astype(int) * 3 + 2); u, v = np.random.default_rng(0).random((2, len(k))); o = u + v > 1; u[o], v[o] = 1 - u[o], 1 - v[o]
    p = q[k, 0] + u[:, None] * e[k] + v[:, None] * f[k]; c, r = p[:, 0].astype(int), p[:, 1].astype(int); ok = np.flatnonzero((c >= 0) & (c < w) & (r >= 0) & (r < h)); ok = ok[np.argsort(p[ok, 2])]
    im = np.full((h, w, 4), (.93, .93, .93, 1)); im[r[ok], c[ok], :3] = (colours * shade[:, None])[k[ok]]; return im


def sheet(t, out):
    import bpy
    every = np.arange(len(t.P)); layers, moves, same = [], [], set()
    def tile(I, hot, M, at, look, width, size):
        m = {n: np.array(M[n]) for n in M}; X = [t.P[i].V[t.P[i].T] @ m[t.on[i]][:3, :3].T + m[t.on[i]][:3, 3] for i in I]
        C = [np.tile((.95, .5, .1) if i in hot else (.62, .67, .74), (len(x), 1)) for i, x in zip(I, X)]; im = draw(np.concatenate(X), np.concatenate(C), at, look, width, size)
        if hot: top = draw(np.concatenate([x for i, x in zip(I, X) if i in hot]), np.concatenate([c for i, c in zip(I, C) if i in hot]), at, look, width, size); on = (top[..., 2] < .5); im[on] = (im[on] + top[on]) / 2        # it shines through what stands before it
        return im
    for layer in dict.fromkeys(p.layer for p in t.P):
        I = [i for i in every if layer in t.layers[t.P[i].part]]; layers.append((f'only {layer}', tile(I, (), t.rest, (t.lo[I].min(0) + t.hi[I].max(0)) / 2, (.85, 1, .7), np.linalg.norm(t.hi[I].max(0) - t.lo[I].min(0)) * .95, (540, 405))))
    for n, a in t.nodes.items():
        B = set(every[[n in t.above(m) for m in t.on]].tolist()); key = (sum(len(t.P[i].T) for i in B), tuple(np.abs(a['axis']).round(2)))
        if not B or not a['by'] or key in same: continue                    # a wheel, an arm or the other side's twin is drawn once
        same.add(key); parts = {t.P[i].part for i in B}; I = sorted(B | {j for e in t.touching for j in e if set(e) & B} | {i for i in every if t.P[i].part in parts}); L = sorted(B)
        u, c, look = Vector(a['axis']).normalized(), Vector(a['at']), Vector((1, .35, .3))
        if a['how'] == 'turn': c += u * (Vector((t.lo[L].min(0) + t.hi[L].max(0)) / 2) - c).dot(u); look = Vector((.25, .35, .3)) + (u if u.x >= 0 else -u)            # along the pin
        for k in a['by']:
            for q in (0, *t.ends(n, k)[:2]): M = t.pose({**t.clear(k), k: q}); up = M[a['up']]; moves.append((f'{n}: {k} {q:.3g}', tile(I, B, M, up @ c, up.to_3x3() @ look, min(max(t.span(L) * 2, .12), 2.2), (360, 270))))      # the camera goes with what the joint hangs on
            moves += [(' ', np.ones((270, 360, 4)))] * (-len(moves) % 3)
    font = next(p / 'assets/fonts/BarlowCondensed-Regular.ttf' for p in HERE.parents if (p / 'assets/fonts').is_dir())
    with tempfile.TemporaryDirectory() as tmp:
        for name, tiles, across in (('a', layers, '4x'), ('b', moves, '6x')):
            words = []
            for i, (text, im) in enumerate(tiles):
                h, w, _ = im.shape; pic = bpy.data.images.new('tile', w, h); pic.pixels.foreach_set(im.astype('f').ravel()); pic.filepath_raw, pic.file_format = f'{tmp}/{name}{i:03}.png', 'PNG'; pic.save(); bpy.data.images.remove(pic); words += ['-label', text, f'{tmp}/{name}{i:03}.png']
            subprocess.run(['magick', 'montage', '-font', str(font), '-pointsize', '22', *words, '-tile', across, '-geometry', '+4+4', f'{tmp}/{name}.png'], check=True)
        subprocess.run(['magick', f'{tmp}/a.png', f'{tmp}/b.png', '-append', str(out)], check=True)
    print('#', len(layers) + len(moves), 'pictures in', out.name)


if __name__ == '__main__':
    p = argparse.ArgumentParser(); p.add_argument('tank', type=Path); p.add_argument('--beside', type=Path); p.add_argument('--sheet', type=Path)
    a = p.parse_args(sys.argv[sys.argv.index('--') + 1:]); t = Tank(a.tank)
    found = [f for check in (undrawn, joints, floats, fasteners, closed, run_into) for f in check(t)] + (list(plainer(t, Tank(a.beside))) if a.beside else [])
    print(f'# {a.tank.stem}: {len(t.P)} pieces, {len(t.nodes)} joints, {len(found)} to look at')
    for size, words in sorted(found, key=lambda f: (-f[0], f[1])): print(f'{size:5} mm  {words}' if size else f'          {words}')
    if a.sheet: sheet(t, a.sheet)
