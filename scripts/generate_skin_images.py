#!/usr/bin/env python3
"""Draws the pictures of "Pebble", the sample skin the Pushrod Showcase's Skins page uses.

Each picture is a small rounded box with a one-pixel outline and a top-to-bottom shade, on a
transparent background.  A skin stretches it as a nine-slice image: the corners keep their size
and the rest is stretched.  Only the standard library is used.  Run from the repository root:

    python3 scripts/generate_skin_images.py

The files are written to `assets/skin/`.
"""

import pathlib
import struct
import zlib

OUT = pathlib.Path("assets/skin")

# How many samples per pixel side are taken to smooth the rounded corners.
SAMPLES = 4

# Each picture: name -> (size, corner radius, outline, top shade, bottom shade), colors as RGB.
PICTURES = {
    "button": (16, 5, (70, 90, 120), (250, 252, 255), (205, 216, 232)),
    "button-pressed": (16, 5, (40, 60, 90), (150, 168, 196), (186, 200, 222)),
    "check-box": (12, 3, (70, 90, 120), (255, 255, 255), (226, 233, 244)),
    "check-box-pressed": (12, 3, (40, 60, 90), (176, 192, 216), (200, 212, 232)),
    "text-field": (12, 3, (110, 125, 150), (236, 240, 246), (255, 255, 255)),
    "text-field-focused": (12, 3, (40, 110, 200), (232, 240, 252), (255, 255, 255)),
    "progress-track": (12, 5, (110, 125, 150), (214, 221, 232), (238, 242, 248)),
    "progress-fill": (8, 3, (30, 80, 150), (120, 170, 235), (60, 115, 200)),
}


def inside(x, y, size, radius, inset):
    """Returns whether a point is inside the rounded box drawn `inset` pixels in from the edge.

    Args:
        x: Horizontal position, in pixels (may be fractional).
        y: Vertical position, in pixels (may be fractional).
        size: The width and height of the picture.
        radius: The corner radius of the outer box.
        inset: How far inside the picture's edge the box is.

    Returns:
        True if the point is inside the box.
    """
    low, high = inset, size - inset
    r = max(radius - inset, 0)

    if not (low <= x <= high and low <= y <= high):
        return False

    # The nearest corner's center; outside the corner squares the point is inside.
    cx = low + r if x < low + r else (high - r if x > high - r else x)
    cy = low + r if y < low + r else (high - r if y > high - r else y)

    return (x - cx) ** 2 + (y - cy) ** 2 <= r * r


def picture(size, radius, outline, top, bottom):
    """Draws one picture.

    Args:
        size: The width and height, in pixels.
        radius: The corner radius, in pixels.
        outline: The RGB color of the one-pixel outline.
        top: The RGB color of the inside at the top.
        bottom: The RGB color of the inside at the bottom.

    Returns:
        The rows of the picture, each a list of (r, g, b, a) tuples.
    """
    rows = []

    for py in range(size):
        t = py / (size - 1)
        shade = tuple(round(top[i] + (bottom[i] - top[i]) * t) for i in range(3))
        row = []

        for px in range(size):
            box = face = 0

            for sy in range(SAMPLES):
                for sx in range(SAMPLES):
                    x = px + (sx + 0.5) / SAMPLES
                    y = py + (sy + 0.5) / SAMPLES
                    box += inside(x, y, size, radius, 0)
                    face += inside(x, y, size, radius, 1)

            total = SAMPLES * SAMPLES

            if box == 0:
                row.append((0, 0, 0, 0))
                continue

            # The share of the covered samples that are the inside, the rest being outline.
            mix = face / box
            color = tuple(round(outline[i] + (shade[i] - outline[i]) * mix) for i in range(3))
            row.append(color + (round(255 * box / total),))

        rows.append(row)

    return rows


def chunk(kind, data):
    """Returns one PNG chunk.

    Args:
        kind: The four-byte chunk type.
        data: The chunk's bytes.

    Returns:
        The chunk, with its length and checksum.
    """
    return (
        struct.pack(">I", len(data))
        + kind
        + data
        + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    )


def png(rows):
    """Encodes a picture as an 8-bit RGBA PNG file.

    Args:
        rows: The rows of the picture, each a list of (r, g, b, a) tuples.

    Returns:
        The bytes of the file.
    """
    height, width = len(rows), len(rows[0])
    raw = b"".join(b"\x00" + bytes(v for pixel in row for v in pixel) for row in rows)

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def main():
    """Writes every picture of the skin."""
    OUT.mkdir(parents=True, exist_ok=True)

    for name, spec in PICTURES.items():
        path = OUT / f"{name}.png"

        path.write_bytes(png(picture(*spec)))
        print(f"wrote {path}")


if __name__ == "__main__":
    main()
