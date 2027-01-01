"""The drawing file as typed data. What an entry means stands beside it in the drawing; here is its
shape, and every reason to refuse it that can be seen before any ground is made.
"""

from __future__ import annotations

import math
import sys
import tomllib
from collections import Counter
from dataclasses import dataclass, is_dataclass
from pathlib import Path
from typing import Annotated, NamedTuple, get_args, get_origin, get_type_hints

import numpy as np

from .plane import Walk, lengths, soften

REPO = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(REPO / "scripts/prop"))
import ron  # noqa: E402

#: What the ground's picture is made of (`paint.py`), as a drawing's [masks] may name it.
GROUNDS = ("field", "grass", "road", "yard", "floor", "slope", "mud")
#: What the strip of land behind a farm may be (`farms.py`).
STRIPS = ("dug", "orchard", "grass")
#: Spots a side of every picture of the ground. They are stretched over the map, so this is about one to a
#: ground cell; a finer picture would describe shape the ground does not have.
TEXELS = 1024
# What a tuft's record in the game can say, metres: its height (`TALLEST_M` in `src/grass/look.rs`), and how
# far it may stray from the middle of its spot (half of `TILE_M` in `src/grass/table.rs`).
TUFT_M, STRAYS_M = 2.0, 4.0
# Resolution: the least that a baulk measures, in spots. The game reads which way a furrow runs from one
# spot of the picture, so that where two ways meet they meet in stairs; with so much turf between them the
# plough has under half of the painted weight wherever they meet (0.48 at the most, MEASURED on the shipped
# map), so the turf hides the stairs but where a hole of its mat lets the soil through.
BAULK_SPOTS = 1.09

# Resolution: metres of a road's and a stream's line in one piece.
ROAD_PIECE_M = 4.0
STREAM_PIECE_M = 8.0
# Resolution: metres between two points of the line that wheels follow along a road, at the most: the
# ruts are laid straight from point to point.
WAY_PIECE_M = 2.0
# A street or row starts and ends within this of its road or stream, metres: farther off is a slip
# or another line.
OFF_LINE_M = 25.0

Point = tuple[float, float]
# A number at which a rule would divide by nothing, run for ever or do the reverse of what is drawn
# is refused by its type: the plain type, what must hold, and what to write instead.
Above0 = Annotated[float, lambda n: n > 0, "a number above 0"]
From0 = Annotated[float, lambda n: n >= 0, "a number of 0 or more"]
Share = Annotated[float, lambda n: 0 <= n <= 1, "a share from 0 to 1"]
Angle = Annotated[float, lambda n: 0 < n < 90, "an angle between 0 and 90 degrees"]
Whole = Annotated[int, lambda n: n >= 0, "a whole number of 0 or more"]
Several = Annotated[int, lambda n: n > 1, "a whole number above 1"]
# Enough to meet at a corner.
Blocks = Annotated[int, lambda n: n > 2, "a whole number above 2"]
Range = Annotated[tuple[float, float], lambda r: r[0] <= r[1], "[least, most], the least first"]
Fade = Annotated[tuple[float, float], lambda f: f[0] != f[1], "[none, full], not the same"]
Wears = Annotated[tuple[float, From0], lambda f: f[0] > f[1], "[none, full], the farther first"]
Gaps = Annotated[tuple[Above0, float], lambda r: r[0] <= r[1], "[least, most], the least first"]
Spread = Annotated[tuple[Above0, float], lambda r: r[0] < r[1], "[least, most], the lesser first"]
Grows = Annotated[tuple[Above0, float], lambda r: r[0] < r[1], "[none, full], the lesser first"]
Counts = Annotated[tuple[Whole, int], lambda r: r[0] <= r[1], "[fewest, most], the fewest first"]
Widths = Annotated[list[Above0], len, "a list of at least one number above 0"]
Shares = Annotated[
    dict[str, Share], lambda s: math.isclose(sum(s.values()), 1), "shares that add up to 1"
]
Mix = Annotated[
    dict[str, Share], lambda s: sum(s.values()) <= 1 + 1e-9, "shares that add up to 1 or less"
]
# A print holds a pressure in one byte of whole kilopascals (`src/track_prints/store.rs`).
Pressure = Annotated[float, lambda n: 1 <= n <= 255, "a pressure from 1 to 255 kPa"]
Side = Annotated[str, lambda s: s in ("both", "left", "right"), '"both", "left" or "right"']
OneSide = Annotated[str, lambda s: s in ("left", "right"), '"left" or "right"']


class WrongDrawing(Exception):
    """A drawing that cannot be built: which entry, what is wrong with it, and the repair."""

    def __init__(self, entry, fault, repair):
        super().__init__(f"{entry}: {fault}; {repair}")


@dataclass(frozen=True)
class Map:
    side_m: Above0
    height_span_m: Above0


@dataclass(frozen=True)
class Waves:
    over_m: From0
    by: From0
    seed: Whole


@dataclass(frozen=True)
class Swell:
    name: str
    crest: list[Point]
    height_m: Above0
    left_deg: Angle
    right_deg: Angle


@dataclass(frozen=True)
class Valley:
    name: str
    floor: list[tuple[float, float, float, From0]]
    left: str
    right: str


