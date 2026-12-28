#!/usr/bin/env python3
"""turret_digits.py — draw the ten digits of one hand, for the numbers on turrets.

    python3 scripts/visuals/turret_digits.py <german | soviet> <out.png>

A layer of 4 by 4 square cells, the digits 0 to 9 from the top left, linear: R what the hand painted,
G the line it drew over that. A livery colours both (`assets/<tank>/<tank>.livery.ron`). A digit fills
the box of WIDE by HIGH units inside its cell's empty rim, which keeps a neighbour out of the smaller
levels; the shader (`assets/shaders/tank_surface.wesl`) knows the cells, the rim and the box's shape.

The hands follow wartime photographs, whose shapes were looked at and not traced:

- german: a sign writer's narrow digit with square ends, a pale line drawn just inside its edge,
  broader where the edge faces left. After Tigers 323 and 123, June 1943 (Bundesarchiv, Bild
  101I-022-2936-22 and 101I-022-2949-05).
- soviet: a flat brush held at one angle, so a stroke is thick going down and thin on the slant, its
  hairs lifting one by one. After T-34-85s at Lvov in 1944 and Heiligenbeil in March 1945.

Every number below is TASTE, judged by eye beside those photographs on both tanks. Deterministic: each
digit has a fixed seed.
"""

from __future__ import annotations

import re
import sys

import numpy as np
from PIL import Image

#: Texels along the layer, and cells along it.
SIZE = 1024
CELLS = 4
CELL = SIZE // CELLS
#: The rim every cell keeps empty on each side, texels.
RIM = CELL // 16
#: A digit's box, in the units of the paths below.
WIDE, HIGH = 110.0, 200.0

SIX = (
    "M78 -10 C42 48 19 88 19 138 "
    "M19 138 C19 168 32 181 52 181 C74 181 85 166 85 138 C85 108 74 95 52 95 C30 95 19 108 19 138"
)


def turned(path: str, wide: float) -> str:
    """`path` turned half round in a box `wide` across: a nine out of a six."""
    return re.sub(
        r"(-?[\d.]+) (-?[\d.]+)",
        lambda at: f"{wide - float(at[1]):g} {HIGH - float(at[2]):g}",
        path,
    )


#: Each digit's strokes, by its hand: the middle of the brush, from the top left of the box.
GERMAN = [
    "M52 19 C78 19 85 35 85 62 L85 138 C85 165 78 181 52 181 C26 181 19 165 19 138 L19 62 "
    "C19 35 26 19 52 19",
    "M24 58 L74 20 L74 200",
    "M19 64 L19 58 C19 30 32 19 52 19 C74 19 85 34 85 58 C85 94 26 128 23 181 L104 181",
    "M19 60 C19 30 32 19 52 19 C74 19 84 32 84 56 C84 80 74 95 44 95 "
    "M44 96 C76 96 86 114 86 140 C86 168 74 181 52 181 C30 181 19 168 19 138",
    "M61 -14 L25 140 L104 140 M72 90 L72 200",
    "M98 19 L28 19 L24 100 C36 84 86 74 86 132 C86 168 74 181 50 181 C28 181 19 168 19 142",
    SIX,
    "M4 19 L80 19 C60 80 47 132 43 210",
    "M52 95 C30 95 23 80 23 57 C23 32 34 19 52 19 C70 19 81 32 81 57 C81 80 74 95 52 95 "
    "C28 95 19 110 19 138 C19 168 30 181 52 181 C74 181 85 168 85 138 C85 110 76 95 52 95",
    turned(SIX, 104.0),
]
SOVIET = [
    "M48 13 C22 14 16 60 16 104 C16 160 28 190 46 190 C68 190 76 140 76 96 C76 50 68 13 48 13",
    "M32 48 C44 38 52 24 56 9 L60 190",
    "M18 54 C16 6 70 2 68 48 C64 96 18 138 16 178 C28 156 48 200 78 176",
    "M18 40 C28 4 72 6 68 48 C64 78 48 90 34 94 C66 92 80 118 76 146 C70 198 26 200 16 166",
    "M34 10 C32 46 24 84 16 114 L77 106 M60 62 L58 190",
    "M76 14 L32 16 L25 90 C48 70 80 84 76 138 C70 194 30 200 14 170",
    "M66 12 C36 32 16 82 16 138 C16 184 34 193 48 189 C70 187 78 160 74 130 C68 92 28 98 18 142",
    "M17 24 C30 12 44 24 78 14 C58 72 46 130 42 190",
    "M66 38 C54 2 18 12 22 48 C26 84 74 104 74 148 C74 202 14 202 16 150 C18 106 68 88 66 38",
    "M72 58 C70 10 22 4 18 54 C16 104 62 108 72 58 C76 112 62 168 32 190",
]
#: Units from the box's left edge to where each hand's paths count from: it centres them.
GERMAN_LEFT, SOVIET_LEFT = 3.0, 9.0


def strokes(path: str):
    """The points of each stroke of `path`, whose verbs are M, L and C as in SVG."""
    for stroke in re.findall("M[^M]+", path):
        points: list[np.ndarray] = []
        for verb, rest in re.findall("([MLC])([^MLC]*)", stroke):
            to = np.array(re.findall(r"-?[\d.]+", rest), float).reshape(-1, 2)
            if verb == "C":
                t = np.linspace(0, 1, 17)[1:, None]
                points += list(
                    (1 - t) ** 3 * points[-1]
                    + 3 * (1 - t) ** 2 * t * to[0]
                    + 3 * (1 - t) * t * t * to[1]
                    + t**3 * to[2]
                )
            else:
                points += list(to)
        yield np.array(points)


def unit(v: np.ndarray) -> np.ndarray:
    return v / np.linalg.norm(v)


