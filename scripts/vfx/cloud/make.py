# /// script
# requires-python = ">=3.14"
# dependencies = ["numpy"]
# ///
"""The film of a cloud for the game's visual effects: simulates it, packs it and stamps it.

    uv run scripts/vfx/cloud/make.py earth --browser <a headless Chrome>

`<pour>.js` says what is poured in, `fluid.js` moves it on the graphics card and `film.html` runs both
in a browser, unseen. Written to `assets/vfx/clouds/`: `<pour>.<picture>.ktx2`, `heaps.ktx2` (the lumps
too fine for any film) and `<pour>.ron`, which says how the film lies in its pictures and holds the
sha256 of each and of `<pour>.js`. The game refuses a picture that differs; a test compares the pour.

A graphics card's arithmetic differs from card to card, so another run gives another film, alike and not
the same: the files are the truth. About a minute on a laptop's card, then one for packing.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import numpy as np

from blocks import BC3, BC5, R8, halved, ktx2, packed

HERE = Path(__file__).resolve().parent
OUT = HERE.parents[2] / "assets/vfx/clouds"
FLAGS = ["--headless", "--mute-audio", "--use-angle=metal", "--enable-gpu", "--ignore-gpu-blocklist",
         "--enable-unsafe-webgpu", "--enable-features=WebGPU"]
#: Resolution: a value of this or less, of 255, is seen by nobody.
UNSEEN = 2
#: Resolution: voxels a side of a block that is stepped over whole when it is empty.
BLOCK = 8
LIMIT_S = 900


def filmed(pour: str, browser: str) -> dict[str, bytes]:
    """What `film.html` posts, by name."""
    got: dict[str, bytes] = {}
    done = threading.Event()

    class Door(BaseHTTPRequestHandler):
        def do_GET(self):
            file = HERE / self.path.split("?")[0].lstrip("/")
            kind = {".html": "text/html", ".js": "text/javascript"}.get(file.suffix)
            found = kind and file.parent == HERE and file.is_file()
            self.send_response(200 if found else 404)
            self.send_header("content-type", kind or "text/plain")
            self.end_headers()
            self.wfile.write(file.read_bytes() if found else b"")

        def do_POST(self):
            name = self.path.removeprefix("/film/")
            got[name] = self.rfile.read(int(self.headers["content-length"]))
            self.send_response(200)
            self.end_headers()
            if name in ("about", "fault"):
                done.set()

        def log_message(self, *_):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), Door)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        page = f"http://localhost:{server.server_port}/film.html?pour={pour}"
        shown = subprocess.Popen([browser, *FLAGS, f"--user-data-dir={profile}", "--remote-debugging-port=0",
                                  page], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        in_time = done.wait(LIMIT_S)
        shown.kill()
        shown.wait()
    if "fault" in got:
        sys.exit(f"film.html: {got['fault'].decode()}")
    if not in_time:
        sys.exit(f"film.html: no film after {LIMIT_S} s")
    return got


def grown(m: np.ndarray, frame: tuple[int, int], by: int) -> np.ndarray:
    """A mask of the film made `by` voxels wider each way, within each frame of x and y voxels."""
    x, y = frame
    m = m.reshape(m.shape[0], -1, y, m.shape[2] // x, x)
    for axis in (0, 2, 4):
        for _ in range(by):
            wide = m.copy()
            ahead, behind = [slice(None)] * 5, [slice(None)] * 5
            ahead[axis], behind[axis] = slice(1, None), slice(None, -1)
            wide[tuple(ahead)] |= m[tuple(behind)]
            wide[tuple(behind)] |= m[tuple(ahead)]
            m = wide
    return m.reshape(m.shape[0], -1, m.shape[3] * x)


def coarser(m: np.ndarray, by: int) -> np.ndarray:
    z, y, x = m.shape
    return m.reshape(z // by, by, y // by, by, x // by, by).any((1, 3, 5))


def spread(share: np.ndarray, own: np.ndarray, read: np.ndarray, frame: tuple[int, int]) -> np.ndarray:
    """What a cloud is made of, `share`, carried on from where a frame has any (`own`) to all that is `read`
    of it: a smoothed reading at the rim, and matter on its way to the next frame, see no share of nothing."""
    x, y = frame
    shape = share.shape

    def framed(a: np.ndarray) -> np.ndarray:
        return a.reshape(shape[0], shape[1] // y, y, shape[2] // x, x)

    def summed(a: np.ndarray) -> np.ndarray:
        for axis in (0, 2, 4):
            wide = np.pad(a, [(1, 1) if other == axis else (0, 0) for other in range(5)])
            a = sum(np.take(wide, range(k, k + a.shape[axis]), axis) for k in range(3))
        return a

    there = framed(own).astype(np.float32)
    known = framed(share).astype(np.float32) * there
    wanted = framed(read)
    while True:
        round_ = summed(there)
        reached = wanted & (there == 0) & (round_ > 0)
        if not reached.any():
            return np.round(known).reshape(shape).astype(np.uint8)
        known = np.where(reached, summed(known) / np.maximum(round_, 1), known)
        there[reached] = 1


def calmed(a: np.ndarray, read: np.ndarray) -> np.ndarray:
    """`a` with each texel nobody reads set to the mean of its block's others: it costs the file nothing
    and does not pull the block's ends away from what is seen."""
    z, y, x, c = a.shape
    b = a.reshape(z, y // 4, 4, x // 4, 4, c).astype(np.float32)
    used = read.reshape(z, y // 4, 4, x // 4, 4, 1)
    mean = (b * used).sum((2, 4), keepdims=True) / np.maximum(used.sum((2, 4), keepdims=True), 1)
    return np.where(used, b, np.round(mean)).reshape(a.shape).astype(np.uint8)


def bounds(seen: np.ndarray) -> list[float]:
    """The part of a frame's box that holds anything, a voxel wider: low x y z, high x y z, each 0..1."""
    low, high = [], []
    for axis in (2, 1, 0):
        there = np.flatnonzero(seen.any(tuple(other for other in range(3) if other != axis)))
        side = seen.shape[axis]
        first, last = (there[0], there[-1]) if len(there) else (0, side - 1)
        low.append(max(first - 1, 0) / side)
        high.append(min(last + 2, side) / side)
    return [round(float(share), 4) for share in low + high]


def heaps() -> np.ndarray:
    """Rounded heaps of four sizes that repeat without a seam: 1 in the middle of a heap, 0 between."""
    side = 96
    seed, total = 77, np.zeros((side,) * 3, np.float32)
    at = np.arange(side)
    for count, weight in ((5, 0.42), (10, 0.27), (20, 0.18), (32, 0.13)):
        places = np.empty(count**3 * 3, np.float32)
        for i in range(len(places)):
            seed = seed * 16807 % 2147483647
            places[i] = seed / 2147483647
        places = places.reshape(count, count, count, 3)
        p = at * count / side
        cell = np.floor(p).astype(int)
        nearest = np.full(total.shape, 9.0, np.float32)
        for dz, dy, dx in np.ndindex(3, 3, 3):
            z, y, x = cell + dz - 1, cell + dy - 1, cell + dx - 1
            place = places[np.ix_(z % count, y % count, x % count)]
            off = [x[None, None, :] + place[..., 0] - p[None, None, :],
                   y[None, :, None] + place[..., 1] - p[None, :, None],
                   z[:, None, None] + place[..., 2] - p[:, None, None]]
            nearest = np.minimum(nearest, sum(axis * axis for axis in off))
        total += weight * (1 - np.sqrt(nearest))
    low, high = np.quantile(total, (0.02, 0.98))
    return (np.clip((total - low) / (high - low), 0, 1) * 255).astype(np.uint8)[..., None]


def written(name: str, picture: np.ndarray, vk_format: int, sizes: int) -> str:
    """One picture's file with `sizes` levels; its sha256."""
    z, y, x, _ = picture.shape
    levels, level = [], picture
    for i in range(sizes):
        data, back = packed(level, vk_format)
        levels.append(data)
        if i == 0:
            off = np.abs(back.astype(int) - level)[level.max(-1) > UNSEEN]
        if i + 1 < sizes:
            level = halved(level)
    file = ktx2((x, y, z), vk_format, levels)
    (OUT / name).write_bytes(file)
    print(f"{name}: {x} x {y} x {z}, {sum(map(len, levels)) / 2**20:.1f} MiB on the card, "
          f"{len(file) / 1e6:.1f} MB on disk, packing moves a value by {off.mean():.2f} of 255 on average")
    return hashlib.sha256(file).hexdigest()


def main() -> None:
    ask = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ask.add_argument("pour", help="the name of a pour beside this script, without .js")
    ask.add_argument("--browser", required=True, help="a headless Chrome that may use the graphics card")
    asked = ask.parse_args()
    version = subprocess.check_output([asked.browser, "--version"], text=True).strip()

    got = filmed(asked.pour, asked.browser)
    about = json.loads(got["about"])
    x, y, z = about["voxels"]
    across, down = about["across"], about["down"]

    def block(name: str, share: int) -> np.ndarray:
        size = (z // share, y * down // share, x * across // share, 4)
        return np.frombuffer(got[name], np.uint8).reshape(size)

    now, after, high, low = block("now", 1), block("next", 1), block("high", 2), block("low", 2)
    thickness = np.stack([now[..., 0], after[..., 0]], -1)
    glow = np.stack([now[..., 1], after[..., 1]], -1)

    def frame(a: np.ndarray, i: int) -> np.ndarray:
        rows, columns = a.shape[1] // down, a.shape[2] // across
        return a[:, i // across * rows:, i % across * columns:][:, :rows, :columns]

    # Fire is seen as long as the look that meets the most of it still gathers a hundredth of the peak.
    count = len(about["times"])
    gathers = [float(((frame(now, i)[..., 1] / 255.0) ** 2).sum(0).max()) for i in range(count)]
    burning = max(i + 1 for i, most in enumerate(gathers) if most > max(0.01 * max(gathers), 0.5))
    burning_down = -(-burning // across)
    glow = glow[:, :burning_down * y]

    seen = thickness.max(-1) > UNSEEN
    seen[:, :burning_down * y] |= glow.max(-1) > UNSEEN
    # Two voxels wider: what a smoothed reading touches, on the level of half the size as well.
    filled = coarser(grown(seen, (x, y), 2), BLOCK)
    # A frame's light is read for the matter of its own moment and of the next, and, as time nears it, for
    # that of the frame before, which lies in a box of another size.
    holds = coarser(seen, 2)
    read = holds.copy()
    for i in range(1, count):
        larger = about["grown"][i] / about["grown"][i - 1]
        before = frame(holds, i - 1)
        for axis, foot in enumerate(reversed(about["foot"])):
            side = before.shape[axis]
            place = np.floor(((np.arange(side) + 0.5) / side - foot) * larger * side + foot * side)
            inside = ((place >= 0) & (place < side)).reshape([-1 if axis == other else 1 for other in range(3)])
            before = before.take(place.clip(0, side - 1).astype(int), axis) & inside
        frame(read, i)[:] |= before
    read = grown(read, (x // 2, y // 2), 1)

    high, low = high.copy(), low.copy()
    for light, matter in ((high, now[..., 0]), (low, now[..., 1])):
        light[..., 3] = spread(light[..., 3], coarser(matter > UNSEEN, 2), read, (x // 2, y // 2))

    OUT.mkdir(parents=True, exist_ok=True)
    pour = asked.pour
    lumps = heaps()
    shipped = {
        f"{pour}.thickness.ktx2": written(f"{pour}.thickness.ktx2", thickness, BC5, 2),
        f"{pour}.glow.ktx2": written(f"{pour}.glow.ktx2", glow, BC5, 2),
        f"{pour}.high.ktx2": written(f"{pour}.high.ktx2", calmed(high, read), BC3, 2),
        f"{pour}.low.ktx2": written(f"{pour}.low.ktx2", calmed(low, read), BC3, 2),
        f"{pour}.filled.ktx2": written(
            f"{pour}.filled.ktx2", (filled[..., None] * 255).astype(np.uint8), R8, 1),
        "heaps.ktx2": written("heaps.ktx2", lumps, R8, 6),
    }
    source = hashlib.sha256((HERE / f"{pour}.js").read_bytes()).hexdigest()

    def listed(values) -> str:
        return "[" + ", ".join(f"{value:.6g}" if value % 1 else f"{value:.1f}" for value in values) + "]"

    def three(values) -> str:
        return "(" + listed(values)[1:-1] + ")"

    frames = "".join(
        f"        (at_s: {about['times'][i]:.6g}, grown: {about['grown'][i]:.4f}, "
        f"holds: ({three(box[:3])}, {three(box[3:])})),\n"
        for i, box in ((i, bounds(frame(seen, i))) for i in range(count)))
    digests = "".join(f'        "{name}": "{digest}",\n' for name, digest in shipped.items())
    (OUT / f"{pour}.ron").write_text(f"""\
// Written by scripts/vfx/cloud/make.py, never by hand: how the film of this cloud lies in the pictures
// beside this file, and the sha256 of each and of the pour it was made from.
// Frames lie side by side, `across` in a row, `down` rows; the first `burning` of them glow, and
// {pour}.glow.ktx2 holds `burning_down` rows. thickness and glow: a frame's own moment, then the next one's,
// as square roots of `thickest` and `brightest` (per metre, at the largest size). high and low: the light
// that arrives from +x +y +z and from -x -y -z, as square roots; then the share of soil, and the heat.
// filled: whether a block of {BLOCK} voxels a side holds anything. heaps.ktx2 is every film's.
// size_m: the box at its largest; `foot`, 0..1, is the place in it that stays still. A frame's box is
// `grown` of that, and `holds` is the part of it, 0..1, where there is anything.
// Made in {version} on {about['card']}, with {' '.join(FLAGS[2:])}.
(
    poured: "{source}",
    shipped: {{
{digests}    }},
    voxels: ({x}, {y}, {z}),
    across: {across},
    down: {down},
    burning: {burning},
    burning_down: {burning_down},
    size_m: {three(about['size'])},
    foot: {three(about['foot'])},
    thickest: {about['thickest']:.1f},
    brightest: {about['brightest']:.1f},
    frames: [
{frames}    ],
)
""")


if __name__ == "__main__":
    main()
