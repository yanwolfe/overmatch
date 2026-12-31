"""How much of the sky every spot on and round a tank sees, worked out once for each of its years.

`bake` answers with a 3D picture and the certificate's rows for it. The picture holds three blocks of
cells, one over the other: HULL and TURRET, each fixed to the part it is named after, for whatever
stands near its surface; GROUND, fixed to the hull, for the ground under and round the tank. A cell
is RGBA8: `a` in alpha and `b / 2 + 1/2` in the colours, and the share of the sky open to a surface
that faces `n` is `clamp(a + b·n, 0, 1)`. Outside a block all of it is.

Where the belts lie, what turns with the turret, how high the hull stands and which nodes are never
drawn is the game's to say (`asset_verify --stance`). Nothing here knows a tank.

    A ray that meets the tank is closed.
    One that meets the ground at rest is as open as that spot of it is.
    The part that turns against a block's own is met at eight headings, and the answers averaged.

Stdlib and numpy only. The arithmetic that decides which ray meets what is plain float32 products and
sums, the same on every machine, so two bakes of one tank differ by rounding alone.
"""

from __future__ import annotations

import os
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "visuals"))

import glb_ktx2  # noqa: E402  — the paths above are what make these importable
import trio  # noqa: E402
import volume_ktx2  # noqa: E402

#: The blocks, in the order their layers stand in the picture.
BLOCKS = ("hull", "turret", "ground")

# Resolutions: how finely the light is worked out and kept.

#: Edge of a cell of the tank's blocks, m: the gap between two wheels is three of them wide.
TANK_CELL_M = 0.05
#: Edge of a cell of the ground block, m. The ground at a belt's foot is off the rays there by 0.007 to
#: 0.009 on average (MEASURED, two tanks); 0.1 would take eight times the memory.
GROUND_CELL_M = 0.2
#: Edge of a spot of the ground a ray from the tank may meet, m.
SPOT_M = 0.05
#: Rings of directions from straight down to straight up, each standing for the same share of the
#: sphere. A ray is one part in some hundreds, about one step of a stored cell.
RINGS = 20
#: Headings the turret is met at. Every ring holds a multiple of it, so a turned ray is again a ray.
HEADINGS = 8
#: Edge of a pixel of the pictures a part is taken in along each ray, m.
PIXEL_M = 0.02
#: How far ahead of a spot a surface must stand to close a ray, m: its own surface does not.
AHEAD_M = 0.03
#: A cell with less of the sphere open than this lies in something solid.
CLOSED = 0.01
#: How often a closed cell may take its open neighbours' value: three cells deep.
FILLS = 3

#: Free cells round the tank in its own blocks: a surface asks half a cell off itself, and a wheel moves.
MARGIN_CELLS = 3
#: How far the ground block reaches past the tank, m, and over how much of that it eases to open.
#: What it leaves out beyond is 2 to 5 % of the sky at its edge (MEASURED, the wider of two tanks).
GROUND_REACH_M = 3.5
EASE_M = 1.0
#: How far the ground block reaches under and over the ground at rest, m: a tank on a slope, over a
#: crest or on its belly still has its ground in it.
GROUND_BELOW_M, GROUND_ABOVE_M = 2.0, 1.6

#: How much of a cell's fit answers for straight up, which dust and rain ask everywhere, and how much
#: for every direction alike, which settles a cell no surface stands near.
UP_SHARE, EVEN_SHARE = 0.15, 0.05

UP = np.array([0.0, 1.0, 0.0])


def _unit(vectors):
    vectors = np.asarray(vectors, dtype=np.float64)
    return vectors / np.linalg.norm(vectors, axis=-1, keepdims=True)


#: The directions a tank block is fitted to: the 26 from a cell to its neighbours.
FACINGS = _unit([(x, y, z) for x in (-1, 0, 1) for y in (-1, 0, 1) for z in (-1, 0, 1)
                 if (x, y, z) != (0, 0, 0)])
#: The directions the ground block is fitted to: within 40° of the hull's up.
LEANS = np.array([UP] * 4 + [
    (np.sin(lean) * np.cos(turn), np.cos(lean), np.sin(lean) * np.sin(turn))
    for lean in np.radians([12.0, 25.0, 38.0]) for turn in np.arange(16) * np.pi / 8
])


# ── what is drawn, and where ─────────────────────────────────────────────────────────────────────

