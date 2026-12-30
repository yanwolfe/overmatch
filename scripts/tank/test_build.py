"""The tank build's own laws, on synthetic documents and on the shipped trio.

    python3 scripts/tank/test_build.py

DOCUMENT SURGERY, not a build. Everything here is what `scripts/tank/trio.py` assembles and takes
apart, so the suite runs in seconds and every gate is exercised by MUTATING the thing it gates on
rather than by asserting a happy path twice. One case needs the pinned toolchain and says so: the
claim that a coherent trio REACHES the door is a claim about a stage that then runs.

The fixtures are cut by `document`, which writes real glbs through the derivation's own writer: a
tank-shaped scene with a multi-primitive mesh, a mesh eight nodes share, and two meshes holding one
geometry. A law proven on a document only this suite can make is a law about nothing.
"""

import glob
import json
import os
import shutil
import sys
import tempfile
import unittest
import unittest.mock

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "lod"))
# Last: `scripts/prop` has a `build` of its own.
sys.path.append(os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "prop"))

import build  # noqa: E402
import glb_ktx2  # noqa: E402
import measure  # noqa: E402
import ron  # noqa: E402
import toolchain  # noqa: E402
import trio as TRIO  # noqa: E402

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
TIGER = os.path.join(ROOT, "assets", "tiger_1", "tiger_1.glb")


# ── fixtures ─────────────────────────────────────────────────────────────────────────────────────

#: A substance registry in `assets/materials/materials.ron`'s shape: the three keys `document`'s
#: primitives wear, and a witness no primitive wears. Fixture data: the rows carry numbers the bake
#: reads nothing of.
REGISTRY = b"""\
// Fixture data: the registry's shape.
(
    substances: {
        "RHA": Hard(
            resistance: Reference,
            visual: "fixture",
            debris_half_angle_deg: (26.2, Unknown("fixture")),
            facts: None,
        ),
        "Rubber": Hard(
            resistance: Effective((120.0, Unknown("fixture factor"))),
            visual: "fixture",
            debris_half_angle_deg: (26.2, Unknown("fixture")),
            facts: None,
        ),
        "Ammunition": Hard(
            resistance: Effective((400.0, Unknown("fixture"))),
            visual: "fixture",
            debris_half_angle_deg: (26.2, Unknown("fixture")),
            facts: None,
        ),
        "Flesh": Witness,
    },
)
"""


def write_layout(root, stem):
    """`<root>/<stem>/<stem>.{blend,tank.ron}` beside `<root>/materials/materials.{blend,ron}` — the
    asset layout `asset_door.registry_of` derives from — the registry the fixture one and the rest
    a few placeholder bytes."""
    for parts, payload in (
        ((stem, stem + ".blend"), b"BLENDER-FI"),
        ((stem, stem + ".tank.ron"), b"TankSheet()"),
        (("materials", "materials.blend"), b"BLENDER-MATERIALS"),
        (("materials", "materials.ron"), REGISTRY),
    ):
        path = os.path.join(root, *parts)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as handle:
            handle.write(payload)

def _box(scale=1.0, shift=0.0):
    """A closed box as (positions, triangles): twelve triangles over eight corners."""
    corners = np.array([
        (x, y, z) for x in (-1.0, 1.0) for y in (-1.0, 1.0) for z in (-1.0, 1.0)
    ], dtype=np.float32) * scale + shift
    faces = np.array([
        (0, 1, 3), (0, 3, 2), (4, 7, 5), (4, 6, 7), (0, 4, 5), (0, 5, 1),
        (2, 3, 7), (2, 7, 6), (0, 2, 6), (0, 6, 4), (1, 5, 7), (3, 1, 7),
    ], dtype=np.uint32)
    return corners, faces


class Writer:
    """Accessors appended to one buffer, the way the exporter writes them: one tightly packed
    bufferView each, no stride, no shared views. `backwards` stores each primitive's vertices in the
    other order, under the same triangles."""

    def __init__(self, backwards=False):
        self.backwards = backwards
        self.js = {"asset": {"version": "2.0", "generator": "test"}, "accessors": [],
                   "bufferViews": [], "meshes": [], "nodes": [], "materials": []}
        self.bin = bytearray()

    def accessor(self, array, kind, component, target):
        payload = np.ascontiguousarray(array).tobytes()
        self.bin += b"\0" * (-len(self.bin) % 4)
        self.js["bufferViews"].append({
            "buffer": 0, "byteOffset": len(self.bin), "byteLength": len(payload), "target": target,
        })
        self.bin += payload
        accessor = {
            "bufferView": len(self.js["bufferViews"]) - 1, "componentType": component,
            "count": int(len(array)), "type": kind,
        }
        if kind == "VEC3" and component == 5126:
            accessor["min"] = [float(v) for v in array.min(axis=0)]
            accessor["max"] = [float(v) for v in array.max(axis=0)]
        self.js["accessors"].append(accessor)
        return len(self.js["accessors"]) - 1

    def primitive(self, positions, faces, material=None, extras=True):
        corners = positions[faces.reshape(-1)]
        indices = np.arange(len(corners), dtype=np.uint32)
        if self.backwards:
            corners, indices = corners[::-1], indices[::-1]
        attributes = {
            "POSITION": self.accessor(corners, "VEC3", 5126, 34962),
            "NORMAL": self.accessor(
                np.tile(np.array([[0.0, 1.0, 0.0]], dtype=np.float32), (len(corners), 1)),
                "VEC3", 5126, 34962,
            ),
        }
        if extras:
            attributes["TEXCOORD_0"] = self.accessor(
                np.zeros((len(corners), 2), dtype=np.float32), "VEC2", 5126, 34962)
            attributes["TANGENT"] = self.accessor(
                np.tile(np.array([[1.0, 0.0, 0.0, 1.0]], dtype=np.float32), (len(corners), 1)),
                "VEC4", 5126, 34962)
        primitive = {"attributes": attributes,
                     "indices": self.accessor(indices, "SCALAR", 5125, 34963), "mode": 4}
        if material is not None:
            primitive["material"] = material
        return primitive

    def mesh(self, name, primitives):
        self.js["meshes"].append({"name": name, "primitives": primitives})
        return len(self.js["meshes"]) - 1

    def node(self, name, mesh, translation=(0.0, 0.0, 0.0)):
        self.js["nodes"].append({"name": name, "mesh": mesh,
                                 "translation": [float(v) for v in translation]})
        return len(self.js["nodes"]) - 1

    def bytes(self):
        self.js["buffers"] = [{"byteLength": len(self.bin) + (-len(self.bin) % 4)}]
        self.js["scenes"] = [{"nodes": list(range(len(self.js["nodes"])))}]
        self.js["scene"] = 0
        return glb_ktx2.glb_bytes(self.js, bytes(self.bin))


