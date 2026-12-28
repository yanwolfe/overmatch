"""The ground a run's tanks and houses stand on: the video game's instruments for its building model
(game state only, stdlib only).

A run brings its own houses. It says what it needs in words that hold on any map: a kind of
construction, how many, the run-up, the angle; or open ground for so many tanks. A `Stage` finds the
ground in the played map's own files, stands the houses on it, and writes a copy of the map with them
added and nothing taken away, which the server and its clients are started on. So a run never depends
on what stands beside a house of the map's, and nothing about a place is written down. Ground the map
does not have is refused, naming what is missing (`NoGround`); no other is put in its stead.

The same map and the same words give the same numbers on every machine: ground is chosen among whole
cells and quarter turns, by plain arithmetic, and what is written is rounded.

A KIND is a construction asset's name (`house_1`). A HEADING is in the construction's own frame,
degrees: 0 drives along its -Z and a positive one turns toward -X, as the ram recipe's does in the
world (`src/net/ram.rs`). A SIDE offset moves the tank's line to the heading's right of the
construction's middle. A RUN-UP is from the tank's middle to where its line enters the construction's
bounds, eaves included.
"""

from __future__ import annotations

import functools
import json
import math
import re
import shutil
import struct
import sys
import zlib
from array import array
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.append(str(ROOT / "scripts" / "prop"))
import ron  # noqa: E402

# Resolution: the map is searched in this many cells a side, 11.7 m on a 1500 m map: about two tanks.
CELLS = 128
# Resolution: a slope is read over this length, m, about a tank's own: a ditch shows, a clod does not.
SLOPE_OVER_M = 6.0
# Resolution: the steepest ground a run stands on. A tank climbs far more; under this a held 15 km/h
# stays held, so a price is of the work and not of the hill.
STEEPEST = 0.12
# MEASURED: nobody steers a scripted tank, and a slope across its way turns its course downhill, by this many
# radians a metre for each unit of slope: 0.033 and 0.017 for the two of ten village rams with 7 to 8 % across
# 50 m of way (8.0 and 1.7 m off), none to be seen under 2 %. The greater is taken.
TURNS = 0.033
# MEASURED: on ground steeper than this a tank slides as it settles and sets out off its course, by this many
# radians: 0.16 m and 0.10 for the one of nine village rams that stood on 0.10. The others stood on at most
# 0.078 and were within 0.02 of their course after 5 m.
STANDS = 0.08
SETS_OUT = 0.1
# Resolution: the share of the room beside a construction that slopes may take; the rest is for bumps, which
# carried a tank up to 2.1 m off in 50 m of level ground.
SLOPES_SHARE = 0.5
# DERIVED: the most that rolling and climb may take together, as a share of a tank's weight, over a
# run's way. A tank that climbed 4 to 7 m over 198 m of turf (0.063 to 0.078 in all) reached 91 % of
# governed speed under a margin of 2; at 0.059 it reaches the 95 % a governed contact wants.
RESISTANCE = 0.055
# Resolution: the softest ground anywhere in it: ploughed earth (0.062) passes, mud (0.16), in which a
# tank bogs, does not.
SOFTEST = 0.08
# Resolution: kept free about a map's spawn point, m: a tank and its first turn.
SPAWN_ROOM_M = 12.0
# Resolution: tanks in a row, before the next row begins.
ABREAST = 10
# Resolution: between two tanks' ways, m, beside the widest thing on each: neither meets what the
# other breaks.
APART_M = 9.0
# DERIVED: the lineup's widest tank over its belts, m: 2 x 1.773 (MEASURED, the outer edge of its model's
# `Link`), and an eighth of a metre beside each belt.
TANK_M = 3.8
# Resolution: kept before a way's start and past its end, m: half a hull, and its braking.
ENDS_M = 6.0

# Ahead and to the right, (x, z), for a way's heading in quarter turns from -Z toward -X.
AHEAD = ((0, -1), (-1, 0), (0, 1), (1, 0))
RIGHT = ((1, 0), (0, -1), (-1, 0), (0, 1))