@dataclass(frozen=True)
class Land:
    rounding_m: Above0
    shoulder_m: Above0
    crest_rounding_m: From0
    finish_m: From0
    run_out: Above0
    swell_variation: Waves
    field_unevenness: Waves
    roll: Waves
    bend_x: list[Waves]
    bend_z: list[Waves]
    fields: list[tuple[float, float, float]]
    profiles: dict[str, list[Point]]
    swell: list[Swell]
    valley: list[Valley]


@dataclass(frozen=True)
class Line:
    """A road or a stream."""

    name: str
    line: list[Point]
    half_width_m: Above0


@dataclass(frozen=True)
class Streams:
    rounding_m: Above0
    bed_m: From0
    water_m: From0
    bank: Above0
    bed_share: Share
    wet_past_m: From0
    reach_m: Above0
    stream: list[Line]

    def built(self, stream):
        """The stream's line as it is dug, its corners rounded."""
        return soften(stream.line, STREAM_PIECE_M, self.rounding_m)


@dataclass(frozen=True)
class Pond:
    name: str
    at: Point
    depth_m: Above0
    dam: list[Point]


@dataclass(frozen=True)
class Ponds:
    crest_m: From0
    crest_half_width_m: From0
    face: Above0
    deepest_m: Above0
    pond: list[Pond]


@dataclass(frozen=True)
class Road(Line):
    #: How often each kind of `ruts.wheels` went along it; a kind it does not name never did.
    passes: dict[str, Whole]


@dataclass(frozen=True)
class Roads:
    rounding_m: Above0
    climb_deg: Angle
    bank: Above0
    reach_m: Above0
    join_m: Above0
    road: list[Road]

    def built(self, road):
        """The road's line as it is laid, its corners rounded."""
        return soften(road.line, ROAD_PIECE_M, self.rounding_m)

    def way(self, road):
        """The line that wheels follow along the road: as it is laid, in shorter pieces."""
        line = soften(road.line, WAY_PIECE_M, self.rounding_m)
        along = lengths(line)
        even = np.linspace(0, along[-1], math.ceil(along[-1] / WAY_PIECE_M) + 1)
        return np.stack([np.interp(even, along, column) for column in line.T], axis=1)


@dataclass(frozen=True)
class Wheels:
    tread_m: Above0
    wall_m: tuple[Above0, Above0]
    #: How many to a metre, and how high.
    bars: tuple[Whole, From0]
    fallen_m: From0
    fallen_over_m: Above0
    closed: Share
    gauge_m: Above0
    wander_m: From0
    wander_over_m: Above0

    def reach_m(self):
        """How far to a side of its road's middle a rut's wall may lie."""
        return self.gauge_m / 2 + self.wander_m + self.tread_m / 2 + self.wall_m[0]


@dataclass(frozen=True)
class Ruts:
    kpa: Pressure
    wheels: dict[str, Wheels]


@dataclass(frozen=True)
class BuildingKind:
    construction: str
    relief_m: From0
    #: Where one stands before each of its doors, in its construction's frame, x and z.
    doors: list[Point]


@dataclass(frozen=True)
class TreeKind:
    #: The baked constructions a tree of the kind may be, and how far the twigs of each reach from its trunk.
    shapes_m: dict[str, From0]
    water_m: From0


@dataclass(frozen=True)
class PropKind:
    construction: str
    beside: list[str]
    relief_m: Range


@dataclass(frozen=True)
class Placing:
    seed: Whole
    damp_m: From0


@dataclass(frozen=True)
class Buildings:
    from_map_edge_m: From0
    from_water_m: From0
    apart_m: From0
    apron_m: Above0
    steepest_deg: From0
    road_bed: From0
    yard_moves_m: From0


@dataclass(frozen=True)
class Streets:
    first_m: From0
    gable_share: Share
    gable_back_m: From0
    step_back_m: list[float]
    askew_deg: From0


@dataclass(frozen=True)
class Yard:
    kind: str
    at: Point
    heading_deg: float
    from_road: From0


@dataclass(frozen=True)
class Street:
    kind: str
    road: str
    start: Point
    end: Point


@dataclass(frozen=True)
class Settlement:
    name: str
    yards: list[Yard]
    streets: list[Street]


@dataclass(frozen=True)
class Region:
    name: str
    density: str
    line: list[Point]
    reach_m: Above0


@dataclass(frozen=True)
class Houses:
    """What every density says of the houses in it."""

    every_m: Gaps
    back_m: Range
    fence_m: Above0
    gap: Share
    things: dict[str, Share]


@dataclass(frozen=True)
class Lots(Houses):
    """A town's houses."""

    fences: Mix
    orchard: Share


@dataclass(frozen=True)
class Farms(Houses):
    """Farms, as `farms.py` lays them out."""

    fences: Shares
    front: Share
    sides: Share
    hedges: Mix
    yard_m: Range
    garden: Share
    fruit: Share
    tall: Counts
    strips: Mix
    strip_m: Range


@dataclass(frozen=True)
class Density:
    elsewhere: str
    region: list[Region]
    lot: dict[str, Lots]
    farm: dict[str, Farms]


