#!/usr/bin/env python3
"""Writes the sample GEM resource files: PREFS.RSC (Atari, big-endian), prefs_pc.rsc (PC,
little-endian), and their headers.

The samples are this repository's own: a preferences dialog, a menu, an alert, a string, and an
icon, laid out as a resource editor writes them.  Run it from anywhere; it writes beside itself.
"""

import pathlib
import struct

G_BOX, G_TEXT, G_IBOX, G_BUTTON, G_STRING, G_FBOXTEXT, G_FTEXT = 20, 21, 25, 26, 28, 30, 29
G_ICON, G_TITLE = 31, 32
SELECTABLE, DEFAULT, EXIT, EDITABLE, RBUTTON, LASTOB = 1, 2, 4, 8, 16, 32
SELECTED, DISABLED, OUTLINED = 1, 8, 16


class Node:
    """One object, with what it shows."""

    def __init__(self, name, kind, x, y, w, h, show=None, flags=0, state=0, children=(), extended=0):
        self.name, self.kind, self.box = name, kind, (x, y, w, h)
        self.show, self.flags, self.state = show, flags, state
        self.children, self.extended = list(children), extended


def dialog():
    """The preferences dialog: two radio groups, a text field, an icon, and two exit buttons."""
    radios = lambda *items: [
        Node(name, G_BUTTON, x, 0, 9, 1, label, SELECTABLE | RBUTTON, state)
        for name, label, x, state in items
    ]
    return Node("PREFS", G_BOX, 0, 0, 40, 12, 0x00021100, state=OUTLINED, children=[
        Node("HEADING", G_STRING, 2, 1, 20, 1, "Preferences"),
        Node("DRIVE", G_ICON, 33, 0, 4, 2, "icon"),
        Node("L_SIZE", G_STRING, 2, 3, 6, 1, "Size:"),
        Node("SIZES", G_IBOX, 10, 3, 29, 1, 0x00001100, children=radios(
            ("SMALL", "Small", 0, 0), ("MEDIUM", "Medium", 10, SELECTED), ("LARGE", "Large", 20, 0))),
        Node("L_SOUND", G_STRING, 2, 5, 6, 1, "Sound:"),
        Node("SOUNDS", G_IBOX, 10, 5, 29, 1, 0x00001100, children=radios(
            ("ON", "On", 0, SELECTED), ("OFF", "Off", 10, 0))),
        Node("NAME", G_FTEXT, 2, 7, 26, 1, ("Jane Doe", "Name: ______________", "X" * 14),
             EDITABLE),
        Node("CANCEL", G_BUTTON, 18, 9, 9, 1, "Cancel", SELECTABLE | EXIT, extended=18),
        Node("OK", G_BUTTON, 29, 9, 9, 1, "OK", SELECTABLE | DEFAULT | EXIT),
    ])


def menu():
    """A menu bar with a Desk menu and a File menu."""
    item = lambda name, text, y, state=0: Node(name, G_STRING, 0, y, 20, 1, text, state=state)
    desk = [item("ABOUT", "  About...", 0), item(None, "--------------------", 1, DISABLED)]
    desk += [item(None, f"  Desk Accessory {n}", n + 1) for n in range(1, 7)]
    files = [item("OPEN", "  Open...      ^O ", 0), item("SAVE", "  Save         ^S ", 1, DISABLED),
             item(None, "--------------------", 2, DISABLED), item("QUIT", "  Quit         ^Q ", 3)]
    return Node("MENU", G_IBOX, 0, 0, 80, 25, 0x00000000, children=[
        Node(None, G_BOX, 0, 0, 80, 1, 0x00001100, children=[
            Node(None, G_IBOX, 2, 0, 12, 1, 0x00000000, children=[
                Node("T_DESK", G_TITLE, 0, 0, 6, 1, " Desk "),
                Node("T_FILE", G_TITLE, 6, 0, 6, 1, " File "),
            ])]),
        Node(None, G_IBOX, 0, 1, 80, 19, 0x00000000, children=[
            Node(None, G_BOX, 2, 0, 20, 8, 0x00FF1100, children=desk),
            Node(None, G_BOX, 8, 0, 20, 4, 0x00FF1100, children=files),
        ]),
    ])


FREE_STRINGS = [("SURE", "[2][Discard your changes?][ Discard |Cancel]"), ("GREETING", "Welcome")]


