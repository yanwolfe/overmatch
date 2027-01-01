# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "pillow==13.0.0"]
# ///
"""plaster.py: the limed plaster of a house's walls, put together from two scans.

    uv run scripts/visuals/plaster.py <folder>

Reads the 2K-JPG packs PaintedPlaster017 and Plaster007 of ambientCG (CC0), unpacked into <folder>, and writes
`plaster_{diff,nor_gl,arm}.png` there, which `scripts/encode-terrain-ktx2.sh surfaces` cuts. The first gives the
brush's strokes and the relief, drawn out to twice their height, since it is half as high as it is wide; the
second the stains of what lies under the lime. Neither keeps its colour: the picture is a pale grey, and what lime
it is `materials/visuals.ron` says.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image

SIDE = 2048  # Resolution: the side drawn, twice what is shipped
LIGHT = 0.80  # linear: the picture's mean, near white, so that a house's own colour can only darken it
STROKES, STAINS = 0.35, 0.45  # how much of each scan's own light and dark is kept
ROUGH = 0.88  # dry lime


def scan(path):
    """A scan's picture, drawn out to the square, and how many times its height that is."""
    picture = Image.open(path).convert("RGB")
    square = picture.resize((SIDE, SIDE), Image.LANCZOS)
    return np.asarray(square) / 255, picture.width / picture.height


def linear(a):
    return np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)


def srgb(a):
    a = np.clip(a, 0, 1)
    return np.where(a <= 0.0031308, a * 12.92, 1.055 * a ** (1 / 2.4) - 0.055)


def save(a, path):
    Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype("u1")).save(path)


def kept(a, share):
    """`a`'s own light and dark about 1, `share` of it."""
    return 1 + share * (a / a.mean((0, 1)) - 1)


def main(folder):
    strokes, _ = scan(folder / "PaintedPlaster017_2K-JPG_Color.jpg")
    stains, _ = scan(folder / "Plaster007_2K-JPG_Color.jpg")
    grey = linear(strokes).mean(2, keepdims=True)
    save(srgb(LIGHT * kept(grey, STROKES) * kept(linear(stains), STAINS)), folder / "plaster_diff.png")
    relief, higher = scan(folder / "PaintedPlaster017_2K-JPG_NormalGL.jpg")
    # What is drawn out climbs as much less steeply.
    normal = (relief * 2 - 1) * (1, 1 / higher, 1)
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    save(normal * 0.5 + 0.5, folder / "plaster_nor_gl.png")
    save(np.full((SIDE, SIDE, 3), (1, ROUGH, 0)), folder / "plaster_arm.png")


main(Path(sys.argv[1]))