@dataclass(frozen=True)
class FarmRules:
    plot_m: Above0
    front_m: From0
    opening_m: Above0
    lane_m: Above0
    lane_clear_m: Above0
    yard_past_m: From0
    deep_m: Above0
    edge_m: Above0
    drive_m: Above0
    #: How often each kind of `ruts.wheels` went into each yard, and on to the fields.
    passes: dict[str, Whole]
    fence_relief_m: Range


@dataclass(frozen=True)
class Row:
    name: str
    kind: str
    along: str
    start: Point
    end: Point
    sides: Side
    every_m: Above0
    off_m: From0
    stray_m: From0
    missing: Share


@dataclass(frozen=True)
class ByHand:
    kind: str
    at: Point
    heading_deg: float


@dataclass(frozen=True)
class Stretch:
    along: str
    start: Point
    end: Point
    side: OneSide
    off_m: From0


@dataclass(frozen=True)
class PropLine:
    name: str
    kinds: Shares
    braced: str
    bend_deg: Angle
    goes_on: tuple[bool, bool]
    every_m: Above0
    uneven: Share
    steps_m: list[float]
    stray_m: From0
    missing: Share
    stretches: list[Stretch]


@dataclass(frozen=True)
class Fence:
    panels: Shares
    alike: Counts
    broken: list[str]
    gates: list[str]
    least_run: Whole
    gap_panels: Counts


@dataclass(frozen=True)
class Fronts:
    plot_m: Above0
    beside_m: Range
    opening_m: Above0
    clear_m: From0
    apart_m: Above0
    fences: dict[str, Fence]


@dataclass(frozen=True)
class AtWalls:
    kinds: Shares
    off_wall_m: Range


@dataclass(frozen=True)
class InYards:
    kinds: Shares
    beside_m: Range
    behind_m: Range
    stray_deg: Angle


@dataclass(frozen=True)
class YardThings:
    tries: Whole
    off_way_m: From0
    at_walls: dict[str, AtWalls]
    loose: dict[str, InYards]


@dataclass(frozen=True)
class Props:
    from_map_edge_m: From0
    from_road: From0
    from_water_m: From0
    from_wall_m: From0
    from_junction_m: From0
    by_hand: list[ByHand]
    line: list[PropLine]
    fronts: Fronts
    yards: YardThings


@dataclass(frozen=True)
class Shores:
    kind: str
    count: Whole
    apart_m: From0
    from_water_m: Range
    from_pond_m: From0
    from_stream_m: From0
    steepest_deg: From0


@dataclass(frozen=True)
class Orchards:
    beside: str
    kind: str
    trees: Counts
    away_m: From0
    every_m: From0
    stray_m: From0
    steepest_deg: From0


@dataclass(frozen=True)
class FarmTrees:
    fruit: str
    every_m: Above0
    stray_m: From0
    tall: Shares
    tall_apart_m: From0
    steepest_deg: From0


@dataclass(frozen=True)
class Wood:
    name: str
    kind: str
    count: Whole
    apart_m: From0
    slope_deg: Range
    from_map_edge_m: Range
    patches: Waves
    patch_over: float
    from_road: From0
    stray_m: From0


@dataclass(frozen=True)
class Single:
    count: Whole
    kinds: Shares
    from_map_edge_m: From0
    steepest_deg: From0
    from_tree_m: From0
    from_building_m: From0


@dataclass(frozen=True)
class Open:
    at: Point
    heading_deg: float
    across_m: Above0
    ahead_m: Range


@dataclass(frozen=True)
class Trees:
    from_map_edge_m: From0
    from_road: From0
    from_road_per_crown_m: From0
    from_wall_m: From0
    from_wall_crowns: From0
    from_prop_m: From0
    apart_crowns: From0
    steepest_deg: From0
    row_uneven: Share
    open: list[Open]
    row: list[Row]
    shores: Shores
    orchards: Orchards
    farms: FarmTrees
    wood: list[Wood]
    single: Single


@dataclass(frozen=True)
class Starts:
    a_side: Several
    lattice_from_map_edge_m: From0
    moves_m: From0
    from_map_edge_m: From0
    from_water_m: From0
    from_tree_m: From0
    from_building_m: From0
    level_deg: From0
    moved_deg_per_m: From0
    apart_m: From0
    steepest_deg: From0


@dataclass(frozen=True)
class Strips:
    blocks: Blocks
    seed: Whole
    bend: Waves
    widths_m: Widths
    fallow_share: Share
    fallow_seed: Whole
    baulk_m: Gaps
    baulk_wander: Waves


@dataclass(frozen=True)
class Grass:
    meadow_hollow_m: From0
    meadow_slope_deg: From0
    meadow_under_m: float
    over_deg: From0
    bank_deg: From0
    beside_bank_m: From0
    verge: Range
    round_props_m: Above0


@dataclass(frozen=True)
class Pale:
    bed: Fade
    bed_reach: From0
    slope_deg: Fade
    slope_cover: float
    slope_ragged: Waves
    cutting_within: From0
    cutting_deg: Fade


@dataclass(frozen=True)
class Yards:
    behind_m: From0
    round_m: From0
    border: Waves
    to_road_m: From0
    to_next_m: From0
    goes_to: list[str]
    doorstep_m: From0
    way_m: Wears
    way_ragged: Waves
    thin: Share
    thin_m: Wears
    thin_ragged: Waves


