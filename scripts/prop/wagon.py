#!/usr/bin/env python3
"""The farm wagon of a Galician yard, and what became of three of them: `wagon_1` stands as it was
unhitched; `wagon_2` has its pole on the ground and one side gone; `covered_wagon_1` has hoops and canvas
over its box: somebody was leaving.

    python3 scripts/prop/wagon.py [--check]

writes their solids and what is drawn of them (`drawn.py`).

The wagon stands along z, its pole toward -z, its right side toward +x. What carries what, from the ground
up: wheels, axles, a bolster on each axle, on the bolsters the box. The front bolster is in two: the lower
turns with the axle about the kingpin, the upper stays under the box, and the two arms that hold the pole
lie between them. The reach runs under the box from the kingpin to the rear bolster and keeps the axles
apart. Stakes set in the bolsters' ends hold the sides from outside; so do the bowed props that stand on
the axles' ends, outside the wheels, as wagons have them in this country and few others.

Two solids of one body, the front half and the back half, hold everything: whatever crosses the middle is drawn as two
patches that meet there, so each half takes its own share.
"""

import math
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Patch, Prop, Solid, Surface, add, between, cross, dot, round_as, strip, tube, unit  # noqa: E402
import steady  # noqa: E402

#: The sides of a sawn timber, by the two ways its sections are given in.
UNDER, RIGHT, TOP, LEFT = range(4)
ALL_ROUND = (UNDER, RIGHT, TOP, LEFT)


def oblong(at, across, up, wide, thick, skew=0.0, way=(0.0, 0.0, 0.0)):
    """A timber's section about `at`. `skew` slides its far edge along `way`: an end not sawn square."""
    across, up = unit(across), unit(up)
    corners = []
    for a, b in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
        corner = add(add(at, across, a * wide / 2), up, b * thick / 2)
        corners.append(add(corner, way, a * skew / 2))
    return corners


def polygon(corners, grain):
    """One flat face, counter-clockwise from outside, lit flat; its picture runs along `grain`."""
    a, b, c = corners[:3]
    normal = unit(cross(add(b, a, -1), add(c, a, -1)))
    aside = unit(cross(grain, normal))
    down = cross(normal, aside)
    placed = [(at, normal, (dot(at, aside), -dot(at, down))) for at in corners]
    return placed, [(0, k, k + 1) for k in range(1, len(corners) - 1)]


def faces(limb, held, polygons, thickness_m):
    """Flat faces as one patch; `polygons` as `(corners, grain)`."""
    corners, triangles = [], []
    for outline, grain in polygons:
        placed, cut = polygon(outline, grain)
        triangles += [tuple(len(corners) + k for k in face) for face in cut]
        corners += placed
    return Patch(limb, held, corners, triangles, thickness_m)


def timber(limb, held, sections, sides=ALL_ROUND, ends=(False, False)):
    """A sawn timber or a board through its `sections` (`oblong`). Only `sides` are drawn, and of its two
    `ends` those asked for: what lies against another timber costs nothing."""
    way = add(sections[-1][0], sections[0][0], -1)
    a, b, c, _ = sections[0]
    turned = dot(cross(add(b, a, -1), add(c, b, -1)), way) < 0
    outlines = []
    for low, high in zip(sections, sections[1:]):
        for k in sides:
            j = (k + 1) % 4
            outlines.append(([low[k], low[j], high[j], high[k]], way))
    first = add(b, a, -1)
    outlines += [(list(reversed(sections[0])), first)] if ends[0] else []
    outlines += [(list(sections[-1]), first)] if ends[1] else []
    if turned:
        outlines = [(list(reversed(outline)), grain) for outline, grain in outlines]
    a, b, c, _ = sections[0]
    return faces(limb, held, outlines, max(steady.dist(a, b), steady.dist(b, c)))


