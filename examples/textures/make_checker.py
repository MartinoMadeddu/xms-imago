"""A grey checker for displacement and UV checks: 512 square, 8 by 8 squares,
black and white with a two-pixel soft edge (no stair-steps when displaced).

    python3 make_checker.py checker.png
"""
import struct
import sys
import zlib

N, CELLS, SOFT = 512, 8, 2.0


def value(x, y):
    s = N / CELLS
    # Distance to the nearest edge across each axis, in pixels
    fx, fy = (x + 0.5) % s, (y + 0.5) % s
    ex, ey = min(fx, s - fx), min(fy, s - fy)
    on = (int((x + 0.5) // s) + int((y + 0.5) // s)) % 2
    edge = min(ex, ey)
    t = min(edge / SOFT, 1.0)
    mid = 0.5
    v = mid + (1.0 if on else -1.0) * 0.5 * t
    return max(0, min(255, round(v * 255)))


def png(path):
    rows = b"".join(b"\x00" + bytes(value(x, y) for x in range(N)) for y in range(N))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    head = struct.pack(">IIBBBBB", N, N, 8, 0, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


png(sys.argv[1] if len(sys.argv) > 1 else "checker.png")