@dataclass(frozen=True)
class Worked:
    yard: Share
    doors: Share
    doors_m: Wears


@dataclass(frozen=True)
class Islands:
    from_water_m: Fade
    hollow_m: Fade
    stands: Range
    ragged: list[Waves]


@dataclass(frozen=True)
class Mud:
    from_water_m: Fade
    water_ragged: Waves
    water_reach_m: From0
    hollow_m: Fade
    hollow_ragged: Waves
    hollow_slope_deg: From0
    hollow_under_m: float
    slope_deg: Fade
    never_over_deg: From0
    road_hollow_m: Fade
    road_ragged: Waves
    road_share: Share
    islands: Islands


@dataclass(frozen=True)
class Paint:
    hollow_within_m: From0
    least_share: Share
    strips: Strips
    grass: Grass
    pale: Pale
    yards: Yards
    worked: Worked
    mud: Mud


@dataclass(frozen=True)
class Masks:
    red: list[str]
    green: list[str]
    blue: list[str]


@dataclass(frozen=True)
class White:
    tall: Above0
    height_m: Above0
    short: Above0


@dataclass(frozen=True)
class TuftShade:
    tall: Share
    tall_from: Above0
    short: Share
    short_from: Above0


@dataclass(frozen=True)
class Trodden:
    from_road_m: Fade
    from_yard_m: Fade
    round_loose_m: From0
    ragged: Waves


@dataclass(frozen=True)
class Edge:
    width_m: Gaps
    wander: Waves
    stands: float
    gaps: list[Waves]
    rises: Fade
    thins: Fade
    lone_height: Share


@dataclass(frozen=True)
class Tufts:
    tufts: From0
    height_m: From0


@dataclass(frozen=True)
class Stands:
    road: Tufts
    field: Tufts
    water: Tufts
    border: Tufts
    bank: Tufts
    foot: Tufts
    patch: Tufts


@dataclass(frozen=True)
class Border:
    kept: Share
    seed: Whole


@dataclass(frozen=True)
class DrawnWaves(Waves):
    over_m: Above0
    drawn_m: From0


@dataclass(frozen=True)
class Bank:
    slope_deg: Fade
    cover: float
    ragged: list[DrawnWaves]


@dataclass(frozen=True)
class Foot:
    trunk_m: From0
    per_crown: From0
    wall_m: From0
    edge_m: Above0
    prop_m: Above0


@dataclass(frozen=True)
class Patch:
    at: Point
    long_m: Above0
    wide_m: Above0
    heading_deg: float


@dataclass(frozen=True)
class DryStraw:
    over: float
    by: From0


@dataclass(frozen=True)
class WetEarth:
    over: float
    by: Share
    least: Share
    bare_after: Above0


@dataclass(frozen=True)
class StripLots:
    by: From0
    seed: Whole


@dataclass(frozen=True)
class FadingLines:
    over_m: Above0
    by: From0
    seed: Whole
    fades: Waves


@dataclass(frozen=True)
class Runnels:
    rough: Waves
    seed: Whole
    drained_m2: Grows
    soaks_m: Above0
    slope_deg: Fade
    by: From0


@dataclass(frozen=True)
class Mat:
    hollow_reach_m: list[Above0]
    hollow_whole: Above0
    hollow: From0
    sunny: From0
    from_wet_m: Fade
    wet: From0
    trodden: From0
    broad: DrawnWaves
    patches: list[DrawnWaves]
    broken: Waves
    whole: Share
    runnels: Runnels
    drawn_slope_deg: Fade
    arable_within_deg: Above0
    damp_darkens: From0
    edge: tuple[Above0, Above0]
    earth: WetEarth
    dry: DryStraw
    strips: StripLots
    furrows: FadingLines
    treads: FadingLines
    treads_deg: Fade


@dataclass(frozen=True)
class ShortTufts:
    height_m: Spread
    everywhere: From0
    clustered: From0
    clusters: list[Waves]


@dataclass(frozen=True)
class Straw:
    white: White
    mean_tone: Above0
    least_tall: From0
    shade: TuftShade
    trodden: Trodden
    edge: Edge
    stands: Stands
    border: Border
    bank: Bank
    foot: Foot
    patch: list[Patch]
    mat: Mat
    short: ShortTufts


