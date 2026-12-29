"""Block compression of 3D pictures, and their KTX2 files.

A 3D picture is compressed a flat slice at a time, which is how a graphics card reads one: BC4 (one
channel), BC5 (two) and BC3 (a colour, and a channel of its own). Pictures are [z, y, x, channels] of
u8, x and y a multiple of four.
"""

from __future__ import annotations

import struct
from compression import zstd

import numpy as np

R8, BC3, BC5 = 9, 137, 141  # VkFormat, all of them linear


def split(a: np.ndarray) -> np.ndarray:
    """[z, y, x, c] to [n, 16, c], blocks in file order: x fastest, then y, then z."""
    z, y, x, c = a.shape
    if x % 4 or y % 4:
        raise ValueError(f"a slice of {x} x {y} does not divide into blocks of 4 x 4")
    return a.reshape(z, y // 4, 4, x // 4, 4, c).transpose(0, 1, 3, 2, 4, 5).reshape(-1, 16, c)


def joined(b: np.ndarray, shape: tuple[int, int, int]) -> np.ndarray:
    z, y, x = shape
    return b.reshape(z, y // 4, x // 4, 4, 4, -1).transpose(0, 1, 3, 2, 4, 5).reshape(z, y, x, -1)


class Best:
    """Of several tries at each block, the one with the least error."""

    def __init__(self, count: int):
        self.error, self.parts = np.full(count, np.inf), None

    def offer(self, error: np.ndarray, *parts: np.ndarray) -> None:
        if self.parts is None:
            self.parts = [part.copy() for part in parts]
        better = error < self.error
        self.error[better] = error[better]
        for kept, part in zip(self.parts, parts):
            kept[better] = part[better]


def bc4(v: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """[n, 16] to [n, 8] bytes and the [n, 16] values a card reads back."""
    v = v.astype(np.float32)
    low, high = v.min(1), v.max(1)
    best = Best(len(v))
    for inset in (0.0, 1 / 32, 1 / 16):  # ends a little inside the range serve most blocks better
        first = np.round(high - (high - low) * inset)
        last = np.round(low + (high - low) * inset)
        steps = [((7 - i) * first + i * last) / 7 for i in range(1, 7)]
        palette = np.stack([first, last, *steps], -1)
        index = np.abs(v[:, :, None] - palette[:, None, :]).argmin(-1)
        # Equal ends select the mode with six values, where index 0 still means the first end.
        index[first == last] = 0
        got = np.take_along_axis(palette, index, 1)
        best.offer(((got - v) ** 2).sum(1), first, last, index, got)
    first, last, index, got = best.parts
    bits = (index.astype(np.uint64) << (3 * np.arange(16, dtype=np.uint64))).sum(1, dtype=np.uint64)
    word = first.astype(np.uint64) | last.astype(np.uint64) << np.uint64(8) | bits << np.uint64(16)
    return word.astype("<u8").view(np.uint8).reshape(-1, 8), np.round(got).astype(np.uint8)


def to_565(colour: np.ndarray) -> np.ndarray:
    r, g, b = np.round(np.clip(colour, 0, 255) * np.array([31, 63, 31]) / 255).astype(np.uint64).T
    return r << np.uint64(11) | g << np.uint64(5) | b


def from_565(word: np.ndarray) -> np.ndarray:
    word = word.astype(np.uint32)
    r, g, b = word >> 11, word >> 5 & 63, word & 31
    return np.stack([r << 3 | r >> 2, g << 2 | g >> 4, b << 3 | b >> 2], -1).astype(np.float32)


def colours(v: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """[n, 16, 3] to BC3's 8 bytes of colour, always four to a block, and the values read back."""
    v = v.astype(np.float32)
    mean = v.mean(1)
    off = v - mean[:, None]
    axis = np.linalg.eigh(np.einsum("nic,nid->ncd", off, off))[1][:, :, -1]
    along = np.einsum("nic,nc->ni", off, axis)
    ends = [mean + axis * along.max(1)[:, None], mean + axis * along.min(1)[:, None]]
    share = np.array([1, 0, 2 / 3, 1 / 3], np.float32)
    best = Best(len(v))
    for _ in range(3):
        first, last = to_565(ends[0]), to_565(ends[1])
        palette = (from_565(first)[:, None] * share[None, :, None]
                   + from_565(last)[:, None] * (1 - share[None, :, None]))
        index = ((v[:, :, None] - palette[:, None]) ** 2).sum(-1).argmin(-1)
        got = np.take_along_axis(palette, index[:, :, None], 1)
        best.offer(((got - v) ** 2).sum((1, 2)), first, last, index, got)
        # The ends that fit these indices best, by least squares.
        a, b = share[index], 1 - share[index]
        aa, bb, ab = (a * a).sum(1), (b * b).sum(1), (a * b).sum(1)
        solves = aa * bb - ab * ab
        ok, solves = (solves > 1e-3)[:, None], np.maximum(solves, 1e-3)[:, None]
        av, bv = np.einsum("ni,nic->nc", a, v), np.einsum("ni,nic->nc", b, v)
        ends = [np.where(ok, (av * bb[:, None] - bv * ab[:, None]) / solves, ends[0]),
                np.where(ok, (bv * aa[:, None] - av * ab[:, None]) / solves, ends[1])]
    first, last, index, got = best.parts
    bits = (index.astype(np.uint64) << (2 * np.arange(16, dtype=np.uint64))).sum(1, dtype=np.uint64)
    word = first | last << np.uint64(16) | bits << np.uint64(32)
    return word.astype("<u8").view(np.uint8).reshape(-1, 8), np.round(got).astype(np.uint8)


def packed(a: np.ndarray, vk_format: int) -> tuple[bytes, np.ndarray]:
    """The bytes of `a`, and what a card reads back from them. BC3 packs the fourth channel apart."""
    if vk_format == R8:
        return a.tobytes(), a
    parts = {BC5: [(bc4, 0), (bc4, 1)], BC3: [(bc4, 3), (colours, slice(0, 3))]}[vk_format]
    out, seen = [], []
    for slice_ in a:  # one at a time: a film whole would need several gigabytes of room
        b = split(slice_[None])
        got = np.empty_like(b)
        done = []
        for pack, channel in parts:
            data, got[..., channel] = pack(b[..., channel])
            done.append(data)
        out.append(np.concatenate(done, 1).tobytes())
        seen.append(joined(got, (1, *slice_.shape[:2])))
    return b"".join(out), np.concatenate(seen)


def halved(a: np.ndarray) -> np.ndarray:
    """Half as many texels a side, each the mean of eight."""
    z, y, x, c = a.shape
    eight = a.reshape(z // 2, 2, y // 2, 2, x // 2, 2, c).astype(np.uint16).sum((1, 3, 5))
    return (eight + 4 >> 3).astype(np.uint8)


def descriptor(vk_format: int) -> bytes:
    """KTX2's data format descriptor (Khronos Data Format 1.3, basic block)."""
    model, side, size, parts = {
        R8: (1, 0, 1, [(0, 8, 0, 255)]),
        BC3: (130, 3, 16, [(0, 64, 15, 2**32 - 1), (64, 64, 0, 2**32 - 1)]),
        BC5: (132, 3, 16, [(0, 64, 0, 2**32 - 1), (64, 64, 1, 2**32 - 1)]),
    }[vk_format]
    samples = b"".join(
        struct.pack("<HBBIII", at, bits - 1, channel, 0, 0, most) for at, bits, channel, most in parts)
    block = struct.pack("<IHHBBBB4B8B", 0, 2, 24 + len(samples), model, 1, 1, 0, side, side, 0, 0,
                        size, *([0] * 7))
    return struct.pack("<I", 4 + len(block) + len(samples)) + block + samples


def ktx2(size: tuple[int, int, int], vk_format: int, levels: list[bytes]) -> bytes:
    """A 3D picture of `size` texels (x, y, z), its `levels` largest first, each compressed again by
    Zstandard."""
    about = descriptor(vk_format)
    about_at = 80 + 24 * len(levels)
    head = b"\xabKTX 20\xbb\r\n\x1a\n" + struct.pack("<9I", vk_format, 1, *size, 0, 1, len(levels), 2)
    head += struct.pack("<4I2Q", about_at, len(about), 0, 0, 0, 0)
    index, body, offset = [], b"", about_at + len(about)
    for level in reversed(levels):  # the smallest level stands first in the file, the index largest first
        small = zstd.compress(level, 19)
        index.append(struct.pack("<3Q", offset + len(body), len(small), len(level)))
        body += small
    return head + b"".join(reversed(index)) + about + body
