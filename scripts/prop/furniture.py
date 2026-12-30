#!/usr/bin/env python3
"""What a family carried out of the house and could not take along: `furniture_1` to `furniture_3`, three
groups of the same things on the street, and `yard_table_1`, the table, chairs and bench before a door.

    python3 scripts/prop/furniture.py [--check]

writes their solids and what is drawn of them (`drawn.py`).

A group stands along x with the road on its +z side. Each thing is made standing as it is used, its foot
at y = 0 and its front toward +z, and then put down: `resting` finds how it lies. Each thing that touches
the ground has one solid of its own and goes whole with it; what stands on another thing hangs on that
one's solid.
"""

import math
import sys
import zlib
from pathlib import Path
from typing import NamedTuple

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Patch, Prop, Surface, add, between, cross, dot, prism, tube, unit  # noqa: E402


def odd(name, spread, about=0.0):
    """A number of the name's own, `about` give or take `spread`: no two boards are alike, and a second
    run writes the same ones."""
    return about + spread * (zlib.crc32(name.encode()) / 0xFFFFFFFF * 2 - 1)


# ---- Faces ----


class Faces:
    """Collects one patch. Each face has corners of its own, unless it is part of a `net`."""

    def __init__(self, limb, thickness_m):
        self.limb, self.thickness_m = limb, thickness_m
        self.corners, self.triangles = [], []
        # Where on its picture the thing was sawn from.
        self.start = (odd(limb + " u", 0.5, 0.5), odd(limb + " v", 0.5, 0.5))

    def flat(self, points, out, down):
        """A plane face, `out` its outward side, the picture's grain running along `down`."""
        normal = unit(cross(add(points[1], points[0], -1), add(points[2], points[0], -1)))
        if dot(normal, out) < 0:
            points, normal = points[::-1], tuple(-p for p in normal)
        down = unit(add(down, normal, -dot(down, normal)))
        right = cross(down, normal)
        base = len(self.corners)
        u, v = self.start
        for at in points:
            self.corners.append((at, normal, (u + dot(at, right), v - dot(at, down))))
        self.triangles += [(base, base + k, base + k + 1) for k in range(1, len(points) - 1)]

    def net(self, rows, out=None, closed=False):
        """A soft skin through `rows` of as many points each, its normals run together. `out`: a point
        inside it, or a direction, `(kind, value)`; `closed`: the rows run round."""
        count, base = len(rows[0]), len(self.corners)
        wrap = count if closed else count - 1
        sums = {}
        quads = []
        for i in range(len(rows) - 1):
            for k in range(wrap):
                j = (k + 1) % count
                quads.append(((i, k), (i, j), (i + 1, j), (i + 1, k)))
        faces = []
        for a, b, c, d in quads:
            p = [rows[i][k] for i, k in (a, b, c, d)]
            # The shorter diagonal, so that a fold stays a fold.
            pairs = (
                ((a, b, c), (a, c, d))
                if math.dist(p[0], p[2]) <= math.dist(p[1], p[3])
                else ((a, b, d), (b, c, d))
            )
            for face in pairs:
                q = [rows[i][k] for i, k in face]
                normal = cross(add(q[1], q[0], -1), add(q[2], q[0], -1))
                if dot(normal, normal) > 1e-14:
                    faces.append((face, normal, q))
        kind, value = out
        lean = 0.0
        for _, normal, q in faces:
            lean += dot(normal, add(q[0], value, -1) if kind == "round" else value)
        sign = 1.0 if lean >= 0 else -1.0
        for face, normal, _ in faces:
            for key in face:
                sums[key] = add(sums.get(key, (0.0, 0.0, 0.0)), normal, sign)
        # The picture: metres round and down, in the middle of each row.
        round_m = [0.0]
        for k in range(wrap):
            round_m.append(round_m[-1] + max(math.dist(row[k], row[(k + 1) % count]) for row in rows))
        down_m = [0.0]
        for a, b in zip(rows, rows[1:]):
            down_m.append(down_m[-1] + sum(math.dist(p, q) for p, q in zip(a, b)) / count)
        u, v = self.start
        columns = wrap + 1
        for i, row in enumerate(rows):
            for k in range(columns):
                normal = sums.get((i, k % count), (0.0, sign, 0.0))
                self.corners.append((row[k % count], unit(normal), (u + round_m[k], v + down_m[i])))
        for face, _, _ in faces:
            keys = list(face)
            if closed and max(k for _, k in keys) == count - 1 and min(k for _, k in keys) == 0 and wrap > 2:
                keys = [(i, count if k == 0 else k) for i, k in keys]
            triangle = tuple(base + i * columns + k for i, k in keys)
            self.triangles.append(triangle if sign > 0 else triangle[::-1])

    def patch(self, held=None):
        used = sorted({k for face in self.triangles for k in face})
        place = {k: n for n, k in enumerate(used)}
        return Patch(
            self.limb,
            held,
            [self.corners[k] for k in used],
            [tuple(place[k] for k in face) for face in self.triangles],
            self.thickness_m,
        )


# ---- Boards ----


def per_point(value, count):
    return list(value) if isinstance(value, (tuple, list)) else [value] * count


def board(limb, spine, across, wide, thick, faces="tulrse", skew=(0.0, 0.0)):
    """A sawn board along `spine`, `wide` about the direction `across` and `thick` the other way; both may
    change from point to point. `faces` drawn: its broad sides `t` and `u`, its edges `l` and `r` (toward
    `across`), its ends `s` and `e`. `t` looks along `across` x the way it runs. `skew`: how much longer
    its `r` edge is than its `l` at each end, for a saw held askew."""
    count = len(spine)
    wides, thicks = per_point(wide, count), per_point(thick, count)
    ways = [unit(add(b, a, -1)) for a, b in zip(spine, spine[1:])]
    ways = [ways[0], *(unit(add(a, b)) for a, b in zip(ways, ways[1:])), ways[-1]]
    ring = []
    for i, (at, way) in enumerate(zip(spine, ways)):
        side = unit(add(across, way, -dot(across, way)))
        out = cross(side, way)
        ends = (-skew[0] if i == 0 else 0.0) + (skew[1] if i == count - 1 else 0.0)
        ring.append(
            {
                (s, o): add(add(add(at, side, s * wides[i] / 2), out, o * thicks[i] / 2), way, s * ends / 2)
                for s in (-1, 1)
                for o in (-1, 1)
            }
        )
    made = Faces(limb, sorted((max(wides), max(thicks)))[1])
    sides = {
        "t": ((-1, 1), (1, 1)),
        "u": ((-1, -1), (1, -1)),
        "l": ((-1, -1), (-1, 1)),
        "r": ((1, -1), (1, 1)),
    }
    for i in range(count - 1):
        a, b, way = ring[i], ring[i + 1], add(spine[i + 1], spine[i], -1)
        middle = between(spine[i], spine[i + 1], 0.5)
        for name, (p, q) in sides.items():
            if name in faces:
                points = [a[p], a[q], b[q], b[p]]
                centre = tuple(sum(c) / 4 for c in zip(*points))
                made.flat(points, add(centre, middle, -1), way)
    around = ((-1, -1), (1, -1), (1, 1), (-1, 1))
    side = add(ring[0][(1, 1)], ring[0][(-1, 1)], -1)
    if "s" in faces:
        made.flat([ring[0][k] for k in around], tuple(-p for p in ways[0]), side)
    if "e" in faces:
        made.flat([ring[-1][k] for k in around], ways[-1], side)
    return made.patch()


