"""The landing law's section 6 check (#436), kept as the short-hit check's base (#441). Game state
only: Overmatch's building-destruction model, a landing's static forms against a stepped model of
the lattice the kernel builds.

Run from the repository root: python3 .agents/scratch/short-hit-law-check-2026-12-16/landing_check.py PART...
PART: inputs, dt, 1 (parts 1 and 3), 2, 4, 5, 6.
Inputs come from their owners: assets/materials/materials.ron (rows Wood, Brick),
assets/ballistics/physical_laws.ron (gravity, the ground's contact data), the bakes wall_boards
and wall_brick_fine.
"""
import math
import pathlib
import re
import sys

import numpy as np

ROOT = next(p for p in pathlib.Path(__file__).resolve().parents
            if (p / "assets/materials/materials.ron").exists())
MATERIALS = (ROOT / "assets/materials/materials.ron").read_text()
LAWS = (ROOT / "assets/ballistics/physical_laws.ron").read_text()


def row(name):
    start = MATERIALS.index(f'"{name}": Hard(')
    return MATERIALS[start:MATERIALS.index('\n        "', start + 10)]


def value(text, key):
    m = re.search(rf"(?<![a-z_]){key}: (?:Some\()?\(\s*([-0-9.eE+]+)", text)
    assert m, key
    return float(m.group(1))


def law(key):
    return float(re.search(rf"{key}: \(([-0-9.eE+]+)", LAWS).group(1))


WOOD, BRICK = row("Wood"), row("Brick")
GRAV = law("gravity_mps2")
W = dict(E=value(WOOD, "youngs_modulus"), G=value(WOOD, "shear_modulus"),
         EL=value(WOOD, "along_grain_youngs_modulus"),
         ft=value(WOOD, "along_grain_tensile_strength"),
         fm=value(WOOD, "along_grain_bending_strength"),
         Gf=value(WOOD, "along_grain_fracture_energy"), coh=value(WOOD, "shear_cohesion"),
         Gii=value(WOOD, "shear_fracture_energy"), mu=value(WOOD, "friction"),
         rho=value(WOOD, "density"))
B = dict(E=value(BRICK, "youngs_modulus"), G=value(BRICK, "shear_modulus"),
         ft=value(BRICK, "tensile"), Gf=value(BRICK, "fracture_energy"),
         coh=value(BRICK, "shear_cohesion"), Gii=value(BRICK, "shear_fracture_energy"),
         rho=value(BRICK, "density"))


def plane_strain(E, G):
    """`substances::Compliance::of`: ν = E/2G − 1, c = (1 − ν²)/E."""
    nu = E / (2 * G) - 1
    return (1 - nu * nu) / E


C_WOOD, C_BRICK = plane_strain(W["E"], W["G"]), plane_strain(B["E"], B["G"])
C_GROUND = (1 - law("ground_poisson_ratio") ** 2) / law("ground_youngs_modulus_pa")


def bake(name):
    text = (ROOT / f"assets/constructions/{name}/{name}.construction.ron").read_text()
    elements = [(m.group(1), int(m.group(2)), int(m.group(3))) for m in re.finditer(
        r'Element\(name: "([^"]+)".*?chunks: \((\d+), (\d+)\)\)', text)]
    chunks = []
    for m in re.finditer(r"Chunk\(element: (\d+), material: (\d+), hull: \[(.*?)\], volume_m3: "
                         r"([-0-9.e]+), centroid: \(([^)]*)\), mass_kg: ([-0-9.e]+)\)", text):
        hull = np.array([[float(v) for v in p.split(",")]
                         for p in re.findall(r"\(([^()]*)\)", m.group(3))])
        chunks.append(dict(hull=hull, V=float(m.group(4)), m=float(m.group(6))))
    return elements, chunks, text


def boards():
    """wall_boards' boards: per board its lengths along the grain (x) as (x0, x1, m, V)."""
    elements, chunks, _ = bake("wall_boards")
    out = []
    for name, lo, hi in elements:
        if name.startswith("board_"):
            h = chunks[lo]["hull"]
            out.append(dict(name=name, tall=np.ptp(h[:, 1]), thin=np.ptp(h[:, 2]), lengths=sorted(
                (c["hull"][:, 0].min(), c["hull"][:, 0].max(), c["m"], c["V"])
                for c in chunks[lo:hi])))
    return out


def plinth_brick():
    """The plinth chunk holding the plinth's middle, as the slice's harness picks it."""
    elements, chunks, _ = bake("wall_boards")
    _, lo, hi = next(e for e in elements if e[0] == "plinth")
    xs = [(chunks[i]["hull"][:, 0].min(), chunks[i]["hull"][:, 0].max()) for i in range(lo, hi)]
    mid = 0.5 * (min(a for a, _ in xs) + max(b for _, b in xs))
    return next(chunks[i] for i, (a, b) in zip(range(lo, hi), xs) if a <= mid <= b)


def leaf_cell():
    """The fine leaf's cell side (DERIVED: face area over chunk count) and thickness."""
    _, chunks, text = bake("wall_brick_fine")
    hull = np.array([[float(v) for v in p.split(",")] for p in re.findall(
        r"\(([^()]*)\)", re.search(r'Element\(name: "leaf".*?hull: \[(.*?)\]', text).group(1))])
    span = np.ptp(hull, axis=0)
    return math.sqrt(span[0] * span[1] / len(chunks)), span[2], len(chunks)


def sphere_r(V):
    return (3 * np.asarray(V) / (4 * math.pi)) ** (1 / 3)