class Wheel:
    """A spoked wheel about `centre`, its axle pointing `out` of the cart.

    Two rings of faces make its rim: the tread, and the felloes' outer side, which slopes in under the tread
    as it goes toward the hub, so that from the cart's side too it closes the rim.
    The spokes lean outward from hub to rim by `dish_m`, as a cart wheel's do. Each is one flat face turned
    `SPOKE_TURN_DEG` out of the wheel's plane, so that it shows from the side and from the end."""

    SPOKE_TURN_DEG = 22.0

    def __init__(self, centre, out, radius_m, corners, rim_m, dish_m=0.0, turned_deg=0.0):
        self.centre, self.out = centre, unit(out)
        self.radius_m, self.corners = radius_m, corners
        self.wide_m, self.deep_m = rim_m
        self.dish_m, self.turned = dish_m, math.radians(turned_deg)
        self.up = unit(add((0.0, 1.0, 0.0), self.out, -self.out[1]))
        self.along = cross(self.out, self.up)

    def ray(self, turn):
        """The way out from the axle, `turn` of a full turn round."""
        angle = self.turned + 2 * math.pi * turn
        return add(tuple(steady.cos(angle) * p for p in self.along), self.up, steady.sin(angle))

    def at(self, turn, radius, out):
        return add(add(self.centre, self.ray(turn), radius), self.out, out)

    def band(self, limb, held, low, high, tilt, thickness_m):
        """A ring of faces between two rims, `(radius, how far out)` each, lit round; `tilt` is its
        normal's share outward from the axle and along it."""
        corners, triangles = [], []
        scale, wide = round_as(self.corners), steady.dist(low, high)
        for k in range(self.corners + 1):
            turn = k / self.corners
            normal = unit(add(tuple(tilt[0] * p for p in self.ray(turn)), self.out, tilt[1]))
            down = -2 * math.pi * self.radius_m * turn
            corners.append((self.at(turn, low[0] * scale, low[1]), normal, (0.0, down)))
            corners.append((self.at(turn, high[0] * scale, high[1]), normal, (wide, down)))
        for k in range(self.corners):
            a = 2 * k
            face = [(a, a + 1, a + 3), (a, a + 3, a + 2)]
            p, q, r = (corners[i][0] for i in face[0])
            if dot(cross(add(q, p, -1), add(r, p, -1)), corners[a][1]) < 0:
                face = [(i, k_, j) for i, j, k_ in face]
            triangles += face
        return Patch(limb, held, corners, triangles, thickness_m)

    def tyre(self, limb, held):
        half = self.wide_m / 2
        radius, dish = self.radius_m, self.dish_m
        return self.band(limb, held, (radius, dish - half), (radius, dish + half), (1.0, 0.0), self.deep_m)

    def felloes(self, limb, held):
        half, deep, dish = self.wide_m / 2, self.deep_m, self.dish_m
        inner, outer = (self.radius_m - deep, dish - half * 0.4), (self.radius_m, dish + half)
        return self.band(limb, held, inner, outer, (-half * 1.4, deep), deep)

    def spokes(self, limb, held, count, wide_m, hub_radius_m, missing=()):
        polygons = []
        turn_out = math.radians(self.SPOKE_TURN_DEG)
        for k in range(count):
            if k in missing:
                continue
            turn = k / count
            ray = self.ray(turn)
            across = add(
                tuple(steady.cos(turn_out) * p for p in cross(self.out, ray)), self.out, steady.sin(turn_out)
            )
            foot = self.at(turn, hub_radius_m * 0.8, 0.0)
            head = self.at(turn, self.radius_m - self.deep_m * 0.85, self.dish_m)
            foot_wide, head_wide = wide_m
            polygons.append(
                (
                    [
                        add(foot, across, -foot_wide / 2),
                        add(foot, across, foot_wide / 2),
                        add(head, across, head_wide / 2),
                        add(head, across, -head_wide / 2),
                    ],
                    ray,
                )
            )
        patch = faces(limb, held, polygons, max(wide_m))
        # Each face is lit as its side away from the cart.
        corners, triangles = [], []
        for at, normal, uv in patch.corners:
            lit = normal if dot(normal, self.out) > 0 else tuple(-p for p in normal)
            corners.append((at, lit, uv))
        for a, b, c in patch.triangles:
            p, q, r = (corners[i][0] for i in (a, b, c))
            seen = dot(cross(add(q, p, -1), add(r, p, -1)), corners[a][1]) > 0
            triangles.append((a, b, c) if seen else (a, c, b))
        return patch._replace(corners=corners, triangles=triangles)

    def hub(self, limb, held, radii, reach, sides=6):
        """The hub, from `reach[0]` inside the spokes to `reach[1]` outside them, closed at its outer end."""
        saved, self.corners = self.corners, sides
        slope = (radii[0] - radii[1]) / (reach[1] - reach[0])
        ring = self.band(limb, held, (radii[0], reach[0]), (radii[1], reach[1]), (1.0, slope), 2 * max(radii))
        self.corners = saved
        cap = [self.at(k / sides, radii[1] * round_as(sides), reach[1]) for k in range(sides)]
        a, b, c = cap[:3]
        if dot(cross(add(b, a, -1), add(c, a, -1)), self.out) < 0:
            cap.reverse()
        return [ring, faces(limb, held, [(cap, self.up)], 2 * radii[1])]


def cloth(limb, held, rows, thickness_m):
    """A cloth through `rows` of points, as many in each, lit round over its folds."""
    count = len(rows[0])

    def crossed(i, k):
        """Whether a cell is cut from its first corner, along the shorter fold, so that no sag is cut across."""
        return steady.dist(rows[i][k], rows[i + 1][k + 1]) <= steady.dist(rows[i][k + 1], rows[i + 1][k])

    sums = [[(0.0, 0.0, 0.0)] * count for _ in rows]
    cells = []
    for i in range(len(rows) - 1):
        for k in range(count - 1):
            a, b, c, d = (i, k), (i, k + 1), (i + 1, k + 1), (i + 1, k)
            cells += [(a, b, c), (a, c, d)] if crossed(i, k) else [(a, b, d), (b, c, d)]
    for cell in cells:
        p, q, r = (rows[y][x] for y, x in cell)
        normal = cross(add(q, p, -1), add(r, p, -1))
        for y, x in cell:
            sums[y][x] = add(sums[y][x], normal)
    corners = []
    down = 0.0
    middle = count // 2
    for i, row in enumerate(rows):
        down -= steady.dist(row[middle], rows[i - 1][middle]) if i else 0.0
        across = 0.0
        for k, at in enumerate(row):
            across += steady.dist(at, row[k - 1]) if k else 0.0
            corners.append((at, unit(sums[i][k]), (across, down)))
    triangles = [tuple(y * count + x for y, x in cell) for cell in cells]
    return Patch(limb, held, corners, triangles, thickness_m)


def sewn_on(limb, held, rows, i, k, low, high, askew=0.0, off_m=0.012):
    """A patch sewn on the cell of a `cloth` between its rows `i` and columns `k` and the next: from the share
    `low` of it to `high` both ways, folded where the cell folds, `off_m` off it, two corners `askew`."""
    p, q, r, s = rows[i][k], rows[i][k + 1], rows[i + 1][k + 1], rows[i + 1][k]
    if steady.dist(p, r) > steady.dist(q, s):
        # Count the cell from its other corner, so that it folds from the first to the third.
        p, q, r, s = q, r, s, p

    def at(a, b):
        # In the triangle p q r or p r s, by which side of the fold it lies on.
        third, more = (q, a - b) if a > b else (s, b - a)
        return add(add(p, add(r, p, -1), min(a, b)), add(third, p, -1), more)

    fold = [at(low, low), at(high, high)]
    outline = [fold[0], at(high, low + askew), fold[1], at(low + askew, high)]
    off = unit(cross(add(fold[1], fold[0], -1), add(outline[3], outline[1], -1)))
    outline = [add(corner, off, off_m) for corner in outline]
    return faces(
        limb, held, [(outline[:3], add(s, p, -1)), ([outline[0], *outline[2:]], add(s, p, -1))], off_m
    )


