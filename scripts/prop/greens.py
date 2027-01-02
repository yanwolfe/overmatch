#!/usr/bin/env python3
"""What grows on the borders of a plot and what is cut there, bare in March: `hedge_1`, six metres of withies;
`hedge_2`, six of thorn; `bush_1`, a lilac; `brush_1`, a heap of cut branches.

    python3 scripts/prop/greens.py [--check]

writes them, as `drawn.py` says, which also says what `--check` does. A hedge runs along z. The solids of a growing one
are its few thickest stems, and its twigs wear the pictures of the trees.
"""

import math
import random
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
import steady  # noqa: E402
from drawn import Look, Prop, add, between, cross, dot, log, tube, unit  # noqa: E402
from firewood import tapered  # noqa: E402
from shapes import Kite  # noqa: E402

SCRIPT = "scripts/prop/greens.py"
UP = (0.0, 1.0, 0.0)
# How many times its thickness a stem's foot is deep: what `grown_in_mud` in `assets/materials/attachments.ron` is for.
DEEP = 12
# How deep the thinner rods and the twigs begin, so that none hangs in the air where the ground falls away under a long
# hedge, m.
SUNK_M = -0.25
# How deep a heap of brush lies, m: it stands on uneven ground.
HEAP_FOOT_M = -0.2
# A hedge's length, m. A stem stands at each of its ends, since a map gives a thing the room its solids take.
LONG_M = 6.0
STEMS_WHY = "a bush is a few thin stems: whatever drives into one lays it over whole"
# How far off its line a hedge's outermost twigs begin, m.
SKIN_M = 0.35
# One kite after another turned by the golden angle stands round a bush evenly.
GOLDEN = 2.399963


def look(pack, tint, why):
    return Look(
        f"{pack}/bark",
        ((0.92, 0.86, 0.76), "Taste", "a hedge's bark at the ground, old and a little wet"),
        ((1.0, 0.95, 0.86), "Taste", "a hedge's bark at the top of the wood, hardly darker than its twigs"),
        (f"{pack}/twigs", (tint, "Taste", why)),
    )


# The living wood of the solids, by what the bush is.
SOFT, HARD = "GreenSoftBroadleaf", "GreenHardBroadleaf"
WITHY = look("trees/willow", (0.50, 0.43, 0.30), "bare withies in March, where the light falls on them")
THORN = look("trees/fruit", (0.46, 0.40, 0.335), "bare thorn and lilac in March, where the light falls on them")

# The sprays of each twig picture, in shares of it: the corners its kite is cut along, and where it grows from.
RODS = [
    (((0.17, 0.999), (0.197, 0.182), (0.011, 0.18), (0.027, 0.989)), (0.128, 0.991)),
    (((0.428, 0.992), (0.458, 0.279), (0.247, 0.159), (0.28, 0.998)), (0.379, 0.991)),
    (((0.746, 0.999), (0.714, 0.185), (0.521, 0.506), (0.589, 0.959)), (0.703, 0.991)),
]
SPRAYS = [
    (((0.506, 0.987), (0.789, 0.814), (0.743, 0.36), (0.416, 0.592)), (0.568, 0.961)),
    (((0.056, 0.999), (0.396, 0.835), (0.208, 0.359), (0.001, 0.469)), (0.199, 0.95)),
    (((0.038, 0.341), (0.395, 0.222), (0.25, 0.025), (0.001, 0.033)), (0.197, 0.332)),
    (((0.951, 0.972), (0.983, 0.502), (0.818, 0.496), (0.805, 0.875)), (0.897, 0.976)),
]


# What of their light the twigs give back: where they spring from the old wood, beside their tips, and the darkest spray
# of a bush beside the lightest. All are lit alike, so that only this parts one from the next behind it.
AT_FOOT, DARKEST = 0.5, 0.42


def spray(rng, sprays, limb, held, at, way, across, picture_m, inside=0.5):
    """One of `sprays`, either way round, that grows from `at` along `way`, its picture so many metres wide. It is the
    darker the deeper `inside` its bush it stands, from 0 on its skin to 1, and the more so by lot."""
    uv, (u0, v0) = rng.choice(sprays)
    size_m, hand = rng.uniform(*picture_m), rng.choice((1, -1))
    way = unit(way)
    across = unit(add(across, way, -dot(across, way)))
    corners = [add(add(at, across, hand * size_m * (u - u0)), way, size_m * (v0 - v)) for u, v in uv]
    lit = DARKEST + (1 - DARKEST) * (1 - 0.6 * min(1.0, inside) - 0.4 * rng.random())
    far = max(v0 - v for _, v in uv)
    shades = tuple(lit * (AT_FOOT + (1 - AT_FOOT) * max(0.0, v0 - v) / far) for _, v in uv)
    return Kite(limb, held, corners, list(uv), shades)


