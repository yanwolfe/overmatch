"""seams.py — where dirt gathers on a tank in lines, and where rain drips down its walls, for each year.

    blender -b --factory-startup --python scripts/tank/seams.py -- \
        --glb <view.glb> --stances <stances.json> --out <dir>

NOT AN ENTRY POINT ANYONE RUNS. `scripts/tank/build.py` drives it inside Blender, for the search tree
that comes with it, and reads the `<year>.seams.bin` it leaves; laying out and comparing the files
needs no Blender.

    A SEAM is a line that holds dirt: an inward corner of a piece, the line where two pieces run into
    each other, and the rim of a piece that all but touches another. One that no place outside the tank
    can see is left out.
    A DRIP is what rain washes off a fitting and down the wall it stands on, from the fitting's foot.

What turns with a wheel has neither. The hull and the turret are asked apart, for one turns over the
other, and each has its own in its own frame, all its parts at rest: a part that moves carries the seams
of the place it rests in.

`<id>.<year>.seams.bin`, little-endian, each section filled up to 16 bytes:

    head      `HEAD`
    boxes     the hull's and the turret's, `BOX`
    drips     `DRIP`
    table     u16 for each brick's place, x first, then y, then z, the hull's before the turret's: 0 where
              no seam is near, else one more than the brick's number
    bricks    8 x 8 x 8 u8 each, x first: how far the middle of each cell is from the nearest seam, 255 at
              `REACH_M`. Its last cells are the first ones of the brick beside it.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import sys
import traceback

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import glb_ktx2  # noqa: E402  — the path above is what makes these importable
import openness  # noqa: E402
import plates  # noqa: E402
import report  # noqa: E402
import trio  # noqa: E402

# Taste: what reads as a seam and as a drip, on both shipped tanks.

#: How far a surface bends at a corner or a rim, and two pieces at least that run into each other: at less
#: they are one face, modelled twice.
CORNER_DEG, CROSS_DEG = 25.0, 10.0
#: How near a rim is to the piece it all but touches, m, clear of the whole millimetres of a drawing.
TOUCH_M = 0.0052
#: A piece this broad has walls for rain to run down, m, and they lean from the level by this much. This limit
#: and the next two are clear of a drawing's round numbers as well.
BROAD_M, STEEP_DEG = 0.303, 32.3
#: The least length of a fitting that drips, and the most of its breadth, m.
LEAST_M, MOST_M = 0.0117, 0.903
#: The least and the most half its foot measures along the wall, m.
NARROW_M, WIDE_M = 0.0041, 0.803
#: What of a fitting is its foot, from below: this share of its height, or so much, m.
FOOT, FOOT_M = 0.12, 0.004
#: How far off a wall a fitting stands on it, m: this, and so much more for its least breadth, to a limit.
STANDS_M, STANDS_MORE, STANDS_MOST_M = 0.02, 0.6, 0.05
#: How many drips one wall has at most, those of its largest fittings.
DRIPS = 24
#: How long the shortest drip is and how much longer the longest, m; most are short. A broad fitting has more
#: to give: this share of it for none at all, and so much more a metre, up to the whole.
SHORT_M, LONGER_M = 0.07, 0.30
GIVES, GIVES_MORE, GIVES_MOST = 0.7, 4.8, 1.3
#: Which share of the fittings leave none, and which of the drips are pale and not dark.
NONE, PALE = 0.25, 0.5

# Resolutions: how finely a seam's distance is kept, and how far. A line two cells wide is drawn true.

CELL_M = 0.015
REACH_M = 2 * CELL_M
#: Cells of a brick, the last of which it shares with the next.
ACROSS = 8
#: The longest stretch of a rim or of a seam that is asked as one, m, clear of whole millimetres.
STRETCH_M = 0.0403
#: How far off a seam it is looked for from outside, m, clear of whole millimetres, how many ways, and how far
#: away outside is.
OFF_M, WAYS, AWAY_M = 0.0063, 40, 12.0
#: What lies as near to a rim or a fitting as this is as near as the nearest, m, and how far a face goes through
#: another at least, and along it. All three are clear of a drawing's round numbers.
ALIKE_M, THROUGH_M, LEAST_LINE_M = 0.00037, 0.00013, 0.00057

PARTS = ("hull", "turret")
HEAD = np.dtype([("bricks", "<u4"), ("drips", "<u4"), ("cell", "<f4"), ("reach", "<f4")])
#: Its low corner in the frame of its part, m, and how many bricks it has along each axis.
BOX = np.dtype([("low", "<f4", 3), ("spare", "<u4"), ("bricks", "<u4", 3), ("spare_too", "<u4")])
#: `at`, where it starts on the wall, and the way the wall `faces`, one long, both in the frame of `part`, a
#: place in `PARTS`; half as wide as `half`, and how `long` it is before it has thinned to a third, m.
DRIP = np.dtype([("at", "<f4", 3), ("half", "<f4"), ("faces", "<f4", 3), ("long", "<f4"),
                 ("part", "<u4"), ("pale", "<u4"), ("spare", "<u4", 2)])


# ── the surface ──────────────────────────────────────────────────────────────────────────────────

class Surface:
    """All that is drawn of a tank and turns with no wheel, in the model's own frame: for each triangle its
    `corners`, its `part`, a place in `PARTS`, `of` which of the primitives `names` it is, and its `piece`,
    what hangs together by its corners within one primitive. The turret stands at `turret`."""

    def __init__(self, view_blob, stance):
        js, _ = glb_ktx2.parse_glb(view_blob, "<view>")
        own = trio.triangles(view_blob, None)
        self.names, corners, welded, part, of = [], [], [], [], []
        without = {*stance["undrawn"], *stance["wheels"]}
        for name, place, rides, node in openness.stood(js, stance["turret"], without):
            if name == stance["turret"]:
                self.turret = place[:, 3]
            for nth in range(len(js["meshes"][node["mesh"]]["primitives"]) if "mesh" in node else 0):
                mesh = js["meshes"][node["mesh"]].get("name") or node["mesh"]
                points = np.frombuffer(own[mesh, nth], np.float32).reshape(-1, 3).astype(np.float64)
                corners.append(openness.placed(place, points).reshape(-1, 3, 3))
                # In the mesh's own frame, which no sum has touched.
                welded.append(np.round(points / plates.WELD_M).astype(np.int64))
                part.append(np.full(len(points) // 3, PARTS.index(rides)))
                of.append(np.full(len(points) // 3, len(self.names)))
                self.names.append(f"{name}#{nth}")
        corners, part, of = map(np.concatenate, (corners, part, of))
        grid = np.column_stack([np.repeat(of, 3), np.concatenate(welded)])
        faces = np.unique(grid, axis=0, return_inverse=True)[1].reshape(-1, 3)
        normals, area = plates.facing(corners)
        kept = area > 0
        self.corners, self.normals, self.part, self.of = (
            rows[kept] for rows in (corners, normals, part, of))
        self.faces = faces[kept]
        count = self.faces.max() + 1
        least = plates.joined(count, self.faces.reshape(-1), np.repeat(self.faces[:, 0], 3))
        _, self.piece = np.unique(least[self.faces[:, 0]], return_inverse=True)

    def boxes(self):
        """The lowest and the highest corner of each piece."""
        count = self.piece.max() + 1
        low, high = np.full((count, 3), np.inf), np.full((count, 3), -np.inf)
        np.minimum.at(low, self.piece, self.corners.min(1))
        np.maximum.at(high, self.piece, self.corners.max(1))
        return low, high


def tree(corners):
    """Blender's search tree over the triangles `corners`."""
    from mathutils.bvhtree import BVHTree

    count = 3 * len(corners)
    return BVHTree.FromPolygons(corners.reshape(-1, 3).tolist(),
                                np.arange(count).reshape(-1, 3).tolist(), all_triangles=True)