def _rotation(quaternion):
    x, y, z, w = quaternion
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def under(parent, node):
    """Where a glTF node stands whose parent stands at `parent`: a 3x4 matrix each."""
    turn = _rotation(node.get("rotation", (0, 0, 0, 1))) * node.get("scale", (1, 1, 1))
    return np.column_stack([parent[:, :3] @ turn,
                            parent[:, :3] @ np.array(node.get("translation", (0, 0, 0))) + parent[:, 3]])


def placed(matrix, points):
    """`points` under `matrix`, to a micrometre: a platform's own matrix product may differ in its last
    bit."""
    return np.round((points @ matrix[:, :3].T + matrix[:, 3]) * 2**20) / 2**20


def stood(js, turret, without):
    """`(name, place, "hull" or "turret", node)` of every node of the model `js` with all at rest, one after
    what it hangs from: which of the two it rides, the node `turret` being the second, and its place in the
    model's own frame. The nodes `without` go with all that hangs from them."""

    def walk(index, parent, part):
        node = js["nodes"][index]
        name = node.get("name")
        if name in without:
            return
        part = "turret" if name == turret else part
        here = under(parent, node)
        yield name, here, part, node
        for child in node.get("children", []):
            yield from walk(child, here, part)

    for root in js["scenes"][js.get("scene", 0)]["nodes"]:
        yield from walk(root, np.eye(3, 4), "hull")


def drawn(view_glb, stance):
    """`({"hull": [triangles of each drawn node], "turret": [...]}, the hull's shoes among them, the
    turret's place)`, all in the model's own frame: `[n, 3 corners, xyz]`, wound outwards."""
    js, _ = glb_ktx2.parse_glb(view_glb, "<view>")
    of_mesh = {}
    for (name, _), corners in trio.triangles(view_glb, len(js["meshes"])).items():
        of_mesh.setdefault(name, []).append(np.frombuffer(corners, np.float32).reshape(-1, 3))
    meshes = [np.concatenate(of_mesh[mesh.get("name") or index]).astype(np.float64)
              for index, mesh in enumerate(js["meshes"])]
    nodes = js["nodes"]
    parts = {"hull": [], "turret": []}
    places = {}
    for name, here, part, node in stood(js, stance["turret"], stance["undrawn"]):
        places[name] = here
        if "mesh" in node:
            parts[part].append(placed(here, meshes[node["mesh"]]).reshape(-1, 3, 3))
    shoe_mesh = {node.get("name"): node["mesh"] for node in nodes if "mesh" in node}
    shoes = []
    for shoe in stance["shoes"]:
        pose = np.array(shoe["pose"], dtype=np.float64).reshape(4, 3).T
        corners = placed(pose, meshes[shoe_mesh[shoe["node"]]]).reshape(-1, 3, 3)
        # A left shoe is its right one mirrored, which turns its triangles inside out.
        shoes.append(corners if np.linalg.det(pose[:, :3]) > 0 else corners[:, ::-1])
    parts["hull"] += shoes
    return parts, shoes, places[stance["turret"]]


def strewn(triangles, step):
    """Points on `triangles` no more than `step` apart: `(points, which triangle each is on)`. Rows run
    from a triangle's sharpest corner to the edge across from it."""
    edges = np.linalg.norm(triangles[:, [1, 2, 0]] - triangles[:, [2, 0, 1]], axis=2)
    sharp = edges.argmin(1)
    every = np.arange(len(triangles))
    tip, left, right = (triangles[every, (sharp + corner) % 3] for corner in range(3))
    rows = np.maximum(np.ceil(edges.max(1) / step), 1).astype(int)
    of = np.repeat(every, rows + 1)
    down = (np.arange(len(of)) - np.repeat(np.cumsum(rows + 1) - rows - 1, rows + 1)) / rows[of]
    along = np.ceil(down * edges[every, sharp][of] / step).astype(int)
    row = np.repeat(np.arange(len(of)), along + 1)
    across = np.arange(len(row)) - np.repeat(np.cumsum(along + 1) - along - 1, along + 1)
    across = across / np.maximum(along, 1)[row]
    of, down = of[row], down[row][:, None]
    points = tip[of] + down * ((left - tip)[of] + across[:, None] * (right - left)[of])
    return points, of