class Bush:
    """Stems, rods and twigs as they are put together; each rod and twig goes with the stem it stands nearest to."""

    def __init__(self, stems, high_m, thick_m):
        """`stems`: where each stands, x and z, and how far its head leans along x, m."""
        self.thick_m, self.foot_m = thick_m, -DEEP * thick_m
        self.spines = [[(x, self.foot_m, z), (x + lean, high_m, z)] for x, z, lean in stems]
        self.rods, self.kites = [], []

    def nearest(self, at):
        spine = min(self.spines, key=lambda one: steady.hypot(one[0][0] - at[0], one[0][2] - at[2]))
        return f"stem {self.spines.index(spine) + 1}", between(*spine, 0.4)

    def rod(self, x, z, lean, high_m, crook=(0.0, 0.0)):
        """A thin stem that leans so far along x and z for each metre up, and first grows straighter, its knee so far out
        of that."""
        foot, knee = (x, SUNK_M, z), 0.55 * high_m
        bend = x + 0.35 * lean[0] * high_m + crook[0], knee, z + 0.35 * lean[1] * high_m + crook[1]
        tip = x + lean[0] * high_m, high_m, z + lean[1] * high_m
        name = f"rod {len(self.rods) + 1}"
        self.rods.append(tube(name, self.nearest(foot)[1], [foot, bend, tip], [0.017, 0.013, 0.006], 3))

    def twigs(self, rng, sprays, at, way, turned, picture_m, inside):
        side = steady.sin(turned), 0.0, steady.cos(turned)
        self.kites.append(spray(rng, sprays, *self.nearest(at), at, way, side, picture_m, inside))

    def prop(self, id_, wood, look):
        thick, head, foot = self.thick_m, 0.7 * self.thick_m, (UP, self.foot_m)
        solids = [
            log(f"stem {k}", *spine, thick, head, 3.0, foot)._replace(matter=wood)
            for k, spine in enumerate(self.spines, 1)
        ]

        # A stem thins out into twigs, which its solid, one even log, does not.
        def skins(sides):
            return [
                tube(solid.name, solid.name, spine, [thick / 2, thick / 7], sides)
                for solid, spine in zip(solids, self.spines)
            ]

        far = [skin._replace(held=None) for skin in skins(3)]
        near = [*skins(6), *self.rods]
        return Prop(id_, self.foot_m, "grown_in_mud", solids, [], STEMS_WHY, look, near, [far], kites=tuple(self.kites))


def hedge(rng, stems, high_m, thick_m, rods, sprays, kites, grows, picture_m):
    """So many `rods`, each so high, leaning and crooked so far, and so many `kites` of `sprays` along a hedge.
    `grows(rng)` gives how far off its line one begins and how high, and how far it leans along x and z for each metre
    up."""
    bush, half = Bush(stems, high_m, thick_m), LONG_M / 2
    count, tall_m, leans, crook_m = rods
    for _ in range(count):
        lean, crook = ((rng.uniform(-most, most), rng.uniform(-most, most)) for most in (leans, crook_m))
        bush.rod(steady.gauss(rng, 0.13), rng.uniform(-half + 0.05, half - 0.05), lean, rng.uniform(*tall_m), crook)
    for k in range(kites):
        aside, high, lean = grows(rng)
        z = -half + LONG_M * (k + rng.random()) / kites
        way, inside = (lean[0], 1.0, lean[1]), 1 - abs(aside) / SKIN_M
        bush.twigs(rng, sprays, (aside, high, z), way, rng.uniform(-1, 1), picture_m, max(0.0, inside))
    return bush


def withies():
    def grows(rng):
        return steady.gauss(rng, 0.14), rng.uniform(SUNK_M, 0.25), (rng.uniform(-0.24, 0.24), rng.uniform(-0.2, 0.2))

    stems = [(0.04, -2.95, 0.05), (-0.04, 0.1, -0.06), (0.03, 2.95, 0.04)]
    rods = 7, (1.1, 1.8), 0.2, 0.07
    return hedge(random.Random(5), stems, 1.5, 0.06, rods, RODS, 64, grows, (2.1, 3.3)).prop("hedge_1", SOFT, WITHY)