class NoGround(ValueError):
    """The played map has no such ground; the message names what is missing."""


def whole(value: object) -> bool:
    """A count a file may state."""
    return type(value) is int and value > 0


def number(value: object) -> bool:
    """A finite number a file may state; an integer too large for a float is none."""
    try:
        return type(value) in (int, float) and math.isfinite(value)
    except OverflowError:
        return False


def turn(degrees: float) -> tuple[float, float]:
    """A turn about +Y as a quaternion's y and w, rounded so that every machine writes the same."""
    half = math.radians(degrees % 360) / 2
    return round(math.sin(half), 7), round(math.cos(half), 7)


def rounded(at: tuple[float, float]) -> tuple[float, float]:
    return round(at[0], 3), round(at[1], 3)


@dataclass(frozen=True)
class Start:
    """Where a tank stands, to the millimetre, and the world heading it drives, degrees; and the
    construction it meets."""
    x: float
    z: float
    heading_deg: float
    target: str | None

    def pose(self) -> str:
        """One of a harness script's `spawn_poses`."""
        y, w = turn(self.heading_deg)
        return f"(at: ({self.x:.3f}, {self.z:.3f}), rot: (0.0, {y:.7f}, 0.0, {w:.7f}))"


def picture(path: Path, bits: int, channels: int) -> tuple[int, array]:
    """A square PNG's side and samples, row by row. Refuses any but plain rows of that depth."""
    data = path.read_bytes()
    side, height, *form = struct.unpack(">IIBBBBB", data[16:29])
    if data[:8] != b"\x89PNG\r\n\x1a\n" or side != height or form != [bits, {1: 0, 3: 2}[channels], 0, 0, 0]:
        raise ValueError(f"{path}: wants a plain square PNG of {channels} channels at {bits} bits")
    packed, at = [], 8
    while at < len(data):
        size = struct.unpack(">I", data[at:at + 4])[0]
        if data[at + 4:at + 8] == b"IDAT":
            packed.append(data[at + 8:at + 8 + size])
        at += size + 12
    raw = zlib.decompress(b"".join(packed))
    step = channels * bits // 8
    stride = side * step
    out, above = bytearray(), bytes(stride)
    for start in range(0, len(raw), stride + 1):
        rule, line = raw[start], bytearray(raw[start + 1:start + 1 + stride])
        for i in range(stride) if rule else ():
            left, up = line[i - step] if i >= step else 0, above[i]
            if rule == 1:
                guess = left
            elif rule == 2:
                guess = up
            elif rule == 3:
                guess = (left + up) >> 1
            else:
                corner = above[i - step] if i >= step else 0
                to_left, to_up, to_corner = abs(up - corner), abs(left - corner), abs(left + up - 2 * corner)
                guess = left if to_left <= to_up and to_left <= to_corner else up if to_up <= to_corner else corner
            line[i] = (line[i] + guess) & 255
        out += line
        above = line
    samples = array("H" if bits == 16 else "B", bytes(out))
    if bits == 16 and sys.byteorder == "little":
        samples.byteswap()
    return side, samples


@functools.lru_cache(maxsize=None)
def bounds(root: Path, kind: str) -> tuple[tuple[float, float], tuple[float, float]]:
    """A construction's bounds seen from above, `(x, z)` least and greatest in its own frame: over its
    elements' hulls, as the game's (`ConstructionKind::bounds`)."""
    path = root / f"assets/constructions/{kind}/{kind}.construction.ron"
    if not path.is_file():
        raise NoGround(f"{kind} is no construction: there is no {path}")
    points = [point for hull in re.findall(r"\bhull: \[(.*?)\]", path.read_text(), re.S)
              for point in re.findall(r"\(([^,()]+),[^,()]+,([^,()]+)\)", hull)]
    xs, zs = zip(*((float(x), float(z)) for x, z in points))
    return (min(xs), min(zs)), (max(xs), max(zs))


