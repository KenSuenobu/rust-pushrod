#!/usr/bin/env python3
"""Writes the character names that `CharacterPicker` (`pushrod-extra-widgets`) has built in.

The names come from the Unicode Character Database, through Python's `unicodedata`.  Only the
standard library is used.  Run from the repository root:

    python3 scripts/generate_character_names.py

The table is written to `pushrod-extra-widgets/src/character_names.txt`: a line `= Arrows` starts
each block, and a line `2192 RIGHTWARDS ARROW` follows for each of its characters, in the order
the picker shows them.
"""

import pathlib
import unicodedata

OUT = pathlib.Path("pushrod-extra-widgets/src/character_names.txt")

# Each block: its name in the picker, and its ranges of code points in the order shown.
BLOCKS = [
    ("Latin-1", [(0x00A0, 0x00FF)]),
    ("Latin Extended", [(0x0100, 0x017F)]),
    ("Greek", [(0x0370, 0x03FF)]),
    ("Cyrillic", [(0x0400, 0x04FF)]),
    ("Punctuation", [(0x2010, 0x205E)]),
    ("Superscripts", [(0x2070, 0x209F)]),
    ("Currency", [(0x20A0, 0x20BF)]),
    ("Letterlike", [(0x2100, 0x214F)]),
    ("Number forms", [(0x2150, 0x218B)]),
    # The plain single and double arrows first, as in the mockup; then the variants.
    ("Arrows", [(0x2190, 0x2199), (0x21D0, 0x21D5), (0x219A, 0x21CF), (0x21D6, 0x21FF)]),
    ("Math", [(0x2200, 0x22FF)]),
    ("Technical", [(0x2300, 0x23FF)]),
    ("Box drawing", [(0x2500, 0x257F)]),
    ("Block elements", [(0x2580, 0x259F)]),
    ("Shapes", [(0x25A0, 0x25FF)]),
    ("Symbols", [(0x2600, 0x26FF)]),
    ("Dingbats", [(0x2700, 0x27BF)]),
]

# Unassigned, control, and format characters, separators, and marks that need a base character:
# none of them can be shown in a cell of its own.
LEFT_OUT = {"Cn", "Cc", "Cf", "Zs", "Zl", "Zp", "Mn", "Me"}

# Blank, but asked for often enough to keep.
KEPT = {0x00A0}


def main():
    """Writes the table."""
    lines = []

    for name, ranges in BLOCKS:
        lines.append(f"= {name}")

        for first, last in ranges:
            for code in range(first, last + 1):
                if code in KEPT or unicodedata.category(chr(code)) not in LEFT_OUT:
                    lines.append(f"{code:04X} {unicodedata.name(chr(code))}")

    OUT.write_text("\n".join(lines) + "\n", encoding="ascii")


if __name__ == "__main__":
    main()
