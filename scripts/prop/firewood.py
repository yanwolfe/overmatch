#!/usr/bin/env python3
"""The firewood of a yard: `firewood_1`, what is left of last year's stack, taken down from its right end,
its two boards still on it against the rain; and beside it the heap that was being split when they left,
with the chopping block and the last round half split on it.

    python3 scripts/prop/firewood.py [--check]

writes the solids and what is drawn of them (`drawn.py`). Every thrown log is laid where
it can lie: it rests on the highest two things under it. Of all logs only the faces an eye can reach are
kept. Front is +z, where the chopper stood.
"""

import math
import random
import sys
from pathlib import Path
from typing import NamedTuple

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Patch, Prop, Solid, Surface, add, cross, dot, unit  # noqa: E402
import steady  # noqa: E402


class Face(NamedTuple):
    #: The picture it wears.
    surface: str
    corners: list
    #: One for each corner.
    normals: list
    #: Place in the picture, for each corner: metres across the grain, and down along it.
    places: list


def flat_normal(corners):
    """The normal of a face, flat or a little warped (Newell)."""
    total = (0.0, 0.0, 0.0)
    for a, b in zip(corners, [*corners[1:], corners[0]]):
        total = add(total, cross(a, b))
    return unit(total)


def flat(surface, corners, grain):
    """One flat face, its picture running along `grain`."""
    normal = flat_normal(corners)
    down = add(grain, normal, -dot(grain, normal))
    down = unit(down) if dot(down, down) > 1e-9 else unit(cross(normal, (0.31, 0.2, 0.93)))
    across = cross(down, normal)
    places = [(dot(at, across), -dot(at, down)) for at in corners]
    return Face(surface, corners, [normal] * len(corners), places)


def loft(rings, sides, ends=(None, None), smooth=(), closed=True):
    """The skin through `rings`, outlines of as many corners each, counter-clockwise seen from the last
    ring back toward the first. `sides` names the surface of each side, from its corner to the next, or
    None where nothing is drawn; `ends` those of the first and the last ring. The corners in `smooth`
    are round: light runs on over them. Along the rings light always runs on."""
    count, last = len(rings[0]), len(rings) - 1

    def side_normal(i, k):
        a, b = max(i - 1, 0), min(i + 1, last)
        n = (k + 1) % count
        along = add(add(rings[b][k], rings[b][n]), add(rings[a][k], rings[a][n]), -1)
        return unit(cross(add(rings[i][n], rings[i][k], -1), along))

    def at_corner(i, k, corner):
        if corner % count not in smooth:
            return side_normal(i, k)
        other = (corner - 1) % count if corner % count == k else corner % count
        return unit(add(side_normal(i, k), side_normal(i, other)))

    faces = []
    downs = [0.0]
    for a, b in zip(rings, rings[1:]):
        downs.append(downs[-1] - steady.dist(middle(a), middle(b)))
    across = [0.0]
    for k in range(count):
        across.append(across[-1] + steady.dist(rings[0][k], rings[0][(k + 1) % count]))
    for i in range(last):
        for k in range(count if closed else count - 1):
            if sides[k] is None:
                continue
            n = (k + 1) % count
            corners = [rings[i][k], rings[i][n], rings[i + 1][n], rings[i + 1][k]]
            normals = [
                at_corner(i, k, k),
                at_corner(i, k, k + 1),
                at_corner(i + 1, k, k + 1),
                at_corner(i + 1, k, k),
            ]
            places = [
                (across[k], downs[i]),
                (across[k + 1], downs[i]),
                (across[k + 1], downs[i + 1]),
                (across[k], downs[i + 1]),
            ]
            faces.append(Face(sides[k], corners, normals, places))
    if ends[0]:
        faces.append(flat(ends[0], list(reversed(rings[0])), (0.0, 1.0, 0.0)))
    if ends[1]:
        faces.append(flat(ends[1], list(rings[-1]), (0.0, 1.0, 0.0)))
    return faces


def middle(points):
    return tuple(sum(p[i] for p in points) / len(points) for i in range(3))


def ring(centre, right, up, outline):
    """The outline's points `(across, high)`, set at `centre` in the plane of `right` and `up`."""
    return [add(add(centre, right, a), up, b) for a, b in outline]


