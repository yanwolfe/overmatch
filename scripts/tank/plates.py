"""plates.py — which plate each triangle of a tank belongs to, for its edge table (`edges.py`).

No two plates of a tank were painted at one time, from one distance, out of one tin, so each has a tone
of its own (`assets/shaders/tank_weather.wesl`). A plate is what a fitter would call one, whatever
meshes it was modelled in:

    A FACE is all of one mesh that bends by less than `BEND_DEG` from triangle to triangle.
    A PLATE is the flat faces of one material that touch in one plane: a cast hatch in a rolled roof is
    another plate, and no stand-in nobody draws joins two, for none wears a drawn part's material.
    A FITTING is a whole piece too small to be one: a bolt, a hinge, a grip.
    A bevel, a face too small as well, belongs to the largest plate it runs along, and so do the folds of
    a hose to one another.

All of it is read from the view artifact with every part at rest, a mesh that several nodes draw where
the first of them stands. A far shape's triangle belongs to the plate it stands in for. The file holds the
parts of every year at once, in each other's places: so nothing bends on from one mesh into another. Flat
ones in one plane do join, and the plate's size counts both.

The paint is to stay as it is until the tank changes, so neither the order of the triangles nor the last
bit of a sum has a say in any of it.
"""

from __future__ import annotations

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import glb_ktx2  # noqa: E402  — the path above is what makes these importable
import openness  # noqa: E402
import trio  # noqa: E402

# Taste: what reads as one plate, on both shipped tanks.

#: Clear of the 18 degrees by which a tube of twenty sides bends, and under a bevel's 30. A tube of
#: sixteen would be sixteen plates.
BEND_DEG = 22.0
#: How far two faces may lean and lie from one plane, clear of the whole millimetres of a drawing's steps,
#: and how much of a face may bend out of its own.
LEAN_DEG, APART_M, FLAT = 3.0, 0.0071, 0.9985
#: The least surface of a face that is joined to others, of a plate and of a piece that is no fitting, m².
LEAST_FACE, LEAST_PLATE, LEAST_PIECE = 0.008, 0.02, 0.12

# Resolutions.

#: Positions on one step of this are one corner, m.
WELD_M = 0.00025
#: Edge of the cells faces are asked for touching by, m: two that meet in neighbouring cells do.
TOUCH_M = 0.02
#: Added to a place before it is rounded, m, so that no middle of a drawing's numbers lies where two steps
#: meet.
OFF_M = 0.00032

#: What the table says of a plate: the lowest and the highest it reaches over the origin of the part a
#: triangle is on, m; its tone, −1 to 1; its surface, m², below 0 on a fitting.
PLATE = np.dtype([("low", "<f4"), ("high", "<f4"), ("tone", "<f4"), ("size", "<f4")])


def neighbours(faces):
    """Every pair of `faces` (`[n, 3 corner numbers]`) with a side in common: `(one, other, that side)`."""
    sides = np.sort(np.concatenate([faces[:, [1, 2]], faces[:, [2, 0]], faces[:, [0, 1]]]), axis=1)
    owner = np.tile(np.arange(len(faces)), 3)
    order = np.lexsort((owner, sides[:, 1], sides[:, 0]))
    sides, owner = sides[order], owner[order]
    pairs = []
    # Bodies that touch along a side have four faces there.
    for apart_by in range(1, len(owner) + 1):
        twin = np.flatnonzero((sides[apart_by:] == sides[:-apart_by]).all(1))
        pairs.append((owner[twin], owner[twin + apart_by], sides[twin]))
        if not len(twin):
            break
    return tuple(np.concatenate(part) for part in zip(*pairs))


def joined(count, one, other):
    """`count` things, each with the least number of all that the pairs `one`, `other` join it to."""
    least = np.arange(count)
    while True:
        low = np.minimum(least[one], least[other])
        new = least.copy()
        np.minimum.at(new, one, low)
        np.minimum.at(new, other, low)
        new = new[new]
        if (new == least).all():
            return least
        least = new


def touching(points, of):
    """The pairs of `of`, what each of `points` is on, that have points in one cell or in neighbours."""
    cells = np.unique(np.column_stack([np.floor(points / TOUCH_M).astype(np.int64), of]), axis=0)
    span = np.array([1 << 24, 1 << 12, 1])
    here, on = (cells[:, :3] + (1 << 11)) @ span, cells[:, 3]
    pairs = []
    for step in np.ndindex(3, 3, 3):
        there = here + (np.array(step) - 1) @ span
        first = np.searchsorted(here, there)
        met = np.searchsorted(here, there, "right") - first
        nth = np.arange(met.sum()) - np.repeat(np.cumsum(met) - met, met)
        pair = np.column_stack([np.repeat(on, met), on[np.repeat(first, met) + nth]])
        pairs.append(np.unique(pair[pair[:, 0] < pair[:, 1]], axis=0))
    return np.unique(np.concatenate(pairs), axis=0).T