def document(backwards=False):
    """A tank-shaped candidate: a two-primitive hull, a wheel eight nodes share, and two ammo boxes
    of one geometry."""
    writer = Writer(backwards)
    writer.js["materials"] = [{"name": "RHA"}, {"name": "Rubber"}, {"name": "Ammunition"}]
    hull, hull_faces = _box(2.0)
    decor, decor_faces = _box(0.5, 3.0)
    writer.mesh("Hull", [writer.primitive(hull, hull_faces, 0),
                         writer.primitive(decor, decor_faces, 1)])
    wheel, wheel_faces = _box(0.4, -2.0)
    writer.mesh("Wheel_L", [writer.primitive(wheel, wheel_faces, 1)])
    ammo, ammo_faces = _box(0.25, 7.0)
    writer.mesh("Ammo_0", [writer.primitive(ammo, ammo_faces, 2)])
    writer.mesh("Ammo_1", [writer.primitive(ammo, ammo_faces, 2)])
    writer.node("Hull", 0)
    for index in range(8):
        writer.node("Wheel_L_{}".format(index), 1, (float(index), 0.0, 0.0))
    writer.node("Ammo_0", 2)
    writer.node("Ammo_1", 3)
    return writer.bytes()


def rung(scale=1.0):
    """A single-mesh, single-primitive glb of the shape `write_level_glb` exports."""
    writer = Writer()
    positions, faces = _box(scale)
    writer.mesh("LOD1_deadbeef", [writer.primitive(positions, faces)])
    writer.node("LOD1_deadbeef", 0)
    return writer.bytes()


def parsed(blob):
    return glb_ktx2.parse_glb(blob, "<test>")


def far_shapes_made():
    """What `far_shapes.py` leaves for `document`: `(its list, its directory)`, with a far shape for
    each of the document's primitives."""
    directory = tempfile.mkdtemp(prefix="trio-assemble-")
    shapes = {}
    for index, row in enumerate(TRIO.census(*parsed(document()))):
        glb = f"{index}.glb"
        with open(os.path.join(directory, glb), "wb") as handle:
            handle.write(rung(0.9 - 0.01 * index))
        shapes[row["chain"]] = {"glb": glb, "deviation_mm": 3.9, "radius_m": 1.0 + index}
    return shapes, directory


#: What is made for a year, for a case that reads none of it.
YEARS = {"1944": {"open": b"open sky", "seams": b"seams"}}
def seams_along(height):
    """The seams and drips of a tank with one seam, along x at `height` on its hull."""
    corners = _box()[0][_box()[1]].astype(np.float64)
    ends = np.array([[[-0.5, height, 1.0], [0.5, height, 1.0]]])
    return build.seams.table(ends, np.zeros(1, int), np.zeros(0, build.seams.DRIP), [corners, corners], np.zeros(3))


#: An edge table, for a case that reads no edge of it.
EDGES = b"edges"


def certificate_over(view_blob, rungs, chains=None):
    """A coherent trio built from a candidate and a rung list, for a case that then breaks one."""
    embedded, mesh_count = TRIO.embed_rungs(view_blob, rungs)
    sim = TRIO.sim_bytes(embedded, mesh_count)
    chains = chains if chains is not None else {
        "Hull#0": {"radius_m": 2.0,
                   "rungs": [{"mesh": name, "deviation_mm": 3.9 * (index + 1)}
                             for index, (name, _) in enumerate(rungs)]},
    }
    cert = TRIO.certificate(TRIO.sha256_bytes(embedded), TRIO.sha256_bytes(sim),
                            TRIO.sha256_bytes(EDGES), mesh_count, chains,
                            {year: {what + "_sha": TRIO.sha256_bytes(blob) for what, blob in made.items()}
                             for year, made in YEARS.items()})
    return embedded, sim, cert


# ── the census ───────────────────────────────────────────────────────────────────────────────────

class CensusLaw(unittest.TestCase):
    """The seam is the PRIMITIVE (ADR 0035)."""

    def setUp(self):
        self.js, self.bin = parsed(document())
        self.rows = TRIO.census(self.js, self.bin)

    def test_every_primitive_is_addressed_including_a_multi_primitive_mesh(self):
        self.assertEqual([row["chain"] for row in self.rows],
                         ["Hull#0", "Hull#1", "Wheel_L#0", "Ammo_0#0", "Ammo_1#0"])
        self.assertEqual([row for row in self.rows if "refusal" in row], [])

    def test_a_mesh_eight_nodes_share_is_one_chain(self):
        wheel = [row for row in self.rows if row["chain"] == "Wheel_L#0"]
        self.assertEqual(len(wheel), 1)
        self.assertEqual(wheel[0]["nodes"], 8)

    def test_duplicate_mesh_names_refuse(self):
        self.js["meshes"][3]["name"] = "Ammo_0"
        with self.assertRaises(TRIO.TrioError) as refusal:
            TRIO.census(self.js, self.bin)
        self.assertIn("Ammo_0", str(refusal.exception))

    def test_a_primitive_this_lane_cannot_certify_carries_its_refusal_and_no_digest(self):
        self.js["meshes"][1]["primitives"][0]["attributes"].pop("TEXCOORD_0")
        rows = TRIO.census(self.js, self.bin)
        wheel = next(row for row in rows if row["chain"] == "Wheel_L#0")
        self.assertIn("missing-attribute", wheel["refusal"])
        self.assertNotIn("digest", wheel)


