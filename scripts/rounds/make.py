#!/usr/bin/env python3
"""make.py: the outer look of the game's tank-gun rounds, from data/*.json.

    python3 scripts/rounds/make.py [<out folder> [<most texels a millimetre>]]

Needs numpy, scipy, Pillow and the pinned basisu (scripts/toolchain.py). The models are drawn for a video game; nothing here says how a round works. It takes a minute or two; with 1.2 texels a millimetre, for a try, a third of that.
Written to assets/shells/, or the folder named. Of each round, whole in metres: `<id>.flight.glb` and `<id>.near.glb`, the projectile alone, tip at the origin and body along +Z, for the world and for a picture that fills the screen; `<id>.rack.glb`, projectile and case as they lie in a rack, base at the origin and nose along +X, as src/tank/stowed.rs lays its bodies; and `<id>.model.ron`, which src/rounds/effects.rs reads.
Of each gun, one sheet that all its rounds wear: `<sheet>_base.ktx2`, `_orm` (occlusion, roughness, metal) and `_normal`. A glb names them by their path, so the game loads each once, and none of a gun it does not show.
A round is a body of revolution: an outline turned round one axis. data/<id>.json has the outlines, paints and letters, and under `facts` where each was read; sources.tsv has the links; data/materials.json the surfaces. What a drawn round is made from ships in cc.txt."""
import json, math, struct, subprocess, sys, tempfile
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy.ndimage import gaussian_filter, gaussian_filter1d, map_coordinates

H = Path(__file__).resolve().parent; ROOT = H.parents[1]
sys.path.insert(0, str(ROOT / 'scripts')); import toolchain  # noqa: E402,E702
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / 'assets/shells'
CAP = float(sys.argv[2]) if len(sys.argv) > 2 else 9
load = lambda n: json.loads((H / 'data' / f'{n}.json').read_text())
MAT = load('materials')
SHEET = (2048, 1024)  # one sheet per gun: as much memory as two 1024 squares
PAD, RIM = 6, 10       # texels round an island on the sheet, so that small mips do not mix neighbours; and round a canvas, from which they are cut
SIDES = dict(near=40, rack=12, flight=16)
MOST = dict(near=5000, rack=300, flight=400)  # triangles
DS = 0.05             # mm between two samples of an outline
TAU = 2 * math.pi
lin = lambda c: np.where((c := np.asarray(c, float) / 255) <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)
srgb8 = lambda c: (np.clip(np.where(c <= .0031308, c * 12.92, 1.055 * np.clip(c, 1e-9, None) ** (1 / 2.4) - .055), 0, 1) * 255 + .5).astype(np.uint8)
step = lambda a, b, x: (lambda k: k * k * (3 - 2 * k))(np.clip((x - a) / (b - a), 0, 1))
mix = lambda a, b, k: a + (b - a) * k
over = lambda a, c, k: a + (np.asarray(c) - a) * k[..., None]

# ---- outlines
def bow(p, q, R, tol):
    """The points after p of the arc to q with radius R; R > 0 stands out of the surface, R < 0 is hollow."""
    p, q = np.array(p), np.array(q); d = q - p; c = np.hypot(*d); n = np.array([-d[1], d[0]]) / c; k = 1 if R > 0 else -1; R = abs(R)
    assert R >= c / 2, f'an arc of radius {R} does not span {c:.1f} mm from {p} to {q}'
    m = (p + q) / 2 - k * n * math.sqrt(R * R - c * c / 4); a, b = (math.atan2(*(x - m)[::-1]) for x in (p, q)); b += TAU * round((a - b) / TAU)
    n = max(1, math.ceil(math.sqrt(R * (1 - math.cos((b - a) / 2)) / tol)), math.ceil(abs(b - a) / math.radians(24)))
    return [(m[0] + R * math.cos(x), m[1] + R * math.sin(x)) for x in np.linspace(a, b, n + 1)[1:]]

def flat(rows, tol):
    """An outline as points and the material of each stretch between two of them."""
    P, Z = [tuple(rows[0][:2])], []
    for t, r, z, *o in rows[1:]:
        for x in (bow(P[-1], (t, r), o[0]['arc'], tol) if o and 'arc' in o[0] else [(t, r)]): P.append(x); Z.append(z)
    return np.array(P, float), Z

class Part:
    """One body: stretches of its outline ('outline', 'disc'), and everything along it as rows over the arc length s."""
    def __init__(s, spec, seat=0):
        s.stretch, P, Z, at, s.draw = {}, [], [], 0, spec.get('draw', 0)  # `draw`: with the seed, which stains and dents it gets
        for name in ('outline', 'disc'):
            p, z = flat(spec[name], .06); p = p + [seat, 0]; n = np.hypot(*np.diff(p, axis=0).T).sum(); s.stretch[name] = (at, at + n); at += n; P.append(p); Z += z
        p = np.concatenate([P[0]] + [q[1:] for q in P[1:]]); q = np.hypot(*np.diff(p, axis=0).T); S = np.r_[0, np.cumsum(q)]; s.P, s.S, s.Z, s.long = p, S, Z, S[-1]
        s.g = np.arange(0, s.long + DS, DS); s.t = np.interp(s.g, S, p[:, 0]); s.r = np.interp(s.g, S, p[:, 1])
        s.names = sorted(set(Z)); s.z = np.array([s.names.index(z) for z in Z])[np.clip(np.searchsorted(S, s.g, 'right') - 1, 0, len(Z) - 1)]
        off = lambda mm: (lambda a, b, k: ((s.t - a) * -np.gradient(k[1]) + (s.r - b) * np.gradient(k[0])) / np.maximum(np.hypot(np.gradient(k[0]), np.gradient(k[1])), 1e-6))(gaussian_filter1d(s.t, mm / DS), gaussian_filter1d(s.r, mm / DS), (gaussian_filter1d(s.t, 4), gaussian_filter1d(s.r, 4)))
        near, wide = off(.8), off(2.2); s.edge = gaussian_filter1d(np.clip(near / .16, 0, 1), 4); s.pit = gaussian_filter1d(np.clip(-near / .16, 0, 1) * .5 + np.clip(-wide / .7, 0, 1) * .6, 4)
    def at(s, t, name='outline'):
        a, b = s.stretch[name]; k = (s.g >= a) & (s.g <= b); return s.g[k][np.argmin(abs(s.t[k] - t))]

