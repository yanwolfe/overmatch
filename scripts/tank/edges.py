"""edges.py — which sharp edges lie near each triangle of a tank and which plate it belongs to.

Paint rubs off where a surface breaks outward. The shader knows which triangle it draws, so what it
needs is a short list for each: the edges that are the nearest one somewhere on that triangle. It
measures the distances itself (`assets/shaders/tank_edges.wesl`), and no corner of the model carries
anything for it. A part's edges are its own mesh's alone, for a part may turn or be thrown. A plate may
run over several (`plates.py`).

`<id>.edges.bin`, little-endian, each section filled up to 16 bytes:

    counts    5 u32: records, plates, rows, entries, edges
    records   one a primitive, every mesh in the file's order, the far shapes too: 3 f32 a corner of the
              box its mesh's edges lie in, f32 the metres of one step, u32 its first row, its rows, its
              mesh's first edge and that one's edges
    plates    16 bytes: 4 f32, `plates.PLATE`
    rows      one a triangle, 2 u32: its first entry | how many << 24, and its plate
    entries   u16, an edge counted from the mesh's first; no list of eight or fewer crosses 16 bytes
    edges     16 bytes: 6 u16, its two ends in steps from the box's corner, and f32, one over the square
              of its length in metres

Which of two equally good edges a list takes, and on which side of a limit a face lies that is right on
it, may differ between machines in the last bit of a sum, so a table is held to what it must give
(`faults`), never to another table's bytes.
"""

from __future__ import annotations

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import glb_ktx2  # noqa: E402  — the path above is what makes these importable
import plates  # noqa: E402
import trio  # noqa: E402

#: An edge is sharp where the surface turns outward by this much or more. Taste: a rolled plate's
#: rounding is no edge, a bevel's two are. Clear of 30, by which a rod of twelve sides and a bevel of two
#: steps turn: there the last bit of a corner would choose among like edges.
SHARP_DEG = 28.0

# Resolutions: how far and how exactly a list answers.

#: How far from an edge a list still answers, m: past the widest wear a tank is drawn with.
REACH_M = 0.025
#: How far off the true distance a list may be at a place it was asked, m: under a pixel from 1 m.
TOLERANCE_M = 0.0007
#: Places asked beside each edge: one each `ALONG_M` of it, so far off it to both sides.
ALONG_M = 0.008
ASIDE_M = (0.0, 0.004, 0.012)
#: Places asked evenly over a triangle: one each square of this edge, within these counts.
APART_M, FEWEST, MOST = 0.006, 14, 400
#: The most a row's count can say, and one past the last entry a row can begin at.
LONGEST, ENTRIES = 255, 1 << 24
#: Entries that share 16 bytes.
ABREAST = 8
#: Edge of the cells places are asked by, so that each meets only the edges round it, m.
CELL_M = 0.1
#: Positions this close are one corner, m.
WELD_M = 1e-5


def sharp_edges(corners):
    """The segments `[n, 2 ends, xyz]` where the surface `corners` (`[n, 3, xyz]`) breaks outward."""
    of_grid, point = np.unique(np.round(corners.reshape(-1, 3) / WELD_M).astype(np.int64), axis=0,
                               return_inverse=True)
    points, faces = of_grid * WELD_M, point.reshape(-1, 3)
    normals, _ = plates.facing(corners)
    middles = corners.mean(1)
    one, other, sides = plates.neighbours(faces)
    turned = (normals[one] * normals[other]).sum(1) < np.cos(np.radians(SHARP_DEG))
    outward = ((middles[other] - middles[one]) * normals[one]).sum(1) < 0
    kept = np.unique(sides[turned & outward], axis=0)
    return points[kept].reshape(-1, 2, 3)


def distances(places, edges):
    """How far each of `places` lies from each of `edges`: `[places, edges]`."""
    start, along = edges[:, 0], edges[:, 1] - edges[:, 0]
    square = np.maximum((along * along).sum(1), 1e-18)
    off = places[:, None] - start
    share = np.clip((off * along).sum(2) / square, 0.0, 1.0)
    return np.sqrt(((off - share[..., None] * along) ** 2).sum(2))


