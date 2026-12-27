#!/usr/bin/env python3
"""Offline tests of `ground.py` on maps drawn here: no game, no shipped map."""

import json
import math
import re
import struct
import tempfile
import unittest
import zlib
from pathlib import Path

import ground

# Fixture data throughout: a 1500 m map whose heights and paint have one sample a cell.
HALF_M = 750
CELL_M = 2 * HALF_M / ground.CELLS
SCALE_M = 60
HUT = ((-2.0, -3.0), (4.0, 5.0))  # Its frame's origin is not its middle.


def png(rows: list[bytes], bits: int, channels: int, rule: int = 0) -> bytes:
    """A square picture, every row under the PNG filter `rule`."""
    side, step = len(rows), bits // 8 * channels
    raw, above = b"", bytes(len(rows[0]))
    for row in rows:
        left, corner = bytes(step) + row, bytes(step) + above
        guess = {0: lambda a, b, c: 0, 1: lambda a, b, c: a, 2: lambda a, b, c: b, 3: lambda a, b, c: (a + b) // 2,
                 4: lambda a, b, c: min((a, b, c), key=lambda each: abs(a + b - c - each))}[rule]
        raw += bytes([rule]) + bytes((v - guess(a, b, c)) & 255 for v, a, b, c in zip(row, left, above, corner))
        above = row
    def chunk(kind: bytes, body: bytes) -> bytes:
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))
    form = struct.pack(">IIBBBBB", side, side, bits, {1: 0, 3: 2}[channels], 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", form) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


def land(root: Path, height=lambda x, z: 20.0, earth=lambda x, z: "turf", huts=((0.0, 0.0),), spawns=()) -> ground.Map:
    """A map named `drawn` under `root`: its height, m, and ground type at `(x, z)`, its huts and spawn points."""
    folder = root / "assets/maps/drawn"
    folder.mkdir(parents=True)
    hut = root / "assets/constructions/hut"
    hut.mkdir(parents=True)
    (least_x, least_z), (most_x, most_z) = HUT
    (hut / "hut.construction.ron").write_text(
        f"(elements: [(hull: [({least_x}, 0.0, {least_z}), ({most_x}, 3.0, 0.0)]), (hull: [(0.0, 0.0, {most_z})])])")
    at = lambda n: -HALF_M + n * CELL_M  # noqa: E731
    corners, middles = range(ground.CELLS + 1), [n + 0.5 for n in range(ground.CELLS)]
    heights = [b"".join(struct.pack(">H", round(height(at(c), at(r)) / SCALE_M * 65535)) for c in corners) for r in corners]
    paints = {"turf": b"\0\0\0", "earth": b"\xff\0\0", "mud": b"\0\xff\0"}
    (folder / "height.png").write_bytes(png(heights, 16, 1))
    (folder / "masks.png").write_bytes(png([b"".join(paints[earth(at(c), at(r))] for c in middles) for r in middles], 8, 3))
    (folder / "surface.ron").write_text('(base: (ground: "turf"), layers: [(ground: "earth"), (ground: "mud"), (ground: "turf")])')
    (root / "assets/terrain").mkdir()
    (root / "assets/terrain/ground_types.ron").write_text(
        "(types: {" + ", ".join(f'"{name}": (rolling_resistance: ({takes}, Fixture("test")))'
                                for name, takes in (("turf", 0.04), ("earth", 0.06), ("mud", 0.16))) + "})")
    (folder / "prototypes.ron").write_text('// Drawn.\n{\n    "hut": Construction(asset: "hut"),\n}\n')
    (folder / "level.json").write_text(json.dumps({
        "terrain": {"heightmap": {"asset": "height.png", "world_extent_xz": {"minimum": [-HALF_M] * 2, "maximum": [HALF_M] * 2},
                                  "image_axes": {"column_increases_toward": "+X", "row_increases_toward": "+Z"},
                                  "height_decode": {"offset_m": 0.0, "scale_m": SCALE_M}},
                    "masks": {"asset": "masks.png"}},
        "spawn_points": [list(at) for at in spawns],
        "instances": [{"prototype": "hut", "translation": [x, 0.0, z], "rotation": [0, 0, 0, 1], "id": f"hut_{n}"}
                      for n, (x, z) in enumerate(huts)]}))
    return ground.Map(root, "drawn")


def ahead(start: ground.Start) -> tuple[float, float]:
    """Where a pose's own text faces: the turn about +Y of the hull's -Z."""
    y, w = map(float, re.search(r"rot: \(0.0, ([-\d.]+), 0.0, ([-\d.]+)\)", start.pose()).groups())
    return -math.sin(2 * math.atan2(y, w)), -math.cos(2 * math.atan2(y, w))


class Ground(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)

    def test_a_picture_reads_under_every_row_filter(self):
        """A map's pictures are saved with whichever filter packs best; a filter read wrongly is ground
        that is not there."""
        rows = [bytes((7 * r * r + 31 * c + r * c) % 256 for c in range(6 * 2)) for r in range(6)]
        path = self.root / "picture.png"
        for rule in range(5):
            path.write_bytes(png(rows, 16, 1, rule))
            side, samples = ground.picture(path, 16, 1)
            self.assertEqual((side, list(samples)), (6, [v for row in rows for v in struct.unpack(">6H", row)]), rule)
        with self.assertRaisesRegex(ValueError, "3 channels at 8 bits"):
            ground.picture(path, 8, 3)

    def test_a_tanks_line_enters_the_house_it_brings_at_the_run_up(self):
        """A run is stated as a run-up, an angle in the house's own frame and a side offset, so that it
        means the same on every map: whatever way the ground lies, the tank's middle is the run-up from
        the bounds and its line passes the house's origin on its right by the offset."""
        for slope in ((0.02, 0.0), (-0.02, 0.0), (0.0, 0.02), (0.0, -0.02)):
            with tempfile.TemporaryDirectory() as directory:
                stage = ground.Stage(land(Path(directory), lambda x, z: 30 + slope[0] * x + slope[1] * z))
                for heading, side in ((0, 0), (90, 0), (-90, 1.5), (30, -1)):
                    start, = stage.tanks_into("hut", 1, 14, heading, side, 40)
                    _, _, x, z, turned = stage.houses[-1]
                    face = ahead(start)
                    self.assertLess(face[0] * slope[0] + face[1] * slope[1], 1e-6, "never uphill")

                    def in_house(along: float) -> tuple[float, float]:
                        dx, dz = start.x + face[0] * along - x, start.z + face[1] * along - z
                        cos, sin = math.cos(math.radians(turned)), math.sin(math.radians(turned))
                        return cos * dx - sin * dz, sin * dx + cos * dz

                    def inside(at: tuple[float, float]) -> bool:
                        return all(low <= v <= high for low, v, high in zip(HUT[0], at, HUT[1]))
                    self.assertEqual((inside(in_house(13.98)), inside(in_house(14.02))), (False, True), (slope, heading, side))
                    # In the house's frame the heading is its own, and the tank is `side` to its right.
                    a, b = in_house(0), in_house(1)
                    self.assertAlmostEqual(math.degrees(math.atan2(a[0] - b[0], a[1] - b[1])), heading, places=3)
                    right = math.cos(math.radians(heading)), -math.sin(math.radians(heading))
                    self.assertAlmostEqual(a[0] * right[0] + a[1] * right[1], side, places=2)

    def test_ground_is_level_firm_free_and_never_uphill(self):
        """What stands on a run's way, a spawn point, soft ground, a steep slope or a climb would be in its
        price. Fixture: one band of the map is fit, sloping 0.02 along +Z over turf; a hut and a spawn point
        stand in it."""
        band = lambda x: 100 < x < 300  # noqa: E731
        drawn = land(self.root, lambda x, z: 30 + 0.02 * z if band(x) else 30 + 10 * (round(x / CELL_M) % 2),
                     lambda x, z: "turf" if z < 500 else "mud", huts=((200, -600),), spawns=((200, -300),))
        starts = ground.Stage(drawn).tanks(8, 60)
        for start in starts:
            self.assertTrue(110 < start.x < 290 and start.z < 500, start)
            self.assertGreater(min(math.dist((start.x, start.z + back), at) for back in range(-60, 1, 5)
                                   for at in ((200, -600), (200, -300))), 6, start)
            self.assertLess(ahead(start)[1], -0.99, "downhill, toward -Z")
        self.assertEqual(starts, ground.Stage(drawn).tanks(8, 60), "the same words, the same numbers")

    def test_a_run_up_lies_where_slopes_carry_a_tank_nobody_steers_no_further_than_its_house_leaves_room(self):
        """A slope across the way turns a tank downhill, so far more over a long run-up than a short one, and
        the house stands further out on one side of its line than on the other. Fixture: turf 60 m wide
        between mud, so that every way lies along Z, tilted along X by a slope that carries a tank 2.4 m
        off in 100 m: more than half the 3.9 m to the hut's left, less than half the 5.9 m to its right."""
        tilted = lambda slope: ground.Stage(land(Path(directory), lambda x, z: 30 + slope * x,  # noqa: E731
                                                 lambda x, z: "turf" if abs(x) < 30 else "mud", huts=((600, 600),)))
        for slope in (0.0145, -0.0145):
            with tempfile.TemporaryDirectory() as directory:
                start, = tilted(slope).tanks_into("hut", 1, 100, 0, 0, 120)
                right = -ahead(start)[1]
                self.assertLess(right * slope, 0, "downhill to its right")
        with tempfile.TemporaryDirectory() as directory:
            stage = tilted(0.0145)
            self.assertEqual(len(stage.tanks_into("hut", 1, 50, 0, 0, 120)), 1)
            with self.assertRaisesRegex(ground.NoGround, r"after 200 m: .* at best \d\.\d m further off its line"):
                stage.tanks_into("hut", 1, 200, 0, 0, 220)

    def test_ground_the_map_does_not_have_is_refused_naming_it(self):
        """No other place is put in its stead: the operator reads what the map lacks."""
        stage = ground.Stage(land(self.root, earth=lambda x, z: "turf" if x < -700 else "mud"))
        with self.assertRaisesRegex(ground.NoGround, "drawn has no free ground for 12 tanks.* 12 strips 312 m long and 13 m wide"):
            stage.tanks(12, 300)
        with self.assertRaisesRegex(ground.NoGround, "no_such is no construction"):
            stage.tanks_into("no_such", 1, 14, 0, 0, 20)

    def test_the_copy_adds_the_houses_and_takes_nothing_away(self):
        """The rest of the match stays what it is. The copy reads as a map again, its brought houses
        standing on ground that was free."""
        drawn = land(self.root / "own", huts=((0, 0), (300, 300)))
        stage = ground.Stage(drawn)
        starts = stage.tanks_into("hut", 3, 14, 90, 0, 22)
        fallen = stage.fells([{"at_s": 1, "kind": "hut", "count": 2}, {"at_s": 1, "kind": "hut", "count": 1}])
        brought = [start.target for start in starts] + [name for event in fallen for name in event["instances"]]
        self.assertEqual([len(event["instances"]) for event in fallen], [2, 1])
        top = ground.staged(drawn, stage.files(), self.root / "game")
        copy = ground.Map(top, "drawn")
        self.assertEqual(copy.level["instances"][:2], drawn.level["instances"])
        self.assertEqual([placed["id"] for placed in copy.level["instances"][2:]], brought)
        self.assertEqual(len(set(brought)), 6)
        self.assertEqual({**copy.level, "instances": 0}, {**drawn.level, "instances": 0})
        self.assertIn('"hut": Construction(asset: "hut")', (copy.folder / "prototypes.ron").read_text())
        for placed in copy.level["instances"][2:]:
            c, r = (int((placed["translation"][axis] + HALF_M) / CELL_M) for axis in (0, 2))
            self.assertEqual((drawn.taken[r][c], copy.taken[r][c]), (False, True), placed)
        kept = {path.relative_to(drawn.root) for path in drawn.root.rglob("*") if path.is_file()}
        self.assertEqual([path for path in kept if not (top / path).is_file()], [])
        # Made again over an old copy, and the map's own files untouched by it.
        ground.staged(drawn, {name: text for name, text in stage.files().items()}, top)
        self.assertEqual(json.loads((drawn.folder / "level.json").read_text())["instances"], drawn.level["instances"])

    def test_a_collapse_that_cannot_be_read_is_refused(self):
        """The recorder fires its events in the order of the list, on its own clock."""
        stage = ground.Stage(land(self.root))
        good = {"at_s": 2, "kind": "hut", "count": 1}
        for bad in (None, [None], [good | {"at_s": -1}], [good | {"at_s": math.nan}], [good | {"count": 0}],
                    [good | {"count": True}], [good | {"kind": 1}], [good | {"instances": []}], [good, good | {"at_s": 1}]):
            with self.assertRaisesRegex(ValueError, "a collapse wants", msg=str(bad)):
                stage.fells(bad)

    def test_a_logs_map_is_the_one_its_server_states(self):
        line = "server: build: OVERMATCH rev=1 ver=0.1 wire=00000000000000bb map=00000000000000aa features= debug_assertions=true\n"
        self.assertEqual(ground.digest("x\n" + line), "00000000000000aa")
        for log in ("", line.replace("server: build", "client: build"), line + line.replace("aa", "ab")):
            with self.assertRaisesRegex(ValueError, "map digests"):
                ground.digest(log)


if __name__ == "__main__":
    unittest.main()