def sheet(limb, spine, across, wide):
    """A thin board, one sheet of it, no edges."""
    return board(limb, spine, across, wide, 0.0, "t")


def shaped(limb, at, right, up, columns, thick, rims="t", back=False):
    """A board cut to a curve: `columns` of (how far along `right`, its lower edge, its upper edge) from
    `at`. Its front, `right` x `up`, is drawn; `rims`: also its upper edge `t`, lower `b`, sides `s`;
    `back`: also its other side."""
    out = unit(cross(right, up))

    def place(x, y, z):
        return add(add(add(at, right, x), up, y), out, z)

    wide = max(c[0] for c in columns) - min(c[0] for c in columns)
    high = max(c[2] for c in columns) - min(c[1] for c in columns)
    made = Faces(limb, min(wide, high))
    grain = right if wide > high else up
    for (x0, low0, high0), (x1, low1, high1) in zip(columns, columns[1:]):
        for z, way in ((thick / 2, out), *(((-thick / 2, tuple(-p for p in out)),) if back else ())):
            made.flat(
                [place(x0, low0, z), place(x1, low1, z), place(x1, high1, z), place(x0, high0, z)], way, grain
            )
        for name, y0, y1, way in (("t", high0, high1, up), ("b", low0, low1, tuple(-p for p in up))):
            if name in rims:
                run = add(place(x1, y1, 0), place(x0, y0, 0), -1)
                points = [place(x0, y0, z) for z in (-thick / 2, thick / 2)]
                points += [place(x1, y1, z) for z in (thick / 2, -thick / 2)]
                made.flat(points, way, run)
    if "s" in rims:
        for (x, low, top), sign in ((columns[0], -1), (columns[-1], 1)):
            points = [
                place(x, low, -thick / 2),
                place(x, low, thick / 2),
                place(x, top, thick / 2),
                place(x, top, -thick / 2),
            ]
            made.flat(points, tuple(sign * p for p in right), up)
    return made.patch()


def rod(limb, spine, radii, across, sides=3):
    """A round rod bent in the plane that `across` stands out of: no band of it is twisted, whichever way
    it runs. Its ends are open."""
    ways = [unit(add(b, a, -1)) for a, b in zip(spine, spine[1:])]
    ways = [ways[0], *(unit(add(a, b)) for a, b in zip(ways, ways[1:])), ways[-1]]
    corners, triangles, down = [], [], 0.0
    round_m = 2 * math.pi * sum(radii) / len(radii)
    for i, (at, way, radius) in enumerate(zip(spine, ways, radii)):
        right = unit(add(across, way, -dot(across, way)))
        up = cross(way, right)
        down -= math.dist(spine[i - 1], at) if i else 0.0
        for k in range(sides + 1):
            angle = 2 * math.pi * k / sides
            out = add(tuple(math.cos(angle) * p for p in right), up, math.sin(angle))
            corners.append((add(at, out, radius), out, (round_m * k / sides, down)))
    for i in range(len(spine) - 1):
        low, high = i * (sides + 1), (i + 1) * (sides + 1)
        for k in range(sides):
            triangles += [(low + k, low + k + 1, high + k + 1), (low + k, high + k + 1, high + k)]
    return Patch(limb, None, corners, triangles, 2 * max(radii))


def band(limb, spine, across, wide):
    """A thin rod bent in one plane, as a flat band that looks along `across`."""
    ways = [unit(add(b, a, -1)) for a, b in zip(spine, spine[1:])]
    ways = [ways[0], *(unit(add(a, b)) for a, b in zip(ways, ways[1:])), ways[-1]]
    corners, triangles, down = [], [], 0.0
    for i, (at, way) in enumerate(zip(spine, ways)):
        side = unit(cross(way, across))
        out = unit(cross(side, way))
        down -= math.dist(spine[i - 1], at) if i else 0.0
        for s in (-0.5, 0.5):
            corners.append((add(at, side, s * wide), out, (s * wide, down)))
    for a in range(0, 2 * len(spine) - 2, 2):
        triangles += [(a, a + 1, a + 3), (a, a + 3, a + 2)]
    return Patch(limb, None, corners, triangles, wide)


def face(limb, points, out, grain, thickness_m):
    """One plane face."""
    made = Faces(limb, thickness_m)
    made.flat(points, out, grain)
    return made.patch()


# ---- Cloth ----


def cloth(limb, rows, out, thickness_m):
    """A cloth lying or hanging through `rows` of points, `out` the side seen."""
    made = Faces(limb, thickness_m)
    made.net(rows, ("way", out))
    return made.patch()


def bag(limb, rings, inside, thickness_m):
    """A soft body through `rings` of points, each running round, about the point `inside`."""
    made = Faces(limb, thickness_m)
    made.net(rings, ("round", inside), closed=True)
    return made.patch()


# ---- Putting down ----

STRAIGHT = ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0))


def turning(axis, degrees):
    """A turn about `axis`: where the three axes go."""
    axis = unit(axis)
    c, s = math.cos(math.radians(degrees)), math.sin(math.radians(degrees))

    def turned(p):
        aside = cross(axis, p)
        along = dot(axis, p) * (1 - c)
        return tuple(c * a + s * b + along * d for a, b, d in zip(p, aside, axis))

    return tuple(turned(axis_) for axis_ in STRAIGHT)


def by(turn, p):
    return tuple(sum(p[k] * turn[k][i] for k in range(3)) for i in range(3))


def then(first, second):
    """Both turns, one after the other."""
    return tuple(by(second, axis) for axis in first)


def put(patches, turn=STRAIGHT, at=(0.0, 0.0, 0.0)):
    """The patches turned about the origin and carried to `at`."""

    def moved(one):
        corners = [(add(by(turn, p), at), unit(by(turn, n)), uv) for p, n, uv in one.corners]
        return one._replace(corners=corners)

    return [moved(one) for one in patches]


def points_of(patches):
    return [corner[0] for one in patches for corner in one.corners]


def lowest(patches):
    return min(p[1] for p in points_of(patches))


def weight_point(patches):
    """About where it balances: the middle of what is drawn."""
    size, sum_ = 0.0, (0.0, 0.0, 0.0)
    for one in patches:
        for triangle in one.triangles:
            a, b, c = (one.corners[k][0] for k in triangle)
            normal = cross(add(b, a, -1), add(c, a, -1))
            area = math.sqrt(dot(normal, normal))
            size += area
            sum_ = add(sum_, add(add(a, b), c), area / 3)
    return tuple(p / size for p in sum_)