def normals(P):
    """Each point's normals before and after it: shared, weighed by length, unless the outline turns by more than 50 degrees there. A small bevel so bends the light between two true faces."""
    d = np.diff(P, axis=0); L = np.hypot(*d.T); n = np.c_[-d[:, 1], d[:, 0]] / L[:, None]; A, B = np.zeros_like(P), np.zeros_like(P); A[0] = B[0] = n[0]; A[-1] = B[-1] = n[-1]
    for i in range(1, len(P) - 1):
        a, b = n[i - 1], n[i]
        if a @ b > math.cos(math.radians(50)): m = a * L[i - 1] + b * L[i]; A[i] = B[i] = m / np.hypot(*m)
        else: A[i], B[i] = a, b
    if P[0][1] < 1e-6 and abs(n[0][0]) > .5: A[0] = B[0] = [math.copysign(1, n[0][0]), 0]
    return A, B

def fewer(P, hold, tol):
    """Which points stay when none may leave the outline by more than tol; those in `hold` always do."""
    keep = set(hold)
    def cut(a, b):
        if b - a < 2: return
        d = P[b] - P[a]; q = P[a + 1:b] - P[a]; e = abs(d[0] * q[:, 1] - d[1] * q[:, 0]) / max(np.hypot(*d), 1e-9); i = int(e.argmax())
        if e[i] > tol: keep.add(a + 1 + i); cut(a, a + 1 + i); cut(a + 1 + i, b)
    h = sorted(keep); [cut(a, b) for a, b in zip(h, h[1:])]; return sorted(keep)

# ---- the canvas: a stretch of a part unrolled (cyl), or its end seen straight on (disc)
class Canvas:
    def __init__(c, part, kind, s0, s1, d, seed):
        c.part, c.kind, c.s0, c.s1, c.seed = part, kind, s0, s1, seed; k = (part.g >= s0 - DS) & (part.g <= s1 + DS); c.R = part.r[k].max(); c.d = d
        if kind == 'cyl':
            c.w, c.h = max(8, round(TAU * c.R * d)), max(8, round((s1 - s0) * d)); y, x = np.mgrid[-RIM:c.h + RIM, -RIM:c.w + RIM] + .5
            c.s = np.clip(s0 + y / c.h * (s1 - s0), s0, s1); c.x = x / c.w * TAU * c.R; c.y = -(y / c.h) * (s1 - s0); c.dx = c.w / (TAU * c.R); c.dy = c.h / (s1 - s0)
        else:
            c.w = c.h = max(8, round(2 * c.R * d)); y, x = np.mgrid[-RIM:c.h + RIM, -RIM:c.w + RIM] + .5; c.dx = c.dy = c.w / (2 * c.R); c.x = x / c.dx - c.R; c.y = c.R - y / c.dy
            q = np.flatnonzero(k); r = part.r[q] - np.arange(len(q)) * 1e-7; c.s = np.interp(np.hypot(c.x, c.y), r[::-1], part.g[q][::-1])
        c.i = np.clip((c.s / DS).astype(int), 0, len(part.g) - 1); c.shape = c.s.shape; c.n = 0
    def of(c, a): return a[c.i]
    def rng(c): c.n += 1; return np.random.default_rng([c.seed, c.n, int(c.part.draw + c.s0)])
    def pad(c, a): return np.pad(np.pad(a, ((RIM, RIM), (0, 0)), 'reflect'), ((0, 0), (RIM, RIM)), 'wrap' if c.kind == 'cyl' else 'reflect')
    def noise(c, mm, along=None):
        """Even noise of unit spread whose grains are about mm wide; `along`: their size along the axis. It closes round the body."""
        a = gaussian_filter(c.rng().standard_normal((c.h, c.w)).astype(np.float32), (max(.35, (along or mm) * c.dy / 2), max(.35, mm * c.dx / 2)), mode=('reflect', 'wrap')); return c.pad((a - a.mean()) / a.std())
    def rings(c, mm):
        """Marks of a turning tool: the same all the way round, a little stronger here than there."""
        g = c.rng().standard_normal(len(c.part.g)); g = gaussian_filter1d(g, mm / DS / 2); g = (g / g.std())[c.i]; return g * np.clip(1 + .45 * c.noise(26), .1, 2)
    def scan(c, name, mm, turn=False):
        """A photographed surface (CC0), 0 to 1, a tile about mm wide, laid so that it closes round the body."""
        n = max(1, round(TAU * c.R / mm)) if c.kind == 'cyl' else 1; mm = TAU * c.R / n if c.kind == 'cyl' else mm; im = Image.open(H / 'scans' / f'{name}.jpg').convert('L')
        if turn: im = im.transpose(Image.Transpose.ROTATE_90)
        a = np.asarray(im.resize((max(8, round(mm * c.dx)), max(8, round(mm * c.dx * im.height / im.width))), Image.LANCZOS), np.float32) / 255; o = c.rng().random(2)
        return map_coordinates(a, [((-c.y / mm * im.width / im.height + o[0]) % 1) * a.shape[0], ((c.x / mm + o[1]) % 1) * a.shape[1]], order=1, mode='grid-wrap')
    def ring(c, a, b, soft=.25, wob=0): t = c.of(c.part.t) + (wob * c.noise(5) if wob else 0); return step(a - soft, a + soft, t) * (1 - step(b - soft, b + soft, t))

