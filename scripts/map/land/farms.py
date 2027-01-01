"""Farms: what lies round a house that stands in no town.

A farm lies beside its road: `u` is metres along the road and `v` metres away from its middle. The yard is on the
side of the house with more room. One drives in from the road through its gate, past the house and out at the back to
the fields. On the other side of the house, and before it, lies the garden, dug; behind it the orchard. Past the end
of the plot the farm's strip of land runs on. How wide, how many and how whole all this is, the density of the house's
place says (`Farms` in `drawing.py`).
"""

from __future__ import annotations

import collections
import itertools
import math

import numpy as np

from .drawing import Farms
from .plane import Walk
from .props import Edging
from .room import Placed, accidents, apart, covers, one_of, out_of, outline, reach, wider
from .yards import House, Plot

# Resolution: how often a line of wheels has its corners cut, and the least between two of its points, metres.
BENDS, BEND_PIECE_M = 3, 0.7
# Resolution: a strip with no room for its length is tried shorter by this, and the ground under it is read at
# places so far apart, metres.
STRIP_STEP_M = 5.0
# Resolution: two plots whose ends lie so near meet there, metres.
MEETS_M = 0.5
# Resolution: places tried for each tall tree.
TREE_TRIES = 9


def lay_out(drawing, builder, sizes):
    """The farms of all houses that no town's density holds, road by road and side by side."""
    rules, rows = drawing.farms, collections.defaultdict(list)
    for (_, road, side), houses in builder.sides.items():
        walk = drawing.walk(road)
        # A town's houses among them, whose plots end where a farm's begins.
        rows[road, side] += ((metres, house, drawing.density_at(*walk.at(metres)[0])) for metres, house in houses)
    for house in builder.by_hand:
        row = drawing.density_at(house.x, house.z)
        if isinstance(row, Farms):
            road, metres, _, walk = drawing.nearest_road(house.x, house.z)
            place, _, right = walk.at(metres)
            side = 1 if right @ (house.x - place[0], house.z - place[1]) > 0 else -1
            rows[road, side].append((metres, house, row))
    farms = []
    for (road, side), houses in rows.items():
        houses.sort(key=lambda one: one[0])
        beside = []
        for (metres, house, row), ends in zip(houses, reach([one[0] for one in houses], rules.plot_m)):
            if isinstance(row, Farms):
                beside.append(Farm(drawing, sizes, row, road, side, metres, house, ends))
        # Every second border between two plots is a lane to the fields; on the others stands one fence.
        for k, (one, other) in enumerate(itertools.pairwise(beside)):
            if other.first - one.last < MEETS_M:
                if k % 2:
                    other.fenced[0] = False
                else:
                    one.pulled[1] = other.pulled[0] = rules.lane_m / 2
        farms += beside
    plots = [outline(*farm.ground(farm.first, farm.last, 0, farm.deep_v)) for farm in farms]
    slope = builder.grid.slope_deg(builder.heights, blur_steps=1)
    for k, farm in enumerate(farms):
        strips = (outline(*other.strip) for other in farms if other.strip)
        farm.run_on(builder, slope, [*plots[:k], *plots[k + 1 :], *strips])
    kinds = collections.Counter(farm.strip_is for farm in farms if farm.strip)
    print(f"farms: {len(farms)}; strips of land:", ", ".join(f"{n} {kind}" for kind, n in sorted(kinds.items())))
    return farms


