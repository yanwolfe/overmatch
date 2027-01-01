"""Where a thing stands, what ground it covers, and whether two of them meet."""

from __future__ import annotations

import math
import zlib
from typing import NamedTuple

import numpy as np

from .plane import smooth


class Placed(NamedTuple):
    """An object's kind and where its origin stands. `yaw` turns +z toward +x, radians."""

    kind: str
    x: float
    z: float
    yaw: float


class Lane(NamedTuple):
    """A way that a tank takes between two plots: the middle of it from one place to another, [x, z] each, and how
    wide it stays clear."""

    start: tuple
    end: tuple
    clear_m: float

    def outline(self, grown=0.0):
        (x0, z0), (x1, z1) = self.start, self.end
        half = self.clear_m / 2, math.dist(self.start, self.end) / 2
        return outline(wider(half, grown), (x0 + x1) / 2, (z0 + z1) / 2, math.atan2(x1 - x0, z1 - z0))


def out_of(yaw, x, z):
    """What lies `x` and `z` from the origin in the frame of a thing turned by `yaw`, in the map's: how far
    east and how far south."""
    cos, sin = np.cos(yaw), np.sin(yaw)
    return x * cos + z * sin, z * cos - x * sin


def into(yaw, east, south):
    """And back: the `x` and the `z` of what lies so far east and south."""
    cos, sin = np.cos(yaw), np.sin(yaw)
    return east * cos - south * sin, east * sin + south * cos


def accidents(drawing, *names):
    """The random numbers of what has these names. A candidate's are drawn before it is tested, so
    that a refused one shifts none of the others."""
    marks = (zlib.crc32(str(name).encode()) for name in names)
    return np.random.default_rng([drawing.placing.seed, *marks])


def one_of(shares, lot):
    """The name that a `lot` from 0 to 1 falls on, each by its share; None for what the shares leave over."""
    so_far = 0.0
    for name, share in shares.items():
        so_far += share
        if lot < so_far or math.isclose(so_far, 1):
            return name
    return None


def reach(along, most_m):
    """For each place along a road the two ends of its plot: half way to the next place, and at most so far."""
    for k, metres in enumerate(along):
        first = max([metres - most_m, *((one + metres) / 2 for one in along[max(k - 1, 0) : k])])
        last = min([metres + most_m, *((metres + one) / 2 for one in along[k + 1 : k + 2])])
        yield first, last


def outline(half, x, z, yaw):
    """The corners of a turned rectangle, in order round it."""
    a, b = half
    corners = np.array([(-a, -b), (a, -b), (a, b), (-a, b)])
    return np.stack(out_of(yaw, *corners.T), axis=-1) + (x, z)


def apart(first, second):
    """Whether a line fits between two rectangles, or a rectangle and a point: if one does, one
    along a side does."""
    for corners in (first, second):
        for a, b in zip(corners[:2], corners[1:3]):
            normal = np.array([a[1] - b[1], b[0] - a[0]])
            one, other = first @ normal, second @ normal
            if one.max() < other.min() or other.max() < one.min():
                return True
    return False


def wider(half, by):
    return half[0] + by, half[1] + by


def covers(bounds, one):
    """The turned rectangle that a construction of these `Bounds` covers where `one` stands, as `outline`
    takes it. It need not lie about the thing's origin."""
    west, north, east, south = bounds
    x, z = out_of(one.yaw, (east + west) / 2, (south + north) / 2)
    return ((east - west) / 2, (south - north) / 2), one.x + x, one.z + z, one.yaw


def against(share, places, half, x, z, yaw, reach, edge_m):
    """Raises `share` to 1 round a turned rectangle, as `outline` takes it; over the last `edge_m` before
    `reach` it falls to 0. `places` are the x and the z of its values, on a square of ground points."""
    far = np.hypot(*half) + reach
    line = places[0][0]
    window = tuple(slice(*np.searchsorted(line, (middle - far, middle + far))) for middle in (z, x))
    beside, along = into(yaw, places[0][window] - x, places[1][window] - z)
    past = np.hypot(np.maximum(np.abs(beside) - half[0], 0), np.maximum(np.abs(along) - half[1], 0))
    np.maximum(share[window], smooth((reach - past) / edge_m), out=share[window])


def round_props(places, apart_m, props, sizes, within_m):
    """The share of every place that lies `within_m` of a prop. It fades over as much as the places lie apart,
    `apart_m`, so that a pole in the middle of four is not lost."""
    share = np.zeros_like(places[0])
    for one in props:
        against(share, places, *covers(sizes[one.kind], one), within_m + apart_m / 2, apart_m)
    return share


def open_ground(rules):
    """The rectangle of an open piece of ground."""
    yaw = math.radians(rules.heading_deg)
    nearest, farthest = rules.ahead_m
    middle, half = (nearest + farthest) / 2, (rules.across_m / 2, (farthest - nearest) / 2)
    x, z = rules.at
    return outline(half, x + middle * math.sin(yaw), z + middle * math.cos(yaw), yaw)