FACE = {}
def face(name, cap):
    f, w = dict(stencil=('BarlowCondensed-SemiBold.ttf', 0), stamp=('BarlowCondensed-Regular.ttf', 0), serif=('StardosStencil-Bold.ttf', 0), east=('RobotoCondensed-wght.ttf', 560), eaststamp=('RobotoCondensed-wght.ttf', 380))[name]
    k = (name, round(cap)); 
    if k not in FACE:
        g = lambda z: (lambda F: (F.set_variation_by_axes([w]) if w else None, F)[1])(ImageFont.truetype(str(next(d / f for d in (H / 'fonts', ROOT / 'assets/fonts') if (d / f).exists())), max(4, round(z)))); a = g(200).getbbox('H'); FACE[k] = g(200 * cap / (a[3] - a[1]))
    return FACE[k]

def letters(c, items, stamp=False):
    """Letters by stencil or stamp as a mask: each set by hand, so none sits quite true."""
    Q = 3; big = Image.new('L', (c.shape[1] * Q, c.shape[0] * Q)); rng = c.rng(); z = 0
    for q in items:
        px = q['cap'] * c.dx * Q; east = any('Ѐ' <= a <= 'ӿ' for a in q['text']) or q.get('east'); f = face(q.get('font') or ('eaststamp' if east and stamp else 'east' if east else 'stamp' if stamp else 'stencil'), px)
        gap = px * (.10 if stamp else .07); W = [f.getlength(a) + gap for a in q['text']]; im = Image.new('L', (int(sum(W) + 4 * px), int(px * 3))); x = 2 * px; d = ImageDraw.Draw(im)
        for a, w in zip(q['text'], W):
            j = rng.normal(0, .022 if stamp else .010, 2) * px; d.text((x + j[0], px * 2 + j[1]), a, font=f, fill=255, anchor='ls', stroke_width=0 if stamp or q.get('font') else max(1, round(px * .016)))
            if q.get('bridge') and a in '068BDOPRБОФРЯ9': b = px * .055; m = x + j[0] + (w - gap) / 2; d.rectangle((m - b, 0, m + b, px * 3), fill=0)
            x += w
        x0 = 2 * px; im = im.crop((int(x0 - px * .6), int(px * .4), int(x + px * .6), int(px * 2.6)))
        if c.kind == 'cyl':
            i = np.argmin(abs(np.where((c.part.g >= c.s0) & (c.part.g <= c.s1), c.part.t, 1e9) - q['t'])); im = im.resize((max(1, round(im.width * c.R / c.part.r[i])), im.height), Image.LANCZOS)
            im = im.rotate(rng.normal(0, .5), Image.BICUBIC, True); y = ((c.part.g[i] - c.s0) * c.dy + RIM) * Q; X = [(q['deg'] / 360 * c.w + o * c.w + RIM) * Q for o in (-1, 0, 1)]
        else: im = im.rotate(q.get('turn', 0) + rng.normal(0, .8), Image.BICUBIC, True); X = [((q['x'] + c.R) * c.dx + RIM) * Q]; y = ((c.R - q['y']) * c.dy + RIM) * Q
        for x in X: big.paste(255, (round(x - im.width / 2), round(y - im.height / 2)), im)
    return np.asarray(big.resize((c.shape[1], c.shape[0]), Image.BOX), np.float32) / 255

def aged(c, spec, u, fingers, col, rough, metal):
    """What years of store, truck and rack leave on a case: smoky stains with tide lines, runs, a dark foot, dull places where hands hold it, a few rubbed bright, rust where there is steel. `u`: mm below the mouth. Below the cut each round has stains of its own."""
    g = spec['age']; own = step(spec['cut'] + 6, spec['cut'] + 80, u); q = MAT[g['of']]
    def N(*a):
        x, k = c.noise(*a), c.seed; c.seed = spec.get('own', k); y = c.noise(*a); c.seed = k; return x * np.sqrt(1 - own) + y * np.sqrt(own)
    broad, soft, fine, shape, where, tint = N(80, 140), N(20, 44), N(4), N(42, 100), N(60), N(48, 80); tide = shape + .28 * soft + .05 * fine
    smoke = step(.0, 1.3, broad + .5 * soft + .12 * fine); line = np.exp(-((tide - .55) / .06) ** 2) * step(-.4, .8, where); fill = step(.52, .62, tide) * step(-.4, .8, where); runs = step(1.5, 2.6, N(3.2, 170) + .5 * where)
    foot = step(*g['foot'], u + 16 * soft + 5 * broad); hold = sum(np.exp(-((u - m + 9 * soft) / w) ** 2) for m, w in g['hold']) * np.clip(.65 + .35 * where, 0, 1) * (.45 + .75 * fingers); ring = sum(c.ring(a, b, .8, .5) for a, b in g['rings']) * np.clip(.7 + .4 * where, 0, 1)
    rub = np.zeros(c.shape); C = TAU * c.R; worn = N(1.6, 30)
    for m, deg, w, h in g['rubbed']: dx = (c.x - deg / 360 * C + C / 2) % C - C / 2; rub = np.maximum(rub, step(-1.1, 1.7, 1 - (dx / w) ** 2 - ((u - m) / h) ** 2 + .75 * soft + .22 * fine + .25 * worn))
    dark = 1 - (1 - .72 * smoke) * (1 - .38 * fill) * (1 - .55 * line) * (1 - .45 * runs) * (1 - .85 * foot * np.clip(.85 + .2 * soft, 0, 1)) * (1 - .70 * np.clip(hold, 0, 1)) * (1 - .45 * ring); dark = np.clip(g['much'] * dark * (1 - .85 * rub), 0, .90)
    col = col * (1 + tint[..., None] * np.array(g['tint'])); col = over(col, lin(q['stain']), dark); col = over(col, lin(q['rubbed']), .55 * rub * g['shine']); rough = rough + .20 * dark - .10 * rub * g['shine']; metal = metal * (1 - .12 * dark)
    if 'rust' in g:
        a, b, k = g['rust']; f = k * step(1.1, 2.9, N(11, 22) + .5 * soft + .35 * fine) * step(a, a + 60, u) * (1 - step(b - 40, b, u)) + .8 * k * step(2.5, 3.2, N(1.6) + .5 * soft + .3 * where); f = np.clip(f, 0, 1); col = over(col, lin(q['rust']), f); rough = mix(rough, .74, f); metal = metal * (1 - .12 * f)
    return col, rough, metal

