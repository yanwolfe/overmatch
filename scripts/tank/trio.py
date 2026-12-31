"""The artifacts of ADR 0035, as document surgery: what a build assembles and what a verification
takes apart.

    <id>.glb               the view artifact — scene, textures, and every rung as an additional mesh
                           record
    <id>.sim.glb           the sim artifact — rung-0 triangles and material names, nothing else
    <id>.edges.bin         the sharp edges near each triangle of the view artifact, and its plate (`edges.py`)
    <id>.<year>.open.ktx2  one year's picture of the open sky (`openness.py`)
    <id>.<year>.seams.bin  the same year's seams and drips (`seams.py`)
    <id>.lod.json          the certificate, which names the others

RUNG RECORDS ARE APPENDED, NEVER INTERLEAVED. Every rung mesh, accessor and bufferView lands after
the last one the door wrote, so the door-owned prefix of the view glb keeps its indices, its
bufferView byteOffsets and its bytes. `strip_rungs` is the inverse, and the door's own
section-by-section comparison runs against what it returns.

THE SIM ARTIFACT CARRIES THE VIEW GLB'S TRIANGLES, NOT ITS VERTICES. The same positions bit for bit,
in the same order, each stored once. How the view stores its vertices and what its materials look
like change no byte of it; the name a primitive wears does.

Stdlib and numpy only — no `bpy`, so every law here is testable without Blender.
"""

from __future__ import annotations

import copy
import glob
import hashlib
import json
import math
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "lod"))

import glb_ktx2  # noqa: E402  — the paths above are what make these importable
import measure  # noqa: E402

#: The certificate's whole schema (ADR 0035). A field outside this set is a second answer to a
#: question one of these already answers.
CERTIFICATE_FIELDS = ("view_glb_sha", "sim_glb_sha", "edges_sha", "mesh_count", "chains", "years")

#: What a certificate is named, relative to the tracked model.
CERTIFICATE_SUFFIX = ".lod.json"
SIM_SUFFIX = ".sim.glb"
EDGES_SUFFIX = ".edges.bin"
#: What is made for each year of the tank, whose row of the certificate names it as `<what>_sha`.
YEAR_SUFFIXES = {"open": ".open.ktx2", "seams": ".seams.bin"}

#: What `scripts/tank/far_shapes.py` leaves beside its glbs for `build.py`: chain -> glb,
#: deviation_mm, radius_m.
FAR_LIST = "far_shapes.json"


class TrioError(Exception):
    """A named refusal: the documents do not have the shape this law is stated over."""


# ── reading a primitive as a surface ─────────────────────────────────────────────────────────────

def chain_name(gltf, mesh_index, primitive_index):
    """The certificate's key for one source primitive: the glTF mesh name and the primitive index.

    Mesh names must be unique in a document this addresses — `census` refuses a duplicate, because
    two chains under one key is a certificate that describes neither.
    """
    name = gltf["meshes"][mesh_index].get("name")
    if not name:
        raise TrioError(f"mesh {mesh_index} has no name; a certificate keys chains by mesh name")
    return f"{name}#{primitive_index}"


def primitive_surface(gltf, binary, mesh_index, primitive_index, name):
    """One primitive of a multi-mesh document as a `measure.Surface`, in Blender coordinates.

    `measure.from_glb` reads a document that holds one mesh; the seam is the
    PRIMITIVE (ADR 0035), so the mesh and primitive indices are addressed directly and every other
    refusal that decode makes is restated over the same attributes.
    """
    import numpy as np

    primitive = gltf["meshes"][mesh_index]["primitives"][primitive_index]
    attributes = primitive["attributes"]
    if primitive.get("mode", 4) != 4:
        raise measure.Refusal("not-triangles", f"{name} primitive mode {primitive.get('mode')}")
    if "indices" not in primitive:
        raise measure.Refusal("non-indexed-primitive", name)
    for required in ("POSITION", "NORMAL", "TEXCOORD_0"):
        if required not in attributes:
            raise measure.Refusal("missing-attribute", f"{name} has no {required}")
    for banned, reason in (("JOINTS_0", "skinned-mesh"), ("WEIGHTS_0", "skinned-mesh")):
        if banned in attributes:
            raise measure.Refusal(reason, f"{name} carries {banned}")
    if primitive.get("targets"):
        raise measure.Refusal("morph-mesh", f"{name} carries {len(primitive['targets'])} targets")

    read = measure._accessor  # noqa: SLF001 — the one decode every gate measures through
    indices = read(gltf, binary, primitive["indices"]).astype(np.int64).reshape(-1, 3)
    positions = measure.gltf_to_blender(
        read(gltf, binary, attributes["POSITION"]).astype(np.float64)
    )
    normals = measure.gltf_to_blender(read(gltf, binary, attributes["NORMAL"]).astype(np.float64))
    uvs = read(gltf, binary, attributes["TEXCOORD_0"]).astype(np.float64)
    return measure.Surface(positions, indices, normals[indices], uvs[indices], name)


