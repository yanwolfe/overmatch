# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "pillow==13.0.0"]
# ///
"""flattened_tufts.py: dead grass seen from above, tufts that the snow pressed flat and the holes between
them, drawn by this script alone.

    uv run scripts/visuals/flattened_tufts.py <arm.png>

Lays the picture into the blue of <arm.png>, the shading picture of a ground pack that grows straw, whose
blue would say how much of it is metal (`scripts/encode-terrain-ktx2.sh ground`). It is WIDE_M wide,
repeats both ways, and is brighter the farther a place stands out of the holes, round a middle of a half,
which `assets/shaders/terrain_blend.wesl` counts from. No spot of it wider than about a metre is brighter
than another: how light whole places lie is the map's own picture.
"""

import math
import sys

import numpy as np
from PIL import Image, ImageDraw

WIDE_M = 8.8  # what it spans; `mat.wide_m` in assets/terrain/tufts.ron lays it so wide
SIDE = 2048  # Resolution: texels a side, as many as a slice of the ground's pictures has
FINER = 2  # Resolution: drawn so many times as fine, then averaged

TUFTS = 1700  # enough to lie over one another nearly everywhere
REACH_M, VARIES = (0.10, 0.30), (0.7, 1.3)  # from a tuft's middle to its rim, and what chance makes of it
# Texels: over how far the way they lie turns (0.6 m), and what is broader than a tuft and is taken out.
LAY_TURNS, BROAD = 140, 180
LAY, SWAYS = 0.9, 0.7  # radians: the way they lie on the mean, and its spread
SPREAD = 0.17  # of the finished picture about its middle, over full scale

FREQUENCIES = np.fft.fftfreq(SIDE)


def blurred(picture, texels):
    """The Gaussian mean over `texels`. The picture repeats, so its edges see each other."""
    kept = np.exp(-2 * (math.pi * texels) ** 2 * (FREQUENCIES[:, None] ** 2 + FREQUENCIES[None, :] ** 2))
    return np.real(np.fft.ifft2(np.fft.fft2(picture) * kept))


def strokes(draw, rng, middle, reach, toward, parts, count, longs, tone, uneven, width, strewn):
    """`count` bent blades of one tuft round `middle`, texels, each a line of two parts: they lie `toward`,
    radians, within a spread of `parts`, are `longs` of `reach` long and start within `strewn` of it."""
    x, y = middle
    turn = toward + rng.normal(size=count) * parts
    half = reach * rng.uniform(*longs, count) * 0.5
    tones = np.clip(tone + rng.normal(size=count) * uneven, 30, 235)
    bend = rng.normal(size=count) * 0.5
    x0 = x + rng.normal(size=count) * reach * strewn
    y0 = y + rng.normal(size=count) * reach * strewn
    x1, y1 = x0 + np.cos(turn) * half, y0 + np.sin(turn) * half
    x2, y2 = x1 + np.cos(turn + bend) * half, y1 + np.sin(turn + bend) * half
    margin = 130  # texels: past any blade's end
    copies = [
        (right, down)
        for right in (-SIDE, 0, SIDE)
        for down in (-SIDE, 0, SIDE)
        if -margin < x + right < SIDE + margin and -margin < y + down < SIDE + margin
    ]
    for i in range(count):
        blade = ((x0[i], y0[i]), (x1[i], y1[i]), (x2[i], y2[i]))
        for right, down in copies:
            line = [((u + right) * FINER, (v + down) * FINER) for u, v in blade]
            draw.line(line, fill=int(tones[i]), width=width)


def tufts():
    """The picture, 0 to 1."""
    rng = np.random.default_rng(5)
    lies = blurred(rng.normal(size=(SIDE, SIDE)), LAY_TURNS)
    lies = lies / lies.std() * SWAYS + LAY
    image = Image.new("L", (SIDE * FINER, SIDE * FINER), 96)
    draw = ImageDraw.Draw(image)
    for _ in range(TUFTS):
        x, y = rng.uniform(0, SIDE), rng.uniform(0, SIDE)
        reach_m = rng.uniform(*REACH_M) * rng.uniform(*VARIES)
        reach, lie = reach_m * SIDE / WIDE_M, lies[int(y), int(x)]
        # The hole it lies in, dark blades every way, then its own, pale and all laid one way.
        hole = (x - math.cos(lie) * reach * 0.4, y - math.sin(lie) * reach * 0.4)
        dark, pale = int(20 + 60 * reach_m), int(40 + 110 * reach_m)
        strokes(draw, rng, hole, reach, lie + math.pi, 1.5, dark, (0.3, 0.9), 50, 8, 7, 0.34)
        tone = 150 + rng.normal() * 16
        strokes(draw, rng, (x, y), reach, lie, 0.75, pale, (0.7, 1.7), tone, 28, 3, 0.35)
    picture = np.asarray(image.resize((SIDE, SIDE), Image.BOX), np.float32) / 255
    picture = picture - blurred(picture, BROAD)
    return np.clip(0.5 + (picture - picture.mean()) / picture.std() * SPREAD, 0, 1)


def main(arm):
    picture = tufts()
    blue = Image.fromarray(np.round(picture * 255).astype(np.uint8))
    with Image.open(arm) as shading:
        red, green, _ = shading.convert("RGB").split()
    Image.merge("RGB", (red, green, blue.resize(red.size, Image.BICUBIC))).save(arm, compress_level=1)
    print(f"tufts ▸ {arm}: a mean of {picture.mean():.3f}, a spread of {picture.std():.3f}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