def resting(patches, down):
    """The turn that lays a thing on the ground on the three points it can lie on, `down` (its own way)
    about downward: of the planes that touch it and that it does not roll off, the one nearest `down`."""
    points = list({tuple(round(c, 4) for c in p) for p in points_of(patches)})
    balance = weight_point(patches)
    down = unit(down)
    # Only what lies far out on that side can touch.
    points.sort(key=lambda p: -dot(p, down))
    points = points[:26]
    everything = [p for p in points_of(patches)]
    best, chosen = 0.2, None
    for i, a in enumerate(points):
        for j in range(i + 1, len(points)):
            for k in range(j + 1, len(points)):
                b, c = points[j], points[k]
                normal = cross(add(b, a, -1), add(c, a, -1))
                size = math.sqrt(dot(normal, normal))
                if size < 1e-3:
                    continue
                normal = tuple(p / size for p in normal)
                if dot(normal, down) < 0:
                    normal = tuple(-p for p in normal)
                if dot(normal, down) <= best:
                    continue
                out = dot(normal, a) + 2e-3
                if any(dot(normal, p) > out for p in everything):
                    continue
                touching = [p for p in points if dot(normal, p) > out - 6e-3]
                if within(balance, touching, normal):
                    best, chosen = dot(normal, down), normal
    if chosen is None:
        raise ValueError("it lies on no side near that one")
    axis = cross(chosen, (0.0, -1.0, 0.0))
    angle = math.degrees(math.acos(max(-1.0, min(1.0, -chosen[1]))))
    return (
        turning(axis, angle)
        if dot(axis, axis) > 1e-12
        else (STRAIGHT if chosen[1] < 0 else turning((1, 0, 0), 180))
    )


def travel_m(moving, way, still):
    """How far patches go along `way` until they touch others: from every corner and along every edge of
    both, to the other's faces."""

    def samples(patches):
        found = set()
        for one in patches:
            for triangle in one.triangles:
                p = [one.corners[k][0] for k in triangle]
                for a, b in ((p[0], p[1]), (p[1], p[2]), (p[2], p[0])):
                    a, b = min(a, b), max(a, b)
                    found |= {tuple(round(c, 5) for c in between(a, b, k / 8)) for k in range(9)}
        return found

    def faces(patches):
        return [[one.corners[k][0] for k in triangle] for one in patches for triangle in one.triangles]

    best = math.inf
    for points, targets, sign in (
        (samples(moving), faces(still), 1.0),
        (samples(still), faces(moving), -1.0),
    ):
        ray = tuple(sign * p for p in unit(way))
        for a, b, c in targets:
            ab, ac = add(b, a, -1), add(c, a, -1)
            h = cross(ray, ac)
            lean = dot(ab, h)
            if abs(lean) < 1e-9:
                continue
            for point in points:
                s = add(point, a, -1)
                u = dot(s, h) / lean
                if u < 0 or u > 1:
                    continue
                q = cross(s, ab)
                v = dot(ray, q) / lean
                if v >= 0 and u + v <= 1:
                    far = dot(ac, q) / lean
                    if 0 <= far < best:
                        best = far
    if best == math.inf:
        raise ValueError("nothing lies that way")
    return best


def within(point, corners, normal):
    """Whether `point`, seen along `normal`, lies over the outline of `corners`."""
    first = unit(cross(normal, (1.0, 0.0, 0.0) if abs(normal[0]) < 0.9 else (0.0, 1.0, 0.0)))
    second = cross(normal, first)
    angles = []
    for corner in corners:
        way = add(corner, point, -1)
        angles.append(math.atan2(dot(way, second), dot(way, first)))
    angles.sort()
    gaps = [b - a for a, b in zip(angles, [*angles[1:], angles[0] + 2 * math.pi])]
    return max(gaps) < math.pi


# ---- What the laws hold ----


def lump(name, at, yaw_deg, foot, top, high_m, shift=(0.0, 0.0)):
    """A block with a level foot as deep as the thing has sunk, `foot` and `top` its (length, depth), its middle over `at`
    (x, z), its top moved by `shift` (its own length and depth ways); whole until it is crushed. What leans is given the
    room under it, for a block stands by itself: no solid of a group holds another."""
    turn = turning((0, 1, 0), yaw_deg)

    def outline(size, y, moved):
        # Counter-clockwise seen from above.
        corners = ((1, 1), (1, -1), (-1, -1), (-1, 1))
        return [
            add(by(turn, (a * size[0] / 2 + moved[0], 0.0, b * size[1] / 2 + moved[1])), (at[0], y, at[1]))
            for a, b in corners
        ]

    grain = by(turn, (1.0, 0.0, 0.0) if foot[0] >= foot[1] else (0.0, 0.0, 1.0))
    longer = 4 * max(*foot, *top, high_m)
    return prism(name, outline(foot, -SUNK_M, (0, 0)), outline(top, high_m, shift), longer, grain)


def hung(patches, solid):
    """The patches on that solid: they go whole with it."""
    _, centre = solid.volume_and_centre()
    return [one._replace(held=tuple(round(c, 3) for c in centre)) for one in patches]


SCRIPT = "scripts/prop/furniture.py"

UP, OVER, DOWN = (0.0, 1.0, 0.0), (0.0, 0.0, 1.0), (0.0, -1.0, 0.0)
ALONG, BACK = (1.0, 0.0, 0.0), (0.0, 0.0, -1.0)
# How deep a thing's lowest edge has sunk into the mud, m.
SUNK_M = 0.08

LENGTHS_WHY = "never cut: longer than the thing, which goes whole until it is crushed"
LOOK = {
    "wood": Surface(
        "grey_planks",
        ((0.62, 0.55, 0.48), "Taste", "a house's furniture at the ground: wet, with mud splashed on it"),
        ((0.86, 0.72, 0.58), "Taste", "a house's furniture: browner than wood that stood outside for years"),
    ),
    "paint": Surface(
        "painted_planks",
        ((0.30, 0.36, 0.33), "Taste", "a painted chest at the ground, splashed"),
        ((0.38, 0.50, 0.48), "Taste", "a dowry chest's blue-green, worn"),
    ),
    "cloth": Surface(
        "cloth",
        ((0.36, 0.31, 0.25), "Taste", "bedding at the ground: wet through"),
        ((0.68, 0.62, 0.52), "Taste", "homespun linen, never bleached"),
    ),
    "woven": Surface(
        "cloth",
        ((0.26, 0.13, 0.10), "Taste", "a woven rug at the ground: wet through"),
        ((0.44, 0.17, 0.13), "Taste", "a woven rug, madder red gone dull"),
    ),
    "wool": Surface(
        "cloth",
        ((0.20, 0.18, 0.16), "Taste", "a coat's hem: wet"),
        ((0.31, 0.28, 0.25), "Taste", "a coat of undyed dark wool"),
    ),
    "iron": Surface(
        "plaster",
        ((0.20, 0.18, 0.17), "Taste", "a chest's iron bands, dull"),
        ((0.22, 0.20, 0.19), "Taste", "a chest's iron bands, dull"),
    ),
    "enamel": Surface(
        "plaster",
        ((0.95, 0.95, 0.95), "Taste", "a white enamel bowl"),
        ((1.0, 1.0, 1.0), "Taste", "a white enamel bowl"),
    ),
}
#: A limb's surface where it is not wood, by the part of its name after the colon.
SURFACES = {
    "bag": "cloth",
    "ears": "cloth",
    "drape": "woven",
    "linen": "cloth",
    "coat": "wool",
    "strap": "iron",
    "bowl": "enamel",
}


def worn(limb):
    """What a limb is covered with."""
    thing, part = limb.split(": ")
    return SURFACES.get(part.rstrip(" -0123456789"), "paint" if thing == "chest" else "wood")


class Thing(NamedTuple):
    near: list
    far: list

    def put(self, turn, at):
        return Thing(put(self.near, turn, at), put(self.far, turn, at))


# ---- The things, m ----

# A kitchen table of three boards on a frame.
TABLE_LONG, TABLE_WIDE, TABLE_HIGH, TABLE_BOARD = 1.50, 0.78, 0.76, 0.034
TABLE_BOARDS = (0.235, 0.30, 0.245)
LEG_X, LEG_Z, APRON = 0.63, 0.30, 0.11