def census(gltf, binary):
    """Every primitive of a document, as records ordered by (mesh index, primitive index).

    Each record carries the chain key, the digest of its geometry, the triangle count and how many
    scene nodes reference the mesh. A primitive this lane cannot certify carries its refusal instead
    of a digest, and it can have no far shape.
    """
    referenced = {}
    for node in gltf.get("nodes", []):
        if "mesh" in node:
            referenced[node["mesh"]] = referenced.get(node["mesh"], 0) + 1
    seen = set()
    rows = []
    for mesh_index, mesh in enumerate(gltf.get("meshes", [])):
        name = mesh.get("name")
        if name in seen:
            raise TrioError(
                f"two meshes are called {name!r}; a certificate keys chains by mesh name and would "
                f"describe neither"
            )
        seen.add(name)
        for primitive_index in range(len(mesh["primitives"])):
            key = chain_name(gltf, mesh_index, primitive_index)
            row = {
                "chain": key, "mesh_index": mesh_index, "primitive": primitive_index,
                "nodes": referenced.get(mesh_index, 0),
            }
            try:
                surface = primitive_surface(gltf, binary, mesh_index, primitive_index, key)
            except measure.Refusal as refusal:
                row["refusal"] = f"{refusal.reason}: {refusal.detail}"
            else:
                row["digest"] = surface.digest()
                row["tris"] = surface.tri_count
            rows.append(row)
    return rows


# ── embedding the rungs ──────────────────────────────────────────────────────────────────────────

def _accessor_payload(js, binary, index):
    """The bytes of one accessor, and the bufferView `target` they were written under.

    Refuses an interleaved or sparse accessor: the exporter writes one tightly packed bufferView per
    accessor, and a stride this copy did not honour would be silently wrong bytes.
    """
    accessor = js["accessors"][index]
    if "sparse" in accessor:
        raise TrioError(f"accessor {index} is sparse")
    view = js["bufferViews"][accessor["bufferView"]]
    if view.get("byteStride") is not None:
        raise TrioError(f"accessor {index} is interleaved (byteStride {view['byteStride']})")
    size = glb_ktx2.element_bytes(accessor) * accessor["count"]
    start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
    if start + size > view.get("byteOffset", 0) + view["byteLength"]:
        raise TrioError(f"accessor {index} runs past its bufferView")
    return binary[start:start + size], view.get("target")


def _append_payload(js, binary, payload, target, accessor):
    """Append `payload` to `binary` under `accessor`'s description; the new accessor's index."""
    binary += b"\0" * (-len(binary) % 4)
    view = {"buffer": 0, "byteOffset": len(binary), "byteLength": len(payload)}
    if target is not None:
        view["target"] = target
    binary += payload
    js["bufferViews"].append(view)
    js["accessors"].append({**accessor, "bufferView": len(js["bufferViews"]) - 1})
    return len(js["accessors"]) - 1, binary


def _append_accessor(js, binary, source_js, source_bin, index):
    """Copy one accessor's bytes to the end of `binary` and return the new accessor index."""
    payload, target = _accessor_payload(source_js, source_bin, index)
    accessor = copy.deepcopy(source_js["accessors"][index])
    accessor.pop("byteOffset", None)
    return _append_payload(js, binary, payload, target, accessor)