def triangles(face):
    """Its corners' numbers, as a fan; a warped four is split along its shorter way across."""
    c = face.corners
    if len(c) == 4 and steady.dist(c[1], c[3]) < steady.dist(c[0], c[2]):
        return [(1, 2, 3), (1, 3, 0)]
    return [(0, k, k + 1) for k in range(1, len(c) - 1)]


def count(faces):
    return sum(len(face.corners) - 2 for face in faces)


def patches(faces, name, held, thickness_m):
    """The faces as patches that go whole with the solid round `held`: one for each surface, called
    `<name> <surface>`."""
    by_surface = {}
    for face in faces:
        by_surface.setdefault(face.surface, []).append(face)
    out = []
    for surface, own in by_surface.items():
        corners, tris = [], []
        for face in own:
            tris += [tuple(len(corners) + k for k in tri) for tri in triangles(face)]
            corners += list(zip(face.corners, face.normals, face.places))
        out.append(drawn.backed(Patch(f"{name} {surface}", held, corners, tris, thickness_m, surface)))
    return out


# ---- What can be seen ----


def eyes(count_, lowest):
    """Directions toward an eye anywhere round and above, no lower than `lowest` as a sine."""
    out = []
    for k in range(count_):
        y = lowest + (1 - lowest) * (k + 0.5) / count_
        turn = k * math.pi * (3 - math.sqrt(5))
        out.append((math.sqrt(1 - y * y) * steady.cos(turn), y, math.sqrt(1 - y * y) * steady.sin(turn)))
    return out


def seen(bodies, looks=eyes(40, 0.02)):
    """What each body's faces show: `(share, face)` for each, the share of all looks at it that arrive. A
    look goes from a point of the face toward an eye the face is turned to, and any body can stand in its
    way."""
    skins = []
    for faces in bodies:
        points = [p for face in faces for p in face.corners]
        centre = middle(points)
        reach = max(steady.dist(centre, p) for p in points)
        tris = [[face.corners[k] for k in tri] for face in faces for tri in triangles(face)]
        skins.append((centre, reach, tris))
    out = []
    for faces in bodies:
        own = []
        for face in faces:
            normal = flat_normal(face.corners)
            ways = [d for d in looks if dot(d, normal) > 0.08]
            centre = middle(face.corners)
            points = [add(centre, add(p, centre, -1), 0.7) for p in face.corners] + [centre]
            points = [add(p, normal, 0.004) for p in points]
            clear = sum(not any(hides(skin, p, d) for skin in skins) for p in points for d in ways)
            own.append((clear / (len(points) * len(looks) / 2), face))
        out.append(own)
    return out


def whole(bodies, worth_m2, least):
    """Of bodies `seen`, those that show `worth_m2` or more for each triangle, the most first: each with
    every face that shows more than `least`, or not at all, so that no end hangs in the air without its
    log."""
    shown = [[(share, face) for share, face in own if share > least] for own in bodies]
    worth = [
        sum(share * flat_area(face) for share, face in own) / max(1, count([face for _, face in own]))
        for own in shown
    ]
    kept = [i for i in sorted(range(len(bodies)), key=lambda i: -worth[i]) if worth[i] >= worth_m2]
    return [face for i in kept for _, face in shown[i]]


def flat_area(face):
    total = (0.0, 0.0, 0.0)
    for a, b in zip(face.corners, [*face.corners[1:], face.corners[0]]):
        total = add(total, cross(a, b))
    return math.sqrt(dot(total, total)) / 2


def hides(skin, eye, way):
    centre, reach, tris = skin
    to = add(centre, eye, -1)
    along = dot(to, way)
    if along < -reach or dot(to, to) - along * along > reach * reach:
        return False
    return any(crosses(tri, eye, way) for tri in tris)


def crosses(tri, eye, way):
    """Whether the ray from `eye` along `way` goes through the triangle (Moeller and Trumbore)."""
    a, b, c = tri
    ab, ac = add(b, a, -1), add(c, a, -1)
    p = cross(way, ac)
    size = dot(ab, p)
    if abs(size) < 1e-12:
        return False
    to = add(eye, a, -1)
    u = dot(to, p) / size
    if u < 0 or u > 1:
        return False
    q = cross(to, ab)
    v = dot(way, q) / size
    return v >= 0 and u + v <= 1 and dot(ac, q) / size > 1e-6


