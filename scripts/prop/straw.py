#!/usr/bin/env python3
"""What the winter left of the straw and the hay: `straw_stack_2`, a round stack built about a pole, and `hay_rest_1`,
the foot of a haystack that the cattle ate from +x +z.

    python3 scripts/prop/straw.py [--check]

writes their solids and what is drawn of them (`drawn.py`), a model of each in `parts/`.

The stack's solids are four quarters at the foot and four over them, about the pole. The hay's are four quarters; its
pole is drawn and no solid, for it leans, and nothing but the hay would hold it.
"""

import itertools
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
import steady  # noqa: E402
from drawn import Prop, Solid, Surface, add, cross, dot, prism, unit  # noqa: E402

SCRIPT = "scripts/prop/straw.py"
UP = (0.0, 1.0, 0.0)
#: How near a corner lies to a plane it is on, m.
ON_PLANE_M = 1e-7
LENGTHS_WHY = "a block of straw goes whole, and so does the pole in it: a tank parts them, it does not cut them"
WHOLE_M = 9.0
#: How deep their foot lies, m: they stand on uneven ground.
STACK_FOOT_M, HAY_FOOT_M = -0.3, -0.12
#: The stack's pole, m: half its thickness, and its top.
POLE_M, POLE_TOP_M = 0.053, 4.95

STRAW = Surface(
    "straw_and_hay",
    ((0.99, 0.935, 0.855), "Taste", "old straw: gold where the rain does not strike it"),
    ((0.906, 0.896, 0.9), "Taste", "old straw in the weather: grey over gold"),
)
HAY = Surface(
    "straw_and_hay",
    ((0.92, 0.86, 0.74), "Taste", "hay at the ground: trodden into the mud"),
    ((1.0, 0.95, 0.85), "Taste", "hay from inside, not yet grey"),
)
WOOD = Surface(
    "farm_wood",
    ((0.9, 0.85, 0.79), "Taste", "a pole at the ground, mud on it"),
    ((1.0, 1.0, 1.0), "Taste", "as its picture is"),
)
LOOK = {"weathered": STRAW, "torn": HAY, "wood": WOOD}

# ---- Solids: each what lies inside its planes, (outward unit normal, how far out in m). First the cuts that it shares
# with its neighbours, then planes laid along the drawn surface, half of which stands out over them. ----

ROUND = {
    "foot 1": [
        ((0.0, -1.0, 0.0), 0.3),
        ((0.0, 1.0, 0.0), 1.5),
        ((0.0, 0.0, -1.0), 0.0),
        ((-1.0, 0.0, 0.0), 0.0),
        ((-0.707107, 0.0, -0.707107), -0.053),
        ((0.922613, 0.052336, 0.382159), 2.008),
        ((0.382159, 0.052336, 0.922613), 1.982),
    ],
    "head 1": [
        ((0.0, -1.0, 0.0), -1.5),
        ((0.0, 0.0, -1.0), 0.0),
        ((-1.0, 0.0, 0.0), 0.0),
        ((-0.707107, 0.0, -0.707107), -0.053),
        ((0.878662, 0.309017, 0.363954), 2.154),
        ((0.686576, 0.669131, 0.284389), 2.684),
        ((0.346091, 0.927184, 0.143356), 3.477),
        ((0.363954, 0.309017, 0.878662), 2.168),
        ((0.284389, 0.669131, 0.686576), 2.687),
        ((0.143356, 0.927184, 0.346091), 3.475),
    ],
    "foot 2": [
        ((0.0, -1.0, 0.0), 0.3),
        ((0.0, 1.0, 0.0), 1.5),
        ((1.0, 0.0, 0.0), 0.0),
        ((0.0, 0.0, -1.0), 0.0),
        ((0.707107, 0.0, -0.707107), -0.053),
        ((-0.382159, 0.052336, 0.922613), 2.0),
        ((-0.922613, 0.052336, 0.382159), 2.056),
    ],
    "head 2": [
        ((0.0, -1.0, 0.0), -1.5),
        ((1.0, 0.0, 0.0), 0.0),
        ((0.0, 0.0, -1.0), 0.0),
        ((0.707107, 0.0, -0.707107), -0.053),
        ((-0.363954, 0.309017, 0.878662), 2.205),
        ((-0.284389, 0.669131, 0.686576), 2.697),
        ((-0.143356, 0.927184, 0.346091), 3.475),
        ((-0.878662, 0.309017, 0.363954), 2.269),
        ((-0.686576, 0.669131, 0.284389), 2.718),
        ((-0.346091, 0.927184, 0.143356), 3.477),
    ],
    "foot 3": [
        ((0.0, -1.0, 0.0), 0.3),
        ((0.0, 1.0, 0.0), 1.5),
        ((0.0, 0.0, 1.0), 0.0),
        ((1.0, 0.0, 0.0), 0.0),
        ((0.707107, 0.0, 0.707107), -0.053),
        ((-0.922613, 0.052336, -0.382159), 2.065),
        ((-0.382159, 0.052336, -0.922613), 2.071),
    ],
    "head 3": [
        ((0.0, -1.0, 0.0), -1.5),
        ((0.0, 0.0, 1.0), 0.0),
        ((1.0, 0.0, 0.0), 0.0),
        ((0.707107, 0.0, 0.707107), -0.053),
        ((-0.878662, 0.309017, -0.363954), 2.272),
        ((-0.686576, 0.669131, -0.284389), 2.727),
        ((-0.346091, 0.927184, -0.143356), 3.48),
        ((-0.363954, 0.309017, -0.878662), 2.26),
        ((-0.284389, 0.669131, -0.686576), 2.728),
        ((-0.143356, 0.927184, -0.346091), 3.482),
    ],
    "foot 4": [
        ((0.0, -1.0, 0.0), 0.3),
        ((0.0, 1.0, 0.0), 1.5),
        ((-1.0, 0.0, 0.0), 0.0),
        ((0.0, 0.0, 1.0), 0.0),
        ((-0.707107, 0.0, 0.707107), -0.053),
        ((0.382159, 0.052336, -0.922613), 2.076),
        ((0.922613, 0.052336, -0.382159), 2.039),
    ],
    "head 4": [
        ((0.0, -1.0, 0.0), -1.5),
        ((-1.0, 0.0, 0.0), 0.0),
        ((0.0, 0.0, 1.0), 0.0),
        ((-0.707107, 0.0, 0.707107), -0.053),
        ((0.363954, 0.309017, -0.878662), 2.244),
        ((0.284389, 0.669131, -0.686576), 2.718),
        ((0.143356, 0.927184, -0.346091), 3.482),
        ((0.878662, 0.309017, -0.363954), 2.183),
        ((0.686576, 0.669131, -0.284389), 2.694),
        ((0.346091, 0.927184, -0.143356), 3.48),
    ],
}

