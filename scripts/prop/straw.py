#!/usr/bin/env python3
"""What the winter left of the straw and the hay: `straw_stack_1`, long enough to hide a tank, and
`hay_rest_1`, the foot of a haystack round its pole.

    python3 scripts/prop/straw.py [--check]

writes their solids and what is drawn of them (`drawn.py`). Straw has no hard edge: over a plain smooth
skin, dealt out to the blocks of straw beneath it so that each block takes its share along, hang loose
ends, limbs `tufts` and `pale tufts`, which fray the crown, the flanks and the brows. The limbs
`cut`, `loose` and `pale tufts` are straw that was inside until lately: paler than the rest, which is
`weathered`.

The stack's ridge runs along x. The feeders took straw from its end at +x: that face is cut upright, with
a step where they stopped last, under a crust of old straw that still hangs over it. Its flank at +z has
slid in the thaw. The other two sides are as the winter left them. The cattle ate the haystack from +x +z.
"""

import itertools
import math
import random
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Patch, Prop, Solid, Surface, add, between, cross, dot, joined, tube, unit  # noqa: E402
import steady  # noqa: E402

UP = (0.0, 1.0, 0.0)
#: How near a corner lies to a plane it is on, m.
ON_PLANE_M = 1e-7
#: Where a triangle of the skin spans less of the picture than this share of its own area, stalks show as smears.
SMEARED = 0.02


# ---- Solids ----


def cell(name, planes, length_m, grain=UP):
    """The convex solid inside every plane of `planes`, each (outward unit normal, how far out). A plane
    that cuts nothing off gives no face, and two that are one give one."""
    corners = []
    for (n1, o1), (n2, o2), (n3, o3) in itertools.combinations(planes, 3):
        a, b, c = cross(n2, n3), cross(n3, n1), cross(n1, n2)
        size = dot(n1, a)
        if abs(size) < 1e-9:
            continue
        at = tuple((o1 * p + o2 * q + o3 * r) / size for p, q, r in zip(a, b, c))
        inside = all(dot(n, at) <= o + ON_PLANE_M for n, o in planes)
        if inside and all(steady.dist(at, other) > 1e-5 for other in corners):
            corners.append(at)
    faces = []
    for n, o in planes:
        on = [k for k, at in enumerate(corners) if abs(dot(n, at) - o) < 1e-5]
        if len(on) < 3 or any(set(on) == set(face) for face in faces):
            continue
        middle = tuple(sum(corners[k][i] for k in on) / len(on) for i in range(3))
        right = unit(add(corners[on[0]], middle, -1))
        up = cross(n, right)
        on.sort(
            key=lambda k: steady.atan2(
                dot(add(corners[k], middle, -1), up), dot(add(corners[k], middle, -1), right)
            )
        )
        faces.append(on)
    return Solid(name, unit(grain), corners, faces, length_m)


def laid(points, toward):
    """The plane that lies closest to `points`, its normal on the side of `toward`."""
    count = len(points)
    middle = tuple(sum(p[i] for p in points) / count for i in range(3))
    # `points` as heights along `toward`, over two directions across it.
    ahead = unit(toward)
    right = unit(cross(ahead, UP if abs(ahead[1]) < 0.9 else (1.0, 0.0, 0.0)))
    up = cross(right, ahead)
    uu = uv = vv = uw = vw = 0.0
    for p in points:
        off = add(p, middle, -1)
        u, v, w = dot(off, right), dot(off, up), dot(off, ahead)
        uu, uv, vv, uw, vw = uu + u * u, uv + u * v, vv + v * v, uw + u * w, vw + v * w
    size = uu * vv - uv * uv
    a, b = (uw * vv - vw * uv) / size, (vw * uu - uw * uv) / size
    normal = unit(add(add(ahead, right, -a), up, -b))
    return normal, dot(normal, middle)


# ---- A skin over many solids ----


def grain(uv):
    return uv[0] * GRAIN, uv[1] * GRAIN


class Skin:
    """Triangles over named corners, each on one solid. Light runs on over all of a limb's triangles that
    meet in a place, from solid to solid and where two corners of one place read the picture elsewhere."""

    def __init__(self):
        self.at, self.uv, self.faces = {}, {}, []

    def corner(self, key, at, uv):
        self.at[key], self.uv[key] = at, uv
        return key

    def place(self, key):
        return tuple(round(p, 5) for p in self.at[key])

    def face(self, limb, held, *keys):
        """A polygon of three corners or more, counter-clockwise seen from outside, as a fan; what of it
        has no area is left out."""
        for k in range(1, len(keys) - 1):
            face = (keys[0], keys[k], keys[k + 1])
            if len({self.place(key) for key in face}) == 3:
                self.faces.append((limb, held, face))

    def normals(self):
        sums = {}
        for limb, _, (a, b, c) in self.faces:
            across = cross(add(self.at[b], self.at[a], -1), add(self.at[c], self.at[a], -1))
            for key in (a, b, c):
                at = limb, self.place(key)
                sums[at] = add(sums.get(at, (0.0, 0.0, 0.0)), across)
        return {
            (limb, key): unit(sums[limb, self.place(key)]) for limb, _, face in self.faces for key in face
        }

    def lumpy(self):
        """The same skin, each triangle cut in four, and the middles of its sides pushed about, a short side's less.
        How far hangs on the side alone, so that no two triangles part where they meet."""
        skin = Skin()

        def halfway(a, b):
            at = between(self.at[a], self.at[b], 0.5)
            x, y, z = (LUMPS_A_METRE * p for p in at)
            by = noise(x + z, y, 31), noise(x - z, y, 32) - 0.3, noise(z - x, y, 33)
            key = "between", *sorted((a, b), key=repr)
            return skin.corner(
                key,
                add(at, by, min(LUMPS_M, 0.1 * steady.dist(self.at[a], self.at[b]))),
                between((*self.uv[a], 0), (*self.uv[b], 0), 0.5)[:2],
            )

        for limb, held, (a, b, c) in self.faces:
            for key in (a, b, c):
                skin.corner(key, self.at[key], self.uv[key])
            ab, bc, ca = halfway(a, b), halfway(b, c), halfway(c, a)
            for face in ((a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca)):
                skin.face(limb, held, *face)
        return skin

    def patches(self):
        """One patch for each limb on each solid. A corner whose picture lies mirrored on one side is two,
        and a triangle its corners' places give no picture lies on it upright or level."""
        normals, dealt = self.normals(), {}
        for limb, held, face in self.faces:
            corners = [(self.at[key], normals[limb, key], grain(self.uv[key])) for key in face]
            share = drawn.pictured(corners)
            if abs(share) < SMEARED:
                laid = [[(at, n, grain(uv(at))) for at, n, _ in corners] for uv in (cut_uv, level_uv)]
                corners = max(laid, key=lambda one: abs(drawn.pictured(one)))
                share = drawn.pictured(corners)
            dealt.setdefault((limb, held), []).append([(corner, share > 0) for corner in corners])
        for (limb, held), faces in dealt.items():
            kept = {corner: k for k, corner in enumerate(dict.fromkeys(itertools.chain(*faces)))}
            triangles = [tuple(kept[corner] for corner in face) for face in faces]
            yield Patch(limb, held, [corner for corner, _ in kept], triangles)


