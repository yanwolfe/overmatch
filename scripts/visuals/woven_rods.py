# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "pillow==13.0.0"]
# ///
"""woven_rods.py: the picture a woven fence wears, drawn by this script alone.

    uv run scripts/visuals/woven_rods.py <out folder>

Writes `woven_rods_{diff,nor_gl,arm}.png`, which `scripts/encode-terrain-ktx2.sh woven_rods` cuts. The rods
run up the picture and it repeats both ways. Across it lie LAYS lays, each BAND_M wide: what one drawn band
of the fence shows, rods side by side; then BARK_M of plain bark, for the stakes and the rods' ends. The
fence owns these sizes (`scripts/prop/fences.py`), and `woven_rods.ron` beside the shipped maps states them.

A rod is a round stick over the ones beside it: where two meet, the higher one is seen, and the gap between
them is dark.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "prop"))
from fences import BAND_M, BARK_M, LAYS, PICTURE_LONG_M as LONG_M  # noqa: E402

WIDE_M = LAYS * BAND_M + BARK_M

SIDE = 1024  # Resolution: the side drawn, twice what is shipped.
RODS = 6  # a lay: rods as thick as a thumb, pressed tight, so that they climb over each other
THICK_M = (0.018, 0.034)  # a rod's thin end and its thick one
GAP = (0.022, 0.018, 0.014)  # linear: what is seen between rods
BARKS = (  # linear: bark gone grey, browner, redder; the last a rod that lost its bark
    (0.200, 0.170, 0.135),
    (0.165, 0.130, 0.095),
    (0.215, 0.195, 0.165),
    (0.150, 0.105, 0.075),
    (0.240, 0.215, 0.185),
)
PEELED, SPLIT = (0.32, 0.27, 0.19), (0.46, 0.36, 0.22)  # linear: old bare wood, a cut or a crack


def noise(rng, across, along):
    """Smooth noise in [-1, 1] over the picture, repeating both ways, `across` x `along` knots."""
    knots = rng.uniform(-1, 1, (along, across))
    for axis, count in ((0, along), (1, across)):
        at = (np.arange(SIDE) + 0.5) / SIDE * count
        low = np.floor(at).astype(int)
        share = at - low
        share = share * share * (3 - 2 * share)
        share = share[:, None] if axis == 0 else share[None, :]
        near, far = (np.take(knots, (low + k) % count, axis=axis) for k in (0, 1))
        knots = near + (far - near) * share
    return knots


def wave(rng, size):
    """A line that wanders by about `size` up the picture and comes back to where it began."""
    v = np.arange(SIDE) / SIDE * 2 * np.pi
    return size * sum(np.sin(k * v + rng.uniform(0, 2 * np.pi)) / k**0.7 for k in (1, 2, 3, 5)) / 1.7


def main(out):
    rng = np.random.default_rng(4)
    u = (np.arange(SIDE) + 0.5) / SIDE * WIDE_M
    v = (np.arange(SIDE) + 0.5) / SIDE * LONG_M
    height, colour = np.full((SIDE, SIDE), -0.02), np.empty((SIDE, SIDE, 3))
    colour[:] = GAP
    fibre, blotch = noise(rng, 360, 22), noise(rng, 80, 70)

    def stick(at, radius, up, bark, along, long, cracked):
        """Lay one over what is there: at each row its middle, its radius, its height, how far from its
        thick end that is and how badly it is cracked there; it is `long` m."""
        away = (u[None, :] - at[:, None] + WIDE_M / 2) % WIDE_M - WIDE_M / 2
        round_ = 1 - (away / radius[:, None]) ** 2
        top = up[:, None] + radius[:, None] * np.sqrt(np.maximum(round_, 0))
        cut = along[:, None] - 0.5 * (away + radius[:, None])
        seen = (round_ > 0) & (cut > 0) & (along < long)[:, None] & (top > height)
        height[seen] = top[seen]
        # Darker to its sides, as the ones beside it shade them.
        shade = (1 + 0.25 * fibre + 0.2 * blotch) * (0.45 + 0.55 * np.sqrt(np.maximum(round_, 0)))
        bare = np.maximum(cut < 0.012, cracked[:, None] * 1.6 + fibre > 0.9)
        colour[seen] = (np.where(bare[..., None], SPLIT, bark) * shade[..., None])[seen]

    for lay in range(LAYS):
        for k in range(RODS):
            middle = (lay + (k + 0.5) / RODS) * BAND_M
            at = middle + wave(rng, 0.009)
            # Along one place in the lay two rods follow each other, the thin end of one over the next.
            first = rng.uniform(0, LONG_M)
            meets = (first, first + LONG_M * rng.uniform(0.4, 0.6))
            for n, start in enumerate(meets):
                long = (meets[1 - n] - start) % LONG_M + 0.12
                along = (v - start) % LONG_M
                thin, thick = (d * rng.uniform(0.9, 1.1) / 2 for d in THICK_M)
                radius = thick + (thin - thick) * np.clip(along / long, 0, 1)
                bark = np.array(PEELED if rng.random() < 0.08 else BARKS[rng.integers(len(BARKS))])
                bark = bark * rng.uniform(0.7, 1.3)
                # Most ends are tucked in behind the others; a few show the slant a knife left.
                tucked = np.minimum(along, long - along)
                up = wave(rng, 0.01) - 0.03 * np.clip(1 - tucked / 0.15, 0, 1)
                if rng.random() < 0.3:
                    up = up + 0.03 * np.clip(1 - along / 0.15, 0, 1)
                # Here and there one cracked where it was bent.
                cracked = np.zeros(SIDE)
                if rng.random() < 0.14:
                    crack = rng.uniform(0.2, 0.7) * long
                    cracked = np.clip(1 - np.abs(along - crack) / rng.uniform(0.04, 0.09), 0, 1)
                stick(at + rng.normal(0, 0.003), radius, up, bark, along, long, cracked)
    # Plain bark: one stake's skin, flat, so that the round of it comes from the stake.
    plain = u > LAYS * BAND_M
    height[:, plain] = 0.0
    shade = 1 + 0.3 * fibre + 0.25 * blotch
    colour[:, plain] = (np.array(BARKS[2]) * 1.15 * shade[..., None])[:, plain]
    height += 0.0011 * fibre + 0.0008 * blotch

    # What lies deeper than the wood around it gets less of the sky.
    around = height
    for axis, step_m in ((1, WIDE_M / SIDE), (0, LONG_M / SIDE)):
        for _ in range(3):
            reach = max(1, round(0.012 / step_m))
            around = sum(np.roll(around, k, axis) for k in range(-reach, reach + 1)) / (2 * reach + 1)
    open_ = np.clip(1 + (height - around) / 0.012, 0.15, 1)

    def slope(axis, step_m):
        return (np.roll(height, -1, axis) - np.roll(height, 1, axis)) / (2 * step_m)

    across, down = slope(1, WIDE_M / SIDE), slope(0, LONG_M / SIDE)
    normal = np.stack([-across, down, np.ones_like(height)], -1)  # +Y toward the picture's top
    # A picture cannot be steeper than its band shows: the edge of a rod is as good as upright.
    normal[..., :2] = np.clip(normal[..., :2], -1.6, 1.6)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)

    light = np.clip(colour * (0.35 + 0.65 * open_)[..., None], 0, 1)
    diff = np.where(light <= 0.0031308, light * 12.92, 1.055 * light ** (1 / 2.4) - 0.055)
    arm = np.stack([open_, np.full_like(open_, 0.92), np.zeros_like(open_)], -1)
    for name, values in (("diff", diff), ("nor_gl", normal / 2 + 0.5), ("arm", arm)):
        Image.fromarray(np.round(values * 255).astype(np.uint8)).save(out / f"woven_rods_{name}.png")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
