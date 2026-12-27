"""Which shapes of a tank pass through themselves, before the build refuses them.

    /Applications/Blender.app/Contents/Resources/5.1/python/bin/python3.13 shells.py <exported .glb>

The law is the game's own, `L2.SHELL_EMBEDDING` (src/bake/embedding.rs owns it): two triangles of one shell meet
only in the corner or edge they share. Any Python with numpy runs it; it needs no compiler. About 20 s for 110,000
triangles. Exits 1 when a shape is refused.
"""
import json
import struct
import sys
from fractions import Fraction

import numpy as np

KINDS = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}


def read(path):
    """The glTF tree, and a reader of its accessors."""
    data = open(path, "rb").read()
    size = struct.unpack("<I", data[12:16])[0]
    tree, blob = json.loads(data[20 : 20 + size]), data[28 + size :]

    def accessor(index):
        a = tree["accessors"][index]
        view = tree["bufferViews"][a["bufferView"]]
        width, item = {"SCALAR": 1, "VEC3": 3}[a["type"]], np.dtype(KINDS[a["componentType"]])
        start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        stride = view.get("byteStride") or width * item.itemsize
        return np.ndarray((a["count"], width), item, blob, start, (stride, item.itemsize)).copy()

    return tree, accessor


def shells(triangles):
    """One number per triangle: triangles joined through edges have the same."""
    parent, owner = list(range(len(triangles))), {}

    def root(x):
        while parent[x] != x:
            parent[x] = parent[parent[x]]
            x = parent[x]
        return x

    for i, t in enumerate(triangles.tolist()):
        for k in range(3):
            edge = tuple(sorted((t[k], t[(k + 1) % 3])))
            parent[root(i)] = root(owner.setdefault(edge, i))
    return np.array([root(i) for i in range(len(triangles))])


def minus(a, b):
    return [x - y for x, y in zip(a, b)]


