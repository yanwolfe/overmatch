"""Shared by measure.py and show.py: the settings, the scans as triangles, the fits and the cameras.

Settings are millimetres and degrees; everything in memory is metres. The tank's frame: nose along +Y, right along +X,
ground at Z = 0, Y = 0 midway between the first and the last axle.
"""
import argparse, json, math, sys, tomllib, warnings
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

assert bpy.app.background, 'background only: never inside an open Blender'
warnings.filterwarnings('ignore', message='All-NaN|Mean of empty')      # a bearing no scan reached
np.set_printoptions(precision=1, suppress=True, linewidth=200)


# ---------------------------------------------------------------------------------------------- settings
def arguments(describe):
    """The common arguments; `describe` adds the script's own."""
    p = argparse.ArgumentParser()
    p.add_argument('--settings', required=True, type=Path)
    p.add_argument('--sources', required=True, type=Path, help='folder with the models and drawings; only read')
    p.add_argument('--out', required=True, type=Path, help='folder for everything these tools write')
    describe(p)
    a = p.parse_args(sys.argv[sys.argv.index('--') + 1:])
    assert a.out.resolve() != a.sources.resolve(), 'write somewhere else than into the sources'
    a.out.mkdir(parents=True, exist_ok=True)
    return a


class Tank:
    def __init__(self, args):
        self.s = tomllib.loads(args.settings.read_text()); self.files, self.out = args.sources, args.out
        w = self.s['wheels']; self.axles = np.array(w['axles']) / 1000; n = len(self.axles)
        assert abs(self.axles[0] + self.axles[-1]) < 1e-9, 'axles count from the middle of the wheelbase'
        self.length = self.axles[0] - self.axles[-1]; self.radius = w['radius'] / 1000; self.ground = w['shoe'] / 1000
        per_axle = lambda v: np.array(v if isinstance(v[0], list) else [v] * n) / 1000
        self.tyre, self.face = per_axle(w['tyre_x']), per_axle(w['face_x'])
        self.row = w.get('row', n)              # how many wheels stand in one line sideways: fewer than all when they interleave
        self.sources = self.s.get('sources', {}); self.others = [k for k, v in self.sources.items() if not v.get('true_size')]; self.scans = [k for k, v in self.sources.items() if v['scan']]

    def raw(self, k):
        d = np.load(self.out / f'{k}.npz'); return d['V'], d['T'], d['M'], list(d['mats'])

    def rough(self, k):
        """The file's own axes turned so that the nose looks along +Y, at the rough size given in the settings."""
        s = self.sources[k]; a = math.radians(90 - s['nose_deg']); c, d = math.cos(a), math.sin(a)
        return s['metres_per_unit'] * np.array([[c, -d, 0], [d, c, 0], [0, 0, 1.]])

    def stored(self, name):
        f = self.out / name; return json.loads(f.read_text()) if f.exists() else {}

    def store(self, name, value): (self.out / name).write_text(json.dumps(value, indent=1))

    def placed(self, k, level=False):
        """Points and triangles at true size, standing on the ground on its own wheels; `level` = turned about the ring until the hull is level."""
        V, T, M, mats = self.raw(k); S = np.array(self.stored('frames.json')[k]['S'])
        V = V @ S[:3, :3].T + S[:3, 3]; V[:, 2] += self.ground
        return (self.level(k, V, turned=False) + self.pivot(k) if level else V), T, M, mats

    def pivot(self, k):
        """Where the ring's axis passes the hull roof. Until the settings give the source's own, the tank's."""
        s = self.sources[k]; return np.array([*s.get('ring', self.s['ring']), s.get('roof', self.s['roof'])]) / 1000

    def surface(self, k, V, T):
        """Scanned surface only: a scanning program closes holes with big triangles, and those are guesses."""
        fill = self.sources[k].get('fill'); return T if fill is None else T[longest(V, T) < fill / 1000]

    def level(self, k, V, turned=True):
        """Ring axis at the origin, hull roof at Z = 0, hull made level, turret turned to face +Y."""
        s = self.sources[k]; a, b, g = np.radians([s.get('pitch', 0), s.get('roll', 0), s.get('yaw', 0) if turned else 0])
        Rx = np.array([[1, 0, 0], [0, np.cos(a), -np.sin(a)], [0, np.sin(a), np.cos(a)]])
        Ry = np.array([[np.cos(b), 0, np.sin(b)], [0, 1, 0], [-np.sin(b), 0, np.cos(b)]])
        Rz = np.array([[np.cos(g), -np.sin(g), 0], [np.sin(g), np.cos(g), 0], [0, 0, 1]])
        return (V - self.pivot(k)) @ (Rz @ Ry @ Rx).T

    def turret(self, k, turned=True):
        V, T, M, mats = self.placed(k); only = self.sources[k].get('turret_material')
        if only: T = T[M == mats.index(only)]
        T = self.surface(k, V, T); V = self.level(k, V, turned); q = V[T]
        near = (q[:, :, 2].min(1) > -.05) & (q[:, :, 2].max(1) < 1.4) & (np.hypot(q[:, :, 0], q[:, :, 1]).min(1) < 2.2)
        return V, T[near]


