#!/usr/bin/env python3
"""Draws the tray icons the "sync tool" example and the Showcase's Tray Icon page use.

Each picture is Pushrod's square: a black outline, a white band, and a black mark that tells the
state, on a transparent background.  It is drawn on a 22 by 22 grid, the size of a menu bar icon on
macOS, two pixels to a step, so it is sharp at 1x and 2x.  Only the standard library is used.  Run
from the repository root:

    python3 scripts/generate_tray_images.py

The files are written to `assets/tray/`.
"""

import pathlib

from generate_skin_images import png

OUT = pathlib.Path("assets/tray")

# The icon's grid, and how many pixels a step of it takes.
GRID = 22
SCALE = 2

CLEAR = (0, 0, 0, 0)
BLACK = (0, 0, 0, 255)
WHITE = (255, 255, 255, 255)

# The outline and the band, the same in every state: (left, top, width, height, color).
SQUARE = [(2, 2, 18, 18, BLACK), (3, 3, 16, 16, WHITE)]

# Each picture's mark.
PICTURES = {
    "idle": [(6, 6, 10, 10, BLACK)],
    "syncing": [(6, 6, 10, 10, BLACK), (8, 8, 6, 6, WHITE)],
    "paused": [(6, 6, 4, 10, BLACK), (12, 6, 4, 10, BLACK)],
    "error": [(9, 5, 4, 7, BLACK), (9, 14, 4, 3, BLACK)],
}


def picture(mark):
    """Draws one icon.

    Args:
        mark: The rectangles that tell the state, as in `PICTURES`.

    Returns:
        The rows of the picture, each a list of (r, g, b, a) tuples.
    """
    size = GRID * SCALE
    rows = [[CLEAR] * size for _ in range(size)]

    for left, top, width, height, color in SQUARE + mark:
        for y in range(top * SCALE, (top + height) * SCALE):
            for x in range(left * SCALE, (left + width) * SCALE):
                rows[y][x] = color

    return rows


def main():
    """Writes every icon."""
    OUT.mkdir(parents=True, exist_ok=True)

    for name, mark in PICTURES.items():
        path = OUT / f"{name}.png"

        path.write_bytes(png(picture(mark)))
        print(f"wrote {path}")


if __name__ == "__main__":
    main()
