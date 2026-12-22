"""The landing premise's bench (#436, #441), 2026-12-22. Game state only: Overmatch's
building-destruction model, how a loose piece of a building cracks when it lands or is struck.

Run from the repository root, one thread, one process at a time:
  OMP_NUM_THREADS=1 VECLIB_MAXIMUM_THREADS=1 OPENBLAS_NUM_THREADS=1 \\
  python3.14 .agents/scratch/landing-premise-2026-12-22/premise.py ITEM [ARG...]
ITEM: boards, beams, pairs, corner, landing, shipped, time (each prints its table; `tables/`
holds the kept ones). `run.sh` beside this file runs one only at normal memory pressure.

It stands on the short-hit check's bench, copied beside it unchanged (`landing_check.py`,
`short_hit.py`), and adds three things:

- B2, the corrected reference: the check's stepped lattice B with (1) a joint that softens over
  its fracture work (the check's Bw; READ: Lourenco 1996 section 2.4.1, an exponential tension
  softening, 0.005 to 0.02 N/mm for bonds of 0.3 to 0.9 MPa, after van der Pluijm 1992) and (2) a
  contact that yields: its mean pressure never passes the softer side's hardness, and what it
  flows by is not given back (elastic recovery only).
- E, the energy bound: main's static field under the knocks, scaled by
  lambda = min(1, sqrt(E_b / U_1)); U_1 the strain energy of that field, E_b the landing's
  dissipated energy less what each struck chunk loses stopping itself.
- The shipped pitch: slabs of 0.8 m cells, 0.25 m thick (READ: house_1 and hall_1's bakes).
"""
import math
import pathlib
import sys
import time

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import landing_check as L  # noqa: E402
import short_hit as S  # noqa: E402

CHECK = HERE.parent / "short-hit-law-check-2026-12-16" / "tables"

# ---------------------------------------------------------------- sourced values

# DERIVED: Chau et al. 2001 (Rockfall field test at Tung Shan Terrace, 14th SEAGC, pp 719-724, READ):
# boulders of 16 to 300 kg at 0.8 to 14.7 kJ leave holes up to 0.2 m deep in the soil and rebound at
# a normal restitution of 0.4 at most. 14.7 kJ over 0.2 m is 73.5 kN; under a 300 kg concrete
# cube's 0.25 m2 face (ASSUMED: the two maxima are one test, face down) that is 0.29 MPa.
H_GROUND = 0.3e6
# READ, the Brick row's blast block: unit compressive strength times its dynamic ratio.
H_BRICK = L.value(L.BRICK, "compressive_strength") * L.value(L.BRICK, "compressive_dif")
# READ, the Wood row's blast block: quasi-static tangential yield (its dynamic ratio is a StandIn
# at 2400 /s and is left out: the softest contact, the most loss).
H_WOOD = L.value(L.WOOD, "compressive_strength")
PASSES = S.PASSES


def set_cell(a, t=0.25):
    """The sheet's cell: the fine fixture's (0.1753 m) or the shipped pitch (0.8 m)."""
    S.CELL, S.THICK = a, t
    S.R_CELL = float(L.sphere_r(a * a * t))
    S.SURFACES["brick"] = (L.C_BRICK, S.R_CELL if a > 0.5 else L.ON_BRICK[1])


FINE = (S.CELL, S.THICK)


def slab(n, kind, layout, h, surface, nx=None, tilt=S.TILT):
    """`short_hit.slab_case` with each contact's yield: plastic stiffness 2 pi R H (a sphere's
    plastic contact area 2 pi R d times the hardness) and the cap H times the cell's face."""
    lat, cs, v0 = S.slab_case(n, kind, layout, h, surface, nx=nx, tilt=tilt)
    a, t = S.CELL, S.THICK
    r_other = S.SURFACES[surface][1]
    R = S.R_CELL if r_other is None else 1 / (1 / S.R_CELL + 1 / r_other)
    H = H_GROUND if surface == "ground" else H_BRICK
    face = a * a if kind == "oop" else a * t
    nc = len(cs["k"])
    cs["kp"] = np.full(nc, 2 * math.pi * R * H)
    cs["pcap"] = np.full(nc, H * face)
    return lat, cs, v0


# ---------------------------------------------------------------- B2, the corrected reference