# ── the seams ────────────────────────────────────────────────────────────────────────────────────

#: A segment, both its `ends`, the way `out` of the corner it lies in, and a triangle it is a line `of`.
LINE = np.dtype([("ends", "f8", (2, 3)), ("out", "f8", 3), ("of", "i8")])


def lines(ends, out, of):
    made = np.zeros(len(of), LINE)
    made["ends"], made["out"], made["of"] = ends, out, of
    return made


def bends(surface):
    """`(the inward corners, the rims)` of every piece, `of` a triangle at each."""
    one, other, sides = plates.neighbours(surface.faces)
    normals, corners = surface.normals, surface.corners
    sharp = (normals[one] * normals[other]).sum(1) < np.cos(np.radians(CORNER_DEG))
    one, other, sides = one[sharp], other[sharp], sides[sharp]
    place = np.zeros((surface.faces.max() + 1, 3))
    place[surface.faces.reshape(-1)] = corners.reshape(-1, 3)
    ends = place[sides]
    inward = ((corners[other].mean(1) - ends[:, 0]) * normals[one]).sum(1) > 1e-6
    found = lines(ends, normals[one] + normals[other], one)
    return found[inward], found[~inward]


def crossings(surface, mine, search):
    """The lines where two pieces of the triangles `mine` run into each other. One that only stands on another
    has a rim there, which `close_rims` finds: whether two faces in one plane cross hangs on a last bit."""
    one, other = np.array(search.overlap(search), int).reshape(-1, 2).T
    one, other = mine[one[one < other]], mine[other[one < other]]
    apart = surface.piece[one] != surface.piece[other]
    one, other = one[apart], other[apart]
    normals = surface.normals
    along = np.cross(normals[one], normals[other])
    sine = np.linalg.norm(along, axis=1)
    steep = sine > np.sin(np.radians(CROSS_DEG))
    one, other, along = one[steep], other[steep], along[steep] / sine[steep][:, None]

    def cut(which, by):
        """Where triangle `which` meets the plane of `by`, along the line: from, to and a place on it; and
        whether it goes through."""
        corners = surface.corners[which]
        height = ((corners - surface.corners[by][:, :1]) * normals[by][:, None]).sum(2)
        least, most = np.full(len(which), np.inf), np.full(len(which), -np.inf)
        place = np.zeros((len(which), 3))
        for a, b in ((0, 1), (1, 2), (2, 0)):
            meets = (height[:, a] > 0) != (height[:, b] > 0)
            share = height[:, a] / np.where(meets, height[:, a] - height[:, b], 1.0)
            at = corners[:, a] + share[:, None] * (corners[:, b] - corners[:, a])
            reach = (at * along).sum(1)
            least = np.where(meets, np.minimum(least, reach), least)
            most = np.where(meets, np.maximum(most, reach), most)
            place = np.where(meets[:, None], at, place)
        return least, most, place, np.minimum(height.max(1), -height.min(1)) > THROUGH_M

    (low, high, place, one_through), (least, most, _, other_through) = cut(one, other), cut(other, one)
    low, high = np.maximum(low, least), np.minimum(high, most)
    kept = (high - low > LEAST_LINE_M) & one_through & other_through
    one, other, along, place = one[kept], other[kept], along[kept], place[kept]
    foot = place - (place * along).sum(1)[:, None] * along
    ends = np.stack([foot + reach[kept][:, None] * along for reach in (low, high)], 1)
    return lines(ends, normals[one] + normals[other], one)