def parts(samples: int) -> list[slice]:
    """A row of samples parted into the map's cells."""
    edges = [n * samples // CELLS for n in range(CELLS + 1)]
    return [slice(a, b) for a, b in zip(edges, edges[1:])]


def reach(least: tuple[float, float], most: tuple[float, float]) -> float:
    """How far bounds go from the frame's origin, whichever way the construction is turned."""
    x, z = (max(-low, high) for low, high in zip(least, most))
    return math.sqrt(x * x + z * z)


class Map:
    """A map as the game reads it, `assets/maps/<id>/` under `root`, cell by cell: the steepest slope,
    what rolling takes at most, and whether a construction or a spawn point is there."""

    def __init__(self, root: Path, name: str):
        self.root, self.name, self.folder = root, name, root / "assets/maps" / name
        self.level = json.loads((self.folder / "level.json").read_text())
        land = self.level["terrain"]["heightmap"]
        self.half = land["world_extent_xz"]["maximum"][0]
        self.cell_m = 2 * self.half / CELLS
        down = land["image_axes"]["row_increases_toward"] == "+Z"
        self._read_heights(picture(self.folder / land["asset"], 16, 1), land["height_decode"]["scale_m"], down)
        self._read_paint(picture(self.folder / self.level["terrain"]["masks"]["asset"], 8, 3), down)
        self._read_placements()

    def _read_heights(self, heights: tuple[int, array], scale_m: float, down: bool):
        """The outermost samples lie on the map's edge."""
        side, samples = heights
        cells, over = parts(side - 1), max(1, round(SLOPE_OVER_M * (side - 1) / (2 * self.half)))
        rows = [samples[r * side:(r + 1) * side] for r in range(side)]
        rows = rows if down else rows[::-1]
        per_step = scale_m / 65535 / (over * 2 * self.half / (side - 1))
        self.steep = []
        for band in cells:
            steepest = [0] * CELLS
            for r in range(band.start, band.stop):
                row = rows[r]
                across = [abs(a - b) for a, b in zip(row[over:], row)] + [0] * over
                along = [abs(a - b) for a, b in zip(rows[min(r + over, side - 1)], row)]
                steepest = [max(most, *across[span], *along[span]) for most, span in zip(steepest, cells)]
            self.steep.append([most * per_step for most in steepest])
        corners = [span.start for span in cells] + [side - 1]
        self.corner_m = [[rows[r][c] * scale_m / 65535 for c in corners] for r in corners]

    def height_m(self, x: float, z: float) -> float:
        """Between the cells' corners: a tank's length and more, as its course answers to the ground."""
        (c, a), (r, b) = (divmod((at + self.half) / self.cell_m, 1) for at in (x, z))
        near, far = self.corner_m[int(r)], self.corner_m[int(r) + 1]
        return (1 - b) * ((1 - a) * near[int(c)] + a * near[int(c) + 1]) + b * ((1 - a) * far[int(c)] + a * far[int(c) + 1])

    def _read_paint(self, paint: tuple[int, array], down: bool):
        """The ground types blended by the painted weights (`terrain_blend::print_weights`)."""
        side, samples = paint
        surface = ron.load(str(self.folder / "surface.ron"))
        types = ron.load(str(self.root / "assets/terrain/ground_types.ron"))["types"]
        takes = [types[pack["ground"]]["rolling_resistance"][0] for pack in (surface["base"], *surface["layers"])]
        self.rolling, self.softest = [], []
        for band in parts(side):
            rolling, softest = [], []
            for span in parts(side):
                found = []
                # Resolution: every other texel, 2.9 m apart on a 1500 m map.
                for r in range(band.start, band.stop, 2):
                    for c in range(span.start, span.stop, 2):
                        at = 3 * ((r if down else side - 1 - r) * side + c)
                        painted = [samples[at + n] / 255 for n in range(3)]
                        weights = [max(1 - sum(painted), 0.0), *painted]
                        found.append(sum(w * t for w, t in zip(weights, takes)) / sum(weights))
                rolling.append(sum(found) / len(found))
                softest.append(max(found))
            self.rolling.append(rolling)
            self.softest.append(softest)

    def _read_placements(self):
        kinds, built = {}, set()
        for key, kind in ron.load(str(self.folder / "prototypes.ron")).items():
            box = (bounds(self.root, kind["asset"]) if kind["__struct__"] == "Construction"
                   else tuple((kind[corner][0], kind[corner][2]) for corner in ("min", "max")))
            kinds[key] = reach(*box)
            if kind["__struct__"] == "Construction":
                built.add(key)
        self.construction = next((placed["id"] for placed in self.level["instances"] if placed["prototype"] in built), None)
        self.taken = [[False] * CELLS for _ in range(CELLS)]
        for placed in self.level["instances"]:
            self._take(placed["translation"][0], placed["translation"][2], kinds[placed["prototype"]])
        for x, z in self.level["spawn_points"]:
            self._take(x, z, SPAWN_ROOM_M)

    def _take(self, x: float, z: float, room: float):
        """Mark every cell that a circle touches."""
        least_c, most_c, least_r, most_r = (min(max(int((at + self.half) / self.cell_m), 0), CELLS - 1)
                                            for at in (x - room, x + room, z - room, z + room))
        for r in range(least_r, most_r + 1):
            for c in range(least_c, most_c + 1):
                self.taken[r][c] = True


def map_id(source: str) -> str:
    """The map that `source`, a build's `src/map.rs`, plays."""
    found = re.findall(r'\bMAP_ID: &str = "(.*?)";', source)
    if len(found) != 1:
        raise ValueError("src/map.rs names no one MAP_ID that this reader finds")
    return found[0]


@functools.lru_cache(maxsize=None)
def played() -> Map:
    """The map this checkout's game plays, read once a process."""
    return Map(ROOT, map_id((ROOT / "src/map.rs").read_text()))


class Stage:
    """One run's ground on a map, and the houses it brings."""

    def __init__(self, land: Map):
        self.land = land
        self.taken = [list(row) for row in land.taken]
        self.houses: list[tuple[str, str, float, float, float]] = []  # id, kind, x, z, turn in degrees

    def _drift_m(self, at, run_up_m: float, side_m: float) -> float:
        """How far to the right of its line, `side_m` right of the strip's middle, slopes carry a tank that
        nobody steers over the run-up of the strip `at`."""
        def slope(along: float, ahead: float, right: float) -> float:
            behind, before = (self.land.height_m(*at(along + way * ahead, side_m + way * right)) for way in (-TANK_M / 2, TANK_M / 2))
            return (before - behind) / TANK_M

        across = slope(ENDS_M, 0, 1)
        course, off = -math.copysign(SETS_OUT, across) if math.hypot(across, slope(ENDS_M, 1, 0)) > STANDS else 0.0, 0.0
        step = run_up_m / math.ceil(run_up_m / TANK_M)
        for n in range(round(run_up_m / step)):
            course -= TURNS * slope(ENDS_M + (n + 0.5) * step, 0, 1) * step
            off += course * step
        return off

    def _strips(self, count: int, length_m: float, width_m: float, what: str, past_m=None) -> list:
        """The most level free ground for `count` strips side by side, in rows of `ABREAST`: for each, the
        function from metres along and to the right of its middle line to the world, and its heading in
        quarter turns. `past_m`, of such a function, is how far slopes carry the strip's tank past the room
        its construction leaves it, m: at most 0 on every strip. The ground is taken from here on."""
        land, cell = self.land, self.land.cell_m
        abreast = min(count, ABREAST)
        rows = -(-count // abreast)
        long, wide = (math.ceil(size / cell) for size in (rows * length_m, abreast * width_m))

        def lanes(quarter: int, top: int, left: int, tall: int, broad: int) -> list:
            ahead, right = AHEAD[quarter], RIGHT[quarter]
            middle = [(start + size / 2) * cell - land.half for start, size in ((left, broad), (top, tall))]

            def lane(n: int):
                row, column = divmod(n, abreast)

                def at(along: float, aside: float = 0.0) -> tuple[float, float]:
                    along += row * length_m - rows * length_m / 2
                    aside += (column - (abreast - 1) / 2) * width_m
                    return tuple(m + a * along + r * aside for m, a, r in zip(middle, ahead, right))
                return at
            return [lane(n) for n in range(count)]

        best, least_past = None, math.inf
        for quarter in range(4):
            tall, broad = (long, wide) if quarter % 2 == 0 else (wide, long)
            for top in range(1, CELLS - tall):
                for left in range(1, CELLS - broad):
                    steepest = 0.0
                    for r in range(top, top + tall):
                        taken, soft = self.taken[r][left:left + broad], land.softest[r][left:left + broad]
                        steepest = max(steepest, max(land.steep[r][left:left + broad]))
                        if any(taken) or max(soft) > SOFTEST or steepest > (best[0] if best else STEEPEST):
                            break
                    else:
                        if best and steepest == best[0]:
                            continue
                        corners = land.corner_m
                        near, far = ((corners[top], corners[top + tall]) if quarter % 2 == 0 else
                                     ([row[left] for row in corners], [row[left + broad] for row in corners]))
                        span = slice(left, left + broad + 1) if quarter % 2 == 0 else slice(top, top + tall + 1)
                        rise = (sum(far[span]) - sum(near[span])) / len(near[span])
                        climbs = -rise if quarter in (0, 1) else rise
                        rolls = sum(sum(land.rolling[r][left:left + broad]) for r in range(top, top + tall)) / (tall * broad)
                        if rolls + climbs / (long * cell) > RESISTANCE:
                            continue
                        if past_m:
                            past = max(map(past_m, lanes(quarter, top, left, tall, broad)))
                            least_past = min(least_past, past)
                            if past > 0:
                                continue
                        best = steepest, quarter, top, left, tall, broad
        if best is None:
            sloped = "" if least_past == math.inf else (
                f". Where all that is so, slopes across its way carry a tank that nobody steers at best {least_past:.1f} m "
                "further off its line than its construction leaves room for")
            raise NoGround(f"the map {land.name} has no free ground for {what}: {count} strips {length_m:.0f} m long and "
                           f"{width_m:.0f} m wide, {abreast} side by side, no slope over {STEEPEST:g}, and rolling and climb "
                           f"taking at most {RESISTANCE:g} of a tank's weight{sloped}")
        _, quarter, top, left, tall, broad = best
        # A cell is kept free about it, so two groups of one run stand apart.
        for r in range(top - 1, top + tall + 1):
            for c in range(left - 1, left + broad + 1):
                self.taken[r][c] = True
        return [(at, quarter) for at in lanes(quarter, top, left, tall, broad)]

    def _bring(self, kind: str, x: float, z: float, turn_deg: float) -> str:
        name = f"brought_{kind}_{len(self.houses) + 1:02d}"
        self.houses.append((name, kind, *rounded((x, z)), turn_deg))
        return name

    def tanks_into(self, kind: str, count: int, run_up_m: float, heading_deg: float, side_m: float,
                   drives_m: float) -> list[Start]:
        """`count` tanks, each `run_up_m` before a `kind` of its own that it drives into, on over
        `drives_m` from where it stands."""
        least, most = bounds(self.land.root, kind)
        angle = math.radians(heading_deg)
        ahead, right = (-math.sin(angle), -math.cos(angle)), (math.cos(angle), -math.sin(angle))
        # Where the tank's line crosses in to the bounds, along it from abreast of the middle.
        enters = max(((low if a > 0 else high) - side_m * r) / a
                     for low, high, a, r in zip(least, most, ahead, right) if abs(a) > 1e-9)
        sides = [x * right[0] + z * right[1] - side_m for x in (least[0], most[0]) for z in (least[1], most[1])]

        def past_m(at) -> float:
            # Off its line by more than the bounds' edge and half its own width, a hull goes by.
            off = self._drift_m(at, run_up_m, side_m)
            return max(off - SLOPES_SHARE * (max(sides) + TANK_M / 2), -off + SLOPES_SHARE * (min(sides) - TANK_M / 2))

        room = reach(least, most)
        length = 2 * ENDS_M + max(drives_m, run_up_m - enters + room)
        starts = []
        for at, quarter in self._strips(count, length, 2 * max(room, abs(side_m) + TANK_M / 2) + APART_M,
                                        f"{count} tanks that each drive {drives_m:.0f} m, into a {kind} after {run_up_m:.0f} m", past_m):
            name = self._bring(kind, *at(ENDS_M + run_up_m - enters), 90 * quarter - heading_deg)
            starts.append(Start(*rounded(at(ENDS_M, side_m)), 90.0 * quarter, name))
        return starts

    def tanks(self, count: int, drives_m: float) -> list[Start]:
        """`count` tanks on open ground, each with `drives_m` before it."""
        return [Start(*rounded(at(ENDS_M)), 90.0 * quarter, None)
                for at, quarter in self._strips(count, drives_m + 2 * ENDS_M, TANK_M + APART_M,
                                                f"{count} tanks that each drive {drives_m:.0f} m")]

    def fells(self, events: list) -> list[dict]:
        """The collapses a file states, `{at_s, kind, count}` in ascending time, as the recorder's events
        (`src/net/loadtest.rs`): each brings houses that no tank drives into, felled together at `at_s`."""
        out, before = [], 0.0
        for event in events:
            if (not isinstance(event, dict) or set(event) != {"at_s", "kind", "count"} or not number(event["at_s"])
                    or event["at_s"] < before or not isinstance(event["kind"], str) or not whole(event["count"])):
                raise ValueError(f"a collapse wants an at_s no earlier than the last one's, a kind and a count; got {json.dumps(event)}")
            before, kind, count = event["at_s"], event["kind"], event["count"]
            size = 2 * reach(*bounds(self.land.root, kind)) + APART_M
            out.append({"at_s": before, "instances": [self._bring(kind, *at(size / 2), 90 * quarter) for at, quarter in
                                                      self._strips(count, size, size, f"{count} {kind}")]})
        return out

    def bystander(self) -> str:
        """A construction of the map's own, for a recorder that must name one while nothing breaks."""
        if self.land.construction is None:
            raise NoGround(f"the map {self.land.name} has no construction, and the recorder must name one")
        return self.land.construction

    def files(self) -> dict[str, str]:
        """The two files of the map that name its placements, with the houses added."""
        level = dict(self.land.level, instances=list(self.land.level["instances"]))
        for name, kind, x, z, turn_deg in self.houses:
            y, w = turn(turn_deg)
            level["instances"].append({"prototype": f"brought_{kind}", "translation": [x, 0.0, z],
                                       "rotation": [0.0, y, 0.0, w], "id": name})
        kinds = "".join(f'\n    "brought_{kind}": Construction(asset: "{kind}"),'
                        for kind in sorted({kind for _, kind, *_ in self.houses}))
        library, opened = re.subn(r"(?m)^\{", "{" + kinds, (self.land.folder / "prototypes.ron").read_text(), count=1)
        if not opened:
            raise ValueError(f"{self.land.folder}/prototypes.ron opens no map at a line's start")
        return {"level.json": json.dumps(level) + "\n", "prototypes.ron": library}


def staged(land: Map, files: dict[str, str], top: Path) -> Path:
    """`top` made an asset root for `BEVY_ASSET_ROOT`: the map with `files` (`Stage.files`) for its own,
    everything else linked."""
    shutil.rmtree(top, ignore_errors=True)
    folder = top / "assets/maps" / land.name
    folder.mkdir(parents=True)
    for source, into in ((land.root / "assets", top / "assets"), (land.folder, folder)):
        for entry in source.iterdir():
            if entry.name not in files and entry.name != "maps":
                (into / entry.name).symlink_to(entry)
    for name, text in files.items():
        (folder / name).write_text(text)
    return top


def digest(log: str) -> str:
    """The digest of the map a server played, a run's houses in it, as its build line states it
    (`src/net/compatibility.rs`): a price holds for this map alone."""
    found = set(re.findall(r"\bserver: build: .*? map=([0-9a-f]{16})\b", log))
    if len(found) != 1:
        raise ValueError(f"the server's log states {len(found)} map digests, not one")
    return found.pop()