BOARDS = boards()
BRICK_CHUNK = plinth_brick()
ON_BRICK = (C_BRICK, float(sphere_r(BRICK_CHUNK["V"])))
ON_GROUND = (C_GROUND, None)
ON_BOARD = (C_WOOD, None)  # radius filled per contact
INSET = 0.125  # ASSUMED: a brick under each end, its centre this far in from the end (m).
SHARED = 0.0625  # ASSUMED: a shared brick's two patches, this far either side of the seam (m).
DT = 0.1  # Resolution: the step over the fastest period's ω (checked by part `dt`).
PASSES = 16  # the landing's pass cap (crumble).


# ---------------------------------------------------------------- the forms

def hertz_k(c_a, r_a, c_b, r_b):
    """`4/3 E* √R` (contact_law::hertz)."""
    return 4 / 3 / (c_a + c_b) * math.sqrt(1 / sum(1 / r for r in (r_a, r_b) if r))


def hertz_peak(m, v, k):
    """Hertz's peak alone: ½ m v² = (2/5) P (P/k)^(2/3)."""
    return k ** 0.4 * (1.25 * m * v * v) ** 0.6


def series_peak(m, v, k, C):
    """The slice's closure (contact_law::peak_force): ½ m v² = (2/5) P (P/k)^(2/3) + ½ C P²."""
    E = 0.5 * m * v * v
    lo, hi = 0.0, hertz_peak(m, v, k)
    for _ in range(100):
        P = 0.5 * (lo + hi)
        lo, hi = (lo, P) if 0.4 * P * (P / k) ** (2 / 3) + 0.5 * C * P * P > E else (P, hi)
    return lo


def Lam(r):
    """The root of λ^(5/3) + r λ² = 1 in (0, 1] (the law note's Λ)."""
    lo, hi = 0.0, 1.0
    for _ in range(100):
        x = 0.5 * (lo + hi)
        lo, hi = (lo, x) if x ** (5 / 3) + r * x * x > 1 else (x, hi)
    return lo


# ---------------------------------------------------------------- a board as the kernel builds it

class Chain:
    """Rigid lengths along x joined by the kernel's hinges (bondsolve::joint_edge): axial E_L A/s,
    shear G A/s, bending E_L I/s, s the centroid spacing. Planar, per node (u, w, θ): w the
    blow's transverse way, a point at x moving w + θ (x − x_node)."""

    def __init__(self, lengths, tall, thin, geometry):
        x0, x1, m, V = (np.array(a, float) for a in zip(*lengths))
        self.x0, self.x1, self.m, self.V, self.n = x0, x1, m, V, len(m)
        self.x = 0.5 * (x0 + x1)
        self.A = tall * thin
        d = thin if geometry == "face" else tall
        self.c, self.I = d / 2, self.A * d * d / 12
        self.own = 0.4 * m * sphere_r(V) ** 2  # the kernel's (Chunk::intrinsic_inertia)
        self.J = m * ((x1 - x0) ** 2 + d * d) / 12  # a rigid length's own, for the stepped model
        self.mass = m.sum()
        self.xcm = (m * self.x).sum() / self.mass
        self.Irigid = (self.J + m * (self.x - self.xcm) ** 2).sum()
        nh, N = self.n - 1, 3 * self.n
        self.Bu, self.Bw, self.Bt = (np.zeros((nh, N)) for _ in range(3))
        for h in range(nh):
            xh = x1[h]
            self.Bu[h, 3 * h + 3], self.Bu[h, 3 * h] = 1, -1
            self.Bw[h, 3 * h + 4], self.Bw[h, 3 * h + 5] = 1, xh - self.x[h + 1]
            self.Bw[h, 3 * h + 1], self.Bw[h, 3 * h + 2] = -1, -(xh - self.x[h])
            self.Bt[h, 3 * h + 5], self.Bt[h, 3 * h + 2] = 1, -1
        s = np.diff(self.x)
        self.kn, self.ks, self.kr = W["EL"] * self.A / s, W["G"] * self.A / s, W["EL"] * self.I / s
        self.Kh = np.array([self.kn[h] * np.outer(self.Bu[h], self.Bu[h])
                            + self.ks[h] * np.outer(self.Bw[h], self.Bw[h])
                            + self.kr[h] * np.outer(self.Bt[h], self.Bt[h]) for h in range(nh)])
        self.K = self.Kh.sum(axis=0) if nh else np.zeros((N, N))

    def g(self, x, direction="w"):
        """A blow's unit load at x (transverse, or along the board for 'u'), per node."""
        i = int(np.clip(np.searchsorted(self.x1, x), 0, self.n - 1))
        out = np.zeros(3 * self.n)
        if direction == "u":
            out[3 * i] = 1
        else:
            out[3 * i + 1], out[3 * i + 2] = 1, x - self.x[i]
        return out

    def radius(self, x):
        return float(sphere_r(self.V[int(np.clip(np.searchsorted(self.x1, x), 0, self.n - 1))]))

    def framed(self, f):
        """Loads less the rigid acceleration, with the kernel's own inertia (Kernel::hold)."""
        r = self.x - self.xcm
        alpha = (f[2::3] + r * f[1::3]).sum() / (self.own + self.m * r * r).sum()
        F = f.copy()
        F[0::3] -= self.m * f[0::3].sum() / self.mass
        F[1::3] -= self.m * (f[1::3].sum() / self.mass + alpha * r)
        F[2::3] -= self.own * alpha
        return F

    def field(self, f):
        q = np.zeros(3 * self.n)
        if self.n > 1:
            q[3:] = np.linalg.solve(self.K[3:, 3:], self.framed(f)[3:])
        return q

    def strain(self, f):
        return 0.5 * self.framed(f) @ self.field(f) if self.n > 1 else 0.0

    def compliance(self, x, direction="w"):
        return 2 * self.strain(self.g(x, direction))

    def overloads(self, q, alive=None):
        """Per hinge: the code's tension and shear verdicts (bondsolve::Traction::tension,
        JointStrength), demand over capacity, the larger of the two."""
        pull = self.kn * (self.Bu @ q) / self.A
        bend = np.abs(self.kr * (self.Bt @ q)) * self.c / self.I
        tension = np.maximum(pull, 0) + W["ft"] / W["fm"] * (np.minimum(pull, 0) + bend)
        shear = np.abs(self.ks * (self.Bw @ q)) / self.A
        over = np.maximum(tension / W["ft"], shear / (W["coh"] + W["mu"] * np.maximum(-pull, 0)))
        return over if alive is None else np.where(alive, over, 0.0)

    def mode1(self):
        """The free chain's first elastic mode (rad/s), the rigid lengths' own inertia."""
        M = np.repeat(self.m, 3)
        M[2::3] = self.J
        s = 1 / np.sqrt(M)
        w2 = np.linalg.eigvalsh(s[:, None] * self.K * s[None, :])
        return math.sqrt(max(w2[3], 0)) if self.n > 1 else math.inf


