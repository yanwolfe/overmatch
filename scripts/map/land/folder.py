"""The map folder: the files a drawing decides, in the formats `src/map.rs` reads."""

from __future__ import annotations

import hashlib
import json
import math
from collections import Counter
from pathlib import Path

import numpy as np
from PIL import Image

from .drawing import REPO, TEXELS, WrongDrawing, spot
from .straw import TONE_ONE

LEVEL = "level.json"
KINDS = "prototypes.ron"
HEIGHTS = "terrain_height.png"
MASKS = "terrain_masks.png"
MAP = "derived/map_ui.png"
STRAW = "derived/terrain_straw.png"
STANDING = "derived/straw.ron"
WORKED = "derived/worked.png"
WAYS = "derived/ways.ron"
WIRES = "derived/wires.ron"
LANES = "derived/lanes.ron"
PONDS = "ponds.ron"
GROUNDS = "derived/grounds.ron"
MADE = "derived/made.json"
#: A height's greatest value in the picture.
FULL = 65535


def write(folder, drawing, source, sizes, standing, painted, across, worked, straw, sheets):
    """Writes every file named above, and last `MADE`, which says what the others were made of. `painted` is
    the masks' picture, `across` the way of the furrows, `worked` how churned the pale earth is, `sheets` the
    ponds, `source` the drawing's file and `sizes` the bounds of its kinds of building and prop."""
    heights = encode(standing.heights, drawing.map.height_span_m)
    pictures = {
        HEIGHTS: heights,
        MAP: map_picture(heights),
        MASKS: painted,
        WORKED: worked_picture(across, worked),
        STRAW: straw_picture(drawing.straw.white, straw),
    }
    texts = {
        LEVEL: json.dumps(level(drawing, standing), indent=1),
        KINDS: prototypes(drawing, source.name),
        STANDING: standing_straw(drawing.straw, source.name),
        WAYS: ways(drawing, source.name, standing.plots),
        WIRES: wires(standing, source.name),
        LANES: lanes(standing.lanes, source.name),
        PONDS: ponds(sheets, source.name),
        GROUNDS: cover(painted, straw.tone, source.name),
    }
    (folder / "derived").mkdir(parents=True, exist_ok=True)
    for name, picture in pictures.items():
        Image.fromarray(picture).save(folder / name)
    for name, text in texts.items():
        (folder / name).write_text(text)
    kinds = {**drawing.building_kinds, **drawing.prop_kinds}
    made = {
        "from": made_from(source),
        "footprints_m": {kinds[kind].construction: size for kind, size in sizes.items()},
        "files": {name: sha256(folder / name) for name in [*pictures, *texts]},
    }
    (folder / MADE).write_text(json.dumps(made, indent=1) + "\n")


def made_from(source):
    """The sha256 of the drawing and of every script that has a say in the map, by its path in the
    repository. `src/tests/drawn_maps.rs` asks whether they, the footprints and the files written are still
    the same. A thing's footprint stands for its construction, which is baked anew far more often than it
    changes its size."""
    here = Path(__file__).resolve().parent
    scripts = [here.parent / "build_map.py", *sorted(here.glob("*.py")), REPO / "scripts/prop/ron.py"]
    return {
        file.relative_to(REPO, walk_up=True).as_posix(): sha256(file)
        for file in [source.resolve(), *scripts]
    }


