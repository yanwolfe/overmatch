"""What became of last year's grass: where it still stands, and where the mat that lies everywhere is
dry and pale or lets the wet earth through. All of it at the spots of the ground's picture."""

from __future__ import annotations

import math
from typing import NamedTuple

import numpy as np
from scipy import ndimage

from .drawing import TEXELS, loose
from .paint import SLOPE_BLUR, to_picture
from .plane import between, clamp, fade, smooth
from .room import against, covers, round_props

# Resolution: evens out the land before its way down is read, metres, so that a rut turns no streak.
WAY_DOWN_BLUR_M = 6
# Resolution: a patch is drawn out by this many spots first, and each doubling makes it twice as long.
STEP_SPOTS = 1.5
# Resolution: water is followed down for two to this power spots, more than a slope is long.
FALL_DOUBLINGS = 8
# Resolution: ploughed ground narrower than twice this many spots is a speck in the picture, not a field
# with an edge.
SPECK_SPOTS = 2
# Resolution: metres from one number to the next in the row that lines are read from, and how many there
# are before it begins again.
LINE_STEP_M = 0.02
LINE = 1 << 18
#: What the picture writes for a tone of 1, and the brightest it can say with its 255.
TONE_ONE = 128
TONE_MOST = 255 / TONE_ONE


class Straw(NamedTuple):
    """TEXELS x TEXELS each, row 0 in the north."""

    #: Tufts a square metre that stand tall, and how high, metres, where any do.
    tall: np.ndarray
    height_m: np.ndarray
    #: What the colour of grass and of bare slopes is multiplied by.
    tone: np.ndarray
    #: Tufts a square metre that stand a hand high.
    short: np.ndarray


class Spots(NamedTuple):
    """What the rules ask of every spot."""

    x: np.ndarray
    z: np.ndarray
    #: The share of it that is grass.
    grass: np.ndarray
    heights: np.ndarray
    slope: np.ndarray
    #: 1 where the plough may once have come, 0 where it was always too steep, and that of it which lies
    #: fallow.
    arable: np.ndarray
    fallow: np.ndarray
    #: Metres to the nearest ground of each name, 0 on it; `wet` is mud and open water.
    road_m: np.ndarray
    field_m: np.ndarray
    wet_m: np.ndarray
    #: How far feet and wheels have pressed it down, 0 to 1.
    trodden: np.ndarray
    #: 1 round every prop that stands fast, where no scythe comes, to 0 a step away.
    props: np.ndarray
    #: The share of it that old grass keeps of the mud.
    sedge: np.ndarray


def grow(drawing, grid, ground, standing, sizes, painted, strips, sedge):
    """The straw of the whole map. `painted`, `strips` and `sedge` are what `paint` returns; `sizes` holds the
    `Bounds` of each kind of building and prop."""
    rules = drawing.straw
    spots = look(drawing, grid, ground, standing.props, sizes, painted, strips, sedge)
    trail = Trail(grid, way(rules.mat, grid, spots, strips))
    tall, height_m = still_standing(drawing, grid, spots, standing, sizes, strips, trail)
    tone, earth = mat(rules.mat, grid, spots, strips, trail)
    short = clusters(rules, grid, spots, earth, tall)
    tone *= 1 - rules.shade.tall * np.minimum(tall / rules.shade.tall_from, 1)
    tone *= 1 - rules.shade.short * np.minimum(short / rules.shade.short_from, 1)
    tone *= rules.mean_tone / np.average(tone, weights=spots.grass)
    # A bare slope dries and soaks as the mat beside it does, but a road, a yard's way or a floor is no mat: the
    # mat's tone on it is a shadow of nothing.
    matted, bare = spots.grass + painted["slope"], painted["road"] + painted["yard"] + painted["floor"]
    tone = 1 + (tone - 1) * matted / np.maximum(matted + bare, 1e-6)
    # The picture can say no brighter tone. The driest spots of a sound drawing may pass it, so they are
    # held and counted, not refused.
    held = (tone > TONE_MOST).sum()
    tone = np.minimum(tone, TONE_MOST)
    grass = spots.grass > 0.5
    print(
        f"straw: tall on {100 * (tall[grass] > 1).mean():.0f} % of the grass, short tufts"
        f" {short[grass].mean():.2f} a square metre, the mat's tone {tone[grass].min():.2f} to"
        f" {tone[grass].max():.2f}, {held} spots held at the brightest"
    )
    return Straw(tall, height_m, tone, short)