class ShippedCensus(unittest.TestCase):
    """Every shipped tank, over the DOOR-OWNED PREFIX of its view artifact: its rung records are
    meshes too, and the source census is what `strip_rungs` returns."""

    def test_every_shipped_primitive_can_have_a_far_shape(self):
        """But a compartment's: nothing draws it, so it carries no texture coordinates."""
        for cert_path in sorted(glob.glob(os.path.join(ROOT, "assets", "*", "*.lod.json"))):
            with self.subTest(os.path.basename(cert_path)):
                with open(cert_path, encoding="utf-8") as handle:
                    certified = json.load(handle)["mesh_count"]
                view_path = cert_path.replace(".lod.json", ".glb")
                with open(view_path, "rb") as handle:
                    blob = TRIO.strip_rungs(handle.read(), certified)
                js, binary = measure.glb_chunks_from_bytes(blob, view_path)
                rows = TRIO.census(js, binary)
                self.assertEqual(len(js["meshes"]), certified,
                                 "the stripped prefix is the certified source")
                self.assertEqual(
                    len(rows), sum(len(mesh["primitives"]) for mesh in js["meshes"]),
                    "the census holds one row per primitive of every mesh",
                )
                with open(cert_path.replace(".lod.json", ".tank.ron"), encoding="utf-8") as handle:
                    compartments = ron.parse(handle.read())["shared"]["compartments"]
                undrawn = {js["meshes"][node["mesh"]]["name"] for node in js["nodes"]
                           if node["name"] in compartments}
                self.assertEqual([row["chain"] for row in rows if "refusal" in row
                                  and row["chain"].rsplit("#", 1)[0] not in undrawn], [])


# ── embedding and stripping ──────────────────────────────────────────────────────────────────────

class EmbedLaw(unittest.TestCase):
    """Rung records are APPENDED, so the door-owned prefix survives byte for byte."""

    def setUp(self):
        self.view = document()

    def test_strip_returns_the_candidate_byte_for_byte(self):
        embedded, mesh_count = TRIO.embed_rungs(self.view, [("Hull#0_LOD1", rung(0.9)),
                                                            ("Hull#0_LOD2", rung(0.8))])
        self.assertEqual(mesh_count, 4)
        self.assertEqual(TRIO.strip_rungs(embedded, mesh_count), self.view)

    def test_a_rung_record_wears_no_material(self):
        embedded, mesh_count = TRIO.embed_rungs(self.view, [("Hull#0_LOD1", rung())])
        js, _ = parsed(embedded)
        self.assertNotIn("material", js["meshes"][mesh_count]["primitives"][0])

    def test_the_packing_is_a_function_of_the_rung_list_alone(self):
        rungs = [("Hull#0_LOD1", rung(0.9)), ("Hull#0_LOD2", rung(0.8))]
        first, _ = TRIO.embed_rungs(self.view, rungs)
        second, _ = TRIO.embed_rungs(self.view, list(rungs))
        self.assertEqual(first, second)
        other, _ = TRIO.embed_rungs(self.view, rungs[::-1])
        self.assertNotEqual(first, other, "a different order is different bytes, deliberately")

    def test_a_scene_node_reaching_into_the_rung_range_refuses(self):
        embedded, mesh_count = TRIO.embed_rungs(self.view, [("Hull#0_LOD1", rung())])
        js, binary = parsed(embedded)
        js["nodes"][0]["mesh"] = mesh_count
        with self.assertRaises(TRIO.TrioError) as refusal:
            TRIO.strip_rungs(glb_ktx2.glb_bytes(js, binary), mesh_count)
        self.assertIn("rung record", str(refusal.exception))

    def test_a_rung_that_is_not_one_mesh_of_one_primitive_refuses(self):
        with self.assertRaises(TRIO.TrioError):
            TRIO.embed_rungs(self.view, [("Hull#0_LOD1", document())])


# ── the sim artifact ─────────────────────────────────────────────────────────────────────────────