# ---- Laying things ----


def rest(heights):
    """Where a stiff thing comes to rest on what lies under it: `heights` are `(place, height)` from one
    end of it to the other, 0 its middle. Gives its height at the middle and its slope: it lies on the
    highest two either side of the middle, as a plank over stones."""
    hull = []
    for x, y in sorted(heights):
        while len(hull) > 1:
            (x0, y0), (x1, y1) = hull[-2:]
            if (y1 - y0) * (x - x0) > (y - y0) * (x1 - x0):
                break
            hull.pop()
        hull.append((x, y))
    for (x0, y0), (x1, y1) in zip(hull, hull[1:]):
        if x0 <= 0 <= x1:
            slope = (y1 - y0) / (x1 - x0)
            return y0 - slope * x0, slope
    raise ValueError("nothing lies under its middle")


def tapered(name, foot, y, share, about, length_m, grain):
    """A lump between the level outline `foot`, counter-clockwise seen from above, at the first height of
    `y`, and the same outline drawn in or out to `share` of its size about the point `about` at the
    second. Its sides are plane, whatever the outline."""
    count_ = len(foot)
    low = [(x, y[0], z) for x, z in foot]
    high = [(about[0] + (x - about[0]) * share, y[1], about[1] + (z - about[1]) * share) for x, z in foot]
    around = range(count_)
    faces = [list(reversed(around)), [count_ + k for k in around]]
    faces += [[k, (k + 1) % count_, count_ + (k + 1) % count_, count_ + k] for k in around]
    return Solid(name, unit(grain), [*low, *high], faces, length_m, "Cordwood")


UP = (0.0, 1.0, 0.0)

# A log is sawn to the stove's length, by eye, and split through its heart, m.
LENGTH_M, SIDE_M = (0.34, 0.43), (0.15, 0.21)
# The stack: its left end and its middle's depth; its rows, foot first, each as high as its thickest log;
# and how many logs or pairs of them each row still has.
STACK_LEFT_M, STACK_Z_M = -1.45, -0.3
STACK_ROWS_M, STACK_LOGS = (0.19, 0.18, 0.165, 0.18, 0.16), (5, 4, 4, 3, 3)
# The heap: its middle, its half width and depth, and how high the throws have piled it.
HEAP_M, HEAP_WIDE_M, HEAP_HIGH_M = (0.42, -0.28), (1.0, 0.82), 0.72
# A thrown log slides off anything steeper, as a slope.
SLIDES = 0.7
# The chopping block: an old trunk's butt, wider at its foot.
BLOCK_M, BLOCK_THICK_M, BLOCK_HIGH_M = (1.02, 0.55), (0.56, 0.47), 0.43
# Which throw of the dice: picked by eye among those that let least of the dark body show.
THROW = 9
# How deep what lies on the ground has sunk in the mud.
SUNK_M = 0.06
# How thick a lump's logs lie, m: all that the eye misses where one shape leaves out what the other draws.
THICK_M = 0.2
# What of the logs is drawn: faces that more than this share of all looks at them reach; and of the heap the
# logs that show this much for each triangle, m2, with faces half as well seen, as they lie more open.
# Resolution, for what a triangle costs: it shows a pixel halfway to where the far shape takes over. There
# THICK_M is one pixel (260 m off, on 1080 lines through 45 degrees, DERIVED), so halfway a pixel is half that.
LEAST, HEAP_WORTH_M2 = 0.2, steady.pow(THICK_M / 2, 2)

