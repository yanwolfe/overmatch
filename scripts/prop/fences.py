#!/usr/bin/env python3
"""A village's fences, in panels 2.5 m long: `wattle_1`, rods woven between stakes, and `wattle_2`, broken
down at one end; `stakes_1`, split stakes on two rails, and `stakes_2`, which leans to the street; and the
gate of the second fence, left open: `stakes_gate_1`, the leaf on its post, and `stakes_gate_post_1`, the
post it shuts against, which nothing joins to it. Both stand about the middle of the opening.

    python3 scripts/prop/fences.py [--check]

writes their solids and what is drawn of them (`drawn.py`); `--check` compares instead and exits 1 where a
file is not what this writes. Then the construction bake cuts them.

A panel runs along z, and the street lies toward +x. Its solid is one thin web, uncut: a panel goes down
whole and lies flat. The web stops shot and hull where the drawn wood has gaps. What is drawn reaches a
little way into the ground, so that no gap opens under a panel on a slope.
"""

import math
import random
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Look, Patch, Prop, add, leaning, log, prism, round_as, strip, tube  # noqa: E402

SCRIPT = "scripts/prop/fences.py"
UP = (0.0, 1.0, 0.0)

# A panel, m: a centimetre short of 2.5, so that two in a row do not touch. The web is as thick as a split
# stake, and as deep as the stakes are driven.
LONG_M, WEB_THICK_M, FOOT_M = 2.49, 0.03, -0.45
# How far rods and rails reach past the web, m, so that no slit shows between two panels.
PAST_M = 0.02
WHOLE = "a panel goes down whole and lies flat under a track"

# The woven fence, m: five stakes, one of them left long, thin sticks set between them, and rods as thick
# as a thumb, half a dozen to a drawn band.
STAKES_AT_M, STAKE_THICK_M = (-1.0, -0.5, 0.0, 0.5, 1.0), 0.05
STAKE_TOP_M, LONG_TOP_M = (1.24, 1.46), (1.6, 1.9)
STICKS, STICK_THICK_M, STICK_TOP_M = 3, 0.024, (1.3, 1.75)
WEAVE_FROM_M, WEAVE_TO_M, BANDS, BAND_M = -0.14, 1.2, 9, 0.165
# Its picture (`scripts/visuals/woven_rods.py`), m: across it so many lays of rods, each a band wide, then
# plain bark; and how far it runs.
LAYS, BARK_M, PICTURE_LONG_M = 4, 0.18, 2.0
# Single rods stick out where a panel ends, and over its top: how many at each, how long and thick, m.
ENDS, OVER, ROD_M, ROD_THICK_M = 6, 5, (0.05, 0.15), 0.026
# How far a band stands off the middle where it passes a stake, and how far it strays in height.
BOW_M, STRAY_M = 0.034, 0.014
# The share of that at a panel's two ends: unlike, so that where two panels meet no band lies in another.
END_BOWS = (0.1, 0.55)
# A band is a bundle, not a board: its edges are lit as if they turned away by this much, degrees.
ROUND_DEG = 22
# Where the broken one's bands end, and how high it still is there and at its far end.
BROKEN_FROM_M, BROKEN_TO_M = 0.1, 0.62

# The stake fence, m: split stakes, no two alike, on two rails and one post a panel.
SPLITS, SPLIT_THICK_M, SPLIT_TOP_M = 14, 0.1, (0.98, 1.18)
RAILS_AT_M, RAIL_THICK_M, POST_TOP_M = (0.34, 0.84), 0.065, 1.02
LEANS_DEG = 9.0

# The gate, m: the posts' thickness, six of which they stand deep, and what a cart needs between them.
GATE_POST_M, GATE_POST_TOP_M, OPENING_M = 0.14, 1.45, 3.0
LEAF_LONG_M, LEAF_FROM_M, LEAF_TO_M, LEAF_SAGS_M = 2.75, 0.2, 1.12, 0.09
# How far it stands open, degrees.
OPEN_DEG = 76

