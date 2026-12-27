#!/usr/bin/env python3
"""twig_sprays.py: draw the shared twig picture and the outline of each spray in it.

    python3 scripts/visuals/twig_sprays.py <out folder>    (needs numpy and Pillow)

Writes `twigs.ktx2`, one channel of coverage with its mip levels, and `twigs.ron`, the CUTOFF and
the kite that bounds each spray in picture coordinates. A bare crown is kites wearing these sprays,
each fragment kept where the coverage read there is at least CUTOFF.

THE INVARIANT: at every level each spray's kite keeps the share it keeps at level 0, read as
`assets/shaders/construction_twigs.wesl` reads it: on one whole level, blended between its texels.
What a crown hides then does not depend on distance, on render scale or on which sprays it wears.
Plain averaging loses the thin twigs: far crowns would turn to glass. One factor for the whole
picture would hold the picture's share, and still thin the narrow sprays while it fills the broad
ones.

A kite stays inside the picture (`Kite::resolve` in `src/construction/view.rs` says why).
"""

import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

#: Texels per side. Resolution: over a spray of three metres a texel is 3 mm.
SIZE = 1024
#: The thinnest stroke, texels. Resolution: a thinner one could cover no texel by half, and break.
THINNEST = 1.6
#: Strokes are drawn this much finer and averaged down. Resolution: 16 steps of coverage at an edge.
FINER = 4
#: The last level, in texels a side. Resolution: on a smaller one some spray has no texel of its own
#: to hold its share in, so the picture ends here and no reader can ask for one.
SMALLEST = 8
#: Points a side at which a level is read. Resolution: two to a texel of level 0.
POINTS = 2 * SIZE
#: Fixed, so that the shipped file can be made again.
SEED = 77
#: The coverage from which a fragment is kept. Resolution: half, where a drawn edge lies.
CUTOFF = 0.5
#: Share of a side's covered texels its kite may cut off. Taste: ragged tips go first.
LOSS = 0.04

#: The sprays from left to right: name, share of the picture's width, and how it grows. Taste.
#: `side`: twigs along the stem. `lean`: their angle from it, radians. `reach`: their length over
#: the stem's. `bend`: how much a stroke wanders, radians a piece. `stem`: the stem's width over its
#: length.
SPRAYS = [
    ("broad_a", 0.32, dict(side=11, lean=(0.40, 0.72), reach=0.36, bend=0.09, stem=0.0156)),
    ("broad_b", 0.32, dict(side=12, lean=(0.40, 0.72), reach=0.36, bend=0.09, stem=0.0156)),
    ("rod_a", 0.18, dict(side=9, lean=(0.16, 0.34), reach=0.30, bend=0.05, stem=0.0130)),
    ("rod_b", 0.18, dict(side=10, lean=(0.16, 0.34), reach=0.30, bend=0.05, stem=0.0130)),
]
#: The stem's length over the picture's height. Taste, short enough that the top twigs stay inside.
STEM = 0.80
#: The strokes of every spray by order: the stem, its side twigs, their twigs. Taste. `pieces`: the
#: straight lines that make one. `upright`: the share of its lean each piece takes back. `thins`:
#: the share of its width lost along it. `first`: how far along it the first twig stands. `heir`: a
#: twig's width over its own.
ORDERS = [
    dict(pieces=5, upright=0.60, thins=0.80, first=0.08, heir=0.50),
    dict(pieces=4, upright=0.10, thins=0.65, first=0.20, heir=0.55),
    dict(pieces=2, upright=0.10, thins=0.65),
]