class SimLaw(unittest.TestCase):
    """The certified view artifact's near triangles, whatever else that one stores."""

    def setUp(self):
        self.view, self.mesh_count = TRIO.embed_rungs(document(), [("Hull#0_LOD1", rung(0.9))])
        self.sim = TRIO.sim_bytes(self.view, self.mesh_count)

    def test_the_triangles_are_the_ones_the_document_was_built_from(self):
        """Held to the fixture's own corners: both files are read by one function, so comparing them
        with each other would pass whatever that function did to both."""
        found = TRIO.triangles(self.sim, self.mesh_count)
        for key, box in {("Hull", 0): _box(2.0), ("Hull", 1): _box(0.5, 3.0),
                         ("Wheel_L", 0): _box(0.4, -2.0), ("Ammo_0", 0): _box(0.25, 7.0),
                         ("Ammo_1", 0): _box(0.25, 7.0)}.items():
            corners, faces = box
            self.assertEqual(found.pop(key), corners[faces.reshape(-1)].tobytes(), key)
        self.assertEqual(found, {})
        self.assertEqual(TRIO.triangles(self.view, self.mesh_count),
                         TRIO.triangles(self.sim, self.mesh_count))

    def test_a_lost_moved_turned_or_reordered_triangle_separates_the_two_sides(self):
        """The armour's shells are proven on the view artifact alone; this comparison is what carries
        the proof to the file a start reads."""
        def lost(js, _binary, primitive):
            js["accessors"][primitive["indices"]]["count"] -= 3

        def moved(js, binary, primitive):
            at = js["bufferViews"][js["accessors"][
                primitive["attributes"]["POSITION"]]["bufferView"]]["byteOffset"]
            binary[at] = (binary[at] + 1) % 256

        def turned(js, binary, primitive):
            at = js["bufferViews"][js["accessors"][primitive["indices"]]["bufferView"]]["byteOffset"]
            binary[at:at + 8] = binary[at + 4:at + 8] + binary[at:at + 4]

        def reordered(js, binary, primitive):
            at = js["bufferViews"][js["accessors"][primitive["indices"]]["bufferView"]]["byteOffset"]
            binary[at:at + 24] = binary[at + 12:at + 24] + binary[at:at + 12]

        for change in (lost, moved, turned, reordered):
            with self.subTest(change.__name__):
                js, binary = parsed(self.view)
                binary = bytearray(binary)
                change(js, binary, js["meshes"][0]["primitives"][0])
                self.assertNotEqual(
                    TRIO.triangles(glb_ktx2.glb_bytes(js, bytes(binary)), self.mesh_count),
                    TRIO.triangles(self.sim, self.mesh_count),
                )

    def test_how_the_view_stores_and_paints_its_triangles_moves_no_byte(self):
        """The handshake digests the sim artifact, so a byte moved here parts every client from every
        server."""
        js, binary = parsed(document(backwards=True))
        js["asset"]["generator"] = "a later exporter"
        last = len(js["materials"])
        js["materials"] = [{"name": "Unworn"}] + [
            {**material, "pbrMetallicRoughness": {"roughnessFactor": 0.4}}
            for material in reversed(js["materials"])]
        for mesh in js["meshes"]:
            for primitive in mesh["primitives"]:
                primitive["material"] = last - primitive["material"]
        other, count = TRIO.embed_rungs(
            glb_ktx2.glb_bytes(js, bytes(binary)), [("Hull#0_LOD1", rung(0.9))])
        self.assertEqual(TRIO.sim_bytes(other, count), self.sim)

    def test_only_positions_survive_each_stored_once(self):
        js, binary = parsed(self.sim)
        for absent in ("images", "textures", "samplers", "extensionsUsed", "extensionsRequired"):
            self.assertNotIn(absent, js)
        for mesh in js["meshes"]:
            for primitive in mesh["primitives"]:
                self.assertEqual(list(primitive["attributes"]), ["POSITION"])
                points = measure._accessor(js, binary, primitive["attributes"]["POSITION"])
                self.assertEqual(len(np.unique(points, axis=0)), len(points))

    def test_a_material_is_a_name_and_membership_is_kept(self):
        js, _ = parsed(self.sim)
        self.assertEqual(js["materials"], [{"name": "RHA"}, {"name": "Rubber"},
                                           {"name": "Ammunition"}])
        self.assertEqual(js["meshes"][0]["primitives"][0]["material"], 0)
        self.assertEqual(js["meshes"][0]["primitives"][1]["material"], 1)

    def test_no_rung_record_survives(self):
        js, _ = parsed(self.sim)
        self.assertEqual(len(js["meshes"]), self.mesh_count)


# ── the certificate ──────────────────────────────────────────────────────────────────────────────

class CertificateLaw(unittest.TestCase):
    """Every claim of the certificate is held against the bytes beside it."""

    def setUp(self):
        self.rungs = [("Hull#0_LOD1", rung(0.9)), ("Hull#0_LOD2", rung(0.8))]
        self.view, self.sim, self.cert = certificate_over(document(), self.rungs)

    def test_the_schema_is_exactly_its_fields(self):
        self.assertEqual(list(self.cert), list(TRIO.CERTIFICATE_FIELDS))

    def test_a_coherent_trio_has_no_failures(self):
        self.assertEqual(
            TRIO.coherence(self.cert, self.view, self.sim, EDGES, YEARS,
                           source_mesh_count=self.cert["mesh_count"]),
            [],
        )

    def test_deviations_must_strictly_ascend(self):
        with self.assertRaises(TRIO.TrioError):
            TRIO.certificate("v", "s", "e", 1, {"Hull#0": {"radius_m": 1.0, "rungs": [
                {"mesh": "a", "deviation_mm": 4.0}, {"mesh": "b", "deviation_mm": 4.0},
            ]}}, {})

    def test_a_chain_with_no_rungs_is_not_a_row(self):
        cert = TRIO.certificate("v", "s", "e", 1, {"Hull#0": {"radius_m": 1.0, "rungs": []}}, {})
        self.assertEqual(cert["chains"], {})

    def test_a_field_outside_the_schema_is_refused(self):
        self.cert["schema_version"] = 2
        self.assertIn("schema_version", " ".join(TRIO.coherence(self.cert, self.view, self.sim, EDGES, YEARS)))

    def test_each_of_the_three_hashes_is_detected_when_tampered(self):
        for field in ("view_glb_sha", "sim_glb_sha", "edges_sha"):
            with self.subTest(field=field):
                tampered = dict(self.cert, **{field: "0" * 64})
                failures = TRIO.coherence(tampered, self.view, self.sim, EDGES, YEARS)
                self.assertTrue(any(field in text for text in failures), failures)

    def test_a_year_s_file_that_is_not_the_certified_one_is_detected(self):
        """The start reads each by the year's row, so the two have to name each other: a file with no row
        would ship unread, a row with none would stop the start."""
        self.assertTrue(TRIO.coherence(dict(self.cert, years={"1944": None}), self.view, self.sim, EDGES, {}))
        for what, suffix in TRIO.YEAR_SUFFIXES.items():
            for name, by_year in (("other bytes", {"1944": dict(YEARS["1944"], **{what: b"others"})}),
                                  ("none", {"1944": {kept: blob for kept, blob in YEARS["1944"].items()
                                                     if kept != what}}),
                                  ("one without a row", dict(YEARS, **{"1945": {what: b"another"}}))):
                with self.subTest(name, what=what):
                    failures = TRIO.coherence(self.cert, self.view, self.sim, EDGES, by_year)
                    self.assertTrue(any(suffix in text for text in failures), failures)

    def test_a_moved_binary_is_detected_even_when_the_certificate_is_untouched(self):
        moved = bytearray(self.view)
        moved[-1] = (moved[-1] + 1) % 256
        failures = TRIO.coherence(self.cert, bytes(moved), self.sim, EDGES, YEARS)
        self.assertTrue(any("view_glb_sha" in text for text in failures), failures)

    def test_mesh_count_fires_when_the_source_grows_a_mesh(self):
        failures = TRIO.coherence(
            self.cert, self.view, self.sim, EDGES, YEARS, source_mesh_count=self.cert["mesh_count"] + 1,
        )
        self.assertTrue(any("mesh_count" in text for text in failures), failures)

    def test_a_chain_naming_a_rung_the_view_does_not_hold_is_detected(self):
        self.cert["chains"]["Hull#0"]["rungs"][0]["mesh"] = "Hull#0_LOD9"
        failures = TRIO.coherence(self.cert, self.view, self.sim, EDGES, YEARS)
        self.assertTrue(any("Hull#0_LOD9" in text for text in failures), failures)

    def test_a_node_reaching_into_the_rung_range_is_detected(self):
        js, binary = parsed(self.view)
        js["nodes"][0]["mesh"] = self.cert["mesh_count"]
        moved = glb_ktx2.glb_bytes(js, binary)
        cert = dict(self.cert, view_glb_sha=TRIO.sha256_bytes(moved))
        failures = TRIO.coherence(cert, moved, self.sim, EDGES, YEARS)
        self.assertTrue(any("the certificate declares" in text for text in failures), failures)