class Farm:
    """One house, its plot and what was made of it. A rectangle of ground is as `outline` takes it, its z away
    from the road."""

    def __init__(self, drawing, sizes, row, road, side, metres, house, ends):
        self.drawing, self.sizes, self.rules, self.row = drawing, sizes, drawing.farms, row
        self.house, self.road, self.side, self.walk = house, road, side, drawing.walk(road)
        self.first, self.last = ends
        # To the metre: a house that a distant edit moves by a hair keeps its farm.
        self.rng = accidents(drawing, "farm", road, side, round(metres))
        walls = outline(*covers(sizes[house.kind], house)).tolist()
        us, vs = zip(*(self.walk.nearest(*corner) for corner in walls))
        self.front_v, self.back_v = min(vs), max(vs)
        ahead, back = self.last - max(us), min(us) - self.first
        #: Which side of the house its yard is on: 1 is ahead along the road, -1 back.
        self.yard = 1 if ahead > back else -1
        #: The house's wall on the yard and the one on the garden, and the plot's end beyond the garden.
        self.yard_u, self.garden_u = (max(us), min(us)) if self.yard > 0 else (min(us), max(us))
        self.end_u = self.first if self.yard > 0 else self.last
        self.wide = min(self.rng.uniform(*row.yard_m), max(ahead, back))
        #: The middle of the yard, which carts take.
        self.drive_u = self.yard_u + self.yard * self.wide / 2
        self.fence_v = max(row.fence_m, self.front_v - self.rules.front_m)
        self.deep_v = self.back_v + self.rules.deep_m
        #: How far its fences stand in from the plot's two ends, and whether one stands there.
        self.pulled, self.fenced = [0.0, 0.0], [True, True]
        #: The strip of land behind the plot: what it is, how far from the road it ends, and its ground.
        self.strip_is, self.strip_v, self.strip = None, self.deep_v, None

    def at(self, u, v):
        place, _, right = self.walk.at(u)
        x, z = place + right * self.side * v
        return float(x), float(z)

    def away(self, u):
        """The yaw that turns +z away from the road."""
        _, _, right = self.walk.at(u)
        return math.atan2(*(right * self.side))

    def ground(self, u0, u1, v0, v1):
        """The rectangle between two places along the road and two distances from it."""
        middle = (u0 + u1) / 2
        half = abs(u1 - u0) / 2, (v1 - v0) / 2
        return half, *self.at(middle, (v0 + v1) / 2), self.away(middle)

    def run_on(self, builder, slope, taken):
        """Its strip of land, beside the way to the fields, as far back as it finds dry ground off the roads, the
        buildings and what others have `taken`. What is too steep to dig bears fruit trees."""
        kind, far_v = one_of(self.row.strips, self.rng.random()), self.rng.uniform(*self.row.strip_m)
        across = self.end_u + self.yard * self.rules.edge_m, self.drive_u - self.yard * self.rules.drive_m / 2
        while kind and far_v - self.deep_v > STRIP_STEP_M:
            half, x, z, yaw = ground = self.ground(*across, self.deep_v, far_v)
            held = outline(*ground)
            steps = (np.linspace(-one, one, math.ceil(2 * one / STRIP_STEP_M) + 1) for one in half)
            east, south = out_of(yaw, *np.meshgrid(*steps))
            under = x + east, z + south
            road, water_m = (builder.grid.sample(one, *under) for one in (builder.ground.road, builder.water_m))
            walls = (builder.outline(one) for one in builder.near(x, z, math.hypot(*half)))
            if (
                road.min() > self.drawing.paint.grass.verge[1]
                and water_m.min() > self.drawing.buildings.from_water_m
                and all(apart(held, other) for other in itertools.chain(taken, walls))
            ):
                steep = builder.grid.sample(slope, *under).mean() > self.drawing.paint.grass.over_deg
                self.strip_is = "orchard" if kind == "dug" and steep else kind
                self.strip_v, self.strip = far_v, ground
                return
            far_v -= STRIP_STEP_M

    def plot(self):
        """Its ground, as `yards.py` paints it and `props.py` sets things on it."""
        edge_m, paint = self.rules.edge_m, self.drawing.paint.yards
        gate, middle = (self.at(self.drive_u, v) for v in (self.fence_v, self.back_v))
        # A cart comes along the road and turns in.
        came = self.at(self.drive_u + self.fence_v * self.rng.choice([-1, 1]), 0)
        drive = bent([came, self.at(self.drive_u, 0), gate, middle, self.at(self.drive_u, self.strip_v)])
        walls = House(self.house, self.drawing.building_kinds[self.house.kind].doors, self.sizes[self.house.kind])
        door = walls.door(middle)
        yard_end_u, yard_end_v = self.yard_u + self.yard * self.wide, self.back_v + self.rules.yard_past_m
        yard = self.ground(self.yard_u, yard_end_u, self.fence_v, yard_end_v)
        # The garden, turf round it: beside the house and before it.
        beside = self.end_u + self.yard * edge_m, self.garden_u - self.yard * edge_m, self.back_v
        before = self.garden_u, self.yard_u, self.front_v - edge_m
        beds = [
            self.ground(u0, u1, self.fence_v + edge_m, v1)
            for u0, u1, v1 in (beside, before)
            if (u1 - u0) * self.yard > edge_m and v1 - self.fence_v > 2 * edge_m
        ]
        beds = beds if self.rng.random() < self.row.garden else []
        if self.strip_is == "dug":
            half, *stands = self.strip
            beds.append((wider(half, -edge_m), *stands))
        return Plot(
            self.house,
            self.road,
            self.side,
            self.first,
            self.last,
            self.deep_v,
            self.row.things,
            ways=[drive, walls.way(middle, door), walls.front(door, paint.doorstep_m)],
            entered=[gate, middle, door],
            yard=self.yard,
            drive=drive,
            bare=[yard],
            dug=beds,
            turf=[self.strip] if self.strip else [],
        )

    def fence(self, fitter):
        """Sets up the fence along the road with its gate, those that run back between the plots, and the hedges: at
        the back of the plot, open where carts go out to the fields, and where a border between plots has no fence."""
        rules, row, rng = self.rules, self.row, self.rng
        fences = fitter.drawing.props.fronts.fences
        fence = fences[one_of(row.fences, rng.random())]
        # A panel's thickness on the road's fence, which those that run back begin behind.
        thick_m = max(fitter.sizes[kind].half()[0] for kind in fence.panels)
        first_u, last_u = self.first + self.pulled[0], self.last - self.pulled[1]
        runs = []
        if rng.random() < row.front:
            front = Edging(self.walk, self.side, self.fence_v)
            gate = str(rng.choice(fence.gates)) if fence.gates else None
            wide = fitter.long_m(gate) + 2 * fitter.drawing.props.fronts.apart_m if gate else rules.opening_m
            start = self.drive_u - wide / 2
            end, stands = front.chord(start, wide)
            if gate and fitter.has_room(Placed(gate, *stands)):
                fitter.placed.append(Placed(gate, *stands))
            runs += [(fence, front, start, first_u), (fence, front, end, last_u)]
        for u, fenced in ((first_u, self.fenced[0]), (last_u, self.fenced[1])):
            closed = fence if rng.random() < row.sides else fences.get(one_of(row.hedges, rng.random()))
            if fenced and closed:
                line = np.array([self.at(u, self.fence_v + 2 * thick_m), self.at(u, self.deep_v)])
                runs.append((closed, Edging(Walk(line), 1, 0.0), 0.0, math.dist(*line)))
        if hedge := fences.get(one_of(row.hedges, rng.random())):
            back = Edging(self.walk, self.side, self.deep_v)
            for off, u in ((-rules.drive_m, first_u), (rules.drive_m, last_u)):
                runs.append((hedge, back, self.drive_u + off, u))
        for closed, line, at, to in runs:
            fitter.placed += fitter.fence_run(closed, line, at, to, 1, row.gap, rng, rules.fence_relief_m)

    def plant(self, planter):
        """The orchard in rows behind the garden and the house, and tall trees along the plot's ends and back."""
        trees, row, rng, edge_m = planter.drawing.trees.farms, self.row, self.rng, self.rules.edge_m
        grounds = [self.ground(self.end_u, self.yard_u, self.back_v, self.deep_v)]
        if self.strip_is == "orchard":
            grounds.append(self.strip)
        for half, x, z, yaw in grounds:
            # Half a row's room to every edge.
            counts = (int(2 * one / trees.every_m) for one in half)
            lines = ((np.arange(count) - (count - 1) / 2) * trees.every_m for count in counts)
            for place in itertools.product(*lines):
                lot, stray, turn = rng.random(), rng.normal(0, trees.stray_m, 2), rng.uniform(-np.pi, np.pi)
                if lot < row.fruit:
                    east, south = out_of(yaw, *(place + stray))
                    planter.tree(trees.fruit, x + east, z + south, turn, steepest_deg=trees.steepest_deg)
        for _ in range(rng.integers(*row.tall, endpoint=True)):
            kind = one_of(trees.tall, rng.random())
            for _ in range(TREE_TRIES):
                lot, along, back = rng.random(3)
                u = self.first + edge_m + along * (self.last - self.first - 2 * edge_m)
                v = self.deep_v - edge_m
                if lot < 2 / 3:
                    u = self.first + edge_m if lot < 1 / 3 else self.last - edge_m
                    v = self.fence_v + edge_m + back * (self.deep_v - self.fence_v)
                if abs(u - self.drive_u) < self.rules.drive_m:
                    continue
                turn = rng.uniform(-np.pi, np.pi)
                if planter.tree(kind, *self.at(u, v), turn, trees.tall_apart_m, trees.steepest_deg):
                    break


def bent(points):
    """A line of wheels through these points, its corners rounded as a cart turns."""
    line = np.array(points, float)
    for _ in range(BENDS):
        cut = np.stack([line[:-1] * 0.75 + line[1:] * 0.25, line[:-1] * 0.25 + line[1:] * 0.75], axis=1)
        line = np.concatenate([line[:1], cut.reshape(-1, 2), line[-1:]])
    kept = [line[0].tolist()]
    for one in line[1:].tolist():
        if math.dist(one, kept[-1]) > BEND_PIECE_M:
            kept.append(one)
    return kept
