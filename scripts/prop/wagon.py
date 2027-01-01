#!/usr/bin/env python3
"""The farm wagon of a Galician yard, and what became of three of them: `wagon_1`, a ladder wagon, stands as it
was unhitched; `wagon_2` has its pole on the ground, spokes out of a front wheel and one side gone;
`covered_wagon_1` has a canvas on hoops over its boards and somebody's goods under it.

    python3 scripts/prop/wagon.py [--check]

writes their solids and what is drawn of them (`drawn.py`), a model of each in `parts/`.

The wagon stands along z, its pole toward -z. Two solids of one body, the front half and the back half, hold
everything: whatever crosses the middle is cut there in the model, so each half takes its own share.
"""

import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Prop, Solid, Surface  # noqa: E402

SCRIPT = "scripts/prop/wagon.py"

# How deep a wheel stands in the mud, m.
SUNK_M = 0.1
# Half the length of the box, m, and how far short of it the front half's foot ends, behind the drawbar.
BOX_Z, FOOT_Z = 1.5, 1.42
# The solids, m: half as wide at the ground as the wheels and hubs, and at the top as the box.
FOOT_X, TOP_X, TOP_Y = 0.74, 0.62, 1.25

LENGTHS_WHY = "each half is one heap: it breaks into its boards, not into lengths"
AS_PICTURED = ((1.0, 1.0, 1.0), "Taste", "as its picture is")
LOOK = {
    "wood": Surface(
        "farm_wood", ((0.90, 0.85, 0.79), "Taste", "a wagon at the ground, the road's mud on it"), AS_PICTURED
    ),
    "cloth": Surface(
        "farm_cloth", ((0.88, 0.83, 0.76), "Taste", "canvas and sacks low down, splashed"), AS_PICTURED
    ),
}


def lump(name, foot_z, top_z):
    """The solid of one half, an upright block between two level oblongs from one z to another."""

    def ring(half_x, y, z):
        return [(-half_x, y, z[1]), (half_x, y, z[1]), (half_x, y, z[0]), (-half_x, y, z[0])]

    corners = [*ring(FOOT_X, -SUNK_M, foot_z), *ring(TOP_X, TOP_Y, top_z)]
    sides = [[k, (k + 1) % 4, 4 + (k + 1) % 4, 4 + k] for k in range(4)]
    faces = [[3, 2, 1, 0], [4, 5, 6, 7], *sides]
    return Solid(name, (0.0, 0.0, 1.0), corners, faces, 2 * BOX_Z, "Boarding", "wagon")


def wagon(id_):
    solids = [lump("front", (-FOOT_Z, 0.0), (-BOX_Z, 0.0)), lump("back", (0.0, BOX_Z), (0.0, BOX_Z))]
    near, *far = drawn.modelled_on(solids, id_)
    look = {name: surface for name, surface in LOOK.items() if any(patch.wears == name for patch in near)}
    return Prop(id_, -SUNK_M, "resting", solids, [], LENGTHS_WHY, look, near, far)


if __name__ == "__main__":
    sys.exit(drawn.main([wagon(id_) for id_ in ("wagon_1", "wagon_2", "covered_wagon_1")], SCRIPT))
