# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "pillow==13.0.0"]
# ///
"""painted_planks.py: planks stood side by side, their paint peeling, put together by this script out of a scan.

    uv run scripts/visuals/painted_planks.py <folder>

Reads the 4k colour and normals of Poly Haven's wood_peeling_paint_weathered (CC0) in <folder> and writes
`painted_planks_{diff,nor_gl,arm}.png` there, which `scripts/encode-terrain-ktx2.sh surfaces` cuts. The picture is
SPAN_M a side and repeats both ways, its planks upright. Where the scan's paint lies ours does, near white, so that
a door's own colour can only darken it; where the scan is bare, ours is grey wood.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIDE = 2048  # Resolution: the side drawn, twice what is shipped
PLANKS = 8
PLANK_M = 0.162  # five to a door's leaf, 81 cm wide
SPAN_M = PLANKS * PLANK_M
SCAN_M = 0.762  # Poly Haven's `dimensions`
GAP_M = 0.004  # between two planks
PAINT = 0.72  # linear: near white, a little of it chalked off
WOOD = (0.34, 0.29, 0.23)  # linear: pine, a few winters bare
KEPT = 0.6  # how much of the scan's own light and dark its paint keeps
THIN = 0.82  # the light of ours where the scan has lost its paint and we have not
# The share of the planks that has lost its paint. The scan has lost a third; more than this veins a white
# frame like marble.
BARE = 0.04
MELT_M = 0.10  # over this one piece of a plank goes over into the next
rng = np.random.default_rng(3)


def picture(path, size):
    """The scan's picture, its boards turned upright, `size` texels high and wide."""
    lying = Image.open(path).convert("RGB")
    return np.asarray(lying.rotate(90, expand=True).resize(size, Image.LANCZOS)) / 255


def linear(a):
    return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)


def srgb(a):
    a = np.clip(a, 0, 1)
    return np.where(a <= 0.0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - 0.055)


def save(a, path):
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype("u1")).save(path)


def blurred(a, texels):
    reach = int(3 * texels + 1)
    weights = np.exp(-0.5 * (np.arange(-reach, reach + 1) / texels) ** 2)
    weights /= weights.sum()
    for axis in (0, 1):
        a = sum(np.roll(a, k, axis) * w for k, w in zip(range(-reach, reach + 1), weights))
    return a


def main(folder):
    wide = SIDE // PLANKS
    metre = SPAN_M / SIDE
    size = (round(SCAN_M / metre),) * 2
    colour = linear(picture(folder / "wood_peeling_paint_weathered_diff_4k.jpg", size))
    lies = picture(folder / "wood_peeling_paint_weathered_nor_gl_4k.png", size) * 2 - 1
    # Turned a quarter with its boards: what leant right leans up.
    lies = np.dstack([-lies[..., 1], lies[..., 0], lies[..., 2]])

    # A plank is two pieces of the scan, one over each half and gone at the other's middle, so none shows a
    # knot twice and the picture repeats.
    scan = np.dstack([colour, lies])
    half = np.abs((np.arange(SIDE) + 0.5) / SIDE * 2 - 1) - 0.5
    over = np.clip(half * SPAN_M / 2 / MELT_M + 0.5, 0, 1)[:, None, None]
    planks = []
    for _ in range(PLANKS):
        pieces = []
        for _ in range(2):
            left, up = rng.integers(0, size[0] - wide), rng.integers(0, size[1])
            pieces.append(scan[(np.arange(SIDE) + up) % size[1], left : left + wide])
        # The second lies over the joint of the picture's end and its start, so it is taken from there on.
        pieces[1] = np.roll(pieces[1], SIDE // 2, 0)
        planks.append(pieces[0] * (1 - over) + pieces[1] * over)
    colour, normal = np.split(np.hstack(planks), 2, axis=2)

    # The scan's paint is a cold dark, its bare wood warm: how much more red than blue it is tells them apart.
    # Larger bare places go first, and flecks keep their paint.
    ratio = colour[..., 0] / (colour[..., 2] + 0.02)
    warm = np.log(ratio) + 0.6 * np.log(blurred(ratio, 6))
    from_ = np.quantile(warm, 1 - BARE)
    bare = np.clip((warm - from_) / 0.12 + 0.5, 0, 1)[..., None]
    lost = np.clip((np.log(ratio) - np.quantile(np.log(ratio), 0.6)) / 0.15 + 0.5, 0, 1)[..., None]
    light = colour.mean(2, keepdims=True)
    painted = light[lost[..., 0] < 0.5].mean()
    paint = np.clip(1 + KEPT * (light / painted - 1), 0.5, 1.2)
    paint = PAINT * (paint * (1 - lost) + THIN * lost)
    wood = np.array(WOOD) * (light / light[bare[..., 0] > 0.5].mean())
    shade = np.repeat(rng.normal(1, 0.05, PLANKS), wide)[None, :, None]
    drawn = (paint * (1 - bare) + wood * bare) * shade

    # Between two planks lies a gap, and their edges are rounded into it.
    off = np.abs((np.arange(SIDE) + 0.5) % wide - wide / 2) - wide / 2  # texels from the nearest edge, negative
    gap = np.clip(1 + (off * metre + GAP_M / 2) / 0.001, 0, 1)[None, :]
    round_ = np.clip(1 + (off * metre + GAP_M / 2) / 0.004, 0, 1)[None, :]
    side = np.sign((np.arange(SIDE) + 0.5) % wide - wide / 2)[None, :]
    normal[..., 0] += 0.8 * round_ * side
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    drawn = drawn * (1 - 0.9 * gap[..., None]) * (1 - 0.25 * round_[..., None])
    save(srgb(drawn), folder / "painted_planks_diff.png")
    save(normal * 0.5 + 0.5, folder / "painted_planks_nor_gl.png")
    rough = 0.58 + 0.32 * bare[..., 0]
    save(np.dstack([1 - 0.7 * gap + np.zeros_like(rough), rough, np.zeros_like(rough)]), folder / "painted_planks_arm.png")


main(Path(sys.argv[1]))
