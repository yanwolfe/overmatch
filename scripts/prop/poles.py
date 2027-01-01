#!/usr/bin/env python3
"""The poles of a country telephone line: `pole_1`; `pole_2` with a leg, for where the line bends or ends;
and `pole_3`, which has sunk far to a side and lost its bells.

    python3 scripts/prop/poles.py [--check]

writes them, as `drawn.py` says, which also says what `--check` does.

A pole's line runs along z and its hooks stand to both sides, along x; the leg stands off toward +x: turn
that side to the inside of a bend, or back along the line at its end. The others lean between the two, so
a pole turned by half a turn leans the other way. Each bell holds a wire, which the game hangs from pole to
pole (`src/construction/view/wires.rs`).
"""

import math
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Look, Prop, add, joined, leaning, log, round_as, tube  # noqa: E402
import steady  # noqa: E402

SCRIPT = "scripts/prop/poles.py"

# The pole, m: sawn 9 m long, a sixth of it in the ground. German line builders used poles of 7 to 12 m
# with tops 12 or 15 cm thick and set them a fifth deep (Lueger, Lexikon der gesamten Technik, 1904,
# "Telegraph [1]").
FOOT_M, TOP_M = -1.5, 7.5
FOOT_THICK_M, TOP_THICK_M = 0.25, 0.16
# Its top is cut to a slope, so that rain runs off: metres up for each metre along the line, and the way
# the cut faces.
TOP_SLOPE = 0.65
SLOPED = drawn.unit((0.0, 1.0, -TOP_SLOPE))
# How far off the vertical the poles lean, degrees: a line that nobody has straightened for years.
LEANS_DEG, SUNK_DEG = 2.0, 6.0
# How far the trunk wanders off its line at these heights, m: a pine is not a pipe.
BOWED = ((2.4, 0.022, -0.012), (5.2, 0.015, 0.02))

# The hooks, m: screwed into the trunk by turns right and left, this far down from one to the next, with
# a bell of porcelain on each. Two have lost theirs.
FIRST_HOOK_M, HOOK_STEP_M, HOOKS, BARE = 7.12, 0.2, 6, (3, 4)
HOOK_OUT_M, HOOK_UP_M, HOOK_THICK_M = 0.11, 0.09, 0.02
BELL_M, BELL_THICK_M, NECK_THICK_M = 0.13, 0.09, 0.05
# Up a bell: to the shoulder its wire is tied over, as a share of it.
SHOULDER = 0.6

# The leg, m: where its middle meets the ground and the trunk, and its thickness at foot and head.
LEG_OUT_M, LEG_UP_M = 2.3, 4.9
LEG_FOOT_THICK_M, LEG_HEAD_THICK_M = 0.19, 0.14

LENGTH_M = 3.0
UP = (0.0, 1.0, 0.0)
LENGTHS_WHY = (
    "a fallen pole can break in two places, and the server holds three pieces of it, not nine; the "
    "lowest reaches from the foot to well over the ground, so the soil holds the whole pole by its foot"
)
LOOK = Look(
    "constructions/wood_planks_grey/wood_planks_grey",
    ((0.80, 0.76, 0.70), "Taste", "a pole's wood at the ground: damp, with mud splashed on it"),
    ((1.0, 1.0, 1.0), "Taste", "a pole's wood: weathered grey, as its pack is"),
)


def thick_m(y):
    return FOOT_THICK_M + (TOP_THICK_M - FOOT_THICK_M) * (y - FOOT_M) / (TOP_M - FOOT_M)


def top_middle_m():
    return TOP_M - TOP_SLOPE * TOP_THICK_M / 2


def trunk():
    """The pole's solid, its top sloped along the line."""
    foot, top = (0.0, FOOT_M, 0.0), (0.0, TOP_M, 0.0)
    slope = SLOPED, top_middle_m() * SLOPED[1]
    return log("trunk", foot, top, FOOT_THICK_M, TOP_THICK_M, LENGTH_M, top_cut=slope)


def leg(side):
    """The leg's solid, cut off where it lies against the trunk's flat `side`: (normal, how far out)."""
    foot, head = (LEG_OUT_M, 0.0, 0.0), (0.0, LEG_UP_M, 0.0)
    return log("leg", foot, head, LEG_FOOT_THICK_M, LEG_HEAD_THICK_M, LENGTH_M, (UP, FOOT_M), side)