# ---- Tufts ----


def tufts(rng, limb, held, kind, foot, normal, root, grows, wide_m):
    """Loose ends of straw on a face of `normal`: they stand along `root` with their middle at `foot` and grow toward
    `grows`, square to it or slanting. Each side of one is lit as the face it stands on, as far as the way it looks
    allows, so none shows as a blade of its own."""
    normal, root, grows = unit(normal), unit(root), unit(grows)
    short_m, long_m, step_m, spread = KINDS[kind]
    count = max(3, round(wide_m / step_m))
    out = unit(cross(root, grows))
    corners, triangles = [], []
    for k in range(count):
        along = wide_m * ((k + 0.5) / count - 0.5 + rng.uniform(-0.45, 0.45) / count)
        # Most are short, and a few hang far out.
        reach = short_m + (long_m - short_m) * steady.pow(rng.random(), 2)
        middle = add(foot, root, along)
        tip = add(add(middle, grows, reach), root, rng.uniform(-spread, spread) * reach)
        blade = [
            (add(middle, root, -HALF_BLADE_M), (along - HALF_BLADE_M, 0.0)),
            (add(middle, root, HALF_BLADE_M), (along + HALF_BLADE_M, 0.0)),
            (tip, (along, reach)),
        ]
        for side in (1, -1):
            looks = tuple(side * p for p in out)
            toward = dot(normal, looks)
            lit = normal if toward > 0.15 else unit(add(normal, looks, 0.15 - toward))
            triangles.append(tuple(len(corners) + k for k in (0, 1, 2)[::side]))
            corners += [(at, lit, uv) for at, uv in blade]
    return Patch(limb, held, corners, triangles)


def level_on(normal):
    """The level way across a face, so that what grows to its right, seen from outside, grows down."""
    across = (normal[2], 0.0, -normal[0])
    return unit(across) if dot(across, across) > 1e-6 else (0.0, 0.0, 1.0)


def turned(way, axis, deg):
    """A way across `axis`, turned about it."""
    angle = math.radians(deg)
    return add(tuple(steady.cos(angle) * p for p in way), cross(axis, way), steady.sin(angle))


def polyline(points, share):
    """The point a share of the way along a line of points."""
    lengths = [steady.dist(a, b) for a, b in zip(points, points[1:])]
    left = share * sum(lengths)
    for a, b, length in zip(points, points[1:], lengths):
        if left <= length:
            return between(a, b, left / length)
        left -= length
    return points[-1]


def noise(x, y, seed):
    """A smooth wander from -1 to 1, one swing over a metre or two of `x` and `y`."""

    def at(i, j):
        value = steady.sin(i * 127.1 + j * 311.7 + seed * 74.7) * 43758.5453
        return 2 * (value - math.floor(value)) - 1

    i, j = math.floor(x), math.floor(y)
    u, v = x - i, y - j
    u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
    low = at(i, j) * (1 - u) + at(i + 1, j) * u
    high = at(i, j + 1) * (1 - u) + at(i + 1, j + 1) * u
    return low * (1 - v) + high * v


SCRIPT = "scripts/prop/straw.py"

#: Kinds of loose ends, m: the shortest and the longest, and from one to the next; and how far their tips stray, as a
#: share of their length. `fringe`: along an edge; `wisp`: a lock that hangs out of a face.
KINDS = {"fringe": (0.05, 0.24, 0.035, 0.5), "wisp": (0.08, 0.34, 0.03, 0.45)}
#: Half as wide as a few stalks that cling together, m.
HALF_BLADE_M = 0.01
#: How far straw bulges and sags between the corners of its skin, m, and how many times a metre that turns.
LUMPS_M, LUMPS_A_METRE = 0.09, 1.7
#: The scan's stalks for each of ours: straw in a stack clings together in locks.
GRAIN = 0.45
#: All the eye misses of a tuft, m.
WET = "old straw at the ground: wet through and rotting"
WOOD = Surface(
    "grey_planks",
    ((0.60, 0.54, 0.47), "Taste", "a pole's foot in the mud"),
    ((0.92, 0.88, 0.82), "Taste", "poles that lay in the weather"),
)
STRAW_LOOK = {
    "weathered": Surface(
        "straw",
        ((0.60, 0.55, 0.50), "Taste", WET),
        ((0.92, 0.90, 0.94), "Taste", "old straw in the weather: grey over gold"),
    ),
    "fresh": Surface(
        "straw",
        ((0.72, 0.64, 0.52), "Taste", WET),
        ((1.0, 1.0, 1.0), "Taste", "straw that was inside until lately"),
    ),
    "wood": WOOD,
}
HAY_LOOK = {
    "weathered": Surface(
        "straw",
        ((0.55, 0.49, 0.43), "Taste", "old hay at the ground: trodden into the mud"),
        ((0.82, 0.77, 0.74), "Taste", "old hay: browner than straw"),
    ),
    "fresh": Surface(
        "straw",
        ((0.52, 0.47, 0.40), "Taste", "old hay at the ground: trodden into the mud"),
        ((0.80, 0.78, 0.70), "Taste", "hay from inside, not yet grey"),
    ),
    "wood": WOOD,
}
#: What a limb is covered with, by the first word of its name; every other limb is weathered straw.
SURFACES = {
    "cut": "fresh",
    "loose": "fresh",
    "pale": "fresh",
    "pole": "wood",
    "twig": "wood",
}


def worn(limb):
    return SURFACES.get(limb.split()[0], "weathered")


LENGTHS_WHY = "a block of straw goes whole: a tank parts it from its neighbours, not in itself"
WHOLE_M = 9.0

# ---- The stack ----

