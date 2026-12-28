"""The square of ground points, and what can be asked of it: values between the points, distances to
lines and areas, slopes, unevenness.

Metres; x runs east and z south from the middle of the map. A field is an array of POINTS x POINTS
values, row 0 in the north, column 0 in the west, the outermost points on the map's edge.
"""

from __future__ import annotations

from typing import NamedTuple

import numpy as np
from scipy import ndimage

#: Ground points a side. The game holds this many (`GRID_RESOLUTION` in `src/terrain_grid.rs`), and
#: a height picture of exactly this size is never resampled.
POINTS = 1025
#: A distance that stands for "none near", in metres or half widths: more than any map is wide, and
#: finite, because fields are read between their points.
FAR = 1e6
# Resolution: where two pieces of a line are equally near, as at every corner, the earlier one keeps
# the point unless the later is nearer by this, metres. Rounding would decide it otherwise, and
# differently on another machine.
TIE_M = 1e-6


class Nearest(NamedTuple):
    """The nearest place of a line, for every ground point."""

    #: Metres to it. Exact up to the reach asked for; beyond that, no less than the reach.
    distance: np.ndarray
    #: 1 to the right of the line as it is walked, -1 to the left. Past an end it passes smoothly
    #: from one to the other, so that two unlike sides meet without a step.
    side: np.ndarray
    #: The line's further columns there, one field each.
    values: np.ndarray
    #: Metres past the line's end, along it; 0 beside the line.
    past_end: np.ndarray


class Grid:
    def __init__(self, side):
        self.side = side
        self.spacing = side / (POINTS - 1)
        line = np.linspace(-side / 2, side / 2, POINTS)
        self.x, self.z = np.meshgrid(line, line)
        self._shift = 0.0

    def bent(self, east, south):
        """This grid with every point moved by the two fields: lines measured on it look bent."""
        bent = Grid(self.side)
        bent.x, bent.z = self.x + east, self.z + south
        bent._shift = max(np.abs(east).max(), np.abs(south).max())
        return bent

    def steps(self, x, z):
        """The row and column of a place, in fractions; outside the map, those of the edge."""
        row, column = ((np.asarray(at, float) + self.side / 2) / self.spacing for at in (z, x))
        return np.clip(row, 0, POINTS - 1), np.clip(column, 0, POINTS - 1)

    def sample(self, field, x, z):
        """`field` at any places, straight between the ground points."""
        row, column = self.steps(x, z)
        read = ndimage.map_coordinates(field, [row.ravel(), column.ravel()], order=1)
        return read.reshape(row.shape)

    def waves(self, shape):
        """Unevenness about 0: hills about `over_m` wide, `by` high (a standard deviation)."""
        grain = np.random.default_rng(shape.seed).standard_normal((POINTS, POINTS))
        field = ndimage.gaussian_filter(grain, shape.over_m / self.spacing, mode="wrap")
        return shape.by * field / field.std()

    def smooth(self, field, over_m):
        return ndimage.gaussian_filter(field, over_m / self.spacing)

    def slope_deg(self, heights, blur_steps=0.0):
        """The steepest way down at every point. `heights` may be any window of the map;
        `blur_steps` evens out the grid's own creases first."""
        if blur_steps:
            heights = ndimage.gaussian_filter(heights, blur_steps)
        return np.degrees(np.arctan(np.hypot(*np.gradient(heights, self.spacing))))

    def distance_to(self, area):
        """Metres from every point to the nearest point of `area`."""
        if not area.any():
            return np.full(area.shape, FAR)
        return ndimage.distance_transform_edt(~area) * self.spacing

    def nearest(self, line, reach):
        """The nearest place of `line` (x, z, further columns) to every point within `reach`."""
        line = np.asarray(line, float)
        shape = self.x.shape
        found = Nearest(
            np.full(shape, FAR),
            np.ones(shape),
            np.zeros((line.shape[1] - 2, *shape)),
            np.zeros(shape),
        )
        last = len(line) - 2
        for i, (start, end) in enumerate(zip(line, line[1:])):
            window = self.window(start, end, reach)
            along = end[:2] - start[:2]
            squared = along @ along
            length = np.sqrt(squared)
            x, z = self.x[window] - start[0], self.z[window] - start[1]
            place = (x * along[0] + z * along[1]) / squared
            share = np.clip(place, 0, 1)
            distance = np.hypot(x - share * along[0], z - share * along[1])
            nearer = distance < found.distance[window] - TIE_M
            across = (along[0] * z - along[1] * x) / length
            past = np.zeros_like(place)
            if i == 0:
                past += np.maximum(-place, 0) * length
            if i == last:
                past += np.maximum(place - 1, 0) * length
            found.distance[window][nearer] = distance[nearer]
            found.side[window][nearer] = np.clip(across / np.maximum(distance, 1e-6), -1, 1)[nearer]
            found.past_end[window][nearer] = past[nearer]
            for field, a, b in zip(found.values, start[2:], end[2:]):
                field[window][nearer] = (a + share * (b - a))[nearer]
        return found

    def window(self, start, end, reach):
        """Rows and columns that hold every point within `reach` of a straight piece."""
        reach = reach + self._shift
        low, high = np.minimum(start, end)[:2] - reach, np.maximum(start, end)[:2] + reach
        first, last = self.steps(*low), self.steps(*high)
        return tuple(slice(int(a), int(b) + 2) for a, b in zip(first, last))