def run_B2(lat, cs, v0, breaks=True, soften=True, yielding=True, tmax=0.4, dt_factor=S.DT,
           inertia="hull", every=20):
    """`short_hit.run_B` with the yielding contact. Loading follows the lesser of Hertz and the
    plastic line `min(kp d, pcap)`; unloading and reloading follow Hertz from the crater the
    flow left (elastic recovery `(Pmax / k)^(2/3)`), so the flow's work is lost. With `soften` a
    bond past strength softens to nothing over its fracture work (Bw), else it snaps (B)."""
    N = lat.N
    M = lat.M(inertia)
    Minv = 1 / M
    alive = np.ones(lat.nb, bool)
    ka = lat.kalive(alive)
    K0 = lat.K(ka)
    total, vmax = lat.m.sum(), max(np.abs(v0).max(), 1e-9)
    kk = cs["k"]
    keff = 1.5 * kk ** (2 / 3) * (1.2 * L.hertz_peak(total, vmax, kk)) ** (1 / 3)
    Kc = np.zeros((N, N))
    vals = keff[:, None, None] * cs["coef"][:, :, None] * cs["coef"][:, None, :]
    np.add.at(Kc, (cs["idx"][:, :, None], cs["idx"][:, None, :]), vals)
    dt = dt_factor / S.omega_max(Minv, K0, Kc)
    swing = S.slowest(M, K0, [(lat.dofs(g), S.rigid_of(lat, g)) for g in lat.components(alive)],
                      None)
    q, v = np.zeros(N), np.array(v0, float)
    nc = len(kk)
    ci, cc, ck, cg = cs["idx"], cs["coef"], cs["k"], cs["gap"]
    kp, pcap = (cs["kp"], cs["pcap"]) if yielding else (None, None)
    dmax, pmax = np.zeros(nc), np.zeros(nc)
    out = dict(peak=np.zeros(nc), field=np.zeros(lat.nb), snaps=[], dt=dt, steps=0, ended=False,
               lost=0.0, touch=np.full(nc, np.nan))
    rmax, rc, dmg = np.zeros(lat.nb), np.zeros(lat.nb), np.zeros(lat.nb)
    k0 = lat.kalive(np.ones(lat.nb, bool))
    t, i, settle = 0.0, 0, None
    while t < tmax:
        E = lat.strains(q) if lat.nb else np.zeros(0)
        fs = ka * E
        F = (-np.bincount(lat.idx.ravel(), (lat.coef * fs[:, None]).ravel(), minlength=N)
             if lat.nb else np.zeros(N))
        d = np.maximum((cc * q[ci]).sum(1) - cg, 0)
        grow = d >= dmax
        Pe = ck * d ** 1.5
        Pl = np.minimum(Pe, np.minimum(kp * d, pcap)) if yielding else Pe
        de = np.minimum((pmax / ck) ** (2 / 3), dmax)
        back = np.where(de > 0, pmax * np.clip((d - (dmax - de)) / np.where(de > 0, de, 1), 0, 1)
                        ** 1.5, 0.0)
        P = np.where(grow, Pl, back)
        dmax = np.where(grow, d, dmax)
        pmax = np.where(grow, Pl, pmax)
        F -= np.bincount(ci.ravel(), (cc * P[:, None]).ravel(), minlength=N)
        out["peak"] = np.maximum(out["peak"], P)
        out["touch"][np.isnan(out["touch"]) & (d > 0)] = t
        if lat.nb:
            over, ten = lat.verdict(E)
            over = np.where(alive, over, 0.0)
            out["field"] = np.maximum(out["field"], over)
            if breaks and soften and (over > rmax).any():
                up = over > rmax
                rmax[up] = over[up]
                for b in np.nonzero(up & (rmax > 1) & (rc == 0))[0]:
                    s = slice(3 * b, 3 * b + 3)
                    u0 = 0.5 * float((k0[s] * E[s] ** 2).sum()) / over[b] ** 2
                    rc[b] = max(1 + 1e-9, lat.work(b, ten[b]) / u0)
                hit = up & (rmax > 1)
                carried = np.clip(1 - (rmax[hit] - 1) / (rc[hit] - 1), 0, 1)
                dmg[hit] = 1 - carried / rmax[hit]
                for b in np.nonzero(hit)[0][carried <= 0]:
                    out["snaps"].append((t, int(b)))
                    alive[b] = False
                ka = lat.kalive(alive) * np.repeat(1 - dmg, 3)
            elif breaks and not soften and (over > 1).any():
                for b in np.nonzero(over > 1)[0]:
                    out["snaps"].append((t, int(b)))
                    alive[b] = False
                ka = lat.kalive(alive)
        v += Minv * F * dt
        q += v * dt
        t += dt
        i += 1
        if settle is not None:
            if (P > 0).any():
                settle = None
            elif t >= settle:
                out["ended"] = True
                break
        elif i % every == 0 and not np.isnan(out["touch"]).all() and (P <= 0).all():
            vr = np.zeros(N)
            for g in lat.components(alive):
                R = S.rigid_of(lat, g)
                dofs = np.nonzero(np.abs(R).sum(1))[0]
                Rg = R[dofs]
                Mr = Rg.T @ (M[dofs, None] * Rg)
                vr[dofs] = Rg @ np.linalg.solve(Mr, Rg.T @ (M[dofs] * v[dofs]))
            if ((cc * vr[ci]).sum(1) <= 0).all():
                settle = t + swing
    out.update(t=t, steps=i, alive=alive, v=v, kin=0.5 * float(v @ (M * v)))
    return out