def embed_rung(js, binary, rung_bytes, mesh_name):
    """Append one exported rung — a single-mesh, single-primitive glb — as a mesh record.

    NO MATERIAL. A rung wears the source primitive's material at bind time.

    The attribute order is sorted and the indices accessor lands last, so the same rungs assemble
    into the same bytes on every run.
    """
    source_js, source_bin = glb_ktx2.parse_glb(rung_bytes, mesh_name)
    meshes = source_js.get("meshes", [])
    if len(meshes) != 1 or len(meshes[0]["primitives"]) != 1:
        raise TrioError(f"{mesh_name}: a rung is one mesh of one primitive")
    primitive = meshes[0]["primitives"][0]
    attributes = {}
    for key in sorted(primitive["attributes"]):
        attributes[key], binary = _append_accessor(
            js, binary, source_js, source_bin, primitive["attributes"][key]
        )
    indices, binary = _append_accessor(js, binary, source_js, source_bin, primitive["indices"])
    js["meshes"].append({
        "name": mesh_name,
        "primitives": [{"attributes": attributes, "indices": indices, "mode": 4}],
    })
    return js, binary


def embed_rungs(view_bytes, rungs):
    """The view artifact: the door's baked candidate with every rung appended, in the given order.

    `rungs` is a sequence of `(mesh_name, glb bytes)`. Returns `(bytes, mesh_count)`, `mesh_count`
    being the number of meshes the door wrote — where the rung records begin.
    """
    js, binary = glb_ktx2.parse_glb(view_bytes, "<view>")
    mesh_count = len(js.get("meshes", []))
    binary = bytearray(binary)
    for mesh_name, blob in rungs:
        js, binary = embed_rung(js, binary, blob, mesh_name)
    js["buffers"][0]["byteLength"] = len(binary)
    return glb_ktx2.glb_bytes(js, bytes(binary)), mesh_count


def strip_rungs(view_bytes, mesh_count):
    """The door-owned prefix of a view glb, serialized canonically. The inverse of `embed_rungs`.

    Every mesh, accessor and bufferView the rungs added is dropped, the buffer shrinks back to the
    door's own span, and what remains must BE the door's candidate byte for byte — which is what
    the door's comparison is then run against.
    """
    js, binary = glb_ktx2.parse_glb(view_bytes, "<view>")
    if mesh_count > len(js.get("meshes", [])):
        raise TrioError(
            f"the certificate declares {mesh_count} source mesh(es) and this glb holds "
            f"{len(js.get('meshes', []))}"
        )
    for node in js.get("nodes", []):
        if node.get("mesh", 0) >= mesh_count:
            raise TrioError(
                f"node {node.get('name')!r} references mesh {node['mesh']}, which the certificate "
                f"declares a rung record; rungs are referenced by no scene node"
            )
    kept_accessors, kept_views = set(), set()
    for mesh in js["meshes"][:mesh_count]:
        for primitive in mesh["primitives"]:
            for index in list(primitive["attributes"].values()) + [primitive.get("indices")]:
                if index is not None:
                    kept_accessors.add(index)
    for index in kept_accessors:
        kept_views.add(js["accessors"][index]["bufferView"])
    for image in js.get("images", []):
        if "bufferView" in image:
            kept_views.add(image["bufferView"])
    if kept_accessors and max(kept_accessors) >= len(js["accessors"]):
        raise TrioError("an accessor index is out of range")
    accessor_count = max(kept_accessors) + 1 if kept_accessors else 0
    view_count = max(kept_views) + 1 if kept_views else 0
    js["accessors"] = js["accessors"][:accessor_count]
    js["bufferViews"] = js["bufferViews"][:view_count]
    js["meshes"] = js["meshes"][:mesh_count]
    # The buffer shrinks back to the last byte a KEPT view reaches, which is what the exporter
    # declares (MEASURED on the tiger and on every shipped rung: byteLength == max view end). The
    # chunk's own 4-byte padding is `glb_bytes`'s and is not part of that number.
    span = max(
        (view.get("byteOffset", 0) + view["byteLength"] for view in js["bufferViews"]), default=0
    )
    js["buffers"][0]["byteLength"] = span
    return glb_ktx2.glb_bytes(js, bytes(binary[:span]))


# ── the sim artifact ─────────────────────────────────────────────────────────────────────────────

def _corners(js, binary, primitive, name):
    """A primitive's triangles as positions, one row a corner, in index order."""
    if "POSITION" not in primitive["attributes"]:
        raise TrioError(f"{name!r} has no POSITION")
    read = measure._accessor  # noqa: SLF001 — the one decode every gate measures through
    return read(js, binary, primitive["attributes"]["POSITION"])[
        read(js, binary, primitive["indices"]).reshape(-1)
    ]


