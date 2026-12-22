"""The short-hit law's refuting check (#441), game state only: Overmatch's building-destruction
model, how a split-second hit loads the bonds of a loose piece. Section 4 of
`short-hit-law-2026-12-16.md` on the landing check's bench (`landing_check.py`, beside this file).

Run from the repository root, one thread (the machine is shared):
  OMP_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1 OPENBLAS_NUM_THREADS=1 \\
  python3 .agents/scratch/short-hit-law-check-2026-12-16/short_hit.py ITEM...
ITEM: boards strikes knee order slabs ramp pairs tick leaf cuts cost cost_hall extras (each
writes `tables/ITEM.tsv`), summary (prints the report's ranges from the tables).

Models, all ASSUMED where not read: a board is the check's chain (rigid lengths, the kernel's
hinges); a masonry slab is a square lattice of the fine leaf's cells (side 0.1753 m, 0.25 m thick),
each joint the kernel's edge, read out of plane (w, two slopes) or in plane (ux, uy, rotation).
Inputs come from their owners through `landing_check`: the Wood and Brick rows, the ground's
contact data, the bakes. Times are DERIVED, operations counted.
"""
import math
import pathlib
import re
import sys

import numpy as np

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import landing_check as L  # noqa: E402

W, BR = L.W, L.B
BR["mu"] = L.value(L.BRICK, "friction")
TICK = 0.03125  # READ: sim_tick::SIM_STEP, 31.25 ms
OP_NS = 0.47  # DERIVED by the premise note's section 6 from MEASURED R2
BAR = 0.6 * TICK  # the mean bar, 18.75 ms
PASSES = 16  # crumble's pass cap (READ)
DT = 0.1  # Resolution: the step over the fastest rate (L.DT)
CELL, THICK = L.CELL, L.LEAF_T
R_CELL = float(L.sphere_r(CELL * CELL * THICK))
SURFACES = {"ground": (L.C_GROUND, None), "brick": (L.C_BRICK, L.ON_BRICK[1]), "rigid": (0.0, None)}


# ---------------------------------------------------------------- lattices

class Lattice:
    """Nodes of three freedoms, bonds of three springs (bond-major, role-minor), diagonal mass.
    kind 'chain': (u, w, θ) a node, springs axial, shear, bending; 'oop': (w, sx, sy), springs
    slip, bending, twist; 'ip': (ux, uy, θ), springs normal, slip, bending."""

    def __init__(self, kind, pos, m, rot_hull, rot_sphere, ends, rows, k, prm):
        self.kind, self.pos, self.m = kind, np.asarray(pos, float), np.asarray(m, float)
        self.n, self.N = len(m), 3 * len(m)
        self.rot = {"hull": np.asarray(rot_hull, float), "sphere": np.asarray(rot_sphere, float)}
        self.ends = np.asarray(ends, int).reshape(-1, 2)
        self.nb = len(self.ends)
        self.idx = np.zeros((3 * self.nb, 4), int)
        self.coef = np.zeros((3 * self.nb, 4))
        for s, row in enumerate(rows):
            for j, (i, c) in enumerate(row):
                self.idx[s, j], self.coef[s, j] = i, c
        self.k = np.asarray(k, float)
        self.prm = prm
        self.work_t, self.work_s = prm["work_t"], prm["work_s"]

    def M(self, inertia):
        out = np.empty(self.N)
        rot = self.rot[inertia]
        if self.kind == "oop":
            out[0::3], out[1::3], out[2::3] = self.m, rot, rot
        else:
            out[0::3], out[1::3], out[2::3] = self.m, self.m, rot
        return out

    def K(self, kalive):
        K = np.zeros((self.N, self.N))
        v = kalive[:, None, None] * self.coef[:, :, None] * self.coef[:, None, :]
        np.add.at(K, (self.idx[:, :, None], self.idx[:, None, :]), v)
        return K

    def kalive(self, alive):
        return self.k * np.repeat(alive, 3)

    def strains(self, q):
        return (self.coef * q[self.idx]).sum(1)

    def verdict(self, E):
        """Per bond: overload (demand over capacity, the larger mode) and whether tension leads."""
        e = E.reshape(-1, 3)
        p = self.prm
        if self.kind == "chain":
            pull = p["kn"] * e[:, 0] / p["A"]
            bend = np.abs(p["kr"] * e[:, 2]) * p["c"] / p["I"]
            tension = np.maximum(pull, 0) + W["ft"] / W["fm"] * (np.minimum(pull, 0) + bend)
            shear = np.abs(p["ks"] * e[:, 1]) / p["A"]
            ot, os_ = tension / W["ft"], shear / (W["coh"] + W["mu"] * np.maximum(-pull, 0))
        elif self.kind == "oop":
            a, t, A = CELL, THICK, CELL * THICK
            bend = np.abs(p["kr"] * e[:, 1]) * (t / 2) / (a * t ** 3 / 12)
            tw = np.abs(p["kt"] * e[:, 2]) / (A * p["polar"])
            shear = np.hypot(t / 2 * tw, np.abs(p["ks"] * e[:, 0]) / A + a / 2 * tw)
            ot, os_ = bend / BR["ft"], shear / BR["coh"]
        else:
            a, t, A = CELL, THICK, CELL * THICK
            pull = p["kn"] * e[:, 0] / A
            bend = np.abs(p["kr"] * e[:, 2]) * (a / 2) / (t * a ** 3 / 12)
            ot = (pull + bend) / BR["ft"]  # a seam of one strength reads pull + bending
            os_ = np.abs(p["ks"] * e[:, 1]) / A / (BR["coh"] + BR["mu"] * np.maximum(-pull, 0))
        return np.maximum(ot, os_), ot > 1  # the first mode over, tension first (Reading::over)

    def work(self, b, tension):
        return self.work_t[b] if tension else self.work_s[b]

    def rigid(self, nodes):
        """The rigid motions of `nodes` over every freedom (N, 3)."""
        R = np.zeros((self.N, 3))
        nodes = np.asarray(nodes, int)
        m = self.m[nodes]
        c = (m[:, None] * self.pos[nodes]).sum(0) / m.sum()
        x, y = (self.pos[nodes] - c).T
        o = 3 * nodes
        if self.kind == "chain":
            R[o, 0] = 1
            R[o + 1, 1] = 1
            R[o + 1, 2], R[o + 2, 2] = x, 1
        elif self.kind == "oop":
            R[o, 0] = 1
            R[o, 1], R[o + 1, 1] = x, 1
            R[o, 2], R[o + 2, 2] = y, 1
        else:
            R[o, 0] = 1
            R[o + 1, 1] = 1
            R[o, 2], R[o + 1, 2], R[o + 2, 2] = -y, x, 1
        return R

    def components(self, alive, nodes=None):
        parent = list(range(self.n))

        def root(c):
            while parent[c] != c:
                parent[c] = parent[parent[c]]
                c = parent[c]
            return c

        for (a, b), ok in zip(self.ends, alive):
            if ok:
                parent[root(a)] = root(b)
        nodes = range(self.n) if nodes is None else nodes
        groups = {}
        for c in nodes:
            groups.setdefault(root(c), []).append(c)
        return [sorted(g) for g in groups.values()]

    def dofs(self, nodes):
        return np.array([3 * c + d for c in nodes for d in range(3)], int)


def rows_of(B):
    return [(int(i), float(B[i])) for i in np.nonzero(B)[0]]


def chain_lattice(ch):
    rows, k, ends = [], [], []
    for h in range(ch.n - 1):
        rows += [rows_of(ch.Bu[h]), rows_of(ch.Bw[h]), rows_of(ch.Bt[h])]
        k += [ch.kn[h], ch.ks[h], ch.kr[h]]
        ends.append((h, h + 1))
    nb = ch.n - 1
    prm = dict(kn=ch.kn, ks=ch.ks, kr=ch.kr, A=ch.A, c=ch.c, I=ch.I,
               work_t=np.full(nb, ch.A * W["Gf"]), work_s=np.full(nb, ch.A * W["Gii"]))
    lat = Lattice("chain", np.c_[ch.x, np.zeros(ch.n)], ch.m, ch.J, ch.own, ends, rows, k, prm)
    lat.chain = ch
    return lat


def sheet_lattice(nx, ny, kind):
    a, t = CELL, THICK
    A, n = a * t, nx * ny
    pos = [(i * a, j * a) for j in range(ny) for i in range(nx)]
    m = np.full(n, BR["rho"] * a * a * t)
    sphere = 0.4 * m * R_CELL ** 2
    hull = m * (a * a + t * t) / 12 if kind == "oop" else m * a * a / 6
    ends = ([(j * nx + i, j * nx + i + 1, 0) for j in range(ny) for i in range(nx - 1)]
            + [(j * nx + i, (j + 1) * nx + i, 1) for j in range(ny - 1) for i in range(nx)])
    rows, k = [], []
    ks, polar = BR["G"] * A / a, (a * a + t * t) / 12
    if kind == "oop":
        kr, kt = BR["E"] * A / a * t * t / 12, ks * polar
        for c1, c2, ax in ends:
            al, ac = 1 + ax, 2 - ax
            rows += [[(3 * c2, 1), (3 * c2 + al, -a / 2), (3 * c1, -1), (3 * c1 + al, -a / 2)],
                     [(3 * c2 + al, 1), (3 * c1 + al, -1)],
                     [(3 * c2 + ac, 1), (3 * c1 + ac, -1)]]
            k += [ks, kr, kt]
        prm = dict(ks=ks, kr=kr, kt=kt, polar=polar)
    else:
        kn, kr = BR["E"] * A / a, BR["E"] * t * a * a / 12
        for c1, c2, ax in ends:
            if ax == 0:
                rows += [[(3 * c2, 1), (3 * c1, -1)],
                         [(3 * c2 + 1, 1), (3 * c2 + 2, -a / 2), (3 * c1 + 1, -1), (3 * c1 + 2, -a / 2)],
                         [(3 * c2 + 2, 1), (3 * c1 + 2, -1)]]
            else:
                rows += [[(3 * c2 + 1, 1), (3 * c1 + 1, -1)],
                         [(3 * c2, 1), (3 * c2 + 2, a / 2), (3 * c1, -1), (3 * c1 + 2, a / 2)],
                         [(3 * c2 + 2, 1), (3 * c1 + 2, -1)]]
            k += [kn, ks, kr]
        prm = dict(kn=kn, ks=ks, kr=kr)
    nb = len(ends)
    prm.update(work_t=np.full(nb, A * BR["Gf"]), work_s=np.full(nb, A * BR["Gii"]))
    lat = Lattice(kind, pos, m, hull, sphere, [(c1, c2) for c1, c2, _ in ends], rows, k, prm)
    lat.nx, lat.ny = nx, ny
    return lat


class Joined:
    """Several lattices stepped as one: freedoms and bonds offset, verdicts per body."""

    def __init__(self, bodies):
        self.bodies = bodies
        self.offs = np.cumsum([0] + [b.N for b in bodies[:-1]]).astype(int)
        self.boffs = np.cumsum([0] + [b.nb for b in bodies[:-1]]).astype(int)
        self.noffs = np.cumsum([0] + [b.n for b in bodies[:-1]]).astype(int)
        self.N, self.n, self.nb = sum(b.N for b in bodies), sum(b.n for b in bodies), sum(b.nb for b in bodies)
        self.idx = np.concatenate([b.idx + o for b, o in zip(bodies, self.offs)]) if self.nb else np.zeros((0, 4), int)
        self.coef = np.concatenate([b.coef for b in bodies]) if self.nb else np.zeros((0, 4))
        self.k = np.concatenate([b.k for b in bodies]) if self.nb else np.zeros(0)
        self.ends = np.concatenate([b.ends + o for b, o in zip(bodies, self.noffs)]) if self.nb else np.zeros((0, 2), int)
        self.m = np.concatenate([b.m for b in bodies])

    def M(self, inertia):
        return np.concatenate([b.M(inertia) for b in self.bodies])

    def K(self, kalive):
        K = np.zeros((self.N, self.N))
        for b, o, bo in zip(self.bodies, self.offs, self.boffs):
            K[o:o + b.N, o:o + b.N] = b.K(kalive[3 * bo:3 * (bo + b.nb)])
        return K

    def kalive(self, alive):
        return self.k * np.repeat(alive, 3)

    def strains(self, q):
        return (self.coef * q[self.idx]).sum(1)

    def verdict(self, E):
        over, ten = [], []
        for b, bo in zip(self.bodies, self.boffs):
            o, t = b.verdict(E[3 * bo:3 * (bo + b.nb)]) if b.nb else (np.zeros(0), np.zeros(0, bool))
            over.append(o)
            ten.append(t)
        return np.concatenate(over), np.concatenate(ten)

    def components(self, alive):
        out = []
        for b, no, bo in zip(self.bodies, self.noffs, self.boffs):
            out += [[c + no for c in g] for g in b.components(alive[bo:bo + b.nb])]
        return out

    def dofs(self, nodes):
        return np.array([3 * c + d for c in nodes for d in range(3)], int)

    def rigid_of(self, nodes):
        """Rigid motions of a node group lying in one body, over the joined freedoms."""
        bi = int(np.searchsorted(self.noffs, nodes[0], side="right") - 1)
        b, no, o = self.bodies[bi], self.noffs[bi], self.offs[bi]
        R = np.zeros((self.N, 3))
        R[o:o + b.N] = b.rigid([c - no for c in nodes])
        return R