# ---------------------------------------------------------------- E, the energy bound

def own_energy(lat, patches, inertia="hull"):
    """What the struck chunks lose stopping themselves: per chunk, a free rigid chunk's plastic
    stop at its patches, `1/2 v W^-1 v`, W the patches' mobility on that chunk alone (its hull
    tensor)."""
    M = lat.M(inertia)
    by = {}
    for p in patches:
        by.setdefault(p["node"], []).append(p)
    out = 0.0
    for node, ps in by.items():
        s = slice(3 * node, 3 * node + 3)
        G = np.array([p["G"][s] for p in ps])
        v = np.array([p["v"] for p in ps])
        W = G @ (G / M[s]).T
        out += 0.5 * float(v @ np.linalg.lstsq(W, v, rcond=1e-12)[0])
    return out


def bond_energy(lat, patches, own=True):
    cap = sum(0.5 * p["m"] * p["v"] ** 2 for p in patches)
    if own is False:
        return cap
    return max(cap - own_energy(lat, patches, "hull" if own is True else own), 0.0)


def yield_peaks(patches, cs):
    """Main's knock with the contact's yield, closed form: Hertz to the depth where its line
    meets the plastic one, `d_y = (kp / k)^2`, the plastic line after, never past the cap."""
    out = []
    for p in patches:
        c = int(np.nonzero(cs["node"] == p["node"])[0][0])
        k, kp, cap = p["k"], cs["kp"][c], cs["pcap"][c]
        e = 0.5 * p["m"] * p["v"] ** 2
        dy = (kp / k) ** 2
        ey = 0.4 * k * dy ** 2.5
        if e <= ey:
            out.append(min(L.hertz_peak(p["m"], p["v"], k), cap))
        else:
            out.append(min(kp * math.sqrt(dy * dy + 2 * (e - ey) / kp), cap))
    return np.array(out)


def run_E(lat, patches, nodes=None, alive=None, commit="all", own=True, budget=None, rule="open",
          bound=True, peaks=None):
    """E: per touched part, main's solve under the knocks (sphere inertia, gauged, as main),
    its strain energy U_1, and the field scaled by lambda = min(1, sqrt(E_f / U_1)), E_f the
    part's mass share of the bond energy left. Cracks most overloaded first, paid from the same
    energy (or from `budget` when given, main's compliance split). commit 'all': main's, every
    failure of a pass; 'split': a part's pass ends at the first crack that splits it."""
    Ms = lat.M("sphere")
    alive = np.ones(lat.nb, bool) if alive is None else alive.copy()
    nodes = list(range(lat.n)) if nodes is None else list(nodes)
    total = lat.m[nodes].sum()
    Eb = bond_energy(lat, patches, own)
    pay = Eb if budget is None else budget
    peaks = S.main_peaks(patches) if peaks is None else peaks
    out = dict(Eb=Eb, U1=0.0, lam=1.0, field=np.zeros(lat.nb), main=np.zeros(lat.nb), cracks=[],
               passes=0, spent=0.0)
    spent, stop = 0.0, False
    for npass in range(PASSES):
        cracked_any = False
        K = lat.K(lat.kalive(alive))
        for g in lat.components(alive, nodes):
            gs = set(g)
            mine = [j for j, p in enumerate(patches) if p["node"] in gs]
            if len(g) < 2 or not mine:
                continue
            share = lat.m[g].sum() / total
            F = S.knock_load([patches[j] for j in mine], peaks[mine] * share)
            u, _ = S.solve_part(lat, F, g, Ms, alive, project=False)
            U1 = 0.5 * float(u @ K @ u)
            Ef = max(Eb - spent, 0.0) * share
            lam = 1.0 if (U1 <= Ef or not bound) else math.sqrt(Ef / U1)
            over1, ten = S.field_of(lat, u, alive)
            inb = np.array([a in gs and b in gs for a, b in lat.ends])
            over1 = np.where(inb, over1, 0.0)
            over = lam * over1
            if npass == 0:
                out["U1"], out["lam"] = out["U1"] + U1, min(out["lam"], lam)
                out["field"] = np.maximum(out["field"], over)
                out["main"] = np.maximum(out["main"], over1)
            for b in np.argsort(-over):
                if over[b] <= 1:
                    break
                w = lat.work(b, ten[b])
                if spent + w > pay:
                    stop = True
                    break
                spent += w
                alive[b] = False
                cracked_any = True
                out["cracks"].append((npass, int(b)))
                if commit == "split" and len(lat.components(alive, g)) > 1:
                    break
            if stop:
                break
        out["passes"] = npass + 1
        if stop or not cracked_any:
            break
    out.update(alive=alive, spent=spent)
    return out


