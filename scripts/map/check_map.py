#!/usr/bin/env python3
"""check_map.py: whether things stand where the game needs them on a map.

    python3 scripts/map/check_map.py <map folder> <assets folder>

Checks what the tests of the shipped map say only after a build, or nothing says: the room between
objects, level ground, start points, the bots' homes, the lanes between farms, the map picture, the depth of its
ponds, the duel's places and the battle strip.
Of what the game refuses to load, only the files that a person authors are looked for: `src/map.rs`
owns the other rules. An authoring tool, not a CI gate; needs numpy and Pillow. Exits 1 on a fault;
a warning is for an author to look at. The game accepts some of the faults too.
"""

import ast
import json
import math
import re
import sys
import tomllib
from pathlib import Path
from typing import NamedTuple

import numpy as np
from PIL import Image

REPO = Path(__file__).resolve().parents[2]
sys.dont_write_bytecode = True
sys.path.insert(0, str(REPO / "scripts/prop"))
import ron  # noqa: E402

# What a map's folder needs and `build_map.py` does not write, with a file in `view/sky/` for each sky that
# `skies.ron` lists.
BY_HAND = "boundary.ron", "surface.ron", "skies.ron"
# Between the solids of two objects, each solid as the box round it, m. Stricter than the load gate, which
# lets solids touch and takes their true shapes.
APART_M = 0.01
# How far ground under a building may leave its origin's height and still be called level, m.
PAD_M = 0.02
# How a thing holds to the ground, by the row of `attachments.ron` its foot has: a bed of mortar, the soil
# round a post or a bush's stem, a tree's roots, or nothing but its weight.
HOLDS = {
    "resting": "loose",
    "mortared": "laid",
    "dug_in_mud": "dug",
    "staked_in_mud": "dug",
    "grown_in_mud": "dug",
    "broadleaf_root_plate": "grown",
}
# StandIn for a law of a foot by its depth: the game holds one alike however deep it stands. This share of the
# depth it was built for must be in the soil, where a post still holds 4/9 of what turns the whole (DERIVED by
# the law beside `dug_in_mud`).
DUG = 0.75
# How far the widest tank that ships reaches from its middle, m (MEASURED from its collision shapes).
WIDEST_M = 3.7
# From a parked tank to an object, m. Stricter than the start points' test, which asks for the
# widest tank's radius along one axis: 10 m leaves at least 7 m there, and that tank needs `WIDEST_M`.
CLEAR_M = 10.0
# What begins higher over the ground than this hangs over a lane, as a bough does: a tank goes under it or pushes it
# aside, m.
HANGS_M = 1.0
# A slope to look at under the duel's parked tanks, degrees (ASSUMED).
LEVEL_DEG = 3.0
# How far the ground may rise over the line between the duel's places, m: well under the 1.2 m
# above the hull's root at which `src/headless_test.rs` draws its sight line.
SIGHT_RISE_M = 0.5
# The battle strip's search: steps of its anchor, m, and heading, degrees; the raster it reads
# slopes from, m; the room between two anchors it tells apart, m; and how many it names.
ANCHOR_STEP_M, HEADING_STEP_DEG, RASTER_M, SPREAD_M, NAMED = 10.0, 5, 2.0, 50.0, 5


def source(file, name):
    """The value the game's source `file` binds to `name`, in the one place it does."""
    text = (REPO / "src" / file).read_text()
    found = re.findall(rf"\b(?:const|let) {name}\b[^=]*= (.*?);", text, re.S)
    if len(found) != 1:
        sys.exit(
            f"check_map: src/{file} binds {name} {len(found)} times, not once; read this limit "
            "where it lives now"
        )
    return ast.literal_eval(found[0].replace("Vec2::new", ""))


def battle(name):
    return source("tank/battle.rs", name)


def spot(point):
    return "({:.1f}, {:.1f})".format(*point)