@dataclass(frozen=True)
class Drawing:
    map: Map
    land: Land
    streams: Streams
    ponds: Ponds
    roads: Roads
    ruts: Ruts
    building_kinds: dict[str, BuildingKind]
    prop_kinds: dict[str, PropKind]
    tree_kinds: dict[str, TreeKind]
    placing: Placing
    buildings: Buildings
    streets: Streets
    settlement: list[Settlement]
    density: Density
    farms: FarmRules
    props: Props
    trees: Trees
    starts: Starts
    paint: Paint
    masks: Masks
    straw: Straw

    def crowns(self):
        """How far the twigs of each shape of tree reach from its trunk, m."""
        return {name: reach for kind in self.tree_kinds.values() for name, reach in kind.shapes_m.items()}

    def region_at(self, x, z):
        """The nearest region of the density that reaches a place; None for a place elsewhere."""
        away = ((Walk(np.array(one.line)).nearest(x, z)[1], one) for one in self.density.region)
        reaching = (one for one in away if one[0] <= one[1].reach_m)
        return min(reaching, key=lambda one: one[0], default=(0, None))[1]

    def density_at(self, x, z):
        """The `Houses` that a place has."""
        density, region = self.density, self.region_at(x, z)
        return (density.lot | density.farm)[region.density if region else density.elsewhere]

    def nearest_road(self, x, z):
        """The road nearest to a place: its name, the metres walked there, how far it is, and its `Walk`."""
        walks = ((one.name, self.walk(one.name)) for one in self.roads.road)
        return min(((name, *walk.nearest(x, z), walk) for name, walk in walks), key=lambda one: one[2])

    def walk(self, name):
        """Along the middle of the road or stream of this name, as it is built."""
        works = ((self.roads, self.roads.road), (self.streams, self.streams.stream))
        return next(
            Walk(work.built(one)) for work, lines in works for one in lines if one.name == name
        )


def load(path):
    """The drawing at `path`, refused with a reason unless its entries fit together."""
    try:
        table = tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError) as error:
        raise WrongDrawing("the file", f"cannot be read: {error}", "repair it there") from error
    drawing = parse(Drawing, table, "")
    check_lines(drawing)
    check_land(drawing)
    check_names(drawing)
    check_stretches(drawing)
    check_junctions(drawing)
    check_ruts(drawing)
    check_baulks(drawing)
    check_straw(drawing)
    return drawing


# ---- Reading ----


def parse(kind, value, entry):
    """`value` as `kind`, or a stop that names the `entry`."""
    if is_dataclass(kind):
        return parse_table(kind, value, entry)
    shape, inner = get_origin(kind), get_args(kind)
    if shape is Annotated:
        plain, holds, words = inner
        read = parse(plain, value, entry)
        need(holds(read), entry, f"is {value!r}", f"write {words}")
        return read
    if shape is dict and isinstance(value, dict):
        return {key: parse(inner[1], one, joined(entry, key)) for key, one in value.items()}
    if shape is list and isinstance(value, list):
        return [parse(inner[0], one, numbered(entry, i, one)) for i, one in enumerate(value)]
    if shape is tuple and isinstance(value, list) and len(value) == len(inner):
        parts = enumerate(zip(inner, value))
        return tuple(parse(one, part, f"{entry}[{i}]") for i, (one, part) in parts)
    if kind is float and type(value) in (int, float) and math.isfinite(value):
        return float(value)
    if kind in (int, str, bool) and type(value) is kind:
        return value
    raise WrongDrawing(entry, f"is {value!r}", f"write {wanted(kind)}")


def parse_table(kind, value, entry):
    need(isinstance(value, dict), entry, f"is {value!r}", "write a table")
    hints = get_type_hints(kind, include_extras=True)
    for name in hints:
        need(name in value, joined(entry, name), "is missing", "write it; no key has a default")
    for name in value:
        known(name, hints, joined(entry, name), "keys")
    parts = {name: parse(hint, value[name], joined(entry, name)) for name, hint in hints.items()}
    return kind(**parts)


def joined(entry, key):
    return f"{entry}.{key}" if entry else key


def numbered(entry, index, value):
    """A list's entry by its name where it has one, by its place from 0 where it has none."""
    name = value.get("name") if isinstance(value, dict) else None
    return f'{entry} "{name}"' if name else f"{entry}[{index}]"


def wanted(kind):
    shape, inner = get_origin(kind), get_args(kind)
    if is_dataclass(kind) or shape is dict:
        return "a table"
    if shape is Annotated:
        return inner[-1]
    if shape is tuple:
        return f"[{', '.join(wanted(one) for one in inner)}]"
    if shape is list:
        return f"a list, each {wanted(inner[0])}"
    return {float: "a number", int: "a whole number", str: "a name"}[kind]


# ---- Refusing ----


def need(holds, entry, fault, repair):
    if not holds:
        raise WrongDrawing(entry, fault, repair)


def known(name, names, entry, where):
    need(
        name in names,
        entry,
        f"{name!r} is not one of the {where}",
        f"write one of: {', '.join(names) or 'none is drawn'}",
    )