class Surface:
    """A part's drawn surface as points no pixel of a ray's picture falls between."""

    def __init__(self, nodes):
        triangles = np.concatenate(nodes) if nodes else np.zeros((0, 3, 3))
        faces = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])
        area = np.linalg.norm(faces, axis=1)
        triangles, faces, area = triangles[area > 0], faces[area > 0], area[area > 0]
        self.points, of = strewn(triangles, PIXEL_M / np.sqrt(2.0))
        self.normals = (faces / area[:, None])[of]
        #: The surface each point stands for.
        self.area = (area / np.bincount(of, minlength=len(area)).clip(1))[of] / 2
        self.columns = [axis.astype(np.float32) for axis in self.points.T]
        self.pictures = {}

    def along(self, ray):
        """The [`Picture`] along `ray`, taken once for every block that asks."""
        key = ray.tobytes()
        if key not in self.pictures:
            self.pictures[key] = Picture(self, ray)
        return self.pictures[key]


# ── the rays ─────────────────────────────────────────────────────────────────────────────────────

def rings():
    """`[(directions, the share of the sphere each stands for)]`, down to up. Turning one by an eighth
    of a circle moves each of its directions onto another."""
    out = []
    for ring in range(RINGS):
        up = (2 * ring + 1) / RINGS - 1
        flat = np.sqrt(1 - up * up)
        count = HEADINGS * max(1, round(np.pi * RINGS * flat / HEADINGS))
        turn = (np.arange(count) + 0.5 * (ring % 2)) * 2 * np.pi / count
        directions = np.stack([flat * np.cos(turn), np.full(count, up), flat * np.sin(turn)], 1)
        # A platform's own sine may differ in its last bit; twenty bits do not.
        out.append((np.round(directions * 2**20) / 2**20, 1.0 / (RINGS * count)))
    return out


def _along(columns, axis):
    x, y, z = (np.float32(value) for value in axis)
    return columns[0] * x + columns[1] * y + columns[2] * z


class Picture:
    """How far a surface reaches along one ray, pixel by pixel."""

    def __init__(self, surface, ray):
        side = _unit(np.cross(ray, UP if abs(ray[1]) < 0.9 else (1.0, 0.0, 0.0)))
        self.axes = [np.round(axis * 2**20) / 2**20 for axis in (side, np.cross(ray, side))] + [ray]
        across, over, reach = (_along(surface.columns, axis) for axis in self.axes)
        self.low = [float(value.min()) if len(value) else 0.0 for value in (across, over)]
        pixels = [self._pixel(value, low) for value, low in zip((across, over), self.low)]
        self.size = [int(value.max()) + 1 if len(value) else 1 for value in pixels]
        self.reach = np.full(self.size[0] * self.size[1] + 1, -np.inf, np.float32)
        np.maximum.at(self.reach, pixels[0] * self.size[1] + pixels[1], reach)

    @staticmethod
    def _pixel(value, low):
        return np.floor((value - np.float32(low)) * np.float32(1 / PIXEL_M)).astype(np.int32)

    def clears(self, columns):
        """Whether the ray from each spot leaves without meeting the surface."""
        across, over, reach = (_along(columns, axis) for axis in self.axes)
        u, v = self._pixel(across, self.low[0]), self._pixel(over, self.low[1])
        beside = (u < 0) | (v < 0) | (u >= self.size[0]) | (v >= self.size[1])
        pixel = u * self.size[1] + v
        pixel[beside] = len(self.reach) - 1  # the one no point is ever in
        return self.reach[pixel] < reach + np.float32(AHEAD_M)


def _turned(points, about, eighths):
    """`points` turned about the vertical through `about`. A direction of [`rings`] turned with them is
    the one an eighth of its ring back for each eighth."""
    if eighths % HEADINGS == 0:
        return points
    angle = 2 * np.pi * eighths / HEADINGS
    sine, cosine = np.sin(angle), np.cos(angle)
    x, z = points[:, 0] - about[0], points[:, 2] - about[2]
    return np.stack([about[0] + x * cosine + z * sine, points[:, 1],
                     about[2] - x * sine + z * cosine], 1)


