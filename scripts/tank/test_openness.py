"""The picture of the open sky against the one shape whose answer is known exactly: a box.

    python3 scripts/tank/test_openness.py

How much of the sky a box hides from a spot has an exact formula (`hidden`), so these cases check the
rays, the fit, the ground's own openness, the turning part and the file's layout together, by none of
the tool's own arithmetic. A real tank has no such answer; `build.py verify` holds it to a second bake.
"""

import os
import sys
import unittest

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import openness  # noqa: E402  — the path above is what makes these importable
import volume_ktx2  # noqa: E402
from test_build import Writer  # noqa: E402

UP = np.array([0.0, 1.0, 0.0])
#: Fixture data: where the turret's node stands, away from the hull's middle and off its axis.
TURRET = np.array([0.4, 1.5, -0.3])
#: Fixture data: the ground at rest, not at the model's origin.
GROUND = -0.1
#: How far a cell may stand off the exact answer. A cell is one linear law over every direction that
#: asks it, so it is never exact; a spot, an axis, a sign or a corner read wrong is off by far more.
NEAR = 0.05


def box(low, high):
    """`(corners, triangles)` of a box, wound outwards."""
    corners = np.array([[(low, high)[bit >> axis & 1][axis] for axis in range(3)] for bit in range(8)],
                       dtype=np.float32)
    triangles = []
    for axis in range(3):
        one, two = 1 << (axis + 1) % 3, 1 << (axis + 2) % 3
        for side in (0, 1 << axis):
            ring = [side, side | one, side | one | two, side | two][::1 if side else -1]
            triangles += [(ring[0], ring[1], ring[2]), (ring[0], ring[2], ring[3])]
    return corners, np.array(triangles, dtype=np.uint32)


def hidden(spot, normal, low, high):
    """The share of the sky a surface at `spot` facing `normal` loses to the box: Lambert's sum over
    the edges of each side it sees, cut at the surface's own horizon."""
    lost = 0.0
    for axis in range(3):
        for bound, seen in ((low, spot[axis] < low[axis]), (high, spot[axis] > high[axis])):
            if not seen:
                continue
            one, two = (axis + 1) % 3, (axis + 2) % 3
            side = np.zeros((4, 3))
            side[:, axis] = bound[axis]
            side[:, one] = [low[one], high[one], high[one], low[one]]
            side[:, two] = [low[two], low[two], high[two], high[two]]
            side -= spot
            over = side @ normal
            cut = []
            for here in range(4):
                there = (here + 1) % 4
                if over[here] > 0:
                    cut.append(side[here])
                if (over[here] > 0) != (over[there] > 0):
                    part = over[here] / (over[here] - over[there])
                    cut.append(side[here] + part * (side[there] - side[here]))
            total = 0.0
            for here, there in zip(cut, cut[1:] + cut[:1]):
                across = np.cross(here, there)
                size = np.linalg.norm(across)
                if size > 1e-12:
                    total += np.arctan2(size, here @ there) * (across @ normal) / size
            lost += abs(total) / (2 * np.pi)
    return lost


#: Fixture data: a shoe's pose, a quarter turn of a mirrored mesh and a place.
QUARTER, MOVED = np.array([[0.0, 0, 1], [0, -1, 0], [-1, 0, 0]]), np.array([0.3, -0.2, 0.7])


def baked(hull, turret, shoe=None):
    """The picture and its rows of a tank of two boxes, `turret` about its node, and of one more that
    is the only shoe of its belt, given as it lies."""
    writer = Writer()
    writer.js["materials"] = [{"name": "RHA"}]
    for name, shape, place in (("Hull", hull, (0, 0, 0)), ("Turret_Yaw", turret, TURRET)):
        writer.node(name, writer.mesh(name, [writer.primitive(*box(*shape), 0)]), place)
    shoes = []
    if shoe is not None:
        ends = np.sort((np.array(shoe) - MOVED) @ QUARTER, axis=0)
        writer.node("Shoe", writer.mesh("Shoe", [writer.primitive(*box(*ends), 0)]))
        shoes = [{"node": "Shoe", "pose": [*QUARTER.T.ravel(), *MOVED]}]
    return openness.bake(writer.bytes(), {
        "ground_y": GROUND, "turret": "Turret_Yaw", "undrawn": ["Shoe"], "shoes": shoes,
        "sources": ""})


def read(picture, row, spots, normals):
    """What a shader reads at `spots` in the block's own frame."""
    (wide, deep, layers), texels = volume_ktx2.decode(picture)
    cells = np.frombuffer(texels, np.uint8).reshape(layers, deep, wide, 4) / 255
    x, y, z = row["cells"]
    block = cells[row["first_layer"]:row["first_layer"] + y, :z, :x]
    at = (spots - row["low_m"]) / row["cell_m"] - 0.5
    first = np.floor(at).astype(int)
    value = 0
    for corner in np.ndindex(2, 2, 2):
        cell = first + corner
        value = value + block[cell[:, 1], cell[:, 2], cell[:, 0]] \
            * np.abs(1 - np.array(corner) - (at - first)).prod(1)[:, None]
    return np.clip(value[:, 3] + ((value[:, :3] * 2 - 1) * normals).sum(1), 0, 1)


