"""A 3D picture of linear RGBA8 texels as a KTX2 file.

Uncompressed: block codecs have no third dimension. Bevy loads a file deeper than one layer as a 3D
texture.
"""

from __future__ import annotations

import struct

VK_FORMAT_R8G8B8A8_UNORM = 37
IDENTIFIER = b"\xabKTX 20\xbb\r\n\x1a\n"


def descriptor() -> bytes:
    """KTX2's data format descriptor for linear RGBA8 (Khronos Data Format 1.3, basic block)."""
    samples = b"".join(
        struct.pack("<HBBIII", 8 * i, 7, channel, 0, 0, 255) for i, channel in enumerate((0, 1, 2, 15))
    )
    # Texel block 1×1×1 (stored less one), plane 0 of 4 bytes.
    block = struct.pack("<IHHBBBB4B8B", 0, 2, 24 + len(samples), 1, 1, 1, 0, 0, 0, 0, 0, 4, *([0] * 7))
    return struct.pack("<I", 4 + len(block) + len(samples)) + block + samples


def encode(size: tuple[int, int, int], levels: list[bytes]) -> bytes:
    """`size` texels (x, y, z) and its `levels`, largest first, each with x fastest and z slowest."""
    dfd = descriptor()
    dfd_at = 80 + 24 * len(levels)
    header = IDENTIFIER + struct.pack(
        "<9I", VK_FORMAT_R8G8B8A8_UNORM, 1, *size, 0, 1, len(levels), 0)
    header += struct.pack("<4I2Q", dfd_at, len(dfd), 0, 0, 0, 0)
    index, body, offset = [], b"", dfd_at + len(dfd)
    # The smallest level stands first in the file, the index largest first.
    for level in reversed(levels):
        index.append(struct.pack("<3Q", offset + len(body), len(level), len(level)))
        body += level
    return header + b"".join(reversed(index)) + dfd + body


def decode(data: bytes) -> tuple[tuple[int, int, int], bytes]:
    """The size and the texels of a one-level file [`encode`] wrote; `ValueError` for any other."""
    if len(data) >= 104:
        size = struct.unpack_from("<3I", data, 20)
        texels = data[-4 * size[0] * size[1] * size[2]:]
        if encode(size, [texels]) == data:
            return size, texels
    raise ValueError("this is not a one-level 3D picture of RGBA8 texels")