def surface(c, spec, ink, stamps):
    """Colour (linear), roughness, metal, occlusion and height (mm) of a canvas: bare material, then paint, wear, ink and marks, in the order a round gets them."""
    N = c.noise; big, mid, small, dot = N(34), N(9), N(2.4), N(.6); streak = N(3, 60); swirl, grain = (N(60, 1.6), N(1.3, 70)) if c.kind == 'cyl' else (c.rings(1.7), N(5)); edge, pit, t = c.of(c.part.edge), c.of(c.part.pit), c.of(c.part.t); z = c.of(c.part.z)
    fingers, spots = c.scan('fingers', 120), c.scan('spots', 170); case = 'cut' in spec
    wild, along = c.scan('scratch_wild', 210), c.scan('scratch_along', 230, True); hair = np.clip(step(.25, .8, wild) + step(.3, .85, along) * .8, 0, 1) * step(-.9, .9, big + .4 * mid)
    col = np.zeros(c.shape + (3,)); rough, metal, h, ao = (np.zeros(c.shape) for _ in range(4)); ao += 1; lathe, coarse = c.rings(.45), c.rings(2.2)
    for i, name in enumerate(c.part.names):
        m = z == i
        if not m.any(): continue
        q = MAT[name]; k = q['kind']; cut = q['lathe'] > .009; line = swirl if cut else grain; f = {'steel': .42 + .24 * big + .20 * mid + .14 * small, 'sinter': .45 + .16 * mid + .22 * small + .14 * dot, 'metal': .42 + (.26 * N(85, 120) + .15 * big + .07 * mid if case else .30 * big + .18 * mid) + .6 * (spots - .22) + .05 * line,
                                           'lacquer': .40 + .22 * big + .14 * mid + .08 * line + .6 * (spots - .22), 'flat': .5 + .2 * mid + .1 * dot}[k]; f = np.clip(f, 0, 1)
        a = over(np.broadcast_to(lin(q['srgb']), c.shape + (3,)), lin(q['dull']), f); shine = 1 + (.07 * lathe + .05 * coarse) * cut + (.035 if cut else .02) * line + .03 * dot
        g = q['rough'] + dict(steel=.20, sinter=.10, metal=.20, lacquer=.12, flat=.05)[k] * f + (.035 if cut else .02) * line + .02 * dot; e = edge * (.75 if k in ('sinter', 'metal', 'steel') else .25) * step(-1.2, .6, mid)
        a = over(a * shine[..., None], np.minimum(lin(q['srgb']) * 1.7, .85), e * .8); g = g - .12 * e; M = q['metal'] * (1 - dict(steel=.45, sinter=.35, metal=.10, lacquer=.25, flat=0)[k] * f) + .25 * e
        dirt = np.clip(pit * (.75 + .25 * mid), 0, 1); a = over(a, lin([40, 34, 28]), .62 * dirt); g = g + .18 * dirt; M = M * (1 - .5 * dirt)
        # what rubs along a rack or a hand leaves: bright hairlines, and grease
        s = hair * dict(steel=.45, sinter=.25, metal=.40, lacquer=.55, flat=0)[k]; a = over(a, np.minimum(lin(q['srgb']) * 1.9, .8), s * .55); g = g + .10 * (fingers - .35) * (k != 'flat') - .05 * s
        if k in ('lacquer', 'steel'): r = step(2.35, 3.0, .8 * small + .75 * dot + .45 * big + .9 * dirt); a = over(a, lin([88, 60, 44]), r * .7); g = mix(g, .85, r); M = M * (1 - r)
        col[m], rough[m], metal[m] = a[m], g[m], np.clip(M, 0, 1)[m]
        h += np.where(m, q['lathe'] * (.6 * lathe + 1.0 * coarse) * cut + q['wave'] * (N(46) if cut else N(38, 190)) + (.020 * dot + .014 * small if k == 'sinter' else .004 * dot) - .008 * s, 0)
    if case and c.kind == 'cyl':
        u = t - c.part.t[np.argmin(abs(c.part.g - c.part.stretch['outline'][0]))]; a, b, k = spec['anneal']; w = 9 * mid + 5 * big; f = k * step(a - 4, a + 10, u + w * .4) * (1 - step(b - 34, b + 14, u + w)); col *= (1 - f[..., None] * (1 - np.array([.80, .66, .52]))); rough += .08 * f
        if 'smoky' in spec: col *= (1 - .22 * step(*spec['smoky'], u + 8 * mid) * (.6 + .3 * small).clip(0, 1))[..., None]
        col, rough, metal = aged(c, spec, u, fingers, col, rough, metal)
        rng = c.rng(); dent = np.zeros(c.shape)
        for _ in range(7):
            s0 = rng.uniform(c.s0 + 60, c.s1 - 30); x0 = rng.uniform(0, TAU * c.R); w = rng.uniform(4, 11); dx = (c.x - x0 + TAU * c.R / 2) % (TAU * c.R) - TAU * c.R / 2; dent += rng.uniform(.10, .32) * np.exp(-(dx / w) ** 2 - ((c.s - s0) / (w * rng.uniform(.8, 2.2))) ** 2)
        h -= dent
    for k in spec.get('knurl', []): m = c.ring(k['from'], k['to'], .3); n = round(TAU * c.R / k['every']); w = np.abs(((c.x / (TAU * c.R) * n) % 1) * 2 - 1); h += m * k['deep'] * w; col *= (1 - .45 * m * (1 - w))[..., None]; ao *= 1 - .3 * m * (1 - w)
    # paint: a film with an edge of its own, thin or gone where the round touches wood, steel and hands
    film = np.zeros(c.shape)
    if spec.get('paint'):
        chips = c.scan('chips', 190); skin = np.zeros(c.shape + (3,)); pr = np.zeros(c.shape); ends = [x for q in spec['paint'] for x in (q['from'], q['to']) if 60 < x < c.part.t.max() - 1]; bare = np.minimum.reduce([abs(t - x) for x in ends])
        for q in spec['paint']: p = c.ring(q['from'] if q['from'] > 0 else -9, q['to'] if q['to'] < c.part.t[c.part.g <= c.part.stretch['outline'][1]].max() - .5 else 1e4, .22, .28); w = MAT['paint'][q['colour']]; tone = 1 + .055 * mid + .05 * big + .05 * streak + .02 * dot; skin = over(skin, lin(w['srgb']), p) if film.any() else np.broadcast_to(lin(w['srgb']), skin.shape).copy(); skin = skin * tone[..., None] if q is spec['paint'][-1] else skin; pr = mix(pr, w['rough'], p); film = np.maximum(film, p)
        film = film * np.isin(z, [n for n, name in enumerate(c.part.names) if name == 'steel'])
        land = step(.985, .998, c.of(c.part.r) / c.part.r[c.part.t < spec['seat'] - 40].max()) if c.kind == 'cyl' else 0; rub = 1.0 * edge + .5 * land + .9 * np.exp(-bare / 5.0) + .5 * np.exp(-t / 5.0); gone = np.clip(step(.35, .75, chips) * step(.95, 1.75, .62 * big + .35 * mid + .8 * rub) + step(1.55, 2.1, 1.15 * rub + .45 * mid + .40 * small + .18 * dot), 0, 1)
        gone = np.clip(gone + step(.55, .95, along * step(.7, 1.6, big + .5 * mid)) * .8, 0, 1); film = film * (1 - gone); worn = np.clip(.40 * rub + .55 * hair * .6 + .10 * mid, 0, 1)
        skin = over(skin, np.minimum(skin * 1.7 + .012, .8), np.clip(.5 * hair + .20 * worn, 0, 1)); skin = over(skin, lin([58, 47, 36]), np.clip(.55 * pit + .10 * step(.4, 1.6, big), 0, 1) * .8)
        skin = skin * (1 - .16 * step(.35, .8, fingers) * step(0, 1.2, mid + .5 * big))[..., None]; pr = pr + .07 * big + .05 * mid + .16 * (fingers - .35) - .10 * worn + .02 * dot + .10 * pit
        col = col * (1 - film[..., None]) + skin * film[..., None]; rough = mix(rough, pr, film); metal = metal * (1 - film); h += .05 * gaussian_filter(film, .7) + film * (.006 * small + .008 * streak + .011 * N(1.5, 45) + .003 * dot)
    if ink:
        for tint in {q['colour'] for q in ink}: a = letters(c, [q for q in ink if q['colour'] == tint]); a = step(.22, .72, a) * np.clip(.96 + .06 * small + .04 * dot, 0, 1) * (1 - (step(.45, .9, gone) if film.any() else 0)) * (1 - .18 * hair); col = over(col, lin(MAT['ink'][tint]), a); rough = mix(rough, .92, a); metal = metal * (1 - a * (tint not in MAT['ink_keeps_metal'])); h += .012 * a
    if stamps: a = gaussian_filter(letters(c, stamps, True), .5); h -= .24 * a; col *= (1 - .72 * a)[..., None]; ao *= 1 - .35 * a; rough += .1 * a
    for q in spec.get('pits', []):
        if ('t' in q) != (c.kind == 'cyl'): continue
        if c.kind == 'cyl':
            i = np.argmin(abs(np.where((c.part.g >= c.s0) & (c.part.g <= c.s1), c.part.t, 1e9) - q['t'])); C = TAU * c.R; dx = ((c.x - q['deg'] / 360 * C + C / 2) % C - C / 2) * c.part.r[i] / c.R; dy = c.s - c.part.g[i]
            if abs(q['t'] - c.part.t[i]) > 1: continue
        else: dx, dy = c.x - q['x'], c.y - q['y']
        f = q['round'] - np.hypot(dx, dy) if 'round' in q else np.minimum(q['w'] / 2 - abs(dx), q['h'] / 2 - abs(dy)); m = step(-.25, .35, f)
        if q.get('screw'): rim = np.exp(-(f / .45) ** 2); slot = step(-.2, .3, .55 - abs(dx * .3 + dy * .954)) * m; h -= .35 * rim + .5 * slot; col = over(col, lin([150, 138, 116]), .55 * m * (1 - rim) * (1 - slot)); col *= (1 - .75 * np.maximum(rim, slot))[..., None]
        else: h -= q['deep'] * .5 * m; col *= (1 - .72 * m)[..., None]; ao *= 1 - .55 * m; rough = mix(rough, .7, m)
    ao = ao * (1 - .62 * np.clip(pit, 0, 1))
    return np.clip(col, 0, 1), np.clip(rough, .18, .95), np.clip(metal, 0, 1), np.clip(ao, 0, 1), h

