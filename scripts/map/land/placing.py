"""What stands on the land: buildings on level plots, props (`props.py`), trees, and the start points between
them.

Every rule asks for a place and is told whether it was free. A yard and a start point each take the
best free place within the drawing's reach of theirs, and stop the build where there is none; a yard
that moved is named. Streets, rows and woods take as many as fit and say how many.
"""

from __future__ import annotations

import itertools
import math
from typing import NamedTuple

import numpy as np
from scipy import ndimage

from .drawing import Lots, WrongDrawing, refuse_all, spot
from .farms import lay_out
from .plane import smooth
from .props import Fitter
from .room import Lane, Placed, accidents, apart, into, open_ground, outline, wider
from .yards import Plot

# Resolution: a yard looks for room on circles this far apart, at angles this far apart (radians).
YARD_RINGS_M, YARD_ANGLES = 3, 0.7
# Resolution: a plot is level this many grid steps past the footprint, so that every cell the
# building touches is flat; its height is the land's mean to half of that.
LEVEL_STEPS = 2
# Resolution: places tried for the trees that stand alone.
SINGLE_TRIES = 400
# Resolution: a start point's candidates lie this far apart, metres, and each is as steep as the
# steepest of 7 x 7 ground points, about a tank's length.
START_STEP_M, START_STEPS = 9, 7


class Standing(NamedTuple):
    #: The heights with the buildings' plots in them.
    heights: np.ndarray
    buildings: list[Placed]
    props: list[Placed]
    #: The poles that a wire runs along, one after the other.
    wired: list[list[Placed]]
    #: The plots of the town's houses and of the farms, road by road and side by side.
    plots: list[Plot]
    #: The lanes between the farms.
    lanes: list[Lane]
    trees: list[Placed]
    #: [x, z] each.
    starts: list[list[float]]


def place(drawing, grid, ground, sizes):
    """Everything that stands on the ground. `sizes`: the `Bounds` of each kind of building and prop."""
    builder = Builder(drawing, grid, ground, {kind: size.half() for kind, size in sizes.items()})
    for settlement in drawing.settlement:
        builder.settle(settlement)
    refuse_empty_regions(drawing, builder)
    farms, lanes = lay_out(drawing, builder, sizes)
    fitter = Fitter(drawing, grid, ground, builder, sizes, lanes)
    fitter.set_up(farms)
    planter = Planter(drawing, grid, ground, builder, fitter)
    planter.plant(farms)
    starts = find_starts(drawing, grid, builder, [*fitter.standing(), *planter.placed], sizes)
    buildings = [rounded(one, 4) for one in builder.placed]
    props = [rounded(one, 4) for one in fitter.standing()]
    wired = [[rounded(one, 4) for one in run] for run in fitter.wired]
    trees = [rounded(one, 3) for one in planter.placed]
    plots = [one._replace(house=rounded(one.house, 4)) for one in fitter.plots]
    return Standing(builder.heights, buildings, props, wired, plots, lanes, trees, starts)


def refuse_empty_regions(drawing, builder):
    """A region of the density that no house lies in says nothing of the map: a slip of its line, or a street gone."""
    asked = [drawing.walk(road).at(metres)[0] for (_, road, _), row in builder.sides.items() for metres, _ in row]
    asked += [(house.x, house.z) for house in builder.by_hand]
    held = [drawing.region_at(*place) for place in asked]
    refuse_all(
        "density.region",
        [f'"{one.name}" reaches no house' for one in drawing.density.region if one not in held],
        "draw the line of each along the houses it is for, or drop it",
    )


def rounded(one, yaw_digits):
    """To the centimetre: no file needs more, and a short one reads better."""
    return Placed(one.kind, round(one.x, 2), round(one.z, 2), round(one.yaw, yaw_digits))


# ---- Buildings ----