class Rigid:
    """A free rigid block: one node, no hinges."""

    def __init__(self, m, V):
        self.n, self.m, self.V, self.mass = 1, np.array([m]), np.array([V]), m
        self.J = 0.4 * self.m * sphere_r(V) ** 2
        self.K = np.zeros((3, 3))

    def g(self, x, direction="w"):
        out = np.zeros(3)
        out[0 if direction == "u" else 1] = 1
        return out

    def radius(self, x):
        return float(sphere_r(self.V[0]))

    def compliance(self, x, direction="w"):
        return 0.0


def window(board, lo, hi):
    """A board's lengths clipped to [lo, hi], each keeping its share of mass and volume."""
    out = []
    for x0, x1, m, V in board["lengths"]:
        a, b = max(x0, lo), min(x1, hi)
        if b - a > 1e-6:
            out.append((a, b, m * (b - a) / (x1 - x0), V * (b - a) / (x1 - x0)))
    return out


# ---------------------------------------------------------------- the stepped model

def rigid_velocity(body, vb):
    if body.n == 1:
        return vb
    r = body.x - body.xcm
    Om = (body.J * vb[2::3] + body.m * r * vb[1::3]).sum() / body.Irigid
    out = np.empty_like(vb)
    out[0::3] = (body.m * vb[0::3]).sum() / body.mass
    out[1::3] = (body.m * vb[1::3]).sum() / body.mass + Om * r
    out[2::3] = Om
    return out


def step(bodies, contacts, v0, watch=(), breaks=False, tmax=3.0, dt_factor=DT):
    """Symplectic Euler over the bodies' nodes; contacts (G, k) are Hertz springs, push only, G
    the indentation over every freedom. Runs the whole stop: until every contact is open and the
    bodies, as rigid wholes, separate at every contact. Watched chains (body indices) report each
    hinge's largest overload; with `breaks`, a hinge past strength snaps (its edge leaves K)."""
    sizes = [3 * b.n for b in bodies]
    offs = [int(o) for o in np.cumsum([0] + sizes[:-1])]
    N = sum(sizes)
    K, M = np.zeros((N, N)), np.zeros(N)
    for b, o, s in zip(bodies, offs, sizes):
        K[o:o + s, o:o + s] = b.K
        M[o:o + s:3], M[o + 1:o + s:3], M[o + 2:o + s:3] = b.m, b.m, b.J
    Gm, kh = np.array([g for g, _ in contacts]), np.array([k for _, k in contacts])
    Minv = 1 / M
    total, vmax = sum(b.mass for b in bodies), np.abs(v0).max()
    Kc = K.copy()
    for g, k in contacts:
        Kc += 1.5 * k ** (2 / 3) * (1.2 * hertz_peak(total, vmax, k)) ** (1 / 3) * np.outer(g, g)
    s = np.sqrt(Minv)
    dt = dt_factor / math.sqrt(np.linalg.eigvalsh(s[:, None] * Kc * s[None, :]).max())
    # After the stop the member still swings: run on one period of its slowest elastic mode.
    modes = np.linalg.eigvalsh(s[:, None] * K * s[None, :])
    modes = modes[modes > 1e-9 * max(modes.max(), 1e-300)]
    swing = 2 * math.pi / math.sqrt(modes.min()) if modes.size else 0.0
    settle = None
    nc = len(contacts)
    q, v = np.zeros(N), np.array(v0, float)
    out = dict(peak=np.zeros(nc), first=np.zeros(nc), t_peak=np.zeros(nc), touch=np.full(nc, np.nan),
               opened=np.full(nc, np.nan), later=np.zeros(nc), u_max=0.0, t_u=0.0,
               at_peak=None, snaps=[], dt=dt, ended=False)
    alive = {bi: np.ones(bodies[bi].n - 1, bool) for bi in watch}
    worst = {bi: np.zeros(bodies[bi].n - 1) for bi in watch}
    total_peak, t, i = 0.0, 0.0, 0
    while t < tmax:
        d = Gm @ q
        P = kh * np.maximum(d, 0) ** 1.5
        inner = K @ q
        u = 0.5 * q @ inner
        if u > out["u_max"]:
            out["u_max"], out["t_u"] = u, t
        up = P > out["peak"]
        if up.any():
            out["peak"] = np.where(up, P, out["peak"])
            out["t_peak"] = np.where(up, t, out["t_peak"])
        if P.sum() > total_peak:
            total_peak = P.sum()
            out["at_peak"] = (t, P.copy(), d.copy(), u)
        out["first"] = np.where(np.isnan(out["opened"]), np.maximum(out["first"], P), out["first"])
        new = np.isnan(out["touch"]) & (d > 0)
        out["touch"][new] = t
        shut = ~np.isnan(out["touch"]) & np.isnan(out["opened"]) & (d <= 0)
        out["opened"][shut] = t
        if out["snaps"]:
            out["later"] = np.maximum(out["later"], P)
        for bi in watch:
            o, body = offs[bi], bodies[bi]
            over = body.overloads(q[o:o + sizes[bi]], alive[bi])
            worst[bi] = np.maximum(worst[bi], over)
            if breaks:
                for h in np.nonzero(over > 1)[0]:
                    alive[bi][h] = False
                    K[o:o + sizes[bi], o:o + sizes[bi]] -= body.Kh[h]
                    out["snaps"].append((t, bi, int(h)))
        v += Minv * (-inner - Gm.T @ P) * dt
        q += v * dt
        t += dt
        i += 1
        if settle is not None:
            if (d > 0).any():
                settle = None  # it struck again: the stop is not over
            elif t >= settle:
                out["ended"] = True
                break
        elif i % 20 == 0 and not np.isnan(out["touch"]).all() and (d <= 0).all():
            vr = np.concatenate([rigid_velocity(b, v[o:o + s])
                                 for b, o, s in zip(bodies, offs, sizes)])
            if (Gm @ vr <= 0).all():
                out["t_stop"] = t
                settle = t + swing
    out.update(t=t, worst=worst, alive=alive, q=q, v=v, K=K, swing=swing)
    return out