def turned(patches, about, axis, degrees):
    """The patches turned round the line through `about` along `axis`; what each hangs from stays."""
    axis, angle = unit(axis), math.radians(degrees)

    def way(v):
        along = dot(axis, v)
        flat = add(v, axis, -along)
        round_ = cross(axis, flat)
        return tuple(
            along * a + steady.cos(angle) * f + steady.sin(angle) * r for a, f, r in zip(axis, flat, round_)
        )

    def place(at):
        return add(about, way(add(at, about, -1)))

    return [
        patch._replace(corners=[(place(at), way(normal), uv) for at, normal, uv in patch.corners])
        for patch in patches
    ]


def moved(patches, by):
    return [
        patch._replace(corners=[(add(at, by), normal, uv) for at, normal, uv in patch.corners])
        for patch in patches
    ]


def lump(name, foot, top, y, grain, length_m):
    """The solid of a heap lying on the ground: an upright block between two level oblongs, each
    `(x0, x1, z0, z1)`, at the two heights `y`. The oblongs must be of one shape's kind: sides are plane."""

    def ring(box, height):
        x0, x1, z0, z1 = box
        return [(x0, height, z1), (x1, height, z1), (x1, height, z0), (x0, height, z0)]

    corners = [*ring(foot, y[0]), *ring(top, y[1])]
    sides = [[k, (k + 1) % 4, 4 + (k + 1) % 4, 4 + k] for k in range(4)]
    return Solid(
        name, unit(grain), corners, [[3, 2, 1, 0], [4, 5, 6, 7], *sides], length_m, "Boarding", "wagon"
    )


SCRIPT = "scripts/prop/wagon.py"

# The axles, m along z from the middle, and how far their ends are bent down, degrees: the wheels stand
# wider apart at the top, which keeps them on.
AXLE_Z, CAMBER_DEG = 1.0, 2.5
# The wheels, m: radius, corners round their rim, and spokes. Front 0.8 m and rear 1.0 to 1.1 m across,
# measured on a photograph against the men beside the wagon.
FRONT_WHEEL_M, FRONT_CORNERS, FRONT_SPOKES = 0.41, 13, 10
REAR_WHEEL_M, REAR_CORNERS, REAR_SPOKES = 0.54, 15, 12
FRONT_WHEEL = (FRONT_WHEEL_M, FRONT_CORNERS, FRONT_SPOKES)
REAR_WHEEL = (REAR_WHEEL_M, REAR_CORNERS, REAR_SPOKES)
# Felloes: how wide the tread is and how deep they reach in, m. Spokes: wide at hub and at rim, m.
FELLOE_M, SPOKE_M, DISH_M = (0.055, 0.075), (0.058, 0.042), 0.035
HUB_M, HUB_REACH_M = (0.105, 0.075), (-0.11, 0.15)
# Half the gauge, m: 1.24 m between the hubs' middles.
WHEEL_X = 0.62
# How deep a wheel stands in the mud, m.
SUNK_M = 0.1

# The box, m: 3 long, 0.84 wide at the floor and 1.24 at the top of its sides, which lean out.
FLOOR_Y, FLOOR_X, BOX_Z = 0.77, 0.42, 1.5
SIDE_OUT, SIDE_UP = 0.20, 0.50
BOARD_THICK_M = 0.028
# How far floor and sides hang between the bolsters and past them, m.
SAG_M, DROOP_M = 0.022, 0.012

# The pole, m: from its tail in the arms to its tip ahead of the axle, and its thickness.
POLE_TAIL_M, POLE_TIP_M, POLE_THICK_M = 0.30, 2.95, (0.105, 0.07)

# The solids, m: half as wide at the ground as the wheels and hubs, and at the top as the box.
LUMP_FOOT_X, LUMP_TOP_X, LUMP_TOP_Y = 0.74, 0.62, 1.25

LENGTHS_WHY = "each half is one heap: it breaks into its boards, not into lengths"
LOOK = {
    "wood": Surface(
        "grey_planks",
        ((0.62, 0.56, 0.49), "Taste", "a wagon's wood at the ground: wet, with the road's mud on it"),
        ((1.0, 1.0, 1.0), "Taste", "a wagon's wood: weathered grey, as its pack is"),
    ),
    "muddy iron": Surface(
        "plaster",
        (
            (0.30, 0.25, 0.20),
            "Taste",
            "an iron tyre under the road's mud, of which the plaster has the strokes",
        ),
        ((0.36, 0.31, 0.26), "Taste", "the same mud, dry at the top"),
    ),
    "canvas": Surface(
        "cloth",
        ((0.36, 0.31, 0.25), "Taste", "a wagon's canvas at its hem: wet and splashed"),
        ((0.60, 0.55, 0.46), "Taste", "raw linen some summers old"),
    ),
    "new canvas": Surface(
        "cloth",
        ((0.44, 0.39, 0.32), "Taste", "a sack that stood in the wet"),
        ((0.72, 0.66, 0.55), "Taste", "linen newer than what it mends"),
    ),
}
#: What a limb is covered with, by the last word of its name; every other limb is wood.
SURFACES = {
    "tyre": "muddy iron",
    "canvas": "canvas",
    "lining": "canvas",
    "patch": "new canvas",
    "sack": "new canvas",
}

UP, AHEAD, ACROSS = (0.0, 1.0, 0.0), (0.0, 0.0, -1.0), (1.0, 0.0, 0.0)
FRONT, BACK = "front", "back"


def half(z):
    return FRONT if z < 0 else BACK


def grip(x, y, z):
    """The point of its half's solid a limb at a place hangs from: the nearest that is well inside."""
    wide = LUMP_FOOT_X + (LUMP_TOP_X - LUMP_FOOT_X) * min(y, LUMP_TOP_Y) / LUMP_TOP_Y - 0.06
    return (
        max(-wide, min(wide, x)),
        max(0.08, min(LUMP_TOP_Y - 0.08, y)),
        math.copysign(max(0.08, min(BOX_Z - 0.12, abs(z))), z),
    )


# ---- On wheels ----