# ---------------------------------------------------------------- reporting helpers

def rng(vals, fmt="{:.2f}"):
    a = np.asarray([v for v in vals if v == v], float)
    if not a.size:
        return "-"
    lo, hi = fmt.format(a.min()), fmt.format(a.max())
    return lo if lo == hi else f"{lo} to {hi}"


def read_check(name):
    lines = (CHECK / f"{name}.tsv").read_text().splitlines()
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


def keep(name, cols, rows):
    out = HERE / "tables"
    out.mkdir(exist_ok=True)
    fmt = lambda x: (f"{x:.4g}" if isinstance(x, (float, np.floating)) else str(x))
    with open(out / f"{name}.tsv", "w") as f:
        f.write("\t".join(cols) + "\n")
        for row in rows:
            f.write("\t".join(fmt(x) for x in row) + "\n")


def board_yield(ch, patches, cs, name):
    """A board's contacts' yield: wood is the softer side on a brick or a rigid face."""
    r_other = None if name == "struck" else L.ON_BRICK[1]
    kp = []
    for p in patches:
        r = ch.radius(p["x"])
        R = r if r_other is None else 1 / (1 / r + 1 / r_other)
        kp.append(2 * math.pi * R * H_WOOD)
    cs["kp"], cs["pcap"] = np.array(kp), np.full(len(kp), np.inf)
    return cs


# ---------------------------------------------------------------- boards: E against the check's B

def item_boards():
    """E on every board case the check ran (its B, C, A and main are read from its tables):
    fields over B's, and cuts where the check counted them. No stepping."""
    rows = []
    for table in ("boards", "strikes", "knee"):
        for r in read_check(table):
            b = L.BOARDS[int(r["board"])]
            case, geom, level = r["case"], r["geom"], r["level"]
            if case == "struck":
                args = dict(speed=level * S.KMH)
            else:
                args = dict(h=level)
            lengths = None
            name = case
            if case.startswith("knee"):
                Lm = float(case.split()[1])
                mid = 0.5 * (b["lengths"][0][0] + b["lengths"][-1][1])
                lengths = L.window(b, mid - Lm / 2, mid + Lm / 2)
                name = "middle"
            ch, lat, patches, v0, cs = S.board_case(b, name, geom, lengths=lengths, **args)
            if lat.nb == 0:
                continue
            e = run_E(lat, patches, commit="split")
            ea = run_E(lat, patches, commit="all")
            ec = run_E(lat, patches, commit="split", own=False)
            es = run_E(lat, patches, commit="split", own="sphere")
            rows.append([case, geom, level, int(r["board"]), lat.n, r["E_J"], e["Eb"], e["U1"],
                         e["lam"], r["B_field"], r["B_cuts"], r["C_field"], r["C_cuts"],
                         r["A_field"], r["main_field"], float(e["field"].max()),
                         len(e["cracks"]), len(ea["cracks"]), float(ec["field"].max()),
                         len(ec["cracks"]), float(es["field"].max()), len(es["cracks"])])
    cols = ["case", "geom", "level", "board", "n", "E_J", "Eb_J", "U1_J", "lam", "B_field",
            "B_cuts", "C_field", "C_cuts", "A_field", "main_field", "E_field", "E_cuts",
            "Eall_cuts", "Ecap_field", "Ecap_cuts", "Esph_field", "Esph_cuts"]
    keep("boards_E", cols, rows)
    print("| case | geom | level | B field | E/B | C/B | Ecap/B | Esph/B | boards cut: B, C, E, "
          "E all, Ecap, Esph | most cuts a board: B, E, E all |")
    print("|---" * 9 + "|")
    keys = []
    for r in rows:
        if tuple(r[:3]) not in keys:
            keys.append(tuple(r[:3]))
    for key in keys:
        g = [r for r in rows if tuple(r[:3]) == key]
        d = lambda i: np.array([r[i] for r in g], float)
        Bf, Bc, Cf, Cc, Ef, Ecut, Eall, Ecf, Ecc = (d(9), d(10), d(11), d(12), d(15), d(16),
                                                    d(17), d(18), d(19))
        Esf, Esc = d(20), d(21)
        n = lambda a: "-" if np.isnan(a).all() else str(int((a > 0).sum()))
        m = lambda a: "-" if np.isnan(a).all() else str(int(np.nanmax(a)))
        print(f"| {key[0]} | {key[1]} | {key[2]:g} | {rng(Bf, '{:.3g}')} | {rng(Ef / Bf)} | "
              f"{rng(Cf / Bf)} | {rng(Ecf / Bf)} | {rng(Esf / Bf)} | {n(Bc)}, {n(Cc)}, {n(Ecut)}, "
              f"{n(Eall)}, {n(Ecc)}, {n(Esc)} | {m(Bc)}, {m(Ecut)}, {m(Eall)} |")