# Where its columns part, m: five bays along the ridge, three rows across, and each column in two blocks.
BAYS_M = (-3.0, -1.0, 1.0, 2.9)
ROW_M = 0.85
SPLIT_M = 1.75
# Half its width at the shoulder and how far its two ends lie out, m. Handbooks give a new stack a foot of
# 5 m, shoulders of 5.5 m and a height of 6 to 6.5 m once it has settled; this is a small farm's, sunk, and
# half fed away.
HALF_M, HIP_M, CUT_M, STEP_M = 2.4, -4.95, 4.7, 3.45
# The ridge, m: x and height. It has sunk between the poles that held it.
RIDGE = (
    (-3.0, 3.42), (-2.5, 3.62), (-2.0, 3.86), (-1.5, 3.92), (-1.0, 3.84), (-0.5, 3.66), (0.0, 3.58),
    (0.5, 3.68), (1.0, 3.9), (1.5, 4.05), (1.95, 4.12), (2.4, 4.08), (2.9, 4.0), (3.4, 4.02), (3.8, 3.98),
    (4.3, 3.84), (4.9, 3.5),
)  # fmt: skip
# The skin's rings from the ground to the row beside the ridge: height, m, and how far out, over the
# shoulder's. It bulges over a foot that cattle have rubbed and rain has eaten, set as deep as ground under it may
# fall away.
FOOT_M = -0.3
RINGS = ((FOOT_M, 0.98), (0.35, 0.96), (1.05, 1.07), (SPLIT_M, 1.06), (2.72, 0.66), (None, 0.0))
# The ring on the plane between the blocks, and the last.
SPLIT, TOP = 3, len(RINGS) - 1
# How far under the ridge the skin crosses the planes beside it, m.
SHOULDER_M = 0.5
# The slide: where along the flank, how wide, m, and how far each ring moved out and up.
SLID_AT_M, SLID_WIDE_M = -0.7, 1.3
SLID = ((1.45, 0.0), (1.2, 0.12), (0.5, -0.12), (-0.42, 0.0), (-0.5, -0.3), (0.0, -0.22))
# How far cattle have eaten in under the back's shoulder beside the cut, m, by ring.
EATEN_AT_M, EATEN_WIDE_M, EATEN = 3.9, 1.1, (-0.38, -0.42, -0.1, 0.0, 0.0, 0.0)
# How far the skin wanders, m, across and up.
ROUGH_M = (0.26, 0.2)
# The crust of weathered straw stands out over the cut by this much, m, and hangs down a little.
CRUST_M = 0.17

FRONT, MIDDLE, BACK = "front", "middle", "back"
HIPPED = (-3.95, 2.28), (-4.72, 1.6)
FRONT_XS = (STEP_M, 2.9, 1.95, 1.0, 0.35, -0.3, -1.0, -1.7, -2.35, -3.0)
BACK_XS = (-3.0, -2.0, -1.0, 0.0, 1.0, 1.95, 2.9, 3.8, CUT_M)
# What the far shape keeps of it: the places round it, by their number, the rings and the ridge.
FAR_PLACES, FAR_RINGS = (0, 2, 5, 7, 9, 11, 13, 15, 17, 21, 25), (0, 3, 4, 5)
FAR_CREST = (-1.75, 0.0, 1.95)


def ridge_m(x):
    for (x0, y0), (x1, y1) in zip(RIDGE, RIDGE[1:]):
        if x <= x1:
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    return RIDGE[-1][1]


def crown_at(x):
    """The ridge, which wanders a little to both sides."""
    return x, ridge_m(x), 0.0 if abs(x + 3.0) < 1e-6 else 0.16 * noise(0.9 * x, 0.5, 3)


def block(x, row, low):
    return f"{row} {1 + sum(x > plane + 1e-6 for plane in BAYS_M)} {'foot' if low else 'head'}"


def bump(at, middle, wide):
    return steady.exp(-steady.pow((at - middle) / wide, 2))


def round_the_stack():
    """The places round the skin, from the cut's step round the hipped end to the cut: where the shoulder
    is, the place beside the ridge the roof runs up to, and the row it is in."""
    if not set(BAYS_M) <= set(FRONT_XS) & set(BACK_XS):
        raise SystemExit(f"a plane of {BAYS_M} passes between places: a triangle would lie on two blocks")
    places = [((x, HALF_M), (x, ROW_M), FRONT) for x in FRONT_XS]
    places += [(out, (-3.0, ROW_M), FRONT) for out in HIPPED]
    places += [((HIP_M, z), (-3.0, z), MIDDLE) for z in (ROW_M, 0.0, -ROW_M)]
    places += [((x, -z), (-3.0, -ROW_M), BACK) for x, z in reversed(HIPPED)]
    return places + [((x, -HALF_M), (x, -ROW_M), BACK) for x in BACK_XS]


def ring_corner(place, ring):
    """Where a ring of the skin crosses a place round it."""
    out, inner, row = place
    height, share = RINGS[ring]
    way = unit((out[0] - inner[0], 0.0, out[1] - inner[1]))
    reach = steady.dist(out, inner) * share
    along = out[0] + 0.37 * out[1]
    if height is None:
        # The hipped end's middle runs up to the ridge itself.
        height = ridge_m(inner[0]) - SHOULDER_M * (inner != (-3.0, 0.0))
    elif ring != 0:
        reach += ROUGH_M[0] * noise(0.95 * along + 9 * (row == BACK), 1.1 * height, 5)
        height += ROUGH_M[1] * noise(1.1 * along, 3.0 * ring, 8) * (ring != SPLIT)
    if row == FRONT and (out[0] > -3.5 or ring == TOP):
        slid = bump(inner[0] if ring == TOP else out[0], SLID_AT_M, SLID_WIDE_M)
        reach, height = reach + slid * SLID[ring][0], height + slid * SLID[ring][1] * (ring != SPLIT)
    if row == BACK:
        reach += EATEN[ring] * bump(out[0], EATEN_AT_M, EATEN_WIDE_M)
    return inner[0] + way[0] * reach, height, inner[1] + way[2] * reach


def row_between(place, following):
    """The row that the skin between two places covers."""
    return next((row for row in (place[2], following[2]) if row != MIDDLE), MIDDLE)


def is_beside(place):
    """Whether the roof over a place runs straight up to the ridge."""
    return place[0][0] == place[1][0]