def _weld(corners):
    """`(points, indices)`: each position of `corners` once, in the order the corners first name it.

    Equal means equal bits, so `points[indices]` is `corners` to the sign of a zero.
    """
    import numpy as np

    bits = np.ascontiguousarray(corners).view(np.uint32)
    _, first, group = np.unique(bits, axis=0, return_index=True, return_inverse=True)
    order = np.argsort(first)
    place = np.empty(len(order), dtype=np.uint32)
    place[order] = np.arange(len(order), dtype=np.uint32)
    return corners[first[order]], place[group.reshape(-1)]


def sim_bytes(view_bytes, mesh_count):
    """The sim artifact: rung-0 triangles and material names, and nothing a renderer needs.

    What survives is the scene graph, the meshes the scene nodes reference as welded positions and
    indices, and the material NAME each primitive wears, in first-worn order. The tank sheet's
    declaration decides which nodes are armour; the name is the whole of what the walk reads from a
    declared node, its substance.
    """
    import numpy as np

    js, binary = glb_ktx2.parse_glb(view_bytes, "<view>")
    out = {"asset": {"version": "2.0"}, "accessors": [], "bufferViews": [], "meshes": []}
    payload = bytearray()
    worn = []
    for mesh in js["meshes"][:mesh_count]:
        primitives = []
        for primitive in mesh["primitives"]:
            points, order = _weld(_corners(js, binary, primitive, mesh.get("name")))
            position, payload = _append_payload(out, payload, points.tobytes(), 34962, {
                "componentType": 5126, "count": len(points), "type": "VEC3",
                "min": points.min(axis=0).tolist(), "max": points.max(axis=0).tolist(),
            })
            # An index of 65535 is glTF's primitive restart, so 16 bits hold 65535 points.
            component, width = (5123, np.uint16) if len(points) <= 0xFFFF else (5125, np.uint32)
            indices, payload = _append_payload(
                out, payload, order.astype(width).tobytes(), 34963,
                {"componentType": component, "count": len(order), "type": "SCALAR"},
            )
            kept = {"attributes": {"POSITION": position}, "indices": indices, "mode": 4}
            if "material" in primitive:
                if primitive["material"] not in worn:
                    worn.append(primitive["material"])
                kept["material"] = worn.index(primitive["material"])
            primitives.append(kept)
        out["meshes"].append({"name": mesh.get("name"), "primitives": primitives})
    out["materials"] = [{"name": js["materials"][index].get("name")} for index in worn]
    out["nodes"] = copy.deepcopy(js.get("nodes", []))
    out["scenes"] = copy.deepcopy(js.get("scenes", []))
    out["scene"] = js.get("scene", 0)
    out["buffers"] = [{"byteLength": len(payload) + (-len(payload) % 4)}]
    return glb_ktx2.glb_bytes(out, bytes(payload))


def triangles(blob, mesh_count):
    """Every rung-0 primitive's triangles as the bytes of their corners' positions, keyed by
    (mesh name, primitive).

    The equality the sim artifact is built to satisfy: a lost, moved, reordered or turned triangle
    breaks it, and how a document shares its vertices does not enter it.
    """
    js, binary = glb_ktx2.parse_glb(blob, "<glb>")
    return {
        (mesh.get("name") or mesh_index, index):
            _corners(js, binary, primitive, mesh.get("name")).tobytes()
        for mesh_index, mesh in enumerate(js["meshes"][:mesh_count])
        for index, primitive in enumerate(mesh["primitives"])
    }


def unclosed(blob):
    """`(mesh name, primitive, edges)` of every primitive with an edge that no other triangle runs back
    along, corner on corner to the last bit."""
    import numpy as np

    out = []
    for (name, index), corners in triangles(blob, None).items():
        # Two zeros are one place.
        places = np.frombuffer(corners, "<f4").reshape(-1, 3) + 0.0
        _, corner = np.unique(places, axis=0, return_inverse=True)
        first = corner.reshape(-1, 3)
        then = np.roll(first, -1, axis=1)
        side = (np.minimum(first, then) * (corner.max() + 1) + np.maximum(first, then)).reshape(-1)
        _, side = np.unique(side, return_inverse=True)
        runs = np.bincount(side.reshape(-1), np.sign(then - first).reshape(-1))
        if runs.any():
            out.append((name, index, int(np.count_nonzero(runs))))
    return out


