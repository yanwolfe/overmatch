"""Whether two pieces of a tank can ever stand in each other, for every two that move against one another; and how far each lid may open.

Two pieces move against each other only through the joints between them, so a pair is searched over the drivers of those joints and no
others. The search halves the ranges of the drivers. In each part of the range it takes the pieces as they stand in its middle, and how far
they can get from there: with more air between them than that, the part is done. So nothing is missed between two steps, and the steps
are fine only near a contact. What touches at rest is left out, and so are the parts in `t.bends`. Used by slips.py; `t` is its Tank.
"""
import heapq, itertools, math
from collections import defaultdict, deque
from types import SimpleNamespace
import bmesh, numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree


def inside(tree, x):
    """An odd number of walls lies between a point and the open, whichever way one looks."""
    def walls(d):
        o, n = Vector(x), 0
        while n < 99 and (h := tree.ray_cast(o, d))[0]: o, n = h[0] + d * 1e-6, n + 1
        return n
    return all(walls(Vector(d).normalized()) % 2 for d in ((.013, .017, 1), (1, .031, .023)))


# Resolution, metres: how deep a contact has to be to count, by the number of drivers searched (an eye sees 5 mm; three drivers at 5 mm would take hours);
# the grain of the points along an edge; up to how much play boxes are enough. TRIES: looks at one pair before it is called undecided: such two rub along each other by less than counts. SHORT: how far short of a contact a lid and the gun stop.
SEEN, GRAIN, ROUGH, TRIES, SHORT = {1: .005, 2: .005}, .02, .1, 3000, .02
WAYS = [tuple(np.array(w) / np.linalg.norm(w)) for w in itertools.product((-1, 0, 1), repeat=3) if any(w)]


def axis(t, n):
    if n not in t.axes: a = t.nodes[n]; t.axes[n] = Vector(a['axis']).normalized(), Vector(a['at'])
    return t.axes[n]
def step(t, n, at):
    a = t.nodes[n]; v = sum(f * at.get(k, 0) for k, f in a['by'].items()); u, c = axis(t, n)
    if a['how'] == 'slide': return Matrix.Translation(u * v)
    R = Matrix.Rotation(math.radians(v), 4, u); R.translation = c - R.to_3x3() @ c; return R
def run(t, L, at):
    """The matrix of a chain of joints, L from the piece upward."""
    M = Matrix()
    for n in reversed(L): M = M @ step(t, n, at)
    return M