def weathered(skin, places, rings, crest):
    """The old outside: rings round the stack, then the two strips beside the ridge, which turns at the
    places of `crest`. Gives the ridge's end over the cut."""
    round_m = 0.0
    for k, place in enumerate(places):
        round_m += steady.dist(place[0], places[k - 1][0]) if k else 0.0
        up_m, below = 0.0, None
        for ring in rings:
            at = ring_corner(place, ring)
            up_m += steady.dist(at, below) if below else 0.0
            below = at
            skin.corner((k, ring), at, (round_m, -up_m))
    for k, (place, following) in enumerate(zip(places, places[1:])):
        row, x = row_between(place, following), (place[0][0] + following[0][0]) / 2
        for ring, above in zip(rings, rings[1:]):
            corners = (k, ring), (k, above), (k + 1, above), (k + 1, ring)
            skin.face("weathered", block(x, row, ring < SPLIT), *corners)

    for side, row in ((1, FRONT), (-1, BACK)):
        beside = [k for k, p in enumerate(places) if p[2] == row and is_beside(p)]
        beside.sort(key=lambda k: places[k][0][0])
        edge = [(places[k][1][0], (k, TOP)) for k in beside]
        if row == FRONT:  # The middle row goes on where the front one is cut away.
            at = (CUT_M, ridge_m(CUT_M) - SHOULDER_M, ROW_M)
            edge.append((CUT_M, skin.corner("step edge", at, (STEP_M - CUT_M, skin.uv[0, TOP][1]))))
        for (x0, a), (x1, b) in zip(edge, edge[1:]):
            keys = []
            for x in sorted({x0, *(x for x in crest if x0 < x < x1), x1}):
                u, v = between(skin.uv[a], skin.uv[b], (x - x0) / (x1 - x0))
                keys.append(skin.corner(("ridge", row, x0, x), crown_at(x), (u, v - 1.0)))
            half = len(keys) // 2
            for corners in ((a, *reversed(keys[: half + 1])), (b, *reversed(keys[half:]), a)):
                corners = corners if side > 0 else (corners[0], *reversed(corners[1:]))
                skin.face("weathered", block((x0 + x1) / 2, MIDDLE, False), *corners)
    return skin.corner("ridge end", crown_at(CUT_M), (0.0, 0.0))


def cut_uv(at):
    """A cut shows the layers the stack was laid in: the straw lies level along the face."""
    return at[1], at[2] - at[0]


def level_uv(at):
    return at[0], -at[2]


def own(skin, key):
    """A corner of the weathered skin as a cut has it."""
    return skin.corner(("cut", key), skin.at[key], cut_uv(skin.at[key]))


def cut_faces(skin, last, ridge_end):
    """The two faces where straw was taken, the step between them, and the crust that hangs over them.
    `last`: the number of the last place, beside the cut. Gives the crust's two edges."""

    def face(name, x, edge, lines, tops):
        """One upright face: `edge` the place at its outer side, `lines` where its columns stand across the
        stack, `tops` the corners of the roof over them."""
        columns, outer = [], []
        for j, (z, over) in enumerate(zip(lines, tops)):
            columns.append([])
            for i, y in enumerate((FOOT_M, 1.0, SPLIT_M, 2.72, skin.at[over][1] - 0.24)):
                # It leans back toward its head, and no hook cuts a plane.
                at = (x + 0.2 * noise(1.3 * z, 1.4 * y + 3, 21) - 0.035 * y, y, z)
                columns[-1].append(skin.corner((name, j, i), at, cut_uv(at)))
        for i, ring in enumerate((0, 2, SPLIT)):
            outer.append(own(skin, (edge, ring)))
        brow = skin.at[edge, SPLIT + 1]
        brow = (x - 0.05, brow[1] - 0.2, brow[2] * 0.97)
        return columns, [*outer, skin.corner((name, "outer"), brow, cut_uv(brow))]

    far, far_out = face("far", CUT_M, last, (-ROW_M, 0.0, ROW_M), ((last, TOP), ridge_end, "step edge"))
    near, near_out = face("near", STEP_M, 0, (ROW_M,), ((0, TOP),))
    far_out, near_out = [*far_out, far_out[-1]], [*near_out, near_out[-1]]
    for i in range(4):
        low = i < SPLIT - 1
        skin.face("cut", block(CUT_M, BACK, low), far_out[i], far_out[i + 1], far[0][i + 1], far[0][i])
        for a, b in zip(far, far[1:]):
            skin.face("cut", block(CUT_M, MIDDLE, low), a[i], a[i + 1], b[i + 1], b[i])
        skin.face("cut", block(CUT_M, MIDDLE, low), near[0][i], far[2][i], far[2][i + 1], near[0][i + 1])
        skin.face("cut", block(STEP_M, FRONT, low), near[0][i], near[0][i + 1], near_out[i + 1], near_out[i])

    def crust(row, *line):
        """The roof's edge pushed out over a face, and its underside back to it. `line`: along the edge, its
        corner, how far that is pushed, and the corner of the face beneath."""
        pushed = []
        for n, (key, push, beneath) in enumerate(line):
            pushed.append(skin.corner(("crust", row, n), add(skin.at[key], push), skin.uv[key]))
            own(skin, pushed[-1])
        for n, ((a, _, d), (b, _, c)) in enumerate(zip(line, line[1:])):
            middle = between(skin.at[a], skin.at[b], 0.5)
            held = block(
                middle[0],
                FRONT if middle[2] > ROW_M + 0.01 else MIDDLE if middle[2] > -ROW_M else BACK,
                False,
            )
            skin.face("weathered", held, a, b, pushed[n + 1], pushed[n])
            skin.face("cut", held, ("cut", pushed[n]), ("cut", pushed[n + 1]), c, d)
        return [skin.at[key] for key in pushed]

    out, up = (CRUST_M, -0.17, 0.0), (CRUST_M * 1.2, -0.2, 0.0)
    corner, side = (CRUST_M * 0.7, -0.24, CRUST_M * 0.7), (CRUST_M * 0.7, -0.22, CRUST_M * 0.6)
    small = (0.03, 0.0, 0.0)
    return (
        crust(
            BACK,
            ((last, SPLIT), small, own(skin, (last, SPLIT))),
            ((last, SPLIT + 1), out, far_out[3]),
            ((last, TOP), up, far[0][4]),
            (ridge_end, up, far[1][4]),
            ("step edge", corner, far[2][4]),
        ),
        crust(
            FRONT,
            ("step edge", corner, far[2][4]),
            ((0, TOP), side, near[0][4]),
            ((0, SPLIT + 1), out, near_out[3]),
            ((0, SPLIT), small, own(skin, (0, SPLIT))),
        ),
    )


