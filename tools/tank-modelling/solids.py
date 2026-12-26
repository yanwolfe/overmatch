"""Closed solids for a tank built as a script: plates, prisms, tubes, bent sheets, turned parts, and the checks on each.

Millimetres and degrees in, Blender objects in metres out, nose along +Y, ground at Z = 0. A build script fills MATS (name -> material),
makes parts and hands them to `emit`; whatever `emit` finds wrong is in BAD, and a script that ends with anything in it has failed.
`emit` refuses nothing, so that one run shows every fault: an edge without two faces, a piece without volume, a piece that passes through itself.
"""
import math
import bmesh, bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import delaunay_2d_cdt

rad, sin, cos, tan = math.radians, lambda a: math.sin(math.radians(a)), lambda a: math.cos(math.radians(a)), lambda a: math.tan(math.radians(a))
MATS, BAD, WORLD = {}, [], {}          # WORLD: where every placed object stands, metres


class Part:
    """Closed pieces, in millimetres. Each piece is welded and turned outward on its own, so pieces may touch."""
    def __init__(self): self.pieces = []

    def add(self, verts, faces, mat=0, tidy=False, bevel=None):
        self.pieces.append(([Vector(v) for v in verts], [list(f) for f in faces], mat, tidy, bevel)); return self

    def join(self, other, move=None, mat=None):
        for v, f, m, t, b in other.pieces: self.pieces.append(([move @ p for p in v] if move else list(v), f, m if mat is None else mat, t, b))
        return self

    def mirror(self):
        p = Part(); p.pieces = [([Vector((-v.x, v.y, v.z)) for v in vs], f, m, t, b) for vs, f, m, t, b in self.pieces]; return p


def quads(bm):
    """Faces of five or more corners become quads and a few triangles; flat triangle pairs become quads."""
    big = [f for f in bm.faces if len(f.verts) > 4]
    if big: bmesh.ops.triangulate(bm, faces=big, quad_method='BEAUTY', ngon_method='BEAUTY')
    tris = [f for f in bm.faces if len(f.verts) == 3]
    if tris: bmesh.ops.join_triangles(bm, faces=tris, angle_face_threshold=rad(.3), angle_shape_threshold=rad(75))


def piece_mesh(verts, faces, tidy, bevel):
    bm = bmesh.new(); vs = [bm.verts.new(v) for v in verts]
    for f in faces:
        k = [vs[i] for i in f]
        if len(set(k)) == len(k): bm.faces.new(k)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=.02); bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=.01)
    bmesh.ops.delete(bm, geom=[v for v in bm.verts if not v.link_faces], context='VERTS')
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if tidy: bmesh.ops.dissolve_limit(bm, angle_limit=rad(.1), verts=bm.verts, edges=bm.edges)
    if bevel:
        w, over = bevel; e = [e for e in bm.edges if len(e.link_faces) == 2 and e.calc_face_angle(0) > rad(over)]
        bmesh.ops.bevel(bm, geom=e, offset=w, offset_type='OFFSET', segments=1, profile=.5, affect='EDGES', clamp_overlap=True)
    quads(bm); bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if bm.calc_volume(signed=True) < 0: bmesh.ops.reverse_faces(bm, faces=bm.faces)
    return bm


def emit(name, part, coll, mats, origin=None, parent=None, sharp=32, mesh_name=None):
    """One object: true size, no rotation, no scale, origin at its middle unless given (mm)."""
    me = bpy.data.meshes.new(mesh_name or name); all_v, all_f, all_m, off = [], [], [], 0
    for v, f, m, t, b in part.pieces:
        bm = piece_mesh(v, f, t, b); bm.verts.index_update()
        open_ = sum(len(e.link_faces) != 2 for e in bm.edges); vol = bm.calc_volume(signed=True)
        if open_: BAD.append(f'{name}: {open_} edges without two faces')
        if vol <= 0: BAD.append(f'{name}: a piece without volume')
        tree = BVHTree.FromBMesh(bm); bm.faces.ensure_lookup_table(); hit = 0
        for a, c in tree.overlap(tree):
            if a < c and not set(bm.faces[a].verts) & set(bm.faces[c].verts): hit += 1
        if hit: BAD.append(f'{name}: {hit} face pairs of one piece pass through each other')
        all_v += [v.co.copy() for v in bm.verts]; all_f += [[v.index + off for v in f.verts] for f in bm.faces]; all_m += [m] * len(bm.faces); off = len(all_v); bm.free()
    if origin is None:
        lo = [min(v[i] for v in all_v) for i in range(3)]; hi = [max(v[i] for v in all_v) for i in range(3)]; origin = [round((a + b) / 2) for a, b in zip(lo, hi)]
    o_ = Vector(origin); me.from_pydata([(v - o_) / 1000 for v in all_v], [], all_f)
    for m in mats: me.materials.append(MATS[m])
    me.polygons.foreach_set('material_index', all_m); me.shade_smooth()
    bm = bmesh.new(); bm.from_mesh(me)
    for e in bm.edges: e.smooth = not (len(e.link_faces) != 2 or e.calc_face_angle(0) > rad(sharp))
    bm.to_mesh(me); bm.free(); me.validate(); me.update()
    return place(name, me, coll, origin, parent)