def wheel(name, side, y, z, sizes, turned_deg, missing=(), wobble_deg=0.0):
    """One wheel: iron tyre, felloes, spokes and hub, in the axle's own place: z from the axle."""
    radius_m, corners, spokes = sizes
    lean = math.radians(CAMBER_DEG + wobble_deg)
    out = (side * steady.cos(lean), steady.sin(lean) * -1, 0.0)
    one = Wheel((side * WHEEL_X, y, 0.0), out, radius_m, corners, FELLOE_M, DISH_M, turned_deg)
    at = grip(side * WHEEL_X, y, z)
    hub = one.hub(f"{name} hub", at, HUB_M, HUB_REACH_M)
    return [
        one.tyre(f"{name} tyre", at),
        one.felloes(f"{name} felloes", at),
        one.spokes(f"{name} spokes", at, spokes, SPOKE_M, HUB_M[0], missing),
        drawn.joined(f"{name} hub", at, hub),
    ]


def front_gear(pole_down_deg, tail_bar, steered_deg, missing=()):
    """What turns with the front axle: axle, wheels, the arms and their pole. `tail_bar`: the bar across the
    arms' tails, which presses up against the reach and so holds the pole off the ground."""
    y = FRONT_WHEEL_M - SUNK_M
    at = grip(0.0, y, -AXLE_Z)
    level = [oblong((x, y + 0.04, 0.0), UP, AHEAD, 0.20, 0.11) for x in (-0.56, 0.56)]
    parts = [timber("front axle", at, level)]
    parts += wheel("front left", -1, y, -AXLE_Z, FRONT_WHEEL, 11.0, wobble_deg=-1.0)
    parts += wheel("front right", 1, y, -AXLE_Z, FRONT_WHEEL, 29.0, missing, wobble_deg=1.5)
    draught = []
    for side in (-1, 1):
        # Two arms, wide apart behind the axle and closing on the pole ahead of it.
        way = (side * -0.10, 0.0, -1.0)
        sections = [
            oblong((side * out, 0.53, z), cross(way, UP), UP, 0.055, 0.07)
            for out, z in ((0.19, 0.42), (0.085, -0.72 - 0.04 * side))
        ]
        draught.append(timber(f"arm {side}", at, sections, (RIGHT, TOP, LEFT)))
    spine = [(0.0, 0.53, -POLE_TAIL_M), (0.02, 0.545, -1.5), (-0.015, 0.52, -POLE_TIP_M)]
    thick = [POLE_THICK_M[0], 0.09, POLE_THICK_M[1]]
    draught.append(
        timber("pole", at, [oblong(p, ACROSS, UP, t, t) for p, t in zip(spine, thick)], ends=(False, True))
    )
    draught = turned(draught, (0.0, 0.53, 0.0), ACROSS, -pole_down_deg)
    if tail_bar:
        bar = [oblong((x, 0.50, 0.38), UP, AHEAD, 0.05, 0.07) for x in (-0.27, 0.25)]
        draught.append(timber("tail bar", at, bar, (UNDER, TOP, RIGHT)))
    # The bar the horses pull on, pinned across the pole; it has swung round.
    bar = [oblong((x, 0.60, z), AHEAD, UP, 0.07, 0.05) for x, z in ((-0.47, -0.70), (0.46, -0.58))]
    draught.append(timber("draught bar", at, bar, (RIGHT, TOP, LEFT), (True, True)))
    parts += draught
    return moved(turned(parts, (0.0, 0.0, 0.0), UP, steered_deg), (0.0, 0.0, -AXLE_Z))


def rear_gear(missing=()):
    y = REAR_WHEEL_M - SUNK_M
    at = grip(0.0, y, AXLE_Z)
    # Axle and bolster, pegged together, as one timber on edge.
    level = [oblong((x, 0.605, 0.0), UP, AHEAD, 0.33, 0.12) for x in (-0.50, 0.50)]
    parts = [timber("rear axle", at, level, ends=(True, True))]
    parts += wheel("rear left", -1, y, AXLE_Z, REAR_WHEEL, 4.0, missing, wobble_deg=1.0)
    parts += wheel("rear right", 1, y, AXLE_Z, REAR_WHEEL, 19.0, wobble_deg=-0.5)
    return moved(parts, (0.0, 0.0, AXLE_Z))


def under_box():
    """The upper front bolster and the reach, in its two halves."""
    level = [oblong((x, 0.665, -AXLE_Z), UP, AHEAD, 0.21, 0.12) for x in (-0.48, 0.48)]
    yield timber("front bolster", grip(0.0, 0.66, -AXLE_Z), level, ends=(True, True))
    for z0, z1 in ((-AXLE_Z, 0.0), (0.0, AXLE_Z + 0.32)):
        sections = [oblong((0.0, 0.60 + 0.01 * abs(z), z), ACROSS, UP, 0.09, 0.08) for z in (z0, z1)]
        yield timber(f"reach {half(z0 + z1)}", grip(0.0, 0.6, (z0 + z1) / 2), sections, (UNDER, RIGHT, LEFT))


# ---- The box ----


def side_at(side, up_m, z, off_m=0.0):
    """A place on a side of the box: metres up its slope from the floor, and off its outer face."""
    slope, out = side_ways(side)
    droop = -SAG_M if abs(z) < 0.5 else -DROOP_M if abs(z) > 1.2 else 0.0
    foot = (side * FLOOR_X, FLOOR_Y + droop, z)
    return add(add(foot, slope, up_m), out, off_m)


def side_ways(side):
    """Up the slope of a side of the box, and out of it."""
    return unit((side * SIDE_OUT, SIDE_UP, 0.0)), unit((side * SIDE_UP, -SIDE_OUT, 0.0))


