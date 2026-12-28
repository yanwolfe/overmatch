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


def accidents(drawing, *names):
    """The random numbers of what has these names. A candidate's are drawn before it is tested, so
    that a refused one shifts none of the others."""
    marks = (zlib.crc32(str(name).encode()) for name in names)
    return np.random.default_rng([drawing.placing.seed, *marks])


def outline(half, x, z, yaw):
    """The corners of a turned rectangle, in order round it."""
    (a, b), cos, sin = half, np.cos(yaw), np.sin(yaw)
    corners = ((-a, -b), (a, -b), (a, b), (-a, b))
    return np.array([(x + u * cos + v * sin, z - u * sin + v * cos) for u, v in corners])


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
    a, b = (east + west) / 2, (south + north) / 2
    cos, sin = math.cos(one.yaw), math.sin(one.yaw)
    half = (east - west) / 2, (south - north) / 2
    return half, one.x + a * cos + b * sin, one.z - a * sin + b * cos, one.yaw


def against(share, places, half, x, z, yaw, reach, edge_m):
    """Raises `share` to 1 round a turned rectangle, as `outline` takes it; over the last `edge_m` before
    `reach` it falls to 0. `places` are the x and the z of its values, on a square of ground points."""
    far = np.hypot(*half) + reach
    line = places[0][0]
    window = tuple(slice(*np.searchsorted(line, (middle - far, middle + far))) for middle in (z, x))
    east, south = places[0][window] - x, places[1][window] - z
    cos, sin = np.cos(yaw), np.sin(yaw)
    beside = np.abs(east * cos - south * sin) - half[0]
    along = np.abs(east * sin + south * cos) - half[1]
    past = np.hypot(np.maximum(beside, 0), np.maximum(along, 0))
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
