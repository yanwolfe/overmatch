#!/usr/bin/env python3
"""What lies about in a farmyard: `dung_1`, the heap behind the byre with the board its barrow goes up by;
`cordwood_1`, three metres of split logs stacked to dry along a wall, their ends to +z; `hives_1`, three bee hives of
boards in a row along x, their ways in to +z.

    python3 scripts/prop/yard.py [--check]

writes them, as `drawn.py` says, which also says what `--check` does.
"""

import math
import random
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
import steady  # noqa: E402
from drawn import Prop, Surface, add, between, cross, prism, unit  # noqa: E402
from firewood import tapered  # noqa: E402
from skins import BLUE_BOARD, BROWN_BOARD, DARK_BOARD, GREY_BOARDS, STREWN, Skins, noise  # noqa: E402

SCRIPT = "scripts/prop/yard.py"
UP, DOWN = (0.0, 1.0, 0.0), (0.0, -1.0, 0.0)
AXES = (1.0, 0.0, 0.0), UP, (0.0, 0.0, 1.0)


def worn(sheet, foot, top, what):
    return Surface(sheet, (foot, "Taste", f"{what}, wet at the ground"), (top, "Taste", what))


BOARDS = worn("farm_wood", (0.7, 0.66, 0.6), (0.92, 0.9, 0.86), "boards in the weather")

# ---- The dung heap ----

# Half its length along x and its width along z, and its height, m.
HEAP_M, HEAP_HIGH_M = (2.3, 1.65), 0.92


def heaped(out, turn):
    """How high the heap is `out`, 0 to 1, of the way to its rim: thrown on by the forkful, steep at its sides and
    trodden flat on top, a little higher toward +x."""
    return HEAP_HIGH_M * steady.pow(1 - steady.pow(out, 3.2), 1.25) * (1 + 0.1 * steady.cos(turn))


def dung_shape(solid, rings, around, near):
    """The heap as `rings` of `around` faces, and the barrow's board; a near one has lumps and loose straw."""
    chance = noise(3)
    skins = Skins([solid], {"dung": STREWN, "litter": STREWN, "boards": GREY_BOARDS}, near)

    def at(ring, k):
        turn, out = 2 * math.pi * k / around, 1 - ring / rings
        reach = out * (1 + 0.16 * chance("rim", 3 * steady.cos(turn), 3 * steady.sin(turn), 1.4))
        x, z = HEAP_M[0] * reach * steady.cos(turn), HEAP_M[1] * reach * steady.sin(turn)
        y = heaped(out, turn) + 0.03 if ring else -0.11
        if near:
            lumps = 0.2 * chance("lump", x, z, 0.62) + 0.13 * chance("lump", x, z, 0.27)
            y += lumps * min(1, 2.5 * (1 - out))
        return x, y, z

    def faces_out(ring, k):
        """The way the heap faces there, so that its light runs on from face to face."""
        if ring == rings:
            return UP
        inward = add(at(ring + 1, k), at(max(ring - 1, 0), k), -1)
        return unit(cross(add(at(ring, k - 1), at(ring, k + 1), -1), inward))

    def tone(place):
        return min(1.0, (0.7 if place[1] < 0.02 else 0.9) * (1 + 0.3 * chance("tone", place[0], place[2], 0.5)))

    for ring in range(rings):
        for k in range(around):
            # The last ring is one point.
            for cells in [((0, 1), (0, 0), (1, 0)), ((0, 1), (1, 0), (1, 1))][: 1 if ring == rings - 1 else 2]:
                places = [at(ring + up, k + on) for up, on in cells]
                normals = [faces_out(ring + up, k + on) for up, on in cells]
                skins.face("dung", places, DOWN if ring else UP, [tone(place) for place in places], normals=normals)
    if near:
        rng = random.Random(8)
        for _ in range(260):
            turn, out = rng.uniform(0, 2 * math.pi), 0.95 * math.sqrt(rng.random())
            foot = HEAP_M[0] * out * steady.cos(turn), heaped(out, turn) + 0.05, HEAP_M[1] * out * steady.sin(turn)
            lies = rng.uniform(0, 2 * math.pi)
            tip = add(foot, unit((steady.cos(lies), rng.uniform(-0.1, 0.3), steady.sin(lies))), rng.uniform(0.15, 0.4))
            aside = -0.02 * steady.sin(lies), 0.0, 0.02 * steady.cos(lies)
            one, other = add(foot, aside), add(foot, aside, -1)
            for places, shade in (((one, other, tip), 0.9), ((other, one, tip), 0.65)):
                skins.face("litter", places, add(tip, foot, -1), [shade] * 3)
    low, high = (-3.3, 0.02, 0.35), (-0.9, 0.86, 0.1)
    along = unit(add(high, low, -1))
    side = unit(cross(UP, along))
    half = 0.13, 0.02, steady.dist(low, high) / 2
    skins.box("boards", between(low, high, 0.5), (side, cross(along, side), along), half, "xXyYzZ", 2, (0.75, 0.9))
    return skins.patches()