def side_board(name, side, low_m, high_m, z0, z1, skews=(0.0, 0.0), top=True, warp_m=0.0):
    """One board along a side. `low_m` and `high_m`: its edges up the slope at front end, middle and back
    end. Two patches, one to each half."""
    slope, out = side_ways(side)
    stations = [z0, 0.0, z1]
    sections = []
    for z, low, high, skew in zip(stations, low_m, high_m, (skews[0], 0.0, skews[1])):
        off = -BOARD_THICK_M / 2 + (warp_m if z == z1 else 0.0)
        middle = side_at(side, (low + high) / 2, z, off)
        sections.append(oblong(middle, slope, out, high - low, BOARD_THICK_M, skew, (0.0, 0.0, 1.0)))
    drawn_sides = (UNDER, RIGHT, TOP) if top else (UNDER, TOP)
    for k, ends in ((0, (True, False)), (1, (False, True))):
        z = (stations[k] + stations[k + 1]) / 2
        at = grip(side * 0.5, middle[1], z)
        yield timber(f"{name} {half(z)}", at, sections[k : k + 2], drawn_sides, ends)


def batten(side, z, low_m, high_m, lean_m=0.0):
    """A batten nailed on the outside of a side: it holds the side's boards together."""
    slope, out = side_ways(side)
    ends = [
        oblong(side_at(side, up, z + shift, 0.014), out, (0.0, 0.0, 1.0), 0.028, 0.075)
        for up, shift in ((low_m, 0.0), (high_m, lean_m))
    ]
    return timber(f"batten {side} {z}", grip(side * 0.5, 1.0, z), ends, (UNDER, RIGHT, TOP), (False, True))


def stake(side, z, top_m, lean_m=0.0):
    """A stake in a bolster's end, leaning out with the side it holds: a split rod, three faces."""
    slope, out = side_ways(side)
    foot, head = side_at(side, -0.13, z, 0.03), side_at(side, top_m, z + lean_m, 0.024)
    return tube(f"stake {side} {z}", grip(side * 0.5, 0.8, z), [foot, head], [0.038, 0.030], 3, 0.5, slope)


def prop_on_axle(side, axle, head_m, head_z, bow_m=0.0):
    """The bowed prop on an axle's end, outside the wheel, its head against the side's top."""
    head = side_at(side, head_m, head_z, 0.055)
    knee = add(between(axle, head, 0.58), (side * (0.085 + bow_m), 0.0, 0.0))
    spine = [axle, knee, head]
    return tube(f"axle prop {side} {head_z:.2f}", grip(*axle), spine, [0.032, 0.030, 0.024], 3, 0.3)


def axle_end(side, front, steered_deg=0.0):
    x = side * (WHEEL_X + HUB_REACH_M[1] + 0.02)
    y = (FRONT_WHEEL_M if front else REAR_WHEEL_M) - SUNK_M - 0.01
    if not front:
        return x, y, AXLE_Z
    turn = math.radians(steered_deg)
    return x * steady.cos(turn), y, -AXLE_Z - x * steady.sin(turn)


def floor():
    """Three boards, each in two halves, of unlike lengths; one has slid back."""
    for k, (x0, x1, z0, z1) in enumerate(
        ((-0.41, -0.15, -1.50, 1.47), (-0.135, 0.12, -1.40, 1.60), (0.14, 0.41, -1.52, 1.50))
    ):
        for a, b in ((z0, 0.0), (0.0, z1)):
            y0, y1 = (FLOOR_Y - (SAG_M if z == 0.0 else DROOP_M) for z in (a, b))
            outline = [(x0, y0, a), (x0, y1, b), (x1, y1, b), (x1, y0, a)]
            z = (a + b) / 2
            yield faces(f"floor {k} {half(z)}", grip((x0 + x1) / 2, FLOOR_Y, z), [(outline, (0, 0, 1))], 0.03)


def end_board(name, z, low_m, high_m, tilt_m=0.0):
    """A board across the box between its sides, `low_m` to `high_m` over the floor, one end hitched up by
    `tilt_m`."""

    def x(up):
        return FLOOR_X + SIDE_OUT * up / SIDE_UP - BOARD_THICK_M

    y0, y1 = FLOOR_Y + low_m, FLOOR_Y + high_m
    sections = [
        [
            (side * x(low_m), y0 + lift, z - side * BOARD_THICK_M / 2),
            (side * x(low_m), y0 + lift, z + side * BOARD_THICK_M / 2),
            (side * x(high_m), y1 + lift, z + side * BOARD_THICK_M / 2),
            (side * x(high_m), y1 + lift, z - side * BOARD_THICK_M / 2),
        ]
        for side, lift in ((-1, 0.0), (1, tilt_m))
    ]
    # Both sections in one order round, so that their corners pair.
    sections[0] = [sections[0][k] for k in (1, 0, 3, 2)]
    return timber(name, grip(0.0, y0, z), sections, (RIGHT, TOP, LEFT))


def seat(z):
    """A board laid across the sides, for whoever drove."""
    y = FLOOR_Y + SIDE_UP + 0.03
    ends = [oblong((x, y, z + skew), AHEAD, UP, 0.24, 0.035) for x, skew in ((-0.72, 0.04), (0.69, -0.05))]
    return timber("seat", grip(0.0, 1.2, z), ends, ends=(True, True))


def left_side():
    """The better side: two broad boards."""
    high = (0.245, 0.27, 0.25)
    yield from side_board("left low", -1, (0.0, 0.0, 0.0), high, -1.50, 1.47, (0.05, 0.02), top=False)
    yield from side_board(
        "left high", -1, (0.262, 0.277, 0.272), (0.56, 0.52, 0.55), -1.55, 1.53, (0.04, -0.05), warp_m=0.025
    )
    yield batten(-1, -1.36, 0.0, 0.52, 0.02)
    yield batten(-1, -0.30, -0.03, 0.49, 0.05)
    yield batten(-1, 0.42, 0.0, 0.55, -0.03)
    # A short board nailed over the crack between the two.
    slope, out = side_ways(-1)
    mend = [
        oblong(side_at(-1, up, z, 0.014), slope, out, 0.13, 0.026) for up, z in ((0.30, -1.22), (0.25, -0.40))
    ]
    yield timber("mending board", grip(-0.5, 1.0, -0.8), mend, (UNDER, RIGHT, TOP), (True, True))