def shares(surfaces, about, rides, spots, facings, ground):
    """`(how open the sky is to each of `facings` at each of `spots`, how open the whole sphere is)`,
    for spots fixed to the part `rides`.

    `ground` is the [`Patch`] rays that go down end on; without one no ray goes down, and a
    facing's share is of the sky over the horizon."""
    turns = range(HEADINGS)
    # Each spot in each part's own frame, turret at every heading. One of the two never moves.
    sign = {"hull": {"hull": 0, "turret": 1}, "turret": {"hull": -1, "turret": 0}}[rides]
    still, moving = sorted(sign, key=lambda part: sign[part] != 0)
    seen_from = {part: [[axis.astype(np.float32) for axis in _turned(spots, about, turn * sign[part]).T]
                        for turn in (turns if sign[part] else (0,))] for part in surfaces}
    open_to = np.zeros((len(facings), len(spots)), np.float32)
    whole, weight = np.zeros(len(spots), np.float32), np.zeros(len(facings))
    sphere = 0.0
    # A ray writes its own row alone, so the answer is the same on one thread and on many; numpy lets
    # the others run while it works.
    with ThreadPoolExecutor(os.cpu_count()) as threads:
        for rays, share in rings():
            if ground is None and rays[0, 1] <= 0:
                continue
            pictures = {part: list(threads.map(surface.along, rays))
                        for part, surface in surfaces.items()}
            eighth = len(rays) // HEADINGS
            seen = np.zeros((len(rays), len(spots)), np.float32)

            def look(index):
                def ray_in(part, turn):
                    return (index - sign[part] * turn * eighth) % len(rays)

                # What the still part closes is closed at every heading.
                at = np.flatnonzero(pictures[still][index].clears(seen_from[still][0]))
                for turn in turns:
                    spots_in = {part: [axis[at] for axis in seen_from[part][turn if sign[part] else 0]]
                                for part in surfaces}
                    clear = pictures[moving][ray_in(moving, turn)].clears(spots_in[moving])
                    if ground is not None and rays[0, 1] < 0:
                        clear = clear * ground.met(spots_in["hull"], rays[ray_in("hull", turn)])
                    seen[index, at] += clear

            list(threads.map(look, range(len(rays))))
            seen /= HEADINGS
            lit = np.clip(facings @ rays.T, 0, None) * share
            open_to += lit.astype(np.float32) @ seen
            weight += lit.sum(1)
            whole += np.float32(share) * seen.sum(0)
            sphere += share * len(rays)
    return open_to / weight[:, None].astype(np.float32), whole / np.float32(sphere)


# ── a block ──────────────────────────────────────────────────────────────────────────────────────

class Block:
    """Cells over a box: `low` its corner, `size` how many along x, y and z."""

    def __init__(self, low, high, cell):
        self.cell = cell
        self.size = np.ceil((high - low) / cell - 1e-6).astype(int)
        self.low = low
        self.cells = None

    def middles(self):
        axes = [self.low[axis] + (np.arange(self.size[axis]) + 0.5) * self.cell for axis in range(3)]
        return np.stack(np.meshgrid(*axes, indexing="ij"), -1).reshape(-1, 3)

    def fit(self, open_to, facings, weights):
        """The `a` and `b` nearest `open_to` over `facings`, by least squares, `weights` a cell."""
        terms = np.column_stack([np.ones(len(facings)), facings])
        pairs = np.einsum("ki,kj->kij", terms, terms).reshape(len(facings), 16)
        square = (weights.T @ pairs).reshape(-1, 4, 4)
        answer = (weights * open_to).T @ terms
        self.cells = np.linalg.solve(square, answer[..., None])[..., 0].reshape(*self.size, 4)

    def fill(self, closed, axes):
        """Give each closed cell the mean of its open neighbours along `axes`, [`FILLS`] times over: a
        surface reads between the cells before it and those behind it."""
        closed = closed.reshape(self.size)
        for _ in range(FILLS):
            total, count = np.zeros_like(self.cells), np.zeros(self.size)
            for axis in axes:
                for step in (1, -1):
                    near = [slice(None)] * 3
                    far = [slice(None)] * 3
                    near[axis], far[axis] = (slice(1, None), slice(None, -1))[::step]
                    near, far = tuple(near), tuple(far)
                    total[near] += np.where(closed[far][..., None], 0, self.cells[far])
                    count[near] += ~closed[far]
            taken = closed & (count > 0)
            self.cells[taken] = total[taken] / count[taken][:, None]
            closed = closed & ~taken

    def ease(self, over):
        """Let the block end in open sky: over the outer `over` metres each cell goes to fully open."""
        sides = [np.minimum(np.arange(count), count - 1 - np.arange(count)) for count in self.size]
        inside = np.min(np.meshgrid(*sides, indexing="ij"), 0) * self.cell
        kept = np.clip(inside / over, 0, 1)
        kept = (kept * kept * (3 - 2 * kept))[..., None]
        self.cells = self.cells * kept + np.array([1.0, 0, 0, 0]) * (1 - kept)

    def texels(self):
        """`[y, z, x, rgba]`, as a layer of the picture lies."""
        stored = np.concatenate([self.cells[..., 1:] / 2 + 0.5, self.cells[..., :1]], -1)
        return np.rint(np.clip(stored, 0, 1) * 255).astype(np.uint8).transpose(1, 2, 0, 3)


