"""Where the seams and the drips of plain boxes lie. A tank's have no exact answer; `build.py verify` holds them
to a second run.

    blender -b --factory-startup --python scripts/tank/test_seams.py

It runs inside Blender, for the search tree `seams.py` asks.
"""

import os
import sys
import traceback
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import seams  # noqa: E402  — the path above is what makes these importable
from test_build import Writer  # noqa: E402
from test_openness import box  # noqa: E402

#: Fixture data: where the turret's node stands, off the hull's axis.
TURRET = np.array([0.4, 1.0, -0.3])
#: Fixture data: a broad plate, its top at 0, and a wall whose face looks along z from 0.
PLATE = ((-0.5, -0.1, -0.5), (0.5, 0.0, 0.5))
WALL = ((-1.0, 0.0, -0.1), (1.0, 1.0, 0.0))
#: What a distance may be off, m: one read between cells of 15 mm rounds off the point a line comes to.
NEAR = 0.002


def baked(*hull, turret=(((0, 3, 0), (0.1, 3.1, 0.1)),), wheel=(), moved=0.0):
    """The file of a tank of boxes, the `turret`'s about its node, with those that turn with its `wheel`.
    `moved` is another machine's last bits, m."""
    dice = np.random.default_rng(3)
    writer = Writer()
    writer.js["materials"] = [{"name": "RHA"}]
    for name, shapes, place in (("Hull", hull, (0, 0, 0)), ("Turret_Yaw", turret, TURRET), ("Wheel", wheel, (0, 0, 0))):
        primitives = []
        for shape in shapes:
            corners, faces = box(*np.array(shape))
            corners = (corners + dice.uniform(-moved, moved, corners.shape)).astype(np.float32)
            primitives.append(writer.primitive(corners, faces, 0))
        writer.node(name, writer.mesh(name, primitives), place)
    return seams.bake(writer.bytes(), {"turret": "Turret_Yaw", "undrawn": [], "wheels": ["Wheel"]})


def apart(blob, places, part=0):
    """How far each of `places` of the hull, or of the turret, is from a seam, as the shader reads it."""
    head, boxes, _, tables, bricks = seams.read(blob)
    at = (np.array(places) - boxes[part]["low"]) / head["cell"]
    brick = np.floor(at / (seams.ACROSS - 1)).astype(int)
    out = []
    for cell, inside in zip(brick, at - brick * (seams.ACROSS - 1)):
        number = tables[part][tuple(cell[::-1])]
        first = np.minimum(np.floor(inside).astype(int), seams.ACROSS - 2)
        out.append(head["reach"] if number == 0 else sum(
            bricks[number - 1][tuple((first + corner)[::-1])] / 255 * head["reach"]
            * np.abs(1 - np.array(corner) - (inside - first)).prod() for corner in np.ndindex(2, 2, 2)))
    return np.array(out)


