#!/usr/bin/env python3
"""A village's fences, in panels 2.5 m long: `wattle_1`, rods woven between stakes, and `wattle_2`, broken
down at one end; `stakes_1`, split stakes on two rails, and `stakes_2`, which leans to the street; and the
gate of the second fence, left open: `stakes_gate_1`, the leaf on its post, and `stakes_gate_post_1`, the
post it shuts against, which nothing joins to it. Both stand about the middle of the opening.

    python3 scripts/prop/fences.py [--check]

writes them, as `drawn.py` says, which also says what `--check` does.

A panel runs along z, and the street lies toward +x. Its solid is a thin web, which stops shot and hull where
the drawn wood has gaps, parted half way between its stakes, where rods snap: each piece goes with the stakes
in it, and the rods or rails that cross from one to the next hold them together (`attachments.ron`). What is
drawn reaches a little way into the ground, so that no gap opens under a panel on a slope.
"""

import math
import random
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Look, Prop, add, leaning, log, prism, round_as, strip, tube  # noqa: E402

SCRIPT = "scripts/prop/fences.py"
UP = (0.0, 1.0, 0.0)

# A panel, m: a centimetre short of 2.5, so that two in a row do not touch. The web is as thick as a stake
# panel's wood spread over it (DERIVED; a woven one's would be half that), and as deep as what is driven in.
LONG_M, WEB_THICK_M, FOOT_M = 2.49, 0.03, -0.45
# How far rods and rails reach past the web, m, so that no slit shows between two panels.
PAST_M = 0.02
PIECE_WHY = "a piece goes whole: a stake and the rods round it, or the stakes between two breaks of their rails"
GATE_WHY = "a post and a gate's leaf go whole"

# The woven fence, m: five stakes, one of them left long, thin sticks set between them, and rods as thick
# as a thumb, half a dozen to a drawn band.
STAKES_AT_M, STAKE_THICK_M = (-1.0, -0.5, 0.0, 0.5, 1.0), 0.05
RODS_PART_AT_M = (-0.75, -0.25, 0.25, 0.75)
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
# Where a band parts, its rods snap at unlike lengths, m: how far off the middle between two stakes the band
# does, how much further one rod reaches than another, and how many corners say so. A band that ends no further
# past there than a rod can reach is not parted. At this share of the places a single rod reaches across from
# either side, rooted so far back.
PARTS_OFF_M, PARTS_BY_M, CORNERS = 0.07, 0.075, 6
STUB_M = PARTS_OFF_M + PARTS_BY_M + 0.005
CROSS, ROOTED_M = 0.25, 0.09
# Where the broken one's bands end, and how high it still is there and at its far end.
BROKEN_FROM_M, BROKEN_TO_M = 0.1, 0.62

# The stake fence, m: split stakes, no two alike, on two rails and one post a panel, which alone is driven in.
SPLITS, SPLIT_THICK_M, SPLIT_TOP_M, SPLIT_FOOT_M = 14, 0.1, (0.98, 1.18), -0.1
RAILS_AT_M, RAIL_THICK_M, POST_TOP_M = (0.34, 0.84), 0.065, 1.02
LEANS_DEG = 9.0
# Its rails part between these stakes and the ones before them, along a slant so steep, off the middle by so
# much, m.
RAILS_PART_AT, RAIL_SLANT, RAIL_PARTS_OFF_M = (3, 7, 11), (1.4, 2.2), 0.05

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


def web(near_top_m, far_top_m, parts_at_m, by, feet_m):
    """The solids of a panel, its top running straight from one height to another along z, parted at each z of
    `parts_at_m`; and their joins, each held as the attachment `by` holds. The ground holds those of `feet_m`,
    where each begins, that begin at `FOOT_M`."""
    x, ends = WEB_THICK_M / 2, (-LONG_M / 2, *parts_at_m, LONG_M / 2)
    solids = []
    for number, (near, far, foot_m) in enumerate(zip(ends, ends[1:], feet_m), 1):
        around = ((-x, near), (-x, far), (x, far), (x, near))
        foot = [(a, foot_m, z) for a, z in around]
        top = [(a, near_top_m + (far_top_m - near_top_m) * (z / LONG_M + 0.5), z) for a, z in around]
        solids.append(prism(f"web {number}", foot, top, far - near, (0.0, 0.0, 1.0)))
    return solids, [(a.name, b.name, by) for a, b in zip(solids, solids[1:])]


def held_at(z, parts_at_m):
    """A point of the piece of the web at `z`, for what goes with it."""
    ends = (-LONG_M / 2, *parts_at_m, LONG_M / 2)
    near = max(end for end in ends[:-1] if end <= z or end == ends[0])
    return 0.0, 0.3, (near + ends[ends.index(near) + 1]) / 2