# ---------------------------------------------------------------- the layouts

def speed(h):
    return math.sqrt(2 * GRAV * h)


def patch(body, x, direction, J, v, against):
    c_other, r_other = against
    return dict(x=x, d=direction, J=J, v=v, c_other=c_other,
                k=hertz_k(C_WOOD, body.radius(x), c_other, r_other))


def rigid_impulses(ch, xs, v):
    """The rigid board's impulses at transverse contacts xs, each contact point stopped."""
    r = np.array(xs) - ch.xcm
    return np.linalg.solve(1 / ch.mass + np.outer(r, r) / ch.Irigid, np.full(len(xs), v))


def landing(b, name, geometry, h, lengths=None):
    """The board's chain, its patches and its initial velocities for one layout."""
    v = speed(h)
    if name == "shared brick":
        seams = [l[1] for l in b["lengths"][:-1]]
        mid = 0.5 * (b["lengths"][0][0] + b["lengths"][-1][1])
        s = min(seams, key=lambda x: abs(x - mid))
        k = seams.index(s)
        half = min(s - b["lengths"][k][0], b["lengths"][k + 1][1] - s)
        lengths = window(b, s - half, s + half)
    ch = Chain(lengths or b["lengths"], b["tall"], b["thin"], geometry)
    lo, hi = ch.x0.min(), ch.x1.max()
    mid = 0.5 * (lo + hi)
    v0 = np.zeros(3 * ch.n)
    v0[1::3] = v
    if name == "middle":
        ps = [patch(ch, mid, "w", ch.mass * v, v, ON_BRICK)]
    elif name == "middle, ground":
        ps = [patch(ch, mid, "w", ch.mass * v, v, ON_GROUND)]
    elif name == "two ends":
        xs = [lo + INSET, hi - INSET]
        ps = [patch(ch, x, "w", j, v, ON_BRICK) for x, j in zip(xs, rigid_impulses(ch, xs, v))]
    elif name == "flat":
        ps = [patch(ch, x, "w", m * v, v, ON_GROUND) for x, m in zip(ch.x, ch.m)]
    elif name == "shared brick":
        xs = [mid - SHARED, mid + SHARED]
        ps = [patch(ch, x, "w", j, v, ON_BRICK) for x, j in zip(xs, rigid_impulses(ch, xs, v))]
    elif name == "end+face":
        u = v / math.sqrt(2)
        v0[0::3], v0[1::3] = u, u
        ps = [patch(ch, lo, "u", ch.mass * u, u, ON_GROUND),
              patch(ch, mid, "w", ch.mass * u, u, ON_BRICK)]
    return ch, ps, v0


def load(body, ps, forces):
    return sum(F * body.g(p["x"], p["d"]) for F, p in zip(forces, ps))


def static_field(ch, ps, forces):
    """The largest hinge overload of the kernel's static field under the patches' forces."""
    return ch.overloads(ch.field(load(ch, ps, forces))).max() if ch.n > 1 else 0.0


def forms(ch, ps):
    """Main (Hertz alone), A (the slice: each patch alone through C_ii) and C (one λ a part)."""
    main = np.array([hertz_peak(p["J"] / p["v"], p["v"], p["k"]) for p in ps])
    A = np.array([series_peak(p["J"] / p["v"], p["v"], p["k"], ch.compliance(p["x"], p["d"]))
                  for p in ps])
    E = sum(0.5 * p["J"] * p["v"] for p in ps)
    r = ch.strain(load(ch, ps, main)) / E
    lam = Lam(r)
    return dict(main=main, A=A, C=lam * main, r=r, lam=lam, E=E)


def case(b, name, geometry, h, lengths=None, breaks=False):
    ch, ps, v0 = landing(b, name, geometry, h, lengths)
    f = forms(ch, ps)
    run = step([ch], [(ch.g(p["x"], p["d"]), p["k"]) for p in ps], v0,
               watch=[0] if ch.n > 1 else [], breaks=breaks)
    f.update(ch=ch, ps=ps, run=run, st=run["peak"],
             field=dict(A=static_field(ch, ps, f["A"]), C=static_field(ch, ps, f["C"]),
                        main=static_field(ch, ps, f["main"]),
                        st=run["worst"][0].max() if ch.n > 1 else 0.0))
    return f


# ---------------------------------------------------------------- reporting helpers

