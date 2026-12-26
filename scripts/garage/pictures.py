"""Colour, files and the rain picture for yard_bake.py. numpy only."""
import struct, zlib
import numpy as np


def white_of(rgb):
    """The light that a picture stores as full white: the brightest thousandth reaches it, the rest keeps its 8 bits."""
    return float(max(np.percentile(rgb.max(-1), 99.9), 1e-6))


def encode(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= .0031308, c * 12.92, 1.055 * np.power(c, 1 / 2.4) - .055)


def write_png(path, a):
    """a: 0..1, row 0 = v 0."""
    a = (np.clip(a, 0, 1) * 255 + .5).astype(np.uint8)
    h, w, n = a.shape
    raw = b"".join(b"\0" + r.tobytes() for r in a)
    ch = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + ch(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, {3: 2, 4: 6}[n], 0, 0, 0)) + ch(b"IDAT", zlib.compress(raw, 9)) + ch(b"IEND", b""))


def light_picture(path, light, alpha):
    """sRGB-coded light under its own white, which it returns in cd/m2."""
    white = white_of(light)
    write_png(path, np.dstack([encode(light / white), alpha]))
    return white


def calm(light, reach, over):
    """No texel brighter than `over` times the middle of its neighbourhood, `reach` texels each way: (rows, columns)."""
    v, u = reach
    top = light.max(-1)
    p = np.pad(top, ((v, v), (u, u)), mode="edge")
    near = np.stack([np.median(np.lib.stride_tricks.sliding_window_view(p[r:r + 2 * v + 1], (2 * v + 1, 2 * u + 1))[0], axis=(-2, -1)) for r in range(len(top))])
    return light * np.minimum(1, over * near / np.maximum(top, 1e-9))[..., None]


def streaks(size, metres, per_m2, long, wide, seed):
    """Falling drops, one frame's smear each, upright: the shader leans them."""
    w, h = size
    rng = np.random.RandomState(seed)
    im = np.zeros((h, w))
    sx, sy = w / metres[0], h / metres[1]
    for _ in range(int(per_m2 * metres[0] * metres[1])):
        L, W = rng.uniform(*long), rng.uniform(*wide)
        x, y = rng.uniform(0, metres[0]), rng.uniform(.02, metres[1] - L - .02)
        n = int(L * sy) + 1
        r = (np.arange(n) + .5) / n
        ends = np.clip(np.minimum(r, 1 - r) * 6, 0, 1)
        bright = rng.uniform(.45, 1)
        rows = (y * sy + np.arange(n)).astype(int)
        half = W * sx / 2
        for k in range(-3, 4):
            c = int(x * sx) + k
            cover = np.clip(half + .5 - abs(c + .5 - x * sx), 0, min(1, 2 * half + .2))
            im[rows, c % w] = np.maximum(im[rows, c % w], cover * ends * bright)
    return im


def rain(path, size, spec):
    """Red: streaks; green: drips. It tiles sideways; no streak crosses top or bottom, where the shader shifts the next tile."""
    fall, drip = (streaks(size, spec["tile"], *(spec[k][n] for n in ("per_m2", "long", "wide")), seed) for k, seed in (("streaks", 2), ("drips", 5)))
    write_png(path, np.dstack([fall, drip, np.zeros_like(fall)]))