def look(drawing, grid, ground, props, sizes, painted, strips, sedge):
    rules, over_deg = drawing.straw.trodden, drawing.paint.grass.over_deg
    heights = to_picture(ground.heights)
    water = to_picture((ground.water > ground.heights).astype(float))
    field = ndimage.binary_opening(painted["field"] > 0.5, iterations=SPECK_SPOTS)
    road, yard, wet = (
        one > 0.5 for one in (painted["road"], painted["yard"], painted["mud"] + water)
    )
    road, yard, field, wet = (grid.distance_to(area) for area in (road, yard, field, wet))
    pressed = np.maximum(fade(road, rules.from_road_m), fade(yard, rules.from_yard_m))
    x, z = to_picture(grid.x), to_picture(grid.z)
    # Nobody treads close along a fence, and whoever set a thing down trod round it.
    kinds = loose(drawing)
    fast, lying = ([one for one in props if (one.kind in kinds) == lies] for lies in (False, True))
    beside = round_props((x, z), grid.spacing, fast, sizes, drawing.straw.foot.prop_m)
    pressed = clamp(clamp(pressed) + waves(grid, rules.ragged) * (pressed > 0)) * (1 - beside)
    pressed = np.maximum(pressed, round_props((x, z), grid.spacing, lying, sizes, rules.round_loose_m))
    slope = grid.slope_deg(heights, SLOPE_BLUR)
    within = drawing.straw.mat.arable_within_deg
    arable = clamp(fade(slope, (over_deg + within, over_deg - within)))
    fallow = arable * strips.fallow
    grass = painted["grass"]
    return Spots(
        x, z, grass, heights, slope, arable, fallow, road, field, wet, pressed, beside, sedge
    )


def waves(grid, shape):
    """`Grid.waves` at the picture's spots."""
    return grid.waves(shape)[:TEXELS, :TEXELS]


# ---- What still stands ----


def still_standing(drawing, grid, spots, standing, sizes, strips, trail):
    """The tall tufts and their height: at every spot, of the one rule that leaves the most."""
    rules = drawing.straw
    tall, height_m = np.zeros_like(spots.grass), np.zeros_like(spots.grass)
    for share, kind in places(drawing, grid, spots, standing, sizes, strips, trail):
        tufts = share * kind.tufts
        most = tufts > tall
        tall[most] = tufts[most]
        lone = rules.edge.lone_height
        height_m[most] = (kind.height_m * (lone + (1 - lone) * share))[most]
    tall *= spots.grass * (1 - spots.trodden)
    tall[tall < rules.least_tall] = 0
    return tall, height_m


def places(drawing, grid, spots, standing, sizes, strips, trail):
    """Where old grass outlives the winter: the share of each rule, and what stands there."""
    rules, stands = drawing.straw, drawing.straw.stands
    edge = Edge(rules.edge, grid)
    yield edge.beside(spots.road_m), stands.road
    yield edge.beside(spots.field_m), stands.field
    yield edge.beside(spots.wet_m), stands.water
    # An island in the mud is there because its grass stands: no stretch of its edge is missing.
    yield edge.strip(spots.wet_m) * spots.sedge, stands.water
    level = spots.slope < drawing.paint.grass.over_deg
    yield edge.beside(old_border(rules.border, strips)) * level, stands.border
    steep = smooth(fade(spots.slope, rules.bank.slope_deg))
    ragged = sum(trail.drawn_out(one) for one in rules.bank.ragged)
    yield steep * smooth(rules.bank.cover + ragged), stands.bank
    yield round_objects(drawing, spots, standing, sizes) * edge.here, stands.foot
    yield spots.props, stands.foot
    yield old_patches(rules, spots, edge), stands.patch


class Edge:
    """The strip of old grass along the edge of bare earth: its width wanders, whole stretches of it are
    missing, and it is thickest a little way in."""

    def __init__(self, rules, grid):
        self.rules = rules
        self.width = between(rules.width_m, waves(grid, rules.wander))
        self.here = smooth(rules.stands + sum(waves(grid, one) for one in rules.gaps))

    def beside(self, metres):
        """Its share at so many metres from the edge."""
        return self.here * self.strip(metres)

    def strip(self, metres):
        """The same if no stretch were missing."""
        inward = metres / self.width
        rises, thins = (smooth(fade(inward, pair)) for pair in (self.rules.rises, self.rules.thins))
        return rises * thins


def old_border(rules, strips):
    """Metres from the line between two strips, where the border between them was kept."""
    lines = strips.block.max() + 1, strips.number.max() + 2
    kept = np.random.default_rng(rules.seed).random(lines)
    after = strips.metres / strips.width - strips.number
    nearer = strips.number + (after > 0.5)
    return np.where(
        kept[strips.block, nearer] < rules.kept,
        np.minimum(after, 1 - after) * strips.width,
        np.inf,
    )


