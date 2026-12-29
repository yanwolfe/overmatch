# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "pillow==13.0.0"]
# ///
"""shingle.py: a roof of split wooden shingles, laid by this script out of a scan of grey boards.

    uv run scripts/visuals/shingle.py <folder>

Reads the 2k colour and height of Poly Haven's wood_planks_grey (CC0) in <folder> and writes
`shingle_{diff,nor_gl,arm}.png` there, which `scripts/encode-terrain-ktx2.sh surfaces` cuts. The picture is SPAN_M a
side and repeats both ways; its rows run across it, the shingles' butts down. Every shingle is a piece of one of
the scan's boards. No library offers such a roof free.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIDE = 2048  # Resolution: the side drawn, twice what is shipped
SPAN_M, ROWS = 3.0, 12  # 25 cm of each shingle shows
WIDE_M = (0.065, 0.155)  # hand split: a hand's width, more or less
BOARDS = 5  # across the scan
LIGHT = 0.10  # linear: wood gone grey, wet through in spring
MOSS = (0.030, 0.034, 0.014)  # linear
M = SPAN_M / SIDE  # metres a texel
rng = np.random.default_rng(7)


def picture(path, mode):
    return np.asarray(Image.open(path).convert(mode)) / 255


def linear(a):
    return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)


def srgb(a):
    a = np.clip(a, 0, 1)
    return np.where(a <= 0.0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - 0.055)


def save(a, path):
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype("u1")).save(path)


def patches(cell, octaves):
    """Smooth noise in [0, 1] that repeats both ways, its largest patches `cell` texels wide."""
    total = np.zeros((SIDE, SIDE), "f8")
    for octave in range(octaves):
        n = max(2, round(SIDE / cell)) << octave
        knots = rng.random((n, n)).astype("f8")
        at = (np.arange(SIDE) + 0.5) / SIDE * n
        low = np.floor(at).astype(int)
        share = at - low
        share = share * share * (3 - 2 * share)
        for axis, weight in ((0, share[:, None]), (1, share[None, :])):
            near, far = (np.take(knots, (low + k) % n, axis=axis) for k in (0, 1))
            knots = near + (far - near) * weight
        total += 0.55**octave * knots
    total /= sum(0.55**octave for octave in range(octaves))
    return np.clip((total - 0.5) * 1.9 + 0.5, 0, 1)


def blurred(a, texels):
    reach = int(3 * texels + 1)
    weights = np.exp(-0.5 * (np.arange(-reach, reach + 1) / texels) ** 2)
    weights /= weights.sum()
    for axis in (0, 1):
        a = sum(np.roll(a, k, axis) * w for k, w in zip(range(-reach, reach + 1), weights))
    return a


def shingles(boards, relief):
    """Their colour, how high each lies, m, and how much light reaches it."""
    colour = np.zeros((SIDE, SIDE, 3), "f8")
    height = np.zeros((SIDE, SIDE), "f8")
    open_ = np.ones((SIDE, SIDE), "f8")
    side = len(boards)
    board = side // BOARDS
    edges = np.linspace(0, SIDE, ROWS + 1).round().astype(int)
    for top, end in zip(edges[:-1], edges[1:]):
        tall = end - top
        first = int(rng.integers(0, 60))
        x = first
        while x < first + SIDE:
            wide = int(rng.uniform(*WIDE_M) / M)
            left = first + SIDE - x
            if left - wide < WIDE_M[0] / M:
                wide = left  # no sliver at the end of a row
            across = int(rng.integers(0, BOARDS)) * board + int(rng.uniform(12, max(13, board - 12 - wide)))
            along = int(rng.integers(side // 6, side - tall))
            piece = np.s_[along : along + tall, across : across + wide]
            wood = boards[piece]
            wood = 0.78 * wood.mean(2, keepdims=True) + 0.22 * wood
            wood = wood / wood.mean() * np.clip(rng.normal(1, 0.36), 0.35, 2.2)
            wood = wood * (np.array([1.09, 1.0, 0.89]) + rng.normal(0, 0.03, 3))
            down = np.linspace(0, 1, tall)[:, None]
            aside = np.linspace(-1, 1, wide)[None]
            # Dark at the butt, where the wet hangs, and under the butt of the row above.
            butt = np.clip((down - 0.72) / 0.28, 0, 1) ** 1.6
            under = 1 - np.clip(down / 0.1, 0, 1)
            wood = wood * ((1.2 - 0.7 * butt) * (1 - 0.45 * under))[..., None]
            lies = 0.004 + 0.011 * down + rng.uniform(-0.002, 0.003) + rng.uniform(-0.002, 0.002) * aside - 0.0015 * aside**2
            lies = lies + 0.005 * (relief[piece] - 0.5)
            there = np.ones((tall, wide), bool)
            gap = int(rng.integers(2, 5))
            there[:, : gap // 2 + 1] = False
            there[:, wide - (gap - gap // 2) :] = False
            short = int(max(0.0, rng.normal(0.004, 0.006)) / M)  # some end higher than their row
            there[tall - short :] = False
            at = np.ix_(range(top, end), np.arange(x, x + wide) % SIDE)
            colour[at] = wood
            height[at] = np.where(there, lies, 0)
            open_[at] = np.where(there, 1, 0.18)
            x += wide
    return colour, height, open_


def main(folder):
    boards = linear(picture(folder / "wood_planks_grey_diff_2k.jpg", "RGB"))
    colour, height, open_ = shingles(boards, picture(folder / "wood_planks_grey_disp_2k.jpg", "L"))
    shade = np.minimum(open_, 0.6 * blurred(open_, 2.2) + 0.4)
    wet = patches(SIDE / 5, 5)
    colour *= (shade**2 * (0.7 + 0.6 * wet))[..., None]
    # In tufts a finger wide.
    moss = np.clip((patches(SIDE / 7, 5) - 0.63) / 0.2, 0, 1) * np.clip(2 * patches(6, 1) - 0.5, 0, 1)
    moss = moss[..., None]
    colour = LIGHT * colour / colour.mean() * (1 - 0.65 * moss) + 0.65 * moss * np.array(MOSS)
    height = blurred(height, 0.8) + 0.003 * moss[..., 0]
    slope = [(np.roll(height, 1, axis) - np.roll(height, -1, axis)) / (2 * M) for axis in (1, 0)]
    normal = np.dstack([slope[0], -slope[1], np.ones_like(height)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    # What lies lower than what is about it is shaded by it.
    sunk = np.clip(1 + (height - blurred(height, 12)) / 0.03, 0.25, 1)
    save(srgb(colour), folder / "shingle_diff.png")
    save(normal * 0.5 + 0.5, folder / "shingle_nor_gl.png")
    save(np.dstack([sunk, 0.78 - 0.15 * wet + 0.1 * moss[..., 0], np.zeros_like(sunk)]), folder / "shingle_arm.png")


main(Path(sys.argv[1]))