def dung():
    outline = [(1.5, 0.9), (1.9, 0.0), (1.4, -1.0), (0.0, -1.25), (-1.4, -1.0), (-1.85, 0.1), (-1.3, 1.05), (0.1, 1.3)]
    solid = tapered("heap", outline, (-0.12, 0.8), 0.5, (0.0, 0.0), 3.0, UP)._replace(matter="Dung")
    sheet = "straw_and_hay"
    surfaces = {
        "dung": worn(sheet, (0.36, 0.325, 0.3), (0.49, 0.445, 0.41), "a winter's dung and its straw"),
        "litter": worn(sheet, (0.62, 0.56, 0.47), (0.85, 0.78, 0.66), "the straw that stands out of a dung heap"),
        "boards": BOARDS,
    }
    why = "a heap is one lump: it is crushed, never cut"
    near, far = dung_shape(solid, 11, 34, True), dung_shape(solid, 4, 12, False)
    return Prop("dung_1", -0.12, "resting", [solid], [], why, surfaces, near, [far])


# ---- The stacked logs ----

# The stack, m: it stands so deep in the mud.
LONG_M, DEEP_M, HIGH_M, SUNK_M = 3.0, 0.42, 1.25, 0.06
# The ends of five logs on the sheet `farm_wood`, m: the middle of each, and how far from it the wood reaches.
ENDS, END_M = [((0.16 + 0.321 * k, 3.04)) for k in range(5)], 0.135


def log(skins, rng, middle, half, whole):
    """A split log of a few sides about `middle`, x and y, its end to +z, and what one sees of its sides: all of
    them where it is `whole`, at the stack's end."""
    sides, turned = rng.choice((4, 4, 5, 6) if whole else (3, 4, 4, 5, 6)), rng.uniform(0, 2 * math.pi)
    front = DEEP_M / 2 + rng.uniform(-0.02, 0.035)
    back, dark = (-DEEP_M / 2, 0.8) if whole else (DEEP_M / 2 - 0.07, 0.35)
    turns = [turned + 2 * math.pi * k / sides for k in range(sides)]
    ways = [(steady.cos(a), steady.sin(a)) for a in turns]
    ring = [tuple(m + h * w * rng.uniform(0.92, 1.12) for m, h, w in zip(middle, half, way)) for way in ways]
    tone, (u, v), spun = rng.uniform(0.72, 1.0), rng.choice(ENDS), rng.uniform(0, 2 * math.pi)
    pictured = [(u + END_M * steady.cos(a + spun), v - END_M * steady.sin(a + spun)) for a in turns]
    for k in range(1, sides - 1):
        corners = 0, k, k + 1
        skins.face("ends", [(*ring[c], front) for c in corners], None, [tone] * 3, [pictured[c] for c in corners])
    for (x0, y0), (x1, y1) in zip(ring, [*ring[1:], ring[0]]):
        places = (x0, y0, back), (x1, y1, back), (x1, y1, front), (x0, y0, front)
        skins.face("sides", places, (0.0, 0.0, -1.0), [dark * tone] * 2 + [0.8 * tone] * 2)


def cordwood_shape(solids, rows, near):
    """The stack in so many rows of logs before a dark core; the far ones are larger and fewer."""
    rng = random.Random(4)
    strips = {"sides": BROWN_BOARD + GREY_BOARDS, "core": DARK_BOARD, "boards": BROWN_BOARD}
    skins = Skins(solids, strips, near)
    half = LONG_M / 2, (HIGH_M + SUNK_M) / 2, DEEP_M / 2
    for side in (-1, 1):
        # By halves, as the solids are, and behind the logs at the stack's end.
        core = half[0] / 2 - 0.04, half[1] - 0.03, half[2] - 0.03
        middle = side * core[0], half[1] - SUNK_M, -0.02
        skins.box("core", middle, AXES, core, "XzZY" if side > 0 else "xzZY", 0, (0.35, 0.35))
    highs = [rng.uniform(0.8, 1.2) for _ in range(rows)]
    y = -0.02
    for share in highs:
        # A row sinks a little into the one under it.
        high, x = share * 1.07 * HIGH_M / sum(highs), rng.uniform(0, 0.08) - half[0]
        while x < half[0] - 0.06:
            wide = min(high * rng.uniform(0.9, 1.35), half[0] + 0.08 - x)
            over = x + 0.97 * wide
            whole = x < 0.08 - half[0] or over >= half[0] - 0.06
            log(skins, rng, (x + wide / 2, y + high / 2), (wide / 2 * 1.04, high / 2 * 1.1), whole)
            x = over
        y += high / 1.07
    for z, x in ((0.09, 0.05), (-0.1, -0.06)):
        over = x, HIGH_M + 0.03 + 0.02 * (z > 0), z
        skins.box("boards", over, AXES, (half[0] + 0.08, 0.014, 0.13), "xXyYzZ", 0, (0.8, 0.9))
    return skins.patches()