WOVEN = Look(
    "constructions/woven_rods/woven_rods",
    ((0.72, 0.66, 0.58), "Taste", "woven rods at the ground: damp, with mud splashed on them"),
    ((1.0, 1.0, 1.0), "Taste", "woven rods: as their picture is"),
)
SPLIT = Look(
    "constructions/wood_planks_grey/wood_planks_grey",
    ((0.70, 0.66, 0.60), "Taste", "a stake at the ground: damp, with mud splashed on it"),
    ((1.0, 1.0, 1.0), "Taste", "split stakes: weathered grey, as their pack is"),
)


def web(near_top_m, far_top_m):
    """The one solid of a panel, its top running straight from one height to another along z."""
    x, z = WEB_THICK_M / 2, LONG_M / 2
    around = ((-x, -z), (-x, z), (x, z), (x, -z))
    foot = [(a, FOOT_M, b) for a, b in around]
    top = [(a, near_top_m if b < 0 else far_top_m, b) for a, b in around]
    return prism("web", foot, top, LONG_M, (0.0, 0.0, 1.0))


# ---- Woven ----


#: A point of the web, which all that is woven goes with.
HELD = (0.0, 0.3, 0.0)


def band(k, spine, lay, dice):
    """One bundle of rods along `spine`, as a strip whose picture, the `lay`-th, shows them side by side."""
    flat = strip(f"rods {k}", None, spine, UP, [BAND_M] * len(spine))
    lean, start = math.tan(math.radians(ROUND_DEG)), PICTURE_LONG_M * dice.random()
    corners = []
    for number, (at, normal, (_, down)) in enumerate(flat.corners):
        side = number % 2
        turned = drawn.unit(add(normal, UP, (2 * side - 1) * lean))
        corners.append((at, turned, (BAND_M * (lay + side), down + start)))
    return flat._replace(corners=corners, held=HELD)


def barked(patch, dice):
    """A round limb in the picture's plain bark, whatever is wider than that bark drawn together."""
    across = [corner[2][0] for corner in patch.corners]
    low, wide = min(across), max(across) - min(across)
    room, start = BARK_M - 0.02, PICTURE_LONG_M * dice.random()
    corners = [
        (at, normal, (LAYS * BAND_M + 0.01 + (u - low) * min(1.0, room / wide), v + start))
        for at, normal, (u, v) in patch.corners
    ]
    return patch._replace(corners=corners)


def rod_ends(broken, breaks, dice):
    """The single rods that stick out of a panel: at both its ends, where one fence of panels would else show
    a ruled line, over its top, and where the broken one's bands end, `breaks`."""
    z, roots = LONG_M / 2, []
    for end in (-1, 1):
        for k in range(ENDS):
            y = WEAVE_FROM_M + 0.2 + (k + dice.random()) * (WEAVE_TO_M - WEAVE_FROM_M - 0.24) / ENDS
            if not (broken and end == 1 and y > BROKEN_TO_M - 0.05):
                roots.append(((dice.choice((-1, 1)) * BOW_M * 0.7, y, end * (z - 0.03)), end))
    for k in range(OVER):
        at = (k + dice.random()) * LONG_M / OVER - z
        if not (broken and at > BROKEN_FROM_M - 0.1):
            roots.append(((0.0, WEAVE_TO_M - 0.02, at), 0))
    roots += [(at, 1) for at in breaks]
    for at, end in roots:
        long = dice.uniform(*ROD_M)
        way = end or dice.choice((-1, 1))
        rise = dice.uniform(0.25, 0.6) if end == 0 else dice.uniform(-0.3, 0.2)
        out = drawn.unit((math.copysign(dice.uniform(0.15, 0.5), at[0] or dice.choice((-1, 1))), rise, way))
        radii = [ROD_THICK_M / 2 * round_as(3), ROD_THICK_M / 3]
        cut = drawn.unit(add(out, UP, dice.uniform(-0.8, 0.8)))
        spine = [at, add(at, out, long + 0.03)]
        yield barked(tube("rod ends", HELD, spine, radii, 3, dice.random() * 6, cut), dice)