# ---------------------------------------------------------------- beams: shipped timber

def beam(length, tall, thin, pitch):
    """A shipped member cut square at `pitch` (ASSUMED equal lengths): the bakes' house rafter,
    house beam and hall beam by size (READ: house_1 and hall_1's wood chunks)."""
    n = max(int(round(length / pitch)), 2)
    xs = np.linspace(0, length, n + 1)
    A = tall * thin
    return dict(name=f"{length:g}x{tall:g}x{thin:g}", tall=tall, thin=thin,
                lengths=[(xs[i], xs[i + 1], L.W["rho"] * A * (xs[i + 1] - xs[i]),
                          A * (xs[i + 1] - xs[i])) for i in range(n)])


BEAMS = [(6.6, 0.2, 0.05), (6.6, 0.19, 0.16), (16.6, 0.4, 0.15)]


def item_beams(pitch="1.6", lossy="1", sizes=None, tag=""):
    """Shipped timber sizes at a cut pitch: B, B2 (the wood's crush at the contact), C and E, a
    member's middle across a brick from 0.5 to 3 m and struck at 10 to 40 km/h."""
    pitch, lossy = float(pitch), lossy == "1"
    rows = []
    print("| member | geom | case | E J | B field, cuts | B2 field, cuts | C field, cuts | "
          "E field, cuts (split; the kernel's inertia, all) | main field | E field, the "
          "kernel's inertia |")
    print("|---" * 10 + "|")
    sizes = BEAMS if not sizes else [tuple(float(x) for x in q.split("x"))
                                     for q in sizes.split(",")]
    for size in sizes:
        b = beam(*size, pitch)
        for geom in ("face", "edge"):
            for name, level in ([("middle", h) for h in (0.5, 1, 2, 3)]
                                + [("struck", k) for k in (10, 20, 40)]):
                args = dict(speed=level * S.KMH) if name == "struck" else dict(h=level)
                ch, lat, patches, v0, cs = S.board_case(b, name, geom, **args)
                rb = S.run_B(lat, cs, v0)
                rbb = S.run_B(lat, cs, v0, breaks=True)
                if lossy:
                    cs2 = board_yield(ch, patches, dict(cs), name)
                    r2 = run_B2(lat, cs2, v0, breaks=False, tmax=3.0)
                    r2b = run_B2(lat, cs2, v0, breaks=True, soften=False, tmax=3.0)
                    b2 = (float(r2["field"].max()), len(r2b["snaps"]))
                else:
                    b2 = (float("nan"), -1)
                c = S.run_C(lat, patches, v_rigid=v0)
                cb = S.run_C(lat, patches, v_rigid=v0, breaks=True)
                e = run_E(lat, patches, commit="split")
                ea = run_E(lat, patches, commit="all", own="sphere")
                case = f"{name} {level:g}"
                row = [b["name"], geom, case, sum(0.5 * p["m"] * p["v"] ** 2 for p in patches),
                       float(rb["field"].max()), len(rbb["snaps"]), b2[0], b2[1],
                       float(c["field"].max()), len(cb["cracks"]), float(e["field"].max()),
                       len(e["cracks"]), len(ea["cracks"]), float(e["main"].max()),
                       float(ea["field"].max())]
                rows.append(row)
                print(f"| {row[0]} | {geom} | {case} | {row[3]:.0f} | {row[4]:.2f}, {row[5]} | "
                      f"{row[6]:.2f}, {row[7]} | {row[8]:.2f}, {row[9]} | {row[10]:.2f}, "
                      f"{row[11]}; {row[12]} | {row[13]:.1f} | {row[14]:.2f} |", flush=True)
    keep(f"beams_{pitch:g}{tag}", ["member", "geom", "case", "E_J", "B_field", "B_cuts",
                                   "B2_field", "B2_cuts", "C_field", "C_cuts", "E_field", "E_cuts",
                                   "Esph_all_cuts", "main_field", "Esph_field"], rows)


# ---------------------------------------------------------------- slabs

