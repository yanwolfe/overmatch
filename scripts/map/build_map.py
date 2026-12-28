# /// script
# requires-python = ">=3.12"
# dependencies = ["numpy==2.5.5", "scipy==1.18.1", "pillow==13.0.0"]
# ///
"""build_map.py: make a map folder from a drawing.

    uv run scripts/map/build_map.py <drawing.toml> <map folder>

    uv run scripts/map/build_map.py scripts/map/hreblyn.toml assets/maps/hreblyn

The drawing holds everything that makes this map and no other: its valleys, roads, water, houses and
trees, and the taste in them. The code (`land/`) holds the rules. The same drawing gives the same
folder, so change the drawing and run this again. The libraries are pinned because every hill, house
and tree comes from numpy's random numbers, the smoothing is scipy's and the pictures are Pillow's:
another version may give another map.

It writes `terrain_height.png`, `terrain_masks.png`, `level.json`, `prototypes.ron`,
`derived/map_ui.png`, `derived/ploughing.png`, `derived/terrain_straw.png`, `derived/straw.ron`,
`derived/ways.ron`, `derived/ponds.ron` and, by which a test knows a folder older than its drawing,
`derived/made.json`, and prints what it placed.
`boundary.ron`, `surface.ron`, `skies.ron` and the files in `view/sky/` are authored by hand: it leaves
them alone, and a folder without them is a fault. A drawing that cannot be built stops it before anything is written, with
the entry at fault and the repair. It ends by running `check_map.py` on the folder, since nothing before
that holds the map to the game's limits. Exits 1 on a drawing it refuses or a fault the check finds; the
folder of a faulty map stays, to be looked at.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import check_map
from land import earthworks, folder, heights, paint, placing, straw
from land.drawing import REPO, WrongDrawing, footprints, load
from land.plane import Grid


def build(source, target):
    drawing = load(source)
    sizes = footprints(drawing)
    grid = Grid(drawing.map.side_m)
    ground = earthworks.dress(drawing, grid, heights.bare_land(drawing.land, grid))
    standing = placing.place(drawing, grid, ground, sizes)
    ground = ground._replace(heights=standing.heights)
    grounds, strips = paint.paint(drawing, grid, ground, standing.buildings)
    painted = folder.masks(drawing.masks, grounds)
    grown = straw.grow(drawing, grid, ground, standing, sizes, grounds, strips)
    folder.write(
        target, drawing, source, sizes, standing, painted, strips.across, grown, ground.ponds
    )
    print(
        f"{target}: heights {ground.heights.min():.2f} to {ground.heights.max():.2f} m,"
        f" {len(standing.buildings)} buildings, {len(standing.trees)} trees"
    )
    # The game reads each pack that lies at a pixel, the base one where the layers leave room for it.
    packs = (painted > 0).sum(axis=-1) + (painted.sum(axis=-1) < 255)
    print(f"{target}: {packs.mean():.2f} packs a texel on the mean, what the ground costs a frame")


def main():
    parser = argparse.ArgumentParser(description="Make a map folder from a drawing.")
    parser.add_argument("drawing", type=Path, help="the drawing, a .toml file")
    parser.add_argument("folder", type=Path, help="the map folder, assets/maps/<id>")
    arguments = parser.parse_args()
    try:
        build(arguments.drawing, arguments.folder)
    except WrongDrawing as why:
        print(f"{arguments.drawing.name}: {why}", file=sys.stderr)
        return 1
    return 1 if check_map.check(arguments.folder, REPO / "assets") else 0


if __name__ == "__main__":
    sys.exit(main())