def round_objects(drawing, spots, standing, sizes):
    """1 against every trunk and wall, where no scythe and no hoof comes, to 0 a step away."""
    rules, crowns = drawing.straw.foot, drawing.crowns()
    share, places = np.zeros_like(spots.grass), (spots.x, spots.z)
    for one in standing.trees:
        reach = rules.trunk_m + rules.per_crown * crowns[one.kind]
        against(share, places, (0, 0), one.x, one.z, one.yaw, reach, rules.edge_m)
    for one in standing.buildings:
        against(share, places, *covers(sizes[one.kind], one), rules.wall_m, rules.edge_m)
    return share


def old_patches(rules, spots, edge):
    """The ovals drawn by hand, as ragged as a strip's width."""
    share = np.zeros_like(spots.grass)
    for one in rules.patch:
        x, z, turn = spots.x - one.at[0], spots.z - one.at[1], np.radians(one.heading_deg)
        along, across = x * np.sin(turn) + z * np.cos(turn), x * np.cos(turn) - z * np.sin(turn)
        inside = 1 - np.hypot(along / (one.long_m / 2), across / (one.wide_m / 2))
        share = np.maximum(share, smooth(inside * one.wide_m / edge.width))
    return share


# ---- The mat ----


def mat(rules, grid, spots, strips, trail):
    """How bright the mat is, and the share of every spot at which earth shows through it."""
    crisp, soft = rules.edge
    broken = smooth(0.5 + waves(grid, rules.broken))
    edge = soft + (crisp - soft) * broken
    torn = sum(trail.drawn_out(one) for one in rules.patches) + runnels(rules.runnels, grid, spots)
    damp = lie(rules, grid, spots) + rules.trodden * spots.trodden
    damp += trail.drawn_out(rules.broad) + lined(rules, grid, spots, strips)
    # Where the mat is gone nothing evens the small patches out, however whole it is round about.
    deep = smooth((damp + torn - rules.earth.over) / rules.earth.bare_after)
    damp += torn * (rules.whole + (1 - rules.whole) * broken)
    earth = smooth((damp - rules.earth.over) / edge + 0.5)
    dry = smooth((-damp - rules.dry.over) / edge + 0.5)
    taken = rules.earth.by * (rules.earth.least + (1 - rules.earth.least) * deep)
    return np.exp(-rules.damp_darkens * damp) * (1 - taken * earth + rules.dry.by * dry), earth


def lie(rules, grid, spots):
    """How damp the lie of the land makes a place: water gathers in hollows, at the foot of slopes and
    round open water; crests and slopes to the sun dry first."""
    damp = rules.wet * clamp(fade(spots.wet_m, rules.from_wet_m))
    for reach_m in rules.hollow_reach_m:
        around = ndimage.uniform_filter(spots.heights, 2 * round(reach_m / grid.spacing) + 1)
        under = (around - spots.heights) / (rules.hollow_whole * reach_m)
        damp += rules.hollow * np.clip(under, -1, 1)
    southward, _ = np.gradient(grid.smooth(spots.heights, WAY_DOWN_BLUR_M), grid.spacing)
    return damp + rules.sunny * southward


def runnels(rules, grid, spots):
    """How damp the water leaves a slope that runs down it: where enough has come together there is a line
    of wet earth, `by` in its middle."""
    heights = grid.smooth(spots.heights, WAY_DOWN_BLUR_M) + waves(grid, rules.rough)
    drained_m2 = drained(heights, rules.seed) * grid.spacing**2
    line = smooth(fade(np.log(drained_m2), np.log(rules.drained_m2)))
    # Soaking leaves a line one spot wide this share of itself in its middle.
    left = min(grid.spacing / (math.sqrt(2 * math.pi) * rules.soaks_m), 1)
    soaked = np.minimum(grid.smooth(line, rules.soaks_m) / left, 1)
    return rules.by * soaked * clamp(fade(spots.slope, rules.slope_deg))