def stretches(ends):
    """`(the segments ends in stretches of no more than STRETCH_M, which each is of)`."""
    along = ends[:, 1] - ends[:, 0]
    count = np.maximum(np.ceil(np.linalg.norm(along, axis=1) / STRETCH_M), 1).astype(int)
    of = np.repeat(np.arange(len(count)), count)
    nth = np.arange(len(of)) - np.repeat(np.cumsum(count) - count, count)
    share = (nth[:, None] + [0, 1]) / count[of][:, None]
    return ends[of, :1] + share[..., None] * along[of][:, None], of


def close_rims(surface, rims, mine, search):
    """The stretches of `rims` that all but touch another piece of the triangles `mine`."""
    ends, of = stretches(rims["ends"])
    rims = lines(ends, rims["out"][of], rims["of"][of])
    kept = np.zeros(len(rims), bool)
    for nth, (middle, own) in enumerate(zip(ends.mean(1).tolist(), rims["of"])):
        near = [(gap, mine[at]) for _, _, at, gap in search.find_nearest_range(middle, TOUCH_M)
                if surface.piece[mine[at]] != surface.piece[own]]
        if near:
            kept[nth] = True
            nearest = [at for gap, at in near if gap < min(near)[0] + ALIKE_M]
            # Twice, for one of the rim's own two faces looks into them: out is the way between the rest.
            rims["out"][nth] += 2 * surface.normals[nearest].mean(0)
    return rims[kept]


