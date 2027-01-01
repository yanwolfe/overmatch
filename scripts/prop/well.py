#!/usr/bin/env python3
"""A sweep well: `sweep_well_1`, a forked post, a long beam that swings on it and a bucket on a rod; and
`well_curb_1`, the curb of logs with its lid that the bucket hangs over, which nothing joins to them.

    python3 scripts/prop/well.py [--check]

writes them, as `drawn.py` says, which also says what `--check` does.

Both stand about the post, with the curb toward +x. There is no shaft: the lid lies on the curb, so that
nothing shows a hole which a tank would not fall into. The curb is the top of the shaft's lining and reaches
as deep as the post.
"""

import math
import random
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import drawn  # noqa: E402
from drawn import Look, Prop, add, joined, log, prism, round_as, strip, tube  # noqa: E402
import steady  # noqa: E402

SCRIPT = "scripts/prop/well.py"
UP, DOWN = (0.0, 1.0, 0.0), (0.0, -1.0, 0.0)

# The post, m: six thicknesses of it in the ground.
POST_THICK_M, POST_TOP_M = 0.22, 3.35
FOOT_M = -6 * POST_THICK_M
# The beam, m: a young pine, its butt away from the well, and how steep it stands at rest, degrees.
BEAM_LONG_M, BUTT_THICK_M, TIP_THICK_M, STANDS_DEG = 7.0, 0.19, 0.085, 29
# How far it sags between its fork and its ends, m.
BOW_M = 0.05
# The post's head ends this far under the beam, m: past the bake's weld of a nanometre, so that rounding never
# lets the two solids meet, and far inside the micrometre at which it still joins two faces.
UNDER_BEAM_M = 1e-7
# The curb, m: its side, its top, and the boards that stand for its logs.
CURB_M, CURB_TOP_M, BOARD_M = 1.2, 0.86, 0.06
# The logs drawn on them, m: how many on each other, how thick, how far their middles stand off the curb's,
# and how far they lap over at a corner.
COURSES, LOG_M, LOGS_OFF_M, LAP_M = 4, 0.21, 0.57, 0.11
# The lid's board that has slipped: which, how far each end lies off its place, and how high on the others, m.
SLIPPED, SLIPPED_ENDS_M, SLIPPED_UP_M = 3, (-0.07, 0.06), 0.03
# The bucket's top hangs so high over the lid, m, and its rod has swung so far from upright, m at its foot.
BUCKET_OVER_M, BUCKET_M, BUCKET_THICK_M = 0.62, 0.3, 0.3
SWUNG_M = (0.11, 0.13)

LENGTH_M = 3.5
LENGTHS_WHY = "the beam can break once where it lands; the post goes down whole"
WHOLE = "a board of the curb goes down whole"
LOOK = Look(
    "constructions/wood_planks_grey/wood_planks_grey",
    ((0.70, 0.66, 0.60), "Taste", "a well's wood at the ground: damp, with mud splashed on it"),
    ((1.0, 1.0, 1.0), "Taste", "a well's wood: weathered grey, as its pack is"),
)


def beam():
    """The beam's solid, which lies on the post at its own middle of weight, so that it stands at rest."""
    way = (steady.cos(math.radians(STANDS_DEG)), steady.sin(math.radians(STANDS_DEG)), 0.0)

    def lying(rest):
        """With the point `rest` of its line, m from the butt, over the post's middle."""
        butt = add((0.0, POST_TOP_M + BUTT_THICK_M / 2, 0.0), way, -rest)
        return log("beam", butt, add(butt, way, BEAM_LONG_M), BUTT_THICK_M, TIP_THICK_M, LENGTH_M)

    # Any place of it has the same middle of weight along the beam.
    solid = lying(0.0)
    _, middle = solid.volume_and_centre()
    return lying(drawn.dot(add(middle, (0.0, POST_TOP_M + BUTT_THICK_M / 2, 0.0), -1), way)), way


def curb_boards(at_x):
    """Four boards on edge round the shaft, the last two between the first two: each its solid, the way it
    runs and how far off the curb's middle it stands."""
    half, inner = CURB_M / 2, CURB_M / 2 - BOARD_M
    for side in (-1, 1):
        low, high = sorted((side * inner, side * half))
        yield board(f"board across {side:+d}", at_x + low, at_x + high, -half, half), (0.0, 0.0, 1.0), side
    for side in (-1, 1):
        low, high = sorted((side * inner, side * half))
        yield board(f"board along {side:+d}", at_x - inner, at_x + inner, low, high), (1.0, 0.0, 0.0), side