def heap(limb, held, middle, reach_m, high_m, sides, seed, rings=((0.52, 0.72), (1.0, -0.12))):
    """A low heap of loose straw on the ground, a little longer along x. `rings`: the share of its reach
    and of its height at which it turns."""
    rng, skin = random.Random(seed), Skin()
    x, z = middle
    skin.corner("top", (x + 0.1, high_m, z - 0.05), (x, -z))
    for ring, (share, high) in enumerate(rings):
        for k in range(sides):
            angle = -2 * math.pi * (k + 0.5 * ring) / sides
            reach = reach_m * share * rng.uniform(0.82, 1.15)
            at = (
                x + 1.1 * reach * steady.cos(angle),
                high * high_m * rng.uniform(0.8, 1.15),
                z + reach * steady.sin(angle),
            )
            skin.corner((ring, k), at, (at[0], -at[2]))
    for k in range(sides):
        after = (k + 1) % sides
        skin.face(limb, held, "top", (0, k), (0, after))
        for ring in range(len(rings) - 1):
            skin.face(limb, held, (ring, k), (ring + 1, k), (ring, after))
            skin.face(limb, held, (ring, after), (ring + 1, k), (ring + 1, after))
    return list(skin.patches())


# ---- What frays an outline ----


def bristle(rng, limb, held, at, normal, kind, wide_m, lift_deg, root, sunk_m=0.06):
    """Loose ends on a face, set along `root`, that grow to the right of it seen from outside, lifted off the
    face."""
    normal, lift = unit(normal), math.radians(lift_deg)
    root = unit(add(root, normal, -dot(root, normal)))
    grows = add(tuple(steady.cos(lift) * p for p in cross(root, normal)), normal, steady.sin(lift))
    return tufts(rng, limb, held, kind, add(at, normal, -sunk_m), normal, root, grows, wide_m)


def fin(rng, held, at, normal, wide_m, stands_deg=(30, 62)):
    """A lock that hangs out from a slope, its row running up it: hardly seen from the front, it frays the
    outline from the side, and most of any outline is a slope seen from the side."""
    normal, turn = unit(normal), rng.choice((0, 180)) + rng.uniform(-25, 25)
    up, stands = turned(cross(normal, level_on(normal)), normal, turn), math.radians(rng.uniform(*stands_deg))
    down = up if up[1] < 0 else tuple(-p for p in up)
    grows = add(tuple(steady.cos(stands) * p for p in down), normal, steady.sin(stands))
    return tufts(rng, "tufts", held, "wisp", add(at, normal, -0.05), normal, up, grows, wide_m)


def shingle(rng, held, at, normal, wide_m, limb="tufts"):
    """A lock that lies down the slope, as the rain combed it."""
    root = turned(level_on(normal), normal, rng.uniform(-22, 22))
    return bristle(rng, limb, held, at, normal, "wisp", wide_m, rng.uniform(10, 28), root)


def on_skin(skin, k, ring, u, v, after=None):
    """A point of the skin between two places and two rings, and the normal there."""
    after = k + 1 if after is None else after
    a, b, c, d = (skin.at[key] for key in ((k, ring), (after, ring), (k, ring + 1), (after, ring + 1)))
    at = between(between(a, b, u), between(c, d, u), v)
    normal = cross(add(between(c, d, u), between(a, b, u), -1), add(between(b, d, v), between(a, c, v), -1))
    return at, unit(normal)


def crown_ends(rng, middles):
    """Along the ridge, by turns to either side, so that it frays seen from the side and the end."""
    x, side = -2.7, 1
    while x < CUT_M - 0.2:
        wide_m = rng.uniform(0.6, 0.9)
        # Its root lies along the ridge and nowhere over it, however that bends.
        low, high = crown_at(max(x - wide_m / 2, -3.0)), crown_at(min(x + wide_m / 2, CUT_M + 0.1))
        root = tuple(-side * p for p in turned(unit(add(high, low, -1)), UP, rng.uniform(-8, 8)))
        middle = between(low, high, 0.5)
        at = (middle[0], min(middle[1], ridge_m(middle[0])), middle[2] - 0.05 * side)
        held = middles[block(min(x, CUT_M - 0.1), MIDDLE, False)]
        yield bristle(rng, "tufts", held, at, UP, "fringe", steady.dist(low, high), rng.uniform(15, 60), root)
        x, side = x + rng.uniform(0.45, 0.65), -side


def stack_ends(skin, places, middles):
    """`middles`: the middle of each solid, which holds what hangs on it."""
    rng = random.Random(4)
    ends = list(crown_ends(rng, middles))
    # The roof, the shoulder and the flank, ring by ring: where on it, m from lock to lock, a lock's width, and the
    # share of fins.
    for ring, share, step, wide, fins in (
        (4, 0.4, 0.8, 0.3, 0.6),
        (3, 0.5, 0.7, 0.3, 0.7),
        (2, 0.6, 0.8, 0.3, 0.6),
        (1, 0.8, 1.2, 0.3, 0.5),
    ):
        left = rng.uniform(0.0, step)
        for k, (place, following) in enumerate(zip(places, places[1:])):
            row, x = row_between(place, following), (place[0][0] + following[0][0]) / 2
            low, high = (steady.dist(skin.at[k, r], skin.at[k + 1, r]) for r in (ring, ring + 1))
            length = low * (1 - share) + high * share
            while left < length:
                v = min(0.95, max(0.05, share + rng.uniform(-0.35, 0.35) * (ring > 0)))
                at, normal = on_skin(skin, k, ring, left / length, v)
                left += step * rng.uniform(0.75, 1.3)
                held, size = middles[block(x, row, ring < SPLIT)], wide * rng.uniform(0.75, 1.3)
                ends.append((fin if rng.random() < fins else shingle)(rng, held, at, normal, size))
            left -= length
    # The flanks fray round the cut's two corners.
    for k, row, x in ((0, FRONT, STEP_M), (len(places) - 1, BACK, CUT_M)):
        for low, high, share in ((1, 2, 0.6), (2, 3, 0.7), (3, 4, 0.5)):
            at = between(skin.at[k, low], skin.at[k, high], share)
            root = unit(add(skin.at[k, high], skin.at[k, low], -1))
            grows = unit((1.0, -0.7, 0.25 * at[2] / HALF_M))
            normal = (0.3, 0.0, math.copysign(1.0, at[2]))
            foot = add(at, (-0.05, 0.0, 0.0))
            ends.append(
                tufts(
                    rng,
                    "tufts",
                    middles[block(x, row, low < SPLIT)],
                    "fringe",
                    foot,
                    normal,
                    root,
                    grows,
                    1.0,
                )
            )
    return ends


def brow(rng, held_of, run, count):
    """Loose ends along the crust's edge."""
    for i in range(count):
        at, ahead = (polyline(run, (i + share) / count) for share in (0.5, 0.55))
        root = unit(add(ahead, at, -1))
        out = unit(cross(root, (0.0, -1.0, 0.0)))
        out = out if out[0] + out[2] > 0 else tuple(-p for p in out)
        root = root if dot(cross(root, out), UP) < 0 else tuple(-p for p in root)
        size = sum(map(steady.dist, run, run[1:])) / count
        yield bristle(
            rng,
            "tufts",
            held_of(at),
            add(at, UP, 0.01),
            out,
            "fringe",
            size,
            rng.uniform(4, 24),
            root,
            -0.02,
        )


