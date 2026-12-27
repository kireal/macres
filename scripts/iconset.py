#!/usr/bin/env python3
"""Wrap the Rust sprite renderer's raw RGBA output as a macOS iconset."""
import struct
import sys
import zlib
from pathlib import Path

output = Path(sys.argv[1])
output.mkdir(exist_ok=True)


def chunk(tag, data):
    return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))


for size in (16, 32, 64, 128, 256, 512, 1024):
    header = struct.pack(">2I5B", size, size, 8, 6, 0, 0, 0)
    pixels = b"".join(b"\0" + sys.stdin.buffer.read(size * 4) for _ in range(size))
    assert len(pixels) == (size * 4 + 1) * size
    png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
    png += chunk(b"IDAT", zlib.compress(pixels, 9)) + chunk(b"IEND", b"")
    for scale in (1, 2):
        points = size // scale
        if points in (16, 32, 128, 256, 512):
            retina = "@2x" if scale == 2 else ""
            (output / f"icon_{points}x{points}{retina}.png").write_bytes(png)