def cross(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def in_one_plane(a, b, normal):
    """(axis, span of a, span of b) on an edge line that parts the two; None when they overlap."""
    u, v = [k for k in range(3) if k != next(k for k in range(3) if normal[k])]
    for own, other in ((a, b), (b, a)):
        for i in range(3):
            p, q, r = own[i], own[(i + 1) % 3], own[(i + 2) % 3]
            side = lambda x: (q[u] - p[u]) * (x[v] - p[v]) - (q[v] - p[v]) * (x[u] - p[u])
            if all(side(x) * side(r) <= 0 for x in other):
                axis = u if q[u] != p[u] else v
                on = [x[axis] for x in other if side(x) == 0]
                return axis, sorted((p[axis], q[axis])), on and (min(on), max(on))
    return None


def span(along, sides):
    """What a triangle covers of the line where the two planes meet; `sides` is each corner's side of the other plane."""
    points = [along[i] for i in range(3) if sides[i] == 0]
    for i, k in ((0, 1), (1, 2), (2, 0)):
        if sides[i] * sides[k] < 0:
            points.append(along[i] + (along[k] - along[i]) * sides[i] / (sides[i] - sides[k]))
    return points and (min(points), max(points))


def crosses(s, t, points):
    """Whether triangles s and t meet outside the corners they share, in exact numbers."""
    a, b = ([[Fraction(float(v)) for v in points[k]] for k in corners] for corners in (s, t))
    shared = [k for k in s if k in t]
    if len(shared) == 3:
        return True
    normal_a, normal_b = (cross(minus(p[1], p[0]), minus(p[2], p[0])) for p in (a, b))
    sides_a, sides_b = [dot(normal_b, minus(p, b[0])) for p in a], [dot(normal_a, minus(p, a[0])) for p in b]
    if any(sides_a):
        line = cross(normal_a, normal_b)
        axis = next((k for k in range(3) if line[k]), None)
        if axis is None:
            return False
        of_a, of_b = span([p[axis] for p in a], sides_a), span([p[axis] for p in b], sides_b)
    else:
        parted = in_one_plane(a, b, normal_a)
        if parted is None:
            return True
        axis, of_a, of_b = parted
    if not of_a or not of_b:
        return False
    low, high = max(of_a[0], of_b[0]), min(of_a[1], of_b[1])
    ends = [Fraction(float(points[k][axis])) for k in shared]
    return low <= high and not (ends and min(ends) <= low and high <= max(ends))


def crossings(points, triangles):
    """Pairs of triangles that break the law. Pairs that rounding cannot confuse are settled in floats."""
    of, corners = shells(triangles), points.astype(float)[triangles]
    low, high = corners.min(1), corners.max(1)
    normals = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    # Rounding loses at most 8.3 * 2**-53 of the six products, each no larger than the shape's extent cubed.
    slack = 1e-14 * np.ptp(points, axis=0).max().astype(float) ** 3
    found = []
    for i in range(len(triangles)):
        near = (of[i + 1 :] == of[i]) & (low[i + 1 :] <= high[i]).all(1) & (high[i + 1 :] >= low[i]).all(1)
        others = np.nonzero(near)[0] + i + 1
        same = triangles[others][:, :, None] == triangles[i][None, None, :]
        mine = np.einsum("ck,cpk->cp", normals[others], corners[i][None] - corners[others][:, :1])
        theirs = (corners[others] - corners[i][0]) @ normals[i]
        apart = np.zeros(len(others), bool)
        for sides, common in ((mine, same.any(1)), (theirs, same.any(2))):
            apart |= ((sides > slack) | common).all(1) | ((sides < -slack) | common).all(1)
        found += [(i, int(k)) for k in others[~apart] if crosses(triangles[i].tolist(), triangles[k].tolist(), points)]
    return found


def placed(tree):
    """Each node's matrix in the model's own frame, composed down from the scene's roots."""
    nodes, matrices = tree["nodes"], {}
    children = {child for node in nodes for child in node.get("children", [])}
    left = [(i, np.eye(4)) for i in range(len(nodes)) if i not in children]
    while left:
        i, parent = left.pop()
        node, own = nodes[i], np.eye(4)
        if "matrix" in node:
            own = np.array(node["matrix"], float).reshape(4, 4).T
        else:
            x, y, z, w = node.get("rotation", [0, 0, 0, 1])
            turn = [
                [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
            ]
            own[:3, :3] = np.array(turn) * node.get("scale", [1, 1, 1])
            own[:3, 3] = node.get("translation", [0, 0, 0])
        matrices[i] = parent @ own
        left += [(child, matrices[i]) for child in node.get("children", [])]
    return matrices


def main(path):
    tree, accessor = read(path)
    matrices = placed(tree)
    verdicts, refused = {}, 0
    for i, node in enumerate(tree["nodes"]):
        for n, part in enumerate(tree["meshes"][node["mesh"]]["primitives"] if "mesh" in node else []):
            key = part["attributes"]["POSITION"], part["indices"]
            if key not in verdicts:
                # Adding zero turns -0 into 0, so that both weld as one corner, as in the game.
                points, weld = np.unique(accessor(key[0]) + np.float32(0), axis=0, return_inverse=True)
                triangles = weld.reshape(-1)[accessor(key[1])].reshape(-1, 3)
                pairs = crossings(points, triangles)
                verdicts[key] = pairs and (len(pairs), points[triangles[list(pairs[0])]].tolist())
            if verdicts[key]:
                count, first = verdicts[key]
                corners = [[tuple((matrices[i] @ [*p, 1] * 1000).round(1).tolist()[:3]) for p in t] for t in first]
                print(f"CROSSES ITSELF {node['name']} part {n}: {count} pairs, the first (mm, game frame) {corners}")
                refused += 1
    print(f"{len(verdicts)} shapes, refused: {refused}")
    return refused > 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