# ── the certificate ──────────────────────────────────────────────────────────────────────────────

def filled(section):
    """The bytes of an array, up to the next whole 16."""
    blob = section.tobytes()
    return blob + bytes(-len(blob) % 16)


def sha256_bytes(blob):
    return hashlib.sha256(blob).hexdigest()


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def _finite(value):
    """A real number, and not a NaN or an infinity.

    NaN is why this is a function rather than a comparison. Every ordering test is False against it
    — `b <= a` included — so a NaN deviation slides through an ascending check that is written the
    obvious way, and `json.dumps` then emits a bare `NaN` token no strict reader will parse.
    """
    return isinstance(value, (int, float)) and not isinstance(value, bool) and math.isfinite(value)


def chain_failures(name, chain):
    """Every CONSTRUCTIVE law one chain row must satisfy, as named failures. Empty is the pass.

    ONE IMPLEMENTATION, TWO CALLERS. `certificate` refuses a row that breaks these when the trio is
    built; `coherence` re-applies them to the certificate ON DISK, because a hand-edited
    `deviation_mm`, a descending ladder or a bogus radius passes every hash the trio carries — the
    hashes cover the BINARIES, and the certificate is the file nobody was checking.
    """
    failures = []
    if not isinstance(chain, dict):
        failures.append(f"chain {name!r} is {type(chain).__name__}, not an object")
        return failures
    extra = sorted(set(chain) - {"radius_m", "rungs"})
    if extra:
        failures.append(
            f"chain {name!r} carries {', '.join(extra)}, which a chain row has no field for"
        )
    radius = chain.get("radius_m")
    if not _finite(radius) or radius <= 0.0:
        failures.append(f"chain {name!r} has radius_m {radius!r}, which is not a positive finite "
                        f"number of metres")
    rungs = chain.get("rungs")
    if not isinstance(rungs, list) or not rungs:
        failures.append(f"chain {name!r} has no rungs; a chain with none is not a row")
        return failures
    previous = None
    seen = set()
    for index, rung in enumerate(rungs):
        if not isinstance(rung, dict) or sorted(rung) != ["deviation_mm", "mesh"]:
            failures.append(f"chain {name!r} rung {index} is not a {{mesh, deviation_mm}} pair")
            continue
        if not isinstance(rung["mesh"], str) or not rung["mesh"]:
            failures.append(f"chain {name!r} rung {index} names no mesh")
        elif rung["mesh"] in seen:
            failures.append(f"chain {name!r} names rung mesh {rung['mesh']!r} twice")
        else:
            seen.add(rung["mesh"])
        deviation = rung["deviation_mm"]
        if not _finite(deviation) or deviation <= 0.0:
            failures.append(f"chain {name!r} rung {index} has deviation_mm {deviation!r}, which is "
                            f"not a positive finite number of millimetres")
        elif previous is not None and deviation <= previous:
            failures.append(
                f"chain {name!r} deviations do not strictly ascend: rung {index} is {deviation} "
                f"after {previous}. The runtime picks a level by comparing a derived distance "
                f"against the next one, and an unordered ladder makes that comparison meaningless"
            )
        elif previous is None or deviation > previous:
            previous = deviation
    return failures


def certificate(view_sha, sim_sha, edges_sha, mesh_count, chains, years):
    """The fields, in a fixed order, every chain row satisfying `chain_failures`. `years` is each year's
    row: the `sources` the game says it is made from, the hash of each of its files, and where the blocks of
    its picture lie."""
    ordered = {}
    for name in sorted(chains):
        rungs = chains[name]["rungs"]
        if not rungs:
            continue
        row = {
            "radius_m": chains[name]["radius_m"],
            "rungs": [{"mesh": rung["mesh"], "deviation_mm": rung["deviation_mm"]}
                      for rung in rungs],
        }
        failures = chain_failures(name, row)
        if failures:
            raise TrioError("; ".join(failures))
        ordered[name] = row
    return {
        "view_glb_sha": view_sha,
        "sim_glb_sha": sim_sha,
        "edges_sha": edges_sha,
        "mesh_count": mesh_count,
        "chains": ordered,
        "years": {year: years[year] for year in sorted(years)},
    }