def weave(broken, dice):
    pitch = (WEAVE_TO_M - WEAVE_FROM_M - BAND_M) / (BANDS - 1)
    ends = -LONG_M / 2 - PAST_M, LONG_M / 2 + PAST_M
    lay = dice.randrange(LAYS)
    for k in range(BANDS):
        # Never the same rods twice in a row.
        lay = (lay + dice.randrange(1, LAYS)) % LAYS
        y = WEAVE_FROM_M + BAND_M / 2 + k * pitch
        spine = []
        for i, z in enumerate((ends[0], *STAKES_AT_M, ends[1])):
            side = 1 if (i + k) % 2 == 0 else -1
            bow = side * BOW_M * (END_BOWS[ends.index(z)] if z in ends else 1.0)
            spine.append((bow, y + dice.gauss(0, STRAY_M), z))
        if broken:
            # Under a line from the top where it broke to the height that is left at the end.
            share = (WEAVE_TO_M - y) / (WEAVE_TO_M - BROKEN_TO_M)
            last = BROKEN_FROM_M + share * (ends[1] - BROKEN_FROM_M) + dice.uniform(-0.12, 0.12)
            if last < ends[1]:
                spine = snapped(spine, last)
        yield band(k, spine, lay, dice)


def snapped(spine, last):
    """The spine as far as z = `last`, its end hanging."""
    kept = [at for at in spine if at[2] < last - 0.08]
    after = spine[len(kept)]
    share = (last - kept[-1][2]) / (after[2] - kept[-1][2])
    end = drawn.between(kept[-1], after, share)
    return [*kept, (end[0] * 1.6, end[1] - 0.07, end[2])]


def woven(id_, broken):
    dice = random.Random(id_)
    bands = list(weave(broken, dice))
    near, far = list(bands), []
    left_m = BROKEN_TO_M if broken else WEAVE_TO_M
    long = dice.randrange(len(STAKES_AT_M) - 1)
    uprights = [(z, STAKE_THICK_M, LONG_TOP_M if i == long else STAKE_TOP_M) for i, z in enumerate(STAKES_AT_M)]
    for between in dice.sample(range(len(STAKES_AT_M) - 1), STICKS):
        uprights.append((STAKES_AT_M[between] + dice.uniform(0.15, 0.35), STICK_THICK_M, STICK_TOP_M))
    for i, (z, thick, tops) in enumerate(uprights):
        short = 0.3 if broken and z >= STAKES_AT_M[-2] else 0.0
        stray = 0.03 if thick == STAKE_THICK_M else 0.08
        top = (dice.gauss(0, stray), dice.uniform(*tops) - short, z + dice.gauss(0, stray))
        foot = (0.0, -0.3, z)
        cut = drawn.unit((dice.uniform(-1, 1), 1.0, dice.uniform(-1, 1)))
        radii = [thick / 2 * round_as(3), thick / 2]
        held = (0.0, 0.1, z)
        near.append(barked(tube(f"stake {i}", held, [foot, top], radii, 3, dice.random(), cut), dice))
        far.append(barked(strip(f"stake {i}", None, [(0.0, 0.5, z), top], (0.0, 0.0, 1.0), [thick] * 2), dice))
    breaks = [drawn.between(*(corner[0] for corner in one.corners[-2:]), 0.5) for one in bands]
    breaks = [at for at in breaks if at[2] < LONG_M / 2 - 0.05]
    near.append(drawn.joined("rod ends", HELD, list(rod_ends(broken, breaks, dice))))
    far.append(sheet(left_m if broken else None))
    return Prop(id_, FOOT_M, "staked_in_mud", [web(WEAVE_TO_M, left_m)], [], WHOLE, WOVEN, near, far)


def sheet(left_m):
    """The whole weave as one flat face, under all the lays of the picture. A broken one falls from its
    break to `left_m`."""
    z = LONG_M / 2
    line = [(-z, WEAVE_TO_M), *([(BROKEN_FROM_M, WEAVE_TO_M)] if left_m else []), (z, left_m or WEAVE_TO_M)]
    corners, triangles = [], []
    for at, top in line:
        for y in (WEAVE_FROM_M, top):
            across = LAYS * BAND_M * (y - WEAVE_FROM_M) / (WEAVE_TO_M - WEAVE_FROM_M)
            corners.append(((0.0, y, at), (1.0, 0.0, 0.0), (across, z - at)))
    for i in range(len(line) - 1):
        a = 2 * i
        triangles += [(a, a + 1, a + 3), (a, a + 3, a + 2)]
    facing = drawn.cross(add(corners[1][0], corners[0][0], -1), add(corners[3][0], corners[0][0], -1))
    if facing[0] < 0:
        triangles = [(a, c, b) for a, b, c in triangles]
    return Patch("weave", None, corners, triangles, 2 * BOW_M)