def place(name, data, coll, origin, parent=None):
    ob = bpy.data.objects.new(name, data); coll.objects.link(ob); w = Vector(origin) / 1000
    if parent: ob.parent = parent; w = w - WORLD[parent.name]
    ob.location = w; WORLD[name] = Vector(origin) / 1000
    return ob


class Frame:
    """A flat work plane: P(a, b, c) = origin + a U + b V + c N, all mm."""
    def __init__(self, o, u, v): self.o, self.u, self.v = Vector(o), Vector(u).normalized(), Vector(v).normalized(); self.n = self.u.cross(self.v)
    def P(self, a, b, c=0): return self.o + self.u * a + self.v * b + self.n * c


def newell(pts):
    n = Vector((0, 0, 0))
    for a, b in zip(pts, pts[1:] + pts[:1]): n += Vector(((a.y - b.y) * (a.z + b.z), (a.z - b.z) * (a.x + b.x), (a.x - b.x) * (a.y + b.y)))
    return n.normalized()


def inside(p, poly):
    c = False
    for (x0, y0), (x1, y1) in zip(poly, poly[1:] + poly[:1]):
        if (y0 > p[1]) != (y1 > p[1]) and p[0] < (x1 - x0) * (p[1] - y0) / (y1 - y0) + x0: c = not c
    return c


def fill(loop, holes=()):
    """Triangles over a flat outline with holes. Returns index faces into loop + holes, in that order."""
    pts = [Vector(p) for p in loop]; n = newell(pts); u = (pts[1] - pts[0]).normalized(); v = n.cross(u); rings = [pts] + [[Vector(p) for p in h] for h in holes]
    flat, edges, polys = [], [], []
    for r in rings:
        k = len(flat); q = [((p - pts[0]).dot(u), (p - pts[0]).dot(v)) for p in r]; flat += q; edges += [(k + i, k + (i + 1) % len(r)) for i in range(len(r))]; polys.append(q)
    out = delaunay_2d_cdt([Vector(p) for p in flat], edges, [], 0, 1e-4); back = [o[0] for o in out[3]]
    assert len(out[0]) == len(flat), 'outline crosses itself'
    faces = []
    for f in out[2]:
        c = (sum(out[0][i].x for i in f) / len(f), sum(out[0][i].y for i in f) / len(f))
        if inside(c, polys[0]) and not any(inside(c, h) for h in polys[1:]): faces.append([back[i] for i in f])
    return faces


def slab(outer, inner, holes=(), mat=0, tidy=False, bevel=None):
    """A plate between two matching outlines; holes are (outer ring, inner ring) pairs."""
    rings = [(list(outer), list(inner))] + [(list(a), list(b)) for a, b in holes]; vo = [p for a, _ in rings for p in a]; vi = [p for _, b in rings for p in b]; n = len(vo)
    cap = [list(range(len(outer)))] if not holes else fill(outer, [a for a, _ in holes]); faces = cap + [[i + n for i in f] for f in cap]; k = 0
    for a, _ in rings: faces += [[k + i, k + (i + 1) % len(a), n + k + (i + 1) % len(a), n + k + i] for i in range(len(a))]; k += len(a)
    return Part().add(vo + vi, faces, mat, tidy, bevel)


def prism(fr, poly, c0, c1, holes=(), mat=0, bevel=None):
    up, dn = (lambda q: [fr.P(a, b, c1) for a, b in q]), (lambda q: [fr.P(a, b, c0) for a, b in q])
    return slab(up(poly), dn(poly), [(up(h), dn(h)) for h in holes], mat, bevel=bevel)


def box(fr, a0, a1, b0, b1, c0, c1, mat=0, bevel=None): return prism(fr, [(a0, b0), (a1, b0), (a1, b1), (a0, b1)], c0, c1, mat=mat, bevel=bevel)


def ring_pts(a, b, r, n, start=0): return [(a + r * cos(start + 360 * i / n), b + r * sin(start + 360 * i / n)) for i in range(n)]


def round_rect(a, b, w, l, r0, r1, seg, grow=0):
    """Rounded rectangle about (a, b); r0 = corner radius at the -b end, r1 at the +b end."""
    w, l, out = w / 2 + grow, l / 2 + grow, []
    for sa, sb, st, r in ((1, 1, 0, r1), (-1, 1, 90, r1), (-1, -1, 180, r0), (1, -1, 270, r0)):
        r += grow; out += [(a + sa * (w - r) + r * cos(st + 90 * i / seg), b + sb * (l - r) + r * sin(st + 90 * i / seg)) for i in range(seg + 1)]
    return out


def lid(fr, flange, plug, proud, depth, mat=0):
    """A stepped cover: a flange standing proud of the plate over its opening, and a plug filling the hole."""
    n = len(flange); v = [fr.P(a, b, proud) for a, b in flange] + [fr.P(a, b, 0) for a, b in flange] + [fr.P(a, b, 0) for a, b in plug] + [fr.P(a, b, -depth) for a, b in plug]
    f = [list(range(n)), list(range(3 * n, 4 * n))] + [[k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i] for k in range(3) for i in range(n)]
    return Part().add(v, f, mat)