def check_lines(drawing):
    """Every line has a length, and what lies on the land lies on the map."""
    half = drawing.map.side_m / 2
    on_map = [(f'road "{one.name}"', one.line) for one in drawing.roads.road]
    on_map += [(f'stream "{one.name}"', one.line) for one in drawing.streams.stream]
    on_map += [(f'the dam of pond "{one.name}"', one.dam) for one in drawing.ponds.pond]
    elsewhere = [(f'swell "{one.name}"', one.crest) for one in drawing.land.swell]
    elsewhere += [(f'valley "{one.name}"', one.floor) for one in drawing.land.valley]
    elsewhere += [(f'density.region "{one.name}"', one.line) for one in drawing.density.region]
    for entry, line in on_map + elsewhere:
        need(len(line) > 1, entry, "has fewer than two points", "draw a line")
        for a, b in zip(line, line[1:]):
            need(a[:2] != b[:2], entry, f"has the point {spot(*a[:2])} twice in a row", "drop one")
    places = [(entry, point) for entry, line in on_map for point in line]
    places += [(f'pond "{one.name}"', one.at) for one in drawing.ponds.pond]
    places += [(f"straw.patch[{i}]", one.at) for i, one in enumerate(drawing.straw.patch)]
    for settlement in drawing.settlement:
        places += [(f'a yard of "{settlement.name}"', yard.at) for yard in settlement.yards]
    places += [("props.by_hand", one.at) for one in drawing.props.by_hand]
    for entry, (x, z) in places:
        need(
            max(abs(x), abs(z)) <= half,
            entry,
            f"leaves the map at {spot(x, z)}",
            f"end it on the edge or inside: x and z run from {-half:g} to {half:g}",
        )
    for entry, metres in (
        ("trees.single.from_map_edge_m", drawing.trees.single.from_map_edge_m),
        ("starts.lattice_from_map_edge_m", drawing.starts.lattice_from_map_edge_m),
    ):
        need(metres < half, entry, f"is {metres:g}, which leaves no land", f"write under {half:g}")


def spot(x, z):
    return f"[{x:g}, {z:g}]"


def check_land(drawing):
    land, span = drawing.land, drawing.map.height_span_m
    need(len(land.fields) > 2, "land.fields", "has fewer than three points", "a sheet needs three")
    for (x, z), count in Counter((x, z) for x, z, _ in land.fields).items():
        need(count == 1, "land.fields", f"has {spot(x, z)} {count} times", "keep one height there")
    places = np.array(land.fields)[:, :2]
    beside = np.linalg.matrix_rank(places - places[0]) == 2
    need(beside, "land.fields", "all lie on one line", "add a point beside it")
    for name, profile in land.profiles.items():
        entry = f"land.profiles.{name}"
        outward = [out for out, _ in profile]
        need(profile[:1] == [(0, 0)], entry, "does not start at [0, 0]", "add that point")
        need(
            all(a < b for a, b in zip(outward, outward[1:])),
            entry,
            "turns back toward the floor",
            "order its points by distance",
        )
        need(
            profile[-1][1] > span,
            entry,
            f"ends {profile[-1][1]:g} m up, where it could cut off the fields above it",
            f"add a last point over {span:g} m, the span of heights",
        )
    for valley in land.valley:
        for name in (valley.left, valley.right):
            known(name, land.profiles, f'valley "{valley.name}"', "profiles")


def check_names(drawing):
    """Every name that points at another entry finds one, and only one."""
    roads = [one.name for one in drawing.roads.road]
    lines = roads + [one.name for one in drawing.streams.stream]
    shapes = [name for kind in drawing.tree_kinds.values() for name in kind.shapes_m]
    kinds = [*drawing.building_kinds, *drawing.prop_kinds, *shapes]
    painted = drawing.masks.red + drawing.masks.green + drawing.masks.blue
    for where, names in (
        ("roads and streams", lines),
        ("kinds and tree_kinds.shapes_m", kinds),
        ("masks", painted),
        ("settlements", [one.name for one in drawing.settlement]),
        ("props.line", [line.name for line in drawing.props.line]),
        ("density.lot and density.farm", [*drawing.density.lot, *drawing.density.farm]),
        ("props.yards.at_walls and props.yards.loose", [*drawing.props.yards.at_walls, *drawing.props.yards.loose]),
        ("trees.row", [row.name for row in drawing.trees.row]),
        ("trees.wood", [wood.name for wood in drawing.trees.wood]),
    ):
        for name, count in Counter(names).items():
            need(count == 1, where, f"{name!r} is there {count} times", "name each once")
    for ground in painted:
        known(ground, GROUNDS, "masks", "grounds")
    for settlement in drawing.settlement:
        entry = f'settlement "{settlement.name}"'
        for building in settlement.yards + settlement.streets:
            known(building.kind, drawing.building_kinds, entry, "building kinds")
        for street in settlement.streets:
            known(street.road, roads, entry, "roads")
    for name, kind in drawing.prop_kinds.items():
        for other in kind.beside:
            known(other, drawing.prop_kinds, f"prop_kinds.{name}", "prop kinds")
            rest = drawing.prop_kinds[other].beside
            need(not rest, f"prop_kinds.{other}", f"stands beside {name!r} and has {rest} beside it", "empty it")
    for name, kind in drawing.building_kinds.items():
        need(kind.doors, f"building_kinds.{name}.doors", "is empty", "write where one stands before its door")
    for one in drawing.props.by_hand:
        known(one.kind, drawing.prop_kinds, "props.by_hand", "prop kinds")
    for kind in drawing.paint.yards.goes_to:
        known(kind, drawing.prop_kinds, "paint.yards.goes_to", "prop kinds")
    for line in drawing.props.line:
        entry = f'props.line "{line.name}"'
        for kind in (*line.kinds, line.braced):
            known(kind, drawing.prop_kinds, entry, "prop kinds")
        for stretch in line.stretches:
            known(stretch.along, lines, entry, "roads or streams")
    check_density_names(drawing)
    check_tree_names(drawing, lines)