# ---- islands and their places on the sheet
class Island:
    def __init__(i, key, part, kind, s0, s1, dens, share, run): i.key, i.part, i.kind, i.s0, i.s1, i.dens, i.share, i.run = key, part, kind, s0, s1, dens * share, share, run; k = (part.g >= run[0] - DS) & (part.g <= run[1] + DS); i.R = part.r[k].max(); i.mm = (TAU * i.R, s1 - s0) if kind == 'cyl' else (2 * i.R, 2 * i.R)
def pack(L, d):
    """Best-short-side places for all islands at d texels a mm, or None."""
    free, got = [(0, 0, *SHEET)], {}
    for i in sorted(L, key=lambda i: -max(i.mm) * i.dens):
        w, h = (math.ceil(max(8, x * i.dens * d)) + 1 + 2 * PAD for x in i.mm); best = None
        for x, y, W, H_ in free:
            for turn, (a, b) in enumerate(((w, h), (h, w))):
                if a <= W and b <= H_ and (best is None or min(W - a, H_ - b) < best[0]): best = (min(W - a, H_ - b), x, y, a, b, turn)
        if not best: return None
        _, x, y, a, b, turn = best; got[i.key] = (x, y, turn); new = []
        for X, Y, W, H_ in free:
            if x >= X + W or x + a <= X or y >= Y + H_ or y + b <= Y: new.append((X, Y, W, H_)); continue
            if x > X: new.append((X, Y, x - X, H_))
            if x + a < X + W: new.append((x + a, Y, X + W - x - a, H_))
            if y > Y: new.append((X, Y, W, y - Y))
            if y + b < Y + H_: new.append((X, y + b, W, Y + H_ - y - b))
        free = [p for n, p in enumerate(new) if not any(m != n and q[0] <= p[0] and q[1] <= p[1] and q[0] + q[2] >= p[0] + p[2] and q[1] + q[3] >= p[1] + p[3] and (q != p or m < n) for m, q in enumerate(new))]
    return got