class Patch:
    """How open the ground at rest is, spot by spot, over the ground block's reach."""

    def __init__(self, surfaces, about, block, height):
        self.height, self.low = np.float32(height), block.low
        self.size = np.ceil(block.size * block.cell / SPOT_M).astype(int)
        across, along = (self.low[axis] + (np.arange(self.size[axis]) + 0.5) * SPOT_M for axis in (0, 2))
        spots = np.stack(np.meshgrid(across, [height], along, indexing="ij"), -1).reshape(-1, 3)
        open_to, _ = shares(surfaces, about, "hull", spots, UP[None], None)
        # The last spot is all that lies further out.
        self.open = np.append(open_to[0], np.float32(1))

    def met(self, columns, ray):
        """How open the ground is where `ray` from each spot meets it."""
        fall = np.maximum(columns[1] - self.height, 0) * np.float32(-1 / ray[1])
        spot = [np.floor((columns[axis] + fall * np.float32(ray[axis]) - np.float32(self.low[axis]))
                         * np.float32(1 / SPOT_M)).astype(np.int32) for axis in (0, 2)]
        outside = ((spot[0] < 0) | (spot[1] < 0)
                   | (spot[0] >= self.size[0]) | (spot[1] >= self.size[2]))
        index = spot[0] * self.size[2] + spot[1]
        index[outside] = len(self.open) - 1
        return self.open[index]


def bounds(nodes):
    """The box round `nodes`, without those thinner than a cell of the tank two ways: none can hold the
    shade of a rod, and an aerial would double a block's height. To a millimetre, because a belt is
    laid to the last bit of each platform's own sine."""
    boxes = [(node.reshape(-1, 3).min(0), node.reshape(-1, 3).max(0)) for node in nodes]
    boxes = [box for box in boxes if np.sort(box[1] - box[0])[1] >= TANK_CELL_M]
    low, high = np.min([low for low, _ in boxes], 0), np.max([high for _, high in boxes], 0)
    return low.round(3), high.round(3)


