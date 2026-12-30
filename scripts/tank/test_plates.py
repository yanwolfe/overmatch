"""What the paint takes for granted of a tank's plates (`scripts/tank/plates.py`)."""

import os
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import plates  # noqa: E402  — the path above is what makes these importable
from test_build import Writer, document, rung  # noqa: E402
from test_edges import BOX, box  # noqa: E402
import trio  # noqa: E402


#: The number of the one mesh, or the one material, of up to so many triangles.
WHOLE = np.zeros(999, int)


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
        for material, count in ((WHOLE[:24], 1), (np.repeat([0, 1], 12), 2)):
            plate, _ = plates.fall(corners, WHOLE[:24], material)
            self.assertEqual(len(set(plate[up])), count)

    def test_walls_apart_or_at_two_heights_are_two_plates(self):
        """Mutants: every face of one plane joined, the step between two overlooked."""
        for shift in ([1.2, 0, 0], [1.001, 0.02, 0]):
            corners = np.concatenate([box(), box() + shift])
            plate, _ = plates.fall(corners, WHOLE[:24], WHOLE[:24])
            self.assertEqual(len(set(plate[facing_up(corners)])), 2, shift)

    def test_a_bevel_belongs_to_the_largest_plate_it_runs_along(self):
        """It would else be drawn as a stripe of its own tone round every plate."""
        # Fixture: a slab whose upper edge is cut off by 1 cm, between its broad top and its low side.
        slab = prism(np.array([[0, 0], [1, 0], [1, 0.2], [0.99, 0.21], [0, 0.21]]), 1.0)
        plate, _ = plates.fall(slab, WHOLE[:len(slab)], WHOLE[:len(slab)])
        normals, _ = plates.facing(slab)
        bevel = (normals[:, 0] > 0.5) & (normals[:, 1] > 0.5)
        self.assertEqual(set(plate[bevel]), set(plate[facing_up(slab)]))

    def test_the_folds_of_a_hose_are_one_plate(self):
        """Each would else have a tone of its own, and the hose look like confetti. Mutant: folds that all
        move up by one and never meet."""
        turn = np.linspace(0, 2 * np.pi, 48, endpoint=False)
        out = np.where(np.arange(48) % 2, 0.1, 0.09)[:, None]
        hose = prism(np.column_stack([np.cos(turn), np.sin(turn)]) * out, 0.5)
        plate, fitting = plates.fall(hose, WHOLE[:len(hose)], WHOLE[:len(hose)])
        side = np.abs(plates.facing(hose)[0][:, 2]) < 0.5
        self.assertEqual((len(set(plate[side])), fitting.any()), (1, False))

    def test_a_small_piece_is_one_fitting(self):
        """Its faces would else each have a tone, and a bolt's head look like a die."""
        corners = np.concatenate([box(), 0.1 * box() + [0.4, 0.6, 0.1]])
        plate, fitting = plates.fall(corners, WHOLE[:24], WHOLE[:24])
        self.assertEqual((set(fitting[:12]), set(fitting[12:])), ({False}, {True}))
        self.assertEqual((len(set(plate[:12])), len(set(plate[12:]))), (6, 1))


    def test_a_part_of_another_year_bends_no_plate(self):
        """Two years' fenders lie in one place in the file: the flat one, joined to the round one, would be
        no flat face any more and stand apart from the fender behind it. Mutant: a face that runs on from
        mesh to mesh."""
        fender, behind = box(), box() + [1.001, 0, 0]
        # Fixture: another year's part leaves the fender's upper edge at 10 degrees.
        round_one = prism(np.array([[0, 0], [0, BOX[1]], [-1, BOX[1] - np.tan(np.radians(10))]]), BOX[2])
        corners = np.concatenate([fender, behind, round_one])
        mesh = np.repeat([0, 1, 2], [12, 12, len(round_one)])
        plate, _ = plates.fall(corners, mesh, 0 * mesh)
        self.assertEqual(len(set(plate[:24][facing_up(corners[:24])])), 1)

    def test_the_order_of_the_triangles_moves_no_plate(self):
        """The tone of a roof would else change with an export that changed nothing on it. Fixtures, each
        with the mutant it is for."""
        def slab(at, slope=0.0, width=0.4):
            rise = width * np.tan(np.radians(slope))
            return prism(np.array([[0, -0.3], [width, -0.3], [width, rise], [0, 0]]), 1.0) + at

        fixtures = {
            # A narrow ridge between equal slopes: a tie settled by whichever comes first.
            "ridge": prism(np.array([[-0.5, 0], [0.5, 0], [0.5, 0.2], [0.005, 0.5], [-0.005, 0.5],
                                     [-0.5, 0.2]]), 1.0),
            # A long plate and a short one that leans by little: a plane asked of one of the two.
            "lean": np.concatenate([slab([-0.8, 0, 0], 0, 0.8), slab([0.001, 0, 0], 1.2, 0.2)]),
            # Two bodies that touch along a side and bend on there: a side with four faces, two asked.
            "touching": np.concatenate([slab([-0.4, -0.4 * np.tan(np.radians(5)), 0], 5), slab([0, 0, 0], -5)]),
        }
        dice = np.random.default_rng(1)
        for name, corners in fixtures.items():
            none = np.zeros(len(corners), int)

            def toned(order):
                of = corners[order]
                plate, _ = plates.fall(of, none, none)
                _, area = plates.facing(of)
                size = np.bincount(plate, area, len(of))
                middle = np.column_stack([np.bincount(plate, area * of.mean(1)[:, axis], len(of))
                                          for axis in range(3)]) / np.maximum(size, 1e-12)[:, None]
                return plates.tones(middle)[plate]

            first = toned(np.arange(len(corners)))
            for _ in range(40):
                order = dice.permutation(len(corners))
                np.testing.assert_allclose(toned(order), first[order], atol=1e-6, err_msg=name)


