"""Faces put together into what is drawn of a thing of boards, logs and straw: `Skins` gathers them into one patch for
each solid and surface, so that a stack of a hundred logs is a few parts.

Each face has its grain along the picture's v. On a sheet it lies on one of its surface's `Strip`s, somewhere along it.
"""

import random
from typing import NamedTuple

import drawn
from drawn import Patch, add, cross, dot, unit


def noise(seed):
    """Smooth chance, -1 to 1: `at(name, x, z, over)` changes over about `over` metres, each name its own way."""
    kept = {}

    def lot(*key):
        if key not in kept:
            kept[key] = random.Random(repr((seed, *key))).uniform(-1, 1)
        return kept[key]

    def at(name, x, z, over):
        i, j = x // over, z // over
        s, t = (p * p * (3 - 2 * p) for p in (x / over - i, z / over - j))
        low, high = (
            lot(name, over, i, row) * (1 - s) + lot(name, over, i + 1, row) * s for row in (j, j + 1)
        )
        return low * (1 - t) + high * t

    return at


class Strip(NamedTuple):
    """A level band of a sheet that shows one matter from edge to edge, between two heights down it, m."""

    side_m: float
    low_m: float
    high_m: float
    #: Whether its grain runs along the picture's u.
    lying: bool


# Bands of the sheets `straw_and_hay` and `farm_wood`, whose sides `assets/materials/visuals.ron` states.
STREWN = (Strip(2.5, 1.66, 2.01, False),)
GREY_BOARDS = tuple(Strip(3.2, low, high, True) for low, high in ((0.02, 0.24), (0.28, 0.5), (0.54, 0.76)))
DARK_BOARD = (Strip(3.2, 0.28, 0.5, True),)
BROWN_BOARD = (Strip(3.2, 1.93, 2.09, True),)
BLUE_BOARD = (Strip(3.2, 2.13, 2.33, True),)


class Skins:
    def __init__(self, solids, strips, near):
        """`strips`: by surface, the bands that its faces lie on, for a surface that is a sheet; a face of any other
        is given its place in the picture. `near`: whether the patches hang on the `solids`."""
        self.solids = {solid.name: (solid, list(solid.planes())) for solid in solids}
        self.strips, self.near, self.parts = strips, near, {}
        self.rng = random.Random(7)

    def bearer(self, places):
        """The solid that the middle of these places lies in, or is nearest to."""
        middle = tuple(sum(axis) / len(places) for axis in zip(*places))
        return min(self.solids, key=lambda name: max(dot(n, middle) - out for n, out in self.solids[name][1]))

    def face(self, surface, places, down=None, shades=None, uvs=None, normals=None):
        """A flat face of three or four corners, counter-clockwise from outside: the picture's v runs along `down`, or
        each corner has its place in `uvs`. `shades` are how light it is at each corner, 0 to 1, and `normals` the way
        each faces where the face is a piece of something round."""
        normal = unit(cross(add(places[1], places[0], -1), add(places[2], places[0], -1)))
        if uvs is None:
            down = unit(add(down, normal, -dot(down, normal)))
            right = cross(normal, down)
            uvs = self.laid(surface, [(dot(at, right), dot(at, down)) for at in places])
        part = self.parts.setdefault((self.bearer(places), surface), ([], [], []))
        corners, triangles, tones = part
        first = len(corners)
        corners += list(zip(places, normals or [normal] * len(places), uvs))
        tones += shades or [1.0] * len(places)
        triangles += [(first, first + k, first + k + 1) for k in range(1, len(places) - 1)]

    def laid(self, surface, uvs):
        """The places moved onto one of the surface's strips, and drawn together where it is smaller than they are."""
        strip = self.rng.choice(self.strips[surface])
        # A quarter turn and no mirroring, for the picture's relief.
        flat = [(v, -u) if strip.lying else (u, v) for u, v in uvs]
        edge, out = 0.01, []
        bands = (edge, strip.side_m - edge), (strip.low_m, strip.high_m)
        for axis, (low, high) in zip(zip(*flat), bands):
            first, span = min(axis), max(axis) - min(axis)
            share = min(1.0, (high - low) / span)
            start = low + self.rng.random() * (high - low - span * share)
            out.append([start + (value - first) * share for value in axis])
        return list(zip(*out))

    def box(self, surface, middle, axes, half, faces, grain, shades):
        """A box along three unit `axes`, right-handed. `faces` names those drawn, small before the middle and capital
        past it; `grain` is the axis the picture's v runs along, and `shades` are those at its two ends."""
        for i, names in enumerate(("xX", "yY", "zZ")):
            for sign, name in zip((-1, 1), names):
                if name not in faces:
                    continue
                j, k = (i + 1) % 3, (i + 2) % 3
                ring = [(-1, -1), (1, -1), (1, 1), (-1, 1)][::sign]
                places, tones = [], []
                for a, b in ring:
                    way = {i: sign, j: a, k: b}
                    at = middle
                    for axis in range(3):
                        at = add(at, axes[axis], way[axis] * half[axis])
                    places.append(at)
                    tones.append(shades[way[grain] > 0])
                along = axes[grain if grain != i else j]
                self.face(surface, places, tuple(-v for v in along), tones)

    def patches(self):
        out = []
        for (bearer, surface), (corners, triangles, shades) in sorted(self.parts.items()):
            patch = Patch(f"{bearer} {surface}", None, corners, triangles, surface, True, tuple(shades))
            out.append(drawn.hung(patch, self.solids[bearer][0]) if self.near else patch)
        return out
