# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "scipy==1.18.1", "pillow==13.0.0"]
# ///
"""even_scan.py: take the marks that stand out off a scan that repeats, and leave its grain.

    uv run scripts/visuals/even_scan.py <albedo | nor_gl | arm> <metres a side> <picture> <out.png>

The eye finds a repeat by the few spots that stand out in it, which then lie in rows. So the picture's
mean over a hand's breadth is held to the mean of the whole: within MOTTLE of it in the albedo, a channel
at a time, and on it in the normals, the occlusion and the roughness, where what is that wide is the scan's
own drift and no shape of the ground. What is finer is unchanged, and so is the mean of the whole, which
the map's tints, dust and crevices are set by.

The ground's packs that grow straw go through it (`scripts/encode-terrain-ktx2.sh`): nothing else covers
their marks.
"""

import sys

import numpy as np
from PIL import Image
from scipy import ndimage

#: Standard deviation of that mean, metres. Taste: the tangle of the blades is finer and stays, a clod is
#: wider.
GRAIN_M = 0.015
#: How far the albedo's mean over that width may lie from the whole's, as a share of it. Taste: about two
#: thirds of the scan lies nearer than that anyway. At half of it the mat is a carpet.
MOTTLE = 0.10
#: Resolution: how far the mean of the whole may move, in steps of 8 bits.
MEAN_STEPS = 0.5


def linear(value):
    return np.where(value <= 0.04045, value / 12.92, ((value + 0.055) / 1.055) ** 2.4)


def stored(value):
    return np.where(value <= 0.0031308, value * 12.92, 1.055 * value ** (1 / 2.4) - 0.055)


def broad(channel, texels):
    """The mean over the grain. The picture repeats, so its edges see each other."""
    return ndimage.gaussian_filter(channel, texels, mode="wrap")


def even_albedo(channel, texels):
    """In light, not in stored steps, and as a factor, so that a spot keeps the contrast of its blades."""
    light = linear(channel)
    uneven = broad(light, texels) / light.mean()
    evened = light * np.clip(uneven, 1 - MOTTLE, 1 + MOTTLE) / uneven
    return stored(np.clip(evened * light.mean() / evened.mean(), 0, 1))


def even_data(channel, texels):
    return channel - broad(channel, texels) + channel.mean()


def even_normals(picture, texels):
    normals = np.stack([even_data(channel, texels) for channel in picture * 2 - 1])
    return normals / np.linalg.norm(normals, axis=0) / 2 + 0.5


def main(kind, metres, source, target):
    picture = np.asarray(Image.open(source).convert("RGB"), np.float32).transpose(2, 0, 1) / 255
    texels = GRAIN_M * picture.shape[2] / float(metres)
    if kind == "albedo":
        evened, light = np.stack([even_albedo(channel, texels) for channel in picture]), linear
    elif kind == "nor_gl":
        evened, light = even_normals(picture, texels), np.asarray
    elif kind == "arm":
        evened, light = np.stack([even_data(channel, texels) for channel in picture]), np.asarray
    else:
        sys.exit(f"unknown map kind: {kind}")
    steps = np.round(np.clip(evened, 0, 1) * 255).astype(np.uint8)
    before, after = (light(one).mean((1, 2), np.float64) for one in (picture, steps / np.float32(255)))
    if kind != "nor_gl" and np.abs(after - before).max() > MEAN_STEPS / 255:
        sys.exit(f"{source}: the mean moved from {before} to {after}")
    Image.fromarray(steps.transpose(1, 2, 0)).save(target, compress_level=1)
    was, now = (
        max(broad(channel, texels).std() for channel in light(one))
        for one in (picture, steps / np.float32(255))
    )
    print(f"even  ▸ {target}: its broad spots spread by {now:.4f} of full scale, {was:.4f} in the scan")


if __name__ == "__main__":
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    main(*sys.argv[1:])