class Ground:
    """The heights the game stands things on: `src/terrain_grid.rs`'s `height_at`, two triangles a
    cell."""

    def __init__(self, heights, half):
        self.heights, self.half = heights, half

    def at(self, x, z):
        last = len(self.heights) - 1
        share = ((np.asarray(w) + self.half) / (2 * self.half) for w in (x, z))
        u, v = (np.clip(s * last, 0, last) for s in share)
        i, j = (np.minimum(w.astype(int), last - 1) for w in (u, v))
        u, v = u - i, v - j
        h00, h10 = self.heights[j, i], self.heights[j, i + 1]
        h01, h11 = self.heights[j + 1, i], self.heights[j + 1, i + 1]
        return np.where(
            u + v <= 1,
            h00 + (h10 - h00) * u + (h01 - h00) * v,
            h11 + (h10 - h11) * (1 - v) + (h01 - h11) * (1 - u),
        )

    def slope_deg(self, x, z):
        """Over 6 m each way, as the battle scene's test reads it."""
        dx = (self.at(x + 3, z) - self.at(x - 3, z)) / 6
        dz = (self.at(x, z + 3) - self.at(x, z - 3)) / 6
        return np.degrees(np.arctan(np.hypot(dx, dz)))


def read_ground(folder, level):
    block = level["terrain"]["heightmap"]
    decode, half = block["height_decode"], block["world_extent_xz"]["maximum"][0]
    picture = Image.open(folder / block["asset"])
    full = {"L": 255, "I;16": 65535}.get(picture.mode)
    if full is None:
        sys.exit(f"check_map: {block['asset']} is {picture.mode}; make it 8-bit or 16-bit grey")
    heights = np.asarray(picture) / full * decode["scale_m"] + decode["offset_m"]
    size = source("terrain_grid.rs", "GRID_RESOLUTION")
    if len(heights) > size:
        line = np.linspace(-half, half, size)
        heights = Ground(heights, half).at(line[None, :], line[:, None])
    return Ground(heights, half)


class Kind(NamedTuple):
    """What an object is, in its own frame: its bounds `low..high` and those of each of its solids, the
    middles of its feet, which hold it to the ground, and the corners round them; each (x, y, z)."""

    low: np.ndarray
    high: np.ndarray
    solids: list
    feet: np.ndarray
    toes: np.ndarray
    #: How it holds: "laid" on a level bed, "dug" into the ground, "grown" there, or "loose" on it.
    holds: str


class Placed(NamedTuple):
    """An object, turned by `turn` and moved to `at`."""

    id: str
    at: np.ndarray
    turn: np.ndarray
    kind: Kind

    def world(self, plan):
        """Points (x, z) of its own frame, in the world."""
        return self.at + np.asarray(plan) @ self.turn

    def corners(self):
        return self.round(self.kind.low, self.kind.high)

    def round(self, low, high):
        """The corners in plan, in the world, of a box of its own frame."""
        (a, _, b), (c, _, d) = low, high
        return self.world([(a, b), (c, b), (c, d), (a, d)])

    def reach(self):
        """The radius the battle scene's test gives it about its origin, m."""
        return math.hypot(*np.maximum(np.abs(self.kind.low), np.abs(self.kind.high))[[0, 2]])


def read_placed(folder, assets, level):
    kinds = {}
    for name, asset in ron.load(folder / "prototypes.ron").items():
        baked = ron.load(assets / "constructions" / asset / f"{asset}.construction.ron")
        points = [p for part in baked["elements"] + baked["chunks"] for p in part["hull"]]
        solids = [part["hull"] for part in baked["elements"]]
        feet = np.array([anchor["centroid"] for anchor in baked["anchors"]])
        toes = np.array([toe for anchor in baked["anchors"] for toe in round_foot(baked, anchor)])
        holds = how_held(asset, {baked["attachments"][anchor["attachment"]] for anchor in baked["anchors"]})
        whole, *solids = [(np.min(one, axis=0), np.max(one, axis=0)) for one in (points, *solids)]
        kinds[name] = Kind(*whole, solids, feet, toes, holds)
    placed = []
    for record in level["instances"]:
        x, _, z = record["translation"]
        tilt_x, y, tilt_z, w = record["rotation"]
        if tilt_x or tilt_z:
            sys.exit(f"check_map: {record['id']} is tilted; every check here takes it as upright")
        yaw = 2 * math.atan2(y, w)
        turn = np.array([[math.cos(yaw), -math.sin(yaw)], [math.sin(yaw), math.cos(yaw)]])
        placed.append(Placed(record["id"], np.array([x, z]), turn, kinds[record["prototype"]]))
    return placed


def how_held(asset, rows):
    """The one way in which a construction whose feet have these rows holds to the ground."""
    for row in rows:
        if row not in HOLDS:
            sys.exit(f"check_map: {asset} stands on {row!r}: say in HOLDS how that holds to the ground")
    ways = sorted({HOLDS[row] for row in rows})
    if len(ways) != 1:
        sys.exit(f"check_map: {asset} holds to the ground in {len(ways)} ways {ways}; the checks here know one")
    return ways[0]