def sha256(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def encode(heights, span):
    """Metres as 16-bit grey over 0..span."""
    lowest, highest = heights.min(), heights.max()
    if lowest < 0 or highest > span:
        raise WrongDrawing(
            "map.height_span_m",
            f"the land runs from {lowest:.2f} to {highest:.2f} m, outside 0..{span:g}",
            "raise the span, or the heights of the lowest valley",
        )
    return np.round(heights / span * FULL).astype(np.uint16)


def map_picture(heights):
    """The heights' high byte as grey RGB, north at the top (`src/net/spawn_map.rs`)."""
    grey = (heights >> 8).astype(np.uint8)
    picture = Image.fromarray(np.stack([grey] * 3, axis=-1))
    return np.asarray(picture.resize((TEXELS, TEXELS), Image.LANCZOS))


def masks(channels, grounds):
    """The weights of the three painted layers: linear, so the file carries no colour profile."""
    empty = np.zeros((TEXELS, TEXELS))
    layers = [
        sum((grounds[name] for name in names), empty)
        for names in (channels.red, channels.green, channels.blue)
    ]
    return np.round(np.stack(layers, axis=-1) * 255).astype(np.uint8)


def cover(painted, tone, source):
    """How much of the map each ground covers, and the straw picture's mean `tone` on it, each texel weighed
    as the game weighs it (`terrain_blend::print_weights`): the light they send up together is one for the
    whole map."""
    layers = painted / 255
    base = 1 - np.clip(layers.sum(axis=-1), 0, 1)
    weights = np.concatenate([base[..., None], layers], axis=-1)
    weights /= weights.sum(axis=-1, keepdims=True)
    shares = weights.mean(axis=(0, 1))
    # A ground that covers none of the map is written a tone of 0, which its share of 0 counts for nothing.
    tones = (weights * tone[..., None]).mean(axis=(0, 1)) / np.maximum(shares, 1e-9)
    shares, tones = (", ".join(f"{one:.4f}" for one in row) for row in (shares, tones))
    lines = [
        written_from(source),
        "// How much of the map each ground of surface.ron covers, and the mean tone the straw picture gives it.",
        "(",
        f'    shares: (({shares}), Derived("the mean over the map of what terrain_masks.png shows of the base and of the layers in red, green and blue")),',
        f'    tones: (({tones}), Derived("the mean over each of the tone in terrain_straw.png, in blue")),',
        ")",
        "",
    ]
    return "\n".join(lines)


def worked_picture(across, worked):
    """The line across the furrows, radians, in red, 0 to 180 degrees as 0 to 1, and how churned the pale earth
    is, 0 to 1, in green."""
    line = across % np.pi / np.pi
    return np.round(np.stack([line, worked, np.zeros_like(line)], axis=-1) * 255).astype(np.uint8)


def straw_picture(white, straw):
    """Tall tufts, their height, the mat's tone and short tufts, as red, green, blue and alpha: each a
    share of its `white`, but the tone, whose 1 is `TONE_ONE`. The tufts are rounded down: both are
    shares of the same ground, and never add up to more than all of it. Where none stands tall the height
    is 0."""
    tall, short = np.floor(straw.tall / white.tall * 255), np.floor(straw.short / white.short * 255)
    height = np.round(straw.height_m / white.height_m * 255) * (tall > 0)
    tone = np.round(straw.tone * TONE_ONE)
    return np.clip(np.stack([tall, height, tone, short], axis=-1), 0, 255).astype(np.uint8)


def standing_straw(straw, source):
    """What the channels of `straw_picture` stand for, as `src/grass.rs` stands its tufts by them."""
    white, (least, most) = straw.white, straw.short.height_m
    lines = [
        written_from(source),
        "// What terrain_straw.png stands for where a channel is full, and how tall its short tufts are.",
        "(",
        f'    tall_per_m2: ({white.tall}, Derived("the drawing\'s straw.white.tall: tall tufts a square metre, in red")),',
        f'    tall_m: ({white.height_m}, Derived("the drawing\'s straw.white.height_m: the height of the tall tufts, in green")),',
        f'    short_per_m2: ({white.short}, Derived("the drawing\'s straw.white.short: short tufts a square metre, in alpha")),',
        f'    short_m: (({least}, {most}), Taste("standing straw: the least of the short tufts and the tallest")),',
        ")",
        "",
    ]
    return "\n".join(lines)


def level(drawing, standing):
    half = drawing.map.side_m / 2
    return {
        "coordinate_system": {
            "handedness": "right",
            "up_axis": "+Y",
            "horizontal_axes": ["+X", "+Z"],
            "units": "meters",
            "transform_space": "world",
            "rotation": "quaternion_xyzw",
        },
        "terrain": {
            "heightmap": {
                "asset": HEIGHTS,
                "world_extent_xz": {"minimum": [-half, -half], "maximum": [half, half]},
                "image_axes": {"column_increases_toward": "+X", "row_increases_toward": "+Z"},
                "height_decode": {"offset_m": 0.0, "scale_m": drawing.map.height_span_m},
            },
            "masks": {"asset": MASKS, "resolution": [TEXELS, TEXELS]},
        },
        "spawn_points": standing.starts,
        "instances": [instance(id_, one) for id_, one in named(standing)],
    }


def named(standing):
    """Every thing placed, with its id. Ids count up within a kind, padded so that they sort by number."""
    seen = Counter()
    for one in standing.buildings + standing.props + standing.trees:
        seen[one.kind] += 1
        yield f"{one.kind}_{seen[one.kind]:04d}", one


def instance(id_, one):
    return {
        "prototype": one.kind,
        # The game stands an object on the ground under it and ignores this height.
        "translation": [one.x, 0.0, one.z],
        "rotation": [0.0, round(math.sin(one.yaw / 2), 7), 0.0, round(math.cos(one.yaw / 2), 7)],
        "id": id_,
    }


def prototypes(drawing, source):
    """What each id that `instances` places stands for. A shape of a tree is an id of its own."""
    kinds = {**drawing.building_kinds, **drawing.prop_kinds}
    assets = {name: kind.construction for name, kind in kinds.items()}
    assets |= {name: name for name in drawing.crowns()}
    rows = [f'    "{name}": "{asset}",' for name, asset in assets.items()]
    return "\n".join([written_from(source), "{", *rows, "}", ""])


def written_from(source):
    return f"// Written by scripts/map/build_map.py from {source}: change the drawing, not this."


def ways(drawing, source, plots):
    """Where wheels have run before the match, as `src/track_prints/ways.rs` lays them."""
    ruts = drawing.ruts
    lines = [
        written_from(source),
        "// The ruts that stand in the roads when a match begins: two along each way, for every pass of every kind of",
        "// `wheels` that has gone along it. A way's points are world [x, z] in metres.",
        "(",
        f'    kpa: ({ruts.kpa}, StandIn("a print holds one pass of one pressure; many carts and tanks deepen a rut by a law the game does not have")),',
        "    wheels: [",
    ]
    for name, wheels in ruts.wheels.items():
        lines += [
            f"        // {name}",
            "        (",
            f'            tread_m: ({wheels.tread_m}, Taste("road ruts: the width of the floor of one")),',
            f'            wall_m: ({wheels.wall_m}, Taste("road ruts: how far out the wall of one has slumped, and over what height")),',
            f'            bars: ({wheels.bars}, Taste("road ruts: the bars a track leaves across the floor of one, how many to a metre and how high")),',
            f'            fallen_m: ({wheels.fallen_m}, Taste("road ruts: how high the mud that has fallen back into one stands at the most")),',
            f'            fallen_over_m: ({wheels.fallen_over_m}, Taste("road ruts: the distance over which that mud goes from much to little")),',
            f'            closed: ({wheels.closed}, Taste("road ruts: the share of that height from which the mud has closed one")),',
            f'            gauge_m: ({wheels.gauge_m}, Taste("road ruts: from the middle of one to that of the other")),',
            f'            wander_m: ({wheels.wander_m}, Taste("road ruts: how far a pass strays to a side of its way")),',
            f'            wander_over_m: ({wheels.wander_over_m}, Taste("road ruts: the distance over which it strays from one side toward another")),',
            "        ),",
        ]
    lines += ["    ],", "    ways: ["]
    driven = [(road.name, road.passes, drawing.roads.way(road)) for road in drawing.roads.road]
    driven += [
        (f"{plot.house.kind} at {spot(round(plot.house.x), round(plot.house.z))}", drawing.farms.passes, plot.drive)
        for plot in plots
        if plot.drive
    ]
    for name, passes, line in driven:
        passes = [passes.get(wheels, 0) for wheels in ruts.wheels]
        if any(passes):
            points = ", ".join(f"({x:.2f}, {z:.2f})" for x, z in line)
            lines += [
                f"        // {name}",
                f'        (passes: ({passes}, Taste("road ruts: how many times each kind of wheels has gone along it")), points: [{points}]),',
            ]
    return "\n".join([*lines, "    ],", ")", ""])


def wires(standing, source):
    """The poles that wires run along, as `src/construction/view/wires.rs` hangs them."""
    ids = {one: id_ for id_, one in named(standing)}
    lines = [
        written_from(source),
        "// The poles that wires run along, by their ids in level.json: from each of a run to the next.",
        "(",
        "    runs: [",
    ]
    for run in standing.wired:
        names = ", ".join(f'"{ids[one]}"' for one in run)
        lines += [f"        [{names}],"]
    return "\n".join([*lines, "    ],", ")", ""])


def lanes(standing, source):
    """The lanes between the farms, as `check_map.py` asks whether a tank passes them."""
    lines = [
        written_from(source),
        "// The middle of each lane between two farms, from the road to the fields, world [x, z] in metres, and how",
        "// wide it stays clear. Only scripts/map/check_map.py reads it.",
        "[",
    ]
    for one in standing:
        start, end = (f"({x:.2f}, {z:.2f})" for x, z in (one.start, one.end))
        lines += [f"    (from: {start}, to: {end}, clear_m: {one.clear_m}),"]
    return "\n".join([*lines, "]", ""])


def ponds(sheets, source):
    """Where the ponds stand and how high, as `src/ponds.rs` fills them."""
    lines = [
        written_from(source),
        "// Where water stands in a pond: a point of it, world [x, z] in metres, and its level. The game fills",
        "// the land round the point up to the level, so the shore is where the land cuts it. The names are for",
        "// whoever has to mend the drawing.",
        "(",
        f'    drawing: "{source}",',
        "    ponds: [",
    ]
    for sheet in sheets:
        x, z = sheet.at
        lines += [
            f'        (name: "{sheet.name}", inside: ({x:.2f}, {z:.2f}), level_m: ({sheet.level_m:.3f}, Derived("the drawing\'s: the bare land at this point, and the depth of water it asks for there"))),',
        ]
    return "\n".join([*lines, "    ],", ")", ""])