def cut_ends(crusts, middles):
    """What hangs over the cut and sticks out of it."""
    rng = random.Random(9)

    def held_of(at):
        row = BACK if at[2] < -ROW_M else MIDDLE if at[2] < ROW_M + 0.3 else FRONT
        return middles[block(CUT_M if row != FRONT else STEP_M, row, False)]

    ends = [*brow(rng, held_of, crusts[0], 12), *brow(rng, held_of, crusts[1], 6)]
    # Tufts that the hook pulled half out of the faces.
    for x, z, y, row in (
        (CUT_M, -1.5, 1.3, BACK),
        (CUT_M, -0.5, 2.3, MIDDLE),
        (CUT_M, 0.4, 1.1, MIDDLE),
        (STEP_M, 1.7, 1.5, FRONT),
    ):
        out = (1.0, 0.0, 0.0)
        root = turned(level_on(out), out, rng.uniform(-40, 40))
        ends.append(
            bristle(
                rng,
                "pale tufts",
                middles[block(x, row, y < SPLIT_M)],
                (x - 0.03, y, z),
                out,
                "wisp",
                0.5,
                rng.uniform(15, 40),
                root,
            )
        )
    return ends


# What was pulled down and not carried off: the heap's middle, how far it reaches and how high, m.
HEAP_AT, HEAP_REACH_M, HEAP_HIGH_M = (4.6, 1.9), 1.45, 0.5

# ---- What was laid over it against the wind ----

# Pairs of poles tied at the head and hung over the ridge, one down each side: x, m, and how far each leans
# along the ridge, m a metre. A pole of a sixth pair has come loose and lies on the slide.
PAIRS = (
    (-2.35, 0.10, -0.14),
    (-1.1, -0.12, 0.08),
    (0.75, 0.16, 0.05),
    (2.15, -0.06, -0.16),
    (3.6, 0.10, 0.12),
)
POLE_M, POLE_THICK_M = 2.75, 0.065


def roof_line(places, x, row):
    """The roof over `x`, from the ridge down past the shoulder."""
    line = [crown_at(x)]
    beside = sorted((p for p in places if p[2] == row and is_beside(p)), key=lambda p: p[0][0])
    for a, b in zip(beside, beside[1:]):
        if a[0][0] <= x <= b[0][0]:
            share = (x - a[0][0]) / (b[0][0] - a[0][0])
            return line + [
                between(ring_corner(a, ring), ring_corner(b, ring), share) for ring in range(TOP, 0, -1)
            ]
    raise SystemExit(f"no roof over {x}")


def pole_ends(places, n, x, lean, side):
    """Where a pole of the `n`-th pair begins, past its knot over the ridge, and ends, down the roof: a stiff
    pole lies on the roof where that stands out most."""
    knot = (x, ridge_m(x) + 0.16, 0.0)
    line = roof_line(places, min(x + 0.5 * lean * POLE_M, STEP_M - 0.05), FRONT if side > 0 else BACK)
    slope = max((at[1] - knot[1]) / abs(at[2]) for at in line[1:])
    way = unit((lean * steady.hypot(1.0, slope), slope, side))
    return add(knot, way, -0.24), add(knot, way, POLE_M - 0.24 + 0.2 * noise(n, side, 2))


def laid_over(places, middles):
    """The poles, each on the block it lies on."""
    patches = []
    for n, (x, front, back) in enumerate(PAIRS):
        pair = [
            tube(
                "pole",
                None,
                pole_ends(places, n, x, lean, side),
                [POLE_THICK_M * 0.42, POLE_THICK_M * 0.62],
                3,
                0.6 * n,
            )
            for side, lean in ((1, front), (-1, back))
        ]
        # A pair is tied, so it goes with the block under its knot.
        patches.append(joined(f"pole pair {n}", middles[block(x, MIDDLE, False)], pair))
    # The loose one lies on the slide with its thick end in the mud.
    head = add(roof_line(places, -1.95, FRONT)[SPLIT + 1], (0.0, 0.0, 0.05))
    foot = (-0.35, 0.02, roof_line(places, -0.35, FRONT)[TOP][2] + 0.75)
    head = add(head, unit(add(head, foot, -1)), 0.35)
    patches.append(tube("pole loose", middles[block(-1.6, FRONT, True)], [head, foot], [0.028, 0.04], 3))
    return patches


# ---- Solids ----


def wrapped(name, planes, sides):
    """The solid inside `planes` and inside one plane laid through each of `sides`, the triangles of the
    skin it shows: what is drawn lies as far outside it as inside."""
    for triangles in sides:
        toward = (0.0, 0.0, 0.0)
        for a, b, c in triangles:
            toward = add(toward, cross(add(b, a, -1), add(c, a, -1)))
        if math.sqrt(dot(toward, toward)) > 0.7:  # Less is too small a side to give a solid a face.
            planes = [*planes, laid([p for triangle in triangles for p in triangle], unit(toward))]
    return cell(name, planes, WHOLE_M)._replace(matter="Straw", body="straw")


def shown(skin):
    """The triangles of the skin on each solid."""
    out = {}
    for limb, held, face in skin.faces:
        out.setdefault(held, []).append((limb, tuple(skin.at[key] for key in face)))
    return out


def stack_solids(skin):
    """Each block: the planes between the columns, the ground or the split, and what it shows."""
    on, solids = shown(skin), []
    edges = (-math.inf, *BAYS_M, math.inf)
    for number in range(1, 6):
        for row, across in (
            (FRONT, (ROW_M, math.inf)),
            (MIDDLE, (-ROW_M, ROW_M)),
            (BACK, (-math.inf, -ROW_M)),
        ):
            for low in (True, False):
                name = f"{row} {number} {'foot' if low else 'head'}"
                planes = [((0.0, -1.0, 0.0), -FOOT_M if low else -SPLIT_M)]
                planes += [(UP, SPLIT_M)] if low else []
                for axis, (least, most) in ((0, edges[number - 1 : number + 1]), (2, across)):
                    way = tuple(float(i == axis) for i in range(3))
                    planes += [(way, most)] if math.isfinite(most) else []
                    planes += [(tuple(-p for p in way), -least)] if math.isfinite(least) else []
                sides = {}
                for limb, (a, b, c) in on.get(name, ()):
                    n = unit(cross(add(b, a, -1), add(c, a, -1)))
                    if n[1] < -0.3 and not low:
                        continue  # The crust's underside.
                    top = n[1] > 0.55 and not low
                    # A flank is one side and a roof two; the hipped end has one for each eighth of the
                    # compass it faces.
                    way = (
                        (n[2] > 0) - (n[2] < 0)
                        if number > 1 or top
                        else round(steady.atan2(n[2], n[0]) / (math.pi / 4))
                    )
                    sides.setdefault((abs(n[0]) > 0.9, top, way), []).append((a, b, c))
                solids.append(wrapped(name, planes, sides.values()))
    return solids


