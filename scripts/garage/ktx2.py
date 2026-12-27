"""Light pictures, and tables of light, as KTX2 with a shared exponent (E5B9G9R9): 4 bytes a texel, filtered on every GPU, no
feature to ask for. Bevy 0.20.1 reads it as Rgb9e5Ufloat (`bevy_image/src/ktx2.rs`). One level: the lightmap
shader samples level 0 only."""
import struct
import numpy as np
import zstandard

MAGIC = b"\xabKTX 20\xbb\r\n\x1a\n"
E5B9G9R9, ZSTD = 123, 2


def pack(rgb):
    """Rows top first, linear, up to 65,408."""
    c = np.clip(np.asarray(rgb, np.float64), 0, 65408.0)
    m = c.max(-1)
    e = np.maximum(np.floor(np.log2(np.maximum(m, 1e-30))), -16) + 16
    e += np.floor(m / 2.0 ** (e - 24) + .5) >= 512
    q = np.floor(c / 2.0 ** (e - 24)[..., None] + .5).astype(np.uint32)
    return q[..., 0] | q[..., 1] << 9 | q[..., 2] << 18 | e.astype(np.uint32) << 27


def unpack(a):
    e = 2.0 ** ((a >> 27).astype(np.float64) - 24)
    return np.stack([(a >> s & 511) * e for s in (0, 9, 18)], -1)


def descriptor():
    """The format's own description: three 9-bit mantissas, each sharing the exponent at bit 27."""
    samples = b""
    for channel, bit in enumerate((0, 9, 18)):
        samples += struct.pack("<HBBIII", bit, 8, channel, 0, 0, 8448)
        samples += struct.pack("<HBBIII", 27, 4, channel | 0x20, 0, 15, 31)
    block = struct.pack("<IHHBBBB8B", 0, 2, 24 + len(samples), 1, 1, 1, 0, 0, 0, 0, 0, 4, 0, 0, 0) + b"\0" * 4 + samples
    return struct.pack("<I", 4 + len(block)) + block


def write(path, rgb):
    """[Depth,] rows top first, linear."""
    d, h, w = rgb.shape[:3] if rgb.ndim == 4 else (0, *rgb.shape[:2])
    raw = pack(rgb).astype("<u4").tobytes()
    data = zstandard.ZstdCompressor(level=19).compress(raw)
    dfd = descriptor()
    key = b"KTXorientation\0" + (b"rdi\0" if d else b"rd\0")
    kvd = struct.pack("<I", len(key)) + key + b"\0" * (-len(key) % 4)
    start = 80 + 24
    head = MAGIC + struct.pack("<9I", E5B9G9R9, 4, w, h, d, 0, 1, 1, ZSTD)
    head += struct.pack("<4I2Q", start, len(dfd), start + len(dfd), len(kvd), 0, 0)
    head += struct.pack("<3Q", start + len(dfd) + len(kvd), len(data), len(raw))
    with open(path, "wb") as f:
        f.write(head + dfd + kvd + data)
    back = read(path)
    worst = np.abs(back - np.clip(rgb, 0, 65408)).max() / max(float(np.max(rgb)), 1e-9)
    if worst > 1 / 256:
        raise SystemExit(f"{path}: reads back {worst:.4f} off")


def read(path):
    """A file of this format, whole: its first level, [depth,] rows top first."""
    b = open(path, "rb").read()
    fmt, _, w, h, d, _, _, _, scheme = struct.unpack_from("<9I", b, 12)
    if b[:12] != MAGIC or fmt != E5B9G9R9 or scheme not in (0, ZSTD):
        raise SystemExit(f"{path}: not a shared-exponent KTX2 (format {fmt}, scheme {scheme})")
    at, n, full = struct.unpack_from("<3Q", b, 80)
    raw = b[at:at + n]
    if scheme == ZSTD:
        raw = zstandard.ZstdDecompressor().decompress(raw, max_output_size=full)
    a = np.frombuffer(raw, "<u4")
    return unpack(a.reshape((d, h, w) if d else (h, w)))
