"""The bare land: fields, the swells that stand on them and the valleys cut into them."""

from __future__ import annotations

import numpy as np
from scipy import ndimage
from scipy.interpolate import RBFInterpolator

from .drawing import WrongDrawing
from .plane import soften

# Resolution. The sheet through the field heights has no detail finer than the hundreds of metres
# between its points: it is solved at every 16th ground point and filled in with cubic curves.
SHEET_STEPS = 16
# Resolution: metres of a drawn line in one piece, well under the distance it is rounded over.
PIECE_M = 16.0
# Resolution: a swell or valley that moves the finished land by less than this, metres, is lost in
# the land's own unevenness.
LEAST_M = 0.1


def bare_land(land, grid):
    """The height of every ground point before roads and water. Prints what each swell and valley
    did to the finished land, and stops for one that did nothing."""
    fields = field_sheet(land.fields, grid) + grid.waves(land.field_unevenness)
    roll = grid.waves(land.roll)
    bent = grid.bent(waves(land.bend_x, grid), waves(land.bend_z, grid))
    variation = 1 + grid.waves(land.swell_variation)
    # Which swell or valley, counted through both lists, each ground point has its height from.
    maker = np.full(fields.shape, -1)
    heights = fields
    for number, swell in enumerate(land.swell):
        ground = fields + swell_height(land, bent, swell, variation)
        maker[ground > heights] = number
        heights = np.maximum(heights, ground)
    raised = heights = grid.smooth(heights, land.crest_rounding_m) + roll
    for number, valley in enumerate(land.valley, len(land.swell)):
        ground = valley_height(land, bent, valley)
        maker[ground < heights] = number
        heights = lower(heights, ground, land.shoulder_m)
    finished = grid.smooth(heights, land.finish_m)
    for number, swell in enumerate(land.swell):
        over_fields = (finished - fields - roll)[maker == number]
        tell(f'swell "{swell.name}"', "stands", over_fields)
    for number, valley in enumerate(land.valley, len(land.swell)):
        tell(f'valley "{valley.name}"', "cuts", (raised - finished)[maker == number])
    return finished


def tell(entry, does, metres):
    """Prints the most an entry did where it made the ground, or stops for nothing."""
    most = metres.max(initial=0)
    if most < LEAST_M:
        raise WrongDrawing(
            entry,
            "leaves the finished land as it was: it lies off the map, or a valley or a higher"
            " swell takes its place",
            "move it, or delete it",
        )
    print(f"{entry} {does} {most:.1f} m")


def waves(several, grid):
    return sum(grid.waves(one) for one in several)


def field_sheet(points, grid):
    points = np.array(points)
    every = np.s_[::SHEET_STEPS, ::SHEET_STEPS]
    places = np.stack([grid.x[every], grid.z[every]], axis=-1)
    sheet = RBFInterpolator(points[:, :2], points[:, 2], kernel="thin_plate_spline")
    coarse = sheet(places.reshape(-1, 2)).reshape(places.shape[:2])
    return ndimage.zoom(coarse, len(grid.x) / len(coarse), order=3)


def swell_height(land, bent, swell, variation):
    """Metres over the fields, below 0 where they are higher. The ground falls from the crest at its
    two sides' angles, and past its ends at `run_out`."""
    crest = swell.height_m * variation
    gentlest = min(land.run_out, *np.tan(np.radians([swell.left_deg, swell.right_deg])))
    near = bent.nearest(soften(swell.crest, PIECE_M, land.rounding_m), crest.max() / gentlest)
    to_right = (near.side + 1) / 2
    fall = np.tan(np.radians(swell.left_deg + (swell.right_deg - swell.left_deg) * to_right))
    beside = np.maximum(near.distance - near.past_end, 0)
    return crest - fall * beside - land.run_out * near.past_end


def valley_height(land, bent, valley):
    """A floor of the drawn width and height, and from its edges the profiles of the two sides."""
    left, right = (np.array(land.profiles[side]).T for side in (valley.left, valley.right))
    widest = max(half for *_, half in valley.floor)
    reach = widest + max(left[0, -1], right[0, -1])
    near = bent.nearest(soften(valley.floor, PIECE_M, land.rounding_m), reach)
    floor, half_width = near.values
    beside = np.maximum(near.distance - half_width, 0)
    to_right = (1 + near.side) / 2
    rise = np.interp(beside, *left) * (1 - to_right) + np.interp(beside, *right) * to_right
    # Beyond its reach a valley stands above every land and so leaves the ground as it is.
    return np.where(near.distance <= reach, floor + rise, np.inf)


def lower(first, second, blend_m):
    """The lower of two grounds, rounded where they are within `blend_m` of each other."""
    first_wins = np.clip(0.5 + 0.5 * (second - first) / blend_m, 0, 1)
    second = np.minimum(second, first + blend_m)
    return second * (1 - first_wins) + first * first_wins - blend_m * first_wins * (1 - first_wins)
