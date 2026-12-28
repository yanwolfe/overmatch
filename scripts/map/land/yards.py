"""What people make of the ground round their houses: a plot of turf that no plough comes to, the ways they
walk and drive across it, worn bare, and mud where every way passes."""

from __future__ import annotations

import itertools
import math
from typing import NamedTuple

import numpy as np

from .plane import FAR, clamp, fade
from .room import Placed, apart, covers, outline, wider

# Resolution: a way round a house turns this far out from its corners, metres, and comes no nearer to its
# walls than half of that.
ROUND_CORNER_M = 1.2


class Plot(NamedTuple):
    """A house's ground beside a street: from the road back past the house, between two places along it."""

    house: Placed
    road: str
    #: 1 for the right of the road, -1 for the left.
    side: int
    #: The metres walked along the road at its two ends.
    first: float
    last: float
    #: Where one comes in, on the line of the fences.
    way_in: tuple[float, float]


class Yards(NamedTuple):
    """Shares of every place."""

    plots: np.ndarray
    bare: np.ndarray
    mud: np.ndarray


class House:
    def __init__(self, placed, doors, bounds):
        self.placed, self.at = placed, (placed.x, placed.z)
        self.half, *self.stands = covers(bounds, placed)
        cos, sin = math.cos(placed.yaw), math.sin(placed.yaw)
        self.doors = [(placed.x + x * cos + z * sin, placed.z - x * sin + z * cos) for x, z in doors]

    def door(self, toward):
        """The door nearest to a place."""
        return min(self.doors, key=lambda one: math.dist(one, toward))

    def outline(self, grown):
        return outline(wider(self.half, grown), *self.stands)

    def front(self, door):
        """The strip along the wall that a door is in, from corner to corner."""
        return sorted(self.outline(ROUND_CORNER_M).tolist(), key=lambda one: math.dist(one, door))[:2]

    def way(self, start, door):
        """The shortest way from a place to a door that goes round the house."""
        walls, corners = self.outline(ROUND_CORNER_M / 2), self.outline(ROUND_CORNER_M).tolist()
        turns = [(), *((one,) for one in corners)]
        turns += [(corners[k - i], corners[k - 1 + i]) for k in range(4) for i in (0, 1)]
        ways = ([start, *turn, door] for turn in turns)
        clear = (way for way in ways if all(apart(walls, np.array(one)) for one in itertools.pairwise(way)))
        return min(clear, key=lambda way: sum(math.dist(*one) for one in itertools.pairwise(way)))


def lay_out(drawing, grid, standing, sizes):
    """The plots, and what is worn on them. A house beside a street has its plot there, one drawn by hand has
    turf round it and a way to the road and to the next such house. `sizes` holds the `Bounds` of each kind of
    building and prop."""
    rules = drawing.paint.yards
    beside_street = {plot.house: plot for plot in standing.plots}
    houses = [
        House(one, drawing.building_kinds[one.kind].doors, sizes[one.kind]) for one in standing.buildings
    ]
    alone = [one for one in houses if one.placed not in beside_street]
    walks = {road.name: drawing.walk(road.name) for road in drawing.roads.road}
    ways, worst = [], []
    for house in houses:
        plot = beside_street.get(house.placed)
        way_in = plot.way_in if plot else house.at
        near = [walks[plot.road]] if plot else walks.values()
        metres, off_m, walk = min(((*one.nearest(*way_in), one) for one in near), key=lambda one: one[1])
        road = tuple(walk.at(metres)[0])
        door = house.door(way_in if plot else road)
        ways.append(house.front(door))
        worst.append(door)
        if plot:
            ways += [[road, way_in], house.way(way_in, door)]
            worst.append(way_in)
        elif off_m < rules.to_road_m:
            ways.append(house.way(road, door))
    for house in alone:
        other = min((one for one in alone if one is not house), key=lambda one: math.dist(one.at, house.at))
        if math.dist(other.at, house.at) < rules.to_next_m:
            there = other.door(house.at)
            _, first, *rest = house.way(there, house.door(other.at))
            ways += [other.way(first, there), [first, *rest]]
    for one in standing.props:
        if one.kind in rules.goes_to:
            _, *place, _ = covers(sizes[one.kind], one)
            house = min(houses, key=lambda one: math.dist(one.at, place))
            ways.append(house.way(place, house.door(place)))
            worst.append(tuple(place))
    way_m = metres_to(grid, ways, max(*rules.way_m, *rules.thin_m))
    worst_m = metres_to(grid, [[one, one] for one in worst], max(rules.mud_m))
    bare = worn(grid, way_m, rules.way_m, rules.way_ragged)
    plots = turf(drawing, grid, standing.plots, houses)
    thin = clamp(rules.thin + grid.waves(rules.thin_ragged)) * clamp(fade(way_m, rules.thin_m)) * plots
    mud = np.minimum(worn(grid, worst_m, rules.mud_m, rules.mud_ragged), clamp(fade(way_m, rules.way_m)))
    return Yards(plots, np.maximum(bare, thin), mud)


def worn(grid, metres, pair, ragged):
    """All of the ground at so many metres from a way, none from so many on, with an uneven edge."""
    return clamp(fade(metres, pair) + grid.waves(ragged) * (metres < max(pair)))


def metres_to(grid, ways, reach_m):
    """Metres from every ground point to the nearest of the `ways`, within `reach_m`."""
    away = np.full(grid.x.shape, FAR)
    for start, end in itertools.chain.from_iterable(map(itertools.pairwise, ways)):
        start, end = np.array(start), np.array(end)
        window = grid.window(start, end, reach_m)
        east, south = grid.x[window] - start[0], grid.z[window] - start[1]
        ahead = end - start
        share = clamp((east * ahead[0] + south * ahead[1]) / max(ahead @ ahead, 1e-9))
        there = np.hypot(east - share * ahead[0], south - share * ahead[1])
        np.minimum(away[window], there, out=away[window])
    return away


def turf(drawing, grid, plots, houses):
    """1 on every plot and round every house that has none, 0 elsewhere, the borders as straight as a spade
    leaves them."""
    rules, inside = drawing.paint.yards, np.full(grid.x.shape, -FAR)
    walls = {house.placed: house for house in houses}
    for (road, side), row in itertools.groupby(plots, lambda plot: (plot.road, plot.side)):
        row, walk = list(row), drawing.walk(road)
        depths = [
            rules.behind_m + max(walk.nearest(*corner)[1] for corner in walls.pop(plot.house).outline(0))
            for plot in row
        ]
        near = grid.nearest(np.c_[walk.points, walk.along], max(depths) + 2 * grid.spacing)
        for plot, depth in zip(row, depths):
            along = np.minimum(near.values[0] - plot.first, plot.last - near.values[0])
            within = np.where(near.side * side > 0, np.minimum(along, depth - near.distance), -FAR)
            np.maximum(inside, within, out=inside)
    for house in walls.values():
        (a, b), x, z, yaw = house.half, *house.stands
        east, south, cos, sin = grid.x - x, grid.z - z, math.cos(yaw), math.sin(yaw)
        across, along = np.abs(east * cos - south * sin) - a, np.abs(east * sin + south * cos) - b
        np.maximum(inside, rules.round_m - np.maximum(across, along), out=inside)
    return clamp((inside + grid.waves(rules.border)) / grid.spacing + 0.5)