# ---- Woven ----


def band(k, spine, lay, dice, breaks):
    """One bundle of rods along `spine`, as strips whose picture, the `lay`-th, shows them side by side: one for
    each piece of the web it reaches. Two of them share the uneven edge at which `breaks` parts them; and the
    middles of those edges."""
    flat = strip(f"rods {k}", None, spine, UP, [BAND_M] * len(spine))
    lean, start = math.tan(math.radians(ROUND_DEG)), PICTURE_LONG_M * dice.random()
    corners = []
    for number, (at, normal, (_, down)) in enumerate(flat.corners[: 2 * len(spine)]):
        side = number % 2
        turned = drawn.unit(add(normal, UP, (2 * side - 1) * lean))
        corners.append((at, turned, (BAND_M * (lay + side), down + start)))
    pieces, edges = [], [corners[:2]]
    for low in range(2, len(corners), 2):
        near, far = corners[low - 2 : low], corners[low : low + 2]
        for at in RODS_PART_AT_M:
            if near[0][0][2] < at < far[0][0][2] - STUB_M:
                parted = uneven(near, far, at, breaks)
                pieces.append([*edges, parted])
                edges = [parted]
        edges.append(far)
    pieces.append(edges)
    # The second edge of each lies at its stake, or where the band ends before one.
    helds = [held_at(edges[1][0][0][2], RODS_PART_AT_M) for edges in pieces]
    patches = [
        drawn.both_sides(f"rods {k}", held, *filled(edges), flat.thickness_m) for held, edges in zip(helds, pieces)
    ]
    return patches, [edges[-1][CORNERS // 2][0] for edges in pieces[:-1]]


def uneven(near, far, at_m, breaks):
    """Where the rods between two edges of a band part about z = `at_m`."""
    at_m += breaks.uniform(-PARTS_OFF_M, PARTS_OFF_M)
    from_m, to_m, edge = near[0][0][2], far[0][0][2], []
    for k in range(CORNERS):
        across = k / (CORNERS - 1)
        if 0 < across < 1:
            across += breaks.uniform(-0.3, 0.3) / (CORNERS - 1)
        along = (at_m + breaks.uniform(-PARTS_BY_M, PARTS_BY_M) - from_m) / (to_m - from_m)
        ends = [[drawn.between(*pair, across) for pair in zip(*side)] for side in (near, far)]
        at, normal, uv = (drawn.between(*pair, along) for pair in zip(*ends))
        edge.append((at, drawn.unit(normal), uv))
    return edge


def filled(edges):
    """The corners of `edges` across a band, each from low to high, and the triangles between them."""
    corners, triangles = [], []
    for near, far in zip(edges, edges[1:]):
        ring = [*near, *reversed(far)]
        triangles += [tuple(len(corners) + k for k in face) for face in cut_up([uv for _, _, uv in ring])]
        corners += ring
    return corners, triangles


def cut_up(ring):
    """The triangles of an outline with no holes, by cutting off one corner after another."""

    def turn(a, b, c):
        (ax, ay), (bx, by), (cx, cy) = (ring[k] for k in (a, b, c))
        return (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)

    left, triangles = list(range(len(ring))), []
    way = math.copysign(1, sum(turn(0, k, k + 1) for k in range(1, len(ring) - 1)))

    def comes_off(i):
        a, b, c = left[i - 1], left[i], left[(i + 1) % len(left)]
        rest = [k for k in left if k not in (a, b, c)]
        inside = (min(way * turn(*side, k) for side in ((a, b), (b, c), (c, a))) >= 0 for k in rest)
        return way * turn(a, b, c) > 0 and not any(inside)

    while len(left) > 2:
        i = next(i for i in range(len(left)) if comes_off(i))
        triangles.append((left[i - 1], left[i], left[(i + 1) % len(left)]))
        del left[i]
    return triangles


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


def rod_ends(broken, ends, dice):
    """The single rods that stick out of a panel: at both its ends, where one fence of panels would else show a
    ruled line, over its top, and where the broken one's bands end, `ends`."""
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
    roots += [(at, 1) for at in ends]
    return [rod(at, end, dice) for at, end in roots]


def rod(at, end, dice, aside=(0.15, 0.5)):
    """A single rod that sticks out at `at`, `aside` and toward -z or +z as `end` says, or over the top at 0."""
    long = dice.uniform(*ROD_M)
    way = end or dice.choice((-1, 1))
    rise = dice.uniform(0.25, 0.6) if end == 0 else dice.uniform(-0.3, 0.2)
    out = drawn.unit((math.copysign(dice.uniform(*aside), at[0] or dice.choice((-1, 1))), rise, way))
    radii = [ROD_THICK_M / 2 * round_as(3), ROD_THICK_M / 3]
    cut = drawn.unit(add(out, UP, dice.uniform(-0.8, 0.8)))
    return barked(tube("rod ends", None, [at, add(at, out, long + 0.03)], radii, 3, dice.random() * 6, cut), dice)


def weave(broken, dice, breaks):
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
        yield band(k, spine, lay, dice, breaks)


def snapped(spine, last):
    """The spine as far as z = `last`, its end hanging."""
    kept = [at for at in spine if at[2] < last - 0.08]
    after = spine[len(kept)]
    share = (last - kept[-1][2]) / (after[2] - kept[-1][2])
    end = drawn.between(kept[-1], after, share)
    return [*kept, (end[0] * 1.6, end[1] - 0.07, end[2])]


def woven(id_, broken):
    # What parts it has dice of its own, so that a panel stands as it did whatever they say.
    dice, breaks = random.Random(id_), random.Random(f"{id_} parts")
    bands, parted = zip(*weave(broken, dice, breaks))
    near, far = [patch for patches in bands for patch in patches], []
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
        held = held_at(z, RODS_PART_AT_M)
        near.append(barked(tube(f"stake {i}", held, [foot, top], radii, 3, dice.random(), cut), dice))
        far.append(barked(strip(f"stake {i}", None, [(0.0, 0.5, z), top], (0.0, 0.0, 1.0), [thick] * 2), dice))
    ends = [drawn.between(*(corner[0] for corner in patches[-1].corners[-2:]), 0.5) for patches in bands]
    rods = rod_ends(broken, [at for at in ends if at[2] < LONG_M / 2 - 0.05], dice)
    for at in (at for places in parted for at in places):
        for way in (-1, 1):
            if breaks.random() < CROSS:
                one = rod(add(at, (0.0, 0.0, -way * ROOTED_M)), way, breaks, (0.05, 0.2))
                # The edge strays: its rod goes with the piece on the root's side of where the web parts.
                parts_at = min(RODS_PART_AT_M, key=lambda z: abs(z - at[2]))
                rods.append(one._replace(held=held_at(parts_at - way * ROOTED_M, RODS_PART_AT_M)))
    by_piece = {}
    for one in rods:
        held = one.held or held_at(one.corners[0][0][2], RODS_PART_AT_M)
        by_piece.setdefault(held, []).append(one._replace(held=None))
    near += [drawn.joined("rod ends", held, rods) for held, rods in sorted(by_piece.items())]
    far.append(sheet(left_m if broken else None))
    solids, joins = web(WEAVE_TO_M, left_m, RODS_PART_AT_M, "woven_rods", [FOOT_M] * len(STAKES_AT_M))
    return Prop(id_, FOOT_M, "staked_in_mud", solids, joins, PIECE_WHY, WOVEN, near, far)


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
    return drawn.both_sides("weave", None, corners, triangles, 2 * BOW_M)


# ---- Split stakes ----


def split(k, z, dice):
    """One split stake: three-sided, thinner toward its top, cut off at a slant."""
    x = 0.012
    top = (x + dice.gauss(0, 0.012), dice.uniform(*SPLIT_TOP_M), z + dice.gauss(0, 0.022))
    cut = drawn.unit((dice.uniform(-0.5, 0.5), 1.0, dice.choice((-1, 1)) * dice.uniform(0.3, 1.4)))
    thick = SPLIT_THICK_M * dice.uniform(0.85, 1.2)
    radii = [thick / 2, thick * 0.42]
    return tube(f"stake {k}", (0.0, 0.3, z), [(x, SPLIT_FOOT_M, z), top], radii, 3, dice.random() * 6, cut)


def flat(patch, across=(0.0, 0.0, 1.0)):
    """A round limb of one length as the strip that is left of it far away, as thick."""
    down = [corner[2][1] for corner in patch.corners]
    # The corners of its first ring lie level in the picture, the last of them on the first.
    ring = next(k for k, at in enumerate(down) if at != down[0])
    middles = []
    for first in (0, ring):
        places = [corner[0] for corner in patch.corners[first : first + ring - 1]]
        middles.append(tuple(sum(place[i] for place in places) / len(places) for i in range(3)))
    return strip(patch.limb, None, middles, across, [patch.thickness_m * 0.85] * 2)


def rails(from_z, to_z, at_m, x, dice):
    for k, y in enumerate(at_m):
        ends = [(x, y + dice.gauss(0, 0.02), z) for z in (from_z, to_z)]
        yield tube(f"rail {k}", None, ends, [RAIL_THICK_M / 2] * 2, 3, 0.4)


def broken_rail(k, rail, parts_at_m, breaks):
    """The lengths of a rail between the places where it parts, each on a slant that two of them share."""
    # A tube's rings are as long as its sides and one more, and its picture runs down from 0.
    first, last = (
        tuple(sum(one[0][i] for one in ring[:3]) / 3 for i in range(3))
        for ring in (rail.corners[:4], rail.corners[4:8])
    )
    lengths, near, foot_cut = [], first, None
    for z in (*parts_at_m, None):
        far, cut = last, None
        if z is not None:
            z += breaks.uniform(-RAIL_PARTS_OFF_M, RAIL_PARTS_OFF_M)
            far = drawn.between(first, last, (z - first[2]) / (last[2] - first[2]))
            steep = breaks.choice((-1, 1)) * breaks.uniform(*RAIL_SLANT)
            cut = drawn.unit((breaks.uniform(-0.6, 0.6), steep, 1.0))
        held = held_at((near[2] + far[2]) / 2, parts_at_m)
        one = tube(f"rail {k}", held, [near, far], [RAIL_THICK_M / 2] * 2, 3, 0.4, cut, foot_cut)
        down = math.dist(first, near)
        lengths.append(one._replace(corners=[(at, n, (u, v - down)) for at, n, (u, v) in one.corners]))
        near, foot_cut = far, cut and tuple(-n for n in cut)
    return lengths


def staked(id_, gone, deg):
    """A panel of the stake fence, without the stakes `gone`, leaning so far to the street."""
    dice, breaks = random.Random(id_), random.Random(f"{id_} parts")
    pitch, z = LONG_M / SPLITS, LONG_M / 2
    parts_at_m = [k * pitch - z for k in RAILS_PART_AT]
    stakes = [split(k, (k + 0.5) * pitch - z, dice) for k in range(SPLITS)]
    stakes = [one._replace(held=held_at(one.held[2], parts_at_m)) for k, one in enumerate(stakes) if k not in gone]
    whole = list(rails(-z - PAST_M, z + PAST_M, RAILS_AT_M, -0.045, dice))
    top = (-0.1, POST_TOP_M, 0.09)
    cut = drawn.unit((-0.4, 1.0, 0.0))
    post = tube("post", held_at(top[2], parts_at_m), [(-0.1, -0.3, top[2]), top], [0.055, 0.05], 4, 0.3, cut)
    # Only the piece with the post stands in the ground; the others hang on the rails.
    posted = sum(at < top[2] for at in parts_at_m)
    feet_m = [FOOT_M if piece == posted else SPLIT_FOOT_M for piece in range(len(parts_at_m) + 1)]
    near = [
        *stakes,
        *(length for k, rail in enumerate(whole) for length in broken_rail(k, rail, parts_at_m, breaks)),
        post,
    ]
    far = [*(flat(one) for one in (*stakes, post)), *(flat(rail, UP) for rail in whole)]
    height = sum(SPLIT_TOP_M) / 2
    solids, joins = web(height, height, parts_at_m, "fence_rails", feet_m)
    prop = Prop(id_, FOOT_M, "fence_post_in_mud", solids, joins, PIECE_WHY, SPLIT, near, far)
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
    return Prop(id_, GATE_FOOT_M, "dug_in_mud", [solid], [], GATE_WHY, SPLIT, [skin], far)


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

    bars, stakes = [], []
    hung = leaf_at(LEAF_LONG_M / 2, 0.5)
    runs = [(0.05, 0.14, LEAF_LONG_M, 0.14), (0.05, 0.86, LEAF_LONG_M, 0.86), (0.1, 0.16, 2.6, 0.84)]
    for k, (a, low, b, high) in enumerate(runs):
        spine = [leaf_at(a, low, -0.035), leaf_at(b, high, -0.035)]
        bars.append(tube(f"bar {k}", hung, spine, [0.032] * 2, 3, 0.4))
    count = 11
    for k in range(count):
        along = 0.14 + k * (LEAF_LONG_M - 0.24) / (count - 1)
        low, high = leaf_at(along, 0.0, 0.02), leaf_at(along + dice.gauss(0, 0.02), 1.0, 0.02)
        high = add(high, UP, dice.uniform(-0.07, 0.07))
        cut = drawn.unit((dice.uniform(-1, 1), 1.0, 0.0))
        thick = SPLIT_THICK_M * dice.uniform(0.8, 1.05)
        stakes.append(tube(f"stake {k}", hung, [low, high], [thick / 2] * 2, 3, dice.random() * 6, cut))
    near = [skin, *bars, *stakes]
    far = [
        *(flat(bar, UP) for bar in bars),
        *(flat(stake, way) for stake in stakes),
        skin._replace(held=None),
    ]
    # StandIn for two hinges: `attachments.ron` has no row for one, so they hold as a post's nailed foot does.
    joins = [("leaf", "post", "post_foot_nailed")]
    return Prop(id_, GATE_FOOT_M, "dug_in_mud", [post, leaf], joins, GATE_WHY, SPLIT, near, far)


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