def facing(corners):
    """`(the unit normal, the surface)` of each of the triangles `corners`."""
    normals = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    twice = np.linalg.norm(normals, axis=1)
    return normals / np.maximum(twice, 1e-12)[:, None], twice / 2.0


def fall(corners, mesh, material):
    """`(the plate of each of the triangles corners, whether it is a fitting)`; `mesh` and `material` number
    the mesh each is of and what it is made of."""
    count = len(corners)
    normals, area = facing(corners)

    def total(group, of):
        return np.bincount(group, of, count)

    def middles(group, of):
        return np.column_stack([total(group, area * of[:, axis]) for axis in range(3)])

    grid = np.column_stack([np.repeat(mesh, 3), np.repeat(material, 3),
                            np.round(corners.reshape(-1, 3) / WELD_M).astype(np.int64)])
    one, other, _ = neighbours(np.unique(grid, axis=0, return_inverse=True)[1].reshape(-1, 3))
    # A sliver has no normal to speak of.
    even = ((normals[one] * normals[other]).sum(1) > np.cos(np.radians(BEND_DEG))) \
        | (np.minimum(area[one], area[other]) < 1e-9)
    face, piece = joined(count, one[even], other[even]), joined(count, one, other)
    fitting = total(piece, area)[piece] < LEAST_PIECE

    size = total(face, area)
    mean = middles(face, normals)
    length = np.linalg.norm(mean, axis=1)
    mean /= np.maximum(length, 1e-12)[:, None]
    middle = middles(face, corners.mean(1)) / np.maximum(size, 1e-12)[:, None]
    flat = np.flatnonzero(~fitting & ((size > LEAST_FACE) & (length > FLAT * size))[face])
    points, of = openness.strewn(corners[flat], TOUCH_M)
    a, b = touching(points, face[flat][of])
    between = middle[a] - middle[b]
    off = np.maximum(np.abs((between * mean[a]).sum(1)), np.abs((between * mean[b]).sum(1)))
    level = ((mean[a] * mean[b]).sum(1) > np.cos(np.radians(LEAN_DEG))) & (off < APART_M) \
        & (material[a] == material[b])
    plate = np.where(fitting, piece, joined(count, a[level], b[level])[face])

    one, other = np.concatenate([one, other]), np.concatenate([other, one])
    while True:
        size = total(plate, area)
        middle = middles(plate, corners.mean(1)) / np.maximum(size, 1e-12)[:, None]
        # From the least to the largest; two that are alike, as left and right are, by where they lie.
        rank = np.empty(count, int)
        rank[np.lexsort((*np.round(middle + OFF_M, 3).T, np.round(size, 6)))] = np.arange(count)
        bevel = ~fitting[one] & (size[plate[one]] < LEAST_PLATE) & (rank[plate[other]] > rank[plate[one]])
        if not bevel.any():
            return plate, fitting
        mine, larger = plate[one[bevel]], plate[other[bevel]]
        order = np.argsort(rank[larger])
        to = np.arange(count)
        to[mine[order]] = larger[order]
        # One that goes to another that goes on itself goes the whole way.
        while (to[to] != to).any():
            to = to[to]
        plate = to[plate]


def tones(middle):
    """The tone of a plate with its `middle` there, −1 to 1: by no rule, and no two alike side by side or
    left and right."""
    across = np.round(np.abs(middle[:, 0]) + OFF_M, 2)
    left = (middle[:, 0] < 0) & (across > 0)
    up, along = np.round(middle[:, 1:] + OFF_M, 2).T
    seed = 12.99 * (across + 0.37 * left) + 78.23 * up + 37.72 * along
    return (np.sin(seed) * 437.58) % 1 * 2 - 1


def apart(held, of_held, made, of_made):
    """Which triangles, each on plate `of_held` of `held`, are on another by `of_made` of `made`."""
    if of_held.max(initial=0) >= len(held):
        return np.ones(len(of_held), bool)
    held, made = held[of_held], made[of_made]
    off = np.max([np.abs(held[name] - made[name]) for name in ("low", "high", "tone")], axis=0)
    return (off > 0.005) | (np.abs(held["size"] - made["size"]) > 0.02 * np.abs(made["size"]) + 1e-5)