class Block:
    """A free rigid block: one node, no bonds (the check's `Rigid`), for a lattice's interface."""

    def __init__(self, m, V):
        self.kind, self.n, self.N, self.nb = "block", 1, 3, 0
        self.m, self.pos = np.array([m]), np.zeros((1, 2))
        self.Jr = float(0.4 * m * L.sphere_r(V) ** 2)
        self.idx, self.coef, self.k = np.zeros((0, 4), int), np.zeros((0, 4)), np.zeros(0)
        self.ends = np.zeros((0, 2), int)
        self.V = V

    def M(self, inertia):
        return np.array([self.m[0], self.m[0], self.Jr])

    def K(self, kalive):
        return np.zeros((3, 3))

    def components(self, alive):
        return [[0]]

    def rigid(self, nodes):
        return np.eye(3)


def rigid_of(body, nodes):
    return body.rigid_of(nodes) if isinstance(body, Joined) else body.rigid(nodes)


# ---------------------------------------------------------------- statics

def solve_part(lat, F, nodes, M, alive, fixed=None, project=True):
    """The kernel's solve of one part: `nodes` free and framed by their rigid acceleration under
    mass M (unless `fixed` freedoms anchor it), gauged at the first node; with `project` the result
    made M-orthogonal to the part's rigid motions. Returns (u over all freedoms, framed load)."""
    dofs = lat.dofs(nodes)
    K = lat.K(lat.kalive(alive))[np.ix_(dofs, dofs)]
    f = F[dofs].copy()
    Md = M[dofs]
    u = np.zeros(len(dofs))
    if fixed is None:
        R = lat.rigid(nodes)[dofs]
        Mr = R.T @ (Md[:, None] * R)
        f -= Md * (R @ np.linalg.solve(Mr, R.T @ f))
        if len(nodes) > 1:
            u[3:] = np.linalg.solve(K[3:, 3:], f[3:])
        if project:
            u -= R @ np.linalg.solve(Mr, R.T @ (Md * u))
    else:
        free = np.array([d not in fixed for d in dofs])
        u[free] = np.linalg.solve(K[np.ix_(free, free)], f[free])
    out, framed = np.zeros(lat.N), np.zeros(lat.N)
    out[dofs], framed[dofs] = u, f
    return out, framed


def field_of(lat, u, alive):
    over, ten = lat.verdict(lat.strains(u))
    return np.where(alive, over, 0.0), ten


def main_field(lat, F, nodes, alive):
    """Main's reading: the knocks pressed, framed by the kernel's sphere inertia."""
    u, _ = solve_part(lat, F, nodes, lat.M("sphere"), alive, project=False)
    return field_of(lat, u, alive)


# ---------------------------------------------------------------- the reference, stepped (B)

def omega_max(Minv, K, extra=None):
    s = np.sqrt(Minv)
    A = s[:, None] * K * s[None, :]
    if extra is not None:
        A = A + s[:, None] * extra * s[None, :]
    if len(A) <= 900:
        return math.sqrt(max(np.linalg.eigvalsh(A).max(), 1e-30))
    x = np.random.default_rng(0).standard_normal(len(A))
    lam = 0.0
    for _ in range(60):
        y = A @ x
        lam = float(np.linalg.norm(y) / np.linalg.norm(x))
        x = y / np.linalg.norm(y)
    return math.sqrt(1.05 * lam)


def slowest(M, K, nodes_groups, rigid):
    """The slowest elastic period over the groups (dense eigen; Rayleigh for large groups)."""
    out = 0.0
    for g, R in nodes_groups:
        if len(g) <= 3:
            continue
        Kg, Mg = K[np.ix_(g, g)], M[g]
        if len(g) <= 900:
            s = 1 / np.sqrt(Mg)
            w2 = np.linalg.eigvalsh(s[:, None] * Kg * s[None, :])
            w2 = w2[w2 > 1e-9 * w2.max()]
            if w2.size:
                out = max(out, 2 * math.pi / math.sqrt(w2.min()))
        else:
            f = np.ones(len(g))
            Rg = R[g]
            Mr = Rg.T @ (Mg[:, None] * Rg)
            f -= Mg * (Rg @ np.linalg.solve(Mr, Rg.T @ f))
            u = np.zeros(len(g))
            u[3:] = np.linalg.solve(Kg[3:, 3:], f[3:])
            u -= Rg @ np.linalg.solve(Mr, Rg.T @ (Mg * u))
            out = max(out, 2 * math.pi / math.sqrt((u @ Kg @ u) / (u @ (Mg * u))))
    return out


def contacts_of(rows, k, gap=None):
    C = len(rows)
    idx, coef = np.zeros((C, 4), int), np.zeros((C, 4))
    for c, row in enumerate(rows):
        for j, (i, v) in enumerate(row):
            idx[c, j], coef[c, j] = i, v
    return dict(idx=idx, coef=coef, k=np.asarray(k, float),
                gap=np.zeros(C) if gap is None else np.asarray(gap, float))