class Builder:
    """Puts up buildings one by one, each on ground it levels for itself."""

    def __init__(self, drawing, grid, ground, footprints):
        self.drawing, self.grid, self.ground = drawing, grid, ground
        #: A kind's half width and half length.
        self.footprints = footprints
        self.heights = ground.heights.copy()
        #: The ground levelled so far: it stays as it is under every later plot.
        self.plots = np.zeros(self.heights.shape, bool)
        self.placed = []
        #: The houses of each side of a street: by settlement, road and side, 1 for the right, each as the
        #: metres walked along the road and the building.
        self.sides = {}
        #: The houses drawn by hand.
        self.by_hand = []
        self.water_m = grid.distance_to(ground.water > ground.heights - drawing.placing.damp_m)

    def settle(self, settlement):
        for yard in settlement.yards:
            self.build_yard(settlement.name, yard)
        print(f"buildings, {settlement.name}, yards: {len(settlement.yards)}")
        for street in settlement.streets:
            count = self.build_street(settlement.name, street)
            print(f"buildings, {settlement.name}, {street.road}: {count}")

    def build_yard(self, settlement, yard):
        """On the free place nearest to where it is drawn, ring by ring."""
        x, z = yard.at
        yaw = math.radians(yard.heading_deg)
        for ring in np.arange(0, self.drawing.buildings.yard_moves_m + 1, YARD_RINGS_M):
            for angle in np.arange(0, 2 * np.pi, YARD_ANGLES):
                place = x + ring * np.cos(angle), z + ring * np.sin(angle)
                if self.build(yard.kind, *place, yaw, yard.from_road):
                    self.by_hand.append(self.placed[-1])
                    if ring:
                        print(
                            f"buildings, {settlement}: no room for the {yard.kind} at {spot(x, z)},"
                            f" so it stands at {spot(*np.round(place, 1))}, {ring} m away"
                        )
                    return
        raise WrongDrawing(
            f'settlement "{settlement}"',
            f"no room for the {yard.kind} at {spot(x, z)} or within"
            f" {self.drawing.buildings.yard_moves_m:g} m of it",
            "draw it on drier, more level or emptier ground, or lower its from_road",
        )

    def build_street(self, settlement, street):
        """As many buildings as fit along the stretch; returns how many. Two neighbours never turn the same wall to the
        road."""
        rules, before = self.drawing.streets, len(self.placed)
        walk = self.drawing.walk(street.road)
        for side in (1, -1):
            rng = accidents(self.drawing, settlement, street.road, side)
            turns, neighbour = accidents(self.drawing, settlement, street.road, side, "turns"), None
            houses = self.sides.setdefault((settlement, street.road, side), [])
            metres, end = walk.stretch(street.start, street.end)
            metres += rng.uniform(0, rules.first_m)
            while metres < end:
                place, ahead, right = walk.at(metres)
                row = self.drawing.density_at(*place)
                gable = rng.random() < rules.gable_share
                back = rng.uniform(*row.back_m) + (rules.gable_back_m if gable else 0)
                askew = rng.normal(0, math.radians(rules.askew_deg))
                wall = gable, bool(turns.integers(2))
                if wall == neighbour:
                    wall = gable, not wall[1]
                yaw = np.arctan2(*ahead) + np.pi * (wall[0] / 2 + wall[1]) + askew
                for step in rules.step_back_m:
                    x, z = place + right * side * (back + step)
                    if self.build(street.kind, x, z, yaw):
                        houses.append((metres, self.placed[-1]))
                        neighbour = wall
                        break
                metres += rng.uniform(*row.every_m)
        return len(self.placed) - before

    def build(self, kind, x, z, yaw, from_road=0.0):
        """Puts the building up and levels its ground, or returns False where it has no room. No plot
        reaches into a road; `from_road` keeps the building itself farther off, in half widths."""
        rules, grid, half = self.drawing.buildings, self.grid, self.footprints[kind]
        if max(abs(x), abs(z)) > grid.side / 2 - rules.from_map_edge_m:
            return False
        corners = outline(half, x, z, yaw)
        relief_m = self.drawing.building_kinds[kind].relief_m
        if np.ptp(grid.sample(self.heights, *corners.T)) > relief_m:
            return False
        if grid.sample(self.water_m, *corners.T).min() < rules.from_water_m:
            return False
        middles = (corners + np.roll(corners, -1, axis=0)) / 2
        around = np.concatenate([corners, middles, [[x, z]]])
        if grid.sample(self.ground.road, *around.T).min() < from_road:
            return False
        room = wider(half, rules.apart_m)
        beside = self.near(x, z, math.hypot(*room))
        if not all(apart(outline(room, x, z, yaw), self.outline(other)) for other in beside):
            return False
        if not self.level(half, x, z, yaw):
            return False
        self.placed.append(Placed(kind, x, z, yaw))
        return True

    def near(self, x, z, reach_m):
        """The buildings that may come within `reach_m` of a place."""
        for one in self.placed:
            circle = math.hypot(*self.footprints[one.kind])
            if math.hypot(one.x - x, one.z - z) < reach_m + circle:
                yield one

    def outline(self, building, grown=0.0):
        half = wider(self.footprints[building.kind], grown)
        return outline(half, building.x, building.z, building.yaw)

    def level(self, half, x, z, yaw):
        """Levels a plot and blends it into the land, but for roads and the plots before it, which
        keep their ground. Leaves the land alone and returns False where the plot itself reaches
        into one of those, or the blend would raise a step."""
        rules, grid = self.drawing.buildings, self.grid
        level_m = LEVEL_STEPS * grid.spacing
        reach = math.hypot(*wider(half, level_m)) + rules.apron_m
        # Two steps more, for the slopes along the apron's edge.
        window = grid.window((x, z), (x, z), reach + 2 * grid.spacing)
        land = self.heights[window]
        kept = self.plots[window] | (self.ground.road[window] < rules.road_bed)
        across, along = into(yaw, grid.x[window] - x, grid.z[window] - z)
        across, along = np.abs(across) - half[0], np.abs(along) - half[1]
        past = np.hypot(np.maximum(across - level_m, 0), np.maximum(along - level_m, 0))
        plot = past <= 0
        if (plot & kept).any():
            return False
        height = land[(across < level_m / 2) & (along < level_m / 2)].mean()
        flat = np.where(kept, 0, smooth(1 - past / rules.apron_m))
        levelled = land * (1 - flat) + height * flat
        worked = past < rules.apron_m + grid.spacing
        before, after = (grid.slope_deg(one)[worked].max() for one in (land, levelled))
        if after > max(rules.steepest_deg, before):
            return False
        self.heights[window] = levelled
        self.plots[window] |= plot
        return True


