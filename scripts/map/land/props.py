"""What people set up out of doors: single things drawn by hand, lines of poles along the roads, a fence
before each house of a street in town, the fences of the farms and what stands in all their yards.

Props come after the buildings, whose plots they keep off, and before the trees and the start points,
which keep off them. What is drawn by hand stands where it is drawn or is refused; a line takes as many as
find room, and says how many.
"""

from __future__ import annotations

import collections
import functools
import itertools
import math

import numpy as np

from .drawing import Bounds, Lots, WrongDrawing, road_ends
from .room import Placed, accidents, apart, covers, one_of, open_ground, out_of, outline, reach, wider
from .yards import House, town_plot


# Resolution: how often a chord's end is put right along a bending road; each time leaves a hundredth.
CHORD_STEPS = 4


class Fitter:
    """Sets props up one by one, each clear of the roads' beds and junctions, the lanes, water, buildings and the
    props before it."""

    def __init__(self, drawing, grid, ground, builder, sizes, lanes):
        self.drawing, self.grid, self.ground, self.builder = drawing, grid, ground, builder
        self.lanes = lanes
        self.building_sizes = sizes
        #: Each kind's `Bounds`, with what stands beside it.
        self.sizes = {
            name: functools.reduce(Bounds.widened_by, (sizes[one] for one in (name, *kind.beside)))
            for name, kind in drawing.prop_kinds.items()
        }
        self.open = [open_ground(one) for one in drawing.trees.open]
        junctions = [end.nearest for end in road_ends(drawing) if end.off_m < end.other.half_width_m]
        self.junctions = np.array(junctions).reshape(-1, 2)
        self.placed = []
        #: The poles that a wire runs along, one after the other: a line's, in pieces where one is missing.
        self.wired = []
        #: The plots, those of the town's houses first.
        self.plots = []

    def standing(self):
        """What was placed, each followed by what stands beside it."""
        for one in self.placed:
            for kind in (one.kind, *self.drawing.prop_kinds[one.kind].beside):
                yield one._replace(kind=kind)

    def set_up(self, farms):
        for drawn in self.drawing.props.by_hand:
            one = Placed(drawn.kind, *drawn.at, math.radians(drawn.heading_deg))
            if not self.has_room(one):
                x, z = drawn.at
                raise WrongDrawing(
                    f"props.by_hand, the {drawn.kind} at [{x:g}, {z:g}]",
                    "no room for it there",
                    "draw it on drier, more level or emptier ground, or farther from the road",
                )
            self.placed.append(one)
        print(f"props, drawn by hand: {len(self.placed)}")
        for line in self.drawing.props.line:
            before = len(self.placed)
            braced = self.set_line(line)
            print(f"props, {line.name}: {len(self.placed) - before}, {braced} of them braced")
        for (settlement, road, side), houses in self.builder.sides.items():
            before = len(self.placed)
            self.fence_street(settlement, road, side, houses)
            if count := len(self.placed) - before:
                where = "right" if side > 0 else "left"
                print(f"props, before the houses of {settlement}, {road}, {where}: {count} of fences")
        before = len(self.placed)
        for farm in farms:
            farm.fence(self)
            self.plots.append(farm.plot())
        print(f"props, farms: {len(self.placed) - before} of fences")
        before = len(self.placed)
        for plot in self.plots:
            self.furnish(plot)
        kinds = collections.Counter(one.kind for one in self.placed[before:])
        print("props, in the yards:", ", ".join(f"{count} {kind}" for kind, count in sorted(kinds.items())))

    def near(self, x, z, reach_m):
        """The props that may come within `reach_m` of a place."""
        for one in self.placed:
            circle = math.hypot(*self.sizes[one.kind].half())
            if math.hypot(one.x - x, one.z - z) < reach_m + circle:
                yield one

    def outline(self, prop, grown=0.0):
        half, *place = covers(self.sizes[prop.kind], prop)
        return outline(wider(half, grown), *place)

    def has_room(self, prop, relief_m=None):
        """`relief_m` takes the place of the kind's own."""
        rules, read = self.drawing.props, self.grid.sample
        corners, reach = self.outline(prop), math.hypot(*self.sizes[prop.kind].half())
        around = np.concatenate([corners, [[prop.x, prop.z]]]).T
        if np.abs(around).max() > self.grid.side / 2 - rules.from_map_edge_m:
            return False
        junctions_m = np.hypot(*(self.junctions - (prop.x, prop.z)).T)
        if junctions_m.min(initial=np.inf) < rules.from_junction_m:
            return False
        if read(self.ground.road, *around).min() < rules.from_road:
            return False
        if read(self.builder.water_m, *around).min() < rules.from_water_m:
            return False
        *corner_m, middle_m = read(self.builder.heights, *around)
        lowest, highest = relief_m or self.drawing.prop_kinds[prop.kind].relief_m
        if min(corner_m) < middle_m + lowest or max(corner_m) > middle_m + highest:
            return False
        buildings = self.builder.near(prop.x, prop.z, reach + math.sqrt(2) * rules.from_wall_m)
        walls = [self.builder.outline(one, rules.from_wall_m) for one in buildings]
        props = [self.outline(one) for one in self.near(prop.x, prop.z, reach)]
        lanes = [one.outline() for one in self.lanes]
        return all(apart(one, corners) for one in walls + self.open + props + lanes)

    def set_line(self, line):
        """Sets the line up; returns how many of its props are braced."""
        rng = accidents(self.drawing, "props", line.name)
        kinds, shares = list(line.kinds), list(line.kinds.values())
        places, metres = [], rng.uniform(0, line.every_m)
        for stretch in line.stretches:
            way = Way(self.drawing.walk(stretch.along), stretch)
            while metres < way.length_m:
                kind = str(rng.choice(kinds, p=shares))
                stray, turned = rng.normal(0, line.stray_m, 2), rng.random() < 0.5
                gone = rng.random() < line.missing
                for step in line.steps_m:
                    x, z, yaw = way.at(metres + step)
                    one = Placed(kind, x + stray[0], z + stray[1], yaw + math.pi * turned)
                    if self.has_room(one):
                        break
                else:
                    gone = True
                places.append((one, gone))
                metres += line.every_m * rng.uniform(1 - line.uneven, 1 + line.uneven)
            metres -= way.length_m
        braced, wired = 0, [[]]
        # Every place counts for the line's bends: what is missing stood there once.
        for (one, gone), brace in zip(places, braces(line, [one for one, _ in places])):
            if gone:
                wired.append([])
                continue
            if brace is not None:
                propped = one._replace(kind=line.braced, yaw=brace)
                if self.has_room(propped):
                    one, braced = propped, braced + 1
            self.placed.append(one)
            wired[-1].append(one)
        self.wired += (run for run in wired if len(run) > 1)
        return braced

    def fence_street(self, settlement, road, side, houses):
        """Fences before the town's houses on one side of a street."""
        rules = self.drawing.props.fronts
        walk, sizes = self.drawing.walk(road), self.building_sizes
        rng = accidents(self.drawing, "fronts", settlement, road, side)
        for (metres, house), (first, last) in zip(houses, reach([one for one, _ in houses], rules.plot_m)):
            row = self.drawing.density_at(*walk.at(metres)[0])
            lot, own = rng.random(), np.random.default_rng(rng.integers(1 << 32))
            if not isinstance(row, Lots):
                continue
            line, name = Edging(walk, side, row.fence_m), one_of(row.fences, lot)
            if name is None:
                way_in = metres + own.choice([-1, 1]) * own.uniform(*rules.beside_m)
            else:
                way_in = self.fence_plot(rules.fences[name], line, (first, metres, last), row.gap, own)
            way_in = line.at(way_in)[:2]
            self.plots.append(town_plot(self.drawing, sizes, row, house, road, side, first, last, way_in))

    def furnish(self, plot):
        """Sets up what stands in a yard, off the ways through it and what is dug."""
        rules, walk = self.drawing.props.yards, self.drawing.walk(plot.road)
        doors = self.drawing.building_kinds[plot.house.kind].doors
        house = House(plot.house, doors, self.building_sizes[plot.house.kind])
        drive = [np.array(one) for one in itertools.pairwise(plot.drive)]
        ways = [np.array(one) for way in plot.ways for one in itertools.pairwise(way)]
        beds = [outline(*bed) for bed in plot.dug]
        for name, thing in (rules.at_walls | rules.loose).items():
            own = accidents(self.drawing, "yards", plot.road, plot.side, round(plot.first), name)
            lot, share = own.random(), plot.things.get(name, 0)
            if lot >= share:
                continue
            kind = one_of(thing.kinds, lot / share)
            stand = at_wall if name in rules.at_walls else loose
            for _ in range(rules.tries):
                one = Placed(kind, *stand(thing, house, walk, plot, self.sizes[kind].half(), own))
                held = self.outline(one)
                within = all(plot.own[0] < walk.nearest(*corner)[0] < plot.own[1] for corner in held)
                clear = all(apart(self.outline(one, rules.off_way_m), way) for way in ways)
                clear &= all(apart(self.outline(one, self.drawing.farms.drive_m / 2), way) for way in drive)
                if within and clear and all(apart(held, bed) for bed in beds) and self.has_room(one):
                    self.placed.append(one)
                    break

    def fence_plot(self, fence, line, plot, torn, rng):
        """An opening beside the house, and panels from it to both ends of the plot, a piece of them gone by the
        share `torn`. Returns the metres along the road at which one comes in."""
        rules = self.drawing.props.fronts
        first, house, last = plot
        aside, before = rng.uniform(*rules.beside_m), rng.random() < 0.5
        gate = str(rng.choice(fence.gates)) if fence.gates else None
        wide = self.long_m(gate) + 2 * rules.apart_m if gate else rules.opening_m
        middles = [house - aside, house + aside] if before else [house + aside, house - aside]
        for middle in middles:
            start = middle - wide / 2
            if start < first or middle + wide / 2 > last or not self.open_before(line, middle, wide):
                continue
            end, stands = line.chord(start, wide)
            one = stands and gate and Placed(gate, *stands)
            if gate and not self.has_room(one):
                continue
            break
        else:
            # No way in but round the nearer end: the fence stops at the house.
            start, end, gate = house, house, None
            middle = min(first, last, key=lambda one: abs(one - house))
        fewest = 1 if gate else 2
        panels = [
            panel
            for at, to in ((start, first), (end, last))
            for panel in self.fence_run(fence, line, at, to, fewest, torn, rng)
        ]
        self.placed += [one, *panels] if gate and panels else panels
        return middle

    def fence_run(self, fence, line, at, to, fewest, torn, rng, relief_m=None):
        """Panels one after another from `at` as far as `to`, forward or back, one piece of them gone by the
        share `torn`. None stands alone: what is left between two gaps, or a gap and an end, is its `least_run`
        of them or goes too; a plot with room for less keeps `fewest`."""
        rules, back, row = self.drawing.props.fronts, -1 if to < at else 1, []
        kinds, shares, left = list(fence.panels), list(fence.panels.values()), 0
        while True:
            if not left:
                kind, left = str(rng.choice(kinds, p=shares)), rng.integers(*fence.alike, endpoint=True)
            end, stands = line.chord(at, back * (self.long_m(kind) + rules.apart_m))
            if (to - end) * back < 0:
                break
            row.append(Placed(kind, *stands))
            at, left = end, left - 1
        gone, broken = gap(fence, len(row), torn, rng), str(rng.choice(fence.broken)) if fence.broken else None
        stands = [self.has_room(one, relief_m) for one in row]
        if all(stands):
            stands = [k not in gone for k in range(len(row))]
        # A broken panel falls off along its +z.
        falls = line.side * back
        for there, run in itertools.groupby(range(len(row)), stands.__getitem__):
            run = list(run)
            if not there or len(run) < min(fence.least_run, max(len(row), fewest)):
                continue
            last = run[0 if falls < 0 else -1]
            if broken and 0 <= last + falls < len(row):
                row[last] = row[last]._replace(kind=broken)
            yield from (row[k] for k in run)

    def open_before(self, line, middle, wide):
        """Whether no prop stands in the way from the road into an opening."""
        x, z, _ = line.at(middle)
        room = wide / 2 + self.drawing.props.fronts.clear_m
        return all(math.hypot(one.x - x, one.z - z) > room for one in self.near(x, z, room))

    def long_m(self, kind):
        return self.sizes[kind].south - self.sizes[kind].north