def round_foot(baked, anchor):
    """The corners of a chunk where it stands on the ground."""
    deep = anchor["centroid"][1]
    return [p for p in baked["chunks"][anchor["chunk"]]["hull"] if math.isclose(p[1], deep, abs_tol=1e-3)]


def missing(folder):
    skies = folder / "skies.ron"
    listed = ron.load(skies) if skies.is_file() else []
    for name in *BY_HAND, *(f"view/sky/{sky}.ron" for sky in listed):
        if not (folder / name).is_file():
            yield f"{name} is not there; author it by hand, or copy another map's and change it"


def gap(first, second):
    """The widest gap between two rectangles along a side of either: never more than their distance."""
    axes = np.array([box[i] - box[0] for box in (first, second) for i in (1, 3)])
    axes /= np.hypot(*axes.T)[:, None]
    one, other = axes @ first.T, axes @ second.T
    return max(np.max(other.min(axis=1) - one.max(axis=1)), np.max(one.min(axis=1) - other.max(axis=1)))


def solids_gap(a, b, rise):
    """The least gap, in plan or in height, between a solid of `a` and one of `b`, whose origin lies `rise`
    higher."""
    return min(
        max(
            gap(a.round(*one), b.round(*other)),
            other[0][1] + rise - one[1][1],
            one[0][1] - other[1][1] - rise,
        )
        for one in a.kind.solids
        for other in b.kind.solids
    )


def too_close(placed, ground):
    boxes = sorted(((thing, thing.corners()) for thing in placed), key=lambda b: b[1][:, 0].min())
    for k, (a, box_a) in enumerate(boxes):
        for b, box_b in boxes[k + 1 :]:
            if box_b[:, 0].min() >= box_a[:, 0].max() + APART_M:
                break
            if gap(box_a, box_b) >= APART_M:
                continue
            if (room := solids_gap(a, b, ground.at(*b.at) - ground.at(*a.at))) < APART_M:
                yield f"{a.id} at {spot(a.at)} and {b.id} at {spot(b.at)} are {room:.3f} m apart, under {APART_M} m"


def depths(thing, points, ground):
    """How deep each of these points of a thing lies in the ground, m."""
    return ground.at(*thing.world(points[:, [0, 2]]).T) - ground.at(*thing.at) - points[:, 1]


def not_deep(placed, ground):
    """What was dug in and has too little soil round it to hold."""
    for thing in placed:
        if thing.kind.holds != "dug":
            continue
        made, deep = -thing.kind.feet[:, 1], depths(thing, thing.kind.feet, ground)
        worst = (deep / made).argmin()
        if deep[worst] < DUG * made[worst]:
            yield (
                f"{thing.id} at {spot(thing.at)}: a foot made to stand {made[worst]:.2f} m deep is "
                f"{deep[worst]:.2f} m in the ground"
            )


def in_the_air(placed, ground):
    """What shows the underside of a foot: the game stands a thing by the ground at its origin."""
    for thing in placed:
        if len(thing.kind.toes) and (deep := depths(thing, thing.kind.toes, ground).min()) < 0:
            yield f"{thing.id} at {spot(thing.at)}: {-deep:.2f} m"


def not_level(placed, ground):
    """The ground under what was laid on a bed."""
    for thing in placed:
        if thing.kind.holds != "laid":
            continue
        sides = zip(thing.kind.low[[0, 2]], thing.kind.high[[0, 2]])
        lines = (np.linspace(a, b, math.ceil((b - a) / 0.25) + 1) for a, b in sides)
        under = thing.world(np.stack(np.meshgrid(*lines), axis=-1).reshape(-1, 2))
        relief = ground.at(*under.T) - ground.at(*thing.at)
        if np.abs(relief).max() > PAD_M:
            yield (
                f"{thing.id} at {spot(thing.at)}: the ground under it runs from "
                f"{relief.min():.3f} to {relief.max():.3f} m about its origin"
            )


def crowded(points, placed):
    for thing in placed:
        box = thing.corners()
        apart = np.maximum(0, np.maximum(box.min(axis=0) - points, points - box.max(axis=0)))
        for point, room in zip(points, np.hypot(*apart.T)):
            if room < CLEAR_M:
                yield f"{spot(point)} is {room:.1f} m from {thing.id}, under {CLEAR_M} m"