def table(name="table"):
    near, far = [], []
    y, z = TABLE_HIGH - TABLE_BOARD / 2, -TABLE_WIDE / 2
    for k, wide in enumerate(TABLE_BOARDS):
        limb = f"{name}: top {k}"
        ends = [side * TABLE_LONG / 2 + odd(f"{limb} {side}", 0.02) for side in (-1, 1)]
        spine = [(x, y + odd(f"{limb} {x}", 0.003), z + wide / 2) for x in ends]
        # The outer boards show their outer edges.
        edges = {0: "l", len(TABLE_BOARDS) - 1: "r"}.get(k, "")
        near.append(board(limb, spine, OVER, wide - 0.006, TABLE_BOARD, "tuse" + edges))
        z += wide
    far.append(sheet(f"{name}: top", [(-0.75, y, 0.0), (0.75, y, 0.0)], OVER, TABLE_WIDE))
    under = TABLE_HIGH - TABLE_BOARD - APRON / 2
    for k, (side, x) in enumerate(((1, LEG_X), (-1, LEG_X), (1, LEG_Z), (-1, LEG_Z))):
        out = side * (LEG_Z if k < 2 else LEG_X) + side * 0.03
        spine = (
            [(-side * x, under, out), (side * x, under, out)]
            if k < 2
            else [(out, under, side * x), (out, under, -side * x)]
        )
        for shape in (near, far):
            faces = "tr" if shape is near else "t"
            shape.append(
                board(f"{name}: apron {k}", spine, DOWN, APRON, 0.02 if shape is near else 0.0, faces)
            )
    for k, (a, b) in enumerate(((-1, -1), (1, -1), (1, 1), (-1, 1))):
        top = (a * LEG_X, TABLE_HIGH - TABLE_BOARD, b * LEG_Z)
        foot = (a * (LEG_X + 0.01), 0.0, b * (LEG_Z + 0.008))
        limb = f"{name}: leg {k}"
        if k == 2:
            # One leg broke once: a stake took its place, round, stouter and out of plumb.
            foot = add(foot, (0.05, 0.0, 0.025))
            near.append(tube(limb, None, [top, foot], [0.036, 0.03], 5, cut=DOWN))
        else:
            near.append(board(limb, [top, foot], ALONG, (0.064, 0.046), (0.064, 0.046), "tulre"))
        far.append(tube(limb, None, [top, foot], [0.038, 0.03], 3))
    return Thing(near, far)


# A joiner's chair: two posts that lean back above the seat, slats between them.
SEAT_HIGH = 0.45


def plank_chair(name="chair", lost=None):
    """`lost`: the slat, from the top, that is gone."""
    near, far = [], []
    for side in (-1, 1):
        spine = [
            (side * 0.178, 0.0, -0.205),
            (side * 0.172, 0.44, -0.18),
            (side * 0.182, 0.90, -0.27 + odd(name + str(side), 0.008)),
        ]
        near.append(
            board(f"{name}: post {side}", spine, ALONG, (0.030, 0.036, 0.028), (0.028, 0.034, 0.024), "tulre")
        )
        far.append(tube(f"{name}: post {side}", None, spine, [0.018] * 3, 3))
        leg = [
            (side * 0.185, SEAT_HIGH - 0.02, 0.165),
            (side * (0.198 + odd(f"{name} leg {side}", 0.008)), 0.0, 0.185),
        ]
        near.append(board(f"{name}: leg {side}", leg, ALONG, (0.038, 0.028), (0.038, 0.028), "tulre"))
        far.append(tube(f"{name}: leg {side}", None, leg, [0.021, 0.016], 3))
    seat = [(0.0, SEAT_HIGH - 0.018, -0.205), (0.006, SEAT_HIGH - 0.014, 0.215)]
    near.append(board(f"{name}: seat", seat, ALONG, (0.375, 0.44), 0.032))
    far.append(sheet(f"{name}: seat", seat, ALONG, (0.375, 0.44)))
    for k, (y, high) in enumerate(((0.83, 0.085), (0.70, 0.05), (0.59, 0.045))):
        if k != lost:
            z = -0.18 - 0.09 * (y - 0.44) / 0.46
            tilt = odd(f"{name} slat {k}", 0.006)
            slat = [(-0.17, y - tilt, z), (0.17, y + tilt, z)]
            near.append(board(f"{name}: slat {k}", slat, UP, high, 0.014, "tr"))
            if k < 2:
                far.append(sheet(f"{name}: slat {k}", slat, UP, high))
    rungs = (((-0.19, 0.24, 0.175), (0.19, 0.235, 0.175)), ((-0.185, 0.16, 0.175), (-0.175, 0.165, -0.2)),
             ((0.185, 0.165, 0.175), (0.175, 0.155, -0.2)))  # fmt: skip
    for k, rung in enumerate(rungs):
        near.append(sheet(f"{name}: rung {k}", list(rung), (0.45, 1.0, 0.45), 0.03))
    return Thing(near, far)


# A chair of bent beech, as the town's: one rod makes both hind legs and the back.
BENT_BACK = (
    (0.205, 0.0, -0.245),
    (0.165, 0.45, -0.175),
    (0.192, 0.65, -0.205),
    (0.172, 0.79, -0.23),
    (0.10, 0.88, -0.25),
)
BENT_TOP = (0.0, 0.905, -0.255)
BENT_SEAT, BENT_HIGH = 0.205, 0.465


def bent_chair(name="bentwood"):
    near, far = [], []
    right = list(BENT_BACK)
    hoop = [*((-x, y, z) for x, y, z in right), BENT_TOP, *reversed(right)]
    near.append(rod(f"{name}: back", hoop, [0.013, 0.016, *[0.0155] * 7, 0.016, 0.013], OVER))
    few = [right[0], right[1], right[3]]
    few = [*((-x, y, z) for x, y, z in few), BENT_TOP, *reversed(few)]
    far.append(band(f"{name}: back", few, OVER, 0.036))
    inner = [(0.085, 0.46, -0.185), (0.10, 0.64, -0.21), (0.05, 0.775, -0.235)]
    inner = [*((-x, y, z) for x, y, z in inner), *reversed(inner)]
    near.append(band(f"{name}: inner back", inner, OVER, 0.026))
    for side in (-1, 1):
        leg = [(side * 0.125, BENT_HIGH - 0.03, 0.125), (side * 0.15, 0.26, 0.15), (side * 0.185, 0.0, 0.20)]
        near.append(tube(f"{name}: leg {side}", None, leg, [0.018, 0.016, 0.012], 3, cut=DOWN))
        far.append(sheet(f"{name}: leg {side}", [leg[0], leg[2]], (1.0, 0.0, -side), 0.032))
    rim = [
        (BENT_SEAT * math.cos(a), BENT_SEAT * math.sin(a) - 0.005)
        for a in (math.pi / 4 * (k + 0.5) for k in range(8))
    ]
    near.append(disc(f"{name}: seat", rim, BENT_HIGH, 0.034))
    far.append(face(f"{name}: seat", [(x, BENT_HIGH - 0.01, z) for x, z in rim[::2]], UP, OVER, 0.034))
    # The hoop that holds the four legs together.
    ring = [
        (0.15 * math.cos(a), 0.225, 0.16 * math.sin(a) - 0.015)
        for a in (math.pi / 3 * (k + 0.5) for k in range(7))
    ]
    near.append(hoop_of(f"{name}: hoop", ring, 0.022))
    return Thing(near, far)


