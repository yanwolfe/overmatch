"""Per construction and material: the lightest chunk's mass, and its hull's spans (thinnest,
middle, longest) found by brute-force minimum width over sampled directions. Read-only."""
import math, re, sys, pathlib


def spans(points):
    def width(d):
        proj = [p[0] * d[0] + p[1] * d[1] + p[2] * d[2] for p in points]
        return max(proj) - min(proj)

    best = (1e9, None)
    steps = 120
    for i in range(steps):
        th = math.pi * i / steps
        for j in range(2 * steps):
            ph = math.pi * j / steps
            d = (math.sin(th) * math.cos(ph), math.cos(th), math.sin(th) * math.sin(ph))
            w = width(d)
            if w < best[0]:
                best = (w, d)
    t, n = best
    a = (1, 0, 0) if abs(n[0]) < 0.9 else (0, 1, 0)
    u = (n[1] * a[2] - n[2] * a[1], n[2] * a[0] - n[0] * a[2], n[0] * a[1] - n[1] * a[0])
    lu = math.sqrt(sum(x * x for x in u))
    u = tuple(x / lu for x in u)
    v = (n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0])
    ws = []
    for k in range(720):
        ang = math.pi * k / 720
        d = tuple(math.cos(ang) * u[i] + math.sin(ang) * v[i] for i in range(3))
        ws.append((width(d), d))
    w, dw = min(ws)
    dl = (n[1] * dw[2] - n[2] * dw[1], n[2] * dw[0] - n[0] * dw[2], n[0] * dw[1] - n[1] * dw[0])
    L = width(dl)
    return t, w, L, n


chunk_re = re.compile(
    r"Chunk\(element: (\d+), material: (\d+), hull: \[(.*?)\], volume_m3: ([0-9.e-]+), "
    r"centroid: \(([^)]*)\), mass_kg: ([0-9.e-]+)\)"
)
pt_re = re.compile(r"\(([-0-9.e]+), ([-0-9.e]+), ([-0-9.e]+)\)")
root = pathlib.Path(sys.argv[1])
for f in sorted(root.glob("*/*.construction.ron")):
    text = f.read_text()
    mats = re.search(r"materials: \[(.*?)\]", text, re.S).group(1)
    mats = re.findall(r'"([^"]+)"', mats)
    elems = re.findall(r'Element\(name: "([^"]+)", part: "([^"]+)"', text)
    best = {}
    count = {}
    for m in chunk_re.finditer(text):
        e, mat, hull, vol, cen, mass = m.groups()
        mat = int(mat)
        mass = float(mass)
        count[mat] = count.get(mat, 0) + 1
        if mat not in best or mass < best[mat][0]:
            pts = [tuple(map(float, p)) for p in pt_re.findall(hull)]
            best[mat] = (mass, float(vol), pts, int(e))
    for mat, (mass, vol, pts, e) in sorted(best.items()):
        t, w, L, n = spans(pts)
        print(
            f"{f.parent.name:18s} {mats[mat]:18s} chunks {count[mat]:5d} lightest {mass:8.2f} kg "
            f"vol {vol:.5f} t {t:.4f} w {w:.4f} L {L:.4f} pts {len(pts)} "
            f"{elems[e][0]} ({elems[e][1]}) n ({n[0]:.2f},{n[1]:.2f},{n[2]:.2f}) dens {mass / vol:.0f}"
        )