def rng(a, digits=3):
    a = np.asarray(a, float)
    a = a[np.isfinite(a)]
    if a.size == 0:
        return "-"
    lo, hi = f"{a.min():.{digits}g}", f"{a.max():.{digits}g}"
    return lo if lo == hi else f"{lo} to {hi}"


def nearer(x, reads):
    """The read whose log distance to x is least; '=' where the reads coincide."""
    vals = list(reads.values())
    if max(vals) / min(vals) < 1.0001:
        return "="
    return min(reads, key=lambda k: abs(math.log(x / reads[k])))


def tally(votes):
    return ", ".join(f"{k} {votes.count(k)}" for k in sorted(set(votes)))


HEIGHTS = (1, 2, 3)


def part1():
    print("\n## Parts 1 and 3 (forces kN, field = largest hinge overload; ranges over 12 boards)")
    print("| layout | geom | h | patch | main | A | C | stepped | A/C | st/C | nearer, force | "
          "field A | field C | field st | nearer, field |")
    print("|---" * 15 + "|")
    budget = []
    for name in ["middle", "two ends", "flat", "shared brick", "end+face", "middle, ground"]:
        for geometry in ["face", "edge"]:
            for h in HEIGHTS:
                runs = [case(b, name, geometry, h) for b in BOARDS]
                groups = [("end", 0), ("face", 1)] if name == "end+face" else [("each", None)]
                for label, idx in groups:
                    pick = (lambda a: np.asarray(a)) if idx is None else (lambda a, i=idx: a[i:i + 1])
                    cat = lambda k: np.concatenate([pick(f[k]) for f in runs]) / 1e3
                    m, A, C, S = cat("main"), cat("A"), cat("C"), cat("st")
                    force = [nearer(s, dict(A=a, C=c)) for s, a, c in zip(S, A, C)]
                    fld = [nearer(f["field"]["st"], dict(A=f["field"]["A"], C=f["field"]["C"]))
                           for f in runs if f["field"]["st"] > 0]
                    print(f"| {name} | {geometry} | {h} | {label} | {rng(m)} | {rng(A)} | {rng(C)} "
                          f"| {rng(S)} | {rng(A / C)} | {rng(S / C)} | {tally(force)} "
                          f"| {rng([f['field']['A'] for f in runs])} "
                          f"| {rng([f['field']['C'] for f in runs])} "
                          f"| {rng([f['field']['st'] for f in runs])} | {tally(fld)} |")
                budget.append((name, geometry, h, runs))
    print("\n## Part 3: the budget (fractions of the landing's energy E)")
    print("| layout | geom | h | split | B contact λ^(5/3)·split | B member λ²r | stepped contact, "
          "at the force peak | stepped member, at the force peak | stepped member, at its "
          "largest | nearer (largest) |")
    print("|---" * 10 + "|")
    for name, geometry, h, runs in budget:
        if h == 2:
            continue
        rows = []
        for f in runs:
            split = np.array([C_WOOD / (C_WOOD + p["c_other"]) for p in f["ps"]])
            t, P, d, u = f["run"]["at_peak"]
            cterm = sum(p["J"] * p["v"] / 2 * f["lam"] ** (5 / 3) * s
                        for p, s in zip(f["ps"], split)) / f["E"]
            contact = (0.4 * P * np.maximum(d, 0) * split).sum() / f["E"]
            mshare = f["run"]["u_max"] / f["E"]
            sp = (split * [p["J"] * p["v"] for p in f["ps"]]).sum() / (2 * f["E"])
            rows.append((sp, cterm, f["lam"] ** 2 * f["r"], contact, u / f["E"], mshare,
                         nearer(mshare, {"split": sp, "λ²r": f["lam"] ** 2 * f["r"]})
                         if mshare > 0 else "none"))
        a = np.array([r[:6] for r in rows])
        print(f"| {name} | {geometry} | {h} | {rng(a[:, 0])} | {rng(a[:, 1])} | {rng(a[:, 2])} "
              f"| {rng(a[:, 3])} | {rng(a[:, 4])} | {rng(a[:, 5])} | {tally([r[6] for r in rows])} |")