# ---- Trees ----


class Planter:
    """Plants trees one by one, each clear of roads, lanes, water, buildings, props and the trees before it."""

    def __init__(self, drawing, grid, ground, builder, fitter):
        self.drawing, self.grid, self.ground, self.builder = drawing, grid, ground, builder
        self.fitter = fitter
        # The land before its plots: a tree asks for the slope of the hill, not of an apron.
        self.slope = grid.slope_deg(ground.heights, blur_steps=1)
        self.open = [open_ground(one) for one in drawing.trees.open]
        self.crowns = drawing.crowns()
        self.placed = []

    def plant(self, farms):
        trees = self.drawing.trees
        for row in trees.row:
            self.report(row.name, self.plant_row, row)
        self.report("round the ponds", self.plant_shores, trees.shores)
        self.report("orchards", self.plant_orchards, trees.orchards)
        for wood in trees.wood:
            self.report(wood.name, self.plant_wood, wood)
        self.report("standing alone", self.plant_single, trees.single)
        before = len(self.placed)
        for farm in farms:
            farm.plant(self)
        print(f"trees, farms: {len(self.placed) - before}")

    def report(self, name, rule, entry):
        before = len(self.placed)
        rule(entry)
        asked = f" of {entry.count}" if hasattr(entry, "count") else ""
        print(f"trees, {name}: {len(self.placed) - before}{asked}")

    def tree(self, kind, x, z, yaw, apart_m=None, steepest_deg=None):
        """Plants one of the kind's shapes if it has room; returns whether it had."""
        rules, own = self.drawing.trees, self.drawing.tree_kinds[kind]
        shapes = list(own.shapes_m)
        kin = [one for one in self.placed if one.kind in shapes]
        if kin and len(shapes) > 1:
            # Nobody sees one shape twice side by side.
            shapes.remove(min(kin, key=lambda one: math.hypot(one.x - x, one.z - z)).kind)
        # To the metre: a tree that a distant edit moves by a hair draws the same lot.
        shape = accidents(self.drawing, "shape", round(x), round(z)).choice(shapes).item()
        crown_m = self.crowns[shape]
        if steepest_deg is None:
            steepest_deg = rules.steepest_deg
        read = self.grid.sample
        if max(abs(x), abs(z)) > self.grid.side / 2 - rules.from_map_edge_m:
            return False
        if read(self.slope, x, z) > steepest_deg:
            return False
        from_road = rules.from_road + rules.from_road_per_crown_m * crown_m
        if read(self.ground.road, x, z) < from_road:
            return False
        if read(self.builder.water_m, x, z) < own.water_m:
            return False
        wall = rules.from_wall_m + rules.from_wall_crowns * crown_m
        beside = self.builder.near(x, z, math.sqrt(2) * wall)
        walls = [self.builder.outline(one, wall) for one in beside]
        trunk = np.array([(x, z)])
        around = self.fitter.near(x, z, math.sqrt(2) * rules.from_prop_m)
        props = [self.fitter.outline(one, rules.from_prop_m) for one in around]
        lanes = [one.outline(rules.from_prop_m) for one in self.fitter.lanes]
        if not all(apart(one, trunk) for one in walls + self.open + props + lanes):
            return False
        for other in self.placed:
            crowns = crown_m + self.crowns[other.kind]
            room = rules.apart_crowns * crowns if apart_m is None else apart_m
            if math.hypot(other.x - x, other.z - z) < room:
                return False
        self.placed.append(Placed(shape, float(x), float(z), yaw))
        return True

    def plant_row(self, row):
        walk = self.drawing.walk(row.along)
        uneven = self.drawing.trees.row_uneven
        for side in {"both": (1, -1), "right": (1,), "left": (-1,)}[row.sides]:
            rng = accidents(self.drawing, "row", row.name, side)
            metres, end = walk.stretch(row.start, row.end)
            metres += rng.uniform(0, row.every_m)
            while metres < end:
                place, _, right = walk.at(metres)
                x, z = place + right * side * row.off_m + rng.normal(0, row.stray_m, 2)
                yaw = rng.uniform(-np.pi, np.pi)
                if rng.random() >= row.missing:
                    self.tree(row.kind, x, z, yaw)
                metres += row.every_m * rng.uniform(1 - uneven, 1 + uneven)

    def plant_shores(self, shores):
        ground, water_m = self.ground, self.builder.water_m
        pond = (ground.water > ground.heights) & (ground.stream > shores.from_stream_m)
        nearest, farthest = shores.from_water_m
        shore = (water_m > nearest) & (water_m < farthest) & (self.slope < shores.steepest_deg)
        shore &= self.grid.distance_to(pond) < shores.from_pond_m
        self.plant_some(shores, shore, accidents(self.drawing, "shores"))

    def plant_wood(self, wood):
        from_edge = self.grid.side / 2 - np.maximum(abs(self.grid.x), abs(self.grid.z))
        area = self.grid.waves(wood.patches) > wood.patch_over
        area &= self.ground.road > wood.from_road
        area &= between(self.slope, wood.slope_deg) & between(from_edge, wood.from_map_edge_m)
        rng = accidents(self.drawing, "wood", wood.name)
        self.plant_some(wood, area, rng, stray_m=wood.stray_m)

    def plant_some(self, entry, area, rng, stray_m=0.0):
        """Up to `entry.count` trees on ground points of `area`. Every ground point of the map has
        its own turn, stray and yaw, in the area or not."""
        turn, east, south, yaw = rng.random((4, *area.shape))
        points = np.argwhere(area)[np.argsort(turn[area])]
        full = len(self.placed) + entry.count
        for at in map(tuple, points):
            if len(self.placed) == full:
                return
            x = self.grid.x[at] + stray_m * (2 * east[at] - 1)
            z = self.grid.z[at] + stray_m * (2 * south[at] - 1)
            self.tree(entry.kind, x, z, np.pi * (2 * yaw[at] - 1), apart_m=entry.apart_m)

    def plant_orchards(self, orchards):
        fewest, most = orchards.trees
        for building in self.builder.placed:
            row = self.drawing.density_at(building.x, building.z)
            if building.kind != orchards.beside or not isinstance(row, Lots):
                continue
            # To the metre: a building that a distant edit moves by a hair keeps its orchard.
            rng = accidents(self.drawing, "orchard", round(building.x), round(building.z))
            if rng.random() >= row.orchard:
                continue
            angle = rng.uniform(0, 2 * np.pi)
            count = rng.integers(fewest, most + 1)
            middle = np.array([building.x, building.z])
            middle += orchards.away_m * np.array([np.cos(angle), np.sin(angle)])
            across = orchards.every_m * np.array([np.cos(building.yaw), -np.sin(building.yaw)])
            along = np.array([-across[1], across[0]])
            for i in range(count):
                place = middle + across * (i % 2 - 0.5) + along * (i // 2 - 0.5)
                place += rng.normal(0, orchards.stray_m, 2)
                yaw = rng.uniform(-np.pi, np.pi)
                self.tree(orchards.kind, *place, yaw, steepest_deg=orchards.steepest_deg)

    def plant_single(self, single):
        rng = accidents(self.drawing, "single")
        half = self.grid.side / 2 - single.from_map_edge_m
        kinds = rng.choice(list(single.kinds), SINGLE_TRIES, p=list(single.kinds.values()))
        places = rng.uniform(-half, half, (SINGLE_TRIES, 2))
        yaws = rng.uniform(-np.pi, np.pi, SINGLE_TRIES)
        full = len(self.placed) + single.count
        for kind, (x, z), yaw in zip(kinds.tolist(), places, yaws):
            if len(self.placed) == full:
                return
            if (
                self.grid.sample(self.slope, x, z) < single.steepest_deg
                and lonely(x, z, self.placed, single.from_tree_m)
                and lonely(x, z, self.builder.placed, single.from_building_m)
            ):
                self.tree(kind, x, z, yaw)


def between(field, pair):
    least, most = pair
    return (field >= least) & (field <= most)


def lonely(x, z, objects, metres):
    return all(math.hypot(one.x - x, one.z - z) > metres for one in objects)


# ---- Start points ----


def find_starts(drawing, grid, builder, others, sizes):
    """The best clear place near every point of the lattice, row by row from the north-west."""
    rules = drawing.starts
    slope = grid.slope_deg(builder.heights, blur_steps=1)
    steepest = ndimage.maximum_filter(slope, START_STEPS)
    edge = grid.side / 2 - rules.lattice_from_map_edge_m
    lattice = np.linspace(-edge, edge, rules.a_side)
    moves = np.arange(-rules.moves_m, rules.moves_m + 1, START_STEP_M)
    south, east = (field.ravel() for field in np.meshgrid(moves, moves, indexing="ij"))
    starts, worst = [], 0.0
    for z, x in itertools.product(lattice, lattice):
        at = x + east, z + south
        slopes = grid.sample(steepest, *at)
        cost = np.maximum(slopes - rules.level_deg, 0)
        cost += rules.moved_deg_per_m * np.hypot(east, south)
        cost[~clear(rules, grid, builder, others, sizes, *at)] = np.inf
        for other in starts:
            cost[np.hypot(at[0] - other[0], at[1] - other[1]) < rules.apart_m] = np.inf
        best = cost.argmin()
        if np.isinf(cost[best]) or slopes[best] >= rules.steepest_deg:
            raise WrongDrawing(
                f"start point near {spot(x, z)}",
                f"no clear place under {rules.steepest_deg:g} degrees within {rules.moves_m:g} m",
                "level or clear the ground there, or raise starts.moves_m",
            )
        starts.append([float(at[0][best]), float(at[1][best])])
        worst = max(worst, slopes[best])
    print(f"start points: {len(starts)}, the steepest {worst:.1f} degrees")
    return starts


def clear(rules, grid, builder, others, sizes, x, z):
    """Which of the places are clear of water, buildings, the map's edge and `others`: the props and the
    trees, whose trunks have no size here."""
    buildings = builder.placed
    reaches = [math.hypot(*sizes[one.kind].half()) if one.kind in sizes else 0.0 for one in others]
    circles = np.array([math.hypot(*builder.footprints[one.kind]) for one in buildings])
    return (
        (np.maximum(abs(x), abs(z)) <= grid.side / 2 - rules.from_map_edge_m)
        & (grid.sample(builder.water_m, x, z) >= rules.from_water_m)
        & (nearest_m(x, z, others, np.array(reaches)) >= rules.from_tree_m)
        & (nearest_m(x, z, buildings, circles) >= rules.from_building_m)
    )


def nearest_m(x, z, objects, radii):
    """Metres from each place to the nearest circle about an object; infinite where none is."""
    at_x, at_z = np.array([(one.x, one.z) for one in objects]).reshape(-1, 2).T
    away = np.hypot(x[:, None] - at_x, z[:, None] - at_z) - radii
    return away.min(axis=1, initial=np.inf)
