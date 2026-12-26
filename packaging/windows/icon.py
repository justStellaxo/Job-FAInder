"""Draw the app icon with the standard library only. Run again after changing the design."""

import struct
import zlib
from pathlib import Path

ACCENT, WHITE = (16, 106, 91), (255, 255, 255)
SAMPLES = 4


def inside(x: float, y: float) -> tuple[int, int, int] | None:
    """Colour of a point in the unit square: a magnifying glass on a rounded tile."""
    radius = 0.22
    dx, dy = max(radius - x, x - 1 + radius, 0), max(radius - y, y - 1 + radius, 0)
    if dx * dx + dy * dy > radius * radius:
        return None
    ring = ((x - 0.44) ** 2 + (y - 0.42) ** 2) ** 0.5
    if 0.17 <= ring <= 0.26:
        return WHITE
    along, across = (x + y - 0.86) / 2**0.5, (x - y - 0.02) / 2**0.5
    if 0.24 <= along <= 0.52 and abs(across) <= 0.055:
        return WHITE
    return ACCENT


def png(size: int) -> bytes:
    rows = bytearray()
    for row in range(size):
        rows.append(0)
        for column in range(size):
            hits = [
                inside((column + (i + 0.5) / SAMPLES) / size, (row + (j + 0.5) / SAMPLES) / size)
                for i in range(SAMPLES)
                for j in range(SAMPLES)
            ]
            solid = [hit for hit in hits if hit]
            count = max(len(solid), 1)
            rows += bytes(sum(hit[c] for hit in solid) // count for c in range(3))
            rows.append(255 * len(solid) // len(hits))

    def chunk(kind: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(bytes(rows), 9))
        + chunk(b"IEND", b"")
    )


def main() -> None:
    folder = Path(__file__).resolve().parent
    images = [(size, png(size)) for size in (16, 24, 32, 48, 64, 256)]
    offset = 6 + 16 * len(images)
    icon = struct.pack("<HHH", 0, 1, len(images))
    for size, data in images:
        icon += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    (folder / "jobfinder.ico").write_bytes(icon + b"".join(data for _, data in images))
    (folder / "jobfinder.png").write_bytes(images[-1][1])


if __name__ == "__main__":
    main()
