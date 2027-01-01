# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "scipy==1.18.1", "pillow==13.0.0"]
# ///
"""even_scan.py: take the marks that stand out off a scan that repeats, and leave its grain.

    uv run scripts/visuals/even_scan.py <albedo | nor_gl | arm> <metres a side> <over_m> <within> <picture> <out.png>

The eye finds a repeat by the few spots that stand out in it, which then lie in rows. So the picture's
mean over `over_m` metres, a standard deviation, is held to the mean of the whole: in the albedo to `within`
of it, as a share, a channel at a time, and in the normals, the occlusion and the roughness wholly, where what is
that wide is the scan's own drift and no shape of the ground. What is finer is unchanged, and so is the mean of
the whole, which the map's tints, dust and crevices are set by.

A ground pack goes through it whose `scan` is `Evened` in the map's `surface.ron`, which holds the two numbers
(`scripts/encode-terrain-ktx2.sh`).
"""

import sys

import numpy as np
from PIL import Image
from scipy import ndimage

#: Resolution: how far the mean of the whole may move, in steps of 8 bits.
MEAN_STEPS = 0.5


def linear(value):
    return np.where(value <= 0.04045, value / 12.92, ((value + 0.055) / 1.055) ** 2.4)


def stored(value):
    return np.where(value <= 0.0031308, value * 12.92, 1.055 * value ** (1 / 2.4) - 0.055)


def broad(channel, texels):
    """The mean over so many texels. The picture repeats, so its edges see each other."""
    waves = ndimage.fourier_gaussian(np.fft.rfft2(channel), texels, n=channel.shape[1])
    return np.fft.irfft2(waves, channel.shape)


def even_albedo(channel, texels, within):
    """In light, not in stored steps, and as a factor, so that a spot keeps the contrast of its blades."""
    light = linear(channel)
    uneven = broad(light, texels) / light.mean()
    evened = light * np.clip(uneven, 1 - within, 1 + within) / uneven
    return stored(np.clip(evened * light.mean() / evened.mean(), 0, 1))


def even_data(channel, texels):
    return channel - broad(channel, texels) + channel.mean()


def even_normals(picture, texels):
    normals = np.stack([even_data(channel, texels) for channel in picture * 2 - 1])
    return normals / np.linalg.norm(normals, axis=0) / 2 + 0.5


def main(kind, metres, over_m, within, source, target):
    picture = np.asarray(Image.open(source).convert("RGB"), np.float32).transpose(2, 0, 1) / 255
    texels = float(over_m) * picture.shape[2] / float(metres)
    if kind == "albedo":
        evened = np.stack([even_albedo(channel, texels, float(within)) for channel in picture])
        light = linear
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
    if len(sys.argv) != 7:
        sys.exit(__doc__)
    main(*sys.argv[1:])
