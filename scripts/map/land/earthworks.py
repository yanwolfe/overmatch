"""What water and people did to the bare land: streams, dams, roads and ponds, in that order."""

from __future__ import annotations

from typing import NamedTuple

import numpy as np
from scipy import ndimage

from .drawing import WrongDrawing, road_ends, spot
from .plane import FAR, clamp, lengths

# Resolution: a road's height line is evened over 3 pieces, or it would follow every bump, and again
# over 4 once its climb is limited, which leaves corners.
EVEN_BEFORE, EVEN_AFTER = 3, 4
# Resolution: a stream takes its height from the lowest of 9 x 9 ground points, so that a line drawn
# a little beside the lowest ground does not lift it, evened over 3 pieces.
STREAM_LOOK_STEPS = 9
STREAM_EVEN = 3
# Resolution: creases sharper than the grid can show are blurred by so many grid steps, and so far
# past the work: metres for a stream and a road, grid steps for a pond.
STREAM_BLUR, STREAM_BLUR_PAST_M = 0.8, 2.0
ROAD_BLUR, ROAD_BLUR_PAST_M = 1.0, 7.0
SHORE_BLUR, SHORE_BLUR_PAST = 2.0, 4
# Resolution: distances are measured this many grid steps past the farthest that a rule asks for,
# because they are read between the ground points.
PAST_ASKED = 2


class Sheet(NamedTuple):
    """A pond's water: a point in it, [x, z], and how high it stands."""

    name: str
    at: list[float]
    level_m: float


class Ground(NamedTuple):
    """The land and what lies on it, a field each."""

    heights: np.ndarray
    #: The height of the water's surface, NaN where there is none. Ground above it is dry.
    water: np.ndarray
    #: Distance to the nearest road's middle in half widths of that road: 1 is the edge of its bed.
    #: True as far as any rule of the drawing asks (`asked_of_roads`), and no less than that beyond.
    road: np.ndarray
    #: Metres to the nearest stream's line. True as far as `trees.shores.from_stream_m`, and no less
    #: than that beyond.
    stream: np.ndarray
    ponds: list[Sheet]


def dress(drawing, grid, heights):
    """The land with its streams, dams, roads and ponds."""
    water = np.full(heights.shape, np.nan)
    road = np.full(heights.shape, FAR)
    stream = np.full(heights.shape, FAR)
    past = PAST_ASKED * grid.spacing
    asked_m = drawing.trees.shores.from_stream_m + past
    for one in drawing.streams.stream:
        heights, water, distance = dig_stream(drawing.streams, grid, heights, water, one, asked_m)
        stream = np.minimum(stream, distance)
    ponds = []
    for pond in drawing.ponds.pond:
        level = float(grid.sample(heights, *pond.at)) + pond.depth_m
        heights = build_dam(drawing.ponds, grid, heights, pond.dam, level)
        ponds.append(Sheet(pond.name, pond.at, level))
    asked = asked_of_roads(drawing)
    for one in drawing.roads.road:
        asked_m = asked * one.half_width_m + past
        heights, distance, climb = lay_road(drawing.roads, grid, heights, one, asked_m)
        road = np.minimum(road, distance / one.half_width_m)
        print(f"road {one.name}: climbs up to {climb:.1f} degrees")
    for end in road_ends(drawing):
        print(f"road {end.road.name}: ends {end.off_m:.1f} m from the middle of {end.other.name}")
    for pond in ponds:
        heights, water = fill_pond(drawing.ponds, grid, heights, water, pond)
    return Ground(heights, water, road, stream, ponds)


def asked_of_roads(drawing):
    """The farthest from a road, in its half widths, that any rule of the drawing looks."""
    trees, paint = drawing.trees, drawing.paint
    widest_m = max(drawing.crowns().values())
    return max(
        drawing.buildings.road_bed,
        *(yard.from_road for one in drawing.settlement for yard in one.yards),
        trees.from_road + trees.from_road_per_crown_m * widest_m,
        *(wood.from_road for wood in trees.wood),
        drawing.props.from_road,
        *paint.grass.verge,
        *paint.pale.bed,
        paint.pale.bed_reach,
        paint.pale.cutting_within,
    )


def even(line, pieces):
    return ndimage.gaussian_filter1d(line, pieces, mode="nearest")


def dig_stream(rules, grid, heights, water, stream, asked_m):
    """The land with this stream in it, its water, and the distance to its line, true to `asked_m`
    or farther. The bed never rises on its way down the line."""
    line = rules.built(stream)
    ground = grid.sample(ndimage.minimum_filter(heights, STREAM_LOOK_STEPS), *line.T)
    bank = even(np.minimum.accumulate(ground), STREAM_EVEN)
    check_depth(rules, stream, line, grid.sample(heights, *line.T) - bank + rules.bed_m)
    blurred = rules.reach_m + STREAM_BLUR_PAST_M
    near = grid.nearest(np.c_[line, bank], max(blurred, asked_m))
    distance, bank = near.distance, near.values[0]
    past_bed = np.maximum(distance - rules.bed_share * stream.half_width_m, 0)
    bed = bank - rules.bed_m + rules.bank * past_bed
    heights = np.where(distance < rules.reach_m, np.minimum(heights, bed), heights)
    heights = np.where(distance < blurred, ndimage.gaussian_filter(heights, STREAM_BLUR), heights)
    wet = distance < stream.half_width_m + rules.wet_past_m
    return heights, np.where(wet, bank - rules.water_m, water), distance