class Tones(unittest.TestCase):
    def test_the_last_bit_of_a_middle_changes_none(self):
        """Half of a tank's surface has its middle on the centre line, and drawings use whole centimetres
        and halves: the build would refuse on one machine what another made."""
        dice = np.random.default_rng(1)
        middle = np.round(dice.uniform(-2.0, 2.0, (999, 3)) / 0.005) * 0.005
        middle[:300, 0] = 0.0
        np.testing.assert_allclose(plates.tones(middle + dice.uniform(-1e-9, 1e-9, middle.shape)),
                                   plates.tones(middle), atol=1e-6)

    def test_left_and_right_differ(self):
        """A tank whose sides are toned alike looks like half a tank and a mirror."""
        middle = np.random.default_rng(1).uniform(0.1, 2.0, (200, 3))
        other = middle * [-1, 1, 1]
        self.assertLess(np.mean(np.abs(plates.tones(middle) - plates.tones(other)) < 0.1), 0.2)

    def test_they_spread_over_the_whole_range(self):
        tones = plates.tones(np.random.default_rng(1).uniform(-2.0, 2.0, (999, 3)))
        self.assertTrue((np.abs(np.histogram(tones, 4, (-1, 1))[0] - 250) < 60).all())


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

    def test_a_mesh_drawn_upright_and_leaning_is_refused(self):
        """One table cannot say how high both reach."""
        writer = Writer()
        corners = box().reshape(-1, 3).astype(np.float32)
        faces = np.arange(len(corners), dtype=np.uint32).reshape(-1, 3)
        mesh = writer.mesh("Bracket", [writer.primitive(corners, faces)])
        writer.node("Bracket", mesh)
        writer.node("Bracket.001", mesh)
        self.assertEqual(len(plates.cut(writer.bytes())[0]), 6)
        writer.js["nodes"][-1]["rotation"] = [0.0, 0.0, 0.7071068, 0.7071068]
        with self.assertRaisesRegex(trio.TrioError, "Bracket.001"):
            plates.cut(writer.bytes())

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