def check_density_names(drawing):
    fences, yards, density = drawing.props.fronts.fences, drawing.props.yards, drawing.density
    for name, fence in fences.items():
        for kind in (*fence.panels, *fence.broken, *fence.gates):
            known(kind, drawing.prop_kinds, f"props.fronts.fences.{name}", "prop kinds")
    for where, things in (("at_walls", yards.at_walls), ("loose", yards.loose)):
        for name, thing in things.items():
            for kind in thing.kinds:
                known(kind, drawing.prop_kinds, f"props.yards.{where}.{name}", "prop kinds")
    rows = density.lot | density.farm
    known(density.elsewhere, rows, "density.elsewhere", "densities")
    for region in density.region:
        known(region.density, rows, f'density.region "{region.name}"', "densities")
    for name, row in rows.items():
        for fence in row.fences:
            known(fence, fences, f"fences of the density {name!r}", "fences")
        for thing in row.things:
            known(thing, [*yards.at_walls, *yards.loose], f"things of the density {name!r}", "things in yards")
    for name, row in density.farm.items():
        for hedge in row.hedges:
            known(hedge, fences, f"density.farm.{name}.hedges", "fences")
        for kind in row.strips:
            known(kind, STRIPS, f"density.farm.{name}.strips", "strips of land")


def check_tree_names(drawing, lines):
    for name, kind in drawing.tree_kinds.items():
        need(kind.shapes_m, f"tree_kinds.{name}.shapes_m", "is empty", "name a baked tree in it")
    trees = drawing.trees
    growing = [(f'trees.row "{row.name}"', row.kind) for row in trees.row]
    growing += [(f'trees.wood "{wood.name}"', wood.kind) for wood in trees.wood]
    growing += [("trees.shores", trees.shores.kind), ("trees.orchards", trees.orchards.kind)]
    growing += [("trees.farms", kind) for kind in (trees.farms.fruit, *trees.farms.tall)]
    growing += [("trees.single.kinds", kind) for kind in trees.single.kinds]
    for entry, kind in growing:
        known(kind, drawing.tree_kinds, entry, "tree kinds")
    for row in trees.row:
        known(row.along, lines, f'trees.row "{row.name}"', "roads or streams")
    known(trees.orchards.beside, drawing.building_kinds, "trees.orchards", "building kinds")


def check_stretches(drawing):
    """Every street, row and stretch of a line of props starts and ends at its road or stream."""
    stretches = [
        (f'settlement "{one.name}", {street.road}', street.road, street)
        for one in drawing.settlement
        for street in one.streets
    ]
    stretches += [
        (f'props.line "{line.name}", {one.along}', one.along, one)
        for line in drawing.props.line
        for one in line.stretches
    ]
    stretches += [(f'trees.row "{row.name}"', row.along, row) for row in drawing.trees.row]
    astray = []
    for entry, name, stretch in stretches:
        walk = drawing.walk(name)
        for place in (stretch.start, stretch.end):
            _, off_m = walk.nearest(*place)
            if off_m > OFF_LINE_M:
                astray.append(f'{entry}: {spot(*place)} is {off_m:.0f} m from "{name}"')
    refuse_all("streets and rows", astray, f"start and end each within {OFF_LINE_M:g} m of it")


class RoadEnd(NamedTuple):
    """An end of a road inside the map, and the nearest place on another road's middle."""

    road: Line
    at: Point
    other: Line
    nearest: Point
    off_m: float


def road_ends(drawing):
    roads, half = drawing.roads.road, drawing.map.side_m / 2
    walks = {road.name: drawing.walk(road.name) for road in roads}
    for road in roads:
        for at in (road.line[0], road.line[-1]):
            ways = [(*walks[one.name].nearest(*at), one) for one in roads if one is not road]
            if ways and max(abs(at[0]), abs(at[1])) < half:
                metres, off_m, other = min(ways, key=lambda way: way[1])
                yield RoadEnd(road, at, other, walks[other.name].at(metres)[0], off_m)


def check_junctions(drawing):
    """A road ends on another's bed or in the open: not beside a bed, on ground that road shapes."""
    beside = [
        f'"{end.road.name}" ends at {spot(*end.at)}, {end.off_m:.0f} m from the middle of'
        f' "{end.other.name}", which is at {spot(*np.round(end.nearest, 1))}'
        for end in road_ends(drawing)
        if end.other.half_width_m < end.off_m < drawing.roads.reach_m
    ]
    refuse_all("roads", beside, "end each there, or farther off than roads.reach_m")


def check_ruts(drawing):
    """Two ruts of a pass lie side by side, and all of them on the bed of their road."""
    kinds = drawing.ruts.wheels
    for name in drawing.farms.passes:
        known(name, kinds, "farms.passes", "ruts.wheels")
    for name, wheels in kinds.items():
        least_m = wheels.tread_m + 2 * wheels.wall_m[0]
        need(
            wheels.gauge_m > least_m,
            f"ruts.wheels.{name}.gauge_m",
            f"is {wheels.gauge_m:g}, which makes one rut of the two",
            f"write more than the tread and two walls, {least_m:g}",
        )
    for road in drawing.roads.road:
        for name, count in road.passes.items():
            known(name, kinds, f'passes of "{road.name}"', "ruts.wheels")
            reach_m = kinds[name].reach_m()
            need(
                not count or road.half_width_m >= reach_m,
                f'half_width_m of "{road.name}"',
                f"is {road.half_width_m:g}, and the ruts of {name} reach {reach_m:g} m to a side",
                "widen the bed, or lessen the kind's wander_m",
            )


