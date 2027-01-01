"""Which ground lies where: field, grass, road, yard, floor, slope and mud, as shares of every spot; and which
way the fields are ploughed."""

from __future__ import annotations

import math
from typing import NamedTuple

import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

from .drawing import GROUNDS, TEXELS
from .plane import between, clamp, fade
from .room import round_props
from .yards import lay_out

# Resolution, in grid steps: what is evened out before the slope is read, before a place is compared
# with its hollow, and before a block's one way of ploughing is read off the hill.
SLOPE_BLUR, HOLLOW_BLUR, PLOUGH_BLUR = 0.8, 4, 16
# Resolution: softens the edges of the grounds, grid steps, so that no edge shows the grid's stairs.
EDGE_BLUR = 0.55


class Strips(NamedTuple):
    """The land as it was parted for the plough, at every place."""

    #: Which block, and in it which strip.
    block: np.ndarray
    number: np.ndarray
    #: The line across the furrows, radians from +X toward +Z, and metres along it.
    across: np.ndarray
    metres: np.ndarray
    #: The strip's width, metres.
    width: np.ndarray
    #: Whether the strip was left in old grass.
    fallow: np.ndarray
    #: The share of the place that the plough goes round: the baulk between two blocks, and what props stand
    #: on.
    turf: np.ndarray


def paint(drawing, grid, ground, standing, sizes):
    """Each ground's share, by its name, the strips, what old grass keeps of the mud, which is grass among
    the shares, and how far wheels and feet have churned the pale earth, 0 to 1: TEXELS x TEXELS, row 0 in the
    north; at every spot the shares add up to 1. `ground` holds the final heights, `sizes` the `Bounds` of each
    kind of prop."""
    rules = drawing.paint
    slope = grid.slope_deg(ground.heights, SLOPE_BLUR)
    hollow = over_hollow(rules, grid, ground.heights)
    wet = ground.water > ground.heights
    bed = clamp(fade(ground.road, rules.pale.bed))
    mud, sedge = muddy(rules.mud, grid, ground, slope, hollow, wet, bed)
    props = round_props((grid.x, grid.z), grid.spacing, standing.props, sizes, rules.grass.round_props_m)
    yards = lay_out(drawing, grid, standing, sizes)
    yard = yards.bare * (1 - props)
    pale = np.maximum(np.maximum.reduce((bed, yard, yards.floors)) * ~wet, bare_slope(rules.pale, grid, ground.road, slope))
    pale = np.minimum(pale, 1 - mud)
    strips = parted(rules.strips, grid, *blocks(rules.strips, grid, ground.heights))
    # Nobody digs what is too steep to plough.
    dug = yards.dug * (slope < rules.grass.over_deg)
    strips = strips._replace(
        turf=np.maximum(strips.turf * (1 - dug), props), across=np.where(dug > 0, yards.across, strips.across)
    )
    grass = np.maximum(grassy(rules, grid, ground, slope, hollow, strips.fallow), yards.plots) * (1 - dug)
    grass = np.minimum(np.maximum(grass, sedge), 1 - mud - pale)
    strips = Strips(*(ndimage.zoom(one, TEXELS / len(one), order=0) for one in strips))
    steep = to_picture(slope) > rules.mud.never_over_deg
    near_road = to_picture((ground.road < rules.pale.bed_reach).astype(float)) > 0.5
    in_house = to_picture(yards.floors) > 0.5
    in_yard = to_picture((yard > 0).astype(float)) > 0.5
    # And the spots next to it, or the picture would thin out what is worked at every edge.
    round_yard = ndimage.maximum_filter(in_yard, 3)
    field, grass, pale, mud = shares(rules.least_share, grass, strips.turf, pale, mud, steep)
    floor, road = pale * in_house, pale * (near_road & ~in_house)
    yard = pale * (in_yard & ~near_road & ~in_house)
    painted = dict(zip(GROUNDS, (field, grass, road, yard, floor, pale - road - yard - floor, mud)))
    doors = to_picture(fade(yards.entered_m, rules.worked.doors_m))
    churned = rules.worked.yard + (rules.worked.doors - rules.worked.yard) * doors
    worked = np.where(near_road, 1, churned * round_yard) * ~in_house
    print("ground:", ", ".join(f"{name} {100 * one.mean():.0f} %" for name, one in painted.items()))
    return painted, strips, to_picture(sedge), worked


def to_picture(field):
    """A field at the picture's spots, the outermost on the map's edge: each within half a grid step
    of the spot's own middle."""
    return ndimage.zoom(field, TEXELS / len(field), order=1)


def shares(least, grass, turf, pale, mud, steep):
    """The three grounds and the field under them at the picture's spots, traces left out. The `turf`, which
    is at these spots already, lies wherever no other ground does: too narrow to be softened."""
    over = np.stack(
        [to_picture(ndimage.gaussian_filter(one, EDGE_BLUR)) for one in (grass, pale, mud)]
    )
    over[2][steep] = 0
    over[0] = np.maximum(over[0], turf - over[1] - over[2])
    over[over < least] = 0
    over /= np.maximum(over.sum(0), 1)
    field = 1 - over.sum(0)
    field[field < least] = 0
    every = np.stack([field, *over])
    return every / every.sum(0)