def thicken(verts, faces, t, out, clamp=(), mat=0, bevel=None, tidy=False):
    """A bent sheet made solid: every face moves inward by t. `out` = a direction the first face looks to.
    `clamp` = (point, normal) planes: edge points lying in one of them stay in it."""
    bm = bmesh.new(); vs = [bm.verts.new(v) for v in verts]
    for f in faces:
        k = [vs[i] for i in f]
        if len(set(k)) == len(k): bm.faces.new(k)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=.02); bmesh.ops.dissolve_degenerate(bm, edges=bm.edges, dist=.01); bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    if bevel:
        w, over = bevel; e = [e for e in bm.edges if len(e.link_faces) == 2 and e.calc_face_angle(0) > rad(over)]
        bmesh.ops.bevel(bm, geom=e, offset=w, offset_type='OFFSET', segments=2, profile=.5, affect='EDGES', clamp_overlap=True)
    bm.faces.ensure_lookup_table(); bm.verts.index_update(); bm.normal_update()
    if bm.faces[0].normal.dot(Vector(out)) < 0: bmesh.ops.reverse_faces(bm, faces=bm.faces); bm.normal_update()
    inner = []
    for v in bm.verts:
        N = []
        for f in v.link_faces:
            if not any(f.normal.dot(m) > .9999 for m in N): N.append(f.normal.copy())
        C = [list(Vector(m).normalized()) for p, m in clamp if v.is_boundary and abs((v.co - Vector(p)).dot(Vector(m))) < .05]
        free = np.linalg.svd(np.array(C))[2][len(C):].T if C else np.eye(3)            # the directions the clamps leave open
        inner.append(v.co + Vector(free @ np.linalg.lstsq(np.array([list(m) for m in N]) @ free, np.array([-t] * len(N)), rcond=.05)[0]))
    n = len(inner); V = [v.co.copy() for v in bm.verts] + inner; F = [[v.index for v in f.verts] for f in bm.faces]; F += [[i + n for i in reversed(f)] for f in F]
    F += [[e.verts[0].index, e.verts[1].index, e.verts[1].index + n, e.verts[0].index + n] for e in bm.edges if e.is_boundary]; bm.free()
    return Part().add(V, F, mat, tidy)


def tube(path, r, n=8, mat=0):
    p = [Vector(q) for q in path]; V, F = [], []; ref = None
    for i, q in enumerate(p):
        d = ((p[i] - p[i - 1]).normalized() if i else Vector()) + ((p[i + 1] - p[i]).normalized() if i < len(p) - 1 else Vector()); d.normalize()
        if ref is None: ref = d.orthogonal().normalized()
        ref = (ref - d * ref.dot(d)).normalized(); s = d.cross(ref); bend = (p[i + 1] - p[i]).normalized().dot(d) if i < len(p) - 1 else 1
        V += [q + (ref * cos(360 * k / n) + s * sin(360 * k / n)) * (r / max(bend, .8)) for k in range(n)]
    for i in range(len(p) - 1): F += [[i * n + k, i * n + (k + 1) % n, (i + 1) * n + (k + 1) % n, (i + 1) * n + k] for k in range(n)]
    return Part().add(V, F + [list(range(n)), [(len(p) - 1) * n + k for k in range(n)]], mat)


def rail(at, y0, y1, stand, r=8, c=30):
    """A grab rail: at(along, off) gives points along a line and off the surface."""
    s = 1 if y1 > y0 else -1
    return tube([at(y0, 0), at(y0, stand - c), at(y0 + s * c * .3, stand - c * .3), at(y0 + s * c, stand), at(y1 - s * c, stand), at(y1 - s * c * .3, stand - c * .3), at(y1, stand - c), at(y1, 0)], r)


def revolve(profile, o, axis, angles, mat=0, closed=False):
    """profile = (radius, along axis); closed = the profile is a ring that never touches the axis."""
    ax = Vector(axis).normalized(); u = Vector((0, 1, 0)) if abs(ax.y) < .9 else Vector((1, 0, 0)); u = (u - ax * u.dot(ax)).normalized(); w = ax.cross(u); n = len(angles)
    V = [Vector(o) + ax * a + (u * cos(t) + w * sin(t)) * r for r, a in profile for t in angles]; m = len(profile)
    F = [[i * n + k, i * n + (k + 1) % n, ((i + 1) % m) * n + (k + 1) % n, ((i + 1) % m) * n + k] for i in range(m if closed else m - 1) for k in range(n)]
    if not closed: F += [[i * n + k for k in range(n)] for i in (0, m - 1) if profile[i][0] > .01]
    return Part().add(V, F, mat)


even = lambda n, start=0: [start + 360 * i / n for i in range(n)]
def bolt(fr, a, b, r=17, c=13, mat=0): return prism(fr, ring_pts(a, b, r, 6), 0, c, mat=mat)
def many(*parts):
    p = Part()
    for q in parts: p.join(q)
    return p