def in_a_lane(folder, placed):
    """What stands in the width that `land/farms.py` keeps clear for a tank in a lane between two farms."""
    file = folder / "derived/lanes.ron"
    if not file.is_file():
        yield f"{file.name} is not there; build the folder again with build_map.py"
        return
    for lane in ron.load(file):
        start, end = np.array(lane["from"]), np.array(lane["to"])
        ahead = (end - start) / math.dist(start, end)
        side = lane["clear_m"] / 2 * np.array([-ahead[1], ahead[0]])
        clear = np.array([start - side, start + side, end + side, end - side])
        for thing in placed:
            standing = (solid for solid in thing.kind.solids if solid[0][1] < HANGS_M)
            if min((gap(clear, thing.round(*solid)) for solid in standing), default=math.inf) < 0:
                yield (
                    f"{thing.id} at {spot(thing.at)} stands in the middle {lane['clear_m']} m of the lane from "
                    f"{spot(start)} to {spot(end)}"
                )


def lobby_size():
    return source("net/spawn_placement.rs", "capacity")


def homes(assets):
    """Where `src/net/server.rs` stands a full lobby of bots: in lanes to both sides of their home. It builds
    a bot there whatever stands on the place."""
    x, z = ron.load(assets / "net/bot.ron")["home_xz"][0]
    apart = 2 * WIDEST_M + source("net/server.rs", "LANE_GAP_M")
    lanes = np.arange(lobby_size())
    steps = (lanes + 1) // 2 * np.where(lanes % 2, 1, -1)
    return np.array([(x + step * apart, z) for step in steps])


def lobby_short(spawns, assets):
    """`src/net/spawn_placement.rs`'s choice, from every first point, for a full standing lobby."""
    mode = ron.load(assets / "modes/battle.ron")
    lobby = lobby_size()
    apart = np.hypot(*(spawns[:, None] - spawns[None]).transpose(2, 0, 1))
    for first, nearest in enumerate(apart):
        for standing in range(1, lobby):
            free = np.flatnonzero(nearest >= mode["minimum_distance_m"])
            if not len(free):
                yield (
                    f"from {spot(spawns[first])} first, {standing} of {lobby} tanks stand and no "
                    f"point is {mode['minimum_distance_m']} m clear of them"
                )
                break
            miss = np.abs(nearest[free] - np.float32(mode["target_distance_m"]))
            nearest = np.minimum(nearest, apart[free[miss.argmin()]])


def misdrawn(folder, ground):
    """`src/net/spawn_map.rs`'s reading of the map picture against the ground, with the limit its
    test states."""
    # `ImageBuffer::to_luma8`'s weights.
    picture = np.asarray(Image.open(folder / "derived/map_ui.png")) @ [0.2126, 0.7152, 0.0722]
    samples, follows = (source("net/spawn_map.rs", name) for name in ("SAMPLES", "FOLLOWS"))
    share = (np.arange(samples) + 0.5) / samples
    pixels = (share * len(picture)).astype(int)
    drawn = picture[np.ix_(pixels, pixels)]
    line = (share - 0.5) * 2 * ground.half
    heights = ground.at(line[None, :], line[:, None])
    if np.ptp(drawn) == np.ptp(heights) == 0:
        return  # Level ground, drawn level.
    found = np.corrcoef(drawn.ravel(), heights.ravel())[0, 1]
    # Written so that a level picture of uneven ground, which correlates as NaN, is a fault.
    if not found > follows:
        yield f"map_ui.png follows the ground at {found:.3f}, over {follows} wanted"


def too_deep(folder, assets):
    """The ponds of a drawing that lets water stand deeper than a tank wades."""
    file = folder / "ponds.ron"
    if not file.is_file():
        yield f"{file.name} is not there; build the folder again with build_map.py"
        return
    written = ron.load(file)
    drawing = REPO / "scripts/map" / written["drawing"]
    deepest = tomllib.loads(drawing.read_text())["ponds"]["deepest_m"]
    wade, _ = ron.load(assets / "terrain/ponds.ron")["wade_m"]
    if deepest > wade:
        for pond in written["ponds"]:
            yield (
                f'pond "{pond["name"]}" may be {deepest} m deep, and a tank wades {wade} m; lower'
                f" deepest_m in {drawing.name}"
            )


def duel_pairs():
    near = np.array(source("tank/scenario.rs", "DUEL_SPAWN_XZ"))
    return near, near + np.array(source("tank/scenario.rs", "PROBE_FAR_DUEL_XZ")) - near[0]