def hoop_of(limb, spine, high):
    """A hoop lying level, as a band seen from the side."""
    return cloth(
        limb,
        [[add(p, UP, high) for p in spine], spine],
        unit((spine[0][0] + spine[1][0], 0.0, spine[0][2] + spine[1][2])),
        high,
    )


def disc(limb, rim, top, thick):
    """A round seat: its two faces and its rim."""
    whole = face(limb, [(x, top, z) for x, z in rim], UP, OVER, thick)
    under = face(limb, [(x * 0.96, top - thick, z * 0.96) for x, z in rim], DOWN, OVER, thick)
    ring = [[(x, top, z) for x, z in rim], [(x * 0.96, top - thick, z * 0.96) for x, z in rim]]
    edge = bag(limb, ring, (0.0, top - thick / 2, 0.0), thick)
    return drawn.joined(limb, None, [whole, under, edge])


# A dowry chest on two runners, its lid of three boards thrown back.
CHEST_LONG, CHEST_DEEP, CHEST_FOOT, CHEST_RIM = 1.10, 0.56, 0.07, 0.56
LID = ((-0.29, 0.0), (-0.17, 0.10), (0.13, 0.105), (0.29, 0.0))


def chest(name="chest", open_deg=103.0, drape=True):
    near, far = [], []
    wide, wall = (CHEST_LONG / 2, CHEST_DEEP / 2), 0.03

    def at(x, y, z, inset=0.0):
        # Its walls lean out a little toward the rim.
        less = 0.03 * (CHEST_RIM - y) / (CHEST_RIM - CHEST_FOOT) + inset
        return x * (wide[0] - less), y, z * (wide[1] - less)

    sides = (
        ((-1, 1), (1, 1), OVER),
        ((1, 1), (1, -1), ALONG),
        ((1, -1), (-1, -1), BACK),
        ((-1, -1), (-1, 1), (-1.0, 0.0, 0.0)),
    )
    inside = CHEST_RIM - 0.20
    for k, (a, b, out) in enumerate(sides):
        run = add(at(*(b[0], CHEST_RIM, b[1])), at(*(a[0], CHEST_RIM, a[1])), -1)
        wall_of = [
            at(a[0], CHEST_FOOT, a[1]),
            at(b[0], CHEST_FOOT, b[1]),
            at(b[0], CHEST_RIM, b[1]),
            at(a[0], CHEST_RIM, a[1]),
        ]
        rim = [
            at(a[0], CHEST_RIM, a[1]),
            at(b[0], CHEST_RIM, b[1]),
            at(b[0], CHEST_RIM, b[1], wall),
            at(a[0], CHEST_RIM, a[1], wall),
        ]
        inner = [
            at(a[0], CHEST_RIM, a[1], wall),
            at(b[0], CHEST_RIM, b[1], wall),
            at(b[0], inside, b[1], wall),
            at(a[0], inside, a[1], wall),
        ]
        near.append(face(f"{name}: wall {k}", wall_of, out, run, CHEST_RIM))
        near.append(face(f"{name}: rim {k}", rim, UP, run, wall))
        near.append(face(f"{name}: inner wall {k}", inner, tuple(-p for p in out), run, 0.2))
        far.append(face(f"{name}: wall {k}", wall_of, out, run, CHEST_RIM))
    # What nobody had room for, turned over by quick hands.
    heap = [[(x, y, z) for x, y in zip((-0.50, -0.12, 0.2, 0.50), ys)] for z, ys in
            ((-0.23, (0.40, 0.46, 0.38, 0.42)), (0.02, (0.43, 0.60, 0.47, 0.55)), (0.23, (0.39, 0.44, 0.53, 0.40)))]  # fmt: skip
    near.append(cloth(f"{name}: linen", heap, UP, 0.1))
    far.append(near[-1])
    for side in (-1, 1):
        spine = [(side * 0.40, 0.035, -0.30), (side * 0.41, 0.035, 0.31)]
        near.append(board(f"{name}: runner {side}", spine, ALONG, 0.06, 0.07, "lrse"))
        far.append(sheet(f"{name}: runner {side}", spine, UP, 0.07))
    # The lid hangs askew: one hinge has pulled out of the wood.
    turn = then(then(turning(ALONG, -open_deg), turning(OVER, 2.5)), turning(UP, -1.5))
    hinge = (0.0, CHEST_RIM + 0.005, -CHEST_DEEP / 2)
    lid = []
    half = CHEST_LONG / 2 + 0.012
    curve = [(z + 0.29, y) for z, y in LID]
    for k, ((z0, y0), (z1, y1)) in enumerate(zip(curve, curve[1:])):
        out = (0.0, z1 - z0, y0 - y1)
        for skin, less, limb in ((out, 0.0, "lid"), (tuple(-p for p in out), 0.022, "inner lid")):
            points = [
                (x, y - less, z + (less if k == 0 and z == z0 else -less if k == 2 and z == z1 else 0.0))
                for x, y, z in ((-half, y0, z0), (half, y0, z0), (half, y1, z1), (-half, y1, z1))
            ]
            points = [(x, max(y, 0.0), z) for x, y, z in points]
            lid.append(face(f"{name}: {limb} {k}", points, skin, ALONG, 0.3))
    for side in (-1, 1):
        lid.append(
            face(
                f"{name}: lid end {side}",
                [(side * (half - 0.012), y, z) for z, y in curve],
                (side, 0.0, 0.0),
                OVER,
                0.1,
            )
        )
    near += put(lid, turn, hinge)
    far += put([one for one in lid if "inner" not in one.limb], turn, hinge)
    for side in (-1, 1):
        x = side * 0.33
        points = [at(1, 0.10, 1), at(1, 0.555, 1)]
        spine = [(x, p[1], p[2] + 0.004) for p in points]
        near.append(sheet(f"{name}: strap {side}", spine, ALONG, 0.045))
    if drape:
        rows = [[(x + s, y, z) for x, y, z, s in row] for row in (
            ((-0.30, 0.50, 0.12, 0), (-0.08, 0.56, 0.10, 0), (0.12, 0.50, 0.14, 0)),
            ((-0.31, 0.585, 0.27, 0), (-0.09, 0.58, 0.275, 0), (0.13, 0.585, 0.27, 0)),
            ((-0.33, 0.38, 0.315, 0), (-0.10, 0.34, 0.335, 0), (0.12, 0.40, 0.305, 0)),
            ((-0.30, 0.13, 0.33, 0), (-0.14, 0.02, 0.40, 0), (0.15, 0.20, 0.30, 0)),
        )]  # fmt: skip
        near.append(cloth(f"{name}: drape", rows, (0.0, 0.5, 1.0), 0.45))
        far.append(near[-1])
    return Thing(near, far)


# A wardrobe of soft wood with two doors.
WARDROBE = (0.95, 1.72, 0.48)