def right_side():
    """The mended side: its upper board broke behind the last batten, and what is left has sprung out."""
    yield from side_board("right low", 1, (0.0, 0.0, 0.0), (0.27, 0.25, 0.262), -1.52, 1.50, (-0.02, 0.05))
    yield from side_board(
        "right high", 1, (0.285, 0.268, 0.285), (0.525, 0.545, 0.50), -1.47, 1.16, (0.03, 0.20), warp_m=0.035
    )
    yield batten(1, -1.30, -0.01, 0.50, 0.03)
    yield batten(1, -0.38, 0.0, 0.57, -0.03)
    yield batten(1, 0.40, 0.0, 0.51, 0.05)


# ---- Hoops and canvas ----

# Across the wagon, from the right hem to the left over the top: x and y of the canvas over a sound hoop, m.
OVER = (
    (0.70, 1.12),
    (0.72, 1.45),
    (0.67, 1.80),
    (0.47, 2.13),
    (0.16, 2.32),
    (-0.18, 2.32),
    (-0.48, 2.13),
    (-0.68, 1.79),
    (-0.715, 1.44),
    (-0.69, 1.14),
)
# The three hoops: z, how far each leans along z for each metre up, and how far its top is pressed down, m.
HOOPS = ((-1.28, -0.06, 0.02), (0.0, 0.02, 0.06), (1.27, 0.05, 0.0))
# How far the canvas hangs in between two hoops, m, at the top and at the sides, and how far it folds.
HANG_M, FOLD_M = (0.12, 0.05), 0.012


def over_hoop(k, inset_m=0.0):
    z, lean, pressed = HOOPS[k]
    points = []
    for x, y in OVER:
        share = max(0.0, (y - 1.3) / 1.03)
        # Along the way from the hoop's middle.
        way = unit((x, y - 1.55, 0.0))
        place = add((x, y - pressed * share, z + lean * (y - 1.2)), way, -inset_m)
        points.append(place)
    return points


def hung_between(a, b, gone, seed):
    """The canvas a share `gone` of the way between two hoops: sunk under its own wet weight, more on top
    than at the sides, in folds that run from hoop to hoop."""
    points, sunk = [], 4 * gone * (1 - gone)
    for k, (p, q) in enumerate(zip(a, b)):
        x, y, z = between(p, q, gone)
        share = max(0.0, (y - 1.3) / 1.03)
        fold = FOLD_M * (1 if (k + seed) % 2 else -1)
        inward = sunk * HANG_M[1] * steady.sin(math.pi * min(1.0, max(0.0, (y - 1.0) / 1.3)))
        points.append((x - math.copysign(inward + fold, x), y - sunk * HANG_M[0] * steady.pow(share, 1.5), z))
    return points


def canvas():
    first, second, third = (over_hoop(k) for k in range(3))
    ahead = [hung_between(first, second, gone, 0) for gone in (0.36, 0.68)]
    behind = [hung_between(second, third, gone, 1) for gone in (0.33, 0.66)]
    # Its front edge laps over the first hoop, but the right side has come loose and is blown back.
    back_m = (0.40, 0.33, 0.20, 0.06, -0.03, -0.07, -0.08, -0.06, -0.07, -0.10)
    edge = [add(p, (0.0, 0.0, back)) for p, back in zip(first, back_m)]
    edge[0] = add(edge[0], (0.07, 0.17, 0.0))
    # The hem is tied down at the hoops and rides up between them.
    lifts = ((0.13, 0.03), (0.05, 0.05), (0.05, 0.12), (0.08, 0.10))
    for row, (right, left) in zip((*ahead, *behind), lifts):
        row[0], row[-1] = add(row[0], UP, right), add(row[-1], UP, left)
    # Behind the last hoop it is drawn together on a cord, not quite shut.
    gathered = []
    for k, (x, y, z) in enumerate(third):
        pull = 0.42 if k % 2 else 0.33
        gathered.append((x * pull + 0.03, 1.70 + (y - 1.70) * pull, z + 0.17 + (0.05 if k % 2 else 0.0)))
    return [edge, *ahead, second], [second, *behind, third, gathered]


def lining_row(k, inset_m=0.0):
    """The dark inside at a hoop; at the middle one it hangs as low as the canvas sags beside it."""
    row = [over_hoop(k, 0.10 + inset_m)[j] for j in (0, 2, 4, 5, 7, 9)]
    return [add(p, UP, -0.13 * max(0.0, p[1] - 1.5) / 0.7) for p in row] if k == 1 else row


def canvas_patches():
    front, back = canvas()
    hold = {FRONT: grip(0.55, 1.2, -0.7), BACK: grip(0.55, 1.2, 0.7)}
    yield cloth("front canvas", hold[FRONT], front, 0.6)
    yield cloth("back canvas", hold[BACK], back, 0.6)
    for half_, rows, i, k, low, high, askew in (
        (FRONT, front, 1, 2, 0.12, 0.86, 0.07),
        (BACK, back, 1, 1, 0.20, 0.90, -0.06),
        (BACK, back, 1, 6, 0.10, 0.70, 0.08),
    ):
        yield sewn_on(f"{half_} {i}{k} patch", hold[half_], rows, i, k, low, high, askew)


def hoops():
    """The hazel rods: the first, bare on the right, is round there; the others show only from inside, flat
    on the lining."""
    bare = [*over_hoop(0, 0.055)[5:0:-1], add(over_hoop(0, 0.055)[0], UP, -0.22)]
    yield tube("hoop 0", grip(0.5, 1.2, HOOPS[0][0]), bare, [0.019] * len(bare), 3)
    for k in (1, 2):
        rod = lining_row(k, 0.012)
        yield strip(f"hoop {k}", grip(0.5, 1.2, 0.1 + HOOPS[k][0]), rod, (0, 0, 1), [0.05] * len(rod))


# ---- The wagons ----


def halves():
    grain = (0.0, 0.0, 1.0)
    foot, top = LUMP_FOOT_X, LUMP_TOP_X
    return [
        lump(FRONT, (-foot, foot, -1.42, 0.0), (-top, top, -BOX_Z, 0.0), (-SUNK_M, LUMP_TOP_Y), grain, 3.0),
        lump(BACK, (-foot, foot, 0.0, BOX_Z), (-top, top, 0.0, BOX_Z), (-SUNK_M, LUMP_TOP_Y), grain, 3.0),
    ]