# ---- meshes
def turned(isl, P, S, sides, where, d):
    """A stretch of outline turned round the axis: positions (m), normals, tangents, sheet coordinates, triangles."""
    A, B = normals(P); rings = []; n = len(P)
    for i in range(n): rings.append((P[i], S[i], A[i])) if i == 0 or i == n - 1 or np.allclose(A[i], B[i]) else rings.extend([(P[i], S[i], A[i]), (P[i], S[i], B[i])])
    if n > 1: rings[0] = (P[0], S[0], B[0])
    a = np.linspace(0, TAU, sides + 1); co, si = np.cos(a), np.sin(a); x0, y0, turn = where[isl.key]; V, N, T, U = [], [], [], []
    for (t, r), s, (nt, nr) in rings:
        p = np.c_[r * co, -r * si, np.full(sides + 1, t)]; V.append(p / 1000); N.append(np.c_[nr * co, -nr * si, np.full(sides + 1, nt)])
        if isl.kind == 'cyl': u, v = a / TAU * isl.w, np.full(sides + 1, (s - isl.s0) / (isl.s1 - isl.s0) * isl.h); right = np.c_[-si, -co, 0 * a]
        else: u, v = (p[:, 0] + isl.R) / (2 * isl.R) * isl.w, (isl.R - p[:, 1]) / (2 * isl.R) * isl.h; right = np.tile([1., 0, 0], (sides + 1, 1))
        up = np.cross(N[-1], right); right = np.cross(up, N[-1]); right /= np.maximum(np.linalg.norm(right, axis=1, keepdims=True), 1e-9); up = np.cross(N[-1], right)
        if turn: U.append(np.c_[x0 + PAD + isl.h - v, y0 + PAD + u]); T.append(np.c_[up, np.ones(sides + 1)])
        else: U.append(np.c_[x0 + PAD + u, y0 + PAD + v]); T.append(np.c_[right, np.ones(sides + 1)])
    V, N, T, U = (np.concatenate(x) for x in (V, N, T, U)); I = []; w = sides + 1
    for k in range(len(rings) - 1):
        (p, *_), (q, *_) = rings[k], rings[k + 1]
        if np.allclose(p, q): continue
        for j in range(sides):
            a0, a1, b0, b1 = k * w + j, k * w + j + 1, (k + 1) * w + j, (k + 1) * w + j + 1
            if p[1] > 1e-6: I.append((a0, b0, a1))
            if q[1] > 1e-6: I.append((a1, b0, b1))
    I = np.array(I); f = np.cross(V[I[:, 1]] - V[I[:, 0]], V[I[:, 2]] - V[I[:, 0]]); I = np.where(((f * N[I].sum(1)).sum(1) < 0)[:, None], I[:, ::-1], I); return V, N, T, U / SHEET, I

def join(L): n = np.cumsum([0] + [len(m[0]) for m in L]); return tuple(np.concatenate([m[k] for m in L]) for k in range(4)) + (np.concatenate([m[4] + o for m, o in zip(L, n)]),)

