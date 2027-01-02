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
    #: How much of its picture's light each corner gives back, over 0 and at most 1; () where each gives it all.
    shades: tuple = ()
    #: How much of the sky's light the thing itself lets reach each corner, likewise; for what wears a sheet.
    skies: tuple = ()


class Kite(NamedTuple):
    """Four corners in order, each with its place (u, v) in the twig picture, v down."""

    limb: str
    #: The point of the limb it grows from.
    base: tuple
    corners: list
    uv: list
    #: How much of its twigs' light each corner gives back, as a `Shape` has it; () where each gives it all.
    shades: tuple = ()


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


def write(near, far, kites=()):
    """The file's bytes. `near` is each `Shape` by its part's name, and `far` one such for every shape that stands
    in for it farther away, from the finest to the coarsest. How far each strays, the bake measures."""
    file, roots = _File(), []
    for root, parts in (("near", near), *((f"far {k}", parts) for k, parts in enumerate(far, 1))):
        children = []
        for part, shape in sorted(parts.items()):
            places, normals, uvs = zip(*shape.corners)
            columns = {
                "POSITION": file.column(places, bounded=True),
                "NORMAL": file.column(normals),
                "TEXCOORD_0": file.column(uvs),
            }
            for name, shares in (("_SHADE", shape.shades), ("_SKY", shape.skies)):
                if shares:
                    columns[name] = file.column([(share,) for share in shares])
            children.append(file.mesh(part, columns, shape.triangles))
        roots.append(file.node({"name": root, "children": children}))
    if kites:
        children = []
        for limb in sorted({kite.limb for kite in kites}):
            own = [kite for kite in kites if kite.limb == limb]
            columns = {
                "POSITION": file.column([at for kite in own for at in kite.corners], bounded=True),
                "TEXCOORD_0": file.column([at for kite in own for at in kite.uv]),
                "_BASE": file.column([kite.base for kite in own for _ in range(4)]),
            }
            if any(kite.shades for kite in own):
                columns["_SHADE"] = file.column([(share,) for kite in own for share in kite.shades or (1,) * 4])
            firsts = range(0, 4 * len(own), 4)
            triangles = [(k, k + a, k + a + 1) for k in firsts for a in (1, 2)]
            children.append(file.mesh(limb, columns, triangles))
        roots.append(file.node({"name": "twigs", "children": children}))
    return file.packed(roots)


def _roots(data):
    """Of a file's bytes, each root's name with its parts, each its name, its columns by their names, a tuple a
    corner, and its corners' numbers, three a triangle."""
    length = struct.unpack_from("<I", data, 12)[0]
    document, body = json.loads(data[20 : 20 + length]), 28 + length
    widths = {shape: width for width, shape in SHAPES.items()}

    def rows(number):
        accessor = document["accessors"][number]
        width, kind = widths[accessor["type"]], {F32: "f", U32: "I"}[accessor["componentType"]]
        start = body + document["bufferViews"][accessor["bufferView"]]["byteOffset"]
        flat = struct.unpack_from(f"<{accessor['count'] * width}{kind}", data, start)
        return list(zip(*(flat[k::width] for k in range(width))))

    def part(node):
        (primitive,) = document["meshes"][node["mesh"]]["primitives"]
        columns = {name: rows(number) for name, number in primitive["attributes"].items()}
        return node["name"], columns, [number for (number,) in rows(primitive["indices"])]

    nodes = document["nodes"]
    for root in document["scenes"][0]["nodes"]:
        yield nodes[root]["name"], [part(nodes[child]) for child in nodes[root]["children"]]


def read(data):
    """The shapes in a file's bytes, the near one first, each a `Shape` by its part's name."""
    return [
        {
            name: Shape(
                list(zip(columns["POSITION"], columns["NORMAL"], columns["TEXCOORD_0"])),
                list(zip(numbers[::3], numbers[1::3], numbers[2::3])),
                *(tuple(share for (share,) in columns.get(name, ())) for name in ("_SHADE", "_SKY")),
            )
            for name, columns, numbers in parts
        }
        for root, parts in _roots(data)
        if root != "twigs"
    ]


def kite_uvs(data):
    """Of each kite in a file's bytes, its corners' places in the twig picture."""
    out = []
    for root, parts in _roots(data):
        if root == "twigs":
            for _, columns, _ in parts:
                places = columns["TEXCOORD_0"]
                out += [places[k : k + 4] for k in range(0, len(places), 4)]
    return out