def wardrobe(name="wardrobe"):
    near, far = [], []
    half, high, front = WARDROBE[0] / 2, WARDROBE[1] - 0.07, WARDROBE[2] / 2
    low, top, edge, deep = 0.13, high - 0.10, half - 0.04, -front + 0.02

    def quad(limb, points, out, grain=UP, thick=0.4, shapes=(near, far)):
        for shape in shapes:
            shape.append(face(f"{name}: {limb}", points, out, grain, thick))

    for side in (-1, 1):
        x = side * half
        quad(
            f"side {side}", [(x, 0, -front), (x, 0, front), (x, high, front), (x, high, -front)], (side, 0, 0)
        )
    quad("foot", [(-half, 0, -front), (half, 0, -front), (half, 0, front), (-half, 0, front)], DOWN, ALONG)
    # The door that stayed shut, and the frame round the one that did not.
    quad("shut door", [(-half, 0, front), (0, 0, front), (0, high, front), (-half, high, front)], OVER)
    quad(
        "stile",
        [(edge, 0, front), (half, 0, front), (half, high, front), (edge, high, front)],
        OVER,
        thick=0.04,
    )
    quad(
        "lower rail",
        [(0, 0, front), (edge, 0, front), (edge, low, front), (0, low, front)],
        OVER,
        ALONG,
        0.13,
    )
    quad(
        "upper rail",
        [(0, top, front), (edge, top, front), (edge, high, front), (0, high, front)],
        OVER,
        ALONG,
        0.1,
    )
    # Inside it is dark.
    rear = [(-half + 0.02, low, deep), (edge, low, deep), (edge, top, deep), (-half + 0.02, top, deep)]
    quad("inside back", rear, OVER)
    quad(
        "inside right",
        [(edge, low, front), (edge, low, deep), (edge, top, deep), (edge, top, front)],
        (-1, 0, 0),
    )
    quad(
        "inside left",
        [(0, low, front), (-half + 0.02, low, deep), (-half + 0.02, top, deep), (0, top, front)],
        ALONG,
    )
    quad(
        "inside foot",
        [(0, low, front), (edge, low, front), (edge, low, deep), (-half + 0.02, low, deep)],
        UP,
        ALONG,
    )
    quad(
        "inside top",
        [(0, top, front), (edge, top, front), (edge, top, deep), (-half + 0.02, top, deep)],
        DOWN,
        ALONG,
    )
    # The moulding round its head stands out in front and at the sides.
    y0, y1 = high, WARDROBE[1]
    near.append(
        board(
            f"{name}: head",
            [(0.0, y0 - 0.02, 0.012), (0.0, y1, 0.03)],
            ALONG,
            (WARDROBE[0] + 0.02, WARDROBE[0] + 0.11),
            (2 * front + 0.03, 2 * front + 0.06),
            "tlrse",
        )
    )
    far.append(near[-1])
    # Lying on its back, the open door has fallen over the side and holds by its lower hinge alone.
    door = [(half + 0.025, low + 0.03, 0.03), (half + 0.06, top + 0.02, -0.02)]
    near.append(board(f"{name}: open door", door, (0.12, 0.0, -1.0), 0.42, 0.022))
    far.append(sheet(f"{name}: open door", door, (0.12, 0.0, -1.0), 0.42))
    return Thing(near, far)


# The ends of a wooden bed taken apart, a curved board between two posts, and its side boards.
def bed_end(name, high, peak, columns=7):
    near, far = [], []
    for side in (-1, 1):
        spine = [(side * 0.48, 0.0, 0.0), (side * 0.48, high, 0.0)]
        near.append(board(f"{name}: post {side}", spine, ALONG, (0.05, 0.068), (0.05, 0.068), "tulre"))
    middle = (columns - 1) / 2
    outline = []
    for k in range(columns):
        x = (k - middle) / middle
        rise = max(0.0, math.cos(x * math.pi / 2 * 1.02)) ** 1.6
        outline.append((0.455 * x, 0.30, high - 0.10 + (peak - high + 0.10) * rise))
    near.append(shaped(f"{name}: board", (0.0, 0.0, 0.0), ALONG, UP, outline, 0.024))
    few = [(-0.50, 0.30, high - 0.03), (0.0, 0.30, peak), (0.50, 0.30, high - 0.03)]
    far.append(shaped(f"{name}: board", (0.0, 0.0, 0.0), ALONG, UP, few, 0.0, rims=""))
    for side in (-1, 1):
        far.append(
            sheet(f"{name}: post {side}", [(side * 0.48, 0.0, 0.0), (side * 0.48, 0.32, 0.0)], ALONG, 0.055)
        )
    return Thing(near, far)


def side_board(name):
    spine = [(-0.95, 0.0, 0.0), (0.95, 0.0, 0.0)]
    near = board(f"{name}: board", spine, UP, 0.15, 0.026, skew=(0.01, -0.012))
    return Thing([near], [sheet(f"{name}: board", spine, UP, 0.15)])


# Bedding tied up in a sheet by its four corners.
def bundle(name="bundle", wide=0.36, high=0.46):
    """`wide`: how far out its belly reaches; `high`: up to its knot."""
    sides = 8
    levels = ((-0.03, 0.86), (0.33, 1.0), (0.72, 0.72), (1.0, 0.12))
    rings = []
    for n, (share, out) in enumerate(levels):
        ring = []
        for k in range(sides):
            angle = 2 * math.pi * k / sides
            # Its corners push out where the things inside are hard.
            r = wide * out * odd(f"{name} {n} {k}", 0.14 if n < 3 else 0.0, 1.0)
            # Pleats run down from the knot.
            r *= (0.87 if k % 2 else 1.06) if n == 2 else 1.0
            ring.append(
                (
                    r * math.cos(angle),
                    high * share + odd(f"{name} {n} {k} y", 0.025 if n in (1, 2) else 0.0),
                    r * math.sin(angle),
                )
            )
        rings.append(ring)
    near = [bag(f"{name}: bag", rings, (0.0, high * 0.4, 0.0), 2 * wide)]
    # The four corners of the sheet stick out of the knot.
    ears = []
    for k in range(4):
        angle = math.pi / 2 * k + odd(f"{name} ear {k}", 0.35, 0.4)
        way, side = (math.cos(angle), 0.0, math.sin(angle)), (-math.sin(angle), 0.0, math.cos(angle))
        reach, droop = odd(f"{name} ear {k} long", 0.04, 0.21), odd(f"{name} ear {k} low", 0.06, 0.02)
        root = (0.0, high - 0.01, 0.0)
        middle = add(add(root, way, reach * 0.5), UP, odd(f"{name} ear {k} up", 0.03, 0.09))
        tip = add(add(root, way, reach), UP, droop)
        ears.append(
            cloth(
                "",
                [
                    [add(root, side, -0.02), add(root, side, 0.02)],
                    [add(middle, side, -0.07), add(middle, side, 0.07)],
                    [add(tip, side, -0.012), add(tip, side, 0.012)],
                ],
                add(UP, way, -0.3),
                0.14,
            )
        )
    near.append(drawn.joined(f"{name}: ears", None, ears))
    # Six sides through the same outline, a cone to the knot, and the ears flat.
    few = []
    for ring in rings[:3]:
        few.append([])
        for k in range(6):
            place = k * sides / 6
            at = drawn.between(ring[int(place)], ring[(int(place) + 1) % sides], place % 1)
            few[-1].append((at[0] * 1.11, at[1], at[2] * 1.11))
    few.append([(0.0, high, 0.0)] * 6)
    far = [bag(f"{name}: bag", few, (0.0, high * 0.4, 0.0), 2 * wide)]
    for one in ears:
        p = [corner[0] for corner in one.corners]
        flat = [drawn.between(p[0], p[1], 0.5), p[2], drawn.between(p[4], p[5], 0.5), p[3]]
        far.append(cloth(f"{name}: ears", [[flat[1], flat[0]], [flat[2], flat[3]]], UP, 0.14))
    return Thing(near, far)