# ---------------------------------------------------------------------------------------------- triangles
def tri(V, T):
    """Middle, normal and area of every triangle."""
    a, b, c = V[T[:, 0]], V[T[:, 1]], V[T[:, 2]]; N = np.cross(b - a, c - a); A = np.linalg.norm(N, axis=1); ok = A > 1e-14
    return (a + b + c) / 3, N / np.where(ok, A, 1)[:, None], A / 2


def facets(P, N, A):
    """Neighbours in the file that lie in one plane count as one face with one middle: a modelled wheel has few, broad ones."""
    g = np.cumsum(np.r_[False, ((N[1:] * N[:-1]).sum(1) < 1 - 1e-6) | (np.linalg.norm(P[1:] - P[:-1], axis=1) > .1)]); a = np.bincount(g, A); a = np.where(a > 0, a, 1e-30)
    return np.stack([np.bincount(g, A * P[:, i]) / a for i in range(3)], 1), N[np.r_[True, g[1:] != g[:-1]]], a


def longest(V, T):
    P = V[T]; return np.sqrt(np.max([((P[:, i] - P[:, j]) ** 2).sum(1) for i, j in ((0, 1), (1, 2), (2, 0))], axis=0))


def cut(V, T, axis, at):
    """Line pieces where the plane coordinate[axis] = at crosses the triangles: (k, 2, 3)."""
    s = V[:, axis] - at; t = s[T]; k = (t.min(1) < 0) & (t.max(1) >= 0); T, t = T[k], t[k]; out = np.zeros((len(T), 2, 3)); c = np.zeros(len(T), int)
    for a, b in ((0, 1), (1, 2), (2, 0)):
        x = (t[:, a] < 0) != (t[:, b] < 0); i = np.where(x & (c < 2))[0]; f = (t[i, a] / (t[i, a] - t[i, b]))[:, None]
        out[i, c[i]] = V[T[i, a]] * (1 - f) + V[T[i, b]] * f; c[i] += 1
    return out[c == 2]


def sample(V, T, box, n0, deg, count=60000, seed=0):
    """Points spread evenly by area over the triangles in a box that face within `deg` of n0; and their total area."""
    P, N, A = tri(V, T); b = np.array(box); m = np.ptp(V[T], axis=1).max(1) / 2
    k = ((P > b[:, 0] - m[:, None]) & (P < b[:, 1] + m[:, None])).all(1) & (N @ n0 > np.cos(np.radians(deg))) & (A > 0)
    if not k.any(): return np.zeros((0, 3)), 0
    T, A = T[k], A[k]; g = np.random.default_rng(seed); i = g.choice(len(T), count, p=A / A.sum()); u, v = g.random((2, count)); f = u + v > 1; u[f], v[f] = 1 - u[f], 1 - v[f]
    Q = V[T[i, 0]] + u[:, None] * (V[T[i, 1]] - V[T[i, 0]]) + v[:, None] * (V[T[i, 2]] - V[T[i, 0]]); j = ((Q > b[:, 0]) & (Q < b[:, 1])).all(1)
    return Q[j], A.sum() * j.mean()


