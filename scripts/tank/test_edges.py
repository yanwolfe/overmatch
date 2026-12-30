"""What the shader takes for granted of an edge table (`scripts/tank/edges.py`)."""

import os
import re
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import edges  # noqa: E402  — the path above is what makes these importable
from test_build import document, rung  # noqa: E402
import trio  # noqa: E402

#: Fixture data: a box, m, its faces turned outward.
BOX = np.array([1.0, 0.5, 0.25])


def box():
    """The triangles of `BOX`, `[12, 3, xyz]`."""
    out = []
    for axis in range(3):
        one, two = (axis + 1) % 3, (axis + 2) % 3
        for side in (0.0, 1.0):
            at = [np.eye(3)[axis] * side + np.eye(3)[one] * a + np.eye(3)[two] * b
                  for a, b in ((0, 0), (1, 0), (1, 1), (0, 1))]
            at = at if side else at[::-1]
            out += [(at[0], at[1], at[2]), (at[0], at[2], at[3])]
    return np.array(out) * BOX


class SharpEdges(unittest.TestCase):
    def test_a_box_has_twelve_and_a_hollow_none(self):
        """Paint rubs off where a surface breaks outward: neither a plate's diagonal nor an inner corner
        is worn."""
        self.assertEqual(len(edges.sharp_edges(box())), 12)
        self.assertEqual(len(edges.sharp_edges(box()[:, ::-1])), 0)

    def test_a_triangle_lists_the_edges_that_are_nearest_somewhere_on_it(self):
        """A missing one leaves a bare strip out; each surplus one is a read for every pixel."""
        found = edges.sharp_edges(box())
        for near in edges.listed(box(), found):
            # DERIVED: its own two, and at one end of the face's diagonal, which no face of `BOX` has
            # at 45 degrees, a strip of it lies nearer to the third.
            self.assertEqual(len(near), 3)


class Reach(unittest.TestCase):
    def test_the_shader_reaches_as_far_as_the_lists(self):
        """Beyond it the wear would end in a hard line where the lists stop."""
        root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
        shader = os.path.join(root, "assets", "shaders", "tank_edges.wesl")
        with open(shader, encoding="utf-8") as handle:
            reach = re.search(r"^const REACH: f32 = ([0-9.]+);$", handle.read(), re.MULTILINE)
        self.assertEqual(float(reach.group(1)), edges.REACH_M)


class Table(unittest.TestCase):
    def setUp(self):
        self.view = trio.embed_rungs(document(), [("Hull#0_LOD1", rung(0.9))])[0]
        self.table = edges.table(self.view)

    def test_a_short_list_lies_in_one_read(self):
        """The shader reads eight entries at once."""
        lists = edges.parts(self.table)[2]["list"]
        first, count = lists & edges.ENTRIES - 1, lists >> 24
        short = (count > 0) & (count <= edges.ABREAST)
        self.assertTrue(short.any())
        self.assertTrue((first // 8 == (first + count - 1) // 8)[short].all())

    def test_a_table_is_held_to_its_model(self):
        self.assertEqual(edges.faults(self.view, self.table), [])
        records, tones, rows, _, _ = edges.parts(self.table)
        edges_at = len(self.table) - 16
        other = bytearray(self.table)
        other[edges_at] ^= 0xFF
        rows_at = 32 + records.nbytes + tones.nbytes

        def told(field, value):
            wrong = rows.copy()
            wrong[field] = value
            return self.table[:rows_at] + wrong.tobytes() + self.table[rows_at + rows.nbytes:]

        for name, broken in (("another edge", other), ("no lists", told("list", 0)),
                             ("one plate for all", told("plate", 0)),
                             ("no such plate", told("plate", len(tones))),
                             ("cut short", self.table[:-16]), ("empty", b"")):
            with self.subTest(name):
                self.assertTrue(edges.faults(self.view, bytes(broken)))


if __name__ == "__main__":
    unittest.main(verbosity=2)