def spread(triangle, count):
    """`count` places evenly over `triangle`, its corners and the middles of its sides."""
    nth = np.arange(1, count + 1)
    # The two numbers that fill a square most evenly, one place after another (Roberts, 2018).
    square = np.stack([nth * 0.7548776662466927 % 1.0, nth * 0.5698402909980532 % 1.0], axis=1)
    over = square.sum(1) > 1.0
    square[over] = 1.0 - square[over]
    shares = np.concatenate([np.column_stack([1.0 - square.sum(1), square]), np.eye(3),
                             (1.0 - np.eye(3)) / 2.0])
    return shares @ triangle


def beside(triangle, edges, shift=0.0):
    """Places of `triangle` beside each of `edges`, every one `shift` of a step further along and off."""
    first, one, two = triangle[0], triangle[1] - triangle[0], triangle[2] - triangle[0]
    normal = np.cross(one, two)
    square = normal @ normal
    along = edges[:, 1] - edges[:, 0]
    steps = (np.linalg.norm(along, axis=1) / ALONG_M).astype(int) + 1
    of = np.repeat(np.arange(len(edges)), steps + 1)
    nth = np.arange(len(of)) - np.repeat(np.cumsum(steps + 1) - steps - 1, steps + 1)
    on = edges[of, 0] + np.minimum((nth + shift) / steps[of], 1.0)[:, None] * along[of]
    aside = np.cross(normal, along)
    aside /= np.maximum(np.linalg.norm(aside, axis=1), 1e-12)[:, None]
    off = np.array(sorted({side * far for far in ASIDE_M for side in (-1.0, 1.0)}))
    off = off + shift * 0.5 * ASIDE_M[1]
    places = (on[:, None] + off[None, :, None] * aside[of][:, None]).reshape(-1, 3) - first
    share_one = np.cross(places, two) @ normal / square
    share_two = np.cross(one, places) @ normal / square
    inside = (share_one >= 0.0) & (share_two >= 0.0) & (share_one + share_two <= 1.0)
    return first + share_one[inside, None] * one + share_two[inside, None] * two


def asked(places, edges):
    """`[(which edges, [places, edges] distances)]`, cell by cell, of the places within reach of one."""
    cells, cell = np.unique(np.floor(places / CELL_M).astype(np.int64), axis=0, return_inverse=True)
    order = np.argsort(cell.reshape(-1), kind="stable")
    cuts = np.searchsorted(cell.reshape(-1)[order], np.arange(len(cells) + 1))
    low, high = edges.min(1) - REACH_M, edges.max(1) + REACH_M
    pieces = []
    for start, end in zip(cuts, cuts[1:]):
        here = places[order[start:end]]
        near = np.flatnonzero(((high >= here.min(0)) & (low <= here.max(0))).all(1))
        # So many at a time, for the largest plate's places and edges would fill the memory.
        for at in range(0, len(here) if len(near) else 0, 2000):
            found = distances(here[at:at + 2000], edges[near])
            within = found.min(1) < REACH_M
            if within.any():
                pieces.append((near, found[within]))
    return pieces


def shortest(pieces, count):
    """The fewest of `count` edges that give every place of `pieces` its distance to `TOLERANCE_M`: the one
    that helps all places most among those that serve the worst served, again and again."""
    true = [found.min(1) for _, found in pieces]
    given = [np.full(len(d), REACH_M + 0.01) for d in true]
    columns = []
    for near, _ in pieces:
        column = np.full(count, -1)
        column[near] = np.arange(len(near))
        columns.append(column)
    chosen = []
    while pieces:
        short = [(g - t).max() for g, t in zip(given, true)]
        worst = int(np.argmax(short))
        if short[worst] <= TOLERANCE_M:
            break
        near, found = pieces[worst]
        place = int((given[worst] - true[worst]).argmax())
        serve = near[found[place] <= true[worst][place] + TOLERANCE_M]
        gain = np.zeros(len(serve))
        for (_, found), g, column in zip(pieces, given, columns):
            here = column[serve]
            seen = here >= 0
            if seen.any():
                gain[seen] += np.maximum(g[:, None] - found[:, here[seen]], 0.0).sum(0)
        best = serve[gain.argmax()]
        chosen.append(best)
        for nth, ((_, found), column) in enumerate(zip(pieces, columns)):
            if column[best] >= 0:
                given[nth] = np.minimum(given[nth], found[:, column[best]])
    return sorted(chosen)