SCRIPT = "scripts/prop/firewood.py"
LUMP_WHY = "a lump of split logs is one piece: it is crushed to loose logs, never cut"
WET = "split wood at the ground: wet, with mud splashed on it"
LOOK = {
    "split": Surface(
        "grey_planks",
        ((0.78, 0.66, 0.50), "Taste", WET),
        ((1.0, 0.88, 0.70), "Taste", "wood split this winter"),
    ),
    "old split": Surface(
        "grey_planks",
        ((0.62, 0.56, 0.49), "Taste", WET),
        ((0.92, 0.86, 0.77), "Taste", "wood split last year"),
    ),
    "grey wood": Surface(
        "grey_planks",
        ((0.62, 0.56, 0.49), "Taste", WET),
        ((1.0, 1.0, 1.0), "Taste", "old boards, as their pack is"),
    ),
    "end": Surface(
        "log_ends", ((0.72, 0.64, 0.54), "Taste", WET), ((1.0, 0.95, 0.86), "Taste", "ends sawn this winter")
    ),
    "old end": Surface(
        "log_ends",
        ((0.52, 0.48, 0.43), "Taste", WET),
        ((0.72, 0.68, 0.62), "Taste", "ends that greyed for a year"),
    ),
    "bark": Surface(
        "log_bark", ((0.62, 0.56, 0.50), "Taste", WET), ((1.0, 1.0, 1.0), "Taste", "bark, as its layer is")
    ),
}


class Ground:
    """How high things lie, over a grid."""

    CELL = 0.04

    def __init__(self):
        self.high = {}

    def at(self, x, z):
        return self.high.get((round(x / self.CELL), round(z / self.CELL)), 0.0)

    def raise_(self, x, z, y):
        cell = (round(x / self.CELL), round(z / self.CELL))
        self.high[cell] = max(self.high.get(cell, 0.0), y)


def outline(kind, size, rng):
    """A split log's end: its corners `(across, high)`, counter-clockwise, and the surface of each side."""
    if kind == "quarter":
        lean = rng.uniform(0.82, 1.12)
        points = [(0, 0), (size, 0), (0.74 * size, 0.7 * size * lean), (0, size * lean)]
        return points, ["split", "bark", "bark", "split"]
    if kind == "wedge":
        lean = rng.uniform(0.75, 1.0)
        return [(0, 0), (size, 0), (0.12 * size, size * lean)], ["split", "bark", "split"]
    r = 0.62 * size
    return [(-r, 0), (r, 0), (0.62 * r, 0.8 * r), (-0.66 * r, 0.76 * r)], ["split", "bark", "bark", "bark"]


def set_down(points, side):
    """The outline turned so that it lies on its `side`-th side, across its middle."""
    a, b = points[side], points[(side + 1) % len(points)]
    turn = -steady.atan2(b[1] - a[1], b[0] - a[0])
    points = [
        (x * steady.cos(turn) - y * steady.sin(turn), x * steady.sin(turn) + y * steady.cos(turn)) for x, y in points
    ]
    low = min(y for _, y in points)
    mid = (min(x for x, _ in points) + max(x for x, _ in points)) / 2
    return [(x - mid, y - low) for x, y in points]


def top_at(points, x):
    """How high the outline is there."""
    best = 0.0
    for (x0, y0), (x1, y1) in zip(points, [*points[1:], points[0]]):
        if min(x0, x1) <= x <= max(x0, x1) and abs(x1 - x0) > 1e-9:
            best = max(best, y0 + (y1 - y0) * (x - x0) / (x1 - x0))
    return best


def lie(ground, x, z, turn, points, length):
    """How a log of that end comes to lie there: its middle and its ways, or None where it would slide."""
    along = (steady.cos(turn), 0.0, -steady.sin(turn))
    right = cross(UP, along)
    wide = min(a for a, _ in points), max(a for a, _ in points)
    steps = [length * (k / 10 - 0.5) for k in range(11)]
    asides = [wide[0] + (wide[1] - wide[0]) * (k + 0.5) / 5 for k in range(5)]
    under = {
        (s, a): ground.at(x + along[0] * s + right[0] * a, z + along[2] * s + right[2] * a)
        for s in steps
        for a in asides
    }
    y, slope = rest([(s, max(under[s, a] for a in asides)) for s in steps])
    more, roll = rest([(a, max(under[s, a] - y - slope * s for s in steps)) for a in asides])
    if abs(slope) > SLIDES or abs(roll) > SLIDES:
        return None
    along = unit(add(along, UP, slope))
    right = add(right, UP, roll)
    right = unit(add(right, along, -drawn.dot(right, along)))
    return (x, y + more - SUNK_M, z), along, right, cross(along, right)