def part2():
    print("\n## Part 2: two sides (forces kN; field = largest hinge overload of the falling board P)")
    print("| case | h | main | one-sided P | one-sided Q | two-sided | stepped | nearer, force | "
          "field P: one-sided P / two-sided / stepped | field Q: one-sided Q / two-sided / stepped "
          "| nearer, field |")
    print("|---" * 11 + "|")
    for kind in ["boards crossing", "board on a free block"]:
        for h in HEIGHTS:
            rows = []
            for k, b in enumerate(BOARDS):
                v = speed(h)
                P_ = Chain(b["lengths"], b["tall"], b["thin"], "face")
                xP = 0.5 * (P_.x0.min() + P_.x1.max())
                if kind == "boards crossing":
                    c = BOARDS[(k + 1) % len(BOARDS)]
                    Q = Chain(c["lengths"], c["tall"], c["thin"], "face")
                    xQ = 0.5 * (Q.x0.min() + Q.x1.max())
                    kh = hertz_k(C_WOOD, P_.radius(xP), C_WOOD, Q.radius(xQ))
                else:
                    Q, xQ = Rigid(BRICK_CHUNK["m"], BRICK_CHUNK["V"]), 0.0
                    kh = hertz_k(C_WOOD, P_.radius(xP), C_BRICK, Q.radius(0))
                mu = P_.mass * Q.mass / (P_.mass + Q.mass)
                e, p = 0.5 * mu * v * v, hertz_peak(mu, v, kh)
                rP = 0.5 * P_.compliance(xP) * p * p / e
                rQ = 0.5 * Q.compliance(xQ) * p * p / e
                one_P, one_Q, two = Lam(rP) * p, Lam(rQ) * p, Lam(rP + rQ) * p
                gP, gQ = P_.g(xP), Q.g(xQ)
                v0 = np.zeros(3 * (P_.n + Q.n))
                v0[1:3 * P_.n:3] = v
                watch = [0, 1] if isinstance(Q, Chain) else [0]
                run = step([P_, Q], [(np.concatenate([gP, -gQ]), kh)], v0, watch=watch)
                fP = lambda F: P_.overloads(P_.field(F * gP)).max()
                fQ = (lambda F: Q.overloads(Q.field(F * gQ)).max()) if len(watch) == 2 else None
                rows.append(dict(main=p, oneP=one_P, oneQ=one_Q, two=two, st=run["peak"][0],
                                 fP=(fP(one_P), fP(two), run["worst"][0].max()),
                                 fQ=(fQ(one_Q), fQ(two), run["worst"][1].max()) if fQ else None))
            g = lambda key: np.array([r[key] for r in rows]) / 1e3
            force = [nearer(r["st"], {"one P": r["oneP"], "one Q": r["oneQ"], "two": r["two"]})
                     for r in rows]
            field = [nearer(r["fP"][2], {"one P": r["fP"][0], "two": r["fP"][1]}) for r in rows]
            if rows[0]["fQ"]:
                field += [nearer(r["fQ"][2], {"one Q": r["fQ"][0], "two": r["fQ"][1]}) for r in rows]
            fq = (" / ".join(rng([r["fQ"][i] for r in rows]) for i in range(3))
                  if rows[0]["fQ"] else "-")
            print(f"| {kind} | {h} | {rng(g('main'))} | {rng(g('oneP'))} | {rng(g('oneQ'))} "
                  f"| {rng(g('two'))} | {rng(g('st'))} | {tally(force)} "
                  f"| {' / '.join(rng([r['fP'][i] for r in rows]) for i in range(3))} | {fq} "
                  f"| {tally(field)} |")


def part5():
    print("\n## Part 5: a fragment's share (the struck fragment's later peak, kN)")
    print("| geom | h | snapped | first snap ms | contact ends ms | m_f/M | whole's closure F "
          "| F·m_f/M | F·(m_f/M)^(3/5) | F·√((m_f/M)(C/C_f)) | closure on the fragment | stepped "
          "later peak |")
    print("|---" * 12 + "|")
    for geometry in ["face", "edge"]:
        for h in (2, 3):
            rows = []
            for b in BOARDS:
                f = case(b, "middle", geometry, h, breaks=True)
                run, ch, p = f["run"], f["ch"], f["ps"][0]
                if not run["snaps"]:
                    rows.append(None)
                    continue
                alive = run["alive"][0]
                struck = int(np.clip(np.searchsorted(ch.x1, p["x"]), 0, ch.n - 1))
                lo = hi = struck
                while lo > 0 and alive[lo - 1]:
                    lo -= 1
                while hi < ch.n - 1 and alive[hi]:
                    hi += 1
                frag = Chain([(ch.x0[i], ch.x1[i], ch.m[i], ch.V[i]) for i in range(lo, hi + 1)],
                             b["tall"], b["thin"], geometry)
                share = frag.mass / ch.mass
                Cw, Cf = ch.compliance(p["x"]), frag.compliance(p["x"])
                F = f["C"][0]
                own = series_peak(frag.mass, p["v"], p["k"], Cf)
                rows.append((len(run["snaps"]), run["snaps"][0][0] * 1e3,
                             run["opened"][0] * 1e3, share, F, F * share, F * share ** 0.6,
                             F * math.sqrt(share * Cw / Cf) if Cf > 0 else math.inf, own,
                             run["later"][0]))
            got = np.array([r for r in rows if r is not None])
            if got.size == 0:
                print(f"| {geometry} | {h} | 0 of 12 | - | - | - | - | - | - | - | - | - |")
                continue
            kn = lambda i: rng(got[:, i] / 1e3)
            print(f"| {geometry} | {h} | {len(got)} of 12, {rng(got[:, 0])} hinges "
                  f"| {rng(got[:, 1])} | {rng(got[:, 2])} | {rng(got[:, 3])} | {kn(4)} | {kn(5)} "
                  f"| {kn(6)} | {kn(7)} | {kn(8)} | {kn(9)} |")


def band():
    """A/C over two ends and a shared brick: the band the forms differ by (static only)."""
    out = []
    for name in ["two ends", "shared brick"]:
        for geometry in ["face", "edge"]:
            for h in HEIGHTS:
                for b in BOARDS:
                    ch, ps, _ = landing(b, name, geometry, h)
                    f = forms(ch, ps)
                    out.extend(f["A"] / f["C"])
    return np.array(out)


def part6():
    ac = band()
    print(f"\n## Part 6: static closure against the stepped peak (A = C at one patch)\n"
          f"The forms' band, A/C over two ends and a shared brick: {rng(ac)}")
    print("| length m | geom | lengths | first mode rad/s | contact ms | closure kN | stepped kN "
          "| stepped/closure | field closure | field stepped | field stepped/closure |")
    print("|---" * 11 + "|")
    for L in (2, 4, 6, 8):
        for geometry in ["face", "edge"]:
            rows = []
            for b in BOARDS:
                mid = 0.5 * (b["lengths"][0][0] + b["lengths"][-1][1])
                lengths = window(b, mid - L / 2, mid + L / 2)
                for h in HEIGHTS:
                    f = case(b, "middle", geometry, h, lengths=lengths)
                    run = f["run"]
                    rows.append((f["ch"].n, f["ch"].mode1(),
                                 (run["opened"][0] - run["touch"][0]) * 1e3, f["C"][0] / 1e3,
                                 f["st"][0] / 1e3, f["st"][0] / f["C"][0], f["field"]["C"],
                                 f["field"]["st"],
                                 f["field"]["st"] / f["field"]["C"] if f["field"]["C"] else np.nan))
            a = np.array(rows)
            print(f"| {L} | {geometry} | {rng(a[:, 0])} | {rng(a[:, 1])} | {rng(a[:, 2])} "
                  f"| {rng(a[:, 3])} | {rng(a[:, 4])} | {rng(a[:, 5])} | {rng(a[:, 6])} "
                  f"| {rng(a[:, 7])} | {rng(a[:, 8])} |")