def settled(patches, roll_deg, pitch_deg):
    """Out of level: one wheel has sunk deeper than the others."""
    return turned(turned(patches, (0.0, 0.0, 0.0), AHEAD, roll_deg), (0.0, 0.0, 0.0), ACROSS, pitch_deg)


def finished(id_, near, far, roll_deg, pitch_deg):
    near, far = (settled(shape, roll_deg, pitch_deg) for shape in (near, far))
    far = [patch._replace(held=None) for patch in far]
    used = {name: LOOK[name] for name in LOOK if any(worn(patch.limb) == name for patch in (*near, *far))}
    near, far = (drawn.dressed(shape, worn) for shape in (near, far))
    return Prop(id_, -SUNK_M, "resting", halves(), [], LENGTHS_WHY, used, near, far)


def worn(limb):
    return SURFACES.get(limb.split()[-1], "wood")


def running_gear(pole_down_deg, tail_bar, steered_deg, missing=()):
    return [*front_gear(pole_down_deg, tail_bar, steered_deg, missing), *rear_gear(), *under_box(), *floor()]


def wagon_1():
    """Unhitched and left: whole, but for one board and one prop."""
    steered = 13.0
    near = running_gear(2.5, True, steered) + [*left_side(), *right_side()]
    near += [end_board("front board", -1.44, 0.0, 0.40), end_board("tail board", 1.42, 0.0, 0.25, 0.05)]
    near += [stake(-1, -AXLE_Z, 1.02, -0.18), stake(1, -AXLE_Z, 0.62), stake(-1, AXLE_Z, 0.76, 0.05)]
    near += [stake(1, AXLE_Z, 0.90, 0.12), seat(-1.12)]
    near += [
        prop_on_axle(-1, axle_end(-1, False), 0.68, AXLE_Z - 0.12),
        prop_on_axle(1, axle_end(1, False), 0.63, AXLE_Z + 0.10, 0.01),
        prop_on_axle(-1, axle_end(-1, True, steered), 0.65, -AXLE_Z + 0.14),
    ]
    spikes = [(-1, -AXLE_Z, 1.02, -0.18), (-1, AXLE_Z, 0.76, 0.05), (1, AXLE_Z, 0.90, 0.12)]
    far = far_gear(2.5, steered) + far_box() + far_spikes(spikes, steered)
    return finished("wagon_1", near, far, 1.4, 0.4)


def wagon_2():
    """Broken down: spokes are out of a front wheel, the pole is on the ground, and a side has gone under the
    wheels, where one of its boards still lies."""
    steered, down = -24.0, 11.9
    near = running_gear(down, False, steered, (2, 3, 4)) + [*left_side()]
    near += [end_board("front board", -1.44, 0.0, 0.27)]
    near += [stake(-1, -AXLE_Z, 0.72, 0.05), stake(-1, AXLE_Z, 0.80, 0.09), stake(1, AXLE_Z, 0.66, -0.10)]
    near += [stake(1, -AXLE_Z, 0.12)]
    near += [prop_on_axle(-1, axle_end(-1, False), 0.60, AXLE_Z - 0.12)]
    spikes = [(-1, -AXLE_Z, 0.72, 0.05), (-1, AXLE_Z, 0.80, 0.09), (1, AXLE_Z, 0.66, -0.10)]
    far = far_gear(down, steered) + far_box(right=False) + far_spikes(spikes, None)
    prop = finished("wagon_2", near, far, -2.6, 0.9)
    far = drawn.dressed([lost_board((TOP,))._replace(held=None)], worn)
    return prop._replace(near=[*prop.near, *drawn.dressed([lost_board()], worn)], far=[*prop.far, *far])


def lost_board(sides=(RIGHT, TOP, LEFT)):
    """A board of the missing side, lying in the mud where it fell, its ends curled up."""
    spine = ((1.05, 0.034, 0.30), (0.95, 0.012, -0.80), (0.98, 0.022, -1.80))
    along = add(spine[-1], spine[0], -1)
    sections = [oblong(p, cross(along, UP), UP, wide, 0.028) for p, wide in zip(spine, (0.24, 0.26, 0.25))]
    at = grip(0.6, 0.1, -0.6)
    return timber(
        "lost board", at, sections if len(sides) > 1 else sections[::2], sides, (len(sides) > 1,) * 2
    )


def covered_wagon_1():
    """Packed and canvassed, then left in the row."""
    steered = 8.0
    near = running_gear(1.5, True, steered) + [*left_side(), *right_side()]
    near += [end_board("front board", -1.44, 0.0, 0.40), end_board("tail board", 1.42, 0.0, 0.50, 0.02)]
    # Under the canvas the stakes end with the sides.
    near += [stake(side, z, 0.56) for side in (-1, 1) for z in (-AXLE_Z, AXLE_Z)]
    near += [
        prop_on_axle(-1, axle_end(-1, False), 0.62, AXLE_Z - 0.12, 0.05),
        prop_on_axle(1, axle_end(1, False), 0.60, AXLE_Z + 0.10, 0.06),
    ]
    near += [*canvas_patches(), *hoops(), *load()]
    far = far_gear(1.5, steered, (7, 8), 2) + far_box(open_=False) + far_canvas()
    return finished("covered_wagon_1", near, far, -1.6, -0.5)


def load():
    """What still lies in the front of it: a sack, slumped against the front board and higher than that."""
    spine = [(-0.12, FLOOR_Y + 0.08, -1.05), (-0.10, FLOOR_Y + 0.34, -1.10), (-0.02, FLOOR_Y + 0.58, -1.17)]
    sack = tube("sack", grip(0.0, 1.0, -1.1), spine, [0.31, 0.30, 0.12], 5, 0.4, unit((0.2, 1.0, -0.3)))
    # The box hides all but its top.
    yield sack._replace(thickness_m=0.18)


# ---- Far away ----