def certificate_bytes(cert):
    """The certificate's one serialization. `allow_nan=False` refuses to WRITE a bare `NaN` or
    `Infinity` token, which is JavaScript and not JSON — a reader that rejects it would be right,
    and one that accepts it would read a distance nothing can compare."""
    return (json.dumps(cert, indent=2, sort_keys=False, allow_nan=False) + "\n").encode()


def coherence(cert, view_blob, sim_blob, edges_blob, by_year, source_mesh_count=None):
    """Every claim the certificate makes about the bytes beside it, as a list of named failures; `by_year` as
    `publish` takes it.

    HASH-LOUD, and that is what makes the staged publish safe: binaries land first and the
    certificate last, so an interrupted publish leaves a certificate whose `view_glb_sha` names
    bytes that are no longer there, and this says so.

    AND THE CERTIFICATE'S OWN BODY, which the hashes do not reach: they cover the BINARIES, so
    an edited `deviation_mm`, a ladder that descends, a radius that is not a number, or a chain key
    naming a primitive the scene does not hold all read as a certified trio. What is re-applied here
    is every CONSTRUCTIVE law — shape, ordering, key form, coverage — and none of the measurements:
    those take Blender, and `build.py verify` holds them against the source.
    """
    failures = []
    missing = [field for field in CERTIFICATE_FIELDS if field not in cert]
    extra = [field for field in cert if field not in CERTIFICATE_FIELDS]
    if missing:
        failures.append(f"the certificate has no {', '.join(missing)}")
    if extra:
        failures.append(f"the certificate carries {', '.join(extra)}, which is not one of its "
                        f"fields")
    if missing:
        return failures
    for field, blob, what in (("view_glb_sha", view_blob, "view"),
                              ("sim_glb_sha", sim_blob, "sim"),
                              ("edges_sha", edges_blob, "edge")):
        actual = sha256_bytes(blob)
        if cert[field] != actual:
            failures.append(
                f"{field} is {cert[field]!r} and the {what} artifact hashes to {actual!r} — the "
                f"trio is incoherent, which is what an interrupted publish looks like"
            )
    rows = cert["years"]
    if not isinstance(rows, dict) or not all(isinstance(row, dict) for row in rows.values()):
        failures.append("years is not an object of one object a year")
        return failures
    for year in sorted(set(rows) | set(by_year)):
        for what, suffix in YEAR_SUFFIXES.items():
            recorded = rows.get(year, {}).get(what + "_sha")
            blob = by_year.get(year, {}).get(what)
            actual = None if blob is None else sha256_bytes(blob)
            if recorded != actual or recorded is None:
                failures.append(f"the certificate records {recorded!r} for the {suffix} of {year}, and the "
                                f"one beside it hashes to {actual!r}")
    if source_mesh_count is not None and cert["mesh_count"] != source_mesh_count:
        failures.append(
            f"mesh_count is {cert['mesh_count']} and the source produces {source_mesh_count} mesh"
            f"(es) — the certificate does not cover this model"
        )
    try:
        view_js, _ = glb_ktx2.parse_glb(view_blob, "<view>")
    except SystemExit as error:
        failures.append(f"the view artifact cannot be read: {error}")
        return failures
    if not isinstance(cert["mesh_count"], int) or isinstance(cert["mesh_count"], bool) \
            or not 0 <= cert["mesh_count"] <= len(view_js.get("meshes", [])):
        failures.append(
            f"mesh_count is {cert['mesh_count']!r} and the view artifact holds "
            f"{len(view_js.get('meshes', []))} mesh(es)"
        )
        return failures
    if not isinstance(cert["chains"], dict):
        failures.append("chains is not an object")
        return failures

    misshapen = [text for name in sorted(cert["chains"])
                 for text in chain_failures(name, cert["chains"][name])]
    failures += misshapen

    source = {mesh.get("name"): mesh for mesh in view_js.get("meshes", [])[:cert["mesh_count"]]}
    for name in sorted(cert["chains"]):
        mesh_name, _, index = name.rpartition("#")
        if not mesh_name or not index.isdigit():
            failures.append(
                f"chain key {name!r} is not `<meshName>#<primitiveIndex>`, which is the only form "
                f"a consumer can resolve against the scene"
            )
        elif mesh_name not in source:
            failures.append(
                f"chain key {name!r} names mesh {mesh_name!r}, which is not one of the "
                f"{cert['mesh_count']} the certificate declares are the source's"
            )
        elif int(index) >= len(source[mesh_name]["primitives"]):
            failures.append(
                f"chain key {name!r} names primitive {index} of a mesh that has "
                f"{len(source[mesh_name]['primitives'])}"
            )

    if misshapen:
        return failures
    # COVERAGE, BOTH WAYS. A rung record no chain names is geometry that ships and is never
    # selected; a chain naming a record the file does not hold is a ladder with a hole in it.
    held = {mesh.get("name") for mesh in view_js.get("meshes", [])[cert["mesh_count"]:]}
    named = {rung["mesh"] for chain in cert["chains"].values() for rung in chain["rungs"]}
    for missing_name in sorted(named - held):
        failures.append(
            f"a chain names rung mesh {missing_name!r}, which the view artifact does not hold"
        )
    for orphan in sorted(name for name in held - named if name is not None):
        failures.append(
            f"the view artifact holds rung mesh {orphan!r}, which no chain names — it ships and "
            f"nothing can select it"
        )
    for node in view_js.get("nodes", []):
        if node.get("mesh", 0) >= cert["mesh_count"]:
            failures.append(
                f"node {node.get('name')!r} references mesh {node['mesh']}, at or past the "
                f"{cert['mesh_count']} the certificate declares are the source's"
            )
    return failures


