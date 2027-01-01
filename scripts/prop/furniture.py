#!/usr/bin/env python3
"""What a family carried out of the house and could not take along: `furniture_1` to `furniture_3`, three
groups of the same things on the street, and `yard_table_1`, the table, chairs and bench before a door.

    python3 scripts/prop/furniture.py [--check]

writes their solids and what is drawn of them (`drawn.py`): the group's model in `parts/`, and beside it the
dowry chest and the bundle, models of their own, put down here.

A group stands along x with the road on its +z side. Each thing that touches the ground has one solid of its
own and goes whole with it; what stands on another thing hangs on that one's solid.
"""

import math
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Prop, Surface, add, cross, dot, prism, unit  # noqa: E402
import steady  # noqa: E402

SCRIPT = "scripts/prop/furniture.py"

ALONG, UP, OVER = (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)
# How deep a thing's lowest edge has sunk into the mud, m.
SUNK_M = 0.08

LENGTHS_WHY = "never cut: longer than the thing, which goes whole until it is crushed"
AS_PICTURED = ((1.0, 1.0, 1.0), "Taste", "as its picture is")
LOOK = {
    "wood": Surface(
        "farm_wood", ((0.90, 0.85, 0.79), "Taste", "a house's furniture at the ground, muddy"), AS_PICTURED
    ),
    "cloth": Surface(
        "farm_cloth", ((0.88, 0.83, 0.76), "Taste", "bedding and a coat near the ground, muddy"), AS_PICTURED
    ),
    "chest wood": Surface(
        "chest_wood", ((0.80, 0.76, 0.70), "Taste", "a painted chest at the ground, splashed"), AS_PICTURED
    ),
    "chest cloth": Surface(
        "chest_cloth", ((0.78, 0.73, 0.66), "Taste", "bedding at the ground: wet through"), AS_PICTURED
    ),
}


# ---- Putting them down ----


def turning(axis, degrees):
    """A turn about `axis`: where the three axes go."""
    axis = unit(axis)
    c, s = steady.cos(math.radians(degrees)), steady.sin(math.radians(degrees))

    def turned(p):
        aside = cross(axis, p)
        along = dot(axis, p) * (1 - c)
        return tuple(c * a + s * b + along * d for a, b, d in zip(p, aside, axis))

    return tuple(turned(axis_) for axis_ in (ALONG, UP, OVER))


def by(turn, p):
    return tuple(sum(p[k] * turn[k][i] for k in range(3)) for i in range(3))


def lump(name, at, yaw_deg, foot, top, high_m, shift=(0.0, 0.0), matter="Boarding"):
    """A block with a level foot as deep as the thing has sunk, `foot` and `top` its (length, depth), its middle
    over `at` (x, z), its top moved by `shift` (its own length and depth ways); whole until it is crushed. What
    leans is given the room under it, for a block stands by itself: no solid of a group holds another."""
    turn = turning(UP, yaw_deg)

    def outline(size, y, moved):
        # Counter-clockwise seen from above.
        corners = ((1, 1), (1, -1), (-1, -1), (-1, 1))
        return [
            add(by(turn, (a * size[0] / 2 + moved[0], 0.0, b * size[1] / 2 + moved[1])), (at[0], y, at[1]))
            for a, b in corners
        ]

    grain = by(turn, ALONG if foot[0] >= foot[1] else OVER)
    longer = 4 * max(*foot, *top, high_m)
    solid = prism(name, outline(foot, -SUNK_M, (0, 0)), outline(top, high_m, shift), longer, grain)
    return solid._replace(matter=matter)


def standing(solid, model, x, z, yaw_deg, tip_deg=0.0, without=()):
    """The shapes of a model of the chest's, less the parts `without`, standing over (x, z) with its right side
    `tip_deg` higher, as deep in the mud as all, on `solid`."""
    turn = tuple(by(turning(UP, yaw_deg), axis) for axis in turning(OVER, tip_deg))
    shapes = [[one for one in shape if one.limb not in without] for shape in drawn.modelled(model)]
    low = min(by(turn, at)[1] for one in shapes[0] for at, _, _ in one.corners)
    place = (x, -SUNK_M - low, z)

    def put(one):
        corners = [(add(by(turn, at), place), unit(by(turn, normal)), uv) for at, normal, uv in one.corners]
        wears = "chest wood" if one.limb in ("chest", "lid") else "chest cloth"
        return one._replace(limb=f"{solid.name}: {one.limb}", corners=corners, wears=wears)

    near, *far = ([put(one) for one in shape] for shape in shapes)
    return [[drawn.hung(one, solid) for one in near], *far]


# ---- The groups ----