class Writer:
    """Lays out a resource file: the header, the data, then the objects and tables."""

    def __init__(self, order):
        self.order = order
        self.data = bytearray(36)

    def pack(self, fmt, *values):
        return struct.pack(self.order + fmt, *values)

    def add(self, data):
        """Appends bytes at an even offset and returns where they are."""
        if len(self.data) % 2:
            self.data.append(0)
        at = len(self.data)
        self.data += data
        return at

    def text(self, text):
        return self.add(text.encode("latin-1") + b"\0")

    def words(self, rows):
        return self.add(self.pack(f"{len(rows)}H", *rows))

    def spec(self, node):
        if node.kind in (G_BOX, G_IBOX):
            return node.show
        if node.kind in (G_STRING, G_BUTTON, G_TITLE):
            return self.text(node.show)
        if node.kind in (G_TEXT, G_FTEXT, G_FBOXTEXT):
            value, template, valid = (self.text(t) for t in node.show)
            return self.add(self.pack("3L8H", value, template, valid, 3, 0, 0, 0x1100, 0, 0,
                                      len(node.show[0]) + 1, len(node.show[1]) + 1))
        # A 32 by 24 disk: a filled body with a label, and a mask of the whole body.
        rows = range(24)
        mask = [w for y in rows for w in ((0x3FFF, 0xFFFC) if 1 <= y <= 22 else (0, 0))]
        data = [w for y in rows for w in (
            (0x3FFF, 0xFFFC) if y in (1, 22) else
            (0x2000, 0x0004) if 3 <= y <= 11 else
            (0x27FF, 0xFFE4) if 14 <= y <= 20 else
            (0x2000, 0x0004) if 1 < y < 22 else (0, 0))]
        mask, data, name = self.words(mask), self.words(data), self.text("Disk")
        return self.add(self.pack("3L11H", mask, data, name, 0x1000, 0, 0, 0, 0, 32, 24, 0, 24, 32, 8))


def flatten(tree):
    """Returns a tree's objects in order, each with its next, head, and tail."""
    out = []

    def visit(node):
        index = len(out)
        entry = [node, -1, -1, -1]
        out.append(entry)
        children = [visit(child) for child in node.children]
        for child, following in zip(children, children[1:] + [index]):
            out[child][1] = following
        if children:
            entry[2], entry[3] = children[0], children[-1]
        return index

    visit(tree)
    return out


def build(order):
    """Returns a resource file in a byte order, and its header file."""
    writer = Writer(order)
    objects, roots, header, strings = [], [], [], []
    for number, tree in enumerate((dialog(), menu())):
        entries = flatten(tree)
        header.append(f"#define {tree.name:10} {number}  /* {'form/dialog' if number == 0 else 'menu tree'} */")
        roots.append(len(objects))
        for index, (node, following, head, tail) in enumerate(entries):
            if index and node.name:
                kind = {G_BUTTON: "BUTTON", G_STRING: "STRING", G_TITLE: "TITLE", G_ICON: "ICON",
                        G_IBOX: "IBOX", G_FTEXT: "FTEXT"}[node.kind]
                header.append(f"#define {node.name:10} {index}  /* {kind} in tree {tree.name} */")
            flags = node.flags | (LASTOB if index == len(entries) - 1 else 0)
            x, y, w, h = node.box
            objects.append(writer.pack(
                "3h3HL4H", following, head, tail, node.kind | node.extended << 8, flags, node.state,
                writer.spec(node), x, y, w, h))
    for number, (name, text) in enumerate(FREE_STRINGS):
        header.append(f"#define {name:10} {number}  /* {'Alert' if name == 'SURE' else 'Free'} string */")
        strings.append(writer.text(text))
    first = writer.add(b"".join(objects))
    frstr = writer.add(b"".join(writer.pack("L", s) for s in strings))
    trindex = writer.add(b"".join(writer.pack("L", first + r * 24) for r in roots))
    size = len(writer.data)
    writer.data[:36] = writer.pack(
        "18H", 0, first, 36, 36, 36, frstr, 36, 36, size, trindex,
        len(objects), len(roots), 1, 1, 0, len(strings), 0, size)
    return bytes(writer.data), "\n".join(header) + "\n"


if __name__ == "__main__":
    here = pathlib.Path(__file__).resolve().parent
    for stem, order in (("PREFS", ">"), ("prefs_pc", "<")):
        data, header = build(order)
        names = ("PREFS.RSC", "PREFS.H") if stem == "PREFS" else (f"{stem}.rsc", f"{stem}.h")
        (here / names[0]).write_bytes(data)
        (here / names[1]).write_text(header)