def within_reach(triangle, edges, low, high):
    """Which of `edges`, whose boxes are `low` to `high`, may lie within reach of `triangle`."""
    near = np.flatnonzero(((high >= triangle.min(0) - REACH_M)
                           & (low <= triangle.max(0) + REACH_M)).all(1))
    normal = np.cross(triangle[1] - triangle[0], triangle[2] - triangle[0])
    height = (edges[near] - triangle[0]) @ (normal / np.linalg.norm(normal))
    return near[(height.min(1) <= REACH_M) & (height.max(1) >= -REACH_M)]


def listed(corners, edges):
    """Each triangle of `corners` with the list of `edges` it needs."""
    low, high = edges.min(1), edges.max(1)
    _, area = plates.facing(corners)
    lists = []
    for triangle, size in zip(corners, area):
        near = within_reach(triangle, edges, low, high) if size > 1e-10 else []
        if not len(near):
            lists.append([])
            continue
        count = int(np.clip(size / APART_M**2, FEWEST, MOST))
        places = np.concatenate([spread(triangle, count), beside(triangle, edges[near])])
        lists.append([int(near[nth]) for nth in shortest(asked(places, edges[near]), len(near))])
    return lists


RECORD = np.dtype([("low", "<f4", 3), ("step", "<f4"), ("row", "<u4"), ("rows", "<u4"),
                   ("edge", "<u4"), ("edges", "<u4")])
ROW = np.dtype([("list", "<u4"), ("plate", "<u4")])
EDGE = np.dtype([("ends", "<u2", (2, 3)), ("over", "<f4")])


def _meshes(view_blob):
    """`(its name, [each primitive's corners])` of every mesh, in the file's order."""
    js, binary = glb_ktx2.parse_glb(view_blob, "<view>")
    of = trio.triangles(view_blob, len(js["meshes"]))
    for index, mesh in enumerate(js["meshes"]):
        name = mesh.get("name") or index
        yield name, [np.frombuffer(of[name, nth], np.float32).reshape(-1, 3, 3).astype(np.float64)
                     for nth in range(len(mesh["primitives"]))]


def _packed(edges):
    """`edges` in steps of the box they lie in: its corner, the step and the edges as `EDGE`."""
    low = edges.reshape(-1, 3).min(0).astype(np.float32)
    step = np.float32((edges.reshape(-1, 3).max(0) - low).max() / 65534.0)
    out = np.zeros(len(edges), EDGE)
    out["ends"] = np.rint((edges - low) / step)
    along = (out["ends"][:, 1].astype(np.float64) - out["ends"][:, 0]) * step
    out["over"] = 1.0 / np.maximum((along * along).sum(1), 1e-12)
    return low, step, out


def _filled(section):
    blob = section.tobytes()
    return blob + bytes(-len(blob) % 16)