def gap(fence, count, share, rng):
    """The places of a row of `count` panels whose panels are gone: one piece, away from the opening."""
    torn, long, lot = rng.random() < share, rng.integers(*fence.gap_panels, endpoint=True), rng.random()
    firsts = [k for k in range(fence.least_run, count - long + 1) if not 0 < count - long - k < fence.least_run]
    if not torn or not firsts:
        return range(0)
    first = firsts[int(lot * len(firsts))]
    return range(first, first + long)


def at_wall(thing, house, _walk, _plot, half, rng):
    """Before one of a house's four walls, its -z to it."""
    turn = rng.integers(4)
    wall, off = house.half[::-1] if turn % 2 else house.half, rng.uniform(*thing.off_wall_m)
    along = rng.uniform(-1, 1) * max(0.0, wall[0] - half[0])
    x, z, yaw = house.stands
    yaw += turn * math.pi / 2
    east, south = out_of(yaw, along, wall[1] + off + half[1])
    return x + float(east), z + float(south), yaw


def loose(thing, house, walk, plot, _half, rng):
    """Beside a house, on its yard where it has one, and behind it as the road has it; along that, either way
    round."""
    metres, _ = walk.nearest(*house.at)
    _, ahead, right = walk.at(metres)
    lot = rng.choice([-1, 1])
    beside = (plot.yard or lot) * rng.uniform(*thing.beside_m)
    x, z = house.at + ahead * beside + right * plot.side * rng.uniform(*thing.behind_m)
    stray = math.radians(rng.uniform(-1, 1) * thing.stray_deg)
    return float(x), float(z), math.atan2(*ahead) + stray + math.pi * rng.integers(2)