class Seams(unittest.TestCase):
    #: Beside the foot of a box of 20 cm on the plate: at it, 2 cm from it, and 10.
    FOOT = [(0.0, 0.0, 0.1), (0.0, 0.0, 0.12), (0.0, 0.0, 0.2)]

    def assert_ring(self, blob, part=0, origin=0.0):
        found = apart(blob, np.array(self.FOOT) + origin, part)
        self.assertLess(found[0], 0.007)
        for here, told in zip(found[1:], (0.02, seams.REACH_M)):
            self.assertAlmostEqual(here, told, delta=NEAR)

    def test_a_box_on_a_plate_has_a_seam_round_its_foot(self):
        """Standing on it, sunk into it or all but touching it. A tank is modelled in all three ways, and
        dirt tells no difference. Mutants: any one of the three kinds left out."""
        for name, foot in (("on it", 0.0), ("sunk", -0.03), ("a hair above", 0.004)):
            with self.subTest(name):
                self.assert_ring(baked(PLATE, ((-0.1, foot, -0.1), (0.1, 0.2, 0.1))))
        clear = baked(PLATE, ((-0.1, 0.02, -0.1), (0.1, 0.2, 0.1)))
        self.assertTrue((apart(clear, self.FOOT) == np.float32(seams.REACH_M)).all())

    def test_the_turret_has_its_own_in_its_own_frame(self):
        """It turns over the hull: a seam between the two would stay behind. Mutants: the two searched
        together, the turret's left in the model's frame."""
        ring = ((-0.1, 0.0, -0.1), (0.1, 0.2, 0.1))
        self.assert_ring(baked(PLATE, turret=(PLATE, ring)), part=1)
        over = np.array(ring) - TURRET
        self.assertTrue((apart(baked(PLATE, turret=(over,)), self.FOOT) == np.float32(seams.REACH_M)).all())

    def test_a_seam_nobody_sees_is_left_out(self):
        """Half of a tank's are inside it, and each would cost its bricks."""
        shell = [((-1, -1, side), (1, 1, side + 0.1)) for side in (-1.05, 0.95)] \
            + [((side, -1, -1), (side + 0.1, 1, 1)) for side in (-1.05, 0.95)] \
            + [((-1, side, -1), (1, side + 0.1, 1)) for side in (-1.05, 0.95)]
        inside = baked(PLATE, ((-0.1, 0.0, -0.1), (0.1, 0.2, 0.1)), *shell)
        self.assertTrue((apart(inside, self.FOOT) == np.float32(seams.REACH_M)).all())

    def test_another_machine_s_last_bits_move_nothing(self):
        """A tank built on one processor is checked on another. Its parts stand on one another to the
        last bit, and their sizes are whole millimetres. Mutant: a foot in the plate's own plane found where
        two faces cross, a place looked at from in the plane."""
        bolts = [((x, y, -0.01), (x + 0.03, y + 0.03, 0.02)) for x in np.arange(-0.9, 0.9, 0.1)
                 for y in (0.4, 0.5)]
        tank = (PLATE, WALL, ((-0.1, 0.0, 0.1), (0.1, 0.2, 0.3)), *bolts)
        here = baked(*tank)
        self.assertIsNone(seams.difference(here, baked(*tank, moved=1e-7)))
        shifted = (*tank[:2], np.array(tank[2]) + [0.01, 0, 0], *bolts)
        self.assertIn("near a seam", seams.difference(here, baked(*shifted)))
        lower = bytearray(here)
        count = seams.read(here)[0]["drips"]
        self.assertGreater(count, 0)
        np.frombuffer(lower, seams.DRIP, count, seams.HEAD.itemsize + 2 * seams.BOX.itemsize)["at"][:, 1] -= 0.01
        self.assertIn("drips", seams.difference(here, bytes(lower)))


class Drips(unittest.TestCase):
    @staticmethod
    def bolts(count, foot=0.5, depth=0.02):
        """So many in a row on the wall, 3 cm wide."""
        across = np.linspace(-0.9, 0.87, count)
        return [((x, foot, 0.0), (x + 0.03, foot + 0.03, depth)) for x in across]

    def test_rain_runs_down_the_wall_from_the_foot_of_what_stands_on_it(self):
        bolts = self.bolts(20)
        found = seams.read(baked(WALL, *bolts))[2]
        # Not from each: the rest hold their water.
        self.assertGreater(len(found), 8)
        self.assertLess(len(found), 20)
        self.assertEqual(set(found["pale"]), {0, 1})
        middles = np.array([bolt[0][0] + 0.015 for bolt in bolts])
        for drip in found:
            self.assertLess(np.abs(middles - drip["at"][0]).min(), 1e-4)
            np.testing.assert_allclose(drip["at"][1:], [0.5, 0.0], atol=1e-4)
            np.testing.assert_allclose(drip["faces"], [0, 0, 1], atol=1e-6)
            self.assertAlmostEqual(drip["half"], 0.015, delta=1e-4)

    def test_a_wall_of_bolts_is_no_curtain(self):
        self.assertEqual(len(seams.read(baked(WALL, *self.bolts(60)))[2]), seams.DRIPS)

    def test_nothing_runs_on_a_level_plate_or_on_a_wheel(self):
        """A wheel's run would go round with it."""
        level = [((x, 0.0, 0.2), (x + 0.03, 0.03, 0.23)) for x in np.linspace(-0.4, 0.4, 12)]
        self.assertEqual(len(seams.read(baked(PLATE, *level))[2]), 0)
        self.assertEqual(len(seams.read(baked(PLATE, wheel=(WALL, *self.bolts(20))))[2]), 0)


if __name__ == "__main__":
    try:
        result = unittest.TextTestRunner(verbosity=1).run(
            unittest.defaultTestLoader.loadTestsFromModule(sys.modules["__main__"]))
        code = 0 if result.wasSuccessful() and result.testsRun else 1
    except BaseException:
        traceback.print_exc()
        code = 1
    sys.stdout.flush()
    sys.stderr.flush()
    os._exit(code)