def asked(block, surface):
    """`(how much of `surface` asks each cell in each of [`FACINGS`], how far the cell's middle lies
    before what asks it, on average)`: `[facing, cell]` and `[cell]`."""
    near = np.zeros(len(FACINGS) * block.size.prod(), np.float32)
    before = np.zeros(block.size.prod())
    # A million points at a time: together they take gigabytes.
    for part in np.array_split(np.arange(len(surface.points)), 1 + len(surface.points) // 10**6):
        points, normals = surface.points[part], surface.normals[part]
        off = points + normals * (np.abs(normals).sum(1)[:, None] * block.cell / 2)
        at = (off - block.low) / block.cell - 0.5
        first = np.floor(at).astype(int)
        facing = (normals @ FACINGS.T).argmax(1)
        for corner in np.ndindex(2, 2, 2):
            cell = first + corner
            held = ((cell >= 0) & (cell < block.size)).all(1)
            share = (np.abs(1 - np.array(corner) - (at - first)).prod(1) * surface.area[part])[held]
            flat = np.ravel_multi_index(tuple(cell[held].T), block.size)
            near += np.bincount(facing[held] * len(before) + flat, share, len(near)).astype(np.float32)
            gap = ((block.low + (cell[held] + 0.5) * block.cell - points[held]) * normals[held]).sum(1)
            before += np.bincount(flat, share * gap, len(before))
    near = near.reshape(len(FACINGS), -1)
    return near, before / np.maximum(near.sum(0), 1e-12)


def tank_block(surfaces, nodes, about, part, ground):
    low, high = bounds(nodes[part])
    margin = MARGIN_CELLS * TANK_CELL_M
    block = Block(low - margin, high + margin, TANK_CELL_M)
    open_to, whole = shares(surfaces, about, part, block.middles(), FACINGS, ground)
    near, before = asked(block, surfaces[part])
    total = near.sum(0)
    weights = near / np.where(total > 0, total, 1) * (1 - UP_SHARE) + EVEN_SHARE / len(FACINGS)
    weights[(FACINGS @ UP).argmax()] += UP_SHARE
    block.fit(open_to, FACINGS, weights)
    # A cell just behind a surface looks out through it ([`AHEAD_M`]), but not along it: it is as good as
    # closed. One within a thin plate is not, for it looks out on both sides. The millimetre keeps a
    # surface through the very middle of its cells from being either by a last bit.
    block.fill((whole < CLOSED) | (before < -0.001) & (whole < 0.5), (0, 1, 2))
    return block


def beside_belts(spots, shoes):
    """`spots`, each that lies in a belt or on its sole moved out to the belt's nearer side. No ground
    lies there, but the ground at the belt's foot reads these cells too."""
    low, high = np.full_like(spots, np.inf), np.full_like(spots, -np.inf)
    for shoe in shoes:
        least, most = shoe.reshape(-1, 3).min(0), shoe.reshape(-1, 3).max(0)
        level = ((spots >= least) & (spots <= most))[:, [0, 2]].all(1)
        low[level], high[level] = np.minimum(low[level], least), np.maximum(high[level], most)
    held = (spots[:, 1] > low[:, 1] - GROUND_CELL_M / 2) & (spots[:, 1] < high[:, 1])
    left, right = low[:, 0] - AHEAD_M, high[:, 0] + AHEAD_M
    out = spots.copy()
    out[held, 0] = np.where(spots[:, 0] - left < right - spots[:, 0], left, right)[held]
    return out


def ground_block(surfaces, nodes, shoes, about, height):
    low, high = bounds(nodes["hull"])
    low, high = low - GROUND_REACH_M, high + GROUND_REACH_M
    low[1] = height - GROUND_BELOW_M - GROUND_CELL_M / 2
    high[1] = height + GROUND_ABOVE_M + GROUND_CELL_M / 2
    block = Block(low, high, GROUND_CELL_M)
    spots = beside_belts(block.middles(), shoes)
    open_to, whole = shares(surfaces, about, "hull", spots, LEANS, None)
    block.fit(open_to, LEANS, np.ones_like(open_to))
    # Sideways alone: over a closed cell stands the belly, under it the ground of another height.
    block.fill(whole < CLOSED, (0, 2))
    block.ease(EASE_M)
    return block


# ── the file ─────────────────────────────────────────────────────────────────────────────────────

def bake(view_glb, stance):
    """`(the picture as KTX2 bytes, the certificate's row for each block)` of one year of a tank."""
    nodes, shoes, turret = drawn(view_glb, stance)
    if not np.allclose(turret[:, :3], np.eye(3), atol=1e-6):
        raise trio.TrioError(f"{stance['turret']} is turned or scaled at rest; its block is told in its "
                             f"own frame, so level it in the source")
    surfaces = {part: Surface(nodes[part]) for part in ("hull", "turret")}
    about = turret[:, 3]
    ground = ground_block(surfaces, nodes, shoes, about, stance["ground_y"])
    patch = Patch(surfaces, about, ground, stance["ground_y"])
    blocks = {part: tank_block(surfaces, nodes, about, part, patch) for part in ("hull", "turret")}
    blocks["ground"] = ground
    # A block's corner is told in the frame of what it is fixed to.
    corner = {"hull": blocks["hull"].low, "turret": blocks["turret"].low - about, "ground": ground.low}

    texels = [blocks[name].texels() for name in BLOCKS]
    deep, wide = (max(layers.shape[axis] for layers in texels) for axis in (1, 2))
    picture = np.full((sum(map(len, texels)), deep, wide, 4), (128, 128, 128, 255), np.uint8)
    rows, first = {}, 0
    for name, layers in zip(BLOCKS, texels):
        picture[first:first + len(layers), :layers.shape[1], :layers.shape[2]] = layers
        rows[name] = {
            "low_m": [round(float(value), 6) for value in corner[name]],
            "cell_m": blocks[name].cell,
            "cells": [int(count) for count in blocks[name].size],
            "first_layer": first,
        }
        first += len(layers)
    return volume_ktx2.encode((wide, deep, first), [picture.tobytes()]), rows


def difference(tracked, baked):
    """What tells two pictures apart by more than the one step rounding takes; `None` if nothing does."""
    try:
        (size, was), (again, now) = volume_ktx2.decode(tracked), volume_ktx2.decode(baked)
    except ValueError as error:
        return str(error)
    if size != again:
        return f"the picture is {size} cells and a new bake's is {again}"
    apart = np.abs(np.frombuffer(was, np.uint8).astype(int) - np.frombuffer(now, np.uint8))
    if apart.max() <= 1:
        return None
    return (f"{(apart > 1).mean():.2%} of the picture's values differ from a new bake's by more than "
            f"one step, at most by {apart.max()} of 255")
