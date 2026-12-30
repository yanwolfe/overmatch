# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "pillow==13.0.0"]
# ///
"""log_ends.py: sawn ends of firewood, out of one scan of a tree's.

    uv run scripts/visuals/log_ends.py <folder>

Reads the 2K-JPG pack TreeEnd002 of ambientCG (CC0), unpacked into <folder>, and writes
`log_ends_{diff,nor_gl,arm}.png` there, which `scripts/encode-terrain-ktx2.sh surfaces` cuts. A square between the
heart and the bark, where the rings run in arcs, is mirrored both ways, so it repeats without a seam: a split log's
end shows a hand's breadth of it, too little to tell.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

# The square, texels of the scan: its west and north edge, and its side. The heart lies at its south-east corner.
WEST, NORTH, SIDE = 330, 420, 700


def cut(folder, name):
    picture = Image.open(folder / f"TreeEnd002_2K-JPG_{name}.jpg").convert("RGB")
    square = picture.crop((WEST, NORTH, WEST + SIDE, NORTH + SIDE)).resize((1024, 1024), Image.LANCZOS)
    return np.asarray(square) / 255


def mirrored(a, turns=(1, 1, 1)):
    """`a` and its mirror images, four in a square. `turns`: what becomes of a normal map's x and y there."""
    across = a[:, ::-1] if turns[0] > 0 else a[:, ::-1] * (-1, 1, 1) + (1, 0, 0)
    row = np.concatenate([a, across], axis=1)
    down = row[::-1] if turns[1] > 0 else row[::-1] * (1, -1, 1) + (0, 1, 0)
    return np.concatenate([row, down], axis=0)


def save(a, path):
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype("u1")).save(path)


def main(folder):
    save(mirrored(cut(folder, "Color")), folder / "log_ends_diff.png")
    save(mirrored(cut(folder, "NormalGL"), (-1, -1, 1)), folder / "log_ends_nor_gl.png")
    rough = mirrored(cut(folder, "Roughness"))
    save(
        np.stack([np.ones_like(rough[..., 0]), rough[..., 0], np.zeros_like(rough[..., 0])], 2),
        folder / "log_ends_arm.png",
    )


main(Path(sys.argv[1]))