# ---------------------------------------------------------------------------------------------- circles
def fit_circle(P, w=None, iters=30, tol=.004):
    """A circle through 2D points, far points losing their say. Returns centre, radius, spread."""
    w0 = np.ones(len(P)) if w is None else w; w = w0
    for _ in range(iters):
        M = np.c_[2 * P, np.ones(len(P))]; b = (P ** 2).sum(1); sw = np.sqrt(w)[:, None]
        s = np.linalg.lstsq(M * sw, b * sw[:, 0], rcond=None)[0]; r = np.sqrt(s[2] + s[0] ** 2 + s[1] ** 2)
        d = np.hypot(P[:, 0] - s[0], P[:, 1] - s[1]) - r; w = w0 / (1 + (d / tol) ** 2)
    i = np.abs(d) < 3 * tol
    return s[0], s[1], r, np.sqrt(np.average(d[i] ** 2, weights=w0[i]))


def even_arc(d, a, floor=.15):
    """Weights that give every 10 degrees of a circle the same say, however much surface it has; and the degrees covered."""
    b = ((np.arctan2(d[:, 1], d[:, 0]) / (2 * np.pi) % 1) * 36).astype(int); share = np.bincount(b, a, 36); full = share > floor * np.median(share[share > 0])
    return np.where(full[b], a / share[b], 0), int(full.sum() * 10)


def hough_arc(P, N2, A, r, lo, hi, width, cell=.01, bins=24):
    """Votes for the centre of a circle of radius r. Each direction adds at most its own share of a full tread, so flat plates score nothing; 1 = a whole tread."""
    sh = tuple(((hi - lo) / cell).astype(int) + 1); H = np.zeros(sh); cap = 2 * np.pi * r / bins * width
    b = ((np.arctan2(N2[:, 1], N2[:, 0]) / (2 * np.pi) % 1) * bins).astype(int) % bins
    ij = np.floor((P - r * N2 - lo) / cell).astype(int); ok = (ij >= 0).all(1) & (ij[:, 0] < sh[0]) & (ij[:, 1] < sh[1])
    for k in range(bins):
        i = ok & (b == k); h = np.bincount(ij[i, 0] * sh[1] + ij[i, 1], A[i], sh[0] * sh[1]).reshape(sh)
        for ax in (0, 1): h = h + np.roll(h, 1, ax) + np.roll(h, -1, ax)
        H += np.minimum(h, cap)
    return H / (cap * bins)


def peaks(K, lo, n, sep, cell=.01):
    K = K.copy(); out = []; k = int(sep / cell)
    for _ in range(n):
        i, j = np.unravel_index(K.argmax(), K.shape); out.append((lo[0] + (i + .5) * cell, lo[1] + (j + .5) * cell, K[i, j])); K[max(0, i - k):i + k + 1, max(0, j - k):j + k + 1] = 0
    return np.array(out)


# ---------------------------------------------------------------------------------------------- plates
def refine(P, n, d, tol, it=30):
    for _ in range(it):
        r = P @ n - d; w = 1 / (1 + (r / tol) ** 2) ** 2 * (np.abs(r) < 4 * tol); c = np.average(P, axis=0, weights=w + 1e-12); Q = (P - c) * np.sqrt(w)[:, None]
        m = np.linalg.eigh(Q.T @ Q)[1][:, 0]; m = m * np.sign(m @ n); n, d = m, m @ c
    return n, d


def plane(P, n0, tol, tries=3000, deg=12, seed=0, inner=.3):
    """The plate under its fittings: the best plane through random triples, then the innermost parallel layer that still holds `inner` of its area."""
    g = np.random.default_rng(seed); S = P[g.choice(len(P), min(4000, len(P)), replace=False)]; best = (0,)
    for _ in range(tries):
        a, b, c = S[g.choice(len(S), 3, replace=False)]; n = np.cross(b - a, c - a); L = np.linalg.norm(n)
        if L < 1e-3: continue
        n = n / L; n = n * np.sign(n @ n0)
        if n @ n0 < np.cos(np.radians(deg)): continue
        s = (np.abs(S @ n - n @ a) < tol).sum()
        if s > best[0]: best = (s, n, n @ a)
    n, d = refine(P, best[1], best[2], tol); r = P @ n - d; h, e = np.histogram(r, np.arange(-.12, .12, .004)); h = np.convolve(h, [1, 1, 1], 'same') / len(P); m = h.max()
    layers = [((e[i] + e[i + 1]) / 2, h[i]) for i in range(1, len(h) - 1) if h[i] >= h[i - 1] and h[i] > h[i + 1] and h[i] >= inner * m and (e[i] + e[i + 1]) / 2 < -.008]
    return refine(P, n, d + layers[0][0], tol) if layers else (n, d)


