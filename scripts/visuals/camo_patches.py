#!/usr/bin/env python3
"""camo_patches.py — generate the shared `patches` camouflage pattern.

    python3 scripts/visuals/camo_patches.py <out.png>

A mask like `camo_stripes.py`'s, which owns what the channels mean: here one colour only, in R.

THE LOOK: large rounded patches of one colour over the base paint, a third of the surface, with a
soft sprayed edge. The share is the German two-colour "tropical" order of 1942, about two parts of
the first colour to one of the second (`.agents/scratch/factory-and-field-paint-2026-12-26.md`);
the patches' shape and size are ASSUMED, a design choice. Tiles seamlessly and is deterministic, by
the same means as the stripes.
"""

from __future__ import annotations

import sys

import numpy as np
from PIL import Image

from camo_stripes import SIZE, periodic_noise

#: Fixed so the generated file is reproducible; picked by eye for an even spread without crumbs.
SEED = 1952
#: Share of the surface the second colour covers.
SHARE = 1.0 / 3.0
#: Half-width of the sprayed edge, in units of the noise's own spread. ASSUMED.
EDGE = 0.16


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    rng = np.random.default_rng(SEED)
    axis = (np.arange(SIZE, dtype=np.float64) + 0.5) / SIZE
    u, v = np.meshgrid(axis, axis)
    # The plane is bent before the patches are laid on it, so no edge runs straight; a finer noise on
    # top would leave crumbs, which repeat on a tank where the eye finds them.
    bent_u = u + periodic_noise(u, v, rng, terms=30, max_freq=8, amplitude=0.035)
    bent_v = v + periodic_noise(u, v, rng, terms=30, max_freq=8, amplitude=0.035)
    field = periodic_noise(bent_u, bent_v, rng, terms=60, max_freq=5, amplitude=1.0)
    field /= field.std()
    level = np.quantile(field, 1.0 - SHARE)
    edge = np.clip((field - level + EDGE) / (2.0 * EDGE), 0.0, 1.0)
    first = edge * edge * (3.0 - 2.0 * edge)
    mask = np.stack([first, np.zeros_like(first), np.zeros_like(first)], axis=-1)
    Image.fromarray(np.round(mask * 255.0).astype(np.uint8), mode="RGB").save(sys.argv[1])
    print(f"patches ▸ {sys.argv[1]}: coverage {first.mean():.2f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