def soften(line, piece_m, rounding_m):
    """The drawn line in even pieces of about `piece_m`, every column rounded over `rounding_m` (a
    standard deviation) along it. Its two ends stay where they are."""
    line = np.asarray(line, float)
    along = lengths(line)
    even = np.linspace(0, along[-1], max(int(along[-1] / piece_m), 2))
    pieces = np.stack([np.interp(even, along, column) for column in line.T], axis=1)
    rounded = ndimage.gaussian_filter1d(pieces, rounding_m / piece_m, axis=0, mode="nearest")
    rounded[[0, -1]] = pieces[[0, -1]]
    return rounded


def lengths(line):
    """Metres along the line from its start to each of its points."""
    return np.r_[0, np.cumsum(np.hypot(*np.diff(line[:, :2], axis=0).T))]


class Walk:
    """A line as it is followed: places by the metres walked along it."""

    def __init__(self, line):
        self.points, self.along = line, lengths(line)
        ahead = np.gradient(line, axis=0)
        self.ahead = ahead / np.hypot(*ahead.T)[:, None]

    def nearest(self, x, z):
        """The metres walked at the place nearest to a point, and how far the point is from it."""
        piece = np.diff(self.points, axis=0)
        away = np.array([x, z]) - self.points[:-1]
        share = clamp((away * piece).sum(axis=1) / (piece * piece).sum(axis=1))
        off = np.hypot(*(away - share[:, None] * piece).T)
        best = off.argmin()
        return self.along[best] + share[best] * np.hypot(*piece[best]), off[best]

    def stretch(self, start, end):
        """The metres walked at the places nearest to two points, the lesser first."""
        return sorted(self.nearest(*point)[0] for point in (start, end))

    def at(self, metres):
        """The place, and the unit vectors ahead and to the right."""
        columns = (*self.points.T, *self.ahead.T)
        x, z, *ahead = (np.interp(metres, self.along, column) for column in columns)
        ahead = np.array(ahead) / np.hypot(*ahead)
        return np.array([x, z]), ahead, np.array([-ahead[1], ahead[0]])


def fade(value, pair):
    """How far `value` has come from the pair's first number (0) to its second (1); it runs on past
    both, so that waves can be added before it is held to 0..1."""
    none, full = pair
    return (value - none) / (full - none)


def clamp(value):
    return np.clip(value, 0, 1)


def between(pair, waves):
    """A width that wanders from the pair's first number to its second, half way where the waves are 0."""
    least, most = pair
    return least + (most - least) * smooth(0.5 + waves)


def smooth(share):
    """Held to 0..1, without a crease at either end."""
    share = clamp(share)
    return share * share * (3 - 2 * share)