def stroke(draw, rng, at, heading, length, width, order, look):
    """One twig from `at` toward `heading` (0 is up the picture), and the twigs that leave it. The
    numbers here are Taste, as ORDERS is."""
    form = ORDERS[order]
    pieces = form["pieces"]
    path = [(*at, heading)]
    for i in range(pieces):
        x, y, _ = path[-1]
        heading += rng.uniform(-look["bend"], look["bend"]) * (order + 1)
        heading -= heading * form["upright"]
        end = (x + np.sin(heading) * length / pieces, y - np.cos(heading) * length / pieces)
        w = max(THINNEST * FINER, width * (1 - form["thins"] * i / pieces))
        draw.line([(x, y), end], fill=255, width=round(w))
        draw.ellipse([end[0] - w / 2, end[1] - w / 2, end[0] + w / 2, end[1] + w / 2], fill=255)
        path.append((*end, heading))
    if order + 1 == len(ORDERS):
        return
    count = 5 if order else look["side"]
    for j in range(count):
        along = form["first"] + (1 - form["first"]) * (j + 0.6 * rng.random()) / count
        place = min(along * pieces, pieces - 0.01)
        i = int(place)
        (x0, y0, lean), (x1, y1, _) = path[i], path[i + 1]
        foot = (x0 + (x1 - x0) * (place - i), y0 + (y1 - y0) * (place - i))
        if order:
            reach = rng.uniform(0.28, 0.45)
        else:
            # Longest a third of the way up the stem, shortest at its tip.
            reach = look["reach"] * (1 - 0.7 * along) * min(1, 0.45 + 1.8 * along)
            reach *= rng.uniform(0.88, 1.12)
        turn = lean + (1 if j % 2 else -1) * rng.uniform(*look["lean"])
        stroke(draw, rng, foot, turn, length * reach, width * form["heir"], order + 1, look)


def picture():
    """Level 0 as coverage in 0..1, row 0 at the top, and each spray's first and last column."""
    rng = np.random.default_rng(SEED)
    fine = SIZE * FINER
    cover = np.zeros((SIZE, SIZE))
    left, columns = 0.0, []
    for _, width, look in SPRAYS:
        a, b = round(left * SIZE), round((left + width) * SIZE)
        # Each spray is drawn alone, so that no twig reaches into its neighbour's kite.
        sheet = Image.new("L", ((b - a) * FINER, fine))
        length = fine * STEM
        foot = ((b - a) * FINER / 2, fine)
        stroke(ImageDraw.Draw(sheet), rng, foot, 0.0, length, length * look["stem"], 0, look)
        cover[:, a:b] = np.asarray(sheet).reshape(SIZE, FINER, b - a, FINER).mean((1, 3)) / 255
        columns.append((a, b))
        left += width
    return cover, columns


def kite(cover, a, b):
    """The smallest kite round the spray in columns a..b with its foot at the bottom edge, where
    the stem stands, and its tip at the top edge: foot, right, tip, left corner, each (u, v)."""
    rows, columns = np.nonzero(cover[:, a:b] >= CUTOFF)
    middle = (a + b) / 2 / SIZE
    x, up = (a + columns + 0.5) / SIZE - middle, 1 - (rows + 0.5) / SIZE
    corners = []
    for side in (1, -1):
        out, height = side * x[side * x > 0], up[side * x > 0]
        # The corner's distance from the stem that keeps all but LOSS, for each height it may have.
        wide, high = min(
            (np.quantile(out / np.minimum(height / h, (1 - height) / (1 - h)), 1 - LOSS), h)
            for h in np.linspace(0.05, 0.95, 37)  # Resolution
        )
        if wide > (b - a) / 2 / SIZE:
            sys.exit(f"a kite of {wide:.3f} leaves columns {a}..{b}: widen the spray's share")
        corners.append((middle + side * wide, 1 - high))
    return [(middle, 1.0), corners[0], (middle, 0.0), corners[1]]


def inside(kites):
    """Which kite holds each of the POINTS x POINTS points of the picture, -1 for none."""
    at = (np.arange(POINTS) + 0.5) / POINTS
    owner = np.full((POINTS, POINTS), -1)
    for k, (foot, right, tip, left) in enumerate(kites):
        for corner in (right, left):
            reach = np.interp(at, [tip[1], corner[1], foot[1]], [0, corner[0] - foot[0], 0])
            across = (at[None, :] - foot[0]) * np.sign(corner[0] - foot[0])
            owner[(across >= 0) & (across <= np.abs(reach)[:, None])] = k
    return owner