# ---- Split stakes ----


def split(k, z, dice, ground_m=-0.1, tops_m=SPLIT_TOP_M, x=0.012):
    """One split stake: three-sided, thinner toward its top, cut off at a slant."""
    top = (x + dice.gauss(0, 0.012), dice.uniform(*tops_m), z + dice.gauss(0, 0.022))
    cut = drawn.unit((dice.uniform(-0.5, 0.5), 1.0, dice.choice((-1, 1)) * dice.uniform(0.3, 1.4)))
    thick = SPLIT_THICK_M * dice.uniform(0.85, 1.2)
    radii = [thick / 2, thick * 0.42]
    return tube(f"stake {k}", (0.0, 0.3, z), [(x, ground_m, z), top], radii, 3, dice.random() * 6, cut)


def flat(patch):
    """A round limb as the one strip that is left of it far away, as thick."""
    middles = []
    sides = len([c for c in patch.corners if c[2][1] == patch.corners[0][2][1]])
    for ring in (patch.corners[: sides - 1], patch.corners[sides : 2 * sides - 1]):
        middles.append(tuple(sum(c[0][i] for c in ring) / len(ring) for i in range(3)))
    return strip(patch.limb, None, middles, (0.0, 0.0, 1.0), [patch.thickness_m * 0.85] * 2)


def rails(from_z, to_z, at_m, x, dice):
    for k, y in enumerate(at_m):
        ends = [(x, y + dice.gauss(0, 0.02), z) for z in (from_z, to_z)]
        yield tube(f"rail {k}", (0.0, y, 0.0), ends, [RAIL_THICK_M / 2] * 2, 3, 0.4)


def rail_strips(near):
    for rail in near:
        ends = [drawn.between(rail.corners[i][0], rail.corners[i + 1][0], 0.5) for i in (0, 4)]
        yield strip(rail.limb, None, ends, UP, [RAIL_THICK_M * 0.85] * 2)


def staked(id_, gone, deg):
    """A panel of the stake fence, without the stakes `gone`, leaning so far to the street."""
    dice = random.Random(id_)
    pitch, z = LONG_M / SPLITS, LONG_M / 2
    stakes = [split(k, (k + 0.5) * pitch - z, dice) for k in range(SPLITS)]
    stakes = [one for k, one in enumerate(stakes) if k not in gone]
    held = list(rails(-z - PAST_M, z + PAST_M, RAILS_AT_M, -0.045, dice))
    top = (-0.1, POST_TOP_M, 0.09)
    cut = drawn.unit((-0.4, 1.0, 0.0))
    post = tube("post", (0.0, 0.1, 0.0), [(-0.1, -0.3, 0.09), top], [0.055, 0.05], 4, 0.3, cut)
    near = [*stakes, *held, post]
    far = [*(flat(one) for one in (*stakes, post)), *rail_strips(held)]
    height = sum(SPLIT_TOP_M) / 2
    prop = Prop(id_, FOOT_M, "staked_in_mud", [web(height, height)], [], WHOLE, SPLIT, near, far)
    return leaning(prop, math.tan(math.radians(deg)), 0.0)


# ---- The gate ----


#: How deep the gate's posts stand, m, and how far each from the middle of the opening.
GATE_FOOT_M, GATE_POST_AT_M = -6 * GATE_POST_M, (OPENING_M + GATE_POST_M) / 2


def gate_post(z):
    """A post of the gate, and what is drawn of it."""
    ends = (0.0, GATE_FOOT_M, z), (0.0, GATE_POST_TOP_M, z)
    solid = log("post", *ends, GATE_POST_M, GATE_POST_M, LONG_M)
    cut = drawn.unit((0.5, 1.0, 0.0))
    spine = [(0.0, -0.3, z), (0.0, GATE_POST_TOP_M, z)]
    return solid, tube("post", "post", spine, [GATE_POST_M / 2 * round_as(6)] * 2, 6, 0.0, cut)