def points(isl, tol): P, Z = isl.fine; return P, isl.S
def mesh(isles, sides, where, d, most=0, until=None):
    """The mesh of some islands of one part; with `most`, as many outline points as that many triangles allow. `until`: nothing behind this t."""
    L = []
    for i in isles:
        part = i.part; k = (part.S > i.s0 + 1e-6) & (part.S < i.s1 - 1e-6); f = lambda s: [np.interp(s, part.S, part.P[:, 0]), np.interp(s, part.S, part.P[:, 1])]; P = np.array([f(i.s0), *part.P[k], f(i.s1)]); S = np.r_[i.s0, part.S[k], i.s1]
        if until is not None and i.kind == 'cyl': b = P[:, 0] <= until; P, S = P[b], S[b]
        if len(P) > 1: L.append((i, P, S))
    def built(tol): return join([turned(i, P[q], S[q], sides, where, d) for i, P, S in L for q in [fewer(P, [0, len(P) - 1], tol) if tol else list(range(len(P)))]])
    if not most: return built(0)
    a, b = .02, 30.
    for _ in range(22): m = math.sqrt(a * b); a, b = (a, m) if len(built(m)[4]) <= most else (m, b)
    return built(b)

def glb(path, made, sheet):
    """One node, one mesh, one material."""
    B = bytearray(); views, acc = [], []
    def put(a, kind, target, box=False):
        while len(B) % 4: B.append(0)
        a = a.astype(np.uint16 if kind == 'SCALAR' else np.float32); views.append(dict(buffer=0, byteOffset=len(B), byteLength=a.nbytes, target=target)); B.extend(a.tobytes()); acc.append(dict(bufferView=len(views) - 1, componentType=5123 if kind == 'SCALAR' else 5126, count=a.size if kind == 'SCALAR' else len(a), type=kind, **(dict(min=a.min(0).tolist(), max=a.max(0).tolist()) if box else {}))); return len(acc) - 1
    V, N, T, U, I = made; assert len(V) < 65536; drawn = dict(attributes=dict(POSITION=put(V, 'VEC3', 34962, True), NORMAL=put(N, 'VEC3', 34962), TANGENT=put(T, 'VEC4', 34962), TEXCOORD_0=put(U, 'VEC2', 34962)), indices=put(I.ravel(), 'SCALAR', 34963), material=0)
    J = json.dumps(dict(asset=dict(version='2.0', generator='scripts/rounds/make.py'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name='Shell', mesh=0)], meshes=[dict(primitives=[drawn])],
        materials=[dict(name=f'round_{sheet}', pbrMetallicRoughness=dict(baseColorTexture=dict(index=0), metallicRoughnessTexture=dict(index=1), metallicFactor=1, roughnessFactor=1), normalTexture=dict(index=2), occlusionTexture=dict(index=1))],
        textures=[dict(source=i, sampler=0) for i in range(3)], images=[dict(uri=f'{sheet}_{k}.ktx2') for k in ('base', 'orm', 'normal')], samplers=[dict(magFilter=9729, minFilter=9987, wrapS=33071, wrapT=33071)], bufferViews=views, accessors=acc, buffers=[dict(byteLength=len(B))]), separators=(',', ':')).encode()
    J += b' ' * (-len(J) % 4); B += b'\0' * (-len(B) % 4); Path(path).write_bytes(struct.pack('<4sII', b'glTF', 2, 28 + len(J) + len(B)) + struct.pack('<I4s', len(J), b'JSON') + J + struct.pack('<I4s', len(B), b'BIN\0') + B)