def board(name, x0, x1, z0, z1):
    around = ((x0, z0), (x0, z1), (x1, z1), (x1, z0))
    foot, top = ([(x, y, z) for x, z in around] for y in (FOOT_M, CURB_TOP_M))
    return prism(name, foot, top, LENGTH_M, UP)


def logs(at_x, boards, dice):
    """The curb as it is drawn: courses of logs that lap at the corners."""
    pitch = CURB_TOP_M / COURSES
    for course in range(COURSES):
        for solid, way, side in boards:
            across = way[2] > 0
            y = (course + 0.5 + (0.0 if across else 0.42)) * pitch - 0.06
            middle = wall_middle(at_x, way, side, y)
            ends = [
                add(middle, way, end * (LOGS_OFF_M + LAP_M + dice.uniform(-0.03, 0.04))) for end in (-1, 1)
            ]
            radii = [LOG_M / 2 * dice.uniform(0.94, 1.06) * round_as(5)] * 2
            held = wall_middle(at_x, way, side, 0.3)
            back = tuple(-n for n in way)
            yield tube(f"log {course} {solid.name}", held, ends, radii, 5, dice.random(), way, back)


def wall_middle(at_x, way, side, y):
    """The middle of one wall of logs, at a height."""
    return add((at_x, y, 0.0), (way[2], 0.0, way[0]), side * LOGS_OFF_M)


def lid(at_x, dice):
    """Boards laid over the curb, no two as long, and one that has slipped askew over its neighbours."""
    count, wide = 5, (CURB_M + 0.06) / 5
    held = (at_x, 0.6, -LOGS_OFF_M)
    for k in range(count):
        z = (k - (count - 1) / 2) * wide
        off = SLIPPED_ENDS_M if k == SLIPPED else (0.0, 0.0)
        y = CURB_TOP_M + 0.05 + (SLIPPED_UP_M if k == SLIPPED else 0.0)
        ends = [(at_x + x + dice.uniform(-0.04, 0.04), y, z + aside) for x, aside in zip((-0.68, 0.68), off)]
        across = drawn.unit((0.0, dice.uniform(-0.06, 0.06), -1.0))
        yield strip(f"lid {k}", held, ends, across, [wide * 0.96] * 2)


def fork():
    prongs = []
    for side in (-1, 1):
        spine = [(0.0, POST_TOP_M + up, side * out) for up, out in ((-0.3, 0.05), (0.05, 0.15), (0.42, 0.2))]
        cut = drawn.unit((0.3, 1.0, side * 0.4))
        prongs.append(tube("prong", None, spine, [0.085, 0.075, 0.055], 4, 0.4, cut))
    return joined("fork", (0.0, POST_TOP_M - 0.4, 0.0), prongs)


def weights(butt, way):
    """What draws the butt down: two short logs lashed under it."""
    for k, (along, long_m) in enumerate(((0.28, 0.8), (0.55, 0.62))):
        at = add(add(butt, way, along), (-way[1], way[0], 0.0), -0.18)
        ends = [add(at, (0.05, 0.03, 1.0), side * long_m / 2) for side in (-1, 1)]
        faces = (0.0, 0.0, 1.0), (0.0, 0.0, -1.0)
        yield tube(f"weight {k}", add(butt, way, 0.4), ends, [0.09, 0.08], 5, k, *faces)


def hang_from(tip, way):
    """Where the rod hangs from the beam."""
    return add(tip, way, -0.1)


def hanging(tip, way):
    """The rod on the beam's tip, swung a little out of the upright, and the bucket on its hoop."""
    top_m, held = CURB_TOP_M + BUCKET_OVER_M, add(tip, way, -0.3)
    hang = hang_from(tip, way)
    foot = (hang[0] + SWUNG_M[0], top_m + 0.12, SWUNG_M[1])
    yield tube("rod", held, [hang, foot], [0.024, 0.024], 3)
    along = drawn.unit(add(foot, hang, -1))
    rim, base = add(foot, along, 0.12), add(foot, along, 0.12 + BUCKET_M)
    pail = [tube("bucket", None, [rim, base], [BUCKET_THICK_M / 2, BUCKET_THICK_M * 0.41], 7, 0.0, DOWN)]
    for side in (-1, 1):
        ends = [add(foot, UP, 0.03), add(rim, (0.0, 0.0, 1.0), side * BUCKET_THICK_M / 2)]
        pail.append(strip("handle", None, ends, (1.0, 0.0, 0.0), [0.025] * 2))
    yield joined("bucket", held, pail)