def shut_post(id_):
    """The post that the gate shuts against."""
    solid, skin = gate_post(-GATE_POST_AT_M)
    far = [skin._replace(held=None)]
    return Prop(id_, GATE_FOOT_M, "dug_in_mud", [solid], [], WHOLE, SPLIT, [skin], far)


def gate(id_):
    """The leaf, open into the yard and sagging, and the post it hangs from."""
    dice, at = random.Random(id_), GATE_POST_AT_M
    post, skin = gate_post(at)
    turned = math.radians(90 - OPEN_DEG)
    way = (-math.cos(turned), 0.0, -math.sin(turned))
    # Its end lies flat against the post's side toward the yard.
    face = -max(out for normal, out in post.planes() if normal[0] < -0.99)
    half = WEB_THICK_M / 2

    def leaf_at(along, up_share, aside=0.0):
        sag = LEAF_SAGS_M * along / LEAF_LONG_M
        y = LEAF_FROM_M + up_share * (LEAF_TO_M - LEAF_FROM_M) - sag
        return add((face, y, at + aside), way, along)

    ends = ((0.0, -half), (LEAF_LONG_M, -half), (LEAF_LONG_M, half), (0.0, half))
    foot, top = ([leaf_at(along, share, aside) for along, aside in ends] for share in (0.0, 1.0))
    grain = add(leaf_at(LEAF_LONG_M, 0.0), leaf_at(0.0, 0.0), -1)
    leaf = prism("leaf", foot, top, LONG_M, grain)

    near = [skin]
    hung = leaf_at(LEAF_LONG_M / 2, 0.5)
    bars = [(0.05, 0.14, LEAF_LONG_M, 0.14), (0.05, 0.86, LEAF_LONG_M, 0.86), (0.1, 0.16, 2.6, 0.84)]
    for k, (a, low, b, high) in enumerate(bars):
        spine = [leaf_at(a, low, -0.035), leaf_at(b, high, -0.035)]
        near.append(tube(f"bar {k}", hung, spine, [0.032] * 2, 3, 0.4))
    count = 11
    for k in range(count):
        along = 0.14 + k * (LEAF_LONG_M - 0.24) / (count - 1)
        low, high = leaf_at(along, 0.0, 0.02), leaf_at(along + dice.gauss(0, 0.02), 1.0, 0.02)
        high = add(high, UP, dice.uniform(-0.07, 0.07))
        cut = drawn.unit((dice.uniform(-1, 1), 1.0, 0.0))
        thick = SPLIT_THICK_M * dice.uniform(0.8, 1.05)
        near.append(tube(f"stake {k}", hung, [low, high], [thick / 2] * 2, 3, dice.random() * 6, cut))
    far = [flat_toward(one, drawn.unit(drawn.cross(UP, way)), way) for one in near[1:]]
    far.append(skin._replace(held=None))
    joins = [("leaf", "post", "post_foot_nailed")]
    return Prop(id_, GATE_FOOT_M, "dug_in_mud", [post, leaf], joins, WHOLE, SPLIT, near, far)


def flat_toward(patch, normal, way):
    """A limb of the leaf as one strip that faces along `normal`."""
    ring = 4
    ends = []
    for first in (0, ring):
        points = [c[0] for c in patch.corners[first : first + ring - 1]]
        ends.append(tuple(sum(p[i] for p in points) / len(points) for i in range(3)))
    across = drawn.unit(drawn.cross(add(ends[1], ends[0], -1), normal))
    return strip(patch.limb, None, ends, across, [patch.thickness_m * 0.85] * 2)


def fences():
    return (
        woven("wattle_1", broken=False),
        woven("wattle_2", broken=True),
        staked("stakes_1", (), 0.0),
        staked("stakes_2", (4,), LEANS_DEG),
        gate("stakes_gate_1"),
        shut_post("stakes_gate_post_1"),
    )


if __name__ == "__main__":
    sys.exit(drawn.main(fences(), SCRIPT))