HAY_BLOCKS = {
    "quarter 1": [
        ((0.0, -1.0, 0.0), 0.12),
        ((0.0, 0.0, -1.0), 0.0),
        ((-1.0, 0.0, 0.0), 0.0),
        ((0.192085, 0.978148, 0.079564), 0.475),
        ((0.079564, 0.978148, 0.192085), 0.475),
        ((0.800103, 0.5, 0.331414), 1.611),
        ((0.331414, 0.5, 0.800103), 1.611),
    ],
    "quarter 2": [
        ((0.0, -1.0, 0.0), 0.12),
        ((1.0, 0.0, 0.0), 0.0),
        ((0.0, 0.0, -1.0), 0.0),
        ((-0.359605, 0.34202, 0.868163), 1.86),
        ((-0.265834, 0.71934, 0.641781), 1.71),
        ((-0.105482, 0.961262, 0.254656), 1.725),
        ((-0.868163, 0.34202, 0.359605), 1.853),
        ((-0.641781, 0.71934, 0.265834), 1.696),
        ((-0.254656, 0.961262, 0.105482), 1.665),
    ],
    "quarter 3": [
        ((0.0, -1.0, 0.0), 0.12),
        ((0.0, 0.0, 1.0), 0.0),
        ((1.0, 0.0, 0.0), 0.0),
        ((-0.868163, 0.34202, -0.359605), 1.814),
        ((-0.641781, 0.71934, -0.265834), 1.539),
        ((-0.254656, 0.961262, -0.105482), 1.584),
        ((-0.359605, 0.34202, -0.868163), 1.674),
        ((-0.265834, 0.71934, -0.641781), 1.581),
        ((-0.105482, 0.961262, -0.254656), 1.615),
    ],
    "quarter 4": [
        ((0.0, -1.0, 0.0), 0.12),
        ((-1.0, 0.0, 0.0), 0.0),
        ((0.0, 0.0, 1.0), 0.0),
        ((0.359605, 0.34202, -0.868163), 1.538),
        ((0.265834, 0.71934, -0.641781), 1.539),
        ((0.105482, 0.961262, -0.254656), 1.574),
        ((0.868163, 0.34202, -0.359605), 1.836),
        ((0.641781, 0.71934, -0.265834), 1.621),
        ((0.254656, 0.961262, -0.105482), 1.576),
    ],
}


def cell(name, planes):
    """The convex block of straw inside every plane of `planes`. A plane that cuts nothing off gives no face."""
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
        if len(on) < 3:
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
    return Solid(name, UP, corners, faces, WHOLE_M, "Straw", "straw")


def blocks(planes):
    normal = {name: [(unit(n), o) for n, o in sides] for name, sides in planes.items()}
    return [cell(name, sides) for name, sides in normal.items()]


def upright_pole():
    """Square, its flats against the blocks and its edges in the cuts between them."""
    out = 2**0.5 * POLE_M
    ring = [(out, 0.0), (0.0, -out), (-out, 0.0), (0.0, out)]
    foot, top = ([(x, y, z) for x, z in ring] for y in (STACK_FOOT_M, POLE_TOP_M))
    return prism("pole", foot, top, WHOLE_M, UP)


def prop(id_, foot_m, solids, joins=()):
    near, *far = drawn.modelled_on(solids, id_)
    look = {name: surface for name, surface in LOOK.items() if any(patch.wears == name for patch in near)}
    return Prop(id_, foot_m, "resting", solids, list(joins), LENGTHS_WHY, look, near, far)


def round_stack():
    straw = blocks(ROUND)
    joins = [("pole", block.name, "trodden_in_straw") for block in straw]
    return prop("straw_stack_2", STACK_FOOT_M, [*straw, upright_pole()], joins)


if __name__ == "__main__":
    props = [
        round_stack(),
        prop("hay_rest_1", HAY_FOOT_M, blocks(HAY_BLOCKS)),
    ]
    sys.exit(drawn.main(props, SCRIPT))