# ── the staged publish ───────────────────────────────────────────────────────────────────────────

def paths(glb):
    """The paths of the view, the sim and the edge artifact and the certificate, derived from the tracked
    model's own."""
    stem = glb[:-len(".glb")] if glb.endswith(".glb") else glb
    return glb, stem + SIM_SUFFIX, stem + EDGES_SUFFIX, stem + CERTIFICATE_SUFFIX


def year_path(glb, year, what):
    """Where `what`, a key of `YEAR_SUFFIXES`, of `year` stands beside the tracked model."""
    return f"{glb[:-len('.glb')]}.{year}{YEAR_SUFFIXES[what]}"


def read_years(glb):
    """What stands beside the tracked model for each year: `{year: {what: its bytes}}`."""
    by_year = {}
    for what, suffix in YEAR_SUFFIXES.items():
        before = len(year_path(glb, "", what)) - len(suffix)
        for path in sorted(glob.glob(year_path(glob.escape(glb), "*", what))):
            with open(path, "rb") as handle:
                by_year.setdefault(path[before:-len(suffix)], {})[what] = handle.read()
    return by_year


def _land(path, blob):
    """One file at its tracked path, by a rename within its own directory."""
    directory = os.path.dirname(path) or "."
    handle, staging = tempfile.mkstemp(prefix="." + os.path.basename(path) + ".", dir=directory)
    try:
        with os.fdopen(handle, "wb") as target:
            target.write(blob)
        mask = os.umask(0)
        os.umask(mask)
        os.chmod(staging, 0o666 & ~mask)
        os.replace(staging, path)
    except BaseException:
        if os.path.exists(staging):
            os.remove(staging)
        raise


def publish(glb, view_blob, sim_blob, edges_blob, by_year, cert, after_binaries=None):
    """The artifacts and those of each year (`{year: {what: its bytes}}`), binaries first and the
    certificate last; those of a year the tank no longer has go. Returns `paths`.

    `after_binaries` is called once every binary has landed and before the certificate does — the
    seam an interruption test opens, and the only reason this parameter exists.
    """
    view_path, sim_path, edges_path, cert_path = paths(glb)
    _land(view_path, view_blob)
    _land(sim_path, sim_blob)
    _land(edges_path, edges_blob)
    for year, made in read_years(glb).items():
        for what in made if year not in by_year else ():
            os.remove(year_path(glb, year, what))
    for year, made in by_year.items():
        for what, blob in made.items():
            _land(year_path(glb, year, what), blob)
    if after_binaries is not None:
        after_binaries()
    _land(cert_path, certificate_bytes(cert))
    return view_path, sim_path, edges_path, cert_path