def seen(found, search):
    """Which of the lines `found` some place outside the tank sees, `search` holding all that is drawn."""
    nth = np.arange(WAYS)
    up = 1 - 2 * (nth + 0.5) / WAYS
    flat, turn = np.sqrt(1 - up * up), nth * 2.39996
    ways = np.column_stack([flat * np.cos(turn), up, flat * np.sin(turn)])
    clear = np.linalg.norm(found["out"], axis=1)
    out = found["out"] / np.maximum(clear, 0.05)[:, None]
    off = found["ends"].mean(1) + OFF_M * out
    # One whose faces look into each other opens nowhere.
    open_to = (out @ ways.T > 0.1) & (clear > 0.05)[:, None]
    ways = ways.tolist()
    return np.array([any(search.ray_cast(place, ways[way], AWAY_M)[0] is None
                         for way in np.flatnonzero(sides)) for place, sides in zip(off.tolist(), open_to)], bool)


def seams(surface, searches):
    """The seams of `surface`, `[n, 2 ends, xyz]`, and the part each is on; `searches` its two parts'."""
    corners, rims = bends(surface)
    found = [corners]
    for part, (mine, search) in enumerate(searches):
        found.append(crossings(surface, mine, search))
        found.append(close_rims(surface, rims[surface.part[rims["of"]] == part], mine, search))
    found = np.concatenate(found)
    found = found[seen(found, tree(surface.corners))]
    return found["ends"], surface.part[found["of"]]


# ── the drips ────────────────────────────────────────────────────────────────────────────────────

def chance(name):
    """A number from 0 to 1 that is `name`'s own on every machine, and tells nothing of the next name's."""
    return int.from_bytes(hashlib.sha256(name.encode()).digest()[:4], "little") / 2**32


def drips(surface):
    """The drips of `surface`, `DRIP`, in the model's frame."""
    low, high = surface.boxes()
    size = high - low
    breadth = np.sort(size, axis=1)
    broad = breadth[:, 1] > BROAD_M
    walls = np.flatnonzero(broad[surface.piece]
                           & (np.abs(surface.normals[:, 1]) < np.cos(np.radians(STEEP_DEG))))
    first = np.unique(surface.piece, return_index=True)[1]
    of, part_of = surface.of[first], surface.part[first]
    order = np.argsort(surface.piece, kind="stable")
    cuts = np.searchsorted(surface.piece[order], np.arange(len(size) + 1))
    fits = (breadth[:, 2] > LEAST_M) & (breadth[:, 1] < MOST_M)
    found = {}
    for part in range(len(PARTS)):
        mine = walls[surface.part[walls] == part]
        search = tree(surface.corners[mine])
        for piece in np.flatnonzero(fits & (part_of == part)):
            # The pieces of one primitive are numbered in a row.
            name = f"{surface.names[of[piece]]}:{piece - np.searchsorted(of, of[piece])}"
            luck = chance(name)
            if luck < NONE:
                continue
            corners = surface.corners[order[cuts[piece]:cuts[piece + 1]]].reshape(-1, 3)
            foot = corners[corners[:, 1] < low[piece, 1] + max(FOOT_M, FOOT * size[piece, 1])]
            middle = (foot.min(0) + foot.max(0)) / 2
            middle[1] = low[piece, 1]
            reach = STANDS_M + min(STANDS_MOST_M, STANDS_MORE * breadth[piece, 0])
            near = [(gap, mine[at]) for _, _, at, gap in search.find_nearest_range(middle.tolist(), reach)
                    if surface.piece[mine[at]] != piece]
            if not near:
                continue
            wall = min(at for gap, at in near if gap < min(near)[0] + ALIKE_M)
            normal = surface.normals[wall]
            down = np.array([0.0, -1.0, 0.0]) + normal[1] * normal
            down /= np.linalg.norm(down)
            half = np.ptp(foot @ np.cross(normal, down)) / 2
            if not NARROW_M < half < WIDE_M:
                continue
            at = middle - ((middle - surface.corners[wall, 0]) @ normal) * normal
            luck = (luck - NONE) / (1 - NONE)
            long = (SHORT_M + LONGER_M * luck * luck) * min(GIVES + GIVES_MORE * half, GIVES_MOST)
            pale = chance(name + ":pale") < PALE
            found.setdefault(surface.of[wall], []).append(
                (-round(breadth[piece, 2], 4), piece, (at, half, normal, long, part, pale, 0)))
    kept = [drip for _, on in sorted(found.items())
            for _, _, drip in sorted(on, key=lambda row: row[:2])[:DRIPS]]
    return np.array(kept, DRIP)