def _standing(js):
    """The place of the first node that draws each mesh, all at rest: `{mesh: 3x4 matrix}`. Another that
    draws it may not lean: its plates would reach to other heights than the table says."""
    places = {}

    def walk(index, parent):
        node = js["nodes"][index]
        here = openness.under(parent, node)
        if "mesh" in node:
            first = places.setdefault(node["mesh"], here)
            if np.abs(here[1, :3] - first[1, :3]).max() > 1e-4:
                raise trio.TrioError(
                    f"node {node.get('name')!r} draws mesh {js['meshes'][node['mesh']].get('name')!r} leaning "
                    "otherwise than the first node that draws it: stand it like that one, or give it a mesh of "
                    "its own")
        for child in node.get("children", []):
            walk(child, here)

    for root in js["scenes"][js.get("scene", 0)]["nodes"]:
        walk(root, np.eye(3, 4))
    return places


def _stood_in_for(far, near):
    """The triangle of `near` that each of `far` lies nearest to, of those that face its way."""
    points, of = openness.strewn(near, TOUCH_M)
    ways, _ = facing(near)
    nearest = []
    for middle, way in zip(far.mean(1), facing(far)[0]):
        off = ((points - middle) ** 2).sum(1)
        # Behind a thin plate lies another one's face: it is taken only if nothing else is there.
        nearest.append(of[np.argmin(off + 1e3 * ((ways @ way)[of] < 0.5))])
    return np.array(nearest)


def cut(view_blob):
    """`(the plates as PLATE, {(mesh name, primitive): the plate of each of its triangles})`. A plate that
    runs over several meshes has a row for each, since it is measured from each one's own origin."""
    js, _ = glb_ktx2.parse_glb(view_blob, "<view>")
    own = {key: np.frombuffer(corners, np.float32).reshape(-1, 3, 3).astype(np.float64)
           for key, corners in trio.triangles(view_blob, None).items()}
    places = _standing(js)
    keys, materials, meshes, foot, corners = [], [], [], [], []
    for index, place in sorted(places.items()):
        name = js["meshes"][index].get("name") or index
        for nth, primitive in enumerate(js["meshes"][index]["primitives"]):
            keys.append((name, nth))
            materials.append(primitive.get("material", -1))
            meshes.append(index)
            foot.append(place[1, 3])
            corners.append(openness.placed(place, own[name, nth].reshape(-1, 3)).reshape(-1, 3, 3))
    of = np.repeat(np.arange(len(keys)), [len(part) for part in corners])
    corners = np.concatenate(corners)
    plate, fitting = fall(corners, np.array(meshes)[of], np.array(materials)[of])

    _, plate = np.unique(plate, return_inverse=True)
    count = plate.max() + 1
    _, area = facing(corners)
    size = np.bincount(plate, area, count)
    middle = np.column_stack([np.bincount(plate, area * corners.mean(1)[:, axis], count)
                              for axis in range(3)]) / np.maximum(size, 1e-12)[:, None]
    low, high = np.full(count, np.inf), np.full(count, -np.inf)
    np.minimum.at(low, plate, corners[:, :, 1].min(1))
    np.maximum.at(high, plate, corners[:, :, 1].max(1))
    small = np.bincount(plate, fitting, count) > 0

    pairs = np.column_stack([np.array(meshes)[of], plate])
    pairs, first, row = np.unique(pairs, axis=0, return_index=True, return_inverse=True)
    rows, plate = np.zeros(len(pairs), PLATE), pairs[:, 1]
    feet = np.array(foot)[of[first]]
    rows["low"], rows["high"] = low[plate] - feet, high[plate] - feet
    rows["tone"], rows["size"] = tones(middle)[plate], np.where(small, -size, size)[plate]
    ends = np.cumsum(np.bincount(of, minlength=len(keys)))
    plates = dict(zip(keys, np.split(row.reshape(-1), ends[:-1])))

    drawn = {f"{name}#{nth}": (name, nth) for name, nth in keys}
    for index, mesh in enumerate(js["meshes"]):
        if index not in places:
            near = drawn.get(mesh["name"].rpartition("_LOD")[0])
            if near is None:
                raise trio.TrioError(f"no node draws mesh {mesh['name']!r} and it is no part's far shape")
            plates[mesh["name"], 0] = plates[near][_stood_in_for(own[mesh["name"], 0], own[near])]
    return rows, plates