def bark(bowed, sides):
    """The trunk's drawn wood."""
    spine = [(0.0, FOOT_M, 0.0), *((x, y, z) for y, x, z in bowed), (0.0, top_middle_m(), 0.0)]
    radii = [round_as(sides) * thick_m(at[1]) / 2 for at in spine]
    return tube("trunk", "trunk", spine, radii, sides, math.pi / sides, SLOPED)


def leg_bark(solid, sides):
    """The leg's, whose end the trunk's hides."""
    count = len(solid.corners) // 2
    foot = tuple(sum(p[i] for p in solid.corners[:count]) / count for i in range(3))
    head = add(foot, solid.grain, (LEG_UP_M - 0.02 - foot[1]) / solid.grain[1])
    radii = [round_as(sides) * thick / 2 for thick in (LEG_FOOT_THICK_M, LEG_HEAD_THICK_M)]
    return tube("leg", "leg", [foot, head], radii, sides, math.pi / sides)


def hook(k):
    """The `k`-th hook from the top: its foot in the trunk, its bend and its tip."""
    side = 1 if k % 2 == 0 else -1
    y = FIRST_HOOK_M - k * HOOK_STEP_M
    wood = thick_m(y) / 2
    bend = (side * (wood + HOOK_OUT_M), y, 0.0)
    return (side * wood * 0.8, y + 0.01, 0.0), bend, add(bend, UP, HOOK_UP_M)


def bell(k):
    """The `k`-th bell's foot, shoulder and top."""
    base = add(hook(k)[1], UP, HOOK_UP_M - 0.035)
    return base, *(add(base, UP, BELL_M * share) for share in (SHOULDER, 1.0))


def fixed(k):
    """Where the `k`-th hook is fixed in the trunk, and goes with it."""
    return 0.0, hook(k)[0][1], 0.0


def hooks(bare):
    for k in range(HOOKS):
        foot, bend, tip = hook(k)
        parts = [tube("hook", None, [foot, bend, tip], [HOOK_THICK_M / 2] * 3, 3)]
        if k not in bare:
            radii = [BELL_THICK_M / 2, BELL_THICK_M * 0.42, NECK_THICK_M / 2]
            parts.append(tube("bell", None, bell(k), radii, 5, cut=UP))
        yield joined(f"hook {k}", fixed(k), parts)


def far_hooks(bare):
    """Each hook that has its bell, as one three-sided stub."""
    for k in range(HOOKS):
        if k not in bare:
            yield tube(f"hook {k}", None, [hook(k)[1], bell(k)[2]], [BELL_THICK_M * 0.5, BELL_THICK_M * 0.4], 3)


def pole(id_, bare=BARE):
    near = [bark(BOWED, 8), *hooks(bare)]
    far = [bark((), 5)._replace(held=None), *far_hooks(bare)]
    wires = tuple((bell(k)[1], fixed(k)) for k in range(HOOKS) if k not in bare)
    return Prop(id_, FOOT_M, "dug_in_mud", [trunk()], [], LENGTHS_WHY, LOOK, near, [far], wires)


def on_a_leg(prop):
    """The pole with its leg, whose head lies against it as a rafter's does against its beam."""
    # The flat side toward +x: the one no other lies farther out along.
    against = leg(max(prop.solids[0].planes(), key=lambda plane: plane[0][0]))
    return prop._replace(
        solids=[*prop.solids, against],
        joins=[("leg", "trunk", "rafter_head_nailed")],
        near=[*prop.near, leg_bark(against, 6)],
        far=[[*shape, leg_bark(against, 4)._replace(held=None)] for shape in prop.far],
    )


def between_ways(prop, deg):
    """The pole leaning so far, half along its line and half across it."""
    aside = steady.tan(math.radians(deg)) * math.sqrt(0.5)
    return leaning(prop, aside, aside)


def poles():
    return (
        between_ways(pole("pole_1"), LEANS_DEG),
        on_a_leg(pole("pole_2")),
        between_ways(pole("pole_3", bare=range(HOOKS)), SUNK_DEG),
    )


if __name__ == "__main__":
    sys.exit(drawn.main(poles(), SCRIPT))