# ── the certificate's own body, on the verifying side ────────────────────────────────────────────

class CertificateBodyLaw(unittest.TestCase):
    """What `coherence` says about the certificate FILE, not about the binaries it hashes.

    The two artifact hashes cover the bytes beside the certificate; nothing covered the certificate
    itself, so an edited deviation, a descending ladder or a chain key naming no primitive read as a
    certified trio. Every case here tampers with exactly one of those and demands it be seen.
    """

    def setUp(self):
        self.rungs = [("Hull#0_LOD1", rung(0.9)), ("Hull#0_LOD2", rung(0.8))]
        self.view, self.sim, self.cert = certificate_over(document(), self.rungs)

    def failures(self, mutate):
        cert = json.loads(json.dumps(self.cert))
        mutate(cert)
        return TRIO.coherence(cert, self.view, self.sim, EDGES, YEARS)

    def test_the_untampered_certificate_passes(self):
        self.assertEqual(TRIO.coherence(self.cert, self.view, self.sim, EDGES, YEARS), [])

    def test_an_edited_deviation_that_breaks_the_order_is_seen(self):
        found = self.failures(
            lambda cert: cert["chains"]["Hull#0"]["rungs"][1].__setitem__("deviation_mm", 1.0)
        )
        self.assertTrue(any("strictly ascend" in text for text in found), found)

    def test_two_equal_deviations_are_not_ascending(self):
        first = self.cert["chains"]["Hull#0"]["rungs"][0]["deviation_mm"]
        found = self.failures(
            lambda cert: cert["chains"]["Hull#0"]["rungs"][1].__setitem__("deviation_mm", first)
        )
        self.assertTrue(any("strictly ascend" in text for text in found), found)

    def test_a_non_finite_deviation_is_seen_rather_than_slipping_past_the_order_test(self):
        for value in (float("nan"), float("inf"), -1.0, 0.0, "3.9", None):
            with self.subTest(value=value):
                found = self.failures(
                    lambda cert, v=value: cert["chains"]["Hull#0"]["rungs"][0].__setitem__(
                        "deviation_mm", v)
                )
                self.assertTrue(any("deviation_mm" in text for text in found), (value, found))

    def test_a_radius_that_is_not_a_positive_finite_number_is_seen(self):
        for value in (0.0, -1.0, float("nan"), float("inf"), "2.0", None):
            with self.subTest(value=value):
                found = self.failures(
                    lambda cert, v=value: cert["chains"]["Hull#0"].__setitem__("radius_m", v)
                )
                self.assertTrue(any("radius_m" in text for text in found), (value, found))

    def test_a_chain_key_that_is_not_meshname_hash_index_is_seen(self):
        for key in ("Hull", "Hull#", "#0", "Hull#x", "Hull#-1"):
            with self.subTest(key=key):
                found = self.failures(
                    lambda cert, k=key: cert["chains"].__setitem__(k, cert["chains"].pop("Hull#0"))
                )
                self.assertTrue(any("chain key" in text for text in found), (key, found))

    def test_a_chain_key_naming_a_mesh_the_source_does_not_hold_is_seen(self):
        found = self.failures(
            lambda cert: cert["chains"].__setitem__("Turret#0", cert["chains"].pop("Hull#0"))
        )
        self.assertTrue(any("Turret" in text for text in found), found)

    def test_a_chain_key_naming_a_primitive_past_the_meshs_own_is_seen(self):
        found = self.failures(
            lambda cert: cert["chains"].__setitem__("Wheel_L#3", cert["chains"].pop("Hull#0"))
        )
        self.assertTrue(any("primitive 3" in text for text in found), found)

    def test_a_rung_record_no_chain_names_is_seen(self):
        found = self.failures(lambda cert: cert["chains"]["Hull#0"]["rungs"].pop())
        self.assertTrue(any("no chain names" in text for text in found), found)

    def test_a_chain_naming_one_rung_twice_is_seen(self):
        found = self.failures(
            lambda cert: cert["chains"]["Hull#0"]["rungs"].__setitem__(
                1, dict(cert["chains"]["Hull#0"]["rungs"][0]))
        )
        self.assertTrue(any("twice" in text for text in found), found)

    def test_a_misshapen_chain_is_named_and_never_read_on(self):
        for row in ([], {"radius_m": 2.0, "rungs": None}, {"radius_m": 2.0, "rungs": [[]]},
                    {"radius_m": 2.0, "rungs": [{"mesh": [], "deviation_mm": 1.0}]}):
            with self.subTest(row=row):
                found = self.failures(lambda cert, r=row: cert["chains"].__setitem__("Hull#0", r))
                self.assertTrue(any("'Hull#0'" in text for text in found), found)

    def test_a_chain_row_with_a_field_it_has_no_place_for_is_seen(self):
        found = self.failures(
            lambda cert: cert["chains"]["Hull#0"].__setitem__("switch_m", 60.4)
        )
        self.assertTrue(any("switch_m" in text for text in found), found)

    def test_a_non_finite_deviation_cannot_be_written_at_all(self):
        cert = json.loads(json.dumps(self.cert))
        cert["chains"]["Hull#0"]["rungs"][0]["deviation_mm"] = float("nan")
        with self.assertRaises(ValueError):
            TRIO.certificate_bytes(cert)

    def test_construction_refuses_what_verification_refuses(self):
        with self.assertRaises(TRIO.TrioError):
            TRIO.certificate("v", "s", "e", 1, {"Hull#0": {"radius_m": 1.0, "rungs": [
                {"mesh": "a", "deviation_mm": 4.0}, {"mesh": "b", "deviation_mm": float("nan")},
            ]}}, {})
        with self.assertRaises(TRIO.TrioError):
            TRIO.certificate("v", "s", "e", 1, {"Hull#0": {"radius_m": -1.0, "rungs": [
                {"mesh": "a", "deviation_mm": 4.0},
            ]}}, {})


