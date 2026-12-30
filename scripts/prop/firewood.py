#!/usr/bin/env python3
"""The firewood of a yard: `firewood_1`, last year's stack under a roof of boards on four stakes, and beside it the
heap that was being split when they left, with the chopping block and the last round standing on it.

    python3 scripts/prop/firewood.py [--check]

writes the solids and what is drawn of them (`drawn.py`): the logs of `parts/firewood.glb`, laid for these two
solids. Front is +z, where the chopper stood.
"""

import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Prop, Solid, Surface, dot, unit  # noqa: E402

SCRIPT = "scripts/prop/firewood.py"
LUMP_WHY = "a lump of split logs is one piece: it is crushed to loose logs, never cut"
# How deep what lies on the ground has sunk in the mud.
SUNK_M = 0.06
WET = "split wood at the ground: wet, with mud splashed on it"
LOOK = {
    "wood": Surface(
        "firewood", ((0.86, 0.82, 0.76), "Taste", WET), ((1.0, 1.0, 1.0), "Taste", "as its picture is")
    ),
    "dull wood": Surface(
        "firewood",
        ((0.76, 0.72, 0.66), "Taste", WET),
        ((0.88, 0.87, 0.85), "Taste", "logs that lay in the weather a while longer"),
    ),
}

STACK_FOOT = [(-1.5, -0.08), (-0.36, -0.08), (-0.36, -0.52), (-1.5, -0.52)]
HEAP_FOOT = [(-0.34, 0.1), (0.5, 0.75), (1.22, 0.78), (1.35, 0.4), (1.3, -0.65), (0.5, -1.0), (-0.34, -0.75)]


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


def lumps():
    return [
        tapered("stack", STACK_FOOT, (-SUNK_M, 0.88), 0.78, (-1.5, -0.3), 3.0, (0.0, 0.0, 1.0)),
        tapered("heap", HEAP_FOOT, (-SUNK_M, 0.6), 0.4, (0.45, -0.25), 3.0, (1.0, 0.0, 0.0)),
    ]


def bearer(patch, solids):
    """The solid the patch's middle lies in, or is nearest to."""
    places = [at for at, _, _ in patch.corners]
    middle = tuple(sum(axis) / len(places) for axis in zip(*places))
    return min(solids, key=lambda solid: max(dot(normal, middle) - out for normal, out in solid.planes()))


def firewood():
    solids = lumps()
    near, *far = (
        drawn.dressed(shape, lambda part: "dull wood" if part.endswith(" dark") else "wood")
        for shape in drawn.modelled("firewood")
    )
    near = [
        patch._replace(held=tuple(round(c, 3) for c in bearer(patch, solids).volume_and_centre()[1]))
        for patch in near
    ]
    return Prop("firewood_1", -SUNK_M, "resting", solids, [], LUMP_WHY, LOOK, near, far)


if __name__ == "__main__":
    sys.exit(drawn.main([firewood()], SCRIPT))