def bad_duel(placed, ground):
    for pair in duel_pairs():
        if np.abs(pair).max() > ground.half:
            yield f"{spot(pair[0])} or {spot(pair[1])} is off the map"
            continue
        yield from crowded(pair, placed)
        share = np.linspace(0, 1, 69)
        between = ground.at(*(pair[0] + share[:, None] * (pair[1] - pair[0])).T)
        rise = (between - between[0] - share * (between[-1] - between[0])).max()
        if rise > SIGHT_RISE_M:
            yield f"the ground rises {rise:.2f} m between {spot(pair[0])} and {spot(pair[1])}"


def sloping_duel(ground):
    for place in np.concatenate(duel_pairs()):
        slope = ground.slope_deg(*place)
        if slope > LEVEL_DEG:
            yield f"{spot(place)} slopes {slope:.1f} degrees"


class Strip:
    """The battle scene's layout in its own frame, (lateral, depth): `src/tank/battle.rs`'s
    `layout` and `lines_of_fire`, held to the limits of its test. A place is (x, z, heading)."""

    def __init__(self):
        lane, first = battle("LANE_M"), battle("FIRST_ROW_M")
        depths, offsets = battle("CAMERA_AIM_DEPTHS_M"), battle("CAMERA_AIM_OFFSETS_M")
        lanes, aims = [((0.0, 0.0), (0.0, lane))], [[(o, d) for d in depths for o in offsets]]
        for side, rows, stagger in zip((1, -1), battle("ROWS"), (0.0, -0.5)):
            for row in range(rows):
                depth = first + (row + stagger) * battle("ROW_SPACING_M")
                half = battle("FIRST_HALF_GAP_M") + battle("GAP_OPENING") * (depth - first)
                front = side * (half - lane / 2)
                lanes.append(((side * (half + lane / 2), depth), (front, depth)))
                aims.append([(front * (1 - 2 * f), depth) for f in battle("AIM_FRACTIONS")])
        lanes = np.array(lanes)
        ahead = np.stack([lanes[:, 0] - lanes[:, 1], lanes[:, 1] - lanes[:, 0]], axis=1) / lane
        self.lanes = lanes + battle("OVERRUN_M") * ahead
        hulls = (self.lanes + battle("HULL_HALF_LENGTH_M") * ahead).reshape(-1, 2)
        metres = math.ceil(lane + 2 * battle("OVERRUN_M"))
        self.on_lanes = np.concatenate([np.linspace(*ends, metres + 1) for ends in self.lanes])
        turns = np.radians(battle("AIM_ERROR_DEG")) * np.linspace(-1, 1, 5)
        fire = []
        for ends, targets in zip(self.lanes, aims):
            for start in np.linspace(*ends, 9):
                toward = np.array(targets) - start
                bearing = np.arctan2(toward[:, 1], toward[:, 0])[:, None] + turns
                rays = np.stack([np.cos(bearing), np.sin(bearing)], axis=-1).reshape(-1, 2)
                # Followed until it has passed the farthest end of every lane.
                length = np.maximum((hulls - start) @ rays.T, 0).max(axis=0)
                fire += [(start, start + ray * m) for ray, m in zip(rays, length)]
        self.fire = np.array(fire)
        self.steepest, self.margin = battle("MAX_SLOPE_DEG"), battle("EDGE_MARGIN_M")
        self.rooms = (self.lanes, battle("LANE_CLEAR_M")), (self.fire, battle("FIRE_CLEAR_M"))

    @staticmethod
    def turn(heading):
        """Takes (lateral, depth) to world (x, z), and back: it is its own inverse."""
        sin, cos = math.sin(math.radians(heading)), math.cos(math.radians(heading))
        return np.array([[-cos, sin], [sin, cos]])

    def slope(self, ground, place):
        """The steepest a lane gets, degrees; infinite where one leaves the map's margin."""
        lanes = np.array(place[:2]) + self.on_lanes @ self.turn(place[2])
        if np.abs(lanes).max() > ground.half - self.margin:
            return math.inf
        return float(ground.slope_deg(*lanes.T).max())

    def in_the_way(self, placed, place):
        """The ids of the objects too near a lane or a line of fire."""
        ids = []
        for thing in placed:
            at = (thing.at - np.array(place[:2])) @ self.turn(place[2])
            for segments, room in self.rooms:
                room += thing.reach()
                # An object outside the box round the segments needs no closer look.
                if (at < segments.min(axis=(0, 1)) - room).any():
                    continue
                if (at > segments.max(axis=(0, 1)) + room).any():
                    continue
                start, along = segments[:, 0], segments[:, 1] - segments[:, 0]
                share = ((at - start) * along).sum(axis=1) / (along * along).sum(axis=1)
                nearest = start + np.clip(share, 0, 1)[:, None] * along
                if np.hypot(*(at - nearest).T).min() < room:
                    ids.append(thing.id)
                    break
        return ids

    def best(self, ground, placed):
        """Places level enough, those with the least in the way first, then the most level."""
        centre = np.arange(RASTER_M / 2, 2 * ground.half, RASTER_M) - ground.half
        steep = ground.slope_deg(centre[None, :], centre[:, None])
        anchors = np.arange(-ground.half, ground.half + 1, ANCHOR_STEP_M)
        edge = ground.half - self.margin
        # Each anchor's most level heading. The raster is coarse, so a degree over still counts.
        level = {}
        for heading in range(0, 360, HEADING_STEP_DEG):
            lanes = self.on_lanes[::2] @ self.turn(heading)  # 2 m steps, as the raster
            low, high = lanes.min(axis=0), lanes.max(axis=0)
            xs, zs = (
                anchors[(anchors + low[k] >= -edge) & (anchors + high[k] <= edge)] for k in (0, 1)
            )
            rows = ((lanes[None, :, 1] + zs[:, None] + ground.half) / RASTER_M).astype(int)
            for x in xs.tolist():
                columns = ((lanes[:, 0] + x + ground.half) / RASTER_M).astype(int)
                for z, slope in zip(zs.tolist(), steep[rows, columns].max(axis=1).tolist()):
                    if slope < level.get((x, z), (self.steepest + 1, 0))[0]:
                        level[x, z] = slope, heading
        found = []
        for (x, z), (_, heading) in sorted(level.items(), key=lambda entry: entry[1]):
            if all(math.hypot(x - a, z - b) >= SPREAD_M for _, _, (a, b, _) in found):
                slope = self.slope(ground, (x, z, heading))
                if slope <= self.steepest:
                    ids = self.in_the_way(placed, (x, z, heading))
                    found.append((ids, slope, (x, z, heading)))
        return sorted(found, key=lambda entry: (len(entry[0]), entry[1]))[:NAMED]