def hung(patches, middles):
    return [patch._replace(held=middles[patch.held]) for patch in patches]


def middles_of(solids):
    return {solid.name: solid.volume_and_centre()[1] for solid in solids}


def stack():
    skin, places = Skin(), round_the_stack()
    ridge_end = weathered(skin, places, range(len(RINGS)), [x for x, _ in RIDGE])
    crusts = cut_faces(skin, len(places) - 1, ridge_end)
    solids = stack_solids(skin)
    middles = middles_of(solids)
    near = [
        *hung(skin.lumpy().patches(), middles),
        *heap("loose", middles[block(STEP_M, FRONT, True)], HEAP_AT, HEAP_REACH_M, HEAP_HIGH_M, 8, 3),
        *laid_over(places, middles),
        *stack_ends(skin, places, middles),
        *cut_ends(crusts, middles),
    ]
    near, far = (drawn.dressed(shape, worn) for shape in (near, stack_far(places)))
    look = {
        name: one for name, one in STRAW_LOOK.items() if any(patch.wears == name for patch in (*near, *far))
    }
    return Prop("straw_stack_1", FOOT_M, "resting", solids, [], LENGTHS_WHY, look, near, [far])


def stack_far(places):
    """The same corners, fewer of them, and a blade for each pole. Its loose ends are too fine to be seen."""
    skin = Skin()
    kept = [places[k] for k in FAR_PLACES]
    ridge_end, last = weathered(skin, kept, FAR_RINGS, FAR_CREST), len(kept) - 1

    def corner(name, at):
        return skin.corner(name, at, cut_uv(at))

    # The faces of the cut stand under the crust's edge, so the roof needs none of its own.
    step = [corner(("step", i), (CUT_M, y, ROW_M)) for i, y in enumerate((FOOT_M, skin.at["step edge"][1]))]
    near = [corner(("near", i), (STEP_M, y, ROW_M)) for i, y in enumerate((FOOT_M, skin.at[0, TOP][1]))]
    skin.face(
        "cut", None, *(own(skin, (last, ring)) for ring in FAR_RINGS), own(skin, ridge_end), step[1], step[0]
    )
    skin.face("cut", None, near[0], step[0], step[1], near[1])
    skin.face("cut", None, near[0], *(own(skin, (0, ring)) for ring in reversed(FAR_RINGS)))
    patches = [patch._replace(held=None) for patch in skin.patches()]
    patches += heap("loose", None, HEAP_AT, HEAP_REACH_M, HEAP_HIGH_M, 4, 3, ((1.05, -0.12),))
    for n, (x, front, back) in enumerate(PAIRS):
        for side, lean in ((1, front), (-1, back)):
            head, foot = pole_ends(places, n, x, lean, side)
            wide, normal = (POLE_THICK_M, 0.0, 0.0), unit((0.0, 0.6, 0.8 * side))
            corners = [
                (at, normal, place)
                for at, place in (
                    (add(foot, wide, -0.7), (0.0, 0.0)),
                    (add(foot, wide, 0.7), (1.4 * POLE_THICK_M, 0.0)),
                    (head, (0.7 * POLE_THICK_M, 1.0)),
                )
            ]
            patches.append(Patch("pole", None, corners, [(0, 1, 2)[::side]]))
    return patches


# ---- The rest of a haystack ----

# The pole, m: its height and thickness, how far its top leans from its foot and how far it bows.
STAKE_M, STAKE_THICK_M, STAKE_LEANS, STAKE_BOWS = 3.7, (0.13, 0.075), (0.30, -0.16), (0.03, 0.05)
# The hay from the pole to its foot: how far out and how high, m, where it stands and where the cattle ate.
STANDS = ((0.14, 1.62), (0.46, 1.50), (1.02, 1.12), (1.52, 0.6), (1.92, 0.17), (2.12, -0.12))
EATEN_AWAY = ((0.14, 1.26), (0.25, 0.96), (0.42, 0.45), (1.0, 0.24), (1.75, 0.13), (2.05, -0.12))
# Where its places stand round it, degrees from +x toward +z: closer together at the two walls of the bite,
# which the first quarter lost whole; and a dent on the far side.
PLACES_DEG = (0, 24, 46, 68, 90, 100, 126, 153, 180, 204, 228, 250, 270, 297, 324, 349)
FAR_DEG = (0, 46, 90, 100, 153, 204, 250, 297, 349)
BITE_DEG, DENT = (0, 90), (226.0, 30.0, 0.35)
# Twigs tied in pairs over the top against the wind: which way each hangs, degrees, and its length, m.
TWIGS = ((153.0, 1.35), (324.0, 1.5))
QUARTERS = ("quarter 1", "quarter 2", "quarter 3", "quarter 4")


def eaten(deg):
    """How much of the hay is gone this way, 0 to 1."""
    if BITE_DEG[0] <= deg % 360 <= BITE_DEG[1]:
        return 1.0
    middle, half, most = DENT
    return most * max(0.0, 1 - abs(deg - middle) / half)


def hay_at(deg, ring):
    (r0, y0), (r1, y1) = STANDS[ring], EATEN_AWAY[ring]
    gone, angle = eaten(deg), math.radians(deg)
    reach, y = r0 + (r1 - r0) * gone, y0 + (y1 - y0) * gone
    if ring:
        x, z = 2.4 * steady.cos(angle), 2.4 * steady.sin(angle)
        reach *= 1 + 0.17 * noise(x, z, 31 + ring)
        y += 0.13 * noise(x + 4, z, 40 + ring) * (ring < 5) * min(1.0, y / 0.5)
    stake = stake_at(max(y, 0.0)) if ring < 2 else (0.0, 0.0, 0.0)
    return stake[0] + reach * steady.cos(angle), y, stake[2] + reach * steady.sin(angle)


def stake_at(y):
    up = y / STAKE_M
    bow = 4 * up * (1 - up)
    return STAKE_LEANS[0] * up + STAKE_BOWS[0] * bow, y, STAKE_LEANS[1] * up + STAKE_BOWS[1] * bow