def far_wheel(name, side, y, z, radius_m, corners, spokes):
    """A rim of one ring of faces, sloped so that it shows from the side and from the end, and a few spokes
    across the whole wheel, each as wide as the ones it stands for."""
    out = unit((side * steady.cos(math.radians(CAMBER_DEG)), -steady.sin(math.radians(CAMBER_DEG)), 0.0))
    one = Wheel((side * WHEEL_X, y, z), out, radius_m, corners, FELLOE_M, DISH_M)
    outlines = []
    for k in range(spokes):
        turn = (k + 0.25) / spokes / 2
        a, b = one.at(turn, radius_m - 0.06, DISH_M), one.at(turn + 0.5, radius_m - 0.06, DISH_M)
        across = unit(add(cross(out, one.ray(turn)), out, 0.3))
        half = 0.105 / spokes
        ends = ((a, -half), (a, half), (b, half), (b, -half))
        outlines.append(([add(at, across, by) for at, by in ends], UP))
    half = FELLOE_M[0] / 2
    low, high = (radius_m - FELLOE_M[1], DISH_M - half), (radius_m, DISH_M + half)
    rim = one.band(f"{name} rim", None, low, high, (0.3, 1.0), 0.06)
    return [rim, faces(f"{name} spokes", None, outlines, 0.05)]


def far_gear(pole_down_deg, steered_deg, corners=(8, 8), spokes=3):
    y = FRONT_WHEEL_M - SUNK_M
    parts = []
    for side in (-1, 1):
        parts += far_wheel(f"front {side}", side, y, 0.0, FRONT_WHEEL_M, corners[0], spokes)
    ends = [oblong((x, 0.55, 0.0), UP, AHEAD, 0.36, 0.1) for x in (-0.70, 0.70)]
    parts.append(timber("front axle", None, ends, (TOP,)))
    drop = steady.tan(math.radians(pole_down_deg))
    spine = [(0.0, 0.53 - drop * z, -z) for z in (0.0, POLE_TIP_M)]
    parts.append(tube("pole", None, spine, [0.06, 0.045], 3, 0.5))
    parts = moved(turned(parts, (0.0, 0.0, 0.0), UP, steered_deg), (0.0, 0.0, -AXLE_Z))
    y = REAR_WHEEL_M - SUNK_M
    for side in (-1, 1):
        parts += far_wheel(f"rear {side}", side, y, AXLE_Z, REAR_WHEEL_M, corners[1], spokes)
    ends = [oblong((x, 0.58, AXLE_Z), UP, AHEAD, 0.34, 0.1) for x in (-0.70, 0.70)]
    return [*parts, timber("rear axle", None, ends, (TOP,))]


def far_box(right=True, open_=True):
    """The box as its planes: its sides and ends, and where one sees into it, the sides' inner faces and the
    floor."""

    def corner(side, up_m, z, off_m=0.0):
        return side_at(side, up_m, z, off_m)

    outlines = []
    for side in (-1, 1) if right else (-1,):
        for off, looks in ((0.0, side), (-BOARD_THICK_M, -side)) if open_ else ((0.0, side),):
            outline = [
                corner(side, up, z, off) for up, z in ((0.0, 1.5), (0.0, -1.5), (0.54, -1.5), (0.54, 1.5))
            ]
            outlines.append((outline if looks > 0 else list(reversed(outline)), AHEAD))
    for z, up in ((-1.44, 0.42), (1.42, 0.28)) if right else ((-1.44, 0.28),):
        outline = [corner(-1, 0.0, z), corner(1, 0.0, z), corner(1, up, z), corner(-1, up, z)]
        outlines.append((outline if z > 0 else list(reversed(outline)), ACROSS))
    if open_:
        level = ((-0.41, 1.5), (0.41, 1.5), (0.41, -1.5), (-0.41, -1.5))
        outlines.append(([(x, FLOOR_Y - 0.01, z) for x, z in level], AHEAD))
    return [faces("box", None, outlines, 0.5)]


def far_spikes(stakes, steered_deg):
    """Each stake and each prop on an axle as one long triangle."""
    outlines = []
    for side, z, top_m, lean_m in stakes:
        foot, head = side_at(side, 0.1, z, 0.03), side_at(side, top_m, z + lean_m, 0.03)
        wide = (0.0, 0.0, 0.055)
        outlines.append(([add(foot, wide), add(foot, wide, -1), head], UP))
    ends = [(-1, False, AXLE_Z - 0.12)]
    ends += [(1, False, AXLE_Z + 0.10), (-1, True, -AXLE_Z + 0.14)] if steered_deg is not None else []
    for side, front, z in ends:
        foot, head = axle_end(side, front, steered_deg or 0.0), side_at(side, 0.62, z, 0.09)
        wide = (0.0, 0.0, 0.045)
        outlines.append(([add(foot, wide), add(foot, wide, -1), head], UP))
    return [faces("stakes", None, outlines, 0.07)]


def far_canvas():
    """Its three rows are the front edge, the last hoop and the gathered end. The dark of its inside is one
    face across the opening, lit as if it looked at the ground."""
    front, back = canvas()
    rows = [[row[k] for k in (0, 2, 4, 5, 7, 9)] for row in (front[0], over_hoop(2), back[-1])]
    # Its hem lies as high and as close to the sides as the near one does on the whole.
    for row in rows[:2]:
        row[0], row[-1] = (0.665, 1.24, row[0][2]), (-0.665, 1.22, row[-1][2])
    low = unit((0.0, -1.0, -0.2))
    dark = [(add(between(p, (0.0, 1.5, p[2]), 0.05), (0.0, 0.0, 0.10)), low, (p[0], -p[1])) for p in rows[0]]
    opening = Patch("lining", None, dark, [(0, k + 1, k) for k in range(1, len(dark) - 1)], 0.2)
    return [cloth("canvas", None, rows, 0.6), opening]


def wagons():
    return wagon_1(), wagon_2(), covered_wagon_1()


if __name__ == "__main__":
    sys.exit(drawn.main(wagons(), SCRIPT))