def bad_strip(placed, ground):
    strip = Strip()
    today = (*battle("ANCHOR_XZ"), battle("AXIS_HEADING_DEG"))
    ids, slope = strip.in_the_way(placed, today), strip.slope(ground, today)
    if slope <= strip.steepest and not ids:
        return
    best = strip.best(ground, placed)
    text = "the first place, the code's ANCHOR_XZ and AXIS_HEADING_DEG, does not fit; "
    text += "the best others:" if best else "no other is level enough"
    for ids, slope, (x, z, heading) in [(ids, slope, today), *best]:
        lanes = f"lanes to {slope:.1f} degrees of {strip.steepest:g}"
        if slope == math.inf:
            lanes = f"a lane comes within {strip.margin:g} m of the map's edge"
        text += f"\n    ({x:g}, {z:g}) heading {heading:g}: {lanes}, "
        text += f"in the way: {', '.join(ids) or 'nothing'}"
    yield text


def check(folder, assets):
    """Prints every fault and warning of the map; returns how many faults."""
    level = json.loads((folder / "level.json").read_text())
    ground = read_ground(folder, level)
    placed = read_placed(folder, assets, level)
    spawns = np.array(level["spawn_points"], np.float32)
    for rule, found in (("not level", not_level(placed, ground)), ("duel", sloping_duel(ground))):
        for text in found:
            print(f"warning  {rule}: {text}")
    faults = 0
    for rule, found in (
        ("folder", missing(folder)),
        ("too close", too_close(placed, ground)),
        ("foot in the air", in_the_air(placed, ground)),
        ("not deep enough", not_deep(placed, ground)),
        ("start point", crowded(spawns, placed)),
        ("start points", lobby_short(spawns, assets)),
        ("bot's home", crowded(homes(assets), placed)),
        ("lane", in_a_lane(folder, placed)),
        ("map picture", misdrawn(folder, ground)),
        ("pond", too_deep(folder, assets)),
        ("duel", bad_duel(placed, ground)),
        ("battle strip", bad_strip(placed, ground)),
    ):
        for text in found:
            print(f"FAULT    {rule}: {text}")
            faults += 1
    print(f"{faults} faults")
    return faults


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    return 1 if check(*map(Path, sys.argv[1:])) else 0


if __name__ == "__main__":
    sys.exit(main())
