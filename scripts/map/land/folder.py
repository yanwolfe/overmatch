"""The map folder: the files a drawing decides, in the formats `src/map.rs` reads."""

from __future__ import annotations

import json
import math
from collections import Counter

import numpy as np
from PIL import Image

from .drawing import WrongDrawing
from .paint import TEXELS

HEIGHTS = "terrain_height.png"
MASKS = "terrain_masks.png"
#: A height's greatest value in the picture.
FULL = 65535
#: What the folder also needs and no drawing decides.
BY_HAND = ("boundary.ron", "view/sky.ron")


def write(folder, drawing, source, standing, grounds):
    """Writes the heights, the masks, the objects, the kinds and the player's map. `source` is the
    drawing's file name. Files that are authored by hand are named when missing, never written."""
    heights = encode(standing.heights, drawing.map.height_span_m)
    (folder / "derived").mkdir(parents=True, exist_ok=True)
    Image.fromarray(heights).save(folder / HEIGHTS)
    Image.fromarray(map_picture(heights)).save(folder / "derived/map_ui.png")
    Image.fromarray(masks(drawing.masks, grounds)).save(folder / MASKS)
    (folder / "level.json").write_text(json.dumps(level(drawing, standing), indent=1))
    (folder / "prototypes.ron").write_text(prototypes(drawing, source))
    for name in BY_HAND:
        if not (folder / name).exists():
            print(f"still missing, authored by hand: {name}")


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
        "instances": instances(standing.buildings + standing.trees),
    }


def instances(objects):
    """Ids count up within a kind, padded so that they sort by number."""
    seen, records = Counter(), []
    for one in objects:
        seen[one.kind] += 1
        turn = [0.0, round(math.sin(one.yaw / 2), 7), 0.0, round(math.cos(one.yaw / 2), 7)]
        records.append(
            {
                "prototype": one.kind,
                # The game stands an object on the ground under it and ignores this height.
                "translation": [one.x, 0.0, one.z],
                "rotation": turn,
                "id": f"{one.kind}_{seen[one.kind]:04d}",
            }
        )
    return records


def prototypes(drawing, source):
    kinds = {**drawing.building_kinds, **drawing.tree_kinds}
    rows = [
        f'    "{name}": Construction(asset: "{kind.construction}"),' for name, kind in kinds.items()
    ]
    head = f"// Written by scripts/map/build_map.py from {source}: change the drawing, not this."
    return "\n".join([head, "{", *rows, "}", ""])