def quarter(deg):
    return QUARTERS[int(deg % 360 // 90)]


def hay_skin(rings, places):
    """`places`: degrees, the quarters' planes among them."""
    skin, places = Skin(), (*places, 360)
    for k, deg in enumerate(places):
        down = 0.0
        for n, ring in enumerate(rings):
            at = hay_at(deg % 360, ring)
            down += steady.dist(at, skin.at[k, rings[n - 1]]) if n else 0.0
            skin.corner((k, ring), at, (8.0 * deg / 360, down))
    for k, (deg, after) in enumerate(zip(places, places[1:])):
        for ring, below in zip(rings, rings[1:]):
            # What was torn open shows hay from inside: the bite's back and its two walls.
            gone = eaten(deg) + eaten(after)
            torn = ring < 2 if gone == 2 else ring < 4 and gone >= 1 and rings[-1] - rings[0] > 4
            corners = (k, ring), (k + 1, ring), (k + 1, below), (k, below)
            if torn:  # Its layers lie level.
                corners = [
                    skin.corner(
                        ("cut", *key),
                        skin.at[key],
                        (skin.at[key][1], steady.hypot(skin.at[key][0], skin.at[key][2])),
                    )
                    for key in corners
                ]
            skin.face("cut" if torn else "weathered", quarter(deg), *corners)
    return skin


def hay_solids(skin):
    """Four quarters round the pole, each under the planes of what it shows."""
    solids, on = [], shown(skin)
    for q, name in enumerate(QUARTERS):
        a, b = (math.radians(90 * (q + n)) for n in (0, 1))
        planes = [
            ((0.0, -1.0, 0.0), -STANDS[-1][1]),
            ((steady.sin(a), 0.0, -steady.cos(a)), 0.0),
            ((-steady.sin(b), 0.0, steady.cos(b)), 0.0),
        ]
        planes = [(tuple(round(p, 12) for p in n), o) for n, o in planes]
        sides = {}
        for _, triangle in on[name]:
            middle = tuple(sum(p[i] for p in triangle) / 3 for i in range(3))
            half = math.degrees(steady.atan2(middle[2], middle[0])) % 90 > 45
            sides.setdefault((half, steady.hypot(middle[0], middle[2]) > 1.05), []).append(triangle)
        # Over the pole's collar: the most the quarter reaches up.
        planes.append((UP, max(p[1] for _, triangle in on[name] for p in triangle) - 0.1))
        solids.append(wrapped(name, planes, sides.values()))
    return solids


def stake(held, sides, pieces):
    spine = [stake_at(STAKE_M * n / pieces) for n in range(pieces + 1)]
    spine[0] = add(spine[0], UP, -0.3)
    radii = [between((STAKE_THICK_M[0],), (STAKE_THICK_M[1],), n / pieces)[0] / 2 for n in range(pieces + 1)]
    cut = unit((0.35, 1.0, 0.1)) if held else None
    return tube("pole stake", held, spine, radii, sides, 0.3, cut)


def hay_ends(skin, middles):
    rng, ends = random.Random(21), []
    places = (*PLACES_DEG, 360)

    def spot(k, ring, u, v):
        at, normal = on_skin(skin, k, ring, u, v, k + 1)
        return at, tuple(-p for p in normal), middles[quarter(places[k])]

    for k, (deg, after) in enumerate(zip(places, places[1:])):
        gone, wide = (eaten(deg) + eaten(after)) / 2, math.radians(after - deg)
        # Round the pole's collar, where the hay has sunk away from it.
        if k % 3 == 1:
            at, normal, held = spot(k, 0, 0.5, 0.6)
            ends.append(
                bristle(rng, "tufts", held, at, normal, "fringe", 0.5, rng.uniform(20, 50), level_on(normal))
            )
        # Locks hang out of the standing hay, and none of what is trodden flat.
        if gone < 0.45:
            for ring, v in ((1, 0.7), (2, 0.5), (3, 0.4)):
                if wide > 0.3 or ring > 1:
                    at, normal, held = spot(k, ring, rng.uniform(0.2, 0.8), v + rng.uniform(-0.25, 0.25))
                    size = rng.uniform(0.25, 0.4)
                    ends.append(
                        fin(rng, held, at, normal, size, (18, 48))
                        if rng.random() < 0.65
                        else shingle(rng, held, at, normal, size)
                    )
    # Hay hangs over the bite's two walls.
    for deg, side in ((BITE_DEG[1], 1), (BITE_DEG[0], -1)):
        k = places.index(deg) + (side > 0) if side > 0 else len(places) - 2
        for ring in (1, 2):
            at, ahead = (between(skin.at[k, ring], skin.at[k, ring + 1], share) for share in (0.5, 0.6))
            root = tuple(-side * p for p in unit(add(ahead, at, -1)))
            face = (0.5, 0.0, 0.5)
            grows = unit((0.35 if side > 0 else 0.1, -0.8, 0.1 if side > 0 else 0.35))
            held = middles[quarter(places[k] - (side < 0) if side < 0 else places[k])]
            ends.append(tufts(rng, "tufts", held, "fringe", add(at, UP, 0.04), face, root, grows, 0.95))
    return ends


def twigs(middles):
    for deg, long_m in TWIGS:
        angle = math.radians(deg)
        line = [stake_at(1.74), *(hay_at(deg, ring) for ring in (1, 2, 3, 4))]
        line[0] = add(line[0], (steady.cos(angle), 0.0, steady.sin(angle)), 0.07)
        spine = [
            add(
                polyline(line, share * long_m / 2.4),
                (0.6 * steady.cos(angle), 0.8, 0.6 * steady.sin(angle)),
                0.04,
            )
            for share in (0.0, 0.55, 1.0)
        ]
        yield tube(f"twig {deg:.0f}", middles[quarter(deg)], spine, [0.017, 0.014, 0.008], 3)


def hay_rest():
    skin = hay_skin(range(len(STANDS)), PLACES_DEG)
    solids = hay_solids(skin)
    middles = middles_of(solids)
    # The pole goes with the tallest quarter.
    near = [
        *hung(skin.lumpy().patches(), middles),
        stake(middles[QUARTERS[1]], 5, 3),
        *twigs(middles),
        *hay_ends(skin, middles),
    ]
    far_skin = hay_skin((0, 2, 5), FAR_DEG)
    far = [patch._replace(held=None) for patch in far_skin.patches()]
    far.append(stake(None, 3, 1))
    near, far = (drawn.dressed(shape, worn) for shape in (near, far))
    return Prop("hay_rest_1", STANDS[-1][1], "resting", solids, [], LENGTHS_WHY, HAY_LOOK, near, [far])


if __name__ == "__main__":
    sys.exit(drawn.main([stack(), hay_rest()], SCRIPT))