def far(butt, tip, way, near):
    yield tube("beam", None, [tip, butt], [TIP_THICK_M / 2, BUTT_THICK_M / 2 * round_as(4)], 4)
    yield tube("post", None, [(0.0, -0.3, 0.0), (0.0, POST_TOP_M + 0.35, 0.0)], [0.12, 0.12], 4)
    yield from (patch._replace(held=None) for patch in near if patch.limb.startswith(("weight", "rod")))
    x, z, top_m = hang_from(tip, way)[0] + SWUNG_M[0], SWUNG_M[1], CURB_TOP_M + BUCKET_OVER_M
    yield tube("bucket", None, [(x, top_m, z), (x, top_m - BUCKET_M, z)], [0.15, 0.13], 4, 0.0, DOWN)


def ends_of(beam):
    """The middles of its butt and its tip."""
    for ring in (beam.corners[:8], beam.corners[8:]):
        yield tuple(sum(corner[i] for corner in ring) / 8 for i in range(3))


def curb():
    dice = random.Random("sweep_well_1")
    _, tip = ends_of(beam()[0])
    at_x = tip[0] - 0.12
    boards = list(curb_boards(at_x))
    joins = [(a[0].name, b[0].name, "plank_edge_nailed") for a in boards[:2] for b in boards[2:]]
    shape = []
    for solid, way, side in boards:
        middle = wall_middle(at_x, way, side, CURB_TOP_M / 2)
        ends = [add(middle, way, end * (LOGS_OFF_M + LAP_M)) for end in (-1, 1)]
        shape.append(strip(solid.name, None, ends, UP, [CURB_TOP_M + 0.1] * 2))
    ends = [(at_x + x, CURB_TOP_M + 0.05, 0.0) for x in (-0.68, 0.68)]
    shape.append(strip("lid", None, ends, (0.0, 0.0, -1.0), [CURB_M + 0.06] * 2))
    near, solids = [*logs(at_x, boards, dice), *lid(at_x, dice)], [board[0] for board in boards]
    # StandIn for boards on edge in the soil: `attachments.ron` has no row for them, so they hold as a round post
    # does.
    return Prop("well_curb_1", FOOT_M, "dug_in_mud", solids, joins, WHOLE, LOOK, near, [shape])


def sweep():
    solid, way = beam()
    normal, out = min(solid.planes(), key=lambda plane: plane[0][1])
    under = tuple(-n for n in normal), -out - UNDER_BEAM_M
    foot, head = (0.0, FOOT_M, 0.0), (0.0, POST_TOP_M, 0.0)
    post = log("post", foot, head, POST_THICK_M, POST_THICK_M, LENGTH_M, top_cut=under)
    butt, tip = ends_of(solid)
    # StandIn for the pin the beam turns on: `attachments.ron` has no row for one, so it holds as a post's nailed
    # foot does.
    joins = [("beam", "post", "post_foot_nailed")]

    bowed = [tip, add(drawn.between(tip, butt, 0.3), UP, BOW_M), drawn.between(butt, tip, 0.42), butt]
    radii = [round_as(6) * thick / 2 for thick in (TIP_THICK_M, 0.12, 0.155, BUTT_THICK_M)]
    trunk = [(0.0, -0.3, 0.0), (0.0, POST_TOP_M - 0.02, 0.0)]
    near = [
        tube("beam", "beam", bowed, radii, 6, 0.0, tuple(-n for n in way)),
        tube("post", "post", trunk, [round_as(6) * POST_THICK_M / 2] * 2, 6),
        fork(),
        *weights(butt, way),
        *hanging(tip, way),
    ]
    shape = list(far(butt, tip, way, near))
    return Prop("sweep_well_1", FOOT_M, "dug_in_mud", [post, solid], joins, LENGTHS_WHY, LOOK, near, [shape])


if __name__ == "__main__":
    sys.exit(drawn.main([sweep(), curb()], SCRIPT))
