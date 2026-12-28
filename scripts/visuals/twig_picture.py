# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "scipy==1.18.1", "pillow==13.0.0"]
# ///
"""twig_picture.py: the twig picture a kind of tree wears, from a drawing of its sprays.

    uv run scripts/visuals/twig_picture.py <drawing.png> <texels a side> <out folder> <tree.ron> ...

Writes `twigs.ktx2`, one channel of coverage with its mip levels, and `twigs.ron`, the CUTOFF. A spray's
outline is stated by the kites of the kind's trees (`tools/constructions/<id>.tree.ron`), and by nothing
else: a bare crown is kites wearing these sprays, each fragment kept where the coverage read there is at
least CUTOFF.

THE INVARIANT: at every level each spray's kite keeps the share it keeps at level 0, read as
`assets/shaders/construction_twigs.wesl` reads it: on one whole level, blended between its texels.
What a crown hides then does not depend on distance, on render scale or on which sprays it wears.
Plain averaging loses the thin twigs: far crowns would turn to glass. One factor for the whole
picture would hold the picture's share, and still thin the narrow sprays while it fills the broad
ones. The chain ends at the last level on which every spray can hold its share.

A kite stays inside the picture (`Kite::resolve` in `src/construction/view.rs` says why).
"""

import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "prop"))
import ron  # noqa: E402

#: Points in the box round a kite at which its share is read. Resolution: they find it to 0.3 % of itself
#: (MEASURED against half as many more), a third of OFF.
POINTS = 1 << 18
#: The step from one point to the next, as shares of the box: the irrational one that spreads any number
#: of them evenly (the two-dimensional golden ratio's). A lattice beats against the texels: on a twig a
#: texel wide it finds a share up to 6 % off, and at the texels' middles alone a quarter too large
#: (MEASURED).
STEP = (0.7548776662466927, 0.5698402909980532)
#: The coverage from which a fragment is kept. Resolution: half, where a drawn edge lies.
CUTOFF = 0.5
#: How far a spray's share may lie off level 0's, as a share of it. Resolution: half of what the test
#: of the shipped pictures lets pass.
OFF = 0.01


def outlines(trees):
    """The outline of each spray that the trees' kites wear: four corners (u, v) in turn, v down."""
    found = {}
    for tree in trees:
        for kite in ron.load(tree)["kites"]:
            corners = np.array(kite["uv"])
            ahead = np.roll(corners, -1, axis=0) - corners
            after = np.roll(ahead, -1, axis=0)
            turns = ahead[:, 0] * after[:, 1] - ahead[:, 1] * after[:, 0]
            if not (turns < 0).all():
                sys.exit(f"{tree}: the kite {kite['uv']} has corners that do not run round one way")
            found[tuple(map(tuple, corners.tolist()))] = corners
    return [found[key] for key in sorted(found)]


def within(corners, u, v):
    """Whether each point (u, v) lies in the kite."""
    held = np.ones(np.broadcast(u, v).shape, bool)
    for (a, b), (c, d) in zip(corners, np.roll(corners, -1, axis=0)):
        held &= (c - a) * (v - b) - (d - b) * (u - a) <= 0
    return held


def points(corners):
    """The points (u, v) of the kite at which its share is read."""
    low, high = corners.min(axis=0), corners.max(axis=0)
    turn = np.arange(POINTS) + 0.5
    u, v = (low[k] + turn * STEP[k] % 1 * (high[k] - low[k]) for k in range(2))
    held = within(corners, u, v)
    return u[held], v[held]


def owners(kites, side):
    """Which kite holds the middle of each of side x side texels, -1 for none."""
    at = (np.arange(side) + 0.5) / side
    owner = np.full((side, side), -1)
    for k, corners in enumerate(kites):
        held = within(corners, at[None, :], at[:, None])
        if (owner[held] >= 0).any():
            sys.exit(f"the spray {corners.tolist()} reaches into another")
        owner[held] = k
    return owner


def shares(level, read):
    """The share of each kite's points `read` at or above CUTOFF on one level, bilinear and repeating."""
    n = len(level)

    def share(u, v):
        x, y = u * n - 0.5, v * n - 0.5
        left, top = np.floor(x).astype(int), np.floor(y).astype(int)
        over, down = x - left, y - top

        def row(y):
            return level[y % n, left % n] * (1 - over) + level[y % n, (left + 1) % n] * over

        return (row(top) * (1 - down) + row(top + 1) * down >= CUTOFF).mean()

    return np.array([share(*at) for at in read])


def levels(cover, side, kites):
    """The mip levels from `side` texels down, as bytes: the plain average of the drawing, each spray's
    texels scaled by the factor that brings its kite's share to the drawing's."""
    read = [points(corners) for corners in kites]
    goal = shares(cover, read)
    # Every texel is of the spray nearest to it.
    owner = owners(kites, side)
    nearest = ndimage.distance_transform_edt(owner < 0, return_indices=True, return_distances=False)
    spray = owner[tuple(nearest)]
    plain, out = cover, []
    while True:
        n = len(plain)
        if n <= side:
            middles = ((np.arange(n) + 0.5) / n * side).astype(int)
            of = spray[np.ix_(middles, middles)]

            def scaled(factor):
                return np.round(np.minimum(plain * factor[of], 1) * 255)

            # The largest factor that falls short of the goal. Resolution: 255 fills any texel a twig
            # touches, and 24 halvings of it are less than a step of a byte.
            low, high = np.zeros(len(goal)), np.full(len(goal), 255.0)
            if n == len(cover):
                low += 1
            else:
                for _ in range(24):
                    factor = (low + high) / 2
                    short = shares(scaled(factor) / 255, read) < goal
                    low, high = np.where(short, factor, low), np.where(short, high, factor)
            level = scaled(low).astype(np.uint8)
            kept = shares(level / 255, read)
            if (abs(kept / goal - 1) > OFF).any():
                break
            print(f"  {n:4d} " + " ".join(f"{100 * share:6.2f}" for share in kept))
            out.append(level)
        if n == 1:
            break
        plain = plain.reshape(n // 2, 2, n // 2, 2).mean((1, 3))
    if not out:
        sys.exit(f"at {side} texels a side some spray keeps no share like the drawing's; ask for more")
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
    if len(sys.argv) < 5:
        print(__doc__, file=sys.stderr)
        return 2
    drawing, side, out = Path(sys.argv[1]), int(sys.argv[2]), Path(sys.argv[3])
    cover = np.asarray(Image.open(drawing).convert("L")) / 255
    if cover.shape != (len(cover), len(cover)) or len(cover) & (len(cover) - 1) or side > len(cover):
        sys.exit(f"{drawing} is {cover.shape}; draw it square, a power of two and {side} texels or more")
    kites = outlines(map(Path, sys.argv[4:]))
    print("share of each spray's kite kept, %, by the level's side")
    mips = levels(cover, side, kites)
    out.mkdir(parents=True, exist_ok=True)
    (out / "twigs.ktx2").write_bytes(ktx2(mips))
    (out / "twigs.ron").write_text(
        "// Written by scripts/visuals/twig_picture.py beside twigs.ktx2. `cutoff`: the coverage\n"
        "// from which a fragment is kept.\n"
        f'(cutoff: ({CUTOFF}, Resolution("half, where a drawn edge lies; every level keeps each '
        'spray\'s share at it")))\n'
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