def split_budget(lat, patches, surface):
    """Main's budget: each patch's compliance share of its 1/2 J v (crumble::touches)."""
    c_other = S.SURFACES[surface][0]
    share = L.C_BRICK / (L.C_BRICK + c_other)
    return share * sum(0.5 * p["m"] * p["v"] ** 2 for p in patches)


def slab_row(n, kind, layout, h, surface, tmax, refs=("B", "Bw", "B2")):
    lat, cs, v0 = slab(n, kind, layout, h, surface)
    patches = S.plastic_patches(lat, cs, v0)
    row = dict(n=n, kind=kind, layout=layout, h=h, surface=surface, joints=lat.nb,
               mass=float(lat.m.sum()), E=sum(0.5 * p["m"] * p["v"] ** 2 for p in patches))
    for ref in refs:
        kw = dict(B=dict(soften=False, yielding=False), Bw=dict(soften=True, yielding=False),
                  B2=dict(soften=True, yielding=True), By=dict(soften=False, yielding=True))[ref]
        f = run_B2(lat, cs, v0, breaks=False, tmax=tmax, **kw)
        r = run_B2(lat, cs, v0, breaks=True, tmax=tmax, **kw)
        row[ref] = dict(field=float(f["field"].max()), knock=float(f["peak"].max()),
                        ended=r["ended"], kin=r["kin"], **S.crack_rows(lat, r["alive"]))
    e = run_E(lat, patches, commit="all", budget=split_budget(lat, patches, surface))
    row["main"] = dict(field=float(e["main"].max()), lam=e["lam"], Efield=float(e["field"].max()),
                       **S.crack_rows(lat, e["alive"]))
    es = run_E(lat, patches, commit="split")
    row["E"] = dict(**S.crack_rows(lat, es["alive"]))
    c = S.run_C(lat, patches, v_rigid=v0, tmax=tmax)
    row["C"] = dict(field=float(c["field"].max()))
    return row


def show_slab(row, refs):
    cell = lambda d: (f"{d['field']:.2f}, {d['cracked']}, {d['pieces']}, {d['share3']:.2f}"
                      + ("" if d["ended"] else " (cut short)"))
    m = row["main"]
    print(f"| {S.CELL:.3g} | {row['n']} | {row['kind']} {row['layout']} | {row['surface']} | "
          f"{row['h']:g} | {row['mass']:.0f} | {row['joints']} | "
          + " | ".join(cell(row[r]) for r in refs)
          + f" | {m['field']:.2f}, {m['cracked']}, {m['pieces']}, {m['share3']:.2f} | "
          f"{m['lam']:.2f} | {row['E']['cracked']}, {row['E']['pieces']} | "
          f"{row['C']['field']:.2f} |", flush=True)


def slab_head(refs):
    print("| cell m | n | landing | on | h m | kg | joints | "
          + " | ".join(f"{r}: field, cracked, pieces, share3" for r in refs)
          + " | main (E with main's budget): field, cracked, pieces, share3 | lambda | "
          "E, its own energy, split order: cracked, pieces | C first read field |")
    print("|---" * (10 + len(refs)) + "|")


def run_tick(lat, cs, v0, surface, law, ticks=8):
    """A law over a whole landing as it would ship, a read a tick: every part moves rigidly
    against its contacts (`short_hit.rigid_tick`, the solver's plastic stop); the law reads the
    tick's patches at once and cracks the part; its fragments move on next tick. Laws: 'main'
    (the Hertz knocks held steady), 'E' (main under the energy bound), and 'mainY', 'EY' (the
    same two with the contact's yield in the knock). The budget is main's in all four."""
    c_other = S.SURFACES[surface][0]
    share = L.C_BRICK / (L.C_BRICK + c_other) if c_other else 1.0
    alive = np.ones(lat.nb, bool)
    x, v = np.zeros(lat.N), np.array(v0, float)
    out = dict(reads=0, passes=0, E=0.0, field=0.0, lam=1.0)
    for _ in range(ticks):
        for g in lat.components(alive):
            ps, x, v = S.rigid_tick(lat, g, cs, x, v)
            if not ps or len(g) < 2:
                continue
            cap = sum(0.5 * q["m"] * q["v"] ** 2 for q in ps)
            out["E"] += cap
            r = run_E(lat, ps, nodes=g, alive=alive, commit="all", budget=share * cap,
                      bound=law.startswith("E"),
                      peaks=yield_peaks(ps, cs) if law.endswith("Y") else None)
            out["reads"] += 1
            out["passes"] += r["passes"]
            out["field"] = max(out["field"], float(r["field"].max()))
            out["lam"] = min(out["lam"], r["lam"])
            alive = r["alive"]
    out["alive"] = alive
    return out