# ── the file ─────────────────────────────────────────────────────────────────────────────────────

def nearest(places, ends):
    """How far each of `places` lies from its own segment of `ends`."""
    start, along = ends[:, 0], ends[:, 1] - ends[:, 0]
    share = ((places - start) * along).sum(1) / np.maximum((along * along).sum(1), 1e-18)
    return np.linalg.norm(places - start - np.clip(share, 0, 1)[:, None] * along, axis=1)


def field(ends, low, cells):
    """How far the middle of each of `cells` a side from `low` lies from the nearest of the segments `ends`,
    no farther than `REACH_M`: `[z, y, x]`."""
    apart = np.full(int(np.prod(cells)), REACH_M)
    ends, _ = stretches(ends)
    first = np.floor((ends.min(1) - REACH_M - low) / CELL_M).astype(int)
    span = (np.floor((ends.max(1) + REACH_M - low) / CELL_M).astype(int) - first).max(0, initial=-1) + 1
    for step in np.ndindex(*span):
        cell = first + step
        held = ((cell >= 0) & (cell < cells)).all(1)
        far = nearest(low + cell[held] * CELL_M, ends[held])
        np.minimum.at(apart, cell[held] @ [1, cells[0], cells[0] * cells[1]], far)
    return apart.reshape(cells[::-1])


def table(ends, part, dripping, corners, turret):
    """The bytes of a file: the seams `ends`, each on its `part`, and the drips `dripping`, in boxes round
    `corners`, two lists of triangles. All are in the model's frame, in which the turret stands at `turret`."""
    boxes, tables, bricks = np.zeros(len(PARTS), BOX), [], []
    dripping = dripping.copy()
    for nth, own in enumerate(corners):
        # In whole millimetres, as another machine's last bits may differ, and clear of a drawing's own.
        lowest = np.floor((own.reshape(-1, 3).min(0) - REACH_M) * 1000 - 0.3) / 1000
        size = own.reshape(-1, 3).max(0) + REACH_M - lowest + 0.0005
        many = np.ceil(size / CELL_M / (ACROSS - 1)).astype(int)
        apart = field(ends[part == nth], lowest, many * (ACROSS - 1) + 1)
        kept = np.zeros(many[::-1], np.uint16)
        for at in np.ndindex(*kept.shape):
            z, y, x = (slice((ACROSS - 1) * along, (ACROSS - 1) * along + ACROSS) for along in at)
            brick = np.rint(apart[z, y, x] / REACH_M * 255).astype(np.uint8)
            if brick.min() < 250:
                bricks.append(brick)
                kept[at] = len(bricks)
        origin = turret if PARTS[nth] == "turret" else np.zeros(3)
        boxes[nth] = (lowest - origin, 0, many, 0)
        dripping["at"][dripping["part"] == nth] -= origin
        tables.append(kept.reshape(-1))
    if len(bricks) >= 1 << 16:
        raise trio.TrioError(f"its seams fill {len(bricks)} bricks and a table counts to {(1 << 16) - 1}")
    head = np.array([(len(bricks), len(dripping), CELL_M, REACH_M)], HEAD)
    return b"".join(map(trio.filled, (head, boxes, dripping, np.concatenate(tables).astype("<u2"),
                                      np.array(bricks, np.uint8))))