def part_dt():
    print("\n## Step check: peaks and the worst overload against the step's factor")
    for name, geometry in [("middle", "face"), ("middle", "edge"), ("two ends", "face"),
                           ("flat", "face"), ("end+face", "face")]:
        for factor in (0.2, 0.1, 0.05):
            ch, ps, v0 = landing(BOARDS[0], name, geometry, 3)
            run = step([ch], [(ch.g(p["x"], p["d"]), p["k"]) for p in ps], v0, watch=[0],
                       dt_factor=factor)
            print(name, geometry, factor, f"dt {run['dt']:.2e} s", "peaks kN",
                  np.round(run["peak"] / 1e3, 3), f"worst {run['worst'][0].max():.4f}",
                  f"ended {run['ended']} at {run['t'] * 1e3:.0f} ms",
                  "contact ms", np.round((run["opened"] - run["touch"]) * 1e3, 3))


# ---------------------------------------------------------------- part 4: the sheet

CELL, LEAF_T, LEAF_CHUNKS = leaf_cell()


class Sheet:
    """n × n brick cells of the fine leaf's size, out of plane: per cell (w, sx, sy), sx and sy
    its slopes. A joint has the kernel's edge: slip G A/a, bending E (A t²/12)/a, twist
    G A (a² + t²)/12 / a, with a the centroid spacing and A = a t its face."""

    def __init__(self, n=6):
        a, t = CELL, LEAF_T
        self.n, self.a, self.t = n, a, t
        self.pos = np.array([(i * a, j * a) for j in range(n) for i in range(n)], float)
        Vc = a * a * t
        self.m = np.full(n * n, B["rho"] * Vc)
        self.own = 0.4 * self.m * sphere_r(Vc) ** 2
        self.joints = ([(j * n + i, j * n + i + 1, 0) for j in range(n) for i in range(n - 1)]
                       + [(j * n + i, (j + 1) * n + i, 1) for j in range(n - 1) for i in range(n)])
        nj, N = len(self.joints), 3 * n * n
        self.Bs, self.Bb, self.Bt = (np.zeros((nj, N)) for _ in range(3))
        for k, (c1, c2, ax) in enumerate(self.joints):
            along, across = 1 + ax, 2 - ax
            self.Bs[k, 3 * c2], self.Bs[k, 3 * c2 + along] = 1, -a / 2
            self.Bs[k, 3 * c1], self.Bs[k, 3 * c1 + along] = -1, -a / 2
            self.Bb[k, 3 * c2 + along], self.Bb[k, 3 * c1 + along] = 1, -1
            self.Bt[k, 3 * c2 + across], self.Bt[k, 3 * c1 + across] = 1, -1
        self.A = a * t
        self.ks, self.kr = B["G"] * self.A / a, B["E"] * self.A / a * t * t / 12
        self.polar = (a * a + t * t) / 12
        self.kt = self.ks * self.polar
        self.Kj = np.array([self.ks * np.outer(self.Bs[k], self.Bs[k])
                            + self.kr * np.outer(self.Bb[k], self.Bb[k])
                            + self.kt * np.outer(self.Bt[k], self.Bt[k]) for k in range(nj)])
        self.work = {"tension": self.A * B["Gf"], "shear": self.A * B["Gii"]}

    def parts(self, cracked):
        parent = list(range(self.n * self.n))

        def root(c):
            while parent[c] != c:
                parent[c] = parent[parent[c]]
                c = parent[c]
            return c

        for k, (c1, c2, _) in enumerate(self.joints):
            if k not in cracked:
                parent[root(c1)] = root(c2)
        return [root(c) for c in range(self.n * self.n)]

    def solve(self, F, cracked, model):
        """The field under out-of-plane loads F (N a cell), each part framed by its own rigid
        acceleration and gauged at its first cell. Model 'open': a crack opens its joint (the
        note's premise). Model 'kernel': a crack between cells of one part keeps its edge, as
        the kernel's push-only edge at bulk stiffness does under bending that pulls nothing."""
        part = self.parts(cracked)
        edges = [k for k, (c1, c2, _) in enumerate(self.joints)
                 if k not in cracked or (model == "kernel" and part[c1] == part[c2])]
        K = self.Kj[edges].sum(axis=0)
        q = np.zeros(3 * self.n * self.n)
        for p in set(part):
            cells = [c for c in range(self.n * self.n) if part[c] == p]
            if len(cells) == 1:
                continue
            m, own = self.m[cells], self.own[cells]
            dx, dy = (self.pos[cells] - (m[:, None] * self.pos[cells]).sum(0) / m.sum()).T
            Mr = np.array([[m.sum(), (m * dx).sum(), (m * dy).sum()],
                           [(m * dx).sum(), (m * dx * dx + own).sum(), (m * dx * dy).sum()],
                           [(m * dy).sum(), (m * dx * dy).sum(), (m * dy * dy + own).sum()]])
            Fw = F[cells]
            a0, bx, by = np.linalg.solve(Mr, [Fw.sum(), (Fw * dx).sum(), (Fw * dy).sum()])
            framed = np.zeros(3 * len(cells))
            framed[0::3] = Fw - m * (a0 + bx * dx + by * dy)
            framed[1::3] = -own * bx
            framed[2::3] = -own * by
            dofs = np.array([3 * c + d for c in cells for d in range(3)])
            g = dofs[3:]
            q[g] = np.linalg.solve(K[np.ix_(g, g)], framed[3:])
        return q

    def failures(self, F, cracked, model):
        """Uncracked joints past strength, most overloaded first: (overload, joint, work)."""
        q = self.solve(F, cracked, model)
        bend = np.abs(self.kr * (self.Bb @ q)) * (self.t / 2) / (self.a * self.t ** 3 / 12)
        tw = np.abs(self.kt * (self.Bt @ q)) / (self.A * self.polar)
        shear = np.hypot(self.t / 2 * tw, np.abs(self.ks * (self.Bs @ q)) / self.A + self.a / 2 * tw)
        over_t, over_s = bend / B["ft"], shear / B["coh"]
        out = [(max(over_t[k], over_s[k]), k,
                self.work["tension" if over_t[k] >= over_s[k] else "shear"])
               for k in range(len(self.joints)) if k not in cracked and max(over_t[k], over_s[k]) > 1]
        return sorted(out, reverse=True)

    def sequence(self, F, budget, how, model):
        """Cracks committed until none is past strength or the budget cannot pay the next. The
        truth commits one a solve; the wait, a pass's failures sharing no cell with one it has
        committed; all at once, a pass's every failure. Batches stop at PASSES."""
        cracked, spent, passes = set(), 0.0, 0
        while True:
            fails = self.failures(F, cracked, model)
            if not fails:
                break
            if how == "truth":
                o, k, w = fails[0]
                if spent + w > budget:
                    break
                cracked.add(k)
                spent += w
                continue
            passes += 1
            used, stop, any_ = set(), False, False
            for o, k, w in fails:
                c1, c2, _ = self.joints[k]
                if how == "wait" and (c1 in used or c2 in used):
                    continue
                if spent + w > budget:
                    stop = True
                    break
                cracked.add(k)
                spent += w
                any_ = True
                used |= {c1, c2}
            if stop or not any_ or passes >= PASSES:
                break
        return frozenset(cracked), passes