class Pieces:
    """What the search needs of every piece: its box, and points on its edges. Between two solids the least air is at a corner or an edge."""
    def __init__(self, t):
        self.c, self.h = (t.lo + t.hi) / 2, (t.hi - t.lo) / 2; self.box = self.c[:, None] + self.h[:, None] * np.array(list(itertools.product((-1, 1), repeat=3))); self.X, self.t, self.turned = {}, t, {}
    def points(self, i):
        if i not in self.X:
            p = self.t.P[i]; E = np.unique(np.sort(np.r_[p.T[:, :2], p.T[:, 1:], p.T[:, ::2]], 1), axis=0); a, b = p.V[E[:, 0]], p.V[E[:, 1]]; n = np.ceil(np.linalg.norm(b - a, axis=1) / GRAIN).astype(int) - 1
            k = np.repeat(np.arange(len(E)), n); s = (np.arange(len(k)) - np.repeat(np.cumsum(n) - n, n) + 1) / (n[k] + 1); self.X[i] = np.r_[p.V, a[k] + (b - a)[k] * s[:, None]]
        return self.X[i]
    def round(self, i, n):
        """The piece looks the same however far this joint turns: a shaft, a wheel's rim."""
        if (i, n) not in self.turned:
            p, (u, c) = self.t.P[i], axis(self.t, n); R = np.array(Matrix.Rotation(.65, 3, u)); V = (p.V - c) @ R.T + c; self.turned[i, n] = all(p.tree.find_nearest(v, .0025)[0] is not None for v in V[:: len(V) // 300 + 1].tolist())
        return self.turned[i, n]
    def slid(self, i, n, lo, hi):
        """The number of one more piece: the solid round piece i wherever the slide n takes it."""
        if (i, n) not in self.turned:
            t, p, u = self.t, self.t.P[i], np.array(axis(self.t, n)[0]); m = bmesh.new(); [m.verts.new(v) for v in np.r_[p.V + u * lo, p.V + u * hi].tolist()]; new = bmesh.ops.convex_hull(m, input=m.verts[:])
            bmesh.ops.delete(m, geom=[v for v in {*new['geom_interior'], *new['geom_unused']} if isinstance(v, bmesh.types.BMVert)], context='VERTS'); bmesh.ops.triangulate(m, faces=m.faces[:]); m.verts.index_update()
            V, T = np.array([v.co[:] for v in m.verts]), np.array([[v.index for v in f.verts] for f in m.faces]); m.free(); self.turned[i, n] = len(t.P)
            t.P.append(SimpleNamespace(part=p.part, V=V, T=T, tree=BVHTree.FromPolygons(V.tolist(), T.tolist(), all_triangles=True), lo=V.min(0), hi=V.max(0))); t.on = np.append(t.on, t.on[i]); t.lo, t.hi = np.r_[t.lo, V.min(0)[None]], np.r_[t.hi, V.max(0)[None]]
            self.c, self.h = (t.lo + t.hi) / 2, (t.hi - t.lo) / 2; self.box = self.c[:, None] + self.h[:, None] * np.array(list(itertools.product((-1, 1), repeat=3)))
        return self.turned[i, n]


def reach(t, L, n, I, only):
    """How near to and far from the axis of joint n the pieces I get, and where along it, when the joints L below it move: arrays (from, to) of each."""
    if not len(I): return np.zeros((2, 0, 2))
    u, c = axis(t, n); U = np.array(u); e = np.linalg.svd(U[None])[2][1:]
    K = sorted({k for q in L for k in t.nodes[q]['by'] if not only or k in only}); span = {}; D = t.drivers; S = t.S
    for k in K:
        v = 0; low = 0
        for i, q in enumerate(L):
            a = t.nodes[q]; full = sum(abs(f) * (D[d]['max'] - D[d]['min']) for d, f in a['by'].items()); R = np.linalg.norm(S.box[I] - np.array(a['at']), axis=2).max() + low
            v += abs(a['by'].get(k, 0)) * (1 if a['how'] == 'slide' else math.radians(1) * R); low += full if a['how'] == 'slide' else min(2, math.radians(full)) * R
        w = D[k]['max'] - D[k]['min']; m = min(24 if len(K) < 3 else 8, max(1, math.ceil(w * v / .08))); span[k] = [D[k]['min'] + w * (j + .5) / m for j in range(m)], w / m / 2 * v
    out = np.tile((9e9, -9e9), (2, len(I), 1)).astype(float); air = sum(s[1] for s in span.values()); T = [t.P[i].V[t.P[i].T] for i in I]; cut = np.cumsum([0, *map(len, T)]); T = np.concatenate(T)
    for at in itertools.product(*(span[k][0] for k in K)):
        M = np.array(run(t, L, dict(zip(K, at)))); X = T @ M[:3, :3].T + M[:3, 3] - np.array(c); z = X @ U; Q = X @ e.T; r = np.linalg.norm(Q, axis=2)
        A, B = Q, np.roll(Q, -1, 1); d = B - A; s = np.clip(-(A * d).sum(2) / np.maximum((d * d).sum(2), 1e-12), 0, 1); near = np.linalg.norm(A + d * s[..., None], axis=2).min(1); side = np.sign(A[..., 0] * B[..., 1] - A[..., 1] * B[..., 0]); near[abs(side.sum(1)) == 3] = 0
        for q, (a, b) in enumerate(((near, r.max(1)), (z.min(1), z.max(1)))): out[q, :, 0] = np.minimum(out[q, :, 0], np.minimum.reduceat(a, cut[:-1])); out[q, :, 1] = np.maximum(out[q, :, 1], np.maximum.reduceat(b, cut[:-1]))
    return out + np.array((-air, air))


class Pair:
    """The pieces on two nodes, and the joints between them; with `only`, the drivers not named there stay at 0."""
    def __init__(self, t, A, B, only=None):
        up = lambda n: [*t.above(n), 'Hull']; a, b = up(A), up(B); top = next(n for n in a if n in b); self.t, self.A, self.B, self.a, self.b, self.only = t, A, B, a[:a.index(top)], b[:b.index(top)], only
        self.K = sorted({k for n in self.a + self.b for k in t.nodes[n]['by'] if not only or k in only}); self.lo, self.hi = {}, {}
        for k in self.K:
            d = t.drivers[k]; F = [abs(t.nodes[n]['by'][k]) if t.nodes[n]['how'] == 'turn' else 0 for n in self.a + self.b if k in t.nodes[n]['by']]; self.lo[k], self.hi[k] = d['min'], d['max']; turn = 360 / min(F) * (1 + (len(set(F)) > 1)) if min(F) else math.inf
            if d['max'] - d['min'] > turn: self.lo[k], self.hi[k] = 0, turn                       # what spins is done after one turn
        for n in self.a + self.b:
            if (k := t.nodes[n].get('off')) in self.hi: self.lo[k] = self.hi[k] = 0                     # it is taken off as soon as that driver leaves 0
    def put(self, at): return run(self.t, self.b, at).inverted() @ run(self.t, self.a, at)
    def among(self):
        """The pairs of pieces that can come near each other at all: rings about the axis of the outermost joint that turns the furthest, against each other."""
        t = self.t; I, J = (np.array([i for i in t.at[n] if t.P[i].part not in t.bends], int) for n in (self.A, self.B)); tops = [L for L in (self.a, self.b) if L and t.nodes[L[-1]]['how'] == 'turn']
        if not len(I) or not len(J) or not self.K: return np.zeros((0, 2), int)
        near = np.ones((len(I), len(J)), bool)
        if tops:
            L = max(tops, key=lambda L: sum(abs(f) * (t.drivers[k]['max'] - t.drivers[k]['min']) for k, f in t.nodes[L[-1]]['by'].items())); n = L[-1]
            def ring(chain, X, node):
                key = n, node, *sorted({k for q in chain for k in t.nodes[q]['by'] if not self.only or k in self.only})
                if key not in t.rings or any(x not in t.rings[key] for x in X.tolist()): t.rings[key] = dict(zip(X.tolist(), np.swapaxes(reach(t, chain, n, X, self.only), 0, 1)))
                return np.array([t.rings[key][x] for x in X.tolist()])
            P, Q = ring(self.a[:-1] if L is self.a else self.a, I, self.A), ring(self.b[:-1] if L is self.b else self.b, J, self.B); near = ((P[:, None, :, 0] < Q[None, :, :, 1]) & (P[:, None, :, 1] > Q[None, :, :, 0])).all(2)
        x, y = np.nonzero(near); E = np.stack((I[x], J[y]), 1); return E[[(min(e), max(e)) not in t.touching for e in E.tolist()]] if len(E) else E
    def speeds(self, E):
        """For each pair, how far one piece can move past the other for one unit of each driver: (drivers, pairs)."""
        t, S = self.t, self.t.S; I, x = np.unique(E[:, 0], return_inverse=True); J, y = np.unique(E[:, 1], return_inverse=True); far = {n: [np.zeros(len(I)), np.zeros(len(J))] for n in self.a + self.b}
        for at in itertools.product(*(np.linspace(self.lo[k], self.hi[k], 5 if len(self.K) < 3 else 3) for k in self.K)):
            at = dict(zip(self.K, at)); W = [S.box[X] @ (m := np.array(run(t, L, at)))[:3, :3].T + m[:3, 3] for X, L in ((I, self.a), (J, self.b))]
            for L in (self.a, self.b):
                for i, n in enumerate(L):
                    M = run(t, L[i + 1:], at); u, c = axis(t, n); d, o = np.array(M.to_3x3() @ u), np.array(M @ c)
                    for q in (0, 1): X = W[q] - o; far[n][q] = np.maximum(far[n][q], np.linalg.norm(X - (X @ d)[..., None] * d, axis=2).max(1))
        for q, (X, L) in enumerate(((I, self.a), (J, self.b))):
            n = L[0] if L else (self.a or self.b)[-1]                                   # its own joint, or the one through which the other moves past it
            if t.nodes[n]['how'] == 'turn': far[n][q][[S.round(int(i), n) for i in X]] = 0
        return np.array([sum(abs(f) * (np.radians(np.minimum(far[n][0][x], far[n][1][y])) if t.nodes[n]['how'] == 'turn' else np.ones(len(E))) for n in self.a + self.b if (f := t.nodes[n]['by'].get(k))) for k in self.K]) * 1.05
    def close(self, E, play, M):
        """Which pairs' boxes come nearer than their play."""
        S = self.t.S; m = np.array(M); c = S.c[E[:, 0]] @ m[:3, :3].T + m[:3, 3]; h = S.h[E[:, 0]] @ abs(m[:3, :3]).T; return (abs(c - S.c[E[:, 1]]) < h + S.h[E[:, 1]] + play[:, None]).all(1)
    def free(self, i, j, M, play):
        """There is more air than this between the two."""
        t, S = self.t, self.t.S; most = math.hypot(play, GRAIN / 2); m = np.array(M)
        for a, b, m in ((i, j, m), (j, i, np.array(M.inverted()))):
            X = S.points(a) @ m[:3, :3].T + m[:3, 3]; X = X[((X > t.lo[b] - most) & (X < t.hi[b] + most)).all(1)]; near = t.P[b].tree.find_nearest
            for x in X.tolist():
                if near(x, most)[0] is not None: return False
        return True
    def crossing(self, i, j, M): return bool(self.t.cross(i, j, {self.A: M, self.B: Matrix()})[2])
    def deep(self, i, j, M, fine=0):
        """How far one of two crossing pieces would have to move, whichever way is shortest, to come free of the other: what counts as a contact, or twice that, and so on; or finer."""
        V, tree, both = self.t.cross(i, j, {self.A: M, self.B: Matrix()})
        if not both: return 0
        a, b = self.t.P[i], self.t.P[j]; n = sum((b.tree.find_nearest(b.V[b.T[y]].mean(0))[1] for y in {y for _, y in both}), Vector()); n = [tuple(n.normalized())] if n.length > .1 else []; ways = n + [tuple(-q for q in w) for w in n] + WAYS
        def out(s): return any(not BVHTree.FromPolygons((X := V + np.array(w) * s).tolist(), a.T.tolist(), all_triangles=True).overlap(b.tree) and not inside(b.tree, X[0]) for w in ways)
        s = SEEN.get(len(self.K), .015)
        while s < 1 and not out(s): s *= 2
        step = s / 4
        for _ in range(fine): s, step = s - step if out(s - step) else s, step / 2
        return s
    def within(self, lo, hi):
        """The part of these ranges that the rig allows, or None. Between two of its numbers the stricter one holds, at a number that one."""
        t = self.t; H = t.open.get('pitch', [0])
        def at(k, ends):
            if k not in lo: return [range(len(ends))]                                 # it may stand anywhere
            a, b = np.searchsorted(ends, lo[k]), np.searchsorted(ends, hi[k], 'right') - 1; return [[i] for i in range(a, b + 1)] or [[max(b, 0), min(a, len(ends) - 1)]]
        Y = [[(i + 36) % 72 for i in y] for y in at('yaw', range(-180, 365, 5))] if 'yaw' in lo else [[i] for i in range(72)]
        if 'yaw' in lo and 'pitch' in lo: lo = {**lo, 'pitch': max(lo['pitch'], min(max(t.low[i] for i in y) for y in Y))}
        if t.lids & lo.keys(): P = at('pitch', H) if 'pitch' in lo else [[j] for j in range(len(H))]; hi = {**hi, **{k: min(hi[k], max(min(T[j][i] for j in p for i in y) for p in P for y in Y)) for k in t.lids & lo.keys() for T in [t.rows(k)]}}
        return (lo, hi) if all(lo[k] <= hi[k] for k in lo) else None


def halves(p, lo, hi, play):
    """A part of the ranges cut in two across the driver that moves the most; where the rig has a number near the middle, there, so that one limit holds in each half."""
    k = p.K[int(np.argmax(play))]; c = (lo[k] + hi[k]) / 2; marks = [round(c / 5) * 5] if k == 'yaw' and len(p.K) > 1 else p.t.open.get('pitch', []) if k == 'pitch' and p.t.lids & lo.keys() else []
    c = min((m for m in marks if lo[k] < m < hi[k]), key=lambda m: abs(m - c), default=c); return (lo, {**hi, k: c}), ({**lo, k: c}, hi)


def meet(p):
    """Every two pieces of a pair of nodes that come to stand in each other: (how deep, where, i, j). What slides along its own length is first taken as the solid of its whole travel."""
    t, E = p.t, p.among(); small = SEEN.get(len(p.K), .015); full = p.within(p.lo, p.hi)
    if not len(E) or not full: return
    V = p.speeds(E); ends = [(q, L[0], k) for q, L in enumerate((p.a, p.b)) if L and t.nodes[L[0]]['how'] == 'slide' for k in t.nodes[L[0]]['by'] if len(p.K) > 1 and sum(k in t.nodes[n]['by'] for n in p.a + p.b) == len(t.nodes[L[0]]['by']) == 1]
    F, W = E.copy(), V.copy(); mid = lambda lo, hi: {k: (lo[k] + hi[k]) / 2 for k in p.K}; half = lambda lo, hi: np.array([(hi[k] - lo[k]) / 2 for k in p.K])
    for q, n, k in ends[:1]: f = t.nodes[n]['by'][k]; F[:, q] = [t.S.slid(i, n, f * p.lo[k], f * p.hi[k]) for i in F[:, q].tolist()]; W[p.K.index(k)] = 0
    still = (lambda at: {**at, ends[0][2]: 0}) if ends else dict; stack, found = [(*full, np.arange(len(E)))], defaultdict(list)
    while stack:                                                                      # first by boxes, all pieces at once
        lo, hi, on = stack.pop(); cell = p.within(lo, hi)
        if not cell: continue
        lo, hi = cell; w = half(lo, hi)[:, None] * W[:, on]; play = w.sum(0); keep = p.close(F[on], play - small, p.put(still(mid(lo, hi))))
        if not keep.any(): continue
        if play[keep].max() > ROUGH: stack += [(*c, on[keep]) for c in halves(p, lo, hi, w[:, keep].max(1))]
        else: [found[e].append((lo, hi)) for e in on[keep].tolist()]
    def seek(i, j, cells, v, still=dict, every=False):
        """The first place where these two stand in each other deeper than `small`, or all parts of the ranges where they do. The big parts first."""
        cells, hits, n = deque(cells), [], 0
        while cells:
            cell = p.within(*cells.popleft()); n += 1
            if n > TRIES: t.undecided.append((p, i, j)); break
            if not cell: continue
            w = half(*cell) * v; at = mid(*cell); M = p.put(still(at))
            if w.sum() > small and p.free(i, j, M, w.sum() - small): continue
            if every and w.sum() > 2 * small: cells += halves(p, *cell, w)
            elif (d := p.deep(i, j, M)) > small:
                hits.append(cell if every else (d, at))
                if not every: break
            elif w.sum() > small: cells += halves(p, *cell, w)
        return hits
    for e, cells in found.items():                                                    # then each two by their surfaces
        if ends: cells = seek(*F[e].tolist(), cells, W[:, e], still, True)
        for d, at in seek(*E[e].tolist(), cells, V[:, e])[:1]: yield (*worst(p, *E[e].tolist(), d, at, V[:, e]), *E[e].tolist())


def worst(p, i, j, d, at, v):
    """From one contact to the deepest one near it."""
    d = p.deep(i, j, p.put(at), 3); go = {k: .1 / s for k, s in zip(p.K, v) if s > 0}
    for _ in range(5):
        better = True
        while better:
            better = False
            for k, s in go.items():
                for q in (s, -s):
                    to = {**at, k: min(max(at[k] + q, p.lo[k]), p.hi[k])}
                    if to != at and p.within(to, to) and (e := p.deep(i, j, p.put(to), 3)) > d + .0005: d, at, better = e, to, True
        go = {k: s / 2 for k, s in go.items()}
    return d, at


def ready(t): t.at = {n: [i for i in t.all if t.on[i] == n] for n in set(t.on)}; t.axes, t.rings, t.S, t.undecided = {}, {}, Pieces(t), []


def clashes(t):
    """All of them, the worst of each two parts: (metres, words). A lid opens as far as the rig allows there, and the gun sinks no lower."""
    ready(t); out, rub = defaultdict(list), defaultdict(int)
    for A, B in itertools.combinations(sorted(t.at), 2):
        for d, at, i, j in meet(Pair(t, A, B)): out[t.P[i].part, A, t.P[j].part, B].append((d, at))
    for (a, A, b, B), F in out.items():
        d, at = max(F, key=lambda f: f[0]); yield d, f'{a} on {A} and {b} on {B} stand in each other at {", ".join(f"`{k}` {v:.3g}" for k, v in at.items())}' + (f', and {len(F) - 1} more pieces of them' if len(F) > 1 else '')
    for p, i, j in t.undecided: rub[t.P[i].part, t.P[j].part] += 1
    for (a, b), n in rub.items(): yield 0, f'{a} and {b} rub along each other, too little to count as far as was searched' + (f', {n} times' if n > 1 else '')


# ---------------------------------------------------------------------------------------------- how low the gun, how far the lids
def first(pairs, k, sign, fixed):
    """How far the driver k gets from the end it starts at (its least with sign 1, its most with -1) before anything of `pairs` touches, with the other drivers anywhere in `fixed`."""
    heap, n = [], itertools.count()
    for p, E, V in pairs:
        lo, hi = ({q: fixed[q][s] if q in fixed else r[q] for q in p.K} for s, r in enumerate((p.lo, p.hi)))
        if k in lo: heap.append((lo[k] if sign > 0 else -hi[k], next(n), p, E, V, lo, hi))
    heapq.heapify(heap)
    while heap:
        q, _, p, E, V, lo, hi = heapq.heappop(heap); w = np.array([(hi[d] - lo[d]) / 2 for d in p.K])[:, None] * V; play = w.sum(0); M = p.put({d: (lo[d] + hi[d]) / 2 for d in p.K}); keep = p.close(E, play, M)
        slow = keep & (play < ROUGH); keep[slow] = [not p.free(i, j, M, r) for (i, j), r in zip(E[slow].tolist(), play[slow])]          # each pair by itself: one that hardly moves is judged though another still turns fast
        if not keep.any(): continue
        for (i, j), r in zip(E[keep].tolist(), play[keep]):
            if r <= SHORT and (r <= SHORT / 4 or p.crossing(i, j, M)): return abs(q)
        for a, b in halves(p, lo, hi, w[:, keep].max(1)): heapq.heappush(heap, (a[k] if sign > 0 else -b[k], next(n), p, E[keep], V[:, keep], a, b))
    return None


def limits(t):
    """Fills `t.low`, how low the gun may go, and `t.open`, how far each lid named there may open, every 5 degrees of the turret. Each number holds for 2.5 degrees to both sides, so the smaller of two neighbours holds between them.
    A lid on the turret gives way to the hull. A lid on the hull gives way to the turret, the gun and the turret's lids, however far those stand open."""
    ready(t); D, H, nodes = t.drivers, t.open.get('pitch', [0]), sorted(t.at); low, up = D['pitch']['min'], D['pitch']['max']
    drives = lambda k: {n for n in nodes if any(k in t.nodes[q]['by'] for q in t.above(n))}; turret, turns = drives('yaw'), {'yaw', 'pitch'}; hull = set(nodes) - turret
    above = {k for k in D if 'hatch' in D[k]['what'] and drives(k) & turret}; t.open = {'pitch': H, **{k: [[1.] * 72 for _ in H] for k in t.lids}}
    def load(A, B, only): return [(p, E, p.speeds(E)) for a in A for b in B if 'yaw' in (p := Pair(t, a, b, only)).K and len(E := p.among())]
    def near(L, k, i, **more): return first(L, k, 1, {'yaw': (5 * i - 2.5, 5 * i + 2.5), **more})
    gun = load(drives('pitch') & turret, hull, turns); t.low = [next((q for q in np.arange(low, up, .5).tolist() if near(gun, 'pitch', i, pitch=(q, q + .5)) is None), up) for i in range(72)]
    for k in sorted(t.lids, key=lambda k: k not in above):                           # the turret's own first
        others = above - {k} if k not in above else set(); L = load(drives(k), hull if k in above else turret, turns | {k} | others); body, gun = ([x for x in L if ('pitch' in x[0].K) == q] for q in (False, True))
        for i in range(72):
            wide = {q: (0, max(r[i] for r in t.open[q]) if q in t.lids else 1) for q in others}; get = lambda L, **more: 1. if (v := near(L, k, i, **wide, **more)) is None else max(math.floor(v * 100 - 1) / 100, 0.)
            most = get(body); least = min(most, get(gun, pitch=(t.low[i], up)))
            for j, h in enumerate(H):
                a, b = (max(x, t.low[i]) for x in (h if j == 0 else (H[j - 1] + h) / 2, h if j == len(H) - 1 else (h + H[j + 1]) / 2)); t.open[k][j][i] = least if least == most else min(most, get(gun, pitch=(a, b)))