# ── the staged publish ───────────────────────────────────────────────────────────────────────────

class PublishLaw(unittest.TestCase):
    """Binaries first, the certificate last — so an interruption is loud rather than silent."""

    def setUp(self):
        self.dir = tempfile.mkdtemp(prefix="trio-publish-")
        self.glb = os.path.join(self.dir, "testbed.glb")
        self.view, self.sim, self.cert = certificate_over(
            document(), [("Hull#0_LOD1", rung(0.9))]
        )

    def test_the_certificate_lands_after_the_binaries(self):
        order = []

        def watch():
            order.append(sorted(os.listdir(self.dir)))

        TRIO.publish(self.glb, self.view, self.sim, EDGES, YEARS, self.cert, after_binaries=watch)
        binaries = ["testbed.1944.open.ktx2", "testbed.1944.seams.bin", "testbed.edges.bin", "testbed.glb",
                    "testbed.sim.glb"]
        self.assertEqual(order, [binaries])
        self.assertEqual(sorted(os.listdir(self.dir)), sorted(binaries + ["testbed.lod.json"]))

    def test_the_files_of_a_year_the_tank_lost_go(self):
        both = {"1943": YEARS["1944"], **YEARS}
        TRIO.publish(self.glb, self.view, self.sim, EDGES, both, self.cert)
        self.assertEqual(TRIO.read_years(self.glb), both)
        TRIO.publish(self.glb, self.view, self.sim, EDGES, YEARS, self.cert)
        self.assertEqual(TRIO.read_years(self.glb), YEARS)

    def test_an_interrupted_publish_leaves_a_certificate_that_names_bytes_that_are_gone(self):
        TRIO.publish(self.glb, self.view, self.sim, EDGES, YEARS, self.cert)
        next_view, next_sim, next_cert = certificate_over(
            document(), [("Hull#0_LOD1", rung(0.7))]
        )
        self.assertNotEqual(next_view, self.view)

        class Interrupted(Exception):
            pass

        def interrupt():
            raise Interrupted

        with self.assertRaises(Interrupted):
            TRIO.publish(self.glb, next_view, next_sim, EDGES, YEARS, next_cert,
                         after_binaries=interrupt)
        _, sim_path, _, cert_path = TRIO.paths(self.glb)
        with open(self.glb, "rb") as handle:
            landed_view = handle.read()
        with open(sim_path, "rb") as handle:
            landed_sim = handle.read()
        with open(cert_path, encoding="utf-8") as handle:
            landed_cert = json.load(handle)
        self.assertEqual(landed_view, next_view, "the binaries landed")
        self.assertEqual(landed_cert, self.cert, "the certificate is the one from before")
        failures = TRIO.coherence(landed_cert, landed_view, landed_sim, EDGES, YEARS)
        self.assertTrue(any("view_glb_sha" in text for text in failures), failures)

    def test_the_paths_derive_from_the_tracked_model(self):
        self.assertEqual(
            TRIO.paths("/a/tiger_1.glb"),
            ("/a/tiger_1.glb", "/a/tiger_1.sim.glb", "/a/tiger_1.edges.bin", "/a/tiger_1.lod.json"),
        )


# ── verify's own rows ────────────────────────────────────────────────────────────────────────────