def gun(sheet, ids):
    R = [load(i) for i in ids]; case = load(R[0]['case']); L, runs = {}, []; C0 = Part(case)
    def run(key, part, kind, s0, s1, dens, spec, ink, stamps, cuts=(), seed=0, share=(1, 1)):
        e = [s0, *cuts, s1]; I = [Island(k, part, kind, a, b, dens, q, (s0, s1)) for k, a, b, q in zip(key, e, e[1:], share)]
        for i in I: L.setdefault(i.key, i)
        runs.append((I, kind, dens, spec, ink, stamps, seed)); return [L[i.key] for i in I]
    st = C0.stretch; cut = C0.at(case['cut']); of = {}
    for r in R:
        i = r['id']; p = Part(r); a, b = p.stretch['outline']; cuts = [p.at(t) for t in r.get('split', [])]; e = [a, *cuts, b]; dens = r.get('dense', [1]); isl = []
        for n, (x, y) in enumerate(zip(e, e[1:])): inside = lambda q: p.at(q['t']) > x and p.at(q['t']) <= y; isl += run([f'{i}.{n}'], p, 'cyl', x, y, dens[n], r, [q for q in r['ink'] if inside(q)], [q for q in r.get('stamps', []) if inside(q)], seed=r['seed'])
        isl += run([f'{i}.disc'], p, 'disc', *p.stretch['disc'], .8, r, [], [], seed=r['seed'])
        side = run(['case.high', f'{i}.low'], C0, 'cyl', *st['outline'], 1.25, case | {'own': r['seed']}, [{**q, 't': q['u']} for q in r['caseink']], [], [cut], seed=case['seed'], share=(.64, 1)); foot = run([f'{i}.foot'], C0, 'disc', *st['disc'], 1.15, case, r['baseink'], case['stamps'], seed=case['seed'])
        of[i] = (p, isl, [*side, *foot])
    a, b = .1, CAP
    for _ in range(18): m = (a + b) / 2; a, b = (m, b) if pack(L.values(), m) else (a, m)
    d = a; where = pack(L.values(), d); W, H_ = SHEET; base, orm, nrm = np.zeros((H_, W, 3)), np.zeros((H_, W, 3)), np.zeros((H_, W, 3)); base += .05; orm += [1, .6, 0]; nrm += [.5, .5, 1]; drawn = set(); used = 0
    for I, kind, dens, spec, ink, stamps, seed in runs:
        c = Canvas(I[0].part, kind, *I[0].run, d * dens, seed); F = None
        for i in I:
            i = L[i.key]; y0 = round((i.s0 - c.s0) * c.dy) if kind == 'cyl' else 0; y1 = round((i.s1 - c.s0) * c.dy) if kind == 'cyl' else c.h; i.w, i.h = round(c.w * i.share), round((y1 - y0) * i.share)
            if i.key in drawn: continue
            drawn.add(i.key)
            if F is None:
                col, rough, metal, ao, h = surface(c, spec, ink, stamps); true = np.maximum(c.of(c.part.r) / c.R, .15) if kind == 'cyl' else 1
                gx, gu = np.clip(np.gradient(h, axis=1) * c.dx / true, -1.2, 1.2), np.clip(-np.gradient(h, axis=0) * c.dy, -1.2, 1.2); q = np.sqrt(gx ** 2 + gu ** 2 + 1); F = [col, np.dstack([ao, rough, metal]), np.dstack([-gx / q, -gu / q, 1 / q])]
            x, y, turn = where[i.key]; X, Y = c.w / i.w * PAD, (y1 - y0) / i.h * PAD; box = (RIM - X, RIM + y0 - Y, RIM + c.w + X, RIM + y1 + Y)
            for dst, a in zip((base, orm, nrm), F):
                a = np.dstack([np.asarray(Image.fromarray(a[..., k].astype(np.float32)).resize((i.w + 2 * PAD, i.h + 2 * PAD), Image.BILINEAR, box)) for k in range(3)])
                if dst is nrm: a = (np.dstack([a[..., 1], -a[..., 0], a[..., 2]]) if turn else a) * .5 + .5
                if turn: a = np.rot90(a, -1)
                assert y + a.shape[0] <= H_ + 1 and x + a.shape[1] <= W + 1, i.key; a = a[:H_ - y, :W - x]; dst[y:y + a.shape[0], x:x + a.shape[1]] = a
            used += i.h * i.w
    for a, k in ((srgb8(base), 'base'), ((np.clip(orm, 0, 1) * 255 + .5).astype(np.uint8), 'orm'), ((np.clip(nrm, 0, 1) * 255 + .5).astype(np.uint8), 'normal')): encoded(a, k, OUT / f'{sheet}_{k}.ktx2')
    print(sheet, round(d, 2), 'texels a mm,', f'{used / (W * H_):.0%} of the sheet')
    for r in R:
        i = r['id']; p, body, shell = of[i]; whole = (r['seat'] + case['length']) / 1000
        # A rack's shell ends its projectile where the case begins, and lies as the game lays it.
        share = round(MOST['rack'] * .47); head = mesh(body[:-1], SIDES['rack'], where, d, share, r['seat'] + .5); tail = mesh(shell, SIDES['rack'], where, d, MOST['rack'] - len(head[4])); V, N, T, U, I = join([head, (tail[0] + [0, 0, r['seat'] / 1000], *tail[1:])]); laid = lambda a: np.c_[-a[:, 2], a[:, 1], a[:, 0]]
        meshes = dict(near=mesh(body, SIDES['near'], where, d, MOST['near']), flight=mesh(body, SIDES['flight'], where, d, MOST['flight']), rack=(laid(V) + [whole, 0, 0], laid(N), np.c_[laid(T), T[:, 3]], U, I))
        for k, m in meshes.items(): glb(OUT / f'{i}.{k}.glb', m, sheet)
        long = float(meshes['near'][0][:, 2].max()); (OUT / f'{i}.model.ron').write_text(MODEL.format(name=r['name'], caliber=r['caliber'], long=f'{long:.4f}', id=i)); print(i, {k: len(m[4]) for k, m in meshes.items()}, 'triangles,', f'{long:.4f} m,', f'{whole:.4f} m whole')

MODEL = """// The drawn body of the {name}, whose models lie beside this file; written by scripts/rounds/make.py.
// A round names it in its `effects.body` block (`rounds::effects::BodyModel`).
(
    diameter_m: ({caliber}, Measured("the gun's bore; the driving bands stand past it")),
    length_m: ({long}, Measured("tip to tail of the outline in scripts/rounds/data/{id}.json, which names its sources")),
)
"""
# As scripts/encode-tank-ktx2.sh has it for a tank's pictures.
CODEC = dict(base=('-uastc_level', '2', '-mip_srgb'), orm=('-uastc_level', '2', '-linear', '-mip_linear'), normal=('-uastc_level', '3', '-normal_map', '-mip_renorm'))
def encoded(picture, role, out):
    with tempfile.TemporaryDirectory() as d: Image.fromarray(picture).save(f'{d}/a.png'); subprocess.run([ENCODER.binary, '-uastc', *CODEC[role], '-ktx2', '-ktx2_zstandard_level', '9', '-mipmap', '-file', f'{d}/a.png', '-output_file', str(out)], check=True, stdout=subprocess.DEVNULL)

if __name__ == '__main__':
    ENCODER = toolchain.basisu()
    if ENCODER.mismatch: sys.exit(f'basisu: {ENCODER.mismatch}')
    OUT.mkdir(parents=True, exist_ok=True); by = {}
    for f in sorted((H / 'data').glob('*.json')):
        if 'sheet' in (r := json.loads(f.read_text())): by.setdefault(r['sheet'], []).append(f.stem)
    for s, ids in by.items(): gun(s, ids)