LAWS = ("main", "E", "mainY", "EY")


def item_landing(which="shipped", n="3", surfaces="ground,brick", heights="0.1,1,3",
                 cases="oop:corner,oop:edge,ip:corner,ip:edge", refs="B,B2", hardness=None,
                 tag=""):
    """L3 and L4 over whole landings: the references stepped to rest, each law a read a tick.
    A cell: the largest field read over strength, joints cracked, pieces, the mass share in
    pieces of three cells or more."""
    global H_GROUND
    if hardness:
        H_GROUND = float(hardness) * 1e6
        print(f"ground hardness {H_GROUND / 1e6:g} MPa")
    n = int(n)
    set_cell(*(FINE if which == "fine" else (0.8, 0.25)))
    refs = tuple(refs.split(",")) if refs else ()
    tmax = 1.0 if which == "fine" else 1.5
    print("| cell m | n | landing | on | h m | kg | joints | "
          + " | ".join(f"{r}" for r in refs + LAWS) + " | C a tick | C first read |")
    print("|---" * (10 + len(refs) + len(LAWS)) + "|")
    rows = []
    for case in cases.split(","):
        kind, layout = case.split(":")
        for surface in surfaces.split(","):
            for h in [float(x) for x in heights.split(",")]:
                lat, cs, v0 = slab(n, kind, layout, h, surface)
                cells = []
                for ref in refs:
                    kw = dict(B=dict(soften=False, yielding=False),
                              Bw=dict(soften=True, yielding=False),
                              B2=dict(soften=True, yielding=True),
                              By=dict(soften=False, yielding=True))[ref]
                    f = run_B2(lat, cs, v0, breaks=False, tmax=tmax, **kw)
                    r = run_B2(lat, cs, v0, breaks=True, tmax=tmax, **kw)
                    cells.append(dict(field=float(f["field"].max()),
                                      **S.crack_rows(lat, r["alive"])))
                for law in LAWS:
                    r = run_tick(lat, cs, v0, surface, law)
                    cells.append(dict(field=r["field"], **S.crack_rows(lat, r["alive"])))
                c = S.run_C(lat, S.plastic_patches(lat, cs, v0), v_rigid=v0, tmax=tmax)
                ct = S.run_Ctick(lat, cs, v0)
                cells.append(dict(field=ct["field"], **S.crack_rows(lat, ct["alive"])))
                txt = [f"{d['field']:.2f}, {d['cracked']}, {d['pieces']}, {d['share3']:.2f}"
                       for d in cells]
                print(f"| {S.CELL:.3g} | {n} | {kind} {layout} | {surface} | {h:g} | "
                      f"{lat.m.sum():.0f} | {lat.nb} | " + " | ".join(txt)
                      + f" | {float(c['field'].max()):.2f} |", flush=True)
                rows.append([S.CELL, n, kind, layout, surface, h, float(lat.m.sum()), lat.nb]
                            + [x for d in cells for x in (d["field"], d["cracked"], d["pieces"],
                                                           d["share3"])]
                            + [float(c["field"].max())])
    cols = (["cell", "n", "kind", "layout", "surface", "h", "kg", "joints"]
            + [f"{r}_{q}" for r in refs + LAWS + ("Ctick",)
               for q in ("field", "cracked", "pieces", "share3")]
            + ["C_first_field"])
    keep(f"landing_{which}_{n}{tag}", cols, rows)


def item_corner(which="fine", n="9", surfaces="ground,brick", heights="0.1,1,3", kind="oop",
                hardness=None):
    """A slab on a corner from 0.1, 1 and 3 m: the check's B, Bw (the softening joint), By (the
    yielding contact) and B2 (both), on the ground and on brick."""
    global H_GROUND
    if hardness:
        H_GROUND = float(hardness) * 1e6
        print(f"ground hardness {H_GROUND / 1e6:g} MPa")
    n = int(n)
    set_cell(*(FINE if which == "fine" else (0.8, 0.25)))
    refs = ("B", "Bw", "By", "B2")
    slab_head(refs)
    for surface in surfaces.split(","):
        for h in [float(x) for x in heights.split(",")]:
            show_slab(slab_row(n, kind, "corner", h, surface, 1.0 if which == "fine" else 1.5,
                               refs), refs)


def item_shipped(n="3", heights="1,3"):
    """L3 and L4 at the shipped pitch: 0.8 m cells, every landing the check ran."""
    n = int(n)
    set_cell(0.8, 0.25)
    refs = ("B", "B2")
    slab_head(refs)
    for kind, layouts in (("oop", ("corner", "edge")), ("ip", ("corner", "edge"))):
        for layout in layouts:
            for surface in ("ground", "brick", "rigid"):
                for h in [float(x) for x in heights.split(",")]:
                    show_slab(slab_row(n, kind, layout, h, surface, 0.8, refs), refs)