def part4():
    sheet = Sheet()
    n = sheet.n
    fields = {"corner": [(0, 0)], "edge": [(2, 0)], "centre": [(2, 2)],
              "two corners": [(0, 0), (n - 1, n - 1)], "an edge's line": [(i, 0) for i in range(n)]}
    print(f"\n## Part 4: the sequence on a {n} x {n} sheet, cell {CELL:.4f} m, t {LEAF_T} m "
          f"(the fine leaf's {LEAF_CHUNKS} chunks); crack work: {sheet.work}")
    print("| model | field | first overloaded | budget (tension cracks) | truth | wait | all at once "
          "| d(wait, truth) | d(all, truth) | passes wait / all |")
    print("|---" * 10 + "|")
    summary = {}
    for model in ["open", "kernel"]:
        for name, cells in fields.items():
            unit = np.zeros(n * n)
            for i, j in cells:
                unit[j * n + i] = 1.0
            overs = sorted((o for o, _, _ in sheet.failures(unit * 1e9, frozenset(), model)),
                           reverse=True)
            for first in (6, 12, 24):
                if len(overs) <= first:
                    continue
                F = unit * 1e9 * 2 / (overs[first - 1] + overs[first])
                for nb in (5, 10, 20, math.inf):
                    budget = nb * sheet.work["tension"]
                    T, _ = sheet.sequence(F, budget, "truth", model)
                    Wt, pw = sheet.sequence(F, budget, "wait", model)
                    Al, pa = sheet.sequence(F, budget, "all", model)
                    dw, da = len(Wt ^ T), len(Al ^ T)
                    summary.setdefault(model, []).append((dw, da))
                    print(f"| {model} | {name} | {first} | {nb} | {len(T)} | {len(Wt)} | {len(Al)} "
                          f"| {dw} | {da} | {pw} / {pa} |")
    for model, rows in summary.items():
        a = np.array(rows)
        print(f"{model}: cases {len(a)}; wait nearer {int((a[:, 0] < a[:, 1]).sum())}, tie "
              f"{int((a[:, 0] == a[:, 1]).sum())}, all nearer {int((a[:, 0] > a[:, 1]).sum())}; "
              f"mean d(wait) {a[:, 0].mean():.2f}, mean d(all) {a[:, 1].mean():.2f}")


def inputs():
    print("Wood:", W)
    print("Brick:", B)
    print(f"contact c (1/Pa): wood {C_WOOD:.4g}, brick {C_BRICK:.4g}, ground {C_GROUND:.4g}; "
          f"g {GRAV}; the plinth's brick m {BRICK_CHUNK['m']} V {BRICK_CHUNK['V']} "
          f"r {ON_BRICK[1]:.4f}")
    print(f"leaf cell {CELL:.4f} m, t {LEAF_T} m, chunks {LEAF_CHUNKS}")
    for geometry in ["edge", "face"]:
        cm, ce = [], []
        for b in BOARDS:
            ch = Chain(b["lengths"], b["tall"], b["thin"], geometry)
            cm.append(ch.compliance(0.5 * (ch.x0.min() + ch.x1.max())))
            ce.append(ch.compliance(ch.x0.min(), "u"))
        print(f"{geometry}: kernel compliance, middle {rng(cm)}, end {rng(ce)} m/N")


if __name__ == "__main__":
    table = {"inputs": inputs, "dt": part_dt, "1": part1, "2": part2, "4": part4, "5": part5,
             "6": part6}
    for part in sys.argv[1:]:
        table[part]()
        sys.stdout.flush()