def patches(P, n, d, tol):
    """The plate fitted again in six patches: how far they differ is how far the answer can be trusted."""
    Q = P[np.abs(P @ n - d) < 3 * tol]; u = np.cross(n, [1, 0, 0]) if abs(n[0]) < .5 else np.cross(n, [0, 0, 1]); u /= np.linalg.norm(u); a, b = Q @ u, Q @ np.cross(n, u)
    ea, eb = np.quantile(a, np.linspace(0, 1, 3)), np.quantile(b, np.linspace(0, 1, 4)); cells = [Q[(a >= ea[i]) & (a <= ea[i + 1]) & (b >= eb[j]) & (b <= eb[j + 1])] for i in range(2) for j in range(3)]
    return [refine(q, n, d, tol)[0] for q in cells if len(q) > 300]


# ---------------------------------------------------------------------------------------------- level slices
PHI = np.arange(0, 360, 1.)                     # bearings: 0 = right, 90 = front


def polar(V, T, h, reach):
    """The outermost radius of the level slice at height h for every bearing, thin fittings filtered out."""
    S = cut(V, T, 2, h)[:, :, :2]; a = np.degrees(np.arctan2(S[:, :, 1], S[:, :, 0])); R = np.full(360, np.nan); d = (a[:, 1] - a[:, 0] + 180) % 360 - 180
    for f in PHI:
        x = (f - a[:, 0] + 180) % 360 - 180; k = (x * d >= 0) & (np.abs(x) <= np.abs(d)) & (np.abs(d) < 90) & (d != 0)
        if not k.any(): continue
        u = np.array([np.cos(np.radians(f)), np.sin(np.radians(f))]); s = S[k]; e = s[:, 1] - s[:, 0]; den = e[:, 0] * u[1] - e[:, 1] * u[0]
        r = (e[:, 0] * s[:, 0, 1] - e[:, 1] * s[:, 0, 0]) / np.where(den == 0, 1, den); r = -r if np.median(r) < 0 else r; r = r[(r > reach[0]) & (r < reach[1])]
        if len(r): R[int(f)] = r.max()
    med = np.nanmedian(np.stack([np.roll(R, i) for i in range(-5, 6)]), 0)
    return np.where(R - med > .012, med, R)


# ---------------------------------------------------------------------------------------------- Blender: meshes, cameras, pictures
def clear():
    for o in list(bpy.data.objects): bpy.data.objects.remove(o)
    for c in list(bpy.data.collections): bpy.data.collections.remove(c)


def ours(body, into):
    """Copies a collection, given as file.blend:Collection, into this file."""
    file, _, name = body.partition('.blend:'); file += '.blend'
    with bpy.data.libraries.load(file, link=False) as (src, dst): dst.collections = [name] if name in src.collections else []
    assert dst.collections, f'{file} has no collection {name!r}'; into.children.link(dst.collections[0])