def closed(line: np.ndarray) -> bool:
    return np.allclose(line[0], line[-1])


def off(at: np.ndarray, line: np.ndarray):
    """How far each place lies off `line`, how far along it the nearest spot is, and its length."""
    near, where, gone = np.full(at.shape[:2], 1e9), np.zeros(at.shape[:2]), 0.0
    for a, b in zip(line, line[1:]):
        step, long = b - a, np.linalg.norm(b - a)
        t = ((at - a) @ step / (step @ step)).clip(0, 1)
        away = np.linalg.norm(at - a - t[..., None] * step, axis=-1)
        where = np.where(away < near, gone + t * long, where)
        near = np.minimum(near, away)
        gone += long
    return near, where, gone


def wobble(at: np.ndarray, rng, long: float) -> np.ndarray:
    """A smooth uneven field, about -1..1, that changes over `long` units."""
    field = 0.0
    for _ in range(5):
        way = unit(rng.normal(size=2))
        turns = at @ way * 2 * np.pi / long * rng.uniform(0.6, 1.7)
        field = field + np.sin(turns + rng.uniform(0, 2 * np.pi))
    return field / 2.6


def german(path: str, at: np.ndarray, texel: float, rng):
    half = 18.5
    far = np.full(at.shape[:2], 1e9)
    for line in strokes(path):
        near, where, long = off(at, line)
        for a, corner, b in zip(line, line[1:], line[2:]):  # a sharp corner stays one
            u, v = unit(corner - a), unit(b - corner)
            if -0.7 < u @ v < 0.8:
                side, r = np.sign(u[0] * v[1] - u[1] * v[0]), at - corner
                past = (r @ u > 0) & (r @ -v > 0)
                square = np.maximum(r @ [u[1], -u[0]] * side, r @ [v[1], -v[0]] * side)
                near = np.where(past, square, near)
        if not closed(line):  # square ends
            for end, before, into in ((line[0], line[1], where), (line[-1], line[-2], long - where)):
                past = half + (at - end) @ unit(end - before)
                near = np.where(into < half, np.maximum(near, past), near)
        far = np.minimum(far, near)
    # How deep inside the shape, whose own edge wavers a little.
    deep = np.minimum(half - far, np.minimum(at[..., 1], HIGH - at[..., 1]) - 2)
    deep = deep + 0.8 * wobble(at, rng, 170)
    down, right = np.gradient(deep)
    left = right / np.maximum(np.hypot(down, right), 1e-6)  # 1 on an edge that faces left
    outer = 2.4 + 0.3 * wobble(at, rng, 150)
    inner = outer + 5.6 + 1.9 * left + 0.9 * wobble(at, rng, 160)
    edge = lambda depth: (depth / texel + 0.5).clip(0, 1)
    return edge(deep), edge(deep - outer) * edge(inner - deep)


def soviet(path: str, at: np.ndarray, texel: float, rng):
    angle, width, thick, hairs = np.radians(-28.0), 27.0, 8.0, 31
    nib = np.array([np.cos(angle), np.sin(angle)])
    ink = np.zeros(at.shape[:2])
    for line in strokes(path):
        along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
        long = along[-1]
        ends = [
            np.cumsum(rng.normal(size=hairs)) * 0.9 + rng.normal(size=hairs) * 0.5 for _ in range(2)
        ]
        for hair in range(hairs):
            across = hair / (hairs - 1) - 0.5
            start, stop = 0.0, long
            if not closed(line):
                start, stop = abs(ends[0][hair]), long - abs(ends[1][hair]) * 1.4
            spots = np.linspace(start, stop, max(int(long / 7), 8))
            course = np.stack([np.interp(spots, along, line[:, axis]) for axis in (0, 1)], 1)
            drift = 0.9 * np.sin(spots / 31 + hair * 0.2 + rng.uniform(0, 0.4))
            course = course + nib * (across * width + drift[:, None])
            reach = thick / 2 * (1 - 0.35 * abs(2 * across) ** 3)
            cover = ((reach - off(at, course)[0]) / texel + 0.5).clip(0, 1)
            ink = np.maximum(ink, cover * (1 - 0.10 * rng.random()))
    return ink, np.zeros_like(ink)


HANDS = {"german": (german, GERMAN, GERMAN_LEFT), "soviet": (soviet, SOVIET, SOVIET_LEFT)}


def main() -> int:
    if len(sys.argv) != 3 or sys.argv[1] not in HANDS:
        print(__doc__, file=sys.stderr)
        return 2
    draw, digits, left = HANDS[sys.argv[1]]
    box = CELL - 2 * RIM
    y, x = np.mgrid[0:CELL, 0:CELL] + 0.5 - RIM
    at = np.stack([x * WIDE / box - left, y * HIGH / box], -1)
    layer = np.zeros((SIZE, SIZE, 3), np.uint8)
    for digit, path in enumerate(digits):
        ink, line = draw(path, at, HIGH / box, np.random.default_rng(digit))
        cell = np.round(np.stack([ink, line, np.zeros_like(ink)], -1) * 255).astype(np.uint8)
        inside = cell[RIM:-RIM, RIM:-RIM].copy()
        cell[RIM:-RIM, RIM:-RIM] = 0
        if cell.max() > 2:
            print(f"{sys.argv[1]} ▸ digit {digit} leaves its box", file=sys.stderr)
            return 1
        row, column = divmod(digit, CELLS)
        top, start = row * CELL + RIM, column * CELL + RIM
        layer[top : top + box, start : start + box] = inside
    Image.fromarray(layer, mode="RGB").save(sys.argv[2])
    print(f"{sys.argv[1]} ▸ {sys.argv[2]}: {len(digits)} digits")
    return 0


if __name__ == "__main__":
    sys.exit(main())