def run_B(lat, cs, v0, breaks=False, tmax=3.0, dt_factor=DT, inertia="hull", force=None,
          tcap=None, every=20, work=False, pinned=()):
    """The lattice stepped (symplectic Euler) with Hertz contacts, push only; with `breaks` a bond
    past strength snaps, its strain dropped. With `work` as well, a bond past strength softens
    instead, linearly to nothing at the overload that has taken its fracture work (its stored
    energy at strength times that overload is the work), and snaps there. Runs until every contact
    is open and every fragment, as a rigid whole, leaves every contact, then one slowest elastic
    period. `force(t)` adds a prescribed load (a vector over freedoms) instead of contacts."""
    N = lat.N
    M = lat.M(inertia)
    Minv = 1 / M
    Minv[list(pinned)] = 0.0  # an anchored freedom: a standing part's foundation
    alive = np.ones(lat.nb, bool)
    ka = lat.kalive(alive)
    K0 = lat.K(ka)
    total, vmax = lat.m.sum(), max(np.abs(v0).max(), 1e-9)
    Kc = np.zeros((N, N))
    if len(cs["k"]):
        kk = cs["k"]
        keff = 1.5 * kk ** (2 / 3) * (1.2 * L.hertz_peak(total, vmax, kk)) ** (1 / 3)
        vals = keff[:, None, None] * cs["coef"][:, :, None] * cs["coef"][:, None, :]
        np.add.at(Kc, (cs["idx"][:, :, None], cs["idx"][:, None, :]), vals)
    dt = dt_factor / omega_max(Minv, K0, Kc)
    groups = [(lat.dofs(g), None) for g in lat.components(alive)]
    swing = slowest(M, K0, [(d, rigid_of(lat, [i // 3 for i in d[::3]])) for d, _ in groups],
                    None)
    q, v = np.zeros(N), np.array(v0, float)
    nc = len(cs["k"])
    out = dict(peak=np.zeros(nc), touch=np.full(nc, np.nan), opened=np.full(nc, np.nan),
               field=np.zeros(lat.nb), snaps=[], dt=dt, swing=swing, steps=0, ended=False,
               u_max=0.0, first_field=0.0, t_other=None)
    later = cs["gap"] > 1e-12
    ci, cc, ck, cg = cs["idx"], cs["coef"], cs["k"], cs["gap"]
    rmax, rc, dmg = np.zeros(lat.nb), np.zeros(lat.nb), np.zeros(lat.nb)
    k0 = lat.kalive(np.ones(lat.nb, bool))
    t, i, settle = 0.0, 0, None
    tmax = tmax if tcap is None else min(tmax, tcap)
    while t < tmax:
        E = lat.strains(q) if lat.nb else np.zeros(0)
        fs = ka * E
        F = -np.bincount(lat.idx.ravel(), (lat.coef * fs[:, None]).ravel(), minlength=N) if lat.nb else np.zeros(N)
        if nc:
            d = (cc * q[ci]).sum(1) - cg
            P = ck * np.maximum(d, 0) ** 1.5
            F -= np.bincount(ci.ravel(), (cc * P[:, None]).ravel(), minlength=N)
            out["peak"] = np.maximum(out["peak"], P)
            out["impulse"] = out.get("impulse", 0.0) + P * dt
            new = np.isnan(out["touch"]) & (d > 0)
            out["touch"][new] = t
            shut = ~np.isnan(out["touch"]) & np.isnan(out["opened"]) & (d <= 0)
            out["opened"][shut] = t
        if force is not None:
            F += force(t)
        if lat.nb:
            over, ten = lat.verdict(E)
            over = np.where(alive, over, 0.0)
            out["field"] = np.maximum(out["field"], over)
            if nc and out["t_other"] is None:
                if (later & (d > 0)).any():
                    out["t_other"] = t
                else:
                    out["first_field"] = max(out["first_field"], float(over.max()))
            u = 0.5 * (fs * E).sum()
            out["u_max"] = max(out["u_max"], u)
            if breaks and work and (over > rmax).any():
                grow = over > rmax
                rmax[grow] = over[grow]
                for b in np.nonzero(grow & (rmax > 1) & (rc == 0))[0]:
                    s = slice(3 * b, 3 * b + 3)
                    u0 = 0.5 * float((k0[s] * E[s] ** 2).sum()) / over[b] ** 2
                    rc[b] = max(1 + 1e-9, lat.work(b, ten[b]) / u0)
                hit = grow & (rmax > 1)
                carried = np.clip(1 - (rmax[hit] - 1) / (rc[hit] - 1), 0, 1)
                dmg[hit] = 1 - carried / rmax[hit]
                for b in np.nonzero(hit)[0][carried <= 0]:
                    out["snaps"].append((t, int(b), bool(ten[b]), float(lat.work(b, ten[b]))))
                    alive[b] = False
                ka = lat.kalive(alive) * np.repeat(1 - dmg, 3)
            elif breaks and not work and (over > 1).any():
                for b in np.nonzero(over > 1)[0]:
                    s = slice(3 * b, 3 * b + 3)
                    out["snaps"].append((t, int(b), bool(ten[b]), 0.5 * float((ka[s] * E[s] ** 2).sum())))
                    alive[b] = False
                ka = lat.kalive(alive)
        v += Minv * F * dt
        q += v * dt
        t += dt
        i += 1
        if force is not None or not nc:
            continue
        if settle is not None:
            if (d > 0).any():
                settle = None
            elif t >= settle:
                out["ended"] = True
                break
        elif i % every == 0 and not np.isnan(out["touch"]).all() and (d <= 0).all():
            vr = np.zeros(N)
            for g in lat.components(alive):
                R = rigid_of(lat, g)
                dofs = np.nonzero(np.abs(R).sum(1))[0]
                Rg = R[dofs]
                Mr = Rg.T @ (M[dofs, None] * Rg)
                vr[dofs] = Rg @ np.linalg.solve(Mr, Rg.T @ (M[dofs] * v[dofs]))
            if ((cc * vr[ci]).sum(1) <= 0).all():
                out["t_stop"] = t
                settle = t + swing
    out.update(t=t, steps=i, alive=alive, q=q, v=v)
    return out


# ---------------------------------------------------------------- the candidates

def ritz(lat, nodes, alive, F, M, project=True, extra=(), fixed=None):
    """C's shapes for one part: the kernel's solve under the knocks F (the load-dependent Ritz
    vector) and any `extra` vectors, reduced by Rayleigh-Ritz over the part's M and K. Returns the
    modes over all freedoms (N, k), each of unit modal mass, and their rates ω."""
    u, _ = solve_part(lat, F, nodes, M, alive, fixed=fixed, project=project)
    dofs = lat.dofs(nodes)
    basis = [u]
    if extra:
        R = lat.rigid(nodes)[dofs] if fixed is None else None
        for e in extra:
            e = e.copy()
            if R is not None:
                Mr = R.T @ (M[dofs, None] * R)
                e[dofs] -= R @ np.linalg.solve(Mr, R.T @ (M[dofs] * e[dofs]))
            basis.append(e)
    Phi = np.array(basis).T
    K = lat.K(lat.kalive(alive))
    Kr, Mr = Phi.T @ K @ Phi, Phi.T @ (M[:, None] * Phi)
    Li = np.linalg.inv(np.linalg.cholesky(Mr))
    w2, Y = np.linalg.eigh(Li @ Kr @ Li.T)
    return Phi @ (Li.T @ Y), np.sqrt(np.maximum(w2, 1e-30))


def main_peaks(patches):
    return np.array([L.hertz_peak(p["m"], p["v"], p["k"]) for p in patches])


def knock_load(patches, forces):
    return -sum(f * p["G"] for f, p in zip(forces, patches))


def run_C(lat, patches, inertia="hull", project=True, nshapes=1, breaks=False, dt_factor=DT,
          tmax=3.0, v_rigid=None, fixed=None, record=False, refactor="split", nodes=None,
          alive=None):
    """C, one swing a part stepped through the hit: per patch `m z̈ = −P` (m = J/v), per part
    `μ λ̈ + C λ = Σ c P` over its modes, `P = k max(z − c·λ, 0)^1.5`; the field is the swing's.
    With `breaks`, C4: a bond cracks once its overload passes 1 and the swing holds its fracture
    work, which the crack takes; a crack that splits the part ends the pass and each fragment
    carries on: its rigid velocity the M-projection of the velocity field, a patch's compression
    kept, its swing from rest. `patches`: dicts G (approach gather over freedoms), k, m, v, node."""
    M = lat.M(inertia)
    alive = np.ones(lat.nb, bool) if alive is None else alive.copy()
    npch = len(patches)
    out = dict(knock=np.zeros(npch), field=np.zeros(lat.nb), cracks=[], swing_max=0.0, steps=0,
               passes=0, E=sum(0.5 * p["m"] * p["v"] ** 2 for p in patches), hits=[],
               trace=[] if record else None)
    nodes0 = list(range(lat.n)) if nodes is None else list(nodes)
    if v_rigid is None:
        v_rigid = np.zeros(lat.N)
    R0 = lat.rigid(nodes0) if fixed is None else None
    V0 = None
    if R0 is not None:
        d0 = lat.dofs(nodes0)
        Mr0 = R0[d0].T @ (M[d0, None] * R0[d0])
        V0 = np.linalg.solve(Mr0, R0[d0].T @ (M[d0] * v_rigid[d0]))
    jobs = [dict(nodes=nodes0, pids=list(range(npch)), z=np.zeros(npch),
                 zd=np.array([p["v"] for p in patches]), m=np.array([p["m"] for p in patches]),
                 V=V0, t=0.0, first=True)]
    while jobs and out["passes"] < PASSES:
        job = jobs.pop(0)
        nodes, pids = job["nodes"], job["pids"]
        if len(nodes) < 2:
            continue  # a single chunk holds no bond: nothing left to judge
        out["passes"] += 1
        pp = [patches[i] for i in pids]
        z, zd, m = job["z"][pids].copy(), job["zd"][pids].copy(), job["m"][pids].copy()
        k = np.array([p["k"] for p in pp])
        w = (main_peaks(pp) if job["first"] else
             np.array([L.hertz_peak(mi, max(abs(v), 1e-6), ki) for mi, v, ki in zip(m, zd, k)]))
        F = knock_load(pp, w)
        extra = []
        if nshapes == 2:
            e = np.zeros(lat.N)
            g = pp[int(np.argmax(w))]["G"]
            nd = pp[int(np.argmax(w))]["node"]
            e[3 * nd:3 * nd + 3] = -g[3 * nd:3 * nd + 3]
            extra = [e]
        modes, om = ritz(lat, nodes, alive, F, M, project=project, extra=extra, fixed=fixed)
        c = -np.array([[p["G"] @ modes[:, j] for j in range(len(om))] for p in pp])
        S = np.array([lat.strains(modes[:, j]) for j in range(len(om))]) if lat.nb else None
        inpart = np.zeros(lat.nb, bool)
        nset = set(nodes)
        for b, (a1, a2) in enumerate(lat.ends):
            inpart[b] = a1 in nset and a2 in nset
        graph = (tuple(nodes), tuple(np.nonzero(alive & inpart)[0]))  # what its factor is of
        lam, lamd = np.zeros(len(om)), np.zeros(len(om))
        R = lat.rigid(nodes) if fixed is None else None
        Gm = np.array([p["G"] for p in pp])
        if R is not None:
            Mr = R.T @ (M[:, None] * R)
            RtG = np.linalg.solve(Mr, R.T @ Gm.T)  # 3 × patches
        V = job["V"]
        pk = np.array([L.hertz_peak(mi, max(abs(v), 1e-6), ki) for mi, v, ki in zip(m, zd, k)])
        rates = np.sqrt(1.5 * k ** (2 / 3) * (1.2 * pk) ** (1 / 3) * (1 / m + (c * c).sum(1)))
        dt = dt_factor / max(om.max(), rates.max())
        period = 2 * math.pi / om.min()
        t, i, settle, split = job["t"], 0, None, None
        csteps = 0
        tend = job["t"] + tmax
        while t < tend:
            d = z - c @ lam
            P = k * np.maximum(d, 0) ** 1.5
            out["knock"][pids] = np.maximum(out["knock"][pids], P)
            closed = bool((d > 0).any())  # the note steps only these; a free swing is closed form
            csteps += closed
            if S is not None:
                over, ten = lat.verdict(lam @ S)
                over = np.where(alive & inpart, over, 0.0)
                out["field"] = np.maximum(out["field"], over)
                es = 0.5 * float((om * om * lam * lam + lamd * lamd).sum())
                out["swing_max"] = max(out["swing_max"], es)
                if breaks and (over > 1).any():
                    took = False
                    for b in np.argsort(-over):
                        if over[b] <= 1:
                            break
                        work = lat.work(b, ten[b])
                        es = 0.5 * float((om * om * lam * lam + lamd * lamd).sum())
                        if es < work:
                            continue
                        s = math.sqrt((es - work) / es)
                        lam, lamd = lam * s, lamd * s
                        over = over * s
                        alive[b] = False
                        took = True
                        out["cracks"].append((t, int(b), bool(ten[b]), work))
                        comps = lat.components(alive, nodes)
                        if len(comps) > 1:
                            split = comps
                            break
                        if refactor == "crack":
                            break  # the truth: a new solve after every crack
                    if split is not None:
                        break
                    if took and refactor == "crack":
                        x, xd = modes @ lam, modes @ lamd
                        modes, om = ritz(lat, nodes, alive, F, M, project=project, extra=extra,
                                         fixed=fixed)
                        lam, lamd = modes.T @ (M * x), modes.T @ (M * xd)
                        c = -np.array([[p["G"] @ modes[:, j] for j in range(len(om))] for p in pp])
                        S = np.array([lat.strains(modes[:, j]) for j in range(len(om))])
                        dt = min(dt, dt_factor / om.max())
            if record:
                out["trace"].append((t, P.copy(), lam.copy()))
            zd -= P / m * dt
            z += zd * dt
            lamd += (c.T @ P - om * om * lam) * dt
            lam += lamd * dt
            if R is not None:
                V = V - RtG @ P * dt
            t += dt
            i += 1
            if settle is not None:
                if (d > 0).any():
                    settle = None
                elif t >= settle:
                    break
            elif i % 20 == 0 and (d <= 0).all() and (zd <= 0).all():
                amp = np.sqrt(lam * lam + (lamd / om) ** 2)
                if (z + np.abs(c) @ amp < 0).all():
                    settle = t + period
        out["steps"] += i
        out["hits"].append(dict(t0=job["t"], t1=t, steps=i, n=len(nodes), patches=len(pids), dt=dt,
                                om=om.copy(), nodes=tuple(nodes), graph=graph, csteps=csteps))
        if split is None:
            continue
        # The split: each fragment carries on with the motion the split left it.
        dofs = lat.dofs(nodes)
        xd = np.zeros(lat.N)
        if R is not None:
            xd += R @ V
        xd += modes @ lamd
        d = z - c @ lam
        for g in split:
            mine = [j for j, p in enumerate(pp) if p["node"] in set(g)]
            if not mine:
                continue
            Rg = lat.rigid(g)
            gd = lat.dofs(g)
            Mg = Rg[gd].T @ (M[gd, None] * Rg[gd])
            Vg = np.linalg.solve(Mg, Rg[gd].T @ (M[gd] * xd[gd]))
            zz, zzd, mm = job["z"].copy(), job["zd"].copy(), job["m"].copy()
            for j in mine:
                G = pp[j]["G"]
                mob = G @ Rg @ np.linalg.solve(Mg, Rg.T @ G)
                mm[pids[j]] = 1 / mob
                zzd[pids[j]] = G @ (Rg @ Vg)
                zz[pids[j]] = d[j]
            jobs.append(dict(nodes=g, pids=[pids[j] for j in mine], z=zz, zd=zzd, m=mm, V=Vg,
                             t=t, first=False))
    out["alive"] = alive
    out["fragments"] = lat.components(alive)
    return out


def run_A(lat, patches, inertia="hull"):
    """A: per bond the lesser of main's force read and the impulse read (the blows' impulses
    pressed, times ω from the same solve's Rayleigh quotient). Returns the field per bond and the
    swing energy the impulse read gives."""
    M = lat.M(inertia)
    alive = np.ones(lat.nb, bool)
    nodes = list(range(lat.n))
    fF, _ = main_field(lat, knock_load(patches, main_peaks(patches)), nodes, alive)
    uJ, _ = solve_part(lat, knock_load(patches, [p["m"] * p["v"] for p in patches]), nodes, M, alive)
    K = lat.K(lat.kalive(alive))
    CJ, muJ = float(uJ @ K @ uJ), float(uJ @ (M * uJ))
    om = math.sqrt(CJ / muJ)
    fJ, _ = field_of(lat, om * uJ, alive)
    return np.minimum(fF, fJ), dict(force=fF, impulse=fJ, energy=0.5 * om * om * CJ)


# ---------------------------------------------------------------- boards

KMH = 1 / 3.6


def board_case(b, name, geometry, h=None, speed=None, lengths=None, surface="brick"):
    """A board's chain, its patches and its initial velocities. Layouts as the landing check's,
    with the end of end+face at the leading end (the check put it at the trailing end, so its
    stepped contact pulled the board's end instead of pushing it). `speed` with `name` 'struck':
    a hull, rigid and flat (Contactor::RIGID), meets the board's middle at that closing speed."""
    if name == "struck":
        ch = L.Chain(lengths or b["lengths"], b["tall"], b["thin"], geometry)
        v = speed
        mid = 0.5 * (ch.x0.min() + ch.x1.max())
        v0 = np.zeros(3 * ch.n)
        v0[1::3] = v
        ps = [dict(x=mid, d="w", J=ch.mass * v, v=v,
                   k=L.hertz_k(L.C_WOOD, ch.radius(mid), 0.0, None))]
    else:
        ch, ps, v0 = L.landing(b, name, geometry, h, lengths)
        if name == "end+face":
            ps[0] = L.patch(ch, ch.x1.max(), "u", ps[0]["J"], ps[0]["v"], L.ON_GROUND)
    lat = chain_lattice(ch)
    patches = []
    for p in ps:
        node = int(np.clip(np.searchsorted(ch.x1, p["x"]), 0, ch.n - 1))
        patches.append(dict(G=ch.g(p["x"], p["d"]), k=p["k"], m=p["J"] / p["v"], v=p["v"],
                            node=node, x=p["x"]))
    cs = contacts_of([rows_of(p["G"]) for p in patches], [p["k"] for p in patches])
    return ch, lat, patches, v0, cs


def board_runs(b, name, geometry, h=None, speed=None, lengths=None, cuts=True, variants=True):
    """Every candidate on one board case: B's field and cuts, C's (as the note would build it, and
    its variants), A's reads and main's."""
    ch, lat, patches, v0, cs = board_case(b, name, geometry, h, speed, lengths)
    res = dict(n=ch.n, E=sum(0.5 * p["m"] * p["v"] ** 2 for p in patches), mass=ch.mass)
    if lat.nb == 0:
        return res
    rb = run_B(lat, cs, v0)
    res["B"] = dict(field=rb["field"].max(), knock=rb["peak"], steps=rb["steps"], dt=rb["dt"],
                    u_max=rb["u_max"], contact=np.nanmax(rb["opened"] - rb["touch"]))
    if cuts:
        rbb = run_B(lat, cs, v0, breaks=True)
        res["B"]["cuts"] = len(rbb["snaps"])
        res["B"]["snaps"] = rbb["snaps"]
    c = run_C(lat, patches, v_rigid=v0)
    res["C"] = dict(field=c["field"].max(), knock=c["knock"], swing=c["swing_max"], steps=c["steps"],
                    hits=c["hits"])
    if cuts:
        cb = run_C(lat, patches, v_rigid=v0, breaks=True)
        res["C"]["cuts"] = len(cb["cracks"])
        res["C"]["cracks"] = cb["cracks"]
        res["C"]["passes"] = cb["passes"]
        res["C"]["steps_b"] = cb["steps"]
    if variants:
        for key, kw in [("C_sphere", dict(inertia="sphere")), ("C_gauged", dict(project=False)),
                        ("C2", dict(nshapes=2))]:
            cv = run_C(lat, patches, v_rigid=v0, **kw)
            res[key] = dict(field=cv["field"].max(), knock=cv["knock"], swing=cv["swing_max"])
    a, ai = run_A(lat, patches)
    res["A"] = dict(field=a.max(), cuts=int((a > 1).sum()), energy=ai["energy"])
    fm, _ = main_field(lat, knock_load(patches, main_peaks(patches)), list(range(lat.n)),
                       np.ones(lat.nb, bool))
    res["main"] = dict(field=fm.max(), over=int((fm > 1).sum()), knock=main_peaks(patches))
    return res


# ---------------------------------------------------------------- tables

OUT = pathlib.Path(__file__).resolve().parent / "tables"

COLS = ["case", "geom", "level", "board", "n", "E_J", "B_field", "B_cuts", "B_knock_kN", "B_steps",
        "B_dt_us", "B_contact_ms", "C_field", "C_cuts", "C_knock_kN", "C_swing_J", "C_steps",
        "C_passes", "Csph_field", "Cgau_field", "C2_field", "C2_knock_kN", "A_field", "A_over",
        "A_energy_J", "main_field", "main_over", "main_knock_kN"]


def board_row(case, geom, level, bi, r):
    g = lambda k, f, d=np.nan: r[k].get(f, d) if k in r else d
    kn = lambda k, f="knock": float(np.max(r[k][f])) / 1e3 if k in r else np.nan
    return [case, geom, level, bi, r["n"], r["E"], g("B", "field"), g("B", "cuts"), kn("B"),
            g("B", "steps"), g("B", "dt", np.nan) * 1e6, g("B", "contact", np.nan) * 1e3,
            g("C", "field"), g("C", "cuts"), kn("C"), g("C", "swing"), g("C", "steps_b", g("C", "steps")),
            g("C", "passes"), g("C_sphere", "field"), g("C_gauged", "field"), g("C2", "field"),
            kn("C2"), g("A", "field"), g("A", "cuts"), g("A", "energy"), g("main", "field"),
            g("main", "over"), kn("main")]


def write(name, cols, rows):
    OUT.mkdir(exist_ok=True)
    fmt = lambda x: (f"{x:.5g}" if isinstance(x, (float, np.floating)) else str(x))
    with open(OUT / f"{name}.tsv", "w") as f:
        f.write("\t".join(cols) + "\n")
        for row in rows:
            f.write("\t".join(fmt(x) for x in row) + "\n")


def read(name):
    lines = (OUT / f"{name}.tsv").read_text().splitlines()
    cols = lines[0].split("\t")
    out = []
    for line in lines[1:]:
        row = {}
        for c, x in zip(cols, line.split("\t")):
            try:
                row[c] = float(x)
            except ValueError:
                row[c] = x
        out.append(row)
    return out


def item_boards():
    rows = []
    for name in ["middle", "flat", "two ends", "shared brick", "end+face"]:
        heights = (0.5, 1, 2, 3) if name in ("middle", "flat") else (1, 2, 3)
        for geometry in ("face", "edge"):
            for h in heights:
                for bi, b in enumerate(L.BOARDS):
                    r = board_runs(b, name, geometry, h=h, cuts=name in ("middle", "flat"))
                    rows.append(board_row(name, geometry, h, bi, r))
            print(name, geometry, "done", flush=True)
    write("boards", COLS, rows)


def item_strikes():
    rows = []
    for geometry in ("face", "edge"):
        for kmh in (10, 20, 40):
            for bi, b in enumerate(L.BOARDS):
                r = board_runs(b, "struck", geometry, speed=kmh * KMH)
                rows.append(board_row("struck", geometry, kmh, bi, r))
        print("struck", geometry, "done", flush=True)
    write("strikes", COLS, rows)


def item_knee():
    rows = []
    for Lm in (1, 2, 4, 6):
        for geometry in ("face", "edge"):
            for h in (1, 2, 3):
                for bi, b in enumerate(L.BOARDS):
                    mid = 0.5 * (b["lengths"][0][0] + b["lengths"][-1][1])
                    lengths = L.window(b, mid - Lm / 2, mid + Lm / 2)
                    r = board_runs(b, "middle", geometry, h=h, lengths=lengths, cuts=False)
                    rows.append(board_row(f"knee {Lm} m", geometry, h, bi, r))
        print("knee", Lm, "done", flush=True)
    write("knee", COLS, rows)




# ---------------------------------------------------------------- slabs

TILT = math.radians(10)  # ASSUMED: a corner or an edge landing's tilt


def slab_case(n, kind, layout, h, surface="ground", nx=None, tilt=TILT):
    """A masonry slab of n × n cells (nx × n when given) landing from h m: out of plane every
    cell's centre can touch; in plane each bottom cell's lower face. A corner landing tilts the
    slab so one corner cell touches first, an edge landing so one edge row does."""
    nx = nx or n
    lat = sheet_lattice(nx, n, kind)
    v = L.speed(h)
    c_s, r_s = SURFACES[surface]
    k = L.hertz_k(L.C_BRICK, R_CELL, c_s, r_s)
    x, y = lat.pos.T
    v0 = np.zeros(lat.N)
    if kind == "oop":
        cells = np.arange(lat.n)
        rows = [[(3 * c, 1.0)] for c in cells]
        gap = {"corner": math.tan(tilt) * (x + y) / math.sqrt(2), "edge": math.tan(tilt) * y,
               "flat": np.zeros(lat.n)}[layout]
        v0[0::3] = v
    else:
        cells = np.arange(nx)
        rows = [[(3 * c + 1, -1.0)] for c in cells]
        gap = {"corner": math.tan(tilt) * x[:nx], "edge": np.zeros(nx)}[layout]
        v0[1::3] = -v
    cs = contacts_of(rows, np.full(len(cells), k), gap)
    cs["node"] = cells
    return lat, cs, v0


def plastic_patches(lat, cs, v0, inertia="hull"):
    """The patches a rigid plastic stop gives the contacts touching first: impulses solving
    `W J = v` (W the contacts' rigid mobility), least norm, a pulling contact dropped."""
    M = lat.M(inertia)
    R = lat.rigid(list(range(lat.n)))
    Mr = R.T @ (M[:, None] * R)
    first = [c for c in range(len(cs["k"])) if cs["gap"][c] <= 1e-12]
    G = []
    for c in first:
        g = np.zeros(lat.N)
        np.add.at(g, cs["idx"][c], cs["coef"][c])
        G.append(g)
    G = np.array(G)
    vc = G @ v0
    act = list(range(len(first)))
    while True:
        Wm = G[act] @ R @ np.linalg.solve(Mr, R.T @ G[act].T)
        J = np.linalg.lstsq(Wm, vc[act], rcond=1e-12)[0]
        if (J > 0).all() or len(act) == 1:
            break
        act = [a for a, j in zip(act, J) if j > 0]
    out = []
    for a, j in zip(act, J):
        c = first[a]
        out.append(dict(G=G[a], k=cs["k"][c], m=j / vc[a], v=vc[a], node=int(cs["node"][c])))
    return out


def pieces(lat, alive):
    sizes = np.array([len(g) for g in lat.components(alive)])
    return sizes, float(sizes[sizes >= 3].sum() / lat.n)


def run_Cseq(lat, cs, v0, inertia="hull", breaks=True, tmax=0.4, dt_factor=DT, reread=1.0):
    """C carried through the whole landing, every cell able to touch: each fragment moves by its
    rigid motions and one swing, against B's contacts. A fragment's swing shape is the kernel's
    solve under the knocks of its closed contacts, read when its first contact closes and again
    after a split; C4 cracks it. A split carries the fragment's motion on (M-projection), its
    swing from rest, the deepest contact's compression kept."""
    M = lat.M(inertia)
    alive = np.ones(lat.nb, bool)
    K = lat.K(lat.kalive(alive))
    nc = len(cs["k"])
    cnode = np.asarray(cs["node"])
    G = np.zeros((nc, lat.N))
    for c in range(nc):
        np.add.at(G[c], cs["idx"][c], cs["coef"][c])
    E0 = 0.5 * float(v0 @ (M * v0))

    def frag(nodes, x, xd):
        R = lat.rigid(nodes)
        d = lat.dofs(nodes)
        Mr = R[d].T @ (M[d, None] * R[d])
        r = np.linalg.solve(Mr, R[d].T @ (M[d] * x[d]))
        rd = np.linalg.solve(Mr, R[d].T @ (M[d] * xd[d]))
        mine = np.nonzero(np.isin(cnode, nodes))[0]
        return dict(nodes=nodes, set=set(nodes), R=R, Mr=Mr, r=r, rd=rd, u=None, lam=0.0, lamd=0.0,
                    mine=mine, GR=G[mine] @ R, Gu=np.zeros(len(mine)), mu=1.0, C=0.0, S=None,
                    inb=np.array([a in set(nodes) and b in set(nodes) for a, b in lat.ends]))

    frags = [frag(list(range(lat.n)), np.zeros(lat.N), v0)]
    kc, gap = cs["k"], cs["gap"]
    mcell = lat.m.min()
    pk = L.hertz_peak(mcell, np.abs(v0).max(), kc.max())
    rate = math.sqrt(1.5 * kc.max() ** (2 / 3) * (1.2 * pk) ** (1 / 3) / mcell)
    ws = []
    out = dict(cracks=[], field=np.zeros(lat.nb), swing_max=0.0, E=E0, passes=1)
    t, i, settle = 0.0, 0, None
    dt = None
    while t < tmax:
        delta = np.full(nc, -1.0)
        for f in frags:
            if len(f["mine"]):
                delta[f["mine"]] = f["GR"] @ f["r"] + f["Gu"] * f["lam"] - gap[f["mine"]]
        P = kc * np.maximum(delta, 0) ** 1.5
        for f in list(frags):
            closed = f["mine"][delta[f["mine"]] > 0] if len(f["mine"]) else []
            fresh = len(closed) and not set(closed.tolist()) <= f.get("read", set()) and (
                len(set(closed.tolist()) | f.get("read", set())) >= reread * len(f.get("read", ())))
            if fresh and len(f["nodes"]) > 1:
                f["read"] = f.get("read", set()) | set(closed.tolist())
                mob = np.einsum("ij,ij->i", f["GR"], np.linalg.solve(f["Mr"], f["GR"].T).T)
                cl = np.isin(f["mine"], closed)
                wts = np.where(P[f["mine"]][cl] > 0, P[f["mine"]][cl], 1.0)
                F = -(wts[:, None] * G[f["mine"][cl]]).sum(0)
                u, _ = solve_part(lat, F, f["nodes"], M, alive)
                if f["u"] is not None:  # the swing carried onto the new shape (Galerkin)
                    mu_new = float(u @ (M * u))
                    proj = float(u @ (M * f["u"])) / mu_new
                    f["lam"], f["lamd"] = f["lam"] * proj, f["lamd"] * proj
                f["u"], f["C"], f["mu"] = u, float(u @ K @ u), float(u @ (M * u))
                f["Gu"] = G[f["mine"]] @ u
                f["S"] = lat.strains(u)
                ws.append(math.sqrt(f["C"] / f["mu"]))
                out["reads"] = out.get("reads", 0) + 1
                out["passes"] += 0
        if dt is None:
            dt = dt_factor / max([rate] + ws)
        split = None
        for fi, f in enumerate(frags):
            if f["u"] is None:
                continue
            over, ten = lat.verdict(f["lam"] * f["S"])
            over = np.where(alive & f["inb"], over, 0.0)
            out["field"] = np.maximum(out["field"], over)
            es = 0.5 * (f["C"] * f["lam"] ** 2 + f["mu"] * f["lamd"] ** 2)
            out["swing_max"] = max(out["swing_max"], es)
            if breaks and (over > 1).any():
                for b in np.argsort(-over):
                    if over[b] <= 1:
                        break
                    work = lat.work(b, ten[b])
                    es = 0.5 * (f["C"] * f["lam"] ** 2 + f["mu"] * f["lamd"] ** 2)
                    if es < work:
                        continue
                    s = math.sqrt((es - work) / es)
                    f["lam"] *= s
                    f["lamd"] *= s
                    over = over * s
                    alive[b] = False
                    out["cracks"].append((t, int(b), bool(ten[b]), work))
                    comps = lat.components(alive, f["nodes"])
                    if len(comps) > 1:
                        split = (fi, comps)
                        break
            if split:
                break
        if split:
            fi, comps = split
            f = frags.pop(fi)
            x = f["R"] @ f["r"] + (f["u"] * f["lam"])
            xd = f["R"] @ f["rd"] + (f["u"] * f["lamd"])
            before = delta.copy()
            for g in comps:
                nf = frag(g, x, xd)
                if len(nf["mine"]):
                    dn = nf["GR"] @ nf["r"] - gap[nf["mine"]]
                    j = int(np.argmax(before[nf["mine"]]))
                    if before[nf["mine"]][j] > 0:
                        col = int(np.argmax(np.abs(nf["GR"][j])))
                        nf["r"][col] += (before[nf["mine"]][j] - dn[j]) / nf["GR"][j, col]
                frags.append(nf)
            out["passes"] += 1
            K = lat.K(lat.kalive(alive))
            continue
        for f in frags:
            if not len(f["mine"]):
                continue
            Pm = P[f["mine"]]
            f["rd"] = f["rd"] - np.linalg.solve(f["Mr"], f["GR"].T @ Pm) * dt
            f["r"] = f["r"] + f["rd"] * dt
            if f["u"] is not None:
                f["lamd"] += (-(f["Gu"] @ Pm) - f["C"] * f["lam"]) / f["mu"] * dt
                f["lam"] += f["lamd"] * dt
        for f in frags:
            if not len(f["mine"]) and f["u"] is not None:
                f["lamd"] += -f["C"] * f["lam"] / f["mu"] * dt
                f["lam"] += f["lamd"] * dt
        t += dt
        i += 1
        if settle is not None:
            if (delta > 0).any():
                settle = None
            elif t >= settle:
                break
        elif i % 20 == 0 and (delta <= 0).all():
            recede = all((f["GR"] @ f["rd"] <= 0).all() for f in frags if len(f["mine"]))
            if recede:
                per = max([2 * math.pi * math.sqrt(f["mu"] / f["C"]) for f in frags
                           if f["u"] is not None and f["C"] > 0] + [0.0])
                settle = t + per
    out.update(alive=alive, t=t, steps=i, dt=dt)
    return out


def sub_cs(cs, mask):
    return {k: (np.asarray(v)[mask] if k in ("idx", "coef", "k", "gap", "node") else v)
            for k, v in cs.items()}


def crack_rows(lat, alive):
    sizes, share = pieces(lat, alive)
    return dict(cracked=int((~alive).sum()), pieces=len(sizes), share3=share,
                single=int((sizes == 1).sum()), largest=int(sizes.max()))


def slab_runs(n, kind, layout, h, surface, nx=None, tmax=0.4):
    """Every candidate on one slab landing. B: the whole landing (every cell able to touch) and
    its first contacts alone; breaks as the note's B (snap) and with the fracture work paid. C: its
    first read (the first contacts' patches, as the note would build it) and over the whole
    landing; C4 against a new solve after every crack. Main: its field, and its all-at-once
    commit with every crack open, the landing's energy its budget."""
    lat, cs, v0 = slab_case(n, kind, layout, h, surface, nx=nx)
    patches = plastic_patches(lat, cs, v0)
    E = sum(0.5 * p["m"] * p["v"] ** 2 for p in patches)
    first = np.asarray(cs["gap"]) <= 1e-12
    res = dict(n=lat.n, joints=lat.nb, E=E, patches=len(patches))
    rb = run_B(lat, cs, v0, tmax=tmax)
    rf = run_B(lat, sub_cs(cs, first), v0, tmax=tmax)
    res["B"] = dict(field=rb["field"].max(), first=rf["field"].max(), knock=rf["peak"].max(),
                    steps=rb["steps"], steps_first=rf["steps"], dt=rb["dt"], t=rb["t"],
                    contact=float(np.nanmax(rf["opened"] - rf["touch"])), ended=rb["ended"])
    res["B"].update(crack_rows(lat, run_B(lat, cs, v0, breaks=True, tmax=tmax)["alive"]))
    res["Bw"] = crack_rows(lat, run_B(lat, cs, v0, breaks=True, work=True, tmax=tmax)["alive"])
    c = run_C(lat, patches, v_rigid=v0, tmax=tmax)
    res["C"] = dict(field=c["field"].max(), knock=c["knock"].max(), swing=c["swing_max"],
                    steps=c["steps"])
    cb = run_C(lat, patches, v_rigid=v0, breaks=True, tmax=tmax)
    res["C"].update(crack_rows(lat, cb["alive"]), passes=cb["passes"], steps_b=cb["steps"])
    cr = run_C(lat, patches, v_rigid=v0, breaks=True, tmax=tmax, refactor="crack")
    res["Cr"] = crack_rows(lat, cr["alive"])
    res["Cr"]["d_c4"] = int((cr["alive"] ^ cb["alive"]).sum())
    for key, kw in [("C_sphere", dict(inertia="sphere")), ("C_gauged", dict(project=False)),
                    ("C2", dict(nshapes=2))]:
        cv = run_C(lat, patches, v_rigid=v0, tmax=tmax, **kw)
        res[key] = dict(field=cv["field"].max(), knock=cv["knock"].max(), swing=cv["swing_max"])
    cf = run_Cseq(lat, cs, v0, tmax=tmax, breaks=False)
    cq = run_Cseq(lat, cs, v0, tmax=tmax)
    res["Cseq"] = dict(field=cf["field"].max(), swing=cq["swing_max"])
    res["Cseq"].update(crack_rows(lat, cq["alive"]))
    a, ai = run_A(lat, patches)
    res["A"] = dict(field=a.max(), over=int((a > 1).sum()), energy=ai["energy"])
    Fm = knock_load(patches, main_peaks(patches))
    fm, _ = main_field(lat, Fm, list(range(lat.n)), np.ones(lat.nb, bool))
    res["main"] = dict(field=fm.max(), over=int((fm > 1).sum()), knock=main_peaks(patches).max())
    mc, _ = sequence(lat, Fm, "all", "open", E, lat.M("sphere"))
    res["main"].update({k: v for k, v in crack_rows(lat, ~mc).items() if k != "cracked"})
    return res


SLAB_COLS = ["n", "kind", "layout", "surface", "h", "joints", "E_J", "patches",
             "B_field", "B_first", "B_knock_kN", "B_contact_ms", "B_steps", "B_dt_us",
             "B_cracked", "B_pieces", "B_share3", "B_single", "B_largest",
             "Bw_cracked", "Bw_pieces", "Bw_share3", "Bw_single", "Bw_largest",
             "C_field", "C_knock_kN", "C_swing_J", "C_steps", "C_cracked", "C_pieces", "C_share3",
             "C_single", "C_largest", "C_passes", "Cr_cracked", "Cr_pieces", "Cr_share3", "Cr_d_c4",
             "Csph_field", "Cgau_field", "C2_field", "C2_knock_kN",
             "Cseq_field", "Cseq_swing_J", "Cseq_cracked", "Cseq_pieces", "Cseq_share3",
             "Cseq_single", "Cseq_largest", "A_field", "A_over", "A_energy_J",
             "main_field", "main_over", "main_knock_kN", "main_pieces", "main_share3", "main_single"]


def slab_row(n, kind, layout, surface, h, r):
    B, Bw, C, Cr, Q, A, Mn = r["B"], r["Bw"], r["C"], r["Cr"], r["Cseq"], r["A"], r["main"]
    return [n, kind, layout, surface, h, r["joints"], r["E"], r["patches"],
            B["field"], B["first"], B["knock"] / 1e3, B["contact"] * 1e3, B["steps"], B["dt"] * 1e6,
            B["cracked"], B["pieces"], B["share3"], B["single"], B["largest"],
            Bw["cracked"], Bw["pieces"], Bw["share3"], Bw["single"], Bw["largest"],
            C["field"], C["knock"] / 1e3, C["swing"], C["steps"], C["cracked"], C["pieces"],
            C["share3"], C["single"], C["largest"], C["passes"], Cr["cracked"], Cr["pieces"],
            Cr["share3"], Cr["d_c4"], r["C_sphere"]["field"], r["C_gauged"]["field"],
            r["C2"]["field"], r["C2"]["knock"] / 1e3, Q["field"], Q["swing"], Q["cracked"],
            Q["pieces"], Q["share3"], Q["single"], Q["largest"], A["field"], A["over"], A["energy"],
            Mn["field"], Mn["over"], Mn["knock"] / 1e3, Mn["pieces"], Mn["share3"], Mn["single"]]


def item_slabs(sizes=(6, 9, 12), heights=(1, 2, 3)):
    rows = []
    for n in sizes:
        for kind, layouts in (("oop", ("corner", "edge", "flat")), ("ip", ("corner", "edge"))):
            for layout in layouts:
                for surface in ("ground", "brick", "rigid"):
                    for h in heights:
                        r = slab_runs(n, kind, layout, h, surface)
                        rows.append(slab_row(n, kind, layout, surface, h, r))
                print("slabs", n, kind, layout, "done", flush=True)
                write("slabs", SLAB_COLS, rows)


# ---------------------------------------------------------------- the order, static (item 3)

def static_solve(lat, F, cracked, rule, M):
    """The kernel's static field under F, each part framed by its own rigid acceleration. Rule
    'open': a cracked bond carries nothing. Rule 'main': a cracked bond keeps its edge while not
    pulled, as `Kernel::hold` keeps a push-only edge at bulk stiffness (out of plane nothing pulls
    it; in a chain or in plane its normal strain pulls). Returns (overloads of uncracked bonds,
    tension-first flags, the bonds that connect, the normal strains)."""
    kept = cracked.copy() if rule == "main" else np.zeros(lat.nb, bool)
    while True:
        eff = ~cracked | kept
        q = np.zeros(lat.N)
        for g in lat.components(eff):
            if len(g) > 1:
                q += solve_part(lat, F, g, M, eff, project=False)[0]
        e0 = lat.strains(q).reshape(-1, 3)[:, 0]
        if rule != "main" or lat.kind == "oop":
            break
        pulled = kept & (e0 > 0)
        if not pulled.any():
            break
        kept &= ~pulled
    over, ten = lat.verdict(lat.strains(q))
    return np.where(cracked, 0.0, over), ten, eff, e0


def opens(lat, rule, e0, b):
    """Whether a bond cracked at this reading stops connecting its cells."""
    return rule == "open" or (lat.kind != "oop" and e0[b] > 0)


def sequence(lat, F, how, rule, budget, M):
    """Cracks committed until none is past strength or the budget cannot pay the next. 'truth': one
    crack a solve. 'all': a reading's every failure, then a new reading, to PASSES. 'c4': a
    reading's failures most overloaded first until one splits its part; the fragments are read
    anew (a pass each, PASSES counting splits); a part whose failures run out unsplit is done."""
    cracked, spent, passes = np.zeros(lat.nb, bool), 0.0, 0
    done = np.zeros(lat.n, bool)
    while passes < (10 ** 9 if how == "truth" else PASSES):
        over, ten, eff, e0 = static_solve(lat, F, cracked, rule, M)
        over = np.where(done[lat.ends[:, 0]], 0.0, over)
        fails = [b for b in np.argsort(-over) if over[b] > 1]
        if not fails:
            break
        passes += 1
        if how == "truth":
            w = lat.work(fails[0], ten[fails[0]])
            if spent + w > budget:
                break
            cracked[fails[0]], spent = True, spent + w
            continue
        if how == "all":
            stop = False
            for b in fails:
                w = lat.work(b, ten[b])
                if spent + w > budget:
                    stop = True
                    break
                cracked[b], spent = True, spent + w
            if stop:
                break
            continue
        # c4: walk the reading part by part; a split sends its fragments to the next reading
        conn = eff.copy()
        split_any, stop = False, False
        for g in lat.components(eff):
            gs = set(g)
            mine = [b for b in fails if lat.ends[b, 0] in gs]
            for b in mine:
                w = lat.work(b, ten[b])
                if spent + w > budget:
                    stop = True
                    break
                cracked[b], spent = True, spent + w
                if opens(lat, rule, e0, b):
                    conn[b] = False
                    if len(lat.components(conn, g)) > 1:
                        split_any = True
                        break
            else:
                done[g] = True  # its failures ran out unsplit: the hit is over for it
            if stop:
                break
        if stop or not split_any:
            break
    return cracked, passes


def item_order():
    rows = []
    M = None
    for kind, n in [("oop", 6), ("ip", 6), ("chain", None)]:
        if kind == "chain":
            ch = L.Chain(L.BOARDS[0]["lengths"], L.BOARDS[0]["tall"], L.BOARDS[0]["thin"], "face")
            lat = chain_lattice(ch)
            n_ = lat.n
            loads = {"middle": [n_ // 2], "two ends": [0, n_ - 1], "an end": [0]}
            dof = 1
            firsts = (1, 2, 3)
        else:
            lat = sheet_lattice(n, n, kind)
            firsts = (6, 12, 24)
            if kind == "oop":
                loads = {"corner": [0], "edge": [2], "centre": [2 * n + 2],
                         "two corners": [0, n * n - 1], "an edge's line": list(range(n))}
                dof = 0
            else:
                loads = {"corner": [0], "bottom middle": [2], "two corners": [0, n - 1],
                         "the bottom row": list(range(n))}
                dof = 1
        M = lat.M("sphere")
        for rule in ("main", "open"):
            for name, cells in loads.items():
                unit = np.zeros(lat.N)
                for c in cells:
                    unit[3 * c + dof] = 1.0
                over0, _, _, _ = static_solve(lat, unit * 1e9, np.zeros(lat.nb, bool), rule, M)
                ranked = np.sort(over0)[::-1]
                wt = float(np.median(lat.work_t))
                for first in firsts:
                    if (ranked > 0).sum() <= first:
                        continue
                    F = unit * 1e9 * 2 / (ranked[first - 1] + ranked[first])
                    for nb in (5, 10, 20, math.inf):
                        T, _ = sequence(lat, F, "truth", rule, nb * wt, M)
                        C4, pc = sequence(lat, F, "c4", rule, nb * wt, M)
                        Al, pa = sequence(lat, F, "all", rule, nb * wt, M)
                        rows.append([kind, rule, name, first, nb, int(T.sum()), int(C4.sum()),
                                     int(Al.sum()), int((C4 ^ T).sum()), int((Al ^ T).sum()), pc, pa])
            print("order", kind, rule, "done", flush=True)
    write("order", ["kind", "rule", "load", "first_over", "budget_cracks", "truth", "c4", "all",
                    "d_c4", "d_all", "passes_c4", "passes_all"], rows)



# ---------------------------------------------------------------- operations (item 6)

def construction(name):
    """A construction's chunks per element and component, and its joints (a, b, area), read from
    the baked asset."""
    text = (L.ROOT / f"assets/constructions/{name}/{name}.construction.ron").read_text()
    comps = re.findall(r'^\s+"([^"]+)",$', text[text.index("components:"):text.index("elements:")],
                       re.M)
    elements = [dict(name=m[0], component=int(m[1]), chunks=range(int(m[2]), int(m[3])))
                for m in re.findall(r'Element\(name: "([^"]+)".*?component: (\d+),.*?'
                                    r'chunks: \((\d+), (\d+)\)\)', text)]
    joints = [(int(a), int(b), float(ar)) for a, b, ar in
              re.findall(r"Joint\(a: (\d+), b: (\d+), area_m2: ([0-9.e-]+)", text)]
    return comps, elements, joints


def factor_ops(nodes, pairs, gauge=True):
    """Main's `FactorPattern::prepare` and `eliminate`, counted: exact minimum degree on node
    blocks (ties to the least index), a free part's first node held as its gauge. Returns
    (factor ops, solve ops a load column, stored entries)."""
    nodes = sorted(nodes)
    index = {c: i for i, c in enumerate(nodes)}
    fixed = [False] * len(nodes)
    if gauge:
        fixed[0] = True
    graph = [set() for _ in nodes]
    for a, b in pairs:
        ia, ib = index[a], index[b]
        if ia != ib and not fixed[ia] and not fixed[ib]:
            graph[ia].add(ib)
            graph[ib].add(ia)
    live = [i for i in range(len(nodes)) if not fixed[i]]
    done = [False] * len(nodes)
    order, fronts = [], []
    while True:
        cands = [i for i in live if not done[i]]
        if not cands:
            break
        a = min(cands, key=lambda i: (len(graph[i]), i))
        done[a] = True
        order.append(a)
        front = sorted(graph[a])
        fronts.append(front)
        for b in front:
            graph[b].discard(a)
            graph[b].update(c for c in front if c != b)
        graph[a] = set()
    pos = {a: k for k, a in enumerate(order)}
    fronts = [sorted(pos[b] for b in f) for f in fronts]
    ops = 0
    prior = [[] for _ in order]
    for b, f in enumerate(fronts):
        for p, k in enumerate(f):
            prior[k].append((b, p))
    for k, f in enumerate(fronts):
        for b, p in prior[k]:
            ops += 24 * (21 + 36 * (len(fronts[b]) - p - 1))
        ops += 161 + 396 * len(f)
    entries = 21 * len(order) + 36 * sum(len(f) for f in fronts)
    unknowns = 6 * len(order)
    return ops, 4 * (entries - unknowns) + unknowns, entries


# ---------------------------------------------------------------- loads ramped and held (item 5)

def run_C_force(lat, F, profile, tmax, inertia="hull", fixed=None, dt_factor=DT):
    """C under a prescribed load `F · profile(t)`: `λ̈ + ω² λ = (u·F) profile(t)` over its shape."""
    M = lat.M(inertia)
    alive = np.ones(lat.nb, bool)
    modes, om = ritz(lat, list(range(lat.n)), alive, F, M, project=fixed is None, fixed=fixed)
    g = modes.T @ F
    S = np.array([lat.strains(modes[:, j]) for j in range(len(om))])
    static = lat.verdict((g / om ** 2) @ S)[0].max()
    lam, lamd, t, dt, peak = np.zeros(len(om)), np.zeros(len(om)), 0.0, dt_factor / om.max(), 0.0
    while t < tmax:
        lamd += (g * profile(t) - om * om * lam) * dt
        lam += lamd * dt
        t += dt
        peak = max(peak, lat.verdict(lam @ S)[0].max())
    return peak, static, 2 * math.pi / om.min()


def ramp_cases():
    """Boards (the first, whole and as a 2 m window) loaded at mid-length, and 6 × 6 slabs out of
    plane and in plane, each at a corner; each loose. (A load along the whole bottom row reads
    nothing in plane: compression only.)"""
    out = []
    b = L.BOARDS[0]
    for geometry in ("face", "edge"):
        for name, lengths in (("board", None), ("board, 2 m", L.window(
                b, 0.5 * (b["lengths"][0][0] + b["lengths"][-1][1]) - 1,
                0.5 * (b["lengths"][0][0] + b["lengths"][-1][1]) + 1))):
            ch = L.Chain(lengths or b["lengths"], b["tall"], b["thin"], geometry)
            lat = chain_lattice(ch)
            mid = 0.5 * (ch.x0.min() + ch.x1.max())
            out.append((f"{name} {geometry}", lat, -1e4 * ch.g(mid, "w")))
    for kind, cells, dof, sign in (("oop", [0], 0, -1.0), ("ip", [0], 1, 1.0)):
        lat = sheet_lattice(6, 6, kind)
        F = np.zeros(lat.N)
        for c in cells:
            F[3 * c + dof] = sign * 1e5
        out.append((f"slab 6x6 {kind}", lat, F))
    return out


def item_ramp():
    rows = []
    for name, lat, F in ramp_cases():
        M = lat.M("hull")
        _, _, period = run_C_force(lat, F, lambda t: 1.0, 1e-9)
        main_static = main_field(lat, F, list(range(lat.n)), np.ones(lat.nb, bool))[0].max()
        for label, Tr in (("10 periods", 10 * period), ("20 periods", 20 * period),
                          ("one tick", TICK)):
            prof = (lambda Tr: (lambda t: min(t / Tr, 1.0)))(Tr)
            tmax = Tr + 3 * period
            pc, static, _ = run_C_force(lat, F, prof, tmax)
            rb = run_B(lat, contacts_of([], np.zeros(0)), np.zeros(lat.N), tmax=tmax,
                       force=(lambda prof: (lambda t: F * prof(t)))(prof))
            rows.append([name, label, period * 1e3, Tr * 1e3, static, main_static, pc,
                         rb["field"].max(), pc / static, rb["field"].max() / static])
        print("ramp", name, "done", flush=True)
    write("ramp", ["case", "ramp", "period_ms", "ramp_ms", "static_hull", "static_main",
                   "C_peak", "B_peak", "C_over_static", "B_over_static"], rows)


# ---------------------------------------------------------------- both sides (item 1)

def run_C_pair(bodies, Gs, fixed, k, v, nshapes=1, inertia="hull", dt_factor=DT, tmax=3.0):
    """C between two parts: one stepped contact `δ = z − Σ c λ` against each part's swing.
    `Gs[i]` the approach gather over body i's freedoms, `fixed[i]` its anchored freedoms or None."""
    mob, parts = 0.0, []
    for lat, G, fx in zip(bodies, Gs, fixed):
        M = lat.M(inertia)
        if fx is None:
            R = lat.rigid(list(range(lat.n)))
            mob += float(G @ R @ np.linalg.solve(R.T @ (M[:, None] * R), R.T @ G))
        parts.append(M)
    m = 1 / mob
    P0 = L.hertz_peak(m, v, k)
    sw = []
    for lat, G, fx, M in zip(bodies, Gs, fixed, parts):
        if lat.nb == 0:
            sw.append(None)
            continue
        extra = []
        if nshapes == 2:
            e = np.zeros(lat.N)
            nd = int(np.argmax(np.abs(G).reshape(-1, 3).sum(1)))
            e[3 * nd:3 * nd + 3] = -G[3 * nd:3 * nd + 3]
            extra = [e]
        modes, om = ritz(lat, list(range(lat.n)), np.ones(lat.nb, bool), -P0 * G, M,
                         project=fx is None, extra=extra, fixed=fx)
        sw.append(dict(c=-(G @ modes), om=om, S=np.array([lat.strains(modes[:, j])
                                                          for j in range(len(om))]),
                       lam=np.zeros(len(om)), lamd=np.zeros(len(om)), field=0.0, lat=lat))
    rate = math.sqrt(1.5 * k ** (2 / 3) * (1.2 * P0) ** (1 / 3) * (1 / m + sum(
        (s["c"] ** 2).sum() for s in sw if s)))
    dt = dt_factor / max([rate] + [s["om"].max() for s in sw if s])
    period = max([2 * math.pi / s["om"].min() for s in sw if s] + [0.0])
    z, zd, t, i, settle, knock, impulse = 0.0, v, 0.0, 0, None, 0.0, 0.0
    while t < tmax:
        d = z - sum(float(s["c"] @ s["lam"]) for s in sw if s)
        P = k * max(d, 0.0) ** 1.5
        knock = max(knock, P)
        impulse += P * dt
        for s in sw:
            if s:
                s["field"] = max(s["field"], s["lat"].verdict(s["lam"] @ s["S"])[0].max())
                s["lamd"] += (s["c"] * P - s["om"] ** 2 * s["lam"]) * dt
                s["lam"] += s["lamd"] * dt
        zd -= P / m * dt
        z += zd * dt
        t += dt
        i += 1
        if settle is not None:
            if d > 0:
                settle = None
            elif t >= settle:
                break
        elif i % 20 == 0 and d <= 0 and zd <= 0:
            amp = sum(float(np.abs(s["c"]) @ np.sqrt(s["lam"] ** 2 + (s["lamd"] / s["om"]) ** 2))
                      for s in sw if s)
            if z + amp < 0:
                settle = t + period
    return dict(knock=knock, main=P0, m=m, fields=[s["field"] if s else np.nan for s in sw],
                steps=i, impulse=impulse)


def pair_case(name, geometry, h):
    """The board (the first) falls `h` m and meets the other part at both middles."""
    b = L.BOARDS[0]
    ch = L.Chain(b["lengths"], b["tall"], b["thin"], geometry)
    board = chain_lattice(ch)
    mid = 0.5 * (ch.x0.min() + ch.x1.max())
    Ga = ch.g(mid, "w")
    fixed_b = None
    if name == "a brick":
        other = Block(L.BRICK_CHUNK["m"], L.BRICK_CHUNK["V"])
        Gb = np.array([0.0, 1.0, 0.0])
        k = L.hertz_k(L.C_WOOD, ch.radius(mid), L.C_BRICK, float(L.sphere_r(L.BRICK_CHUNK["V"])))
    elif name == "a board":
        b2 = L.BOARDS[5]
        ch2 = L.Chain(b2["lengths"], b2["tall"], b2["thin"], "face")
        other = chain_lattice(ch2)
        mid2 = 0.5 * (ch2.x0.min() + ch2.x1.max())
        Gb = ch2.g(mid2, "w")
        k = L.hertz_k(L.C_WOOD, ch.radius(mid), L.C_WOOD, ch2.radius(mid2))
    else:
        other = sheet_lattice(6, 6, "oop")
        Gb = np.zeros(other.N)
        Gb[3 * (2 * 6 + 2)] = 1.0
        k = L.hertz_k(L.C_WOOD, ch.radius(mid), L.C_BRICK, R_CELL)
        if name == "a standing wall":
            fixed_b = {3 * c + d for c in range(6) for d in range(3)}
    return board, Ga, other, Gb, fixed_b, k, L.speed(h)


def item_pairs():
    rows = []
    for name in ("a brick", "a board", "a free slab", "a standing wall"):
        for geometry in ("face", "edge"):
            for h in (1, 3):
                board, Ga, other, Gb, fixed_b, k, v = pair_case(name, geometry, h)
                bodies, Gs, fixed = [board, other], [Ga, Gb], [None, fixed_b]
                c1 = run_C_pair(bodies, Gs, fixed, k, v)
                c2 = run_C_pair(bodies, Gs, fixed, k, v, nshapes=2)
                J = Joined(bodies)
                G = np.concatenate([Ga, Gb])
                cs = contacts_of([rows_of(G)], np.array([k]))
                v0 = np.zeros(J.N)
                v0[1:board.N:3] = v
                pins = [J.offs[1] + d for d in sorted(fixed_b)] if fixed_b else ()
                rb = run_B(J, cs, v0, pinned=pins)
                fb = [rb["field"][:board.nb].max(), rb["field"][board.nb:].max()
                      if other.nb else np.nan]
                mains = []
                for lat, Gx, fx in zip(bodies, Gs, fixed):
                    if lat.nb == 0:
                        mains.append(np.nan)
                        continue
                    u, _ = solve_part(lat, -c1["main"] * Gx, list(range(lat.n)), lat.M("sphere"),
                                      np.ones(lat.nb, bool), fixed=fx, project=False)
                    mains.append(field_of(lat, u, np.ones(lat.nb, bool))[0].max())
                rows.append([name, geometry, h, rb["peak"].max() / 1e3, c1["knock"] / 1e3,
                             c2["knock"] / 1e3, c1["main"] / 1e3, fb[0], c1["fields"][0],
                             c2["fields"][0], mains[0], fb[1], c1["fields"][1], c2["fields"][1],
                             mains[1]])
            print("pairs", name, "done", flush=True)
    write("pairs", ["other", "geom", "h", "B_knock_kN", "C_knock_kN", "C2_knock_kN",
                    "main_knock_kN", "B_board", "C_board", "C2_board", "main_board", "B_other",
                    "C_other", "C2_other", "main_other"], rows)


ITEMS = {"boards": item_boards, "strikes": item_strikes, "knee": item_knee, "order": item_order,
         "slabs": item_slabs, "ramp": item_ramp, "pairs": item_pairs}


# ---------------------------------------------------------------- C read once a tick

def rigid_tick(lat, nodes, cs, x, v, tick=TICK, inertia="hull", dt_factor=DT):
    """One tick of a part's rigid motion against its cells' contacts, the solver's way: a contact
    pushes only while it closes (no rebound, as a plastic stop), so its impulse J is the one that
    stops its closing speed. Returns the touching contacts as patches (J, the closing speed when
    the tick first saw it close, m = J/v) and the part's displacement and velocity at the end."""
    M = lat.M(inertia)
    R = lat.rigid(nodes)
    d0 = lat.dofs(nodes)
    Mr = R[d0].T @ (M[d0, None] * R[d0])
    mine = np.nonzero(np.isin(cs["node"], nodes))[0]
    G = np.zeros((len(mine), lat.N))
    for j, c in enumerate(mine):
        np.add.at(G[j], cs["idx"][c], cs["coef"][c])
    GR = G @ R
    rd = np.linalg.solve(Mr, R[d0].T @ (M[d0] * v[d0]))
    r = np.zeros(3)
    base = G @ x - cs["gap"][mine]
    k = cs["k"][mine]
    J, vt = np.zeros(len(mine)), np.full(len(mine), np.nan)
    if len(mine):
        mob = np.einsum("ij,ij->i", GR, np.linalg.solve(Mr, GR.T).T)
        vmax = max(float(np.abs(GR @ rd).max()), 1e-6)
        pk = L.hertz_peak(1 / mob.max(), vmax, k.max())
        rate = math.sqrt(1.5 * k.max() ** (2 / 3) * (1.2 * pk) ** (1 / 3) * mob.max() * len(mine))
        dt, t = dt_factor / rate, 0.0
        while t < tick:
            d = base + GR @ r
            dd = GR @ rd
            P = np.where(dd > 0, k * np.maximum(d, 0) ** 1.5, 0.0)
            new = np.isnan(vt) & (d > 0) & (dd > 0)
            vt[new] = dd[new]
            J += P * dt
            rd -= np.linalg.solve(Mr, GR.T @ P) * dt
            r += rd * dt
            t += dt
    patches = [dict(G=G[j], k=k[j], m=J[j] / vt[j], v=vt[j], node=int(cs["node"][c]))
               for j, c in enumerate(mine) if J[j] > 0 and vt[j] > 0]
    x2, v2 = x.copy(), v.copy()
    x2[d0] += (R @ r)[d0]
    v2[d0] = (R @ rd)[d0]
    return patches, x2, v2


def run_Ctick(lat, cs, v0, ticks=8, inertia="hull"):
    """C as the note would ship it over a whole landing: each tick, every part moves rigidly
    against its contacts; C reads each part's patches of the tick at once (from rest, no state
    between ticks) and cracks it by C4; parts a crack splits move on as fragments next tick."""
    alive = np.ones(lat.nb, bool)
    x, v = np.zeros(lat.N), np.array(v0, float)
    out = dict(reads=0, passes=0, steps=0, patches=0, E=0.0, swing=0.0, field=0.0)
    for _ in range(ticks):
        for g in lat.components(alive):
            ps, x, v = rigid_tick(lat, g, cs, x, v, inertia=inertia)
            if not ps or len(g) < 2:
                continue
            out["patches"] += len(ps)
            out["E"] += sum(0.5 * p["m"] * p["v"] ** 2 for p in ps)
            c = run_C(lat, ps, nodes=g, alive=alive, breaks=True, inertia=inertia)
            out["reads"] += 1
            out.setdefault("log", []).append((_, [(h["nodes"], h["patches"], h["csteps"],
                                                   h["graph"]) for h in c["hits"]]))
            out["passes"] += c["passes"]
            out["steps"] += c["steps"]
            out["swing"] = max(out["swing"], c["swing_max"])
            out["field"] = max(out["field"], float(c["field"].max()))
            alive = c["alive"]
    out["alive"] = alive
    return out


def item_tick(sizes=(6, 9, 12), heights=(1, 2, 3)):
    """C as the note would ship it over the whole landing, eight ticks (250 ms)."""
    rows = []
    for n in sizes:
        for kind, layouts in (("oop", ("corner", "edge")), ("ip", ("corner", "edge"))):
            for layout in layouts:
                for surface in ("ground", "brick", "rigid"):
                    for h in heights:
                        lat, cs, v0 = slab_case(n, kind, layout, h, surface)
                        c = run_Ctick(lat, cs, v0)
                        cr = crack_rows(lat, c["alive"])
                        rows.append([n, kind, layout, surface, h, c["patches"], c["E"], c["field"],
                                     c["swing"], cr["cracked"], cr["pieces"], cr["share3"],
                                     cr["single"], cr["largest"], c["passes"], c["reads"],
                                     c["steps"]])
                print("tick", n, kind, layout, "done", flush=True)
                write("tick", ["n", "kind", "layout", "surface", "h", "patches", "E_J", "C_field",
                               "C_swing_J", "C_cracked", "C_pieces", "C_share3", "C_single",
                               "C_largest", "C_passes", "C_reads", "C_steps"], rows)


ITEMS["tick"] = item_tick


# ---------------------------------------------------------------- the whole fine leaf (items 4, 6)

def leaf_runs(nx, ny, layout, h, surface="ground", tmax=0.4):
    """The whole fine leaf as one sheet out of plane: its real extent (46 × 18 cells of the
    leaf's 820) or the note's 5 m square (29 × 29). Fields, pieces, steps and C's passes."""
    lat = sheet_lattice(nx, ny, "oop")
    _, cs, v0 = slab_case(ny, "oop", layout, h, surface, nx=nx)
    first = np.asarray(cs["gap"]) <= 1e-12
    patches = plastic_patches(lat, cs, v0)
    res = dict(n=lat.n, joints=lat.nb, E=sum(0.5 * p["m"] * p["v"] ** 2 for p in patches))
    rb = run_B(lat, cs, v0, tmax=tmax)
    rf = run_B(lat, sub_cs(cs, first), v0, tmax=tmax)
    res["B"] = dict(field=rb["field"].max(), first=rf["field"].max(), steps=rb["steps"],
                    steps_first=rf["steps"], t=rb["t"], dt=rb["dt"],
                    contact=float(np.nanmax(rf["opened"] - rf["touch"])),
                    t_first_split=np.nan)
    rbb = run_B(lat, cs, v0, breaks=True, tmax=tmax)
    res["B"].update(crack_rows(lat, rbb["alive"]))
    if rbb["snaps"]:
        res["B"]["t_first_crack"] = rbb["snaps"][0][0]
    rw = run_B(lat, cs, v0, breaks=True, work=True, tmax=tmax)
    res["Bw"] = crack_rows(lat, rw["alive"])
    c = run_C(lat, patches, v_rigid=v0, tmax=tmax)
    cb = run_C(lat, patches, v_rigid=v0, breaks=True, tmax=tmax)
    res["C"] = dict(field=c["field"].max(), steps=c["steps"], steps_b=cb["steps"],
                    passes=cb["passes"], hits=[(hh["n"], hh["patches"], hh["steps"])
                                               for hh in cb["hits"]])
    res["C"].update(crack_rows(lat, cb["alive"]))
    ct = run_Ctick(lat, cs, v0)
    res["Ctick"] = dict(reads=ct["reads"], passes=ct["passes"], steps=ct["steps"],
                        patches=ct["patches"])
    res["Ctick"].update(crack_rows(lat, ct["alive"]))
    a, ai = run_A(lat, patches)
    res["A"] = dict(field=a.max(), energy=ai["energy"])
    fm, _ = main_field(lat, knock_load(patches, main_peaks(patches)), list(range(lat.n)),
                       np.ones(lat.nb, bool))
    res["main"] = dict(field=fm.max(), over=int((fm > 1).sum()))
    return res


def item_leaf():
    rows = []
    for nx, ny, layout, h in ((46, 18, "corner", 2), (29, 29, "corner", 2), (46, 18, "edge", 2)):
        r = leaf_runs(nx, ny, layout, h)
        B, C, T = r["B"], r["C"], r["Ctick"]
        rows.append([nx, ny, layout, h, r["n"], r["joints"], r["E"], B["field"], B["first"],
                     B["steps"], B["steps_first"], B["dt"] * 1e6, B["contact"] * 1e3,
                     B.get("t_first_crack", np.nan) * 1e3, B["cracked"], B["pieces"],
                     B["share3"], B["single"], r["Bw"]["pieces"], r["Bw"]["share3"],
                     C["field"], C["steps"], C["steps_b"], C["passes"], C["cracked"], C["pieces"],
                     C["share3"], ";".join(f"{a}/{b}/{c}" for a, b, c in C["hits"]), T["reads"],
                     T["passes"], T["steps"], T["patches"], T["cracked"], T["pieces"], T["share3"],
                     T["single"], r["A"]["field"], r["A"]["energy"], r["main"]["field"],
                     r["main"]["over"]])
        print("leaf", nx, ny, layout, "done", flush=True)
        write("leaf", ["nx", "ny", "layout", "h", "cells", "joints", "E_J", "B_field", "B_first",
                       "B_steps", "B_steps_first", "B_dt_us", "B_contact_ms", "B_first_crack_ms",
                       "B_cracked", "B_pieces", "B_share3", "B_single", "Bw_pieces", "Bw_share3",
                       "C_field", "C_steps", "C_steps_b", "C_passes", "C_cracked", "C_pieces",
                       "C_share3", "C_hits_cells/patches/steps", "Ct_reads", "Ct_passes",
                       "Ct_steps", "Ct_patches", "Ct_cracked", "Ct_pieces", "Ct_share3",
                       "Ct_single", "A_field", "A_energy_J", "main_field", "main_over"], rows)


ITEMS["leaf"] = item_leaf


# ---------------------------------------------------------------- anchors and where boards cut

def item_cuts():
    """Each board's cuts, B's (time after the touch, place along the board) and C's, from 3 m
    middle across a brick and struck at 40 km/h; the anchors' knocks and flat fields beside."""
    rows = []
    for case, kw in (("middle 3 m", dict(name="middle", h=3)),
                     ("struck 40 km/h", dict(name="struck", speed=40 * KMH))):
        for geometry in ("face", "edge"):
            for bi, b in enumerate(L.BOARDS):
                ch, lat, patches, v0, cs = board_case(b, kw["name"], geometry, kw.get("h"),
                                                      kw.get("speed"))
                span = ch.x1.max() - ch.x0.min()
                at = lambda bond: (ch.x1[lat.ends[bond, 0]] - ch.x0.min()) / span
                rb = run_B(lat, cs, v0, breaks=True)
                cb = run_C(lat, patches, v_rigid=v0, breaks=True)
                rows.append([case, geometry, bi, round(span, 3), rb["peak"].max() / 1e3,
                             ";".join(f"{t * 1e3:.1f}@{at(k):.2f}" for t, k, _, _ in rb["snaps"]),
                             ";".join(f"{t * 1e3:.1f}@{at(k):.2f}" for t, k, _, _ in cb["cracks"])])
        print("cuts", case, "done", flush=True)
    write("cuts", ["case", "geom", "board", "length_m", "B_knock_kN", "B_cuts_ms@place",
                   "C_cuts_ms@place"], rows)


ITEMS["cuts"] = item_cuts


# ---------------------------------------------------------------- operations counted (item 6)

def ops_step_B(joints, cells, contacts):
    """B's operations a step (DERIVED from the bench's arithmetic): a spring's strain (7), force
    (1) and scatter (8), three a joint, and its verdict (25); a freedom's update (5); a contact's
    gather, Hertz power and scatter (31)."""
    return joints * (3 * 16 + 25) + cells * 3 * 5 + contacts * 31


def ops_step_C(patches, shapes=1):
    """C's operations a step (DERIVED): a patch's approach (2 a shape), Hertz power (16), its
    mass's update (4) and its load on each swing (2 a shape); a swing's update (4). One shape
    judges each step by one comparison (the field is λ times the solve's)."""
    return patches * (22 + 4 * shapes) + 4 * shapes + 1


SOLVES_A_PASS = 3  # C's u, and the judgement's two columns as main counts a kernel solve


def grid_pairs(lat, nodes):
    s = set(nodes)
    return [(int(a), int(b)) for a, b in lat.ends if a in s and b in s]


def item_cost():
    rows = []
    comps, els, joints = construction("wall_brick_fine")
    leaf = list(els[0]["chunks"])
    lp = [(a, b) for a, b, _ in joints]
    leaf_f, leaf_s, _ = factor_ops(leaf, lp)
    rows.append(["fine leaf, whole (820 chunks, 2343 joints)", "factor", leaf_f, "counted"])
    rows.append(["fine leaf, whole", "solve column", leaf_s, "counted"])
    rows.append(["fine leaf, whole", "B a step", ops_step_B(len(joints), len(leaf), len(leaf)),
                 "derived"])
    for nx, ny, layout in ((46, 18, "corner"), (29, 29, "corner"), (46, 18, "edge")):
        lat = sheet_lattice(nx, ny, "oop")
        _, cs, v0 = slab_case(ny, "oop", layout, 2, "ground", nx=nx)
        whole_f = factor_ops(range(lat.n), grid_pairs(lat, range(lat.n)))[0]
        scale = leaf_f / whole_f  # the bench grid's factor to the leaf's, DERIVED
        patches = plastic_patches(lat, cs, v0)
        cb = run_C(lat, patches, v_rigid=v0, breaks=True)
        first = cb["hits"][0]
        step_ops = sum(h["csteps"] * ops_step_C(h["patches"]) for h in cb["hits"])
        later = sum(scale * factor_ops(h["nodes"], grid_pairs(lat, h["nodes"]))[0]
                    for h in cb["hits"][1:])
        solves = sum(SOLVES_A_PASS * leaf_s * len(h["nodes"]) / lat.n for h in cb["hits"])
        name = f"leaf {nx}x{ny} {layout} 2 m"
        rows.append([name, "C first read: passes", len(cb["hits"]), "run"])
        rows.append([name, "C first read: stepping", step_ops, "derived"])
        rows.append([name, "C first read: solves", solves, "derived"])
        rows.append([name, "C first read: fragments' factors in the tick", later, "derived"])
        ct = run_Ctick(lat, cs, v0)
        per_tick, factored = {}, {cb["hits"][0]["graph"]}  # the whole part's, from load
        for tick, hits in ct["log"]:
            for nodes, npch, steps, graph in hits:
                cached = graph in factored  # a part unchanged since its last factor keeps it
                factored.add(graph)
                f = 0.0 if cached else scale * factor_ops(nodes, [
                    tuple(lat.ends[b]) for b in graph[1]])[0]
                o = f + SOLVES_A_PASS * leaf_s * len(nodes) / lat.n + steps * ops_step_C(npch)
                per_tick[tick] = per_tick.get(tick, 0.0) + o
        for tick in sorted(per_tick):
            rows.append([name, f"C tick by tick: tick {tick + 1}", per_tick[tick], "derived"])
        rb_first = run_B(lat, sub_cs(cs, np.asarray(cs["gap"]) <= 1e-12), v0)
        rb = run_B(lat, cs, v0)
        bstep = ops_step_B(len(joints), len(leaf), len(leaf))
        rows.append([name, "B: first contact to rest", rb_first["steps"] * bstep, "derived"])
        rows.append([name, "B: the whole landing", rb["steps"] * bstep, "derived"])
        print("cost", name, "done", flush=True)
    comps, els, joints = construction("hall_1")
    bycomp = {}
    for e in els:
        bycomp.setdefault(e["component"], set()).update(e["chunks"])
    big = max(els, key=lambda e: len(e["chunks"]))
    cs_ = set(big["chunks"])
    f, so, _ = factor_ops(list(cs_), [(a, b) for a, b, _ in joints if a in cs_ and b in cs_])
    rows.append([f"hall_1 element {big['name']} ({len(cs_)} chunks)", "factor", f, "counted"])
    rows.append([f"hall_1 element {big['name']}", "solve column", so, "counted"])
    for c, cs_ in sorted(bycomp.items(), key=lambda x: -len(x[1]))[:6]:
        f, so, _ = factor_ops(list(cs_), [(a, b) for a, b, _ in joints if a in cs_ and b in cs_])
        rows.append([f"hall_1 wall {comps[c]} ({len(cs_)} chunks)", "factor", f, "counted"])
        rows.append([f"hall_1 wall {comps[c]}", "solve column", so, "counted"])
    for nlen in (8, 10):
        f, so, _ = factor_ops(range(nlen), [(i, i + 1) for i in range(nlen - 1)])
        rows.append([f"a free {nlen}-length board", "factor", f, "counted"])
        rows.append([f"a free {nlen}-length board", "solve column", so, "counted"])
        rows.append([f"a free {nlen}-length board", "B a step", ops_step_B(nlen - 1, nlen, 1),
                     "derived"])
    write("cost", ["case", "term", "ops", "how"], rows)


ITEMS["cost"] = item_cost


# ---------------------------------------------------------------- the report's ranges

def rng(vals, fmt="{:.2f}"):
    v = [x for x in vals if x == x]
    if not v:
        return "-"
    lo, hi = fmt.format(min(v)), fmt.format(max(v))
    return lo if lo == hi else f"{lo} to {hi}"


def item_summary():
    """The ranges the report quotes, read back from the tables."""
    boards = read("boards")
    sel = lambda rows, **kw: [r for r in rows if all(
        (r[k] in v) if isinstance(v, (tuple, list)) else r[k] == v for k, v in kw.items())]
    ratio = lambda rs, f: [r[f] / r["B_field"] for r in rs if r["B_field"] > 0]
    cutboards = lambda rs, f: sum(1 for r in rs if r[f] > 0)
    print("## boards: field over B; boards cut of 12")
    for case, levels in (("middle", (0.5, 1, 2, 3)), ("two ends", (1, 2, 3)),
                         ("flat", (0.5, 1, 2, 3)), ("shared brick", (1, 2, 3)),
                         ("end+face", (1, 2, 3))):
        for g in ("face", "edge"):
            rs = sel(boards, case=case, geom=g, level=levels)
            cuts = [(lv, cutboards(sel(rs, level=lv), "B_cuts"), cutboards(sel(rs, level=lv), "C_cuts"),
                     cutboards(sel(rs, level=lv), "A_over"), cutboards(sel(rs, level=lv), "main_over"))
                    for lv in levels]
            print(case, g, "| C", rng(ratio(rs, "C_field")), "| A", rng(ratio(rs, "A_field")),
                  "| main", rng(ratio(rs, "main_field"), "{:.1f}"), "| C2", rng(ratio(rs, "C2_field")),
                  "| sphere", rng(ratio(rs, "Csph_field")), "| gauged", rng(ratio(rs, "Cgau_field")),
                  "| B field", rng([r["B_field"] for r in rs], "{:.3f}"),
                  "| B knock kN", rng([r["B_knock_kN"] for r in rs], "{:.1f}"),
                  "| cuts (level, B, C, A, main)", cuts if case in ("middle", "flat") else
                  [(lv, a) for lv, _, _, a, _ in cuts])
    st = read("strikes")
    print("## strikes")
    for g in ("face", "edge"):
        for kmh in (10, 20, 40):
            rs = sel(st, geom=g, level=kmh)
            print(g, kmh, "| B cut", cutboards(rs, "B_cuts"), "max", max(r["B_cuts"] for r in rs),
                  "| C cut", cutboards(rs, "C_cuts"), "max", max(r["C_cuts"] for r in rs),
                  "| A", cutboards(rs, "A_over"), "| C field", rng(ratio(rs, "C_field")),
                  "| main", rng(ratio(rs, "main_field"), "{:.1f}"))
    kn = read("knee")
    print("## knee windows", "| C", rng(ratio(kn, "C_field")), "| A", rng(ratio(kn, "A_field")),
          "| main", rng(ratio(kn, "main_field")), "| C2", rng(ratio(kn, "C2_field")))
    sl = read("slabs")
    print("## slabs: C first read over B's first contact; whole-landing readings over B's whole")
    for kind, layout in (("oop", "corner"), ("oop", "edge"), ("ip", "corner"), ("ip", "edge")):
        for surf in ("ground", "brick", "rigid"):
            rs = sel(sl, kind=kind, layout=layout, surface=surf)
            f1 = lambda f: [r[f] / r["B_first"] for r in rs if r["B_first"] > 0]
            fw = lambda f: [r[f] / r["B_field"] for r in rs if r["B_field"] > 0]
            print(kind, layout, surf, "| B first", rng([r["B_first"] for r in rs], "{:.2f}"),
                  "| C", rng(f1("C_field")), "| C2", rng(f1("C2_field")), "| A", rng(f1("A_field")),
                  "| main", rng(f1("main_field")), "| Cseq/B whole", rng(fw("Cseq_field")),
                  "| share3 B", rng([r["B_share3"] for r in rs]), "Bw", rng([r["Bw_share3"] for r in rs]),
                  "C", rng([r["C_share3"] for r in rs]), "Cseq", rng([r["Cseq_share3"] for r in rs]),
                  "| cracked B", rng([r["B_cracked"] for r in rs], "{:.0f}"), "C",
                  rng([r["C_cracked"] for r in rs], "{:.0f}"), "of", rng([r["joints"] for r in rs], "{:.0f}"),
                  "| d(C4, refactor)", rng([r["Cr_d_c4"] for r in rs], "{:.0f}"),
                  "| A energy/E", rng([r["A_energy_J"] / r["E_J"] for r in rs if r["A_field"] > 0]),
                  "| C swing/E", rng([r["C_swing_J"] / r["E_J"] for r in rs]))
    tk = read("tick")
    for kind, layout in (("oop", "corner"), ("oop", "edge"), ("ip", "corner"), ("ip", "edge")):
        rs = sel(tk, kind=kind, layout=layout)
        print("tick", kind, layout, "| pieces", rng([r["C_pieces"] for r in rs], "{:.0f}"),
              "| share3", rng([r["C_share3"] for r in rs]), "| single", rng([r["C_single"] for r in rs], "{:.0f}"),
              "| passes", rng([r["C_passes"] for r in rs], "{:.0f}"), "| reads", rng([r["C_reads"] for r in rs], "{:.0f}"))
    od = read("order")
    print("## order: mean cracked-set distance to the truth")
    for kind in ("oop", "ip", "chain"):
        for rule in ("main", "open"):
            rs = sel(od, kind=kind, rule=rule)
            if rs:
                print(kind, rule, len(rs), "| C4", f"{np.mean([r['d_c4'] for r in rs]):.2f}",
                      "| all at once", f"{np.mean([r['d_all'] for r in rs]):.2f}",
                      "| C4 worse in", sum(1 for r in rs if r["d_c4"] > r["d_all"]), "cases")
    print("## pairs")
    for r in read("pairs"):
        kb = r["B_knock_kN"]
        print(r["other"], r["geom"], int(r["h"]), "| knock C", f"{r['C_knock_kN'] / kb:.2f}",
              "C2", f"{r['C2_knock_kN'] / kb:.2f}", "main", f"{r['main_knock_kN'] / kb:.2f}",
              "| board C", f"{r['C_board'] / r['B_board']:.2f}", "| other B", f"{r['B_other']:.2f}",
              "C", f"{r['C_other'] / r['B_other']:.2f}", "C2", f"{r['C2_other'] / r['B_other']:.2f}",
              "main", f"{r['main_other'] / r['B_other']:.2f}")
    print("## ramp")
    for r in read("ramp"):
        print(r["case"], r["ramp"], f"{r['C_over_static']:.4f}", f"{r['B_over_static']:.4f}")


ITEMS["summary"] = item_summary


def c_costs(lat, cs, v0, real_factor, real_solve):
    """C's operations on one landing, its graph's factors scaled to a real part's counted factor:
    the first read (the intact factor cached from load) and each tick of the whole landing (a part
    whose graph changed since its last factor pays a new one in the tick)."""
    whole = factor_ops(range(lat.n), grid_pairs(lat, range(lat.n)))[0]
    scale = real_factor / whole
    fac = lambda nodes, graph: scale * factor_ops(nodes, [tuple(lat.ends[b]) for b in graph[1]])[0]
    solve = lambda nodes: SOLVES_A_PASS * real_solve * len(nodes) / lat.n
    cb = run_C(lat, plastic_patches(lat, cs, v0), v_rigid=v0, breaks=True)
    first = sum(solve(h["nodes"]) + h["csteps"] * ops_step_C(h["patches"]) +
                (fac(h["nodes"], h["graph"]) if i else 0.0) for i, h in enumerate(cb["hits"]))
    ct = run_Ctick(lat, cs, v0)
    per_tick, factored = {}, {cb["hits"][0]["graph"]}
    for tick, hits in ct["log"]:
        for nodes, npch, steps, graph in hits:
            o = solve(nodes) + steps * ops_step_C(npch)
            if graph not in factored:
                o += fac(nodes, graph)
                factored.add(graph)
            per_tick[tick] = per_tick.get(tick, 0.0) + o
    return first, len(cb["hits"]), max(per_tick.values(), default=0.0), len(per_tick)


def item_cost_hall():
    """hall_1 priced on bench sheets of its element's and its walls' size, the factors scaled to
    the counted ones: the element (49 chunks, 7 × 7) and the largest wall (67, 8 × 8 + 3)."""
    comps, els, joints = construction("hall_1")
    big = max(els, key=lambda e: len(e["chunks"]))
    cs_ = set(big["chunks"])
    ef, es, _ = factor_ops(list(cs_), [(a, b) for a, b, _ in joints if a in cs_ and b in cs_])
    walls = {}
    for e in els:
        walls.setdefault(e["component"], set()).update(e["chunks"])
    worst = max(walls.values(), key=lambda w: factor_ops(
        list(w), [(a, b) for a, b, _ in joints if a in w and b in w])[0])
    wf, ws, _ = factor_ops(list(worst), [(a, b) for a, b, _ in joints if a in worst and b in worst])
    rows = []
    for scale_name, n, f, s in (("element, 49 chunks", 7, ef, es), ("wall, 67 chunks", 8, wf, ws)):
        for layout in ("corner", "edge"):
            for surface in ("ground", "brick"):
                for h in (1, 3):
                    lat, cs, v0 = slab_case(n, "oop", layout, h, surface)
                    first, passes, tick_max, ticks = c_costs(lat, cs, v0, f, s)
                    rows.append([scale_name, layout, surface, h, f, s, first, passes, tick_max,
                                 ticks])
        print("cost_hall", scale_name, "done", flush=True)
    write("cost_hall", ["scale", "layout", "surface", "h", "factor_ops", "solve_ops",
                        "C_first_read_ops", "C_first_passes", "C_worst_tick_ops", "C_ticks"], rows)


ITEMS["cost_hall"] = item_cost_hall


def item_extras():
    """The checks the report adds: B with the corner or edge alone (the note's slab model); the
    tilt and low drops (9 × 9 out of plane, on the ground); the impulse each model hands across a
    two-sided contact (a board from 3 m, face down)."""
    rows = []
    f = lambda d: f"{d['cracked']}/{d['pieces']}/{d['share3']:.2f}"
    for n in (6, 12):
        for layout in ("corner", "edge"):
            for h in (1, 3):
                lat, cs, v0 = slab_case(n, "oop", layout, h, "ground")
                first = np.asarray(cs["gap"]) <= 1e-12
                rb = run_B(lat, sub_cs(cs, first), v0, breaks=True)
                rows.append(["first contacts alone", f"{n}x{n} oop {layout}", h, lat.nb,
                             f(crack_rows(lat, rb["alive"])), "", ""])
    for tilt in (3, 10, 20, 30):
        lat, cs, v0 = slab_case(9, "oop", "corner", 1, "ground", tilt=math.radians(tilt))
        rows.append([f"tilt {tilt} deg", "9x9 oop corner", 1, lat.nb,
                     f(crack_rows(lat, run_B(lat, cs, v0, breaks=True)["alive"])),
                     f(crack_rows(lat, run_B(lat, cs, v0, breaks=True, work=True)["alive"])),
                     f(crack_rows(lat, run_Ctick(lat, cs, v0)["alive"]))])
    for h in (0.1, 0.25, 0.5):
        for kind in ("oop", "ip"):
            lat, cs, v0 = slab_case(9, kind, "corner", h, "ground")
            rf = run_B(lat, cs, v0)
            rows.append([f"low drop, field {rf['field'].max():.1f}", f"9x9 {kind} corner", h, lat.nb,
                         f(crack_rows(lat, run_B(lat, cs, v0, breaks=True)["alive"])),
                         f(crack_rows(lat, run_B(lat, cs, v0, breaks=True, work=True)["alive"])),
                         f(crack_rows(lat, run_Ctick(lat, cs, v0)["alive"]))])
    for name in ("a board", "a free slab", "a standing wall"):
        board, Ga, other, Gb, fixed_b, k, v = pair_case(name, "face", 3)
        bodies, Gs, fixed = [board, other], [Ga, Gb], [None, fixed_b]
        c1 = run_C_pair(bodies, Gs, fixed, k, v)
        c2 = run_C_pair(bodies, Gs, fixed, k, v, nshapes=2)
        J = Joined(bodies)
        cs = contacts_of([rows_of(np.concatenate([Ga, Gb]))], np.array([k]))
        v0 = np.zeros(J.N)
        v0[1:board.N:3] = v
        pins = [J.offs[1] + d for d in sorted(fixed_b)] if fixed_b else ()
        rb = run_B(J, cs, v0, pinned=pins, tmax=0.06, every=10 ** 9)
        rows.append([f"impulse N s, m v {c1['m'] * v:.0f}", f"board on {name}", 3, "",
                     f"B {float(np.sum(rb['impulse'])):.0f} (60 ms)", f"C {c1['impulse']:.0f}",
                     f"C2 {c2['impulse']:.0f}"])
    write("extras", ["check", "case", "h", "joints", "B cracked/pieces/share3",
                     "Bw (or C)", "C tick (or C2)"], rows)


ITEMS["extras"] = item_extras

if __name__ == "__main__":
    for item in sys.argv[1:]:
        ITEMS[item]()
        sys.stdout.flush()
