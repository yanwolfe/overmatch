"""The far shapes of a `.blend`, on a synthetic model, inside Blender.

    blender -b --factory-startup --python .agents/blender/test_far_shapes.py

Drives `scripts/tank/far_shapes.py` through its own `main`: a saved model, the candidate the game's
exporter would hand it, and the directory `scripts/tank/build.py` then reads.
"""

import json
import math
import os
import sys
import tempfile
import traceback
import unittest

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.join(ROOT, "scripts", "tank"))

import bpy  # noqa: E402

import far_shapes  # noqa: E402
import measure as M  # noqa: E402


def drum(name, sides, materials, sunk=0.02):
    """A closed drum, narrower at the top, which wears the last material; the rest wears the first.
    `sunk` holds a far shape's ends clear of the near one's: two surfaces that share a plane take
    minutes to measure."""
    ring = [(math.cos(math.tau * i / sides), math.sin(math.tau * i / sides)) for i in range(sides)]
    corners = [(x * r, y * r, z) for r, z in ((1.0, sunk), (0.6, 0.5 - sunk)) for x, y in ring]
    faces = [(i, (i + 1) % sides, sides + (i + 1) % sides, sides + i) for i in range(sides)]
    faces += [tuple(range(sides))[::-1], tuple(range(sides, 2 * sides))]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(corners, [], faces)
    mesh.uv_layers.new(name="UVMap").uv.foreach_set(
        "vector", [q for loop in mesh.loops for q in
                   (mesh.vertices[loop.vertex_index].co.x + mesh.vertices[loop.vertex_index].co.z,
                    mesh.vertices[loop.vertex_index].co.y + mesh.vertices[loop.vertex_index].co.z)])
    for material in materials:
        mesh.materials.append(bpy.data.materials.get(material) or bpy.data.materials.new(material))
    mesh.polygons[-1].material_index = len(materials) - 1
    return mesh


class FarShapes(unittest.TestCase):
    def setUp(self):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        self.dir = tempfile.mkdtemp(prefix="far-shapes-")
        self.game = bpy.context.scene

    def drawn(self, mesh, name=None):
        self.game.collection.objects.link(bpy.data.objects.new(name or mesh.name, mesh))
        return mesh

    def declare(self, near, far):
        """As a modeller leaves it: the pointer, and the far shape in a scene of its own."""
        near[far_shapes.FAR_SHAPE] = far
        scene = bpy.data.scenes.get("Workbench") or bpy.data.scenes.new("Workbench")
        scene.collection.objects.link(bpy.data.objects.new(far.name, far))

    def export(self):
        blend, glb = (os.path.join(self.dir, name) for name in ("model.blend", "candidate.glb"))
        bpy.ops.export_scene.gltf(filepath=glb, export_format="GLB", use_active_scene=True,
                                  export_tangents=False)
        bpy.ops.wm.save_as_mainfile(filepath=blend)
        out = os.path.join(self.dir, "out")
        far_shapes.main(["--blend", blend, "--glb", glb, "--out", out])
        records = {}
        for digest in os.listdir(out):
            with open(os.path.join(out, digest, "chain.json"), encoding="utf-8") as handle:
                records[digest] = json.load(handle)
        return out, records

    def refused(self, reason):
        with self.assertRaises(M.Refusal) as raised:
            self.export()
        self.assertEqual(raised.exception.reason, reason)

    def test_each_material_gets_its_own_faces_and_the_object_changes_as_one(self):
        near = self.drawn(drum("Wheel", 32, ("Steel", "Rubber"), 0.0))
        self.drawn(drum("Hull", 12, ("Steel",), 0.0))
        self.declare(near, drum("Plain", 8, ("Steel", "Rubber")))
        out, records = self.export()
        self.assertEqual(sorted((r["source"]["tris"], r["rungs"][0]["tris"])
                                for r in records.values()), [(30, 6), (94, 22)])
        # DERIVED: at the foot the middle of an edge lies 1 - cos(pi/8) inside the unit circle and
        # `sunk` above it; at the top 0.6 of that. The top carries the larger one too.
        for record in records.values():
            self.assertAlmostEqual(record["rungs"][0]["deviation_mm"], 78.70, delta=0.8)
            with open(os.path.join(out, record["digest"], "rung1.glb"), "rb") as handle:
                gltf, _ = M.glb_chunks_from_bytes(handle.read(), "rung")
            self.assertEqual((len(gltf["scenes"]), len(gltf["meshes"]), len(gltf["nodes"])),
                             (1, 1, 1))
            # The game refuses a track shoe's level without them.
            self.assertIn("TANGENT", gltf["meshes"][0]["primitives"][0]["attributes"])

    def test_a_model_that_declares_none_leaves_none(self):
        self.drawn(drum("Hull", 12, ("Steel",), 0.0))
        self.assertEqual(self.export()[1], {})

    def test_a_shape_without_one_of_the_near_materials_refuses(self):
        near = self.drawn(drum("Wheel", 32, ("Steel", "Rubber"), 0.0))
        self.declare(near, drum("Plain", 8, ("Steel",)))
        self.refused("far-shape-materials")

    def test_a_shape_that_saves_nothing_refuses(self):
        near = self.drawn(drum("Wheel", 8, ("Steel",), 0.0))
        self.declare(near, drum("Plain", 32, ("Steel",)))
        self.refused("far-shape")

    def test_a_wound_wrong_face_refuses(self):
        near = self.drawn(drum("Wheel", 32, ("Steel",), 0.0))
        far = drum("Plain", 8, ("Steel",))
        far.polygons[0].flip()
        self.declare(near, far)
        self.refused("far-shape")

    def test_two_meshes_of_one_geometry_refuse_two_shapes(self):
        """The game keeps one far shape per geometry; the second would replace the first unseen."""
        for name, sides in (("Left", 8), ("Right", 6)):
            self.declare(self.drawn(drum(name, 32, ("Steel",), 0.0)), drum(name + "_Far", sides, ("Steel",)))
        self.refused("far-shape-twice")


if __name__ == "__main__":
    try:
        result = unittest.TextTestRunner(verbosity=1).run(
            unittest.defaultTestLoader.loadTestsFromTestCase(FarShapes))
        code = 0 if result.wasSuccessful() and result.testsRun else 1
    except BaseException:
        traceback.print_exc()
        code = 1
    sys.stdout.flush()
    sys.stderr.flush()
    os._exit(code)