def table(view_blob):
    """The bytes of the edge table of this view artifact."""
    records, rows, entries, ends = [], [], [], []
    tones, plate_of = plates.cut(view_blob)
    for name, primitives in _meshes(view_blob):
        edges = sharp_edges(np.concatenate(primitives))
        if len(edges) > 1 << 16:
            raise trio.TrioError(f"mesh {name!r} has {len(edges)} sharp edges and an entry counts to "
                                 f"{1 << 16}; split the part in the source scene")
        low, step, packed = _packed(edges) if len(edges) else (np.zeros(3), 0.0, np.zeros(0, EDGE))
        first = sum(map(len, ends))
        for nth, corners in enumerate(primitives):
            records.append((low, step, len(rows), len(corners), first, len(edges)))
            lists = listed(corners, edges) if len(edges) else [[]] * len(corners)
            for of, (near, plate) in enumerate(zip(lists, plate_of[name, nth], strict=True)):
                if len(near) > LONGEST:
                    raise trio.TrioError(f"triangle {of} of {name}#{nth} lies near {len(near)} sharp "
                                         f"edges and a row says {LONGEST}; cut it in the source scene")
                left = -len(entries) % ABREAST
                if left < len(near) and (len(near) <= ABREAST or left):
                    entries.extend([0] * left)
                rows.append((len(entries) | len(near) << 24, plate))
                entries.extend(near)
        ends.append(packed)
    if len(entries) >= ENTRIES:
        raise trio.TrioError(f"{len(entries)} entries, and a row counts to {ENTRIES}")
    ends = np.concatenate(ends)
    counts = [len(records), len(tones), len(rows), len(entries), len(ends)]
    return b"".join(map(_filled, (
        np.array(counts, "<u4"), np.array(records, RECORD), tones, np.array(rows, ROW),
        np.array(entries, "<u2"), ends)))


def parts(blob):
    """`(records, plates, rows, entries, edges)` of a table's bytes."""
    counts = np.frombuffer(blob, "<u4", 5)
    sections, at = [], 32
    for count, kind in zip(counts, (RECORD, plates.PLATE, ROW, "<u2", EDGE)):
        section = np.frombuffer(blob, kind, count, at)
        sections.append(section)
        at += section.nbytes + -section.nbytes % 16
    if at != len(blob):
        raise ValueError(f"it holds {len(blob)} bytes and its counts say {at}")
    return sections


def faults(view_blob, blob):
    """What of the table `blob` is not what this view artifact needs: a record of other triangles or
    edges, a distance it gives wrong at a place no list was made for, and triangles on another plate.
    Empty is the pass."""
    try:
        records, held_plates, rows, entries, packed = parts(blob)
    except ValueError as error:
        return [str(error)]
    found, asked_of, off = [], 0, 0
    tones, plate_of = plates.cut(view_blob)
    surface = other = 0.0
    records = iter(records)
    for name, primitives in _meshes(view_blob):
        edges = sharp_edges(np.concatenate(primitives))
        for nth, corners in enumerate(primitives):
            chain, record = f"{name}#{nth}", next(records, None)
            if record is None or record["rows"] != len(corners) or record["edges"] != len(edges):
                return found + [f"{chain} has another number of triangles or edges"]
            own = rows[record["row"]:record["row"] + len(corners)]
            _, area = plates.facing(corners)
            surface += area.sum()
            other += area[plates.apart(held_plates, own["plate"], tones, plate_of[name, nth])].sum()
            if not len(edges):
                continue
            held = packed[record["edge"]:record["edge"] + len(edges)]["ends"]
            held = held * np.float64(record["step"]) + record["low"]
            if np.abs(held - edges).max() > max(record["step"], 1e-6):
                found.append(f"the sharp edges of {chain} are not the model's")
                continue
            low, high = edges.min(1), edges.max(1)
            # Every plate, and one small triangle in fifty.
            for of in np.flatnonzero((area > 0.02) | ((np.arange(len(area)) % 50 == 0) & (area > 1e-10))):
                near = within_reach(corners[of], edges, low, high)
                if not len(near):
                    continue
                row = int(own["list"][of])
                start, count = row & ENTRIES - 1, row >> 24
                listed_here = np.isin(near, entries[start:start + count])
                for which, apart in asked(beside(corners[of], edges[near], shift=0.37), edges[near]):
                    true, have = apart.min(1), listed_here[which]
                    given = apart[:, have].min(1) if have.any() else np.full(len(true), REACH_M)
                    asked_of += len(true)
                    off += int((np.minimum(given, REACH_M) - true > 0.002).sum())
    if next(records, None) is not None:
        found.append("it has records of meshes the model has not")
    if other > 0.005 * surface:
        found.append(f"{other:.2f} of {surface:.2f} m² are on other plates than the model's")
    if asked_of and off / asked_of > 0.001:
        found.append(f"at {off} of {asked_of} places beside an edge the lists are over 2 mm off")
    return found