# A cradle on two rockers.
def cradle(name="cradle"):
    near, far = [], []
    long = 0.43
    for side, head in ((-1, 0.64), (1, 0.52)):
        x = side * long
        # Its ends stand a little outward and are cut round; the one at the head is higher.
        up = unit((side * 0.08, 1.0, 0.0))
        end = [
            (-0.21, 0.36, 0.43),
            (-0.13, 0.13, head - 0.04),
            (0.0, 0.13, head),
            (0.13, 0.13, head - 0.04),
            (0.21, 0.36, 0.43),
        ]
        near.append(shaped(f"{name}: end {side}", (x, 0.0, 0.0), BACK, up, end, 0.022))
        few = [(-0.21, 0.36, 0.43), (-0.10, 0.13, head - 0.02), (0.10, 0.13, head - 0.02), (0.21, 0.36, 0.43)]
        far.append(shaped(f"{name}: end {side}", (x, 0.0, 0.0), BACK, up, few, 0.0, rims=""))
        x -= side * 0.03
        rocker = [(-0.29, 0.065, 0.10), (-0.12, 0.005, 0.13), (0.12, 0.005, 0.13), (0.29, 0.065, 0.10)]
        near.append(shaped(f"{name}: rocker {side}", (x, 0.0, 0.0), BACK, UP, rocker, 0.035, rims="tb"))
        far.append(
            shaped(
                f"{name}: rocker {side}",
                (x, 0.0, 0.0),
                BACK,
                UP,
                [rocker[0], (0.0, 0.0, 0.13), rocker[3]],
                0.0,
                rims="",
            )
        )
    for side in (-1, 1):
        wall = [(-long, 0.275, side * 0.175), (long, 0.275, side * 0.175)]
        near.append(board(f"{name}: side {side}", wall, (0.0, 1.0, side * 0.3), 0.30, 0.018, "tr"))
        far.append(sheet(f"{name}: side {side}", wall, (0.0, 1.0, side * 0.3), 0.30))
    floor = [(-long, 0.14, 0.0), (long, 0.14, 0.0)]
    for shape in (near, far):
        shape.append(sheet(f"{name}: floor", floor, OVER, 0.27))
    return Thing(near, far)


# A bench: a sagging plank on two boards that stand astride.
def bench(name="bench"):
    seat = [(-0.80, 0.445, 0.0), (0.02, 0.425, 0.004), (0.80, 0.44, -0.005)]
    near = [board(f"{name}: seat", seat, OVER, (0.25, 0.27, 0.26), 0.045, skew=(0.015, 0.02))]
    far = [sheet(f"{name}: seat", seat, OVER, 0.26)]
    for side in (-1, 1):
        leg = [(side * 0.60, 0.42, 0.0), (side * 0.68, 0.0, 0.0)]
        near.append(board(f"{name}: leg {side}", leg, OVER, (0.20, 0.25), 0.035, "tulr"))
        far.append(sheet(f"{name}: leg {side}", leg, OVER, (0.20, 0.25)))
    near.append(sheet(f"{name}: tie", [(-0.64, 0.21, 0.0), (0.64, 0.20, 0.0)], UP, 0.07))
    far.append(sheet(f"{name}: tie", [(-0.64, 0.21, 0.0), (0.64, 0.20, 0.0)], UP, 0.07))
    return Thing(near, far)


def bowl(name="bowl"):
    """An enamel bowl somebody ate from."""
    rings = [
        [(r * math.cos(k * math.pi / 3), y, r * math.sin(k * math.pi / 3)) for k in range(6)]
        for y, r in ((0.075, 0.135), (0.0, 0.07))
    ]
    wall = bag(f"{name}: bowl", rings, (0.0, 0.04, 0.0), 0.1)
    floor = face(f"{name}: bowl", rings[1], UP, ALONG, 0.1)
    return Thing([wall, floor], [wall, floor])


def coat(chair, name="coat"):
    """The chair with a coat over its back, one sleeve hanging lower."""
    rows = [
        [(-0.19, 0.60, -0.17), (0.0, 0.56, -0.175), (0.20, 0.61, -0.17)],
        [(-0.21, 0.90, -0.245), (0.0, 0.875, -0.24), (0.21, 0.895, -0.245)],
        [(-0.215, 0.88, -0.295), (0.0, 0.86, -0.29), (0.215, 0.875, -0.295)],
        [(-0.25, 0.42, -0.285), (-0.02, 0.33, -0.32), (0.24, 0.24, -0.29)],
    ]
    near = cloth(f"{name}: coat", rows, UP, 0.45)
    return Thing([*chair.near, near], [*chair.far, near])


# ---- Putting them down ----


def standing(thing, x, z, yaw, tip=(0.0, 0.0), sunk=SUNK_M):
    """On its feet, as it is used, one side sunk deeper: `tip`, degrees about x and z."""
    turn = then(then(turning(ALONG, tip[0]), turning(OVER, tip[1])), turning(UP, yaw))
    thing = thing.put(turn, (x, 0.0, z))
    return thing.put(turning(UP, 0), (0.0, -sunk - lowest(thing.near), 0.0))


def lying(thing, down, x, z, yaw, sunk=SUNK_M):
    """On the side its own direction `down` points out of, the middle of its weight over (x, z)."""
    turn = then(resting(thing.near, down), turning(UP, yaw))
    thing = thing.put(turn, (0.0, 0.0, 0.0))
    middle = weight_point(thing.near)
    return thing.put(turning(UP, 0), (x - middle[0], -sunk - lowest(thing.near), z - middle[2]))


def against(thing, way, other):
    """Moved along `way` until it touches the other thing."""
    way = unit(way)
    return thing.put(STRAIGHT, tuple(travel_m(thing.near, way, other.near) * p for p in way))


def propped(thing, x, z, yaw, other):
    """A board, its near end on the ground and its middle over (x, z), lying on the other thing."""
    low, high = 0.0, 60.0
    for _ in range(14):
        slope = (low + high) / 2
        put_so = thing.put(
            then(then(turning(ALONG, 12.0), turning(OVER, -slope)), turning(UP, yaw)), (x, 3.0, z)
        )
        put_so = against(put_so, DOWN, other)
        low, high = (slope, high) if lowest(put_so.near) > -SUNK_M else (low, slope)
    return put_so


class Lump(NamedTuple):
    solid: object
    matter: str
    things: list


def group(id_, lumps):
    near, far = [], []
    for one in lumps:
        for thing in one.things:
            near += hung(thing.near, one.solid)
            far += [patch._replace(held=None) for patch in thing.far]
    near, far = (drawn.dressed(shape, worn) for shape in (near, far))
    look = {name: LOOK[name] for name in LOOK if any(patch.wears == name for patch in (*near, *far))}
    solids = [one.solid._replace(matter=one.matter) for one in lumps]
    return Prop(id_, -SUNK_M, "resting", solids, [], LENGTHS_WHY, look, near, far)