def over_hollow(rules, grid, heights):
    """Metres over the lowest ground in the square that reaches `hollow_within_m` to each side."""
    even = ndimage.gaussian_filter(heights, HOLLOW_BLUR)
    window = 2 * int(rules.hollow_within_m / grid.spacing) + 1
    return even - ndimage.minimum_filter(even, window)


def grassy(paint_rules, grid, ground, slope, hollow, unploughed):
    """1 where the plough does not come or came last year (`unploughed`), 0 elsewhere."""
    rules = paint_rules.grass
    meadow = (hollow < rules.meadow_hollow_m) & (slope < rules.meadow_slope_deg)
    meadow &= ground.heights < rules.meadow_under_m
    left = (slope > rules.over_deg) | (
        grid.distance_to(slope > rules.bank_deg) < rules.beside_bank_m
    )
    grass = unploughed | meadow | left
    inner, outer = rules.verge
    return (grass | ((ground.road > inner) & (ground.road < outer))).astype(float)


def blocks(rules, grid, heights):
    """The map falls into blocks, each the land nearest to one random point and ploughed level along its
    hill, in strips of one width: the block of every place, by block the line across its furrows, radians
    from +X toward +Z, and its strips' width, and the metres from every place to the next block, true near
    it."""
    half = grid.side / 2
    rng = np.random.default_rng(rules.seed)
    centres = rng.uniform(-half, half, (rules.blocks, 2))
    bend = grid.waves(rules.bend)
    places = np.stack([grid.x + bend, grid.z], axis=-1)
    # The two next points, not one: three blocks meet at a corner.
    near = cKDTree(centres).query(places, k=3)
    (away_m, *others_m), (block, *others) = (np.moveaxis(one, -1, 0) for one in near)
    # A border runs half way between two points, in land that the bend draws wider or narrower.
    east, south = np.moveaxis(centres[others] - centres[block], -1, 0)
    by_south, by_east = np.gradient(bend, grid.spacing)
    drawn = np.hypot(east * (1 + by_east), south + east * by_south)
    border_m = ((np.square(others_m) - away_m**2) / (2 * drawn)).min(axis=0)
    rise = np.gradient(ndimage.gaussian_filter(heights, PLOUGH_BLUR), grid.spacing)
    south, east = (np.bincount(block.ravel(), one.ravel(), rules.blocks) for one in rise)
    across, width = np.arctan2(east, -south) + np.pi / 2, rng.choice(rules.widths_m, rules.blocks)
    return block, across, width, border_m


def parted(rules, grid, block, across, width, border_m):
    """The blocks cut into strips, some of them left in old grass, with a baulk between block and block.
    `across` and `width` are by block."""
    half = grid.side / 2
    metres = grid.x * np.cos(across[block]) + grid.z * np.sin(across[block])
    # Room for the strips to either side of the map's middle whichever way a block is ploughed, so
    # that a block's strips keep their lots when another block turns.
    most = math.ceil(math.hypot(half, half) / min(rules.widths_m))
    strip = np.floor(metres / width[block]).astype(int) + most
    lots = np.random.default_rng(rules.fallow_seed).random((rules.blocks, 2 * most + 1))
    fallow = lots[block, strip] < rules.fallow_share
    baulk_m = between(rules.baulk_m, grid.waves(rules.baulk_wander))
    baulk = clamp((baulk_m / 2 - border_m) / grid.spacing + 0.5)
    return Strips(block, strip, across[block], metres, width[block], fallow, baulk)


def bare_slope(rules, grid, road, slope):
    """Pale earth where the ground is too steep to hold its turf, and sooner beside a road."""
    patches = clamp(rules.slope_cover + grid.waves(rules.slope_ragged))
    bare = clamp(fade(slope, rules.slope_deg)) * patches
    cutting = clamp(fade(slope, rules.cutting_deg)) * (road < rules.cutting_within)
    return np.maximum(bare, cutting)


def muddy(rules, grid, ground, slope, hollow, wet, bed):
    """Mud under and round the water, in hollows, and on a road's bed only where it crosses one; and the old
    grass that stands in it, on no bed."""
    water_m = grid.distance_to(wet)
    level = slope < rules.hollow_slope_deg
    shore = clamp(fade(water_m, rules.from_water_m) + grid.waves(rules.water_ragged))
    shore *= water_m < rules.water_reach_m
    sump = clamp(fade(hollow, rules.hollow_m) + grid.waves(rules.hollow_ragged))
    sump *= level & (ground.heights < rules.hollow_under_m)
    mud = np.where(wet, 1, clamp(shore + sump)) * clamp(fade(slope, rules.slope_deg))
    sedge = mud * islands(rules.islands, grid, water_m, hollow) * (1 - bed)
    churned = clamp(fade(hollow, rules.road_hollow_m) + grid.waves(rules.road_ragged))
    churned *= bed * level * rules.road_share
    driven = (bed > 0.5) & ~wet
    return np.where(driven, churned, mud - sedge), np.where(driven, 0, sedge)


def islands(rules, grid, water_m, hollow):
    """The share of a muddy place that old grass keeps: more of it the shallower the hollow is, and none at
    the water."""
    few, many = rules.stands
    stands = few + (many - few) * clamp(fade(hollow, rules.hollow_m))
    stands += sum(grid.waves(one) for one in rules.ragged)
    return clamp(stands) * clamp(fade(water_m, rules.from_water_m))