def check_baulks(drawing):
    """The turf between two ways of ploughing hides the stairs of the picture that says which way each is."""
    side_m, narrow_m = drawing.map.side_m, drawing.paint.strips.baulk_m[0]
    least_m = math.ceil(100 * BAULK_SPOTS * side_m / TEXELS) / 100
    need(
        narrow_m >= least_m,
        "paint.strips.baulk_m",
        f"narrows to {narrow_m:g} m, which shows the picture's stairs on a map of {side_m:g} m",
        f"let the least be {least_m:g} m or more",
    )


def check_straw(drawing):
    """No more tufts stand, and none taller, than the picture's channels can say, and no tuft is taller or
    strays farther than the game can draw. Tall ones stand in bunches, which are the look's."""
    straw = drawing.straw
    white, short = straw.white, straw.short.everywhere + straw.short.clustered
    beyond = [
        f"{name}: {kind.tufts:g} tufts of {kind.height_m:g} m"
        for name, kind in vars(straw.stands).items()
        if kind.tufts > white.tall or kind.height_m > white.height_m
    ]
    most = f"straw.white holds {white.tall:g} tufts of {white.height_m:g} m"
    refuse_all("straw.stands", beyond, f"{most}: raise it, or lessen these")
    need(
        short <= white.short,
        "straw.short",
        f"has up to {short:g} tufts, more than straw.white.short, {white.short:g}",
        "raise that, or lessen these",
    )
    bunches = ron.load(REPO / "assets/terrain/tufts.ron")["bunches"]
    (gains, _), (reach_m, _) = bunches["height"], bunches["reach_m"]
    for entry, height_m, most_m in (
        ("straw.white.height_m", white.height_m, TUFT_M / sum(gains)),
        ("straw.short.height_m", straw.short.height_m[1], TUFT_M),
    ):
        fault = f"{height_m:g} m makes tufts of over {TUFT_M:g} m, which the game does not draw"
        need(height_m <= most_m, entry, fault, f"lessen it to {math.floor(100 * most_m) / 100:g} m")
    widest_m = (STRAYS_M - reach_m) * TEXELS
    need(
        drawing.map.side_m <= widest_m,
        "map.side_m",
        f"{drawing.map.side_m:g} m makes spots so wide that a tuft strays over {STRAYS_M:g} m from its own",
        f"draw a map no wider than {widest_m:.0f} m",
    )


def refuse_all(entry, faults, repair):
    """One stop for every fault of a kind, since one moved road leaves several behind."""
    need(not faults, entry, "".join(f"\n    {fault}" for fault in faults), f"\n    {repair}")


# ---- Facts of the constructions ----


class Bounds(NamedTuple):
    """The rectangle that holds all of a construction, the eaves included, seen from above in its own
    frame, m: x runs east and z south."""

    west: float
    north: float
    east: float
    south: float

    def widened_by(self, other):
        """The rectangle that holds both, in one frame."""
        least, most = zip(self[:2], other[:2]), zip(self[2:], other[2:])
        return Bounds(*map(min, least), *map(max, most))

    def half(self):
        """Half the width (x) and half the length (z) of the rectangle that holds it with its origin in
        the middle."""
        return max(-self.west, self.east), max(-self.north, self.south)


def bounds(drawing):
    """The bounds of each kind whose room is its construction's own: the buildings and the props."""
    for name, kind in drawing.tree_kinds.items():
        for shape in kind.shapes_m:
            construction(f"tree_kinds.{name}.shapes_m", shape)
    sizes = {}
    for where, kinds in (
        ("building_kinds", drawing.building_kinds),
        ("prop_kinds", drawing.prop_kinds),
    ):
        for name, kind in kinds.items():
            entry = f"{where}.{name}"
            path = construction(entry, kind.construction)
            try:
                hulls = [element["hull"] for element in ron.load(path)["elements"]]
                xs, _, zs = zip(*(point for hull in hulls for point in hull))
                sizes[name] = Bounds(min(xs), min(zs), max(xs), max(zs))
            except (KeyError, ValueError) as error:
                fault = f"has no bounds: {path.name} gives no hulls ({error})"
                raise WrongDrawing(entry, fault, "bake the construction again") from error
    return sizes


def loose(drawing):
    """The kinds of prop that nothing but their weight holds to the ground: what somebody set down there.

    The feet say so, each by the row it names: the table of rows also holds what joins a thing's own parts."""
    found = set()
    for name, kind in drawing.prop_kinds.items():
        baked = ron.load(construction(f"prop_kinds.{name}", kind.construction))
        if {baked["attachments"][anchor["attachment"]] for anchor in baked["anchors"]} == {"resting"}:
            found.add(name)
    return found


def construction(entry, name):
    """The baked file of the construction a kind names."""
    path = REPO / "assets/constructions" / name / f"{name}.construction.ron"
    need(path.is_file(), entry, f"names {name!r}, and there is no {path.name}", "name a baked one")
    return path
