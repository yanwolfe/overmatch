#!/usr/bin/env python3
"""surface_noise.py — generate the one noise every grain of a tank's surface reads.

    python3 scripts/visuals/surface_noise.py <out.ktx2>

128³ texels of four octaves of gradient noise, repeating in all three directions: the slope along x,
y and z in R, G and B, the height in A, so one read gives a shader both. Stored as `v / span + 0.5`,
linear, with a full chain of box-filtered levels, whose last is the average the shader falls back to
far away (`assets/shaders/surface_noise.wesl`: `NOISE_SLOPE`).

Deterministic: the lattice's directions come from an integer hash.
"""

from __future__ import annotations

import sys

import numpy as np

import volume_ktx2

#: Texels along each edge.
SIZE = 128
#: Cells of each octave along the edge, and how much each octave weighs against the one before.
CELLS = (4, 8, 16, 32)
FALLOFF = 0.52
#: What the stored 0..1 spans: a slope of ±12 per repeat, a height of ±1.
SPAN = np.array([24.0, 24.0, 24.0, 2.0], dtype=np.float32)


def directions(cells: int, seed: int) -> np.ndarray:
    """A direction of length 1.4 for each lattice point, by the PCG3D hash (Jarzynski and Olano)."""
    axis = np.arange(cells, dtype=np.uint32)
    x, y, z = np.meshgrid(axis + np.uint32(seed), axis + np.uint32(seed * 7),
                          axis + np.uint32(seed * 13), indexing="ij")
    x, y, z = (v * np.uint32(1664525) + np.uint32(1013904223) for v in (x, y, z))
    for shift in (True, False):
        x = x + y * z
        y = y + z * x
        z = z + x * y
        if shift:
            x, y, z = (v ^ (v >> np.uint32(16)) for v in (x, y, z))
    up = (x >> np.uint32(8)) / 2.0**23 - 1.0
    turn = (y >> np.uint32(8)) / 2.0**24 * 2.0 * np.pi
    flat = np.sqrt(np.maximum(1.0 - up * up, 0.0))
    return 1.4 * np.stack([flat * np.cos(turn), flat * np.sin(turn), up], -1).astype(np.float32)


def octave(cells: int, seed: int) -> np.ndarray:
    """Slope per repeat (xyz) and height (w) of one octave at every texel's middle, `[x, y, z, 4]`."""
    at = (np.arange(SIZE, dtype=np.float32) + 0.5) / SIZE * cells
    cell, into = at.astype(int), at % 1.0
    ease = into**3 * (into * (into * 6 - 15) + 10)
    rate = 30 * into**2 * (into * (into - 2) + 1)
    lattice = directions(cells, seed)
    out = np.zeros((SIZE, SIZE, SIZE, 4), dtype=np.float32)
    for corner in np.ndindex(2, 2, 2):
        index = [(cell + c) % cells for c in corner]
        direction = lattice[np.ix_(*index)]
        shape = [(-1, 1, 1), (1, -1, 1), (1, 1, -1)]
        value = sum(direction[..., i] * (into - corner[i]).reshape(shape[i]) for i in range(3))
        weight = [(ease if c else 1 - ease).reshape(shape[i]) for i, c in enumerate(corner)]
        change = [(rate if c else -rate).reshape(shape[i]) for i, c in enumerate(corner)]
        share = weight[0] * weight[1] * weight[2]
        out[..., 3] += share * value
        for i in range(3):
            others = weight[(i + 1) % 3] * weight[(i + 2) % 3]
            out[..., i] += share * direction[..., i] + change[i] * others * value
    out[..., :3] *= cells
    return out


def levels() -> list[bytes]:
    """The levels, largest first, each a run of RGBA8 texels with x fastest."""
    noise = sum(FALLOFF**i * octave(cells, i + 1) for i, cells in enumerate(CELLS))
    chain = []
    while True:
        texels = np.clip(np.rint((noise / SPAN + 0.5) * 255.0), 0, 255).astype(np.uint8)
        chain.append(texels.transpose(2, 1, 0, 3).tobytes())
        side = noise.shape[0]
        if side == 1:
            return chain
        noise = noise.reshape(side // 2, 2, side // 2, 2, side // 2, 2, 4).mean((1, 3, 5))


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    out = volume_ktx2.encode((SIZE, SIZE, SIZE), levels())
    with open(sys.argv[1], "wb") as file:
        file.write(out)
    print(f"ktx2  ▸ surface noise at {SIZE}³ — {len(out) / 1e6:.1f} MB")


if __name__ == "__main__":
    main()
