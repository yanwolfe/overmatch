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
        with open(os.path.join(out, far_shapes.TRIO.FAR_LIST), encoding="utf-8") as handle:
            return out, json.load(handle)

    def refused(self, reason):
        with self.assertRaises(M.Refusal) as raised:
            self.export()
        self.assertEqual(raised.exception.reason, reason)

    def test_each_material_gets_its_own_faces_and_the_object_changes_as_one(self):
        near = self.drawn(drum("Wheel", 32, ("Steel", "Rubber"), 0.0))
        self.drawn(drum("Hull", 12, ("Steel",), 0.0))
        self.declare(near, drum("Plain", 8, ("Steel", "Rubber")))
        out, shapes = self.export()
        triangles = []
        # DERIVED: at the foot the middle of an edge lies 1 - cos(pi/8) inside the unit circle and
        # `sunk` above it; at the top 0.6 of that. The top carries the larger one too.
        # The far foot's rim, `sunk` above the origin, is the farthest point, and the top carries it.
        for shape in shapes.values():
            self.assertAlmostEqual(shape["deviation_mm"], 78.70, delta=0.8)
            self.assertAlmostEqual(shape["radius_m"], math.hypot(1.0, 0.02), places=5)
            path = os.path.join(out, shape["glb"])
            triangles.append(M.from_glb(path).tri_count)
            with open(path, "rb") as handle:
                gltf, _ = M.glb_chunks_from_bytes(handle.read(), path)
            self.assertEqual((len(gltf["scenes"]), len(gltf["meshes"]), len(gltf["nodes"])),
                             (1, 1, 1))
            # The game refuses a track shoe's level without them.
            self.assertIn("TANGENT", gltf["meshes"][0]["primitives"][0]["attributes"])
        self.assertEqual(sorted(triangles), [6, 22])

    def test_a_model_that_declares_none_leaves_none(self):
        self.drawn(drum("Hull", 12, ("Steel",), 0.0))
        self.assertEqual(self.export()[1], {})

    def test_what_stands_out_of_the_near_shape_is_measured_too(self):
        """All of the near shape lies close to this far one; only the way back sees the spike."""
        near = self.drawn(drum("Wheel", 32, ("Steel",), 0.0))
        far = drum("Plain", 8, ("Steel",))
        far.vertices[0].co.x = 2.0
        self.declare(near, far)
        shape, = self.export()[1].values()
        # DERIVED: from (2, 0) to the near rim at (1, 0), less the 20 mm the far foot is sunk by.
        self.assertAlmostEqual(shape["deviation_mm"], 1000.0, delta=20.0)

    def test_two_patterns_may_wear_one_tyre(self):
        """Equal primitives of unlike meshes: each mesh has its own far shape and distance."""
        for name, lower in (("Inner", 0.0), ("Outer", 0.2)):
            near = self.drawn(drum(name, 32, ("Steel", "Rubber"), 0.0))
            for vertex in near.vertices[:32]:
                vertex.co.z -= lower
            self.declare(near, drum(name + "_Far", 8, ("Steel", "Rubber")))
        shapes = self.export()[1]
        self.assertEqual(sorted(shapes), ["Inner#0", "Inner#1", "Outer#0", "Outer#1"])
        self.assertEqual(shapes["Outer#0"]["deviation_mm"], shapes["Outer#1"]["deviation_mm"])
        self.assertLess(shapes["Inner#1"]["deviation_mm"], shapes["Outer#1"]["deviation_mm"])

    def test_one_of_two_equal_parts_left_out_refuses(self):
        self.drawn(drum("Right", 32, ("Steel",), 0.0))
        self.declare(self.drawn(drum("Left", 32, ("Steel",), 0.0)), drum("Plain", 8, ("Steel",)))
        self.refused("far-shape-half")

    def test_an_emptied_pointer_refuses(self):
        """Deleting the far mesh leaves the property without a value: the part would be drawn as
        built, and nobody told."""
        far = drum("Plain", 8, ("Steel",))
        self.declare(self.drawn(drum("Wheel", 32, ("Steel",), 0.0)), far)
        bpy.data.meshes.remove(far)
        self.refused("far-shape-not-a-mesh")

    def test_a_shape_the_tank_draws_as_well_refuses(self):
        far = drum("Plain", 8, ("Steel",))
        self.declare(self.drawn(drum("Wheel", 32, ("Steel",), 0.0)), far)
        self.drawn(far, "Forgotten")
        self.refused("far-shape-drawn")

    def test_what_the_bench_does_to_a_shape_refuses(self):
        """The mesh ships and its object does not: a mirror left unapplied ships half a wheel."""
        for name, change in (
            ("scale", lambda bench: setattr(bench, "scale", (1.0, -1.0, 1.0))),
            ("turn", lambda bench: setattr(bench, "rotation_euler", (0.0, 0.0, 0.5))),
            ("modifier", lambda bench: bench.modifiers.new("Mirror", "MIRROR")),
        ):
            with self.subTest(name):
                self.setUp()
                self.declare(self.drawn(drum("Wheel", 32, ("Steel",), 0.0)),
                             drum("Plain", 8, ("Steel",)))
                change(bpy.data.objects["Plain"])
                self.refused("far-shape-unapplied")

    def test_a_shape_may_stand_anywhere_on_the_bench(self):
        self.declare(self.drawn(drum("Wheel", 32, ("Steel",), 0.0)), drum("Plain", 8, ("Steel",)))
        bpy.data.objects["Plain"].location.x = 3.0
        shape, = self.export()[1].values()
        self.assertAlmostEqual(shape["deviation_mm"], 78.70, delta=0.8)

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