def thorn():
    def grows(rng):
        high, aside = SUNK_M + 1.1 * rng.random(), steady.gauss(rng, 0.2)
        return aside, high, (1.6 * aside + rng.uniform(-0.3, 0.3), rng.uniform(-0.6, 0.6))

    stems = [(0.03, -2.95, 0.08), (-0.03, -0.1, -0.05), (0.04, 2.95, 0.06)]
    rods = 5, (0.8, 1.4), 0.5, 0.2
    return hedge(random.Random(9), stems, 1.3, 0.08, rods, SPRAYS, 66, grows, (2.0, 3.4)).prop("hedge_2", HARD, THORN)


def lilac():
    rng, bush = random.Random(14), Bush([(0.1, 0.1, 0.12), (-0.12, -0.1, -0.1)], 1.6, 0.09)
    for _ in range(13):
        turn, off = rng.uniform(0, 2 * math.pi), rng.uniform(0.05, 0.4)
        out = steady.cos(turn), steady.sin(turn)
        bush.rod(off * out[0], off * out[1], (0.32 * out[0], 0.32 * out[1]), rng.uniform(1.5, 2.4))
    count = 44
    for k in range(count):
        # Evenly over a round, the outer ones lower and leaning farther out.
        off = 1.05 * math.sqrt((k + 0.5) / count)
        x, z = off * steady.cos(GOLDEN * k), off * steady.sin(GOLDEN * k)
        at = x, 0.1 + 1.6 * rng.random() * (1.1 - 0.35 * off), z
        way = 0.55 * x + rng.uniform(-0.2, 0.2), 1.0, 0.55 * z + rng.uniform(-0.2, 0.2)
        bush.twigs(rng, SPRAYS, at, way, rng.uniform(0, math.pi), (2.6, 3.9), 1 - off / 1.05)
    return bush.prop("bush_1", HARD, THORN)


def brush():
    """Cut branches thrown one over the other, their butts toward -z. Its solid is the heap as it lies on the ground,
    twigs and the air between them."""
    rng = random.Random(21)
    foot = [(0.55, 1.45), (0.95, 0.9), (1.0, -1.1), (0.6, -1.7)]
    foot += [(-x, z) for x, z in reversed(foot)]
    solid, held = tapered("heap", foot, (HEAP_FOOT_M, 0.6), 0.55, (0.0, -0.1), 4.0, (0.0, 0.0, 1.0)), (0.0, 0.0, 0.0)
    branches, kites = [], []
    for k in range(16):
        x = rng.uniform(-0.9, 0.9)
        butt = x, rng.uniform(0.02, 0.75) * (1 - 0.5 * abs(x)), rng.uniform(-1.9, -1.3)
        way = unit((rng.uniform(-0.28, 0.28), rng.uniform(-0.03, 0.22), 1.0))
        tip = add(butt, way, rng.uniform(1.8, 2.8))
        bend = add(add(butt, way), (rng.uniform(-0.1, 0.1), 0.06, 0.0))
        radii, name = [rng.uniform(0.02, 0.045), 0.02, 0.008], f"branch {k + 1}"
        branches.append(tube(name, held, [butt, bend, tip], radii, 4, foot_cut=(0.0, 0.0, -1.0)))
        for share in (0.35, 0.7, 0.95):
            out = unit((way[0] + rng.uniform(-0.6, 0.6), rng.uniform(0.0, 0.6), 0.9))
            turn = rng.uniform(-0.9, 0.9)
            across = cross(out, (steady.sin(turn), steady.cos(turn), 0.0))
            kites.append(spray(rng, SPRAYS, name, held, between(butt, tip, share), out, across, (2.0, 3.4)))
    far = [patch._replace(held=None) for patch in branches[::3]]
    why = "a heap of brush is one lump: it is crushed, never cut"
    solid = solid._replace(matter="Brushwood")
    return Prop("brush_1", HEAP_FOOT_M, "resting", [solid], [], why, THORN, branches, [far], kites=tuple(kites))


if __name__ == "__main__":
    sys.exit(drawn.main([withies(), thorn(), lilac(), brush()], SCRIPT))