class VerifyRefusals(unittest.TestCase):
    """`build.py verify`'s findings about the trio alone, driven through `build.verify` over real bytes.

    The certificate and the sim artifact are answered BEFORE the door's chain is launched, which is
    what makes both drivable without a Blender, an encoder or a cargo build.
    """

    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="trio-verify-")
        self.dir = os.path.join(self.root, "testbed")
        self.blend = os.path.join(self.dir, "testbed.blend")
        self.spec = os.path.join(self.dir, "testbed.tank.ron")
        write_layout(self.root, "testbed")
        self.glb = os.path.join(self.dir, "testbed.glb")
        self.view, self.sim, self.cert = certificate_over(document(), [("Hull#0_LOD1", rung(0.9))])
        TRIO.publish(self.glb, self.view, self.sim, EDGES, YEARS, self.cert)
        self.cert_path = TRIO.paths(self.glb)[-1]

    def land(self, cert):
        with open(self.cert_path, "wb") as handle:
            handle.write(TRIO.certificate_bytes(cert))

    def refusal(self):
        work = tempfile.mkdtemp(prefix="trio-verify-work-")
        with self.assertRaises(build.Refused) as raised:
            build.verify(self.blend, self.spec, self.glb, self.dir, work,
                         toolchain.blender().binary, build.Timeline())
        return raised.exception

    def test_a_coherent_trio_reaches_the_door(self):
        # The stage AFTER the two answered here is the door's chain, which this fixture has no
        # Blender source for — reaching it is the whole claim. The one case in this file that needs
        # the pinned toolchain, because reaching a stage means running it.
        if toolchain.finding(toolchain.blender()) is not None:
            self.skipTest("the pinned Blender is not on this machine")
        work = tempfile.mkdtemp(prefix="trio-verify-work-")
        timeline = build.Timeline()
        try:
            build.verify(self.blend, self.spec, self.glb, self.dir, work,
                         toolchain.blender().binary, timeline)
        except build.Refused as refused:
            self.assertNotIn(refused.stage, ("trio", "certificate", "sim artifact"),
                             "the trio's own stages passed, so the door is where this stops")
        else:
            self.fail("a fixture with no Blender source cannot certify")
        self.assertEqual([name for name, _ in timeline.rows],
                         ["certificate", "sim artifact", "door (export chain)"])

    def test_a_tampered_certificate_digest_refuses_at_the_certificate(self):
        self.land(dict(self.cert, view_glb_sha="0" * 64))
        refused = self.refusal()
        self.assertEqual(refused.stage, "certificate")
        self.assertEqual({row.check.id for row in refused.findings}, {"build.trio-incoherent"})

    def test_a_sim_artifact_that_hashes_right_and_is_not_the_derived_one_refuses(self):
        forged = TRIO.sim_bytes(self.view, self.cert["mesh_count"] - 1)
        with open(TRIO.paths(self.glb)[1], "wb") as handle:
            handle.write(forged)
        self.land(dict(self.cert, sim_glb_sha=TRIO.sha256_bytes(forged)))
        refused = self.refusal()
        self.assertEqual(refused.stage, "sim artifact")
        self.assertEqual({row.check.id for row in refused.findings}, {"build.sim-not-derived"})

    def test_a_missing_artifact_refuses_before_anything_is_read(self):
        os.remove(TRIO.paths(self.glb)[1])
        refused = self.refusal()
        self.assertEqual(refused.stage, "trio")
        self.assertEqual({row.check.id for row in refused.findings}, {"build.trio-incoherent"})

    def test_an_unreadable_view_artifact_is_named_at_the_certificate(self):
        """A view artifact that is no glb is `coherence`'s finding, at the certificate, before
        the sim stage decodes it — a named refusal, not a crash on the way there."""
        with open(TRIO.paths(self.glb)[0], "wb") as handle:
            handle.write(b"\0" * 64)
        refused = self.refusal()
        self.assertEqual(refused.stage, "certificate")
        self.assertTrue(any("cannot be read" in row.evidence for row in refused.findings))


# ── the shapes a source declares ─────────────────────────────────────────────────────────────────

class FarShapesOfTheSource(unittest.TestCase):
    """The trio carries the far shapes the source declares, and a picture of the open sky and the seams of
    each year, and `verify` holds it to them. The Blender stages and the game are stood in for by what they
    hand over: the candidate, `far_shapes_made`, `seams_along` and `STANDS`."""

    #: Fixture data: one year of `document`, whose turret is an ammo box, two shoes of a wheel under
    #: it, the right one and its mirror.
    STANDS = {"1944": {
        "ground_y": -2.4, "turret": "Ammo_0", "undrawn": ["Wheel_L_0"], "sources": "the sheet's",
        "shoes": [{"node": "Wheel_L_0", "pose": [side, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0]}
                  for side in (1, -1)],
    }}

    def setUp(self):
        self.shapes, self.made = far_shapes_made()
        directory = tempfile.mkdtemp(prefix="trio-far-")
        write_layout(directory, "testbed")
        self.blend = os.path.join(directory, "testbed", "testbed.blend")
        self.glb = os.path.join(directory, "testbed", "testbed.glb")
        self.source = TRIO.embed_rungs(document(), [])[0]
        self.candidate = os.path.join(directory, "candidate.glb")
        with open(self.candidate, "wb") as handle:
            handle.write(self.source)
        # Every cell of the picture is made; so coarse a one takes no time.
        for name, coarse in (("TANK_CELL_M", 0.4), ("GROUND_CELL_M", 1.0), ("PIXEL_M", 0.2),
                             ("RINGS", 4)):
            patch = unittest.mock.patch.object(build.openness, name, coarse)
            patch.start()
            self.addCleanup(patch.stop)

    def publish(self, shapes, edges=None):
        view, count, chains = build.assemble(self.source, shapes, self.made)
        sim = TRIO.sim_bytes(view, count)
        pictures, blocks = build.open_sky(view, self.STANDS)
        listed = edges or build.edges.table(view)
        by_year = {year: {"open": pictures[year], "seams": seams_along(0.5)} for year in self.STANDS}
        TRIO.publish(self.glb, view, sim, listed, by_year, TRIO.certificate(
            *map(TRIO.sha256_bytes, (view, sim, listed)), count, chains,
            {year: {"sources": self.STANDS[year]["sources"], **blocks[year],
                    **{what + "_sha": TRIO.sha256_bytes(blob) for what, blob in by_year[year].items()}}
             for year in self.STANDS}))

    def verify(self, stands=None, seams=None):
        def exported(_root, _blender, _blend, _candidate, out):
            shutil.copytree(self.made, out)
            return self.shapes

        with unittest.mock.patch.object(build, "staged_candidate", return_value=self.candidate), \
                unittest.mock.patch.object(build, "far_shapes", exported), \
                unittest.mock.patch.object(build, "stances", return_value=stands or self.STANDS), \
                unittest.mock.patch.object(build, "seams_of",
                                           return_value={"1944": seams or seams_along(0.5)}):
            return build.verify(self.blend, None, self.glb, os.path.dirname(self.glb),
                                tempfile.mkdtemp(prefix="trio-far-work-"), None, build.Timeline())

    def test_the_order_of_the_list_moves_no_byte(self):
        self.assertEqual(
            build.assemble(self.source, dict(reversed(self.shapes.items())), self.made),
            build.assemble(self.source, self.shapes, self.made))

    def test_the_declared_shapes_verify(self):
        self.publish(self.shapes)
        self.assertEqual(self.verify(), 0)

    def test_a_deviation_another_machine_measured_verifies(self):
        """A tank built on one processor is checked on another, whose last bits differ."""
        chain = sorted(self.shapes)[0]
        here = self.shapes[chain]["deviation_mm"]
        self.publish(dict(self.shapes, **{chain: dict(
            self.shapes[chain], deviation_mm=here - 0.9 * build.measure.bracket_mm(here))}))
        self.assertEqual(self.verify(), 0)

    def test_far_shapes_that_are_not_the_declared_ones_refuse(self):
        """A model whose far shape changed after its last build, or a certificate that promises less
        than was measured, would put the wrong shape on the screen at the wrong distance."""
        chain = sorted(self.shapes)[0]
        here = self.shapes[chain]["deviation_mm"]
        promised = dict(self.shapes, **{chain: dict(
            self.shapes[chain], deviation_mm=here - 1.1 * build.measure.bracket_mm(here))})
        missing = {key: shape for key, shape in self.shapes.items() if key != chain}
        for name, tracked in (("another deviation", promised), ("one left out", missing)):
            with self.subTest(name):
                self.publish(tracked)
                self.assert_stale()
        with self.subTest("other bytes"):
            self.publish(self.shapes)
            with open(os.path.join(self.made, self.shapes[chain]["glb"]), "wb") as handle:
                handle.write(rung(0.7))
            self.assert_stale()

    def test_a_mesh_no_section_can_cut_refuses(self):
        """One with a hole would stop the game in front of the player, and a second UV set would wear the
        paint off beside its edges."""
        chain = sorted(self.shapes)[0]
        for name, first, second_uv in (("a hole", 1, False), ("a second UV set", 0, True)):
            with self.subTest(name):
                writer = Writer()
                places, faces = _box(0.7)
                primitive = writer.primitive(places, faces[first:])
                if second_uv:
                    primitive["attributes"]["TEXCOORD_1"] = primitive["attributes"]["TEXCOORD_0"]
                writer.mesh("LOD1_deadbeef", [primitive])
                writer.node("LOD1_deadbeef", 0)
                with open(os.path.join(self.made, self.shapes[chain]["glb"]), "wb") as handle:
                    handle.write(writer.bytes())
                self.publish(self.shapes)
                with self.assertRaises(build.Refused) as raised:
                    self.verify()
                self.assertEqual(
                    [(row.check.id, row.subject.name) for row in raised.exception.findings],
                    [("build.uncuttable", "{}_LOD1#0".format(chain))])

    def assert_stale(self, stage="far shapes", stands=None, seams=None):
        with self.assertRaises(build.Refused) as raised:
            self.verify(stands, seams)
        self.assertEqual(raised.exception.stage, stage)
        self.assertEqual({row.check.id for row in raised.exception.findings},
                         {"build.{}-stale".format(stage.replace(" ", "-"))})
        return {os.path.basename(row.subject.name) for row in raised.exception.findings}

    def test_edges_of_another_model_refuse(self):
        """No hash tells that the model's edges were listed by an older law: only the lists held to the
        model."""
        other = TRIO.embed_rungs(document(), [("Hull#0_LOD1", rung(0.5))])[0]
        self.publish(self.shapes, build.edges.table(other))
        self.assertEqual(self.assert_stale("edges"), {"testbed.edges.bin"})

    def test_seams_of_another_model_refuse(self):
        """No hash tells that the seams were found by an older law: only the file made again."""
        self.publish(self.shapes)
        self.assertEqual(self.assert_stale("seams", seams=seams_along(0.52)), {"testbed.1944.seams.bin"})

    def test_a_picture_of_a_tank_that_stood_otherwise_refuses(self):
        """No hash tells that the belts or the light's law changed since: only the picture made again."""
        self.publish(self.shapes)
        here = self.STANDS["1944"]
        for name, stands, year in (
            ("lower", {"1944": dict(here, ground_y=-3.4)}, 1944),
            ("without its shoes", {"1944": dict(here, shoes=[])}, 1944),
            ("told by another sheet", {"1944": dict(here, sources="another's")}, 1944),
            ("one year more", {**self.STANDS, "1945": here}, 1945),
        ):
            with self.subTest(name):
                self.assertEqual(self.assert_stale("open sky", stands),
                                 {"testbed.{}.open.ktx2".format(year)})


