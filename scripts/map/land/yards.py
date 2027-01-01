"""What people make of the ground round their houses: a plot of turf that no plough comes to, the ways they
walk and drive across it, worn bare, and their floors of stamped earth."""

from __future__ import annotations

import itertools
import math
from typing import NamedTuple

import numpy as np

from .drawing import WrongDrawing
from .plane import FAR, clamp, fade
from .room import Placed, apart, covers, into, out_of, outline, wider

# Resolution: a way round a house turns this far out from its corners, metres, and comes no nearer to its
# walls than half of that.
ROUND_CORNER_M = 1.2


class Plot(NamedTuple):
    """A house's ground beside a street: from the road back past the house, between two places along it."""

    house: Placed
    settlement: str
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
    #: Under a house as far as its eaves drip, where nothing grows.
    floors: np.ndarray
    #: Metres to the nearest door or way in, where everyone treads.
    entered_m: np.ndarray


class House:
    def __init__(self, placed, doors, bounds):
        self.placed, self.at = placed, (placed.x, placed.z)
        self.half, *self.stands = covers(bounds, placed)
        turned = (out_of(placed.yaw, *one) for one in doors)
        self.doors = [(placed.x + x, placed.z + z) for x, z in turned]

    def door(self, toward):
        """The door nearest to a place."""
        return min(self.doors, key=lambda one: math.dist(one, toward))

    def outline(self, grown):
        return outline(wider(self.half, grown), *self.stands)

    def front(self, door, reach_m):
        """The strip along the wall that a door is in, so far to a side of the door or to the corner."""
        corners = sorted(self.outline(ROUND_CORNER_M).tolist(), key=lambda one: math.dist(one, door))[:2]
        away = (math.dist(one, door) for one in corners)
        shares = (min(1, reach_m / max(one, 1e-9)) for one in away)
        return [
            (door[0] + share * (x - door[0]), door[1] + share * (z - door[1]))
            for (x, z), share in zip(corners, shares)
        ]

    def way(self, start, door):
        """The shortest way from a place to a door that goes round the house."""
        walls, corners = self.outline(ROUND_CORNER_M / 2), self.outline(ROUND_CORNER_M).tolist()
        turns = [(), *((one,) for one in corners)]
        turns += [(corners[k - i], corners[k - 1 + i]) for k in range(4) for i in (0, 1)]
        ways = ([start, *turn, door] for turn in turns)
        clear = (way for way in ways if all(apart(walls, np.array(one)) for one in itertools.pairwise(way)))
        return min(clear, key=lambda way: sum(math.dist(*one) for one in itertools.pairwise(way)))


def way_from_road(walk, plot, house):
    """What one walks from the road through the fence and round the house to its door, as lines."""
    road = tuple(walk.at(walk.nearest(*plot.way_in)[0])[0])
    return [[road, plot.way_in], house.way(plot.way_in, house.door(plot.way_in))]


def lay_out(drawing, grid, standing, sizes):
    """The plots, and what is worn on them. A house beside a street has its plot there, one drawn by hand has
    turf round it and a way to the road and to the next such house. `sizes` holds the `Bounds` of each kind of
    building and prop."""
    rules = drawing.paint.yards
    for name, kind in drawing.building_kinds.items():
        check_doors(name, kind.doors, sizes[name])
    beside_street = {plot.house: plot for plot in standing.plots}
    houses = [
        House(one, drawing.building_kinds[one.kind].doors, sizes[one.kind]) for one in standing.buildings
    ]
    alone = [one for one in houses if one.placed not in beside_street]
    walks = {road.name: drawing.walk(road.name) for road in drawing.roads.road}
    ways, entered = [], []
    for house in houses:
        plot = beside_street.get(house.placed)
        if plot:
            door = house.door(plot.way_in)
            entered += [door, plot.way_in]
            ways += way_from_road(walks[plot.road], plot, house)
        else:
            nearest = ((*one.nearest(*house.at), one) for one in walks.values())
            metres, off_m, walk = min(nearest, key=lambda one: one[1])
            road = tuple(walk.at(metres)[0])
            door = house.door(road)
            entered.append(door)
            if off_m < rules.to_road_m:
                ways.append(house.way(road, door))
        ways.append(house.front(door, rules.doorstep_m))
    for house in alone:
        others = (one for one in alone if one is not house)
        # None where a map has a single such house.
        other = min(others, key=lambda one: math.dist(one.at, house.at), default=None)
        if other and math.dist(other.at, house.at) < rules.to_next_m:
            there = other.door(house.at)
            _, first, *rest = house.way(there, house.door(other.at))
            ways += [other.way(first, there), [first, *rest]]
    for one in standing.props:
        # No way leads to a well on a map with no house.
        if houses and one.kind in rules.goes_to:
            _, *place, _ = covers(sizes[one.kind], one)
            house = min(houses, key=lambda one: math.dist(one.at, place))
            ways.append(house.way(place, house.door(place)))
    way_m = metres_to(grid, ways, max(*rules.way_m, *rules.thin_m))
    bare = worn(grid, way_m, rules.way_m, rules.way_ragged)
    plots = turf(drawing, grid, standing.plots, houses)
    thin = clamp(rules.thin + grid.waves(rules.thin_ragged)) * clamp(fade(way_m, rules.thin_m)) * plots
    past = [past_walls(grid, house) for house in houses]
    floors = clamp(0.5 - np.minimum.reduce(past, initial=FAR) / grid.spacing)
    entered_m = metres_to(grid, [[one, one] for one in entered], max(*drawing.paint.worked.doors_m))
    return Yards(plots, np.maximum(bare, thin), floors, entered_m)


def past_walls(grid, house):
    """Metres from every place to the line that a house covers, its eaves among it; below 0 within."""
    (a, b), x, z, yaw = house.half, *house.stands
    across, along = into(yaw, grid.x - x, grid.z - z)
    return np.maximum(np.abs(across) - a, np.abs(along) - b)


def check_doors(name, doors, bounds):
    """A way passes no nearer to a house, so it would come to no door that is."""
    clear = ROUND_CORNER_M / 2
    west, north, east, south = bounds
    for i, (x, z) in enumerate(doors):
        if west - clear <= x <= east + clear and north - clear <= z <= south + clear:
            raise WrongDrawing(
                f"building_kinds.{name}.doors[{i}]",
                f"[{x:g}, {z:g}] is in the house or too near for a way to pass",
                f"write a place more than {clear:g} m out from what the house covers, its eaves among it: "
                f"x {west:g} to {east:g}, z {north:g} to {south:g}",
            )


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
        np.maximum(inside, rules.round_m - past_walls(grid, house), out=inside)
    return clamp((inside + grid.waves(rules.border)) / grid.spacing + 0.5)