def log(ground, place, points, sides, length, rng, old=""):
    """A split log lying at `place`, its ends sawn by hand; the ground is raised by it."""
    at, along, right, up = place
    rings = []
    for end in (-0.5, 0.5):
        twist, size = rng.uniform(-0.07, 0.07), rng.uniform(0.88, 1.06)
        askew = rng.uniform(-0.18, 0.18), rng.uniform(-0.15, 0.15)
        cos, sin = size * steady.cos(twist), size * steady.sin(twist)
        cut = [(a * cos - b * sin, a * sin + b * cos) for a, b in points]
        corners = ring(add(at, along, end * length), right, up, cut)
        rings.append([add(c, along, askew[0] * a + askew[1] * b) for c, (a, b) in zip(corners, cut)])
    low, high = min(a for a, _ in points), max(a for a, _ in points)
    for i in range(25):
        for k in range(9):
            a = low + (high - low) * k / 8
            top = add(add(add(at, along, length * (i / 24 - 0.5)), right, a), up, top_at(points, a) - 0.01)
            ground.raise_(top[0], top[2], top[1])
    names = [old + side if side == "split" else side for side in sides]
    return loft(rings, names, (old + "end", old + "end"))


def stack(ground, rng):
    """Last year's wood, its ends to the front: each place in a row holds one thick log, or two wedges with
    their hearts turned opposite ways, as a stacker fits them. The rows sag to the left, on the stake."""
    logs = []
    y = -SUNK_M
    for row, (high, count) in enumerate(zip(STACK_ROWS_M, STACK_LOGS)):
        x = STACK_LEFT_M - 0.012 * row + rng.uniform(0.0, 0.03)
        for k in range(count):
            wide = rng.uniform(0.17, 0.25)
            low, top = y + rng.uniform(-0.012, 0.012), y + high * rng.uniform(0.88, 1.06)
            tilt = rng.uniform(-0.035, 0.035)
            a, b = (x, low), (x + wide, low + tilt / 2)
            d, c = (x + tilt, top - tilt / 2), (x + wide + tilt, top + tilt / 2)
            if k == count - 1:
                # The last of a row lies alone: a half, bark up, as nothing would hold a wedge.
                c, d = (x + 0.78 * wide, low + 0.8 * high), (x + 0.2 * wide, low + 0.86 * high)
                ends = [([a, b, c, d], ["split", "bark", "bark", "bark"])]
            elif rng.random() < 0.35:
                ends = [([a, b, d], ["split", "bark", "split"]), ([b, c, d], ["split", "split", "bark"])]
            elif rng.random() < 0.55:
                ends = [([a, b, c], ["bark", "split", "split"]), ([a, c, d], ["split", "bark", "split"])]
            else:
                # A thick quarter, its bark turned up.
                ends = [([a, b, (c[0], c[1] - 0.05), d], ["split", "split", "bark", "split"])]
            logs += [stacked(points, sides, rng) for points, sides in ends]
            for i in range(14):
                for j in range(6):
                    ground.raise_(x + wide * j / 5, STACK_Z_M + 0.4 * (i / 13 - 0.5), top)
            x += wide + rng.uniform(0.0, 0.012)
        y += high
    return logs


def stacked(points, sides, rng):
    """One log of the stack, a finger's breadth from its neighbours."""
    mid = sum(x for x, _ in points) / len(points), sum(y for _, y in points) / len(points)
    points = [(mid[0] + 0.93 * (x - mid[0]), mid[1] + 0.94 * (y - mid[1])) for x, y in points]
    shift, length = rng.uniform(-0.03, 0.03), rng.uniform(*LENGTH_M)
    rings = []
    for end in (-0.5, 0.5):
        lean = rng.uniform(-0.2, 0.2), rng.uniform(-0.15, 0.15)
        z = STACK_Z_M + shift + end * length
        rings.append([(x, y, z + lean[0] * (x - mid[0]) + lean[1] * (y - mid[1])) for x, y in points])
    names = ["old split" if side == "split" else side for side in sides]
    return loft(rings, names, ("old end", "old end"))