# ── the shipped trio ─────────────────────────────────────────────────────────────────────────────

class ShippedTrio(unittest.TestCase):
    """What is in the tree, if a trio has been published into it."""

    def setUp(self):
        self.view_path, self.sim_path, self.edges_path, self.cert_path = TRIO.paths(TIGER)
        if not os.path.isfile(self.cert_path):
            self.skipTest("no trio is published yet")
        with open(self.view_path, "rb") as handle:
            self.view = handle.read()
        with open(self.sim_path, "rb") as handle:
            self.sim = handle.read()
        with open(self.edges_path, "rb") as handle:
            self.edges = handle.read()
        with open(self.cert_path, encoding="utf-8") as handle:
            self.cert = json.load(handle)
        self.years = TRIO.read_years(TIGER)

    def test_the_trio_is_coherent(self):
        self.assertEqual(TRIO.coherence(self.cert, self.view, self.sim, self.edges, self.years), [])

    def test_the_sim_artifact_re_derives_from_the_view_artifact(self):
        self.assertEqual(TRIO.sim_bytes(self.view, self.cert["mesh_count"]), self.sim)

    def test_the_two_files_hold_the_same_triangles(self):
        self.assertEqual(TRIO.triangles(self.view, self.cert["mesh_count"]),
                         TRIO.triangles(self.sim, self.cert["mesh_count"]))

    def test_every_rung_record_is_referenced_by_no_scene_node(self):
        js, _ = measure.glb_chunks_from_bytes(self.view, self.view_path)
        self.assertGreater(len(js["meshes"]), self.cert["mesh_count"])
        for node in js["nodes"]:
            self.assertLess(node.get("mesh", 0), self.cert["mesh_count"])
        named = {rung["mesh"] for chain in self.cert["chains"].values() for rung in chain["rungs"]}
        held = {mesh["name"] for mesh in js["meshes"][self.cert["mesh_count"]:]}
        self.assertEqual(named, held, "every embedded rung is named, and every named rung is held")

    def test_the_certificate_carries_no_metre_distance(self):
        text = json.dumps(self.cert["chains"])
        for banned in ("switch", "_m\"", "distance"):
            self.assertNotIn(banned, text.replace("radius_m\"", ""))


if __name__ == "__main__":
    unittest.main(verbosity=2)