def cordwood():
    solids = []
    # A finger apart, so that the two are two.
    for k, (west, east) in enumerate(((-LONG_M / 2, -0.004), (0.004, LONG_M / 2)), 1):
        foot = [(x, z * DEEP_M / 2) for x, z in ((west, 1), (east, 1), (east, -1), (west, -1))]
        about = (west + east) / 2, -DEEP_M / 2
        solids.append(tapered(f"stack {k}", foot, (-SUNK_M, HIGH_M), 0.94, about, 3.0, (0.0, 0.0, 1.0)))
    sheet = "farm_wood"
    surfaces = {
        "ends": worn(sheet, (0.84, 0.77, 0.68), (1.0, 0.95, 0.87), "split wood, one winter old"),
        "sides": worn(sheet, (0.72, 0.65, 0.57), (0.92, 0.85, 0.76), "the sides of split logs"),
        "core": worn(sheet, (0.3, 0.27, 0.24), (0.3, 0.27, 0.24), "the dark between stacked logs"),
        "boards": BOARDS,
    }
    why = "a stack of split logs is lumps: they are crushed to loose logs, never cut"
    near, *far = (cordwood_shape(solids, rows, rows == 11) for rows in (11, 6, 3))
    return Prop("cordwood_1", -SUNK_M, "resting", solids, [], why, surfaces, near, far)


# ---- The hives ----

# Each hive: how far along x it stands, which way it is turned, degrees, and what its box wears.
HIVES = ((-1.05, 4.0, "blue"), (0.0, -3.0, "boards"), (1.1, 7.0, "blue"))


def turned(x, deg):
    """The frame of a hive: its axes, and a place of it in the prop's."""
    sine, cosine = steady.sin(math.radians(deg)), steady.cos(math.radians(deg))
    axes = (cosine, 0.0, -sine), UP, (sine, 0.0, cosine)

    def at(*place):
        out = (x, 0.0, 0.0)
        for axis, far in zip(axes, place):
            out = add(out, axis, far)
        return out

    return axes, at


def hive_shape(solids, near):
    """A box on four legs under a low gable."""
    skins = Skins(solids, {"blue": BLUE_BOARD, "boards": GREY_BOARDS, "way in": DARK_BOARD}, near)
    for x, deg, wears in HIVES:
        axes, at = turned(x, deg)

        def box(surface, middle, half, faces, grain, shades, lies=axes):
            skins.box(surface, at(*middle), lies, half, faces, grain, shades)

        box(wears, (0.0, 0.5, 0.0), (0.23, 0.3, 0.21), "xXyzZ", 0, (0.85, 0.95))
        for z in (0.21, -0.21):
            gable = [at(-0.23, 0.8, z), at(0.23, 0.8, z), at(0.0, 0.92, z)]
            skins.face(wears, gable if z > 0 else gable[::-1], axes[0], [0.9] * 3)
        for side in (1, -1):
            down = unit(add(tuple(side * v for v in axes[0]), UP, -0.45))
            roof = down, cross(axes[2], down), axes[2]
            box("boards", (side * 0.155, 0.88, 0.0), (0.18, 0.014, 0.28), "xXyYzZ", 2, (0.9, 0.8), roof)
        if near:
            for leg in ((-0.19, -0.17), (-0.19, 0.17), (0.19, -0.17), (0.19, 0.17)):
                box("boards", (leg[0], 0.08, leg[1]), (0.025, 0.14, 0.025), "xXzZ", 1, (0.6, 0.6))
            box("boards", (0.0, 0.24, 0.27), (0.17, 0.012, 0.07), "xXyYZ", 0, (0.9, 0.9))
            box("boards", (0.0, 0.55, 0.0), (0.245, 0.014, 0.225), "xXyYzZ", 0, (0.8, 0.8))
            box("way in", (0.0, 0.275, 0.212), (0.09, 0.012, 0.002), "Z", 0, (0.2, 0.2))
    return skins.patches()


def hives():
    solids, corners = [], ((-0.24, 0.22), (0.24, 0.22), (0.24, -0.22), (-0.24, -0.22))
    for k, (x, deg, _) in enumerate(HIVES, 1):
        _, at = turned(x, deg)
        outlines = ([at(a, y, b) for a, b in corners] for y in (-0.05, 0.86))
        solids.append(prism(f"hive {k}", *outlines, 3.0, UP)._replace(matter="Boarding"))
    surfaces = {
        "blue": worn("farm_wood", (0.8, 0.8, 0.78), (1.0, 1.0, 1.0), "a hive's blue paint, old"),
        "way in": worn("farm_wood", (0.3, 0.27, 0.24), (0.3, 0.27, 0.24), "the way into a hive"),
        "boards": BOARDS,
    }
    near, far = hive_shape(solids, True), hive_shape(solids, False)
    return Prop("hives_1", -0.05, "resting", solids, [], "a hive goes over whole", surfaces, near, [far])


if __name__ == "__main__":
    sys.exit(drawn.main([dung(), cordwood(), hives()], SCRIPT))