def turned(vectors, eighth):
    sine, cosine = np.sin(eighth * np.pi / 4), np.cos(eighth * np.pi / 4)
    return vectors @ np.array([[cosine, 0, -sine], [0, 1, 0], [sine, 0, cosine]])


def sides_are_as_open_as_they_are(case, picture, row, low, high):
    """The middle of each side of the box, over ground that nothing but the box shades."""
    middle = (low + high) / 2
    count = 400
    steps = np.arange(count) + 0.5
    lean, turn = np.sqrt(steps / count), steps * np.pi * (3 - np.sqrt(5))
    for axis, bound in ((0, low), (0, high), (2, low), (2, high), (1, low), (1, high)):
        normal = np.zeros(3)
        normal[axis] = 1 if bound is high else -1
        spot = middle + (bound[axis] - middle[axis] + row["cell_m"] / 2 * normal[axis]) * np.abs(normal)
        if spot[1] < GROUND:
            continue
        # Directions as thick as a surface that faces `normal` weighs them.
        side = np.roll(normal, 1)
        rays = np.outer(np.sqrt(1 - lean**2), normal) + np.outer(lean * np.cos(turn), side) \
            + np.outer(lean * np.sin(turn), np.cross(normal, side))
        seen = [1.0 if ray[1] >= 0 else 1 - hidden(
            spot + ray * (GROUND - spot[1]) / ray[1] + 1e-6 * UP, UP, low, high) for ray in rays]
        with case.subTest(normal=normal):
            case.assertAlmostEqual(
                read(picture, row, spot[None], normal[None])[0], np.mean(seen), delta=NEAR)


class OneBox(unittest.TestCase):
    """Whoever looks at a tank sees each nook as dark as its shape makes it, in its own place."""

    #: Fixture data: longer than wide, no side as far from the origin as another, and two of them past
    #: the middle of a cell, which so lies closed under the surface that asks it.
    HULL = (np.array([-0.7, 0.4, -1.2]), np.array([0.93, 1.0, 0.83]))
    #: Fixture data: a block that hides next to nothing.
    CRUMB = (np.full(3, -0.04), np.full(3, 0.04))

    @classmethod
    def setUpClass(cls):
        cls.picture, cls.rows = baked(cls.HULL, cls.CRUMB)

    def test_the_ground_under_and_round_a_box(self):
        spots = np.array([(x, GROUND, z) for x in np.linspace(-2.5, 2.5, 21)
                          for z in np.linspace(-3, 3, 25)])
        for normal in (UP, np.array([0.5, np.sqrt(0.75), 0.0]), np.array([0.0, np.sqrt(0.75), -0.5])):
            with self.subTest(normal=normal):
                read_off = read(self.picture, self.rows["ground"], spots, np.tile(normal, (len(spots), 1)))
                sky = (1 + normal[1]) / 2  # leaned ground is asked of the sky over the horizon alone
                exact = np.array([1 - hidden(spot, normal, *self.HULL) / sky for spot in spots])
                self.assertLess(exact.min(), 0.3, "some of the spots lie well under the box")
                self.assertLess(np.abs(read_off - exact).max(), NEAR)

    def test_a_side_sees_half_the_sky_and_the_ground_as_open_as_it_is(self):
        sides_are_as_open_as_they_are(self, self.picture, self.rows["hull"], *self.HULL)


class OneBelt(unittest.TestCase):
    """The dark at a track's foot is the one a player looks at. Its cells are wider than the strip they
    answer for there, so one with its middle under the belt has a say in it."""

    def test_the_foot_is_as_open_as_it_is_wherever_the_belt_s_edge_falls_in_a_cell(self):
        low, high = np.array([0.0, GROUND, -2.0]), np.array([1.5, GROUND + 0.6, 2.0])
        crumb = (np.array([0.7, 0.1, -0.04]), np.array([0.78, 0.18, 0.04]))  # inside the belt
        for past in (0.02, 0.14, 0.18):
            wide = high + (past, 0, 0)
            picture, rows = baked(crumb, (crumb[0] - TURRET, crumb[1] - TURRET), (low, wide))
            spots = np.array([(wide[0] + off, GROUND, z) for off in (0.03, 0.1, 0.2, 0.4)
                              for z in (-1, 0, 1)])
            read_off = read(picture, rows["ground"], spots, np.tile(UP, (len(spots), 1)))
            exact = np.array([1 - hidden(spot, UP, low, wide) for spot in spots])
            with self.subTest(past=past):
                self.assertLess(np.abs(read_off - exact).max(), NEAR)
                sides_are_as_open_as_they_are(self, picture, rows["hull"], low, wide)