def check_depth(rules, stream, line, depths):
    """No bed lies deeper under the ground than its banks climb within their reach: past that they
    would end in a wall."""
    climb = rules.bank * (rules.reach_m - rules.bed_share * stream.half_width_m)
    deepest = depths.argmax()
    if depths[deepest] > climb:
        raise WrongDrawing(
            f'stream "{stream.name}"',
            f"its bed would lie {depths[deepest]:.1f} m under the ground at"
            f" {spot(*np.round(line[deepest]))}, and its banks climb only {climb:.1f} m",
            "draw it along a valley floor that falls all the way",
        )


def build_dam(rules, grid, heights, line, level):
    crest = level + rules.crest_m
    reach = rules.crest_half_width_m + (crest - heights.min()) / rules.face
    distance = grid.nearest(line, reach).distance
    dam = crest - rules.face * np.maximum(distance - rules.crest_half_width_m, 0)
    return np.maximum(heights, dam)


def lay_road(rules, grid, heights, road, asked_m):
    """The land with this road in it, the distance to its line, true to `asked_m` or farther, and
    its steepest climb in degrees."""
    line = rules.built(road)
    ground = grid.sample(heights, *line.T)
    piece = lengths(line)[-1] / (len(line) - 1)
    bed = limit_climb(even(ground, EVEN_BEFORE), piece * np.tan(np.radians(rules.climb_deg)))
    bed = even(bed, EVEN_AFTER)
    along = piece * np.arange(len(bed))
    bed = (
        bed
        + (ground[0] - bed[0]) * clamp(1 - along / rules.join_m)
        + (ground[-1] - bed[-1]) * clamp(1 - (along[-1] - along) / rules.join_m)
    )
    near = grid.nearest(np.c_[line, bed], max(rules.reach_m, asked_m))
    distance, height = near.distance, near.values[0]
    bank = rules.bank * np.maximum(distance - road.half_width_m, 0)
    worked = np.where(
        distance < rules.reach_m, np.clip(heights, height - bank, height + bank), heights
    )
    beside = distance < road.half_width_m + ROAD_BLUR_PAST_M
    worked = np.where(beside, ndimage.gaussian_filter(worked, ROAD_BLUR), worked)
    climb = np.degrees(np.arctan(np.abs(np.gradient(bed, piece)))).max()
    return worked, distance, climb


def limit_climb(heights, most):
    """The height line that changes by at most `most` from piece to piece and cuts as deep as it
    fills: midway between the lowest such line above the ground and the highest below it."""
    pieces = np.arange(len(heights))
    allowed = np.abs(pieces[:, None] - pieces) * most
    above = (heights + allowed).min(axis=1)
    below = (heights - allowed).max(axis=1)
    return (above + below) / 2


def fill_pond(rules, grid, heights, water, pond):
    """The water that is joined to the pond's point, over a bed raised to wading depth. It spreads
    through corners too, as the game's does (`src/ponds.rs`)."""
    level = pond.level_m
    bodies, _ = ndimage.label(heights < level, structure=np.ones((3, 3)))
    row, column = (int(step) for step in grid.steps(*pond.at))
    body = bodies[row, column]
    entry = f'pond "{pond.name}"'
    if not body:
        raise WrongDrawing(
            entry,
            f"there is no water at {spot(*pond.at)}: the ground is above the level, {level:.2f} m",
            "raise depth_m, or move `at` to the lowest ground behind the dam",
        )
    pool = bodies == body
    if pool[[0, -1]].any() or pool[:, [0, -1]].any():
        raise WrongDrawing(
            entry,
            f"at its level, {level:.2f} m, the water runs off the map",
            "lower depth_m, or draw the dam right across the valley",
        )
    print(
        f"{entry}: {pool.sum() * grid.spacing**2 / 1e4:.2f} ha at {level:.2f} m,"
        f" {level - heights[pool].min():.2f} m deep before its bed is raised to {rules.deepest_m} m"
    )
    shore = ndimage.binary_dilation(pool)
    raised = np.where(pool, np.maximum(heights, level - rules.deepest_m), heights)
    blurred = ndimage.binary_dilation(pool, iterations=SHORE_BLUR_PAST)
    heights = np.where(blurred, ndimage.gaussian_filter(raised, SHORE_BLUR), heights)
    return heights, np.where(shore, level, water)