def waiting_for_the_wagon():
    """Set down in a row: the wardrobe laid on its back, the cradle on it out of the mud, the table on its
    side, the chest opened once more, and a chair somebody sat on until the wagon came."""
    case = lying(wardrobe(), BACK, -0.12, -0.42, -76.0)
    bed = against(cradle().put(turning(UP, 17.0), (-0.20, 1.5, -0.63)), DOWN, case)
    return group("furniture_1", [
        Lump(lump("wardrobe", (-0.13, -0.47), 14.0, (1.66, 0.92), (1.66, 0.92), 0.44), "Boarding", [case, bed]),
        Lump(lump("table", (1.52, -0.85), -28.0, (1.44, 0.30), (1.44, 0.22), 0.74), "Boarding", [lying(table(), BACK, 1.45, -0.72, -28.0)]),
        Lump(lump("chest", (-1.62, 0.0), 32.0, (1.0, 0.50), (1.06, 0.54), 0.55), "Boarding", [standing(chest(), -1.62, 0.0, 32.0, (0.0, 1.5))]),
        Lump(lump("bundle", (-0.92, 0.75), 0.0, (0.50, 0.50), (0.42, 0.42), 0.36), "Straw", [standing(bundle(), -0.92, 0.75, 20.0)]),
        Lump(lump("bentwood", (0.35, 0.92), 28.0, (0.34, 0.34), (0.30, 0.30), 0.44), "Boarding", [standing(bent_chair(), 0.35, 0.92, 28.0, (0.0, -2.0))]),
        Lump(lump("chair", (1.42, 0.62), 0.0, (0.40, 0.40), (0.30, 0.30), 0.34), "Boarding", [lying(plank_chair(lost=1), BACK, 1.42, 0.62, 65.0)]),
    ])  # fmt: skip


def the_wagon_was_full():
    """The table turned legs up, as one packs small things between its legs; the bed taken apart, one end
    against the table, its side boards where they slid."""
    top = lying(table(), UP, 0.10, -0.15, 8.0)
    sack = against(bundle("small bundle", 0.25, 0.42).put(turning(UP, 0.0), (-0.12, 1.5, -0.13)), DOWN, top)
    head = standing(bed_end("bed head", 0.92, 1.08), 0.22, -1.6, 8.0, (16.0, 0.0))
    head = against(head, OVER, top)
    foot = lying(bed_end("bed foot", 0.70, 0.80, 5), BACK, 0.42, 0.98, 20.0)
    at = weight_point(head.near)
    loose = propped(side_board("bed side"), 1.10, -0.55, -17.0, head)
    return group("furniture_2", [
        Lump(lump("table", (0.10, -0.105), 8.0, (1.40, 0.61), (1.30, 0.51), 0.30), "Boarding", [top, sack]),
        Lump(lump("bed head", (at[0] + 0.014, at[2] - 0.021), 8.0, (0.94, 0.32), (0.94, 0.12), 0.85, shift=(0.0, 0.1)), "Boarding", [head, loose]),
        Lump(lump("chest", (-1.42, 0.30), 40.0, (1.0, 0.50), (1.06, 0.54), 0.55), "Boarding", [standing(chest(), -1.42, 0.30, 40.0)]),
        Lump(lump("bentwood", (1.62, 0.55), 0.0, (0.40, 0.36), (0.30, 0.30), 0.30), "Boarding", [lying(bent_chair(), ALONG, 1.62, 0.55, 40.0)]),
        Lump(lump("chair", (-0.62, 1.05), 0.0, (0.34, 0.34), (0.30, 0.30), 0.44), "Boarding", [standing(plank_chair(), -0.62, 1.05, -25.0, (0.0, 1.5))]),
        Lump(lump("bed foot", (0.45, 0.95), 20.0, (0.94, 0.60), (0.94, 0.60), 0.06), "Boarding", [foot]),
    ])  # fmt: skip


def left_standing():
    """The table on its legs with a chair turned over on it, as one clears a floor; a bed's head against
    its end; the rest was dropped beside it, the cradle on its side in the mud."""
    board_ = standing(table(), -0.15, -0.45, -30.0, (0.0, 0.8))
    end, side = by(turning(UP, -30.0), ALONG), by(turning(UP, -30.0), OVER)
    # Its seat on the table's far edge, its back hanging down behind.
    place = add(add((-0.15, 2.5, -0.45), end, -0.28), side, -0.265)
    chair = against(plank_chair().put(then(turning(OVER, 180.0), turning(UP, -34.0)), place), DOWN, board_)
    head = standing(
        bed_end("bed head", 0.92, 1.08), *add((-0.15, 0.0, -0.45), end, 1.7)[::2], 60.0, (-15.0, 0.0)
    )
    head = against(head, tuple(-p for p in end), board_)
    at = weight_point(head.near)
    return group("furniture_3", [
        Lump(lump("table", (-0.15, -0.45), -30.0, (1.20, 0.42), (1.20, 0.42), TABLE_HIGH - 0.03), "Boarding", [board_, chair]),
        Lump(lump("bed head", (at[0] + 0.033, at[2] + 0.02), 60.0, (0.94, 0.32), (0.94, 0.12), 0.85, shift=(0.0, -0.1)), "Boarding", [head]),
        Lump(lump("chest", (-1.62, 0.10), 145.0, (1.0, 0.50), (1.06, 0.54), 0.55), "Boarding", [standing(chest(drape=False), -1.62, 0.10, 145.0, (0.0, -2.0))]),
        Lump(lump("cradle", (0.18, 1.02), 12.0, (0.80, 0.42), (0.70, 0.30), 0.40), "Boarding", [lying(cradle(), OVER, 0.18, 1.02, 12.0)]),
        Lump(lump("bundle", (-0.74, 0.78), 0.0, (0.50, 0.50), (0.42, 0.42), 0.36), "Straw", [standing(bundle(), -0.74, 0.78, 80.0)]),
        Lump(lump("bentwood", (1.70, 0.72), 0.0, (0.40, 0.36), (0.30, 0.30), 0.30), "Boarding", [lying(bent_chair(), OVER, 1.70, 0.72, -40.0)]),
    ])  # fmt: skip


def before_the_door():
    """The table, chairs and bench of a yard, the house wall on the -z side."""
    top = standing(table(), 0.0, 0.0, 3.0, (0.0, 0.8))
    dish = against(bowl().put(STRAIGHT, (0.31, 1.5, 0.12)), DOWN, top)
    return group("yard_table_1", [
        Lump(lump("table", (0.0, 0.0), 3.0, (1.20, 0.42), (1.20, 0.42), TABLE_HIGH - 0.03), "Boarding", [top, dish]),
        Lump(lump("bench", (-0.05, -0.68), -2.0, (1.30, 0.22), (1.30, 0.22), 0.42), "Boarding", [standing(bench(), -0.05, -0.68, -2.0)]),
        Lump(lump("chair", (-0.35, 0.78), 0.0, (0.34, 0.34), (0.30, 0.30), 0.44), "Boarding", [standing(plank_chair(), -0.35, 0.78, 155.0)]),
        Lump(lump("chair 2", (1.20, 0.35), 0.0, (0.34, 0.34), (0.30, 0.30), 0.44), "Boarding", [standing(coat(plank_chair("chair 2", lost=2)), 1.20, 0.35, -50.0, (1.0, 0.0))]),
    ])  # fmt: skip


def groups():
    return [waiting_for_the_wagon(), the_wagon_was_full(), left_standing(), before_the_door()]


if __name__ == "__main__":
    sys.exit(drawn.main(groups(), SCRIPT))