def drained(heights, seed):
    """How many spots drain through each, itself among them, when the water of every spot runs to the one
    of its eight neighbours that is steepest below it."""
    around = np.pad(heights, 1, constant_values=np.inf)
    # A diagonal step counts as 1 to 2 long, by lot: on the mean water then keeps to the slope's own way
    # down, not to one of eight.
    diagonal = 2 - np.random.default_rng(seed).random(heights.shape)
    steepest, nowhere = np.zeros_like(heights), heights.size
    spot, below = np.arange(nowhere).reshape(heights.shape), np.full(heights.shape, nowhere)
    for row, column in ((i, j) for i in (-1, 0, 1) for j in (-1, 0, 1) if i or j):
        beside = around[1 + row : TEXELS + 1 + row, 1 + column : TEXELS + 1 + column]
        falls = (heights - beside) / (diagonal if row and column else 1)
        steeper = falls > steepest
        steepest = np.where(steeper, falls, steepest)
        below = np.where(steeper, spot + row * TEXELS + column, below)
    # What runs into a pit goes `nowhere`, a last place that is emptied after every step.
    below, count = np.append(below, nowhere), np.append(np.ones(nowhere), 0)
    for _ in range(FALL_DOUBLINGS):
        count += np.bincount(below, count, len(below))
        count[nowhere] = 0
        below = below[below]
    return count[:nowhere].reshape(heights.shape)


def way(rules, grid, spots, strips):
    """The way a patch is drawn out, row and column: as long as 1 on steep and on ploughed ground, 0 on
    a level meadow."""
    rise = np.stack(np.gradient(grid.smooth(spots.heights, WAY_DOWN_BLUR_M), grid.spacing))
    down = -rise / np.maximum(np.hypot(*rise), 1e-9)
    down *= clamp(fade(spots.slope, rules.drawn_slope_deg))
    furrow = np.stack([np.cos(strips.across), -np.sin(strips.across)])
    return np.where(spots.fallow > 0.5, furrow, down)


class Trail:
    """Waves drawn out along a way that turns from spot to spot."""

    def __init__(self, grid, along):
        self.grid = grid
        self.places = np.indices(along.shape[1:], np.float32)
        #: How far along the way 1, 2, 4 ... steps lead from every spot, row and column.
        self.steps = [(along * STEP_SPOTS).astype(np.float32)]

    def drawn_out(self, shape):
        """The waves of `shape` evened out over its `drawn_m`, and as uneven after it as before."""
        doublings = round(math.log2(max(shape.drawn_m / self.grid.spacing / STEP_SPOTS, 1)))
        while len(self.steps) <= doublings:
            last = self.steps[-1]
            self.steps.append(last + np.stack([shifted(one, self.places + last) for one in last]))
        field = waves(self.grid, shape).astype(np.float32)
        for step in self.steps[:doublings]:
            field = (field + shifted(field, self.places + step)) / 2
        # What the mean over a length leaves of waves this wide, given back.
        wide = 2 * math.sqrt(math.pi) * shape.over_m / self.grid.spacing
        length = np.hypot(*self.steps[doublings]) if doublings else 0
        return field * (1 + (length / wide) ** 2) ** 0.25


def shifted(field, places):
    """`field` as it is at the `places`, row and column."""
    return ndimage.map_coordinates(field, places, order=1, mode="nearest")


def lined(rules, grid, spots, strips):
    """How damp the plough and the cattle left it: every strip by its lot, the furrows of old ploughland
    line by line, and on banks the treads that run level along them."""
    blocks, numbers = strips.block.max() + 1, strips.number.max() + 1
    lots = np.random.default_rng(rules.strips.seed).uniform(-1, 1, (blocks, numbers))
    strip = rules.strips.by * lots[strips.block, strips.number] * spots.arable
    # Each block reads its furrows from another place of the line.
    across = strips.metres + strips.block * grid.side
    furrows = lines(rules.furrows, grid, across) * spots.fallow
    treads = lines(rules.treads, grid, spots.heights) * clamp(fade(spots.slope, rules.treads_deg))
    return strip + furrows + treads


def lines(rules, grid, metres):
    """Uneven lines, one after another by the `metres`, which fade out and return."""
    line = np.random.default_rng(rules.seed).standard_normal(LINE)
    line = ndimage.gaussian_filter1d(line, rules.over_m / LINE_STEP_M, mode="wrap")
    at = (metres / LINE_STEP_M).astype(int) % LINE
    return rules.by * (line / line.std())[at] * smooth(0.5 + waves(grid, rules.fades))


def clusters(rules, grid, spots, earth, tall):
    """The short tufts: a few everywhere, most of them in loose clusters, none in the wet earth, and only
    on grass that the tall ones leave."""
    gathered = smooth(0.5 + sum(waves(grid, one) for one in rules.short.clusters))
    tufts = rules.short.everywhere + rules.short.clustered * gathered
    tufts *= (1 - earth) * (1 - spots.trodden) * spots.grass
    left = spots.grass - tall / rules.white.tall
    return np.minimum(tufts, rules.white.short * clamp(left))