def read(blob):
    """`(head, boxes, drips, [the hull's table, the turret's], bricks)` of a file's bytes."""
    head = np.frombuffer(blob, HEAD, 1)[0]
    boxes = np.frombuffer(blob, BOX, len(PARTS), HEAD.itemsize)
    places = [int(np.prod(box["bricks"])) for box in boxes]
    sections, at = [], HEAD.itemsize + boxes.nbytes
    for count, kind in ((head["drips"], DRIP), (sum(places), "<u2"), (int(head["bricks"]) * ACROSS**3, "u1")):
        section = np.frombuffer(blob, kind, count, at)
        sections.append(section)
        at += section.nbytes + -section.nbytes % 16
    if at != len(blob):
        raise ValueError(f"it holds {len(blob)} bytes and its counts say {at}")
    dripping, tables, cells = sections
    tables = [own.reshape(box["bricks"][::-1])
              for own, box in zip(np.split(tables, places[:1]), boxes)]
    return head, boxes, dripping, tables, cells.reshape(-1, ACROSS, ACROSS, ACROSS)


def difference(tracked, made):
    """What tells the file `tracked` from one `made` now by more than another machine's last bits; `None` if
    nothing does."""
    try:
        (head, boxes, dripping, tables, bricks) = read(tracked)
        (head_now, now, drip_now, table_now, brick_now) = read(made)
    except ValueError as error:
        return str(error)
    if (boxes["bricks"] != now["bricks"]).any() or np.abs(boxes["low"] - now["low"]).max() > 1e-4 or any(
            head[name] != head_now[name] for name in ("cell", "reach")):
        return "its boxes are not the ones the model fills now"
    away = np.full((1, ACROSS, ACROSS, ACROSS), 255, np.uint8)
    for name, was, new in zip(PARTS, tables, table_now):
        either = (was > 0) | (new > 0)
        here, there = (np.concatenate([away, kept])[own[either]].astype(int)
                       for kept, own in ((bricks, was), (brick_now, new)))
        near = np.minimum(here, there) < 250
        off = (np.abs(here - there) > 0.05 * 255) & near
        if off.sum() > 0.002 * near.sum():
            return f"{off.sum() / near.sum():.2%} of the places near a seam of the {name} lie elsewhere now"
    lost = [sum(1 for drip in some if not alike(drip, others).any())
            for some, others in ((dripping, drip_now), (drip_now, dripping))]
    if max(lost) > 0.01 * len(drip_now):
        return f"{lost[0]} of its {len(dripping)} drips are gone and {lost[1]} are new"
    return None


def alike(drip, others):
    """Which of the drips `others` is `drip`, but for a machine's last bits."""
    return np.all([np.abs(others[name].astype(float) - drip[name]).reshape(len(others), -1).max(1) < 0.002
                   for name in ("at", "half", "faces", "long", "part", "pale")], axis=0)


def bake(view_blob, stance):
    """The bytes of one year's file. Runs inside Blender."""
    surface = Surface(view_blob, stance)
    mine = [np.flatnonzero(surface.part == part) for part in range(len(PARTS))]
    searches = [(own, tree(surface.corners[own])) for own in mine]
    ends, part = seams(surface, searches)
    dripping = drips(surface)
    for nth, name in enumerate(PARTS):
        long = np.linalg.norm(np.diff(ends[part == nth], axis=1), axis=2).sum()
        print(f"  {name}: {len(mine[nth])} triangles, {long:.0f} m of seams, "
              f"{(dripping['part'] == nth).sum()} drips", flush=True)
    return table(ends, part, dripping, [surface.corners[own] for own in mine], surface.turret)


def main(argv):
    parser = argparse.ArgumentParser(prog="seams.py", allow_abbrev=False)
    parser.add_argument("--glb", required=True, help="the view artifact")
    parser.add_argument("--stances", required=True, help="how each year stands: `asset_verify --stance`")
    parser.add_argument("--out", required=True, help="where a file for each year lands")
    arguments = parser.parse_args(argv)
    with open(arguments.glb, "rb") as handle:
        view_blob = handle.read()
    with open(arguments.stances, encoding="utf-8") as handle:
        years = json.load(handle)
    os.makedirs(arguments.out, exist_ok=True)
    for year, stance in years.items():
        print(f"seams of {year}:", flush=True)
        with open(os.path.join(arguments.out, year + trio.YEAR_SUFFIXES["seams"]), "wb") as handle:
            handle.write(bake(view_blob, stance))


if __name__ == "__main__":
    try:
        main(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    except BaseException:
        traceback.print_exc()
        report.refusal_text(traceback.format_exc())
        sys.stdout.flush()
        sys.stderr.flush()
        os._exit(1)
    sys.stdout.flush()
    os._exit(0)