def boards():
    """Two old boards laid on the stack against the rain, falling to the back; the upper one has slipped."""
    out = []
    y = sum(STACK_ROWS_M) - SUNK_M
    for at, turn, slope, half, wide, thick in (
        ((-0.98, y + 0.015, -0.17), 0.05, 0.05, 0.62, 0.25, 0.028),
        ((-0.86, y + 0.045, -0.36), -0.09, -0.02, 0.55, 0.22, 0.025),
    ):
        along = unit((steady.cos(turn), slope, -steady.sin(turn)))
        right = unit(add(cross(UP, along), UP, 0.12))
        up = cross(along, right)
        section = [(-wide / 2, 0), (wide / 2, 0), (wide / 2, thick), (-wide / 2, thick)]
        # It has sagged and warped.
        rings = [
            ring(
                add(add(at, along, s * half), up, -0.02 * s * s), right, up, [(a * w, b) for a, b in section]
            )
            for s, w in ((-1.0, 1.0), (1.0, 0.92))
        ]
        out.append(loft(rings, ["grey wood"] * 4, ("grey wood", "grey wood")))
    return out


def heap(ground, rng):
    """What was split since: each throw comes down where the heap is lowest under the shape it piles up to."""
    logs = []

    def lacks(x, z):
        # The chopper kicks what falls about the block back to the heap.
        if steady.dist((x, z), BLOCK_M) < 0.46:
            return -1.0
        away = steady.hypot((x - HEAP_M[0]) / HEAP_WIDE_M[0], (z - HEAP_M[1]) / HEAP_WIDE_M[1])
        return HEAP_HIGH_M * (1 - away) - ground.at(x, z)

    for _ in range(400):
        spots = [
            (HEAP_M[0] + HEAP_WIDE_M[0] * rng.uniform(-1, 1), HEAP_M[1] + HEAP_WIDE_M[1] * rng.uniform(-1, 1))
            for _ in range(14)
        ]
        x, z = max(spots, key=lambda spot: lacks(*spot))
        if lacks(x, z) < 0.05:
            break
        points, sides = outline(
            rng.choice(("wedge", "wedge", "wedge", "wedge", "quarter", "half")), rng.uniform(*SIDE_M), rng
        )
        points = set_down(points, rng.randrange(len(points)))
        length, turn = rng.uniform(*LENGTH_M), rng.uniform(0, 2 * math.pi)
        place = lie(ground, x, z, turn, points, length)
        if place:
            logs.append(log(ground, place, points, sides, length, rng))
    return logs


def block():
    """The chopping block, its top sawn a little aslant."""
    x, z = BLOCK_M
    wide = (1.0, 0.93, 1.05, 0.97, 0.9, 1.04, 1.0)
    rings = []
    for y, thick in ((-SUNK_M, BLOCK_THICK_M[0]), (BLOCK_HIGH_M, BLOCK_THICK_M[1])):
        points = []
        for k, w in enumerate(wide):
            a, b = (thick / 2 * f(math.pi * (2 * k + 0.6) / 7) for f in (steady.cos, steady.sin))
            points.append((x + a * w, y + (0.12 * a - 0.08 * b if y > 0 else 0.0), z - b * w))
        rings.append(points)
    return loft(rings, ["bark"] * 7, (None, "old end"), smooth=range(7))


def on_the_block(rng):
    """The last round, split once: one half still stands there, its split face to the front."""
    points, sides = outline("half", 0.21, rng)
    at = (BLOCK_M[0] - 0.05, BLOCK_HIGH_M - 0.01, BLOCK_M[1] - 0.04)
    right, up = unit((0.95, 0.0, 0.32)), unit((0.32, 0.0, -0.95))
    foot = ring(at, right, up, points)
    head = [add(p, (0.02, 0.38 + 0.2 * (p[2] - at[2]) + 0.1 * (p[0] - at[0]), -0.02)) for p in foot]
    return loft([foot, head], sides, (None, "end"))