def group(id_, solids, stood):
    """The model `id_` on its `solids`, but for those with a model of their own: `stood`, the shapes by the solid's
    name."""
    things = [drawn.modelled_on([one for one in solids if one.name not in stood], id_), *stood.values()]
    most = max(map(len, things))
    # One of fewer far shapes begins with its finest and waits in it: every coarsest comes in the last.
    things = [[near, *[far[0]] * (most - 1 - len(far)), *far] for near, *far in things]
    near, *far = ([patch for shape in step for patch in shape] for step in zip(*things))
    worn = {patch.wears for shape in (near, *far) for patch in shape}
    look = {name: surface for name, surface in LOOK.items() if name in worn}
    return Prop(id_, -SUNK_M, "resting", solids, [], LENGTHS_WHY, look, near, far)


def waiting_for_the_wagon():
    """Set down in a row: the wardrobe laid on its back, the cradle on it out of the mud, the table on its
    side, the chest opened once more, and a chair somebody sat on until the wagon came."""
    chest = lump("chest", (-1.62, 0.0), 32.0, (1.0, 0.50), (1.06, 0.54), 0.55)
    bundle = lump("bundle", (-0.92, 0.75), 0.0, (0.50, 0.50), (0.42, 0.42), 0.36, matter="Straw")
    solids = [
        lump("wardrobe", (-0.13, -0.47), 14.0, (1.66, 0.92), (1.66, 0.92), 0.44),
        lump("table", (1.52, -0.85), -28.0, (1.44, 0.30), (1.44, 0.22), 0.74),
        chest,
        bundle,
        lump("bentwood", (0.35, 0.92), 28.0, (0.34, 0.34), (0.30, 0.30), 0.44),
        lump("chair", (1.42, 0.62), 0.0, (0.40, 0.40), (0.30, 0.30), 0.34),
    ]
    stood = {
        "chest": standing(chest, "chest", -1.62, 0.0, 32.0, tip_deg=1.5),
        "bundle": standing(bundle, "bundle", -0.92, 0.75, 20.0),
    }
    return group("furniture_1", solids, stood)


def the_wagon_was_full():
    """The table turned legs up with the pillows between its legs; the bed taken apart, one end against the
    table, its side board where it slid."""
    chest = lump("chest", (-1.42, 0.30), 40.0, (1.0, 0.50), (1.06, 0.54), 0.55)
    solids = [
        lump("table", (0.10, -0.105), 8.0, (1.40, 0.61), (1.30, 0.51), 0.30),
        lump("bed head", (0.257, -0.609), 8.0, (0.94, 0.32), (0.94, 0.12), 0.85, shift=(0.0, 0.1)),
        chest,
        lump("bentwood", (1.62, 0.55), 0.0, (0.40, 0.36), (0.30, 0.30), 0.30),
        lump("chair", (-0.62, 1.05), 0.0, (0.34, 0.34), (0.30, 0.30), 0.44),
        lump("bed foot", (0.45, 0.95), 20.0, (0.94, 0.60), (0.94, 0.60), 0.06),
    ]
    return group("furniture_2", solids, {"chest": standing(chest, "chest", -1.42, 0.30, 40.0)})


def left_standing():
    """The table on its legs with a chair turned over on it, as one clears a floor; a bed's head against
    its end; the rest was dropped beside it, the cradle on its side in the mud."""
    chest = lump("chest", (-1.62, 0.10), 145.0, (1.0, 0.50), (1.06, 0.54), 0.55)
    bundle = lump("bundle", (-0.74, 0.78), 0.0, (0.50, 0.50), (0.42, 0.42), 0.36, matter="Straw")
    solids = [
        lump("table", (-0.15, -0.45), -30.0, (1.20, 0.42), (1.20, 0.42), 0.73),
        lump("bed head", (0.559, -0.040), 60.0, (0.94, 0.32), (0.94, 0.12), 0.85, shift=(0.0, -0.1)),
        chest,
        lump("cradle", (0.18, 1.02), 12.0, (0.80, 0.42), (0.70, 0.30), 0.40),
        bundle,
        lump("bentwood", (1.70, 0.72), 0.0, (0.40, 0.36), (0.30, 0.30), 0.30),
    ]
    stood = {
        "chest": standing(chest, "chest", -1.62, 0.10, 145.0, tip_deg=-2.0, without=("rug",)),
        "bundle": standing(bundle, "bundle", -0.74, 0.78, 80.0),
    }
    return group("furniture_3", solids, stood)


def before_the_door():
    """The table, chairs and bench of a yard, the house wall on the -z side."""
    solids = [
        lump("table", (0.0, 0.0), 3.0, (1.20, 0.42), (1.20, 0.42), 0.73),
        lump("bench", (-0.05, -0.68), -2.0, (1.30, 0.22), (1.30, 0.22), 0.42),
        lump("chair", (-0.35, 0.78), 0.0, (0.34, 0.34), (0.30, 0.30), 0.44),
        lump("chair 2", (1.20, 0.35), 0.0, (0.34, 0.34), (0.30, 0.30), 0.44),
    ]
    return group("yard_table_1", solids, {})


def groups():
    return [waiting_for_the_wagon(), the_wagon_was_full(), left_standing(), before_the_door()]


if __name__ == "__main__":
    sys.exit(drawn.main(groups(), SCRIPT))
