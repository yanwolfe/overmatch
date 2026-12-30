"""What the paint takes for granted of a tank's plates (`scripts/tank/plates.py`)."""

import os
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import plates  # noqa: E402  — the path above is what makes these importable
from test_build import Writer, document, rung  # noqa: E402
from test_edges import box  # noqa: E402
import trio  # noqa: E402


def prism(profile, length):
    """The triangles of `profile`, a bulging outline in x and y that runs anticlockwise, drawn out along z."""
    ends = [np.column_stack([profile, np.full(len(profile), z)]) for z in (0.0, length)]
    fan = [(0, nth, nth + 1) for nth in range(1, len(profile) - 1)]
    out = [ends[1][list(three)] for three in fan] + [ends[0][list(three[::-1])] for three in fan]
    for one in range(len(profile)):
        two = (one + 1) % len(profile)
        a, b, c, d = ends[0][one], ends[0][two], ends[1][two], ends[1][one]
        out += [np.array([a, b, c]), np.array([a, c, d])]
    return np.array(out)


def facing_up(corners):
    return plates.facing(corners)[0][:, 1] > 0.9


class Fall(unittest.TestCase):
    def test_a_wall_cut_in_two_is_one_plate_and_two_steels_are_two(self):
        """A modeller's cut would show as a step of tone, and a cast hatch would melt into its roof. Mutants:
        the touching left out, the material left out."""
        corners = np.concatenate([box(), box() + [1.001, 0, 0]])
        up = facing_up(corners)
        for material, count in ((np.zeros(24, int), 1), (np.repeat([0, 1], 12), 2)):
            plate, _ = plates.fall(corners, material)
            self.assertEqual(len(set(plate[up])), count)

    def test_walls_apart_or_at_two_heights_are_two_plates(self):
        """Mutants: every face of one plane joined, the step between two overlooked."""
        for shift in ([1.2, 0, 0], [1.001, 0.02, 0]):
            corners = np.concatenate([box(), box() + shift])
            plate, _ = plates.fall(corners, np.zeros(24, int))
            self.assertEqual(len(set(plate[facing_up(corners)])), 2, shift)

    def test_a_bevel_belongs_to_the_largest_plate_it_runs_along(self):
        """It would else be drawn as a stripe of its own tone round every plate."""
        # Fixture: a slab whose upper edge is cut off by 1 cm, between its broad top and its low side.
        slab = prism(np.array([[0, 0], [1, 0], [1, 0.2], [0.99, 0.21], [0, 0.21]]), 1.0)
        plate, _ = plates.fall(slab, np.zeros(len(slab), int))
        normals, _ = plates.facing(slab)
        bevel = (normals[:, 0] > 0.5) & (normals[:, 1] > 0.5)
        self.assertEqual(set(plate[bevel]), set(plate[facing_up(slab)]))

    def test_a_small_piece_is_one_fitting(self):
        """Its faces would else each have a tone, and a bolt's head look like a die."""
        corners = np.concatenate([box(), 0.1 * box() + [0.4, 0.6, 0.1]])
        plate, fitting = plates.fall(corners, np.zeros(24, int))
        self.assertEqual((set(fitting[:12]), set(fitting[12:])), ({False}, {True}))
        self.assertEqual((len(set(plate[:12])), len(set(plate[12:]))), (6, 1))


class Cut(unittest.TestCase):
    def test_a_plate_is_measured_from_the_origin_of_each_of_its_parts(self):
        """The shader knows how high its part's own origin lies and no other's. Fixture: one wall of two
        meshes, one of which hangs from a node 2 m up."""
        writer = Writer()
        writer.js["materials"] = [{"name": "RHA"}]
        for name, shift, up in (("Left", [0, 0, 0], 0.0), ("Right", [1.0, -2.0, 0], 2.0)):
            corners = (box() + shift).reshape(-1, 3).astype(np.float32)
            faces = np.arange(len(corners), dtype=np.uint32).reshape(-1, 3)
            writer.node(name, writer.mesh(name, [writer.primitive(corners, faces, 0)]), (0.0, up, 0.0))
        rows, of = plates.cut(writer.bytes())
        front = plates.facing(box())[0][:, 2] > 0.9
        left, right = (rows[of[name, 0][front]][0] for name in ("Left", "Right"))
        self.assertEqual((left["tone"], left["size"]), (right["tone"], right["size"]))
        np.testing.assert_allclose([left["low"], left["high"]], [0.0, 0.5], atol=1e-6)
        np.testing.assert_allclose([right["low"], right["high"]], [-2.0, -1.5], atol=1e-6)

    def test_a_far_shape_keeps_its_parts_plates(self):
        """A plate would else change its tone as the tank drives off."""
        view = trio.embed_rungs(document(), [("Hull#0_LOD1", rung(1.9))])[0]
        _, of = plates.cut(view)
        shapes = trio.triangles(view, None)
        ways, sides = [], []
        for key in (("Hull", 0), ("Hull#0_LOD1", 0)):
            corners = np.frombuffer(shapes[key], np.float32).reshape(-1, 3, 3)
            ways.append(np.round(plates.facing(corners)[0]).astype(int))
            sides.append({tuple(way): plate for way, plate in zip(ways[-1], of[key])})
        self.assertEqual(len(set(sides[0].values())), 6)
        self.assertEqual(sides[0], sides[1])

    def test_a_mesh_nobody_draws_is_refused(self):
        writer = Writer()
        corners = box().reshape(-1, 3).astype(np.float32)
        faces = np.arange(len(corners), dtype=np.uint32).reshape(-1, 3)
        writer.node("Hull", writer.mesh("Hull", [writer.primitive(corners, faces)]))
        writer.mesh("Lost", [writer.primitive(corners, faces)])
        with self.assertRaisesRegex(trio.TrioError, "Lost"):
            plates.cut(writer.bytes())


if __name__ == "__main__":
    unittest.main(verbosity=2)