def round_():
    """A round not split yet, rolled against the block."""
    turn, thick, length = 2.35, 0.25, 0.44
    along = (steady.cos(turn), 0.0, -steady.sin(turn))
    right = cross(UP, along)
    at = (BLOCK_M[0] - 0.62, thick / 2 - SUNK_M, BLOCK_M[1] + 0.22)
    rings = []
    for s, size in ((-0.5, 1.05), (0.5, 0.95)):
        turns = [math.pi * (k + 0.2) / 3 for k in range(6)]
        points = [(size * thick / 2 * steady.cos(t), size * thick / 2 * steady.sin(t)) for t in turns]
        rings.append(ring(add(at, along, s * length), right, UP, points))
    return loft(rings, ["bark"] * 6, ("end", "end"), smooth=range(6))


def chips(rng):
    """The largest chips round the block, trodden into the mud."""
    out = []
    for k in range(7):
        turn, away = 2.4 * k + rng.uniform(-0.4, 0.4), 0.34 + 0.06 * k
        x, z = BLOCK_M[0] - 0.12 + away * steady.cos(turn), BLOCK_M[1] + 0.12 + 0.6 * away * steady.sin(turn)
        size, lies = rng.uniform(0.09, 0.16), rng.uniform(0, math.pi)
        corners = [
            (
                x + size * w * steady.cos(lies + a),
                0.012 + rng.uniform(0, 0.02),
                z - size * w * steady.sin(lies + a),
            )
            for a, w in ((0.0, 0.7), (2.6, 0.6), (3.7, 0.55))
        ]
        out.append([flat("split", corners, (steady.cos(lies), 0.0, -steady.sin(lies)))])
    return out


def stake():
    """The stake that holds the stack's free end, pushed out by it."""
    foot, head = (-1.5, -0.1, -0.24), (-1.6, 1.12, -0.27)
    rings = [
        ring(at, (1.0, 0.0, 0.0), (0.0, 0.0, -1.0), [(-r, -r), (1.2 * r, -0.4 * r), (-0.2 * r, 1.3 * r)])
        for at, r in ((foot, 0.036), (head, 0.028))
    ]
    return loft(rings, ["bark"] * 3, (None, "old end"), smooth=range(3))


# What the logs hide: a dark body a hand's breadth under them, so that no gap shows the ground behind.
# Outlines (x, z), counter-clockwise from above, and their heights.
HEAP_BODY = (
    ([(-0.15, -0.1), (0.42, 0.02), (0.92, -0.12), (0.92, -0.45), (0.42, -0.62), (-0.15, -0.45)], -SUNK_M),
    ([(0.2, -0.22), (0.42, -0.15), (0.65, -0.22), (0.65, -0.36), (0.42, -0.42), (0.2, -0.36)], 0.38),
)


def heap_body():
    rings = [[(x, y, z) for x, z in points] for points, y in HEAP_BODY]
    return loft(rings, ["bark"] * 6, (None, "bark"))


def stack_body(hidden=0.07, ends="bark", side=None):
    """The stack in steps with its rows, so far inside its logs, which hide its foot and its left side."""
    right = [STACK_LEFT_M + 0.22 * count - 0.7 * hidden for count in STACK_LOGS]
    tops = [sum(STACK_ROWS_M[: k + 1]) - hidden for k in range(len(STACK_ROWS_M))]
    left = STACK_LEFT_M + 0.9 * hidden
    front = [
        (left, -SUNK_M),
        (right[0], -SUNK_M),
        (right[1], tops[1]),
        (right[3], tops[3]),
        (right[4], tops[4]),
        (left, tops[4]),
    ]
    rings = [[(x, y, STACK_Z_M + z) for x, y in front] for z in (hidden - 0.2, 0.2 - hidden)]
    return loft(rings, [None, *["bark"] * 4, side], (ends, ends))


STACK_FOOT = [(-1.5, -0.08), (-0.36, -0.08), (-0.36, -0.52), (-1.5, -0.52)]
HEAP_FOOT = [(-0.34, 0.1), (0.5, 0.75), (1.22, 0.78), (1.35, 0.4), (1.3, -0.65), (0.5, -1.0), (-0.34, -0.75)]