def mesh(name, V, T, colour=None, into=None):
    used, F = np.unique(T, return_inverse=True); V = np.asarray(V, np.float32)[used]; F = F.astype(np.int32).ravel(); me = bpy.data.meshes.new(name)
    me.vertices.add(len(V)); me.vertices.foreach_set('co', V.ravel()); me.loops.add(F.size); me.loops.foreach_set('vertex_index', F)
    me.polygons.add(F.size // 3); me.polygons.foreach_set('loop_start', np.arange(0, F.size, 3, dtype=np.int32)); me.shade_flat(); me.update(calc_edges=True)
    o = bpy.data.objects.new(name, me); (into or bpy.context.scene.collection).objects.link(o)
    if colour: o.color = (*colour, 1)
    return o


def camera(name, at, looks_from, width, up=(0, 0, 1)):
    """A camera without perspective, looking at `at` from the direction `looks_from`; `width` metres fill the picture."""
    d = Vector(looks_from).normalized(); x = Vector(up).cross(d).normalized(); y = d.cross(x); c = bpy.data.cameras.new(name); o = bpy.data.objects.new(name, c); bpy.context.scene.collection.objects.link(o)
    o.matrix_world = Matrix.Translation(Vector(at) + d * 60) @ Matrix((x, y, d)).transposed().to_4x4(); c.type = 'ORTHO'; c.ortho_scale = width; c.clip_start, c.clip_end = .05, 500; return o


def workbench(size, colour='OBJECT', flat=False):
    s = bpy.context.scene; sh = s.display.shading; s.render.engine = 'BLENDER_WORKBENCH'; s.render.resolution_x, s.render.resolution_y = size; s.render.resolution_percentage = 100; s.render.image_settings.file_format = 'PNG'
    s.view_settings.view_transform = 'Standard'; s.display.render_aa = '8'; sh.light = 'FLAT' if flat else 'STUDIO'; sh.color_type = colour; sh.show_cavity = not flat; sh.show_object_outline = not flat; s.render.film_transparent = flat
    if not s.world: s.world = bpy.data.worlds.new('w')
    s.world.color = (.86, .88, .90); sh.background_type = 'WORLD'


def shot(cam, path): s = bpy.context.scene; s.camera = cam; s.render.filepath = str(path); bpy.ops.render.render(write_still=True)


# ---------------------------------------------------------------------------------------------- drawings
def darkness(path):
    """A scanned sheet as darkness 0..1, row 0 at the top."""
    im = bpy.data.images.load(str(path)); w, h = im.size; a = np.empty(w * h * 4, np.float32); im.pixels.foreach_get(a); bpy.data.images.remove(im); return 1 - a.reshape(h, w, 4)[::-1, :, :3].mean(2)


class Drawing:
    """One view of a sheet: cropped, its paper made clear, its ink magenta, and placed on the tank by one pin."""
    def __init__(self, tank, name):
        s = self.s = tank.s['drawings'][name]; self.name = name; x0, y0, x1, y1 = s['box']; D = darkness(tank.files / s['file'])[y0:y1, x0:x1].copy(); self.dark = D
        for a, b, c, d in s.get('blank', ()): D[max(0, b - y0):max(0, d - y0), max(0, a - x0):max(0, c - x0)] = 0
        u, v = Vector(s['right']).normalized(), Vector(s['up']).normalized(); t = math.radians(s.get('turn', 0)); self.X = u * math.cos(t) + v * math.sin(t); self.Y = v * math.cos(t) - u * math.sin(t)
        self.mm = s['mm_per_px']; self.size = (x1 - x0, y1 - y0)
        self.centre = Vector(s['at']) + (self.X * ((x0 + x1) / 2 - s['pin'][0] - .5) - self.Y * ((y0 + y1) / 2 - s['pin'][1] - .5)) * self.mm

    def world(self, col, row):
        """The place on the tank, in mm, of a pixel of the cropped view."""
        X, Y, C = (np.array(q) for q in (self.X, self.Y, self.centre)); w, h = self.size; return C + (np.outer(col + .5 - w / 2, X) - np.outer(row + .5 - h / 2, Y)) * self.mm

    def picture(self, folder):
        folder.mkdir(exist_ok=True); f = folder / f'{self.name}.png'; h, w = self.dark.shape; A = np.empty((h, w, 4), np.float32); A[:, :, :3] = (.80, 0, .48); A[:, :, 3] = np.clip((self.dark - .15) / .45, 0, 1)
        im = bpy.data.images.new(self.name, w, h, alpha=True); im.pixels.foreach_set(A[::-1].ravel()); im.filepath_raw = str(f); im.file_format = 'PNG'; im.save(); bpy.data.images.remove(im); im = bpy.data.images.load(str(f)); im.name = self.name; im.pack(); return im

    def matrix(self): return Matrix.Translation(self.centre / 1000) @ Matrix((self.X, self.Y, self.X.cross(self.Y))).transposed().to_4x4()