class Edging:
    """The line of a street's fences on one side of it."""

    def __init__(self, walk, side, off_m):
        self.walk, self.side, self.off_m = walk, side, off_m

    def at(self, metres):
        place, ahead, right = self.walk.at(metres)
        x, z = place + right * self.side * self.off_m
        return float(x), float(z), ahead

    def chord(self, metres, long_m):
        """From the place at `metres` straight to the one `long_m` off, back where that is below 0: the
        metres walked there, and the middle and yaw of what lies between, its +x toward the street."""
        a, b, _ = self.at(metres)
        end = metres + long_m
        for _ in range(CHORD_STEPS):
            c, d, _ = self.at(end)
            end += long_m * (1 - math.hypot(c - a, d - b) / abs(long_m))
        c, d, _ = self.at(end)
        forward = self.side * math.copysign(1, long_m)
        return end, ((a + c) / 2, (b + d) / 2, math.atan2((c - a) * forward, (d - b) * forward))


class Way:
    """A stretch as it is walked from its start to its end, to one side of its road."""

    def __init__(self, walk, stretch):
        self.walk, self.off_m = walk, stretch.off_m
        self.start_m, end_m = (walk.nearest(*at)[0] for at in (stretch.start, stretch.end))
        self.length_m = abs(end_m - self.start_m)
        self.back = -1 if end_m < self.start_m else 1
        self.side = self.back * {"right": 1, "left": -1}[stretch.side]

    def at(self, metres):
        """The place beside the road, and the heading there."""
        place, ahead, right = self.walk.at(self.start_m + self.back * metres)
        x, z = place + right * self.side * self.off_m
        return float(x), float(z), math.atan2(*(ahead * self.back))


def braces(line, places):
    """For each place the yaw at which a braced prop leans its leg, which is on its +x, against the
    line's pull; None where the line runs on straight enough to need none."""
    ways = [math.atan2(b.x - a.x, b.z - a.z) for a, b in itertools.pairwise(places)]
    first, last = line.goes_on
    # The leg stands on the side that the line pulls to: at an end, back along the line.
    yield None if first or not ways else ways[0] - math.pi / 2
    for came, goes in itertools.pairwise(ways):
        bend = math.remainder(goes - came, 2 * math.pi)
        # A yaw grows toward the left, and +x is on the left of whoever walks along +z.
        yaw = came + bend / 2 + (0 if bend > 0 else math.pi)
        yield yaw if abs(bend) > math.radians(line.bend_deg) else None
    if ways:
        yield None if last else ways[-1] + math.pi / 2