class OneTurret(unittest.TestCase):
    """What turns is met at eight headings, in the hull's blocks and in its own. A block fitted to one
    of them is right at that one, and wrong all round the tank as soon as the turret turns."""

    #: Fixture data: a gun's length off the node on one side alone.
    LONG = (np.array([-0.2, 0.0, -2.0]), np.array([0.3, 0.4, 0.5]))
    #: Fixture data: a hull inside the turret at every heading, which hides nothing by itself.
    HULL = (TURRET + (-0.04, 0.16, -0.04), TURRET + (0.04, 0.24, 0.04))

    @classmethod
    def setUpClass(cls):
        cls.picture, cls.rows = baked(cls.HULL, cls.LONG)

    def test_the_ground_answers_for_every_heading_alike(self):
        # Raised ground, close under the gun: there one heading is off by twice what is let pass.
        spots = np.array([(x, 0.5, z) for x in np.linspace(-1.5, 1.5, 7)
                          for z in np.linspace(-1.5, 1.5, 7)])
        exact = np.array([1 - np.mean([
            hidden(turned(spot - TURRET, eighth), UP, *self.LONG) for eighth in range(8)
        ]) for spot in spots])
        read_off = read(self.picture, self.rows["ground"], spots, np.tile(UP, (len(spots), 1)))
        self.assertLess(np.abs(read_off - exact).max(), NEAR)

    def test_the_turret_s_block_lies_about_its_node(self):
        """Under the gun it is dark towards the gun and open away from it, on that side alone."""
        low, high = self.LONG
        for z, dark in ((-1.5, True), (1.5 - 0.95, False)):
            spot = np.array([[0.05, -0.025, z]])
            up = read(self.picture, self.rows["turret"], spot, UP[None])[0]
            self.assertEqual(up < 0.2, dark, up)


class OneWall(unittest.TestCase):
    """A turret beside something taller that stays with the hull."""

    #: Fixture data: a flat roof, whose corners turn clear of the wall.
    ROOF = (np.array([-0.6, 0.0, -0.6]), np.array([0.6, 0.1, 0.6]))
    #: Fixture data: on one side alone, off the node both ways.
    WALL = (TURRET + (0.95, -1.4, -0.3), TURRET + (1.2, 1.2, 1.5))

    @classmethod
    def setUpClass(cls):
        cls.picture, cls.rows = baked(cls.WALL, cls.ROOF)

    def test_the_turret_s_own_block_answers_for_every_heading_alike(self):
        height = self.ROOF[1][1] + self.rows["turret"]["cell_m"] / 2
        spots = np.array([(x, height, z) for x in np.linspace(-0.5, 0.5, 5)
                          for z in np.linspace(-0.5, 0.5, 5)])
        # The roof closes all that goes down.
        low, high = self.WALL[0] * (1, 0, 1) + (TURRET + (0, height, 0)) * UP, self.WALL[1]
        for lean in ((0, 0), (0.5, 0), (0, 0.5)):
            normal = np.array([lean[0], np.sqrt(1 - np.dot(lean, lean)), lean[1]])
            exact = np.array([(1 + normal[1]) / 2 - np.mean([
                hidden(TURRET + turned(spot, eighth), turned(normal, eighth), low, high)
                for eighth in range(8)]) for spot in spots])
            read_off = read(self.picture, self.rows["turret"], spots, np.tile(normal, (len(spots), 1)))
            with self.subTest(normal=normal):
                self.assertLess(np.abs(read_off - exact).max(), NEAR)

    def test_the_ground_block_ends_in_open_sky(self):
        """The shader calls all beyond it open: a rim that is not would draw the block's outline."""
        row = self.rows["ground"]
        low, size = np.array(row["low_m"]), np.array(row["cells"]) * row["cell_m"]
        rim = np.array([low + size * (x, 0.55, z) for x, z in ((0, 0.5), (1, 0.5), (0.5, 0), (0.5, 1))])
        self.assertGreater(read(self.picture, row, np.clip(
            rim, low + row["cell_m"] / 2, low + size - row["cell_m"]), np.tile(UP, (4, 1))).min(), 0.99)


class TwoBakes(unittest.TestCase):
    """`build.py verify` tells a stale picture from rounding by `difference` alone."""

    def test_a_step_is_rounding_and_two_are_not(self):
        texels = bytearray(4 * 6)
        first = volume_ktx2.encode((1, 2, 3), [bytes(texels)])
        for off, told in ((1, False), (2, True)):
            texels[7] = off
            again = volume_ktx2.encode((1, 2, 3), [bytes(texels)])
            self.assertEqual(openness.difference(first, again) is not None, told)
        self.assertIsNotNone(openness.difference(first, volume_ktx2.encode((3, 2, 1), [bytes(24)])))
        self.assertIsNotNone(openness.difference(b"no picture", first))


if __name__ == "__main__":
    unittest.main(verbosity=2)
