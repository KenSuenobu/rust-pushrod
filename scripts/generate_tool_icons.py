#!/usr/bin/env python3
"""Draws the tool palette icons the Pushrod Extra Showcase uses, as 16 by 16 PNG files.

Each icon is drawn black on a transparent background, so the tool palette can draw it inverted
(white) on a selected item.  Only the standard library is used.  Run from the repository root:

    python3 scripts/generate_tool_icons.py

The files are written to `assets/tool-palette/`.
"""

import pathlib
import struct
import zlib

SIZE = 16
OUT = pathlib.Path("assets/tool-palette")


def blank():
    """Returns an empty (transparent) icon: a list of rows of booleans."""
    return [[False] * SIZE for _ in range(SIZE)]


def plot(icon, x, y):
    """Sets one pixel, ignoring points outside the icon."""
    if 0 <= x < SIZE and 0 <= y < SIZE:
        icon[y][x] = True


def line(icon, x0, y0, x1, y1):
    """Draws a one-pixel line from (x0, y0) to (x1, y1), inclusive."""
    dx, dy = abs(x1 - x0), -abs(y1 - y0)
    sx, sy = (1 if x0 < x1 else -1), (1 if y0 < y1 else -1)
    err = dx + dy

    while True:
        plot(icon, x0, y0)

        if x0 == x1 and y0 == y1:
            return

        e2 = 2 * err

        if e2 >= dy:
            err += dy
            x0 += sx

        if e2 <= dx:
            err += dx
            y0 += sy


def rect(icon, x, y, w, h, filled=False):
    """Draws a rectangle outline, or a filled rectangle."""
    for row in range(y, y + h):
        for col in range(x, x + w):
            edge = row in (y, y + h - 1) or col in (x, x + w - 1)

            if filled or edge:
                plot(icon, col, row)


def ellipse(icon, x, y, w, h):
    """Draws an ellipse outline inside a box."""
    cx, cy = x + (w - 1) / 2, y + (h - 1) / 2
    rx, ry = (w - 1) / 2, (h - 1) / 2

    for row in range(y, y + h):
        for col in range(x, x + w):
            d = ((col - cx) / rx) ** 2 + ((row - cy) / ry) ** 2

            if 0.70 <= d <= 1.15:
                plot(icon, col, row)


def arrow():
    """The selection arrow: a filled pointer, tip at the top left."""
    icon = blank()

    for row in range(2, 13):
        for col in range(2, 2 + (row - 1)):
            if col - 2 <= (row - 2) * 0.9:
                plot(icon, col, row)

    line(icon, 7, 10, 12, 14)
    line(icon, 8, 10, 13, 14)
    return icon


def pencil():
    """A diagonal line, bottom left to top right."""
    icon = blank()

    line(icon, 2, 13, 13, 2)
    line(icon, 3, 13, 13, 3)
    return icon


def straight_line():
    """A horizontal line."""
    icon = blank()

    rect(icon, 2, 7, 12, 2, filled=True)
    return icon


def rectangle():
    """A rectangle outline."""
    icon = blank()

    rect(icon, 2, 4, 12, 8)
    return icon


def oval():
    """An ellipse outline."""
    icon = blank()

    ellipse(icon, 1, 4, 14, 9)
    return icon


def filled_rectangle():
    """A filled rectangle."""
    icon = blank()

    rect(icon, 2, 4, 12, 8, filled=True)
    return icon


def button():
    """A button: a wide rectangle with a line for its label."""
    icon = blank()

    rect(icon, 1, 4, 14, 8)
    line(icon, 4, 7, 11, 7)
    line(icon, 4, 8, 11, 8)
    return icon


def check_box():
    """A check box: a small square and a dash for its label."""
    icon = blank()

    rect(icon, 1, 4, 7, 7)
    line(icon, 10, 7, 14, 7)
    return icon


def text_field():
    """A text field: a wide rectangle with a text cursor at its left."""
    icon = blank()

    rect(icon, 0, 4, 16, 8)
    line(icon, 3, 6, 3, 9)
    return icon


ICONS = {
    "arrow": arrow,
    "pencil": pencil,
    "line": straight_line,
    "rectangle": rectangle,
    "ellipse": oval,
    "filled-rectangle": filled_rectangle,
    "button": button,
    "check-box": check_box,
    "text-field": text_field,
}


def png(icon):
    """Encodes an icon as an RGBA PNG: black where set, transparent elsewhere."""
    raw = b"".join(
        b"\x00" + b"".join(b"\x00\x00\x00\xff" if on else b"\x00\x00\x00\x00" for on in row)
        for row in icon
    )

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)

    header = struct.pack(">IIBBBBB", SIZE, SIZE, 8, 6, 0, 0, 0)

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def main():
    """Writes every icon."""
    OUT.mkdir(parents=True, exist_ok=True)

    for name, draw in ICONS.items():
        (OUT / f"{name}.png").write_bytes(png(draw()))


if __name__ == "__main__":
    main()
