"""The shapes a construction is drawn in, as the construction bake reads them:
`tools/constructions/<id>.drawn.glb`, beside the spec of its solids.

`src/construction/drawn.rs` states the format and is what reads it. Whoever draws a construction writes the
file with `write`: a prop's script through `drawn.py`, and what grows a tree, which states the file's sha256 in
its spec (`drawn_sha256`). Metres of the construction frame. One value, one file, byte for byte. Stdlib only.
"""

from __future__ import annotations

import json
import struct
from typing import NamedTuple

F32, U32 = 5126, 5125
SHAPES = {1: "SCALAR", 2: "VEC2", 3: "VEC3"}
#: What a binary glTF opens with, and the names of its two chunks.
MAGIC, JSON, BIN = b"glTF", b"JSON", b"BIN\0"


class Shape(NamedTuple):
    """One part of a shape."""

    #: Each (place, unit normal, place in the picture: metres, v down).
    corners: list
    #: Corner numbers, counter-clockwise seen from outside.
    triangles: list


class Kite(NamedTuple):
    """Four corners in order, each with its place (u, v) in the twig picture, v down."""

    limb: str
    #: The point of the limb it grows from.
    base: tuple
    corners: list
    uv: list


class _File:
    def __init__(self):
        self.body = bytearray()
        self.views, self.accessors, self.meshes, self.nodes = [], [], [], []

    def column(self, rows, bounded=False):
        """The rows, each of so many f32, as an accessor's number."""
        width = len(rows[0])
        packed = struct.pack(f"<{len(rows) * width}f", *(value + 0.0 for row in rows for value in row))
        accessor = self.accessor(packed, F32, width, len(rows))
        if bounded:
            held = list(struct.iter_unpack(f"<{width}f", packed))
            accessor["min"], accessor["max"] = ([of(axis) for axis in zip(*held)] for of in (min, max))
        return len(self.accessors) - 1

    def accessor(self, packed, component, width, count):
        self.views.append({"buffer": 0, "byteOffset": len(self.body), "byteLength": len(packed)})
        self.body += packed
        accessor = {"bufferView": len(self.views) - 1, "componentType": component, "count": count}
        self.accessors.append({**accessor, "type": SHAPES[width]})
        return self.accessors[-1]

    def mesh(self, name, columns, triangles):
        numbers = [number for triangle in triangles for number in triangle]
        self.accessor(struct.pack(f"<{len(numbers)}I", *numbers), U32, 1, len(numbers))
        primitive = {"attributes": columns, "indices": len(self.accessors) - 1}
        self.meshes.append({"primitives": [primitive]})
        return self.node({"name": name, "mesh": len(self.meshes) - 1})

    def node(self, node):
        self.nodes.append(node)
        return len(self.nodes) - 1

    def packed(self, roots):
        document = {
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": roots}],
            "nodes": self.nodes,
            "meshes": self.meshes,
            "accessors": self.accessors,
            "bufferViews": self.views,
            "buffers": [{"byteLength": len(self.body)}],
        }
        text = json.dumps(document, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        body = bytes(self.body)
        chunks = struct.pack("<I4s", len(text), JSON) + text + struct.pack("<I4s", len(body), BIN) + body
        return struct.pack("<4sII", MAGIC, 2, 12 + len(chunks)) + chunks


def write(near, far, gap_m=None, kites=()):
    """The file's bytes. `near` and `far` are each `Shape` by its part's name; `gap_m` is how far the one
    strays from the other, None for a tree, whose bake measures it."""
    file, roots = _File(), []
    for name, parts in (("near", near), ("far", far)):
        children = []
        for part, shape in sorted(parts.items()):
            places, normals, uvs = zip(*shape.corners)
            columns = {
                "POSITION": file.column(places, bounded=True),
                "NORMAL": file.column(normals),
                "TEXCOORD_0": file.column(uvs),
            }
            children.append(file.mesh(part, columns, shape.triangles))
        node = {"name": name, "children": children}
        if name == "far" and gap_m is not None:
            node["extras"] = {"gap_m": gap_m}
        roots.append(file.node(node))
    if kites:
        children = []
        for limb in sorted({kite.limb for kite in kites}):
            own = [kite for kite in kites if kite.limb == limb]
            columns = {
                "POSITION": file.column([at for kite in own for at in kite.corners], bounded=True),
                "TEXCOORD_0": file.column([at for kite in own for at in kite.uv]),
                "_BASE": file.column([kite.base for kite in own for _ in range(4)]),
            }
            firsts = range(0, 4 * len(own), 4)
            triangles = [(k, k + a, k + a + 1) for k in firsts for a in (1, 2)]
            children.append(file.mesh(limb, columns, triangles))
        roots.append(file.node({"name": "twigs", "children": children}))
    return file.packed(roots)


def kite_uvs(data):
    """Of each kite in a file's bytes, its corners' places in the twig picture."""
    length = struct.unpack_from("<I", data, 12)[0]
    document, body = json.loads(data[20 : 20 + length]), 28 + length
    nodes = document["nodes"]
    twigs = [node for node in nodes if node["name"] == "twigs"]
    out = []
    for child in (nodes[k] for node in twigs for k in node["children"]):
        (primitive,) = document["meshes"][child["mesh"]]["primitives"]
        accessor = document["accessors"][primitive["attributes"]["TEXCOORD_0"]]
        start = body + document["bufferViews"][accessor["bufferView"]]["byteOffset"]
        uvs = struct.unpack_from(f"<{2 * accessor['count']}f", data, start)
        places = list(zip(uvs[::2], uvs[1::2]))
        out += [places[k : k + 4] for k in range(0, len(places), 4)]
    return out