def item_time():
    set_cell(*FINE)
    for n, tmax in ((6, 0.4), (9, 0.4)):
        lat, cs, v0 = slab(n, "oop", "corner", 1, "ground")
        t0 = time.time()
        r = run_B2(lat, cs, v0, tmax=tmax)
        print(n, "fine B2", f"{time.time() - t0:.1f} s", r["steps"], "steps", r["ended"],
              S.crack_rows(lat, r["alive"]))
    set_cell(0.8, 0.25)
    lat, cs, v0 = slab(4, "oop", "corner", 1, "ground")
    t0 = time.time()
    r = run_B2(lat, cs, v0, tmax=0.8)
    print("4 shipped B2", f"{time.time() - t0:.1f} s", r["steps"], "steps", r["ended"],
          S.crack_rows(lat, r["alive"]))


def mobility(lat, G, fixed=None):
    """A part's rigid mobility at a patch (1/kg); a part anchored to the world has none."""
    if fixed:
        return 0.0
    M = lat.M("hull")
    R = lat.rigid(list(range(lat.n)))
    GR = G @ R
    return float(GR @ np.linalg.solve(R.T @ (M[:, None] * R), GR))


def chunk_mobility(lat, G):
    """The struck chunk's own mobility at the patch, free of its part."""
    M = lat.M("hull")
    node = int(np.nonzero(G)[0][0] // 3)
    s = slice(3 * node, 3 * node + 3)
    return float(G[s] @ (G[s] / M[s]))


def item_pairs():
    """The two-part hit, both sides read by E: a board falls onto a brick, a board, a free slab
    and a standing wall. The patch is the solver's: the pair's reduced mass at the closing
    speed. A side's bond energy is the stop's loss less what it would lose were that side's
    struck chunk free of its part. B is the check's (read from its table)."""
    set_cell(*FINE)
    ref = {(r["other"], r["geom"], r["h"]): r for r in read_check("pairs")}
    rows = []
    print("| other | geom | h m | B board | E board | main board | B other | E other | main other "
          "| C other | lambda board, other |")
    print("|---" * 11 + "|")
    for name in ("a brick", "a board", "a free slab", "a standing wall"):
        for geom in ("face", "edge"):
            for h in (1, 3):
                board, Ga, other, Gb, fixed_b, k, v = S.pair_case(name, geom, h)
                wa, wb = mobility(board, Ga), mobility(other, Gb, fixed_b)
                m = 1 / (wa + wb)
                cap = 0.5 * m * v * v
                peak = L.hertz_peak(m, v, k)
                out = []
                for lat, G, fx, w_other in ((board, Ga, None, wb), (other, Gb, fixed_b, wa)):
                    if lat.nb == 0:
                        out.append((float("nan"), float("nan"), float("nan")))
                        continue
                    own = 0.5 * v * v / (chunk_mobility(lat, G) + w_other)
                    Eb = max(cap - own, 0.0)
                    alive = np.ones(lat.nb, bool)
                    u, _ = S.solve_part(lat, -peak * G, list(range(lat.n)), lat.M("sphere"),
                                        alive, fixed=fx, project=False)
                    U1 = 0.5 * float(u @ lat.K(lat.kalive(alive)) @ u)
                    lam = 1.0 if U1 <= Eb else math.sqrt(Eb / U1)
                    main = float(S.field_of(lat, u, alive)[0].max())
                    out.append((lam * main, main, lam))
                r = ref[(name, geom, float(h))]
                rows.append([name, geom, h, cap, peak / 1e3, r["B_board"], out[0][0], out[0][1],
                             r["B_other"], out[1][0], out[1][1], r["C_other"], out[0][2],
                             out[1][2]])
                q = rows[-1]
                print(f"| {name} | {geom} | {h} | {q[5]:.2f} | {q[6]:.2f} | {q[7]:.1f} | "
                      f"{q[8]:.2f} | {q[9]:.2f} | {q[10]:.2f} | {q[11]:.2f} | {q[12]:.3f}, "
                      f"{q[13]:.3f} |")
    keep("pairs_E", ["other", "geom", "h", "E_J", "knock_kN", "B_board", "E_board", "main_board",
                     "B_other", "E_other", "main_other", "C_other", "lam_board", "lam_other"],
         rows)


ITEMS = dict(pairs=item_pairs, boards=item_boards, beams=item_beams, corner=item_corner, shipped=item_shipped,
             time=item_time, landing=item_landing)

if __name__ == "__main__":
    ITEMS[sys.argv[1]](*sys.argv[2:])