def shares(level, owner):
    """The share of each kite at or above CUTOFF on one level, bilinear and repeating."""
    n = len(level)
    at = (np.arange(POINTS) + 0.5) / POINTS * n - 0.5
    texel = np.floor(at).astype(int)
    weight = np.zeros((POINTS, n))
    weight[np.arange(POINTS), texel % n] = 1 - (at - texel)
    weight[np.arange(POINTS), (texel + 1) % n] += at - texel
    kept, held = weight @ level @ weight.T >= CUTOFF, owner >= 0
    return np.bincount(owner[held], kept[held]) / np.bincount(owner[held])


def levels(cover, columns, owner):
    """Every mip level as bytes: the plain average of level 0, each spray's columns scaled by the
    factor that brings its kite's share to level 0's."""
    plain = cover
    out = [np.round(plain * 255).astype(np.uint8)]
    goal = shares(out[0] / 255, owner)
    starts = np.array([a for a, _ in columns]) / SIZE
    while len(plain) > SMALLEST:
        n = len(plain) // 2
        plain = plain.reshape(n, 2, n, 2).mean((1, 3))
        spray = np.searchsorted(starts, (np.arange(n) + 0.5) / n) - 1

        def scaled(factor):
            return np.round(np.minimum(plain * factor[spray], 1) * 255)

        # The largest factor that falls short of the goal. Resolution: 255 fills any texel a twig
        # touches, and 24 halvings of it are less than a step of a byte.
        low, high = np.zeros(len(goal)), np.full(len(goal), 255.0)
        for _ in range(24):
            factor = (low + high) / 2
            short = shares(scaled(factor) / 255, owner) < goal
            low, high = np.where(short, factor, low), np.where(short, high, factor)
        out.append(scaled(low).astype(np.uint8))
    return out


def ktx2(mips):
    """A KTX 2.0 file of one-channel, 8-bit, linear levels (VK_FORMAT_R8_UNORM), uncompressed."""
    size = len(mips[0])
    # One basic descriptor block: linear, one sample of 8 bits in the red channel.
    block = struct.pack("<IHH4B4B8B", 0, 2, 40, 1, 1, 1, 0, 0, 0, 0, 0, 1, *[0] * 7)
    block += struct.pack("<HBBIII", 0, 7, 0, 0, 0, 255)
    descriptor = struct.pack("<I", 4 + len(block)) + block
    index = 80 + 24 * len(mips)
    offset = index + len(descriptor)
    places, body = [], b""
    for level in reversed(mips):  # the smallest first, as the format asks
        body += b"\0" * (-(offset + len(body)) % 4)
        places.append((offset + len(body), level.size, level.size))
        body += level.tobytes()
    head = b"\xabKTX 20\xbb\r\n\x1a\n" + struct.pack("<9I", 9, 1, size, size, 0, 0, 1, len(mips), 0)
    head += struct.pack("<4I2Q", index, len(descriptor), 0, 0, 0, 0)
    return head + b"".join(struct.pack("<3Q", *p) for p in reversed(places)) + descriptor + body


def main():
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    cover, columns = picture()
    kites = [kite(cover, a, b) for a, b in columns]
    owner = inside(kites)
    mips = levels(cover, columns, owner)
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    (out / "twigs.ktx2").write_bytes(ktx2(mips))
    rows = "".join(
        f'        "{name}": [{", ".join(f"({u:.4f}, {v:.4f})" for u, v in corners)}],\n'
        for (name, _, _), corners in zip(SPRAYS, kites)
    )
    (out / "twigs.ron").write_text(
        "// Written by scripts/visuals/twig_sprays.py beside twigs.ktx2. `cutoff`: the coverage\n"
        "// from which a fragment is kept. `kites`: the outline of each spray, as (u, v) of its\n"
        "// foot, right corner, tip and left corner; v runs down the picture.\n"
        "(\n"
        f'    cutoff: ({CUTOFF}, Resolution("half, where a drawn edge lies; every level keeps each '
        'spray\'s share at it")),\n'
        "    kites: {\n" + rows + "    },\n)\n"
    )
    print("share of each kite kept, %: " + ", ".join(name for name, _, _ in SPRAYS))
    for level in mips:
        kept = " ".join(f"{100 * share:6.2f}" for share in shares(level / 255, owner))
        print(f"  {len(level):4d} {kept}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