def lumps():
    return [
        tapered("stack", STACK_FOOT, (-SUNK_M, 0.88), 0.78, (-1.5, -0.3), 3.0, (0.0, 0.0, 1.0)),
        tapered("heap", HEAP_FOOT, (-SUNK_M, 0.6), 0.4, (0.45, -0.25), 3.0, (1.0, 0.0, 0.0)),
    ]


def far_shape():
    """Each lump's: the stack in its steps, its ends pale, under its boards; the heap as a mound of large
    faces, some split and some bark; the block."""
    steps = stack_body(0.03, "old split", "bark")
    top = sum(STACK_ROWS_M) - SUNK_M
    cover = [
        [(x, top + y, -0.02), (x, top + y, -0.5), (x, top + y + 0.05, -0.5), (x, top + y + 0.05, -0.02)]
        for x, y in ((-1.58, -0.01), (-0.33, 0.02))
    ]
    stick = [(-1.54, -SUNK_M, -0.24), (-1.47, -SUNK_M, -0.24), (-1.57, 1.12, -0.27), (-1.63, 1.12, -0.27)]
    of_stack = [
        *steps,
        *loft(cover, [None, "grey wood", "grey wood", "grey wood"], (None, "grey wood")),
        flat("bark", stick, UP),
    ]

    turns = [2 * math.pi * k / 7 for k in range(7)]
    foot = [(HEAP_M[0] + 0.88 * steady.cos(t), -SUNK_M, HEAP_M[1] - 0.62 * steady.sin(t)) for t in turns]
    shoulder = [
        (
            HEAP_M[0] + 0.42 * steady.cos(t + 0.3),
            0.45 + 0.1 * steady.sin(5 * t),
            HEAP_M[1] - 0.32 * steady.sin(t + 0.3),
        )
        for t in turns
    ]
    peak = (HEAP_M[0] + 0.05, HEAP_HIGH_M + 0.02, HEAP_M[1])
    worn = ("split", "bark", "end", "split", "bark", "split", "bark")
    of_heap = []
    for k in range(7):
        n = (k + 1) % 7
        of_heap.append(flat(worn[k], [foot[k], foot[n], shoulder[n], shoulder[k]], UP))
        of_heap.append(flat(worn[(k + 3) % 7], [shoulder[k], shoulder[n], peak], UP))
    x, z = BLOCK_M
    rings = [
        [
            (x + r * steady.cos(t), y, z - r * steady.sin(t))
            for t in (0.4, 0.4 + math.pi * 2 / 3, 0.4 + math.pi * 4 / 3)
        ]
        for y, r in ((-SUNK_M, 0.31), (BLOCK_HIGH_M, 0.27))
    ]
    of_heap += loft(rings, ["bark"] * 3, (None, "old end"), smooth=range(3))
    half = [
        (x - 0.17, BLOCK_HIGH_M, z),
        (x + 0.07, BLOCK_HIGH_M, z - 0.06),
        (x + 0.08, 0.8, z - 0.06),
        (x - 0.16, 0.8, z),
    ]
    of_heap.append(flat("split", half, UP))
    return of_stack, of_heap


def firewood():
    rng, ground = random.Random(THROW), Ground()
    of_stack = [stack_body(), *stack(ground, rng), stake(), *boards()]
    of_heap = [heap_body(), block(), on_the_block(rng), round_(), *chips(rng), *heap(ground, rng)]
    shown = seen([*of_stack, *of_heap])
    shows, thrown = [[pair for pair in own if pair[0] > LEAST] for own in shown], 11
    first = len(of_stack)
    kept = (
        [face for own in shows[1:first] for _, face in own],
        [face for own in shows[first + 1 : first + thrown] for _, face in own]
        + whole(shown[first + thrown :], HEAP_WORTH_M2, LEAST / 2),
    )
    solids = lumps()
    near, far = [], []
    for solid, body, own, seen_far in zip(solids, (of_stack[0], of_heap[0]), kept, far_shape()):
        _, centre = solid.volume_and_centre()
        near += patches([*body, *own], solid.name, centre, THICK_M)
        far += patches(seen_far, solid.name, None, THICK_M)
    return Prop("firewood_1", -SUNK_M, "resting", solids, [], LUMP_WHY, LOOK, near, far)


if __name__ == "__main__":
    sys.exit(drawn.main([firewood()], SCRIPT))
