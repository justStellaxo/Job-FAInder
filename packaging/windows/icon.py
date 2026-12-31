"""Draw the app icon with the standard library only. Run again after changing the design."""

import struct
import zlib
from pathlib import Path

ACCENT, WHITE, MINT = (65, 73, 193), (255, 255, 255), (151, 252, 219)
SAMPLES = 4


def on_segment(x, y, start, end, width):
    """Round caps keep the check legible at the smallest taskbar sizes."""
    dx, dy = end[0] - start[0], end[1] - start[1]
    px, py = x - start[0], y - start[1]
    t = min(1, max(0, (px * dx + py * dy) / (dx * dx + dy * dy)))
    return (px - t * dx) ** 2 + (py - t * dy) ** 2 <= (width / 2) ** 2


def inside(x: float, y: float) -> tuple[int, int, int] | None:
    """The same 34-point grid as the in-app wordmark in native/ui/design.rs."""
    radius = 10 / 34
    dx, dy = max(radius - x, x - 1 + radius, 0), max(radius - y, y - 1 + radius, 0)
    if dx * dx + dy * dy > radius * radius:
        return None
    x, y = 34 * x - 15, 34 * y - 15
    ring = (x * x + y * y) ** 0.5
    if 7 <= ring <= 9.6 or on_segment(x, y, (6, 6), (11, 11), 2.6):
        return WHITE
    if ring < 7 and (on_segment(x, y, (-4, 0), (-1, 2.8), 1.88)
                     or on_segment(x, y, (-1, 2.8), (4, -3), 1.88)):
        return MINT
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
