#!/usr/bin/env python3
"""
Generates the mockups for the pushrod-extra-widgets roadmap (docs/mockups/xw-*.png).

Same rules as generate.py, whose drawing helpers this script reuses: flat fills, 1 px black
borders, Open Sans text, inverted colors when pressed or selected, a 50% dither when disabled,
a dotted outline when focused. No bevels, gradients, shadows, glass, or rounded corners.
Each image is a storyboard: numbered frames showing one interaction step each, with the event
emitted (if any) underneath.

Usage:  python3 docs/mockups/generate_extra_widgets.py
Needs:  Pillow  (pip install pillow)

Sample data must be fictional: no real names, e-mail addresses, places, or paths
(use placeholders such as "Jane Doe", "jane.doe@example.com", "Anytown", "/home/user").
"""
import math
import os

from generate import (C, storyboard, _picture, _icon, _choice, _tabs, _browser, _dial, _showcase, _fit,
                      PANEL, BLACK, WHITE, GRAY, MID, DARK, HERE, S)

XW = {}


def xw(key):
    """Registers a storyboard for extra-widgets issue `key` (written to xw-<key>-1.png)."""
    def deco(fn):
        XW[key] = fn
        return fn
    return deco


# ---- small helpers ---------------------------------------------------------
def popover(c, x, y, w, h, anchor_x=None):
    """A popover panel: one-pixel border, no shadow, a small notch toward its anchor."""
    c.rect(x, y, w, h, fill=WHITE)
    if anchor_x is not None:
        c.poly([(anchor_x - 7, y + 1), (anchor_x + 7, y + 1), (anchor_x, y - 7)], fill=WHITE)
        c.line(anchor_x - 7, y, anchor_x, y - 7); c.line(anchor_x, y - 7, anchor_x + 7, y)


def mini_calendar(c, x, y, sel=24, today=25, month="November 2026", rng=None, cell=26, marks=()):
    """A month grid for November 2026 (starts on Sunday)."""
    c.glyph(x, y, 18, "left"); c.ctext(x, y - 2, cell * 7, 22, month, BLACK, 13); c.glyph(x + cell * 7 - 18, y, 18, "right")
    for n, d in enumerate("SMTWTFS"):
        c.ctext(x + n * cell, y + 22, cell, 18, d, DARK, 11)
    day = 1
    for row in range(5):
        for col in range(7):
            if day > 30:
                break
            dx, dy = x + col * cell, y + 42 + row * 22
            inside = rng and rng[0] <= day <= rng[1]
            if day == sel or inside:
                c.rect(dx + 1, dy, cell - 2, 21, fill=BLACK, outline=None)
                c.ctext(dx, dy, cell, 21, str(day), WHITE, 12)
            else:
                c.ctext(dx, dy, cell, 21, str(day), BLACK, 12)
            if day == today and day != sel and not inside:
                c.rect(dx + 1, dy, cell - 2, 21, fill=None)
            if day in marks:
                c.rect(dx + cell // 2 - 1, dy + 18, 3, 2, fill=BLACK if day != sel else WHITE, outline=None)
            day += 1
    return 42 + 5 * 22


def swatch(c, x, y, s, color, selected=False):
    c.rect(x, y, s, s, fill=color)
    if selected:
        c.rect(x - 3, y - 3, s + 6, s + 6, fill=None, width=2)


def tool_icon(c, x, y, s, kind, inverted=False):
    """Simple pictograms for palette cells."""
    fg = WHITE if inverted else BLACK
    m = s // 4
    if kind == "arrow":
        c.poly([(x + m, y + m), (x + m, y + s - m), (x + s // 2, y + s // 2 + 2), (x + s - m, y + s - m - 2)], fill=fg)
    elif kind == "pencil":
        c.line(x + m, y + s - m, x + s - m, y + m, fg, 3)
    elif kind == "rect":
        c.rect(x + m, y + m + 2, s - 2 * m, s - 2 * m - 4, outline=fg)
    elif kind == "oval":
        c.ellipse(x + m, y + m + 2, s - 2 * m, s - 2 * m - 4, outline=fg)
    elif kind == "text":
        c.ctext(x, y, s, s, "A", fg, 15)
    elif kind == "fill":
        c.rect(x + m, y + m + 3, s - 2 * m, s - 2 * m - 6, fill=fg, outline=None)
    elif kind == "line":
        c.line(x + m, y + s // 2, x + s - m, y + s // 2, fg, 2)
    elif kind == "button":
        c.rect(x + m - 2, y + m + 3, s - 2 * m + 4, s - 2 * m - 6, outline=fg); c.line(x + m + 2, y + s // 2, x + s - m - 2, y + s // 2, fg)
    elif kind == "check":
        c.rect(x + m, y + m + 1, s // 3, s // 3, outline=fg); c.line(x + m + s // 3 + 3, y + m + 6, x + s - m, y + m + 6, fg)
    elif kind == "field":
        c.rect(x + m - 2, y + s // 2 - 5, s - 2 * m + 4, 10, outline=fg); c.line(x + m + 1, y + s // 2 - 3, x + m + 1, y + s // 2 + 3, fg)
    elif kind == "list":
        c.rect(x + m - 2, y + m, s - 2 * m + 4, s - 2 * m, outline=fg)
        for n in range(3):
            c.line(x + m + 1, y + m + 4 + n * 5, x + s - m - 2, y + m + 4 + n * 5, fg)
    elif kind == "label":
        c.ctext(x, y, s, s, "Ab", fg, 12)


def checkmark(c, x, y, color=BLACK):
    """A check mark drawn as two strokes (Open Sans has no check-mark glyph)."""
    c.line(x, y + 6, x + 4, y + 10, color, 2); c.line(x + 4, y + 10, x + 11, y + 1, color, 2)


def arrow(c, cx, cy, angle, color=BLACK, double=False, both=False, size=11):
    """An arrow character drawn with lines (Open Sans has no arrow glyphs)."""
    a = math.radians(angle); dx, dy = math.cos(a), -math.sin(a)
    x1, y1, x2, y2 = cx - dx * size, cy - dy * size, cx + dx * size, cy + dy * size
    if double:
        px, py = -dy * 2, dx * 2
        c.line(x1 + px, y1 + py, x2 - dx * 3 + px, y2 - dy * 3 + py, color); c.line(x1 - px, y1 - py, x2 - dx * 3 - px, y2 - dy * 3 - py, color)
    else:
        c.line(x1, y1, x2, y2, color, 2)
    for ex, ey, sgn in ([(x2, y2, 1)] + ([(x1, y1, -1)] if both else [])):
        for t in (150, -150):
            b = math.radians(angle + t) if sgn == 1 else math.radians(angle + 180 + t)
            c.line(ex, ey, ex + math.cos(b) * 6, ey - math.sin(b) * 6, color, 2)


def tree_rows(c, x, y, w, rows, sel=None, row_h=20, check=None):
    """rows: (depth, label, state) state in {'open','closed','leaf'}."""
    c.rect(x, y, w, row_h * len(rows) + 2, fill=WHITE)
    for n, (depth, label, state) in enumerate(rows):
        ry = y + 1 + n * row_h
        hot = n == sel
        if hot:
            c.rect(x + 1, ry, w - 2, row_h, fill=BLACK, outline=None)
        col = WHITE if hot else BLACK
        tx = x + 6 + depth * 16
        if state == "closed":
            c.tri(tx, ry + 6, 8, "right", col)
        elif state == "open":
            c.tri(tx, ry + 7, 8, "down", col)
        c.text(tx + 14, ry, label, col, 13)


def window(c, x, y, w, h, title):
    c.rect(x, y, w, h, fill=PANEL); c.rect(x, y, w, 24, fill=WHITE); c.ctext(x, y, w, 24, title, BLACK, 13)
    return x, y + 24


# ============================================================================
# Epic 1: Crate and foundations
# ============================================================================
@xw("1.1")
def crate():
    c = C(470, 170)
    boxes = [("pushrod (core)", 160, 130), ("pushrod-widgets", 20, 70), ("pushrod-extra-widgets", 250, 70), ("your application", 135, 12)]
    for t, x, y in boxes:
        w = int(c.tw(t, 13)) + 24
        c.rect(x, y, w, 30, fill=WHITE if "extra" not in t else BLACK)
        c.ctext(x, y, w, 30, t, BLACK if "extra" not in t else WHITE, 13)
    c.line(90, 100, 200, 130); c.line(330, 100, 240, 130); c.line(170, 85, 250, 85)
    c.line(200, 42, 90, 70); c.line(220, 42, 320, 70)
    c.text(176, 70, "uses", DARK, 11)
    r = C(330, 170)
    r.text(12, 10, "WidgetRegistry", BLACK, 13)
    rows = ["pushrod.button", "pushrod.list_view", "extra.tree_view", "extra.property_grid", "extra.drawer"]
    r.listbox(12, 34, 300, rows, selected={2}, scroll=False)
    return [("Crate layout: depends only on public APIs", c, None),
            ("register() adds types under the extra. prefix", r, "forms and Chassis load them by type name")]


@xw("1.2")
def gallery():
    pages = [("h", "STANDARD WIDGETS"), ("i", "Button"), ("i", "Slider"), ("h", "EXTRA WIDGETS"), ("i", "Calendar"), ("i", "Color Picker"), ("i", "Date Picker"), ("i", "Dial"), ("i", "Tree View")]
    c = _showcase(640, 300, "Date Picker", pages=pages, log=["12:04:31  PopoverOpened { id: 31 }", "12:04:33  ValueChanged { id: 30, date: 2026-11-30 }"])
    c.text(186, 62, "A date field with a drop-down month calendar.", DARK, 12)
    c.text(196, 100, "Due:", BLACK, 13); c.field(236, 98, 110, "11/30/2026"); c.glyph(346, 98, 22, "down")
    c.text(196, 140, "Range:", BLACK, 13); c.field(250, 138, 110, "11/01/2026", disabled=True); c.glyph(360, 138, 22, "down", disabled=True)
    return [("Extra widgets are a group in the Pushrod Showcase, with the same event log, properties, and source", c, "the completeness test covers extra. types")]


@xw("1.3")
def popover_sb():
    a = C(250, 170); a.text(12, 16, "Due:", BLACK, 13); a.field(54, 14, 110, "11/24/2026"); a.glyph(164, 14, 22, "down")
    b = C(250, 170); b.text(12, 16, "Due:", BLACK, 13); b.field(54, 14, 110, "11/24/2026"); b.glyph(164, 14, 22, "down", pressed=True)
    popover(b, 40, 46, 196, 112, anchor_x=175); b.text(52, 56, "Any content:", DARK, 12)
    b.checkbox(52, 78, "Remind me", "on"); b.button(52, 112, 80, 24, "Done")
    d = C(250, 170); d.text(12, 16, "Due:", BLACK, 13); d.field(54, 14, 110, "11/24/2026"); d.glyph(164, 14, 22, "down")
    popover(d, 40, 46, 196, 112, anchor_x=175); d.text(52, 56, "Any content:", DARK, 12)
    d.checkbox(52, 78, "Remind me", "on"); d.button(52, 112, 80, 24, "Done"); d.pointer(20, 140)
    e = C(250, 170); e.text(12, 16, "Due:", BLACK, 13); e.field(54, 14, 110, "11/24/2026", focused=True); e.glyph(164, 14, 22, "down")
    f = C(250, 170); f.text(12, 132, "Near the bottom:", DARK, 12); f.field(120, 130, 90, "Medium"); f.glyph(210, 130, 22, "down", pressed=True)
    popover(f, 70, 20, 170, 96); f.poly([(214, 115), (228, 115), (221, 123)], fill=WHITE); f.text(82, 30, "Flipped above", DARK, 12)
    return [("1. Anchor control", a, None), ("2. Opened: notch points at the anchor", b, "PopoverOpened"),
            ("3. Click outside", d, "PopoverClosed(outside)"), ("4. Closed: focus back on the anchor", e, None),
            ("Placement flips to stay inside the window", f, None)]


# ============================================================================
# Epic 2: Buttons and value controls
# ============================================================================
def _menu_btn(c, x, y, label, pressed=False):
    w = int(c.tw(label)) + 40
    c.rect(x, y, w, 26, fill=BLACK if pressed else WHITE); c.text(x + 10, y + 2, label, WHITE if pressed else BLACK)
    c.tri(x + w - 18, y + 10, 8, "down", WHITE if pressed else BLACK)
    return w


def _split_btn(c, x, y, label, main=False, arrow=False):
    w = int(c.tw(label)) + 20
    c.rect(x, y, w, 26, fill=BLACK if main else WHITE); c.ctext(x, y, w, 26, label, WHITE if main else BLACK)
    c.rect(x + w - 1, y, 24, 26, fill=BLACK if arrow else WHITE); c.tri(x + w + 7, y + 10, 8, "down", WHITE if arrow else BLACK)
    return w + 23


@xw("2.1")
def menu_button():
    a = C(220, 150); _menu_btn(a, 14, 14, "Sort by")
    b = C(220, 150); _menu_btn(b, 14, 14, "Sort by", pressed=True)
    b.menu(14, 40, 150, [("Name", "", ""), ("Date", "", ""), ("Size", "", ""), ("", "", "sep"), ("Descending", "", "")], hover=1)
    c = C(230, 150); _split_btn(c, 14, 14, "Save", main=True); c.pointer(40, 26)
    d = C(230, 150); _split_btn(d, 14, 14, "Save", arrow=True)
    d.menu(14, 40, 220, [("Save", "Ctrl+S", ""), ("Save As…", "Ctrl+Shift+S", ""), ("Save a Copy…", "", "")], hover=1)
    return [("1. Menu button", a, None), ("2. Clicked: menu opens", b, "MenuOpened; item runs its action"),
            ("3. Split button: main part", c, "Clicked (default action)"), ("4. Arrow part opens the variants", d, "MenuOpened")]


def _segments(c, x, y, labels, sel, w=None, disabled=()):
    cx = x
    for n, t in enumerate(labels):
        sw = w or int(c.tw(t)) + 24
        on = n in sel
        c.rect(cx, y, sw, 26, fill=BLACK if on else WHITE); c.ctext(cx, y, sw, 26, t, WHITE if on else BLACK, 13)
        if n in disabled:
            c.dither(cx, y, sw, 26, PANEL)
        cx += sw - 1
    return cx - x


@xw("2.2")
def segmented():
    a = C(250, 60); _segments(a, 14, 16, ["Day", "Week", "Month"], {1}, 70)
    b = C(250, 60); _segments(b, 14, 16, ["Day", "Week", "Month"], {2}, 70); b.pointer(190, 30)
    d = C(210, 60); _segments(d, 14, 16, ["B", "I", "U", "S"], {0, 2}, 40)
    e = C(210, 60); _segments(e, 14, 16, ["B", "I", "U", "S"], {0, 1, 2}, 40); e.pointer(76, 30)
    f = C(250, 60); _segments(f, 14, 16, ["Day", "Week", "Month"], {0}, 70, disabled={2})
    return [("1. One mode: Week", a, None), ("2. Month clicked", b, "SelectionChanged(2)"),
            ("3. Many mode: B and U on", d, None), ("4. I toggled on", e, "Toggled(1, on)"), ("Segment disabled", f, None)]


def _stepper(c, x, y, up=False, down=False, up_dis=False, down_dis=False):
    c.glyph(x, y, 14, "up", up, up_dis); c.glyph(x, y + 13, 14, "down", down, down_dis)


@xw("2.3")
def stepper():
    out = []
    for lab, v, kw, note in [("1. Idle", 4, {}, None), ("2. Up held: repeats", 7, dict(up=True), "ValueChanged (repeating)"),
                             ("3. At max 10", 10, dict(up_dis=True), "up arrow disabled"), ("Buddy: page number", None, {}, None)]:
        c = C(190, 56)
        if v is None:
            c.text(12, 16, "Page", BLACK, 13); c.rect(54, 13, 40, 26, fill=WHITE); c.ctext(54, 13, 40, 26, "3", BLACK, 13)
            c.text(100, 16, "of 12", BLACK, 13); _stepper(c, 140, 13)
        else:
            c.text(12, 16, "Level:", BLACK, 13); c.rect(64, 13, 40, 26, fill=WHITE); c.ctext(64, 13, 40, 26, str(v), BLACK, 13)
            _stepper(c, 108, 13, **kw)
        out.append((lab, c, note))
    return out


@xw("2.4")
def dial_sb():
    out = []
    for lab, f, kw, ptr, note in [("1. Idle", 0.3, {}, None, None), ("2. Dragging up", 0.65, {}, (120, 30), "ValueChanged (continuous)"),
                                  ("3. Released", 0.65, {}, None, "EditingFinished"),
                                  ("Focused (arrows step)", 0.65, dict(focused=True), None, None), ("Disabled", 0.3, dict(disabled=True), None, None)]:
        c = C(150, 130); _dial(c, 75, 58, 34, f, value=f"Volume {int(f * 100)}", **kw)
        if ptr:
            c.pointer(*ptr)
        out.append((lab, c, note))
    return out


def _level(c, x, y, w, frac, warn=0.7, crit=0.9, seg=0, text=None):
    c.rect(x, y, w, 18, fill=WHITE)
    if seg:
        sw = (w - 4) / seg
        for n in range(seg):
            sx = x + 2 + n * sw
            on = (n + 1) / seg <= frac + 1e-6
            c.rect(int(sx) + 1, y + 2, int(sw) - 2, 14, fill=BLACK if on else WHITE, outline=MID if not on else None)
            if on and (n + 1) / seg > warn:
                c.dither(int(sx) + 1, y + 2, int(sw) - 2, 14, WHITE)
        return
    fw = int((w - 4) * frac)
    c.rect(x + 2, y + 2, fw, 14, fill=BLACK, outline=None)
    wx = x + 2 + int((w - 4) * warn)
    if fw > wx - x - 2:
        for hx in range(wx, x + 2 + fw, 4):
            c.line(hx, y + 2, hx, y + 15, WHITE)
    cx = x + 2 + int((w - 4) * crit)
    if fw > cx - x - 2:
        c.dither(cx, y + 2, x + 2 + fw - cx, 14, WHITE)
    for t in (warn, crit):
        tx = x + 2 + int((w - 4) * t); c.line(tx, y + 18, tx, y + 23, DARK)
    if text:
        c.text(x, y + 24, text, DARK, 11)


@xw("2.5")
def level():
    out = []
    for lab, kw in [("Normal: 45%", dict(frac=0.45, text="45 GB of 100 GB")), ("Past warning: hatched", dict(frac=0.8, text="80 GB of 100 GB")),
                    ("Past critical: dithered", dict(frac=0.96, text="96 GB of 100 GB")), ("Discrete: 4 of 5", dict(frac=0.8, seg=5))]:
        c = C(230, 64); _level(c, 14, 12, 200, **kw); out.append((lab, c, None))
    c = C(230, 64); _level(c, 14, 12, 200, 0.6, seg=5); c.pointer(150, 20); out.append(("Editable: click sets 3 of 5", c, "ValueChanged"))
    return out


TOOLS = ["arrow", "pencil", "line", "rect", "oval", "fill", "text", "label"]
WIDGETS = ["label", "button", "check", "field", "list", "rect", "text", "line"]


def _palette(c, x, y, kinds, cols, sel=None, s=30, header=None):
    if header:
        c.rect(x, y, cols * s + 1, 20, fill=GRAY); c.text(x + 6, y, header, BLACK, 12); y += 20
    for n, k in enumerate(kinds):
        cx, cy = x + (n % cols) * s, y + (n // cols) * s
        on = n == sel
        c.rect(cx, cy, s + 1, s + 1, fill=BLACK if on else WHITE)
        tool_icon(c, cx, cy, s, k, on)
    return y + ((len(kinds) + cols - 1) // cols) * s


@xw("2.6")
def tool_palette():
    a = C(130, 150); _palette(a, 18, 14, TOOLS, 2, sel=0)
    b = C(130, 150); _palette(b, 18, 14, TOOLS, 2, sel=3); b.pointer(70, 64)
    d = C(170, 150); _palette(d, 18, 14, TOOLS, 2, sel=1); d.tooltip(60, 50, "Pencil")
    e = C(220, 150); _palette(e, 12, 12, TOOLS, 4, sel=None, header="Shapes")
    f = C(330, 150)
    f.rect(12, 12, 140, 20, fill=GRAY); f.text(18, 12, "Basic", BLACK, 12)
    for n, (k, t) in enumerate([("label", "Label"), ("button", "Button"), ("check", "Check Box"), ("field", "Text Field")]):
        ry = 32 + n * 26; f.rect(12, ry, 140, 27, fill=BLACK if n == 1 else WHITE)
        tool_icon(f, 14, ry, 26, k, n == 1); f.text(44, ry + 3, t, WHITE if n == 1 else BLACK, 13)
    f.dotted(190, 70, 110, 40); f.text(200, 80, "Button1", MID, 12); f.pointer(220, 92)
    return [("1. Select mode: arrow tool", a, None), ("2. Rectangle clicked", b, "SelectionChanged(3)"), ("3. Name as a tooltip", d, None),
            ("Reflows wider, with a group header", e, None), ("List layout, Drag mode (Chassis widget palette)", f, "DragStarted: outline preview")]


@xw("2.7")
def ruler():
    c = C(460, 150)
    c.rect(40, 12, 400, 22, fill=WHITE)
    for n in range(0, 41):
        tx = 40 + n * 10
        h = 10 if n % 10 == 0 else (6 if n % 5 == 0 else 3)
        c.line(tx, 34 - h, tx, 33, BLACK)
        if n % 10 == 0 and n < 40:
            c.text(tx + 3, 12, str(n // 10), DARK, 11)
    c.rect(12, 34, 28, 104, fill=WHITE)
    for n in range(0, 11):
        ty = 34 + n * 10
        c.line(40 - (10 if n % 10 == 0 else (6 if n % 5 == 0 else 3)), ty, 39, ty)
    c.rect(40, 34, 400, 104, fill=WHITE)
    c.line(230, 12, 230, 34, BLACK); c.pointer(230, 80)
    c.tri(96, 26, 8, "down"); c.tri(380, 26, 8, "down")
    d = C(460, 70); d.rect(40, 12, 400, 22, fill=WHITE)
    for n in range(0, 41):
        tx = 40 + n * 10
        d.line(tx, 33 - (10 if n % 10 == 0 else 3), tx, 33)
    d.tri(150, 26, 8, "down"); d.line(150, 34, 150, 60, MID); d.pointer(152, 30)
    return [("Ruler: units, pointer-tracking line, two markers", c, None), ("Dragging the left marker", d, "MarkerMoved(0, 1.1 in)")]


@xw("2.8")
def shortcut_field():
    out = []
    for lab, text, kw, note in [("1. Idle", "Ctrl+S", {}, None), ("2. Clicked: recording", "Press keys…", dict(focused=True), None),
                                ("3. Ctrl+Shift held", "Ctrl+Shift+…", dict(focused=True), None), ("4. S pressed", "Ctrl+Shift+S", {}, "ShortcutChanged"),
                                ("Conflict", "Ctrl+O", dict(focused=True), "rejected")]:
        c = C(240, 70); c.text(12, 14, "Save:", BLACK, 13); c.field(60, 12, 160, text, focused=kw.get("focused", False))
        if text == "Press keys…":
            c.field(60, 12, 160, "", placeholder="Press keys…", focused=True)
        if lab == "Conflict":
            c.text(60, 40, "Used by Open", DARK, 12)
        out.append((lab, c, note))
    return out


# ============================================================================
# Epic 3: Pickers and special fields
# ============================================================================
@xw("3.1")
def calendar():
    a = C(220, 190); mini_calendar(a, 14, 12, sel=24, marks=(3, 18))
    b = C(220, 190); mini_calendar(b, 14, 12, sel=12, marks=(3, 18)); b.pointer(120, 104)
    d = C(220, 190); mini_calendar(d, 14, 12, sel=None, rng=(9, 13))
    e = C(220, 190); mini_calendar(e, 14, 12, sel=24, month="December 2026", today=0); e.text(14, 170, "Page Down: next month", DARK, 11)
    return [("1. Today outlined, 24 selected, dots mark days", a, None), ("2. Click the 12th", b, "SelectionChanged"),
            ("Range mode: 9 to 13", d, "SelectionChanged(range)"), ("Next month", e, "MonthChanged")]


@xw("3.2")
def date_picker():
    a = C(270, 230); a.text(12, 14, "Due:", BLACK, 13); a.field(52, 12, 120, "11/24/2026"); a.glyph(172, 12, 22, "down")
    b = C(270, 230); b.text(12, 14, "Due:", BLACK, 13); b.field(52, 12, 120, "11/24/2026"); b.glyph(172, 12, 22, "down", pressed=True)
    popover(b, 40, 44, 212, 172, anchor_x=183); mini_calendar(b, 52, 52, sel=24, cell=27)
    d = C(270, 230); d.text(12, 14, "Due:", BLACK, 13); d.field(52, 12, 120, "11/30/2026"); d.glyph(172, 12, 22, "down")
    e = C(270, 230); e.text(12, 14, "Due:", BLACK, 13); e.field(52, 12, 120, "11/30/2026", sel=(3, 5), focused=True); e.glyph(172, 12, 22, "down")
    e.text(52, 42, "Up/Down steps the day", DARK, 11)
    return [("1. Idle", a, None), ("2. Button: calendar in a popover", b, "PopoverOpened"), ("3. 30 chosen: popover closes", d, "ValueChanged"),
            ("Typing: the part under the caret steps", e, None)]


@xw("3.3")
def time_field():
    a = C(220, 60); a.text(12, 16, "Start:", BLACK, 13); a.field(64, 14, 100, "09:30 AM"); _stepper(a, 166, 13)
    b = C(220, 60); b.text(12, 16, "Start:", BLACK, 13); b.field(64, 14, 100, "09:30 AM", sel=(3, 5), focused=True); _stepper(b, 166, 13)
    d = C(220, 60); d.text(12, 16, "Start:", BLACK, 13); d.field(64, 14, 100, "09:45 AM", sel=(3, 5), focused=True); _stepper(d, 166, 13, up=True)
    e = C(340, 60); e.text(12, 16, "When:", BLACK, 13); e.field(64, 14, 100, "11/24/2026"); e.glyph(164, 14, 22, "down")
    e.field(196, 14, 80, "09:45 AM"); _stepper(e, 278, 13)
    return [("1. Idle", a, None), ("2. Minutes clicked: part selected", b, None), ("3. Up arrow: +15 (step)", d, "ValueChanged"),
            ("Date-time field: one value", e, None)]


COLORS = [(0, 0, 0), (90, 90, 90), (150, 150, 150), (255, 255, 255), (170, 40, 40), (200, 120, 40), (210, 190, 60), (70, 120, 70),
          (60, 140, 160), (50, 80, 160), (110, 70, 150), (160, 70, 120)]


@xw("3.4")
def color_picker():
    a = C(150, 60); a.text(12, 16, "Fill:", BLACK, 13); a.rect(54, 12, 46, 28, fill=WHITE); a.rect(58, 16, 38, 20, fill=COLORS[7], outline=None)
    b = C(330, 290); b.text(12, 16, "Fill:", BLACK, 13); b.rect(54, 12, 46, 28, fill=BLACK); b.rect(58, 16, 38, 20, fill=COLORS[7], outline=None)
    popover(b, 20, 50, 296, 228, anchor_x=77)
    for n, col in enumerate(COLORS):
        swatch(b, 34 + (n % 6) * 30, 62 + (n // 6) * 30, 22, col, selected=(n == 9))
    b.text(220, 62, "Recent", DARK, 11); swatch(b, 220, 80, 18, COLORS[4]); swatch(b, 244, 80, 18, COLORS[9])
    for n, (ch, v) in enumerate([("R", 50), ("G", 80), ("B", 160)]):
        b.text(34, 130 + n * 30, ch, BLACK, 13); b.slider(54, 130 + n * 30, 150, v / 255); b.field(240, 128 + n * 30, 50, str(v))
    b.text(34, 222, "Hex", BLACK, 13); b.field(70, 220, 90, "#3250A0"); b.rect(180, 220, 50, 24, fill=COLORS[7]); b.rect(229, 220, 50, 24, fill=COLORS[9])
    b.text(180, 248, "before", DARK, 11); b.text(229, 248, "after", DARK, 11)
    d = C(150, 60); d.text(12, 16, "Fill:", BLACK, 13); d.rect(54, 12, 46, 28, fill=WHITE); d.rect(58, 16, 38, 20, fill=COLORS[9], outline=None)
    return [("1. Color well", a, None), ("2. Clicked: picker in a popover, blue chosen", b, "ColorChanged (live)"), ("3. Closed", d, None)]


@xw("3.5")
def font_chooser():
    a = C(220, 60); a.text(12, 16, "Font:", BLACK, 13); a.rect(56, 12, 150, 28, fill=WHITE); a.text(64, 15, "Sans 11", BLACK, 13)
    b = C(470, 290); b.text(12, 16, "Font:", BLACK, 13); b.rect(56, 12, 150, 28, fill=BLACK); b.text(64, 15, "Sans 11", WHITE, 13)
    popover(b, 20, 50, 436, 228, anchor_x=130)
    b.field(34, 62, 200, "", placeholder="Filter families")
    b.listbox(34, 92, 200, ["Mono", "Sans", "Serif", "Slab"], selected={2}, scroll=True)
    b.text(250, 62, "Style", DARK, 11); b.listbox(250, 78, 110, ["Regular", "Italic", "Bold"], selected={0}, scroll=False)
    b.text(372, 62, "Size", DARK, 11); b.field(372, 78, 70, "14"); b.listbox(372, 104, 70, ["10", "11", "12", "14"], selected={3}, scroll=False)
    b.rect(34, 190, 408, 72, fill=WHITE); b.text(44, 206, "The quick brown fox", BLACK, 20)
    d = C(220, 60); d.text(12, 16, "Font:", BLACK, 13); d.rect(56, 12, 150, 28, fill=WHITE); d.text(64, 15, "Serif 14", BLACK, 13)
    return [("1. Font button", a, None), ("2. Chooser: family, style, size, preview", b, "FontChanged"), ("3. Serif 14 chosen", d, None)]


@xw("3.6")
def path_field():
    a = C(330, 60); a.text(12, 16, "Folder:", BLACK, 13); a.field(70, 14, 210, "/home/user/projects"); a.button(282, 14, 30, 22, "…")
    b = C(330, 60); b.text(12, 16, "Folder:", BLACK, 13); b.field(70, 14, 210, "/home/user/projects"); b.button(282, 14, 30, 22, "…", pressed=True)
    b.text(70, 40, "opens the file chooser here", DARK, 11)
    d = C(330, 60); d.text(12, 16, "Folder:", BLACK, 13); d.field(70, 14, 210, "/home/user/notes"); d.button(282, 14, 30, 22, "…")
    d.dotted(68, 12, 214, 26); d.pointer(200, 30)
    e = C(330, 60); e.text(12, 16, "Folder:", BLACK, 13); e.field(70, 14, 210, "/home/user/nope"); e.button(282, 14, 30, 22, "…")
    e.text(70, 40, "Folder not found", DARK, 11)
    return [("1. Idle", a, None), ("2. Browse", b, "PathChanged when chosen"), ("3. Folder dropped on the field", d, "PathChanged"),
            ("Missing path (must_exist)", e, None)]


@xw("3.7")
def image_well():
    a = C(150, 150); a.rect(20, 12, 110, 110, fill=WHITE); a.ctext(20, 12, 110, 110, "No image", MID, 12)
    b = C(150, 150); b.rect(20, 12, 110, 110, fill=WHITE); b.dotted(16, 8, 118, 118); b.pointer(80, 70)
    d = C(150, 150); d.rect(20, 12, 110, 110, fill=WHITE); _picture(d, 22, 14, 106, 106)
    e = C(150, 150); e.rect(20, 12, 110, 110, fill=WHITE); _picture(e, 22, 14, 106, 106); e.rect(36, 28, 70, 70, fill=None, width=2)
    return [("1. Empty", a, None), ("2. Image file dragged over", b, None), ("3. Dropped", d, "ImageChanged"), ("Optional square crop", e, None)]


@xw("3.8")
def new_password():
    out = []
    for lab, p1, p2, frac, msg, ok in [("1. Too short", "••••", "", 0.2, "At least 10 characters", False),
                                        ("2. Strong, not confirmed", "••••••••••••", "••••", 0.85, "Passwords don't match", False),
                                        ("3. Matches: OK enabled", "••••••••••••", "••••••••••••", 0.85, "", True)]:
        c = C(360, 150)
        c.text(12, 14, "Password:", BLACK, 13); c.field(100, 12, 180, p1); c.checkbox(286, 12, "Show")
        c.text(12, 46, "Confirm:", BLACK, 13); c.field(100, 44, 180, p2)
        _level(c, 100, 76, 180, frac, warn=0.99, crit=1.0); c.text(100, 98, msg, DARK, 11)
        c.button(230, 118, 80, 24, "OK", default=ok, disabled=not ok)
        out.append((lab, c, "PasswordChanged(acceptable)" if ok else None))
    return out


@xw("3.9")
def character_picker():
    c = C(480, 250)
    _choice(c, 12, 12, 150, "Arrows"); c.field(172, 12, 170, "", placeholder="Search names")
    chars = [(180, 0, 0), (90, 0, 0), (0, 0, 0), (270, 0, 0), (0, 0, 1), (90, 0, 1), (135, 0, 0), (45, 0, 0),
             (315, 0, 0), (225, 0, 0), (180, 1, 0), (90, 1, 0), (0, 1, 0), (270, 1, 0), (0, 1, 1), (90, 1, 1)]
    for n, (ang, dbl, both) in enumerate(chars):
        x, y = 12 + (n % 8) * 34, 48 + (n // 8) * 34
        on = n == 2
        c.rect(x, y, 35, 35, fill=BLACK if on else WHITE); arrow(c, x + 17, y + 17, ang, WHITE if on else BLACK, bool(dbl), bool(both), 9)
    c.rect(300, 48, 166, 140, fill=WHITE); arrow(c, 383, 86, 0, BLACK, size=26)
    c.ctext(300, 124, 166, 20, "RIGHTWARDS ARROW", DARK, 11); c.ctext(300, 146, 166, 20, "U+2192", DARK, 11)
    c.text(12, 130, "Recent:", DARK, 11)
    for n, ch in enumerate("—…•"):
        c.rect(70 + n * 30, 124, 28, 28, fill=WHITE); c.ctext(70 + n * 30, 124, 28, 28, ch, BLACK, 14)
    c.button(386, 210, 80, 26, "Insert", default=True)
    return [("Block, search, grid, detail, recent; double-click or Insert", c, "CharacterChosen(U+2192)")]


# ============================================================================
# Epic 4: Data views
# ============================================================================
TREE_OPEN = [(0, "Documents", "open"), (1, "Letters", "closed"), (1, "Reports", "open"), (2, "q3.txt", "leaf"), (2, "q4.txt", "leaf"), (0, "Pictures", "closed")]


@xw("4.1")
def tree_view():
    a = C(220, 150); tree_rows(a, 12, 12, 196, [(0, "Documents", "closed"), (0, "Pictures", "closed")])
    b = C(220, 150); tree_rows(b, 12, 12, 196, [(0, "Documents", "open"), (1, "Letters", "closed"), (1, "Reports", "closed"), (0, "Pictures", "closed")]); b.pointer(22, 22)
    d = C(220, 150); tree_rows(d, 12, 12, 196, TREE_OPEN, sel=3)
    e = C(220, 150); tree_rows(e, 12, 12, 196, TREE_OPEN, sel=4); e.line(32, 34, 200, 34, BLACK, 2); e.pointer(120, 30)
    return [("1. Collapsed", a, None), ("2. Triangle clicked", b, "Expanded(Documents)"), ("3. Expanded, q3.txt selected", d, "SelectionChanged"),
            ("Drag to reparent: insertion line", e, None)]


@xw("4.2")
def column_browser():
    out = []
    for lab, path, note in [("1. Root column", [], None), ("2. 'Users' selected: next column appears", ["Users"], "SelectionChanged"),
                            ("3. 'user' selected", ["Users", "user"], "SelectionChanged")]:
        c = C(450, 130); _browser(c, 14, 14, path); out.append((lab, c, note))
    c = C(450, 150); _browser(c, 14, 14, ["Users", "user", "Projects", "pushrod", "Cargo.toml"], offset=2)
    c.scrollbar(14, 122, 422, False, 1.0, 0.6)
    out.append(("Deep path: scrolled to the newest column; leaf activated", c, "Activated"))
    return out


def _grid(c, x, y, cols, rows, sel=(), names=None):
    names = names or ["Report", "Notes", "Budget", "Photo", "Draft", "Plan", "Ideas", "Todo"]
    n = 0
    for r in range(rows):
        for col in range(cols):
            if n >= len(names):
                return
            _icon(c, x + col * 80, y + r * 66, names[n], n in sel); n += 1


@xw("4.3")
def icon_grid():
    a = C(350, 160); a.rect(10, 8, 330, 144, fill=WHITE); _grid(a, 14, 14, 4, 2)
    b = C(350, 160); b.rect(10, 8, 330, 144, fill=WHITE); _grid(b, 14, 14, 4, 2, sel={1, 2, 5, 6}); b.dotted(100, 16, 160, 120); b.pointer(258, 134)
    d = C(350, 160); d.rect(10, 8, 330, 144, fill=WHITE); _grid(d, 14, 14, 4, 2, sel={6})
    d.field(88 + 80 - 4, 118, 64, "Ideas 2", caret=7)
    return [("1. Grid", a, None), ("2. Rubber band selects four", b, "SelectionChanged"), ("3. Rename in place", d, "Renamed")]


def _grid_table(c, x, y, rows, edit=None, sel_row=None, bad=None):
    cols = [("Item", 140), ("Qty", 60), ("Price", 80), ("Paid", 50)]
    c.rect(x, y, 330, 22, fill=WHITE); cx = x
    for t, w in cols:
        c.text(cx + 6, y + 2, t, BLACK, 12); c.line(cx + w, y, cx + w, y + 22 + 22 * (len(rows) + 1)); cx += w
    c.rect(x, y + 22, 330, 22 * (len(rows) + 1), fill=WHITE)
    for r, row in enumerate(rows):
        ry = y + 22 + r * 22; cx = x
        for ci, (val, (t, w)) in enumerate(zip(row, cols)):
            if (r, ci) == edit:
                c.field(cx + 1, ry + 1, w - 2, val, caret=len(val), h=20)
            elif ci == 3:
                c.checkbox(cx + 16, ry, "", "on" if val else "off")
            else:
                c.text(cx + 6, ry + 2, val, BLACK, 12)
            if (r, ci) == bad:
                c.rect(cx + 1, ry + 1, w - 2, 20, fill=None, width=2)
            cx += w
        c.line(x, ry + 22, x + 330, ry + 22, GRAY)
    c.text(x + 6, y + 24 + 22 * len(rows), "+ new row", MID, 12)


ROWS = [("Paper", "4", "12.00", True), ("Pens", "10", "8.50", False), ("Stapler", "1", "15.25", True)]


@xw("4.4")
def data_grid():
    a = C(360, 130); _grid_table(a, 14, 12, ROWS)
    b = C(360, 130); _grid_table(b, 14, 12, ROWS, edit=(1, 1))
    d = C(360, 130); _grid_table(d, 14, 12, [ROWS[0], ("Pens", "12", "8.50", False), ROWS[2]]); d.rect(214, 56, 80, 22, fill=None, width=2)
    e = C(360, 150); _grid_table(e, 14, 12, [ROWS[0], ("Pens", "-3", "8.50", False), ROWS[2]], bad=(1, 1)); e.text(14, 126, "Qty must be positive", DARK, 11)
    return [("1. Grid", a, None), ("2. F2 on Qty: editing", b, None), ("3. Return: committed, moves right with Tab", d, "CellEdited"),
            ("Validation rejects -3", e, None)]


def _prop_grid(c, x, y, w, rows, sel=None, div=110):
    h = 20 * len(rows) + 2
    c.rect(x, y, w, h, fill=WHITE)
    for n, (kind, name, val) in enumerate(rows):
        ry = y + 1 + n * 20
        if kind == "cat":
            c.rect(x + 1, ry, w - 2, 20, fill=GRAY, outline=None); c.tri(x + 6, ry + 7, 8, "down"); c.text(x + 20, ry + 1, name, BLACK, 12)
            continue
        if n == sel:
            c.rect(x + 1, ry, div - 1, 20, fill=BLACK, outline=None)
        c.text(x + 18, ry + 1, name, WHITE if n == sel else BLACK, 12)
        c.line(x + div, ry, x + div, ry + 20, GRAY)
        if kind == "bool":
            c.checkbox(x + div + 6, ry - 1, "", "on" if val else "off")
        elif kind == "choice":
            c.text(x + div + 6, ry + 1, val, BLACK, 12); c.tri(x + w - 16, ry + 7, 8, "down")
        elif kind == "color":
            c.rect(x + div + 6, ry + 4, 14, 12, fill=val); c.text(x + div + 26, ry + 1, "#3250A0", BLACK, 12)
        elif kind == "edit":
            c.field(x + div + 2, ry + 1, w - div - 4, val, caret=len(val), h=18)
        else:
            c.text(x + div + 6, ry + 1, val, BLACK, 12, ) if not str(name).startswith("*") else None
        if kind == "bold":
            c.text(x + div + 6, ry + 1, val, BLACK, 12); c.text(x + div + 6.5, ry + 1, val, BLACK, 12)
        c.line(x, ry + 20, x + w, ry + 20, (225, 225, 225))


PROPS = [("cat", "Identity", ""), ("text", "Name", "SaveButton"), ("cat", "Appearance", ""), ("bold", "Text", "Save"),
         ("color", "Background", (50, 80, 160)), ("choice", "Align", "Center"), ("cat", "Behavior", ""), ("bool", "Default", True), ("bool", "Disabled", False)]


@xw("4.5")
def property_grid():
    a = C(290, 210); _prop_grid(a, 12, 12, 266, PROPS)
    rows = list(PROPS); rows[3] = ("edit", "Text", "Save all")
    b = C(290, 210); _prop_grid(b, 12, 12, 266, rows, sel=3)
    rows2 = list(PROPS); rows2[3] = ("bold", "Text", "Save all")
    d = C(290, 210); _prop_grid(d, 12, 12, 266, rows2, sel=3)
    e = C(290, 210); _prop_grid(e, 12, 12, 266, PROPS, div=150); e.line(162, 12, 162, 194, BLACK, 2); e.pointer(162, 100)
    return [("1. Categories; bold = changed from default", a, None), ("2. Text clicked: editor in place", b, None),
            ("3. Return commits", d, "PropertyChanged(Text, old, new)"), ("Divider dragged", e, None)]


@xw("4.6")
def check_list():
    def draw(c, checks, sel=(), header="mixed"):
        c.rect(12, 12, 220, 22, fill=GRAY); c.checkbox(18, 12, "Include all", header)
        c.rect(12, 34, 220, 102, fill=WHITE)
        for n, (t, on) in enumerate(zip(["Documents", "Pictures", "Music", "Videos", "Downloads"], checks)):
            ry = 35 + n * 20
            if n in sel:
                c.rect(13, ry, 218, 20, fill=BLACK, outline=None)
            c.checkbox(18, ry - 1, "", "on" if on else "off"); c.text(40, ry, t, WHITE if n in sel else BLACK, 13)
    a = C(250, 150); draw(a, [True, False, True, False, False])
    b = C(250, 150); draw(b, [True, True, True, False, False]); b.pointer(24, 64)
    d = C(250, 150); draw(d, [True, True, True, True, True], sel={3, 4}, header="on")
    return [("1. Mixed: some checked", a, None), ("2. Box clicked", b, "CheckChanged(1, true)"),
            ("3. Space on two selected rows: all checked", d, "CheckChanged")]


def _edit_list(c, items, sel=None, edit=None):
    c.listbox(12, 12, 220, items, selected={sel} if sel is not None else set(), scroll=False)
    if edit is not None:
        c.field(13, 13 + edit * 20, 218, items[edit], caret=len(items[edit]), h=20)
    by = 14 + 20 * len(items)
    for n, g in enumerate(["+", "-"]):
        c.rect(12 + n * 25, by, 26, 22, fill=WHITE); c.ctext(12 + n * 25, by, 26, 22, g, BLACK, 14)
        if g == "-" and sel is None:
            c.dither(12 + n * 25, by, 26, 22, PANEL)
    c.glyph(180, by, 22, "up", disabled=sel in (None, 0)); c.glyph(203, by, 22, "down", disabled=sel in (None, len(items) - 1))


@xw("4.7")
def editable_list():
    a = C(250, 130); _edit_list(a, ["/usr/share/fonts", "/home/user/fonts"])
    b = C(250, 130); _edit_list(b, ["/usr/share/fonts", "/home/user/fonts", "/opt/fonts"], sel=2, edit=2)
    d = C(250, 130); _edit_list(d, ["/usr/share/fonts", "/opt/fonts", "/home/user/fonts"], sel=1)
    return [("1. Two items; - disabled with no selection", a, None), ("2. + adds a row and edits it", b, "ItemsChanged"),
            ("3. Up moves it", d, "ItemsChanged")]


@xw("4.8")
def dual_list():
    def draw(c, avail, chosen, sa=(), sc=()):
        c.text(12, 8, "Available", DARK, 12); c.listbox(12, 26, 150, avail, selected=set(sa), scroll=False)
        for n, g in enumerate([">", ">>", "<", "<<"]):
            c.button(176, 30 + n * 28, 40, 22, g, disabled=(g == ">" and not sa) or (g == "<" and not sc))
        c.text(230, 8, "Shown columns", DARK, 12); c.listbox(230, 26, 150, chosen, selected=set(sc), scroll=False)
        c.glyph(386, 30, 20, "up", disabled=not sc); c.glyph(386, 52, 20, "down", disabled=not sc)
    a = C(420, 150); draw(a, ["Size", "Type", "Owner"], ["Name", "Modified"], sa={1})
    b = C(420, 150); draw(b, ["Size", "Owner"], ["Name", "Modified", "Type"], sc={2})
    d = C(420, 150); draw(d, ["Size", "Owner"], ["Name", "Type", "Modified"], sc={1})
    return [("1. Type selected", a, None), ("2. > moves it across", b, "ChosenChanged"), ("3. Up reorders", d, "ChosenChanged")]


def _crumbs(c, x, y, parts, hot=None):
    cx = x
    for n, t in enumerate(parts):
        last = n == len(parts) - 1
        w = int(c.tw(t, 13)) + 12
        if n == hot:
            c.rect(cx, y, w, 24, fill=BLACK, outline=None)
        c.text(cx + 6, y + 3, t, WHITE if n == hot else (BLACK if last else (50, 80, 160)), 13)
        cx += w
        if not last:
            c.tri(cx + 2, y + 8, 8, "right", DARK); cx += 14
    return cx


@xw("4.9")
def breadcrumb():
    a = C(430, 150); _crumbs(a, 12, 12, ["ContactDialog", "Column", "Row", "Spacer1"])
    b = C(430, 150); _crumbs(b, 12, 12, ["ContactDialog", "Column", "Row", "Spacer1"], hot=1); b.pointer(150, 24)
    d = C(430, 150); x = _crumbs(d, 12, 12, ["ContactDialog", "Column", "Row", "Spacer1"])
    d.menu(170, 38, 140, [("Row", "", ""), ("Buttons", "", ""), ("Footer", "", "")], hover=1)
    e = C(430, 150); e.rect(12, 12, 24, 24, fill=WHITE); e.ctext(12, 12, 24, 24, "…", BLACK, 13); e.tri(42, 20, 8, "right", DARK)
    _crumbs(e, 56, 12, ["Row", "Spacer1"])
    return [("1. Path to the selection", a, None), ("2. Column clicked", b, "SegmentActivated(1)"),
            ("3. Separator: sibling menu", d, "SiblingChosen"), ("Narrow: leading parts in a … menu", e, None)]


@xw("4.10")
def filter_field():
    def field(c, text):
        c.field(12, 12, 220, "")
        if text:
            c.text(34, 13, text); cx = 34 + c.tw(text); c.line(cx, 16, cx, 30)
        c.ellipse(16, 17, 10, 10); c.line(24, 25, 28, 29)
        if text:
            c.ctext(212, 12, 20, 22, "×", DARK, 14)
    a = C(250, 160); field(a, ""); a.text(34, 13, "Filter", MID)
    tree_rows(a, 12, 42, 220, TREE_OPEN[:5])
    b = C(250, 160); field(b, "q4"); tree_rows(b, 12, 42, 220, [(0, "Documents", "open"), (1, "Reports", "open"), (2, "q4.txt", "leaf")])
    d = C(250, 160); field(d, "zz"); d.rect(12, 42, 220, 60, fill=WHITE); d.ctext(12, 42, 220, 60, "No matches", MID, 12)
    return [("1. Bound to a tree", a, None), ("2. 'q4': matches keep their parents", b, "FilterChanged(1 match)"), ("3. Nothing matches", d, None)]


@xw("4.11")
def rule_editor():
    def rows(c, rules):
        c.text(12, 14, "Match", BLACK, 13); _choice(c, 62, 12, 70, "All"); c.text(140, 14, "of the following:", BLACK, 13)
        for n, (f, op, v) in enumerate(rules):
            y = 46 + n * 32
            _choice(c, 12, y, 110, f); _choice(c, 128, y, 120, op)
            if v is not None:
                c.field(254, y + 1, 120, v)
            for k, g in enumerate("-+"):
                c.rect(382 + k * 25, y, 26, 24, fill=WHITE); c.ctext(382 + k * 25, y, 26, 24, g, BLACK, 14)
    a = C(450, 120); rows(a, [("Subject", "contains", "invoice")])
    b = C(450, 120); rows(b, [("Subject", "contains", "invoice"), ("Received", "is before", "11/01/2026")])
    return [("1. One rule", a, None), ("2. + adds a row; a date field gets date operators", b, "RulesChanged")]


@xw("4.12")
def image_viewer():
    def view(c, scale, ox=0, oy=0, bar="Fit"):
        c.rect(12, 12, 300, 160, fill=WHITE)
        w, h = int(280 * scale), int(150 * scale)
        x0 = 12 + (300 - w) // 2 - ox
        y0 = 12 + (160 - h) // 2 - oy
        _picture(c, x0, y0, w, h)
        c.rect(0, 0, 12, c.h, fill=PANEL, outline=None); c.rect(312, 0, c.w - 312, c.h, fill=PANEL, outline=None)
        c.rect(0, 0, c.w, 12, fill=PANEL, outline=None); c.rect(0, 172, c.w, c.h - 172, fill=PANEL, outline=None)
        c.rect(12, 12, 300, 160, fill=None)
        c.rect(12, 172, 300, 24, fill=WHITE); _choice(c, 14, 172, 80, bar); c.text(110, 176, f"{int(scale * 100)}%", DARK, 12)
    a = C(330, 210); view(a, 1.0)
    b = C(330, 210); view(b, 2.0, bar="200%"); b.pointer(160, 90)
    d = C(330, 210); view(d, 2.0, ox=120, bar="200%"); d.pointer(160, 90)
    return [("1. Fit", a, None), ("2. Ctrl+wheel: zoom around the pointer", b, "ZoomChanged(2.0)"), ("3. Drag pans (hand cursor)", d, None)]


# ============================================================================
# Epic 5: Panels and navigation
# ============================================================================
@xw("5.1")
def drawer():
    def win(c, collapsed, width=150):
        c.rect(0, 0, c.w, c.h, fill=PANEL)
        if collapsed:
            c.rect(8, 8, 24, c.h - 16, fill=WHITE); c.glyph(10, 12, 18, "right")
            for n, ch in enumerate("Project"):
                c.ctext(8, 40 + n * 16, 24, 16, ch, BLACK, 12)
            lx = 40
        else:
            c.rect(8, 8, width, c.h - 16, fill=WHITE); c.rect(8, 8, width, 24, fill=GRAY); c.text(14, 10, "Project", BLACK, 13); c.glyph(width - 14, 11, 18, "left")
            c.listbox(14, 38, width - 12, ["Forms", "Strings", "Images"], scroll=False)
            c.line(width + 10, 8, width + 10, c.h - 8, DARK, 2); lx = width + 18
        c.rect(lx, 8, c.w - lx - 8, c.h - 16, fill=WHITE); c.ctext(lx, 8, c.w - lx - 8, c.h - 16, "Work area", MID, 13)
    a = C(380, 170); win(a, False)
    b = C(380, 170); win(b, True)
    d = C(380, 170); win(d, False, 200); d.pointer(210, 90)
    return [("1. Drawer open", a, None), ("2. Collapse glyph: thin strip", b, "Collapsed"), ("3. Expanded and widened", d, "Expanded; Resized")]


@xw("5.2")
def accordion():
    def draw(c, open_i, titles=("Shapes", "Text", "Colors", "Layers")):
        y = 10
        for n, t in enumerate(titles):
            c.rect(12, y, 220, 24, fill=WHITE if n != open_i else GRAY)
            c.tri(18, y + 8, 8, "down" if n == open_i else "right"); c.text(32, y + 2, t, BLACK, 13)
            y += 24
            if n == open_i:
                c.rect(12, y, 220, 80, fill=PANEL); _palette(c, 20, y + 8, TOOLS[:6], 6, s=30); y += 80
    a = C(250, 200); draw(a, 0)
    b = C(250, 200); draw(b, 2); b.pointer(80, 70)
    return [("1. Shapes open", a, None), ("2. Colors clicked: Shapes closes", b, "SectionChanged(2)")]


@xw("5.3")
def sidebar():
    def draw(c, sel):
        c.rect(8, 8, 150, c.h - 16, fill=WHITE)
        items = [("h", "Personal"), ("i", "Appearance"), ("i", "Notifications"), ("h", "System"), ("i", "Storage"), ("i", "Updates")]
        y = 10
        for n, (k, t) in enumerate(items):
            if k == "h":
                c.text(14, y + 2, t.upper(), DARK, 10); y += 20; continue
            if n == sel:
                c.rect(9, y, 148, 22, fill=BLACK, outline=None)
            col = WHITE if n == sel else BLACK
            c.rect(16, y + 5, 12, 12, outline=col); c.text(34, y + 1, t, col, 13)
            if t == "Updates":
                c.text(130, y + 2, "3", col, 11)
            y += 22
        c.rect(164, 8, c.w - 172, c.h - 16, fill=PANEL)
        title = items[sel][1]; c.text(176, 16, title, BLACK, 15)
        if title == "Appearance":
            c.radio(176, 48, "Light", on=True); c.radio(176, 72, "Dark")
        else:
            c.text(176, 48, "Used: 62 GB", BLACK, 13); _level(c, 176, 72, 160, 0.62)
    a = C(380, 170); draw(a, 1)
    b = C(380, 170); draw(b, 4); b.pointer(70, 100)
    return [("1. Appearance page", a, None), ("2. Storage chosen: page switches", b, "SelectionChanged")]


def _doc_tabs(c, x, y, tabs, active, hover=None, mod=(), overflow=False):
    cx = x
    for n, t in enumerate(tabs):
        w = int(c.tw(t, 13)) + 44
        c.rect(cx, y, w, 26, fill=PANEL if n == active else GRAY); c.text(cx + 10, y + 3, t, BLACK, 13)
        if n in mod:
            c.ellipse(cx + w - 22, y + 9, 8, 8, fill=BLACK, outline=None)
        elif n == active or n == hover:
            c.ctext(cx + w - 26, y, 20, 26, "×", BLACK, 14)
        cx += w - 1
    if overflow:
        c.glyph(c.w - 62, y + 4, 18, "left"); c.glyph(c.w - 44, y + 4, 18, "right"); c.glyph(c.w - 26, y + 4, 18, "down")
    c.rect(x, y + 25, c.w - 2 * x, 50, fill=PANEL)


@xw("5.4")
def document_tabs():
    a = C(420, 90); _doc_tabs(a, 10, 10, ["main.rs", "lib.rs", "notes.md"], 0, mod={1})
    b = C(420, 90); _doc_tabs(b, 10, 10, ["main.rs", "lib.rs", "notes.md"], 0, hover=2, mod={1}); b.pointer(290, 22)
    d = C(420, 90); _doc_tabs(d, 10, 10, ["lib.rs", "main.rs", "notes.md"], 1, mod={0}); d.line(10, 10, 10, 36, BLACK, 2); d.pointer(60, 22)
    e = C(420, 90); _doc_tabs(e, 10, 10, ["main.rs", "lib.rs", "notes.md", "plan.md"], 0, overflow=True)
    return [("1. Modified mark on lib.rs", a, None), ("2. Hover shows close", b, "CloseRequested(2) on click"),
            ("3. Dragged to the front", d, "TabMoved(0 to 1)"), ("Overflow: arrows and tab list", e, None)]


# ============================================================================
# Epic 6: Dialogs and assistants
# ============================================================================
@xw("6.1")
def input_dialog():
    a = C(340, 150); x, y = window(a, 0, 0, 340, 150, "New Folder")
    a.text(16, y + 14, "Name for the new folder:", BLACK, 13); a.field(16, y + 40, 306, "", caret=0, focused=True)
    a.button(146, y + 84, 80, 26, "Cancel"); a.button(240, y + 84, 80, 26, "OK", default=True, disabled=True)
    b = C(340, 150); x, y = window(b, 0, 0, 340, 150, "New Folder")
    b.text(16, y + 14, "Name for the new folder:", BLACK, 13); b.field(16, y + 40, 306, "Invoices", caret=8, focused=True)
    b.button(146, y + 84, 80, 26, "Cancel"); b.button(240, y + 84, 80, 26, "OK", default=True)
    d = C(340, 150); x, y = window(d, 0, 0, 340, 150, "Print")
    d.text(16, y + 14, "Copies:", BLACK, 13); d.field(80, y + 12, 60, "   2"); d.glyph(140, y + 11, 12, "up"); d.glyph(140, y + 23, 12, "down")
    d.button(146, y + 84, 80, 26, "Cancel"); d.button(240, y + 84, 80, 26, "OK", default=True)
    return [("1. Empty: OK disabled by validation", a, None), ("2. Typed: Return or OK", b, "completion(Some(\"Invoices\"))"),
            ("Number form", d, None)]


@xw("6.2")
def progress_dialog():
    a = C(360, 140); x, y = window(a, 0, 0, 360, 140, "Exporting")
    a.text(16, y + 14, "Writing page 12 of 40…", BLACK, 13); a.progress(16, y + 42, 326, frac=0.3)
    a.text(16, y + 66, "About 1 minute left", DARK, 11); a.button(262, y + 80, 80, 26, "Cancel")
    b = C(360, 140); x, y = window(b, 0, 0, 360, 140, "Exporting")
    b.text(16, y + 14, "Preparing…", BLACK, 13); b.progress(16, y + 42, 326, busy_at=0.4); b.button(262, y + 80, 80, 26, "Cancel")
    d = C(360, 140); x, y = window(d, 0, 0, 360, 140, "Exporting")
    d.text(16, y + 14, "Cancelling…", BLACK, 13); d.progress(16, y + 42, 326, frac=0.3); d.button(262, y + 80, 80, 26, "Cancel", pressed=True, disabled=True)
    return [("Shown only after 0.5 s; determinate", a, None), ("Unknown length: busy", b, None), ("Cancel pressed", d, "CancelRequested; task stops")]


def _cmd(c, x, y, w, title, desc, hot=False):
    c.rect(x, y, w, 46, fill=BLACK if hot else WHITE)
    c.tri(x + 10, y + 10, 10, "right", WHITE if hot else BLACK)
    c.text(x + 28, y + 4, title, WHITE if hot else BLACK, 14); c.text(x + 28, y + 24, desc, WHITE if hot else DARK, 11)


@xw("6.3")
def task_dialog():
    a = C(420, 260); x, y = window(a, 0, 0, 420, 260, "Sample App")
    a.ellipse(16, y + 14, 32, 32); a.ctext(16, y + 14, 32, 32, "!", BLACK, 18)
    a.text(60, y + 12, "Save changes to “notes.md”?", BLACK, 16); a.text(60, y + 38, "Your changes will be lost if you don't save them.", DARK, 12)
    _cmd(a, 60, y + 62, 340, "Save", "Write the changes to the file", hot=True); _cmd(a, 60, y + 112, 340, "Don't save", "Close and discard the changes")
    a.checkbox(16, y + 172, "Don't ask again"); a.button(320, y + 200, 80, 26, "Cancel")
    b = C(420, 260); x, y = window(b, 0, 0, 420, 260, "Sample App")
    b.ellipse(16, y + 14, 32, 32); b.ctext(16, y + 14, 32, 32, "×", BLACK, 18)
    b.text(60, y + 12, "The file couldn't be opened.", BLACK, 16)
    b.tri(60, y + 46, 9, "down"); b.text(76, y + 40, "Details", BLACK, 13)
    b.rect(60, y + 64, 340, 90, fill=WHITE); b.text(66, y + 68, "Error: permission denied", BLACK, 12); b.text(66, y + 86, "path: /home/user/notes.md", BLACK, 12)
    b.button(60, y + 162, 70, 24, "Copy"); b.button(320, y + 200, 80, 26, "OK", default=True)
    return [("Command choices with descriptions, don't-ask-again", a, "completion(Save, dont_ask=false)"), ("Expandable, copyable details", b, None)]


@xw("6.4")
def wizard():
    def draw(c, step, title, body, can_next=True, last=False):
        x, y = window(c, 0, 0, c.w, c.h, "Import Contacts")
        c.rect(0, y, 150, c.h - y, fill=WHITE)
        for n, s in enumerate(["Choose file", "Map fields", "Review", "Finish"]):
            sy = y + 14 + n * 26
            if n < step:
                checkmark(c, 14, sy + 4)
            c.text(32, sy, s, BLACK if n <= step else MID, 13)
            if n == step:
                c.text(32.6, sy, s, BLACK, 13)
        c.text(166, y + 12, title, BLACK, 15); body(c, 166, y + 44)
        c.button(c.w - 290, c.h - 40, 80, 26, "Back", disabled=step == 0)
        c.button(c.w - 200, c.h - 40, 90, 26, "Finish" if last else "Next", default=True, disabled=not can_next)
        c.button(c.w - 100, c.h - 40, 80, 26, "Cancel")
    a = C(500, 230); draw(a, 0, "Choose a file", lambda c, x, y: (c.field(x, y, 220, "", placeholder="contacts.csv"), c.button(x + 224, y, 30, 22, "…")), can_next=False)
    b = C(500, 230); draw(b, 1, "Map fields", lambda c, x, y: [(c.text(x, y + n * 30, a_, BLACK, 13), _choice(c, x + 90, y - 2 + n * 30, 150, b_)) for n, (a_, b_) in enumerate([("Name", "Full name"), ("E-mail", "Email")])])
    d = C(500, 230); draw(d, 3, "Ready to import", lambda c, x, y: c.text(x, y, "12 contacts from contacts.csv", BLACK, 13), last=True)
    return [("1. Next disabled until a file is chosen", a, None), ("2. Map fields", b, "PageChanged(1)"), ("3. Last page: Finish", d, "completion(finished)")]


@xw("6.5")
def settings_dialog():
    c = C(520, 260); x, y = window(c, 0, 0, 520, 260, "Settings")
    c.field(8, y + 8, 150, "", placeholder="Search settings")
    items = ["General", "Editor", "Fonts", "Shortcuts"]
    c.listbox(8, y + 36, 150, items, selected={1}, scroll=False)
    c.text(172, y + 10, "Editor", BLACK, 15)
    c.text(172, y + 46, "Tab width:", BLACK, 13); c.field(270, y + 44, 50, "4")
    c.checkbox(172, y + 76, "Show line numbers", "on"); c.checkbox(172, y + 102, "Wrap long lines")
    c.button(172, y + 140, 140, 24, "Restore Defaults")
    c.button(242, 222, 80, 26, "Apply"); c.button(330, 222, 80, 26, "Cancel"); c.button(418, 222, 80, 26, "OK", default=True)
    return [("Sidebar of categories; Apply enabled after a change", c, "Applied on OK or Apply")]


@xw("6.6")
def about_dialog():
    a = C(320, 270); x, y = window(a, 0, 0, 320, 270, "About Sample App")
    a.rect(136, y + 14, 48, 48, fill=WHITE); a.rect(146, y + 24, 28, 28, fill=GRAY)
    a.ctext(0, y + 70, 320, 24, "Sample App", BLACK, 17); a.ctext(0, y + 96, 320, 20, "Version 1.2.0", DARK, 12)
    a.ctext(0, y + 116, 320, 20, "© 2026 Example Corp.", DARK, 12); a.ctext(0, y + 138, 320, 20, "www.example.com", (50, 80, 160), 12)
    a.button(20, y + 200, 80, 26, "Credits"); a.button(108, y + 200, 80, 26, "License"); a.button(220, y + 200, 80, 26, "OK", default=True)
    b = C(320, 270); x, y = window(b, 0, 0, 320, 270, "About Sample App")
    b.text(16, y + 10, "Credits", BLACK, 15); b.rect(16, y + 38, 288, 150, fill=WHITE)
    for n, t in enumerate(["Jane Doe: design", "John Doe: code", "Alex Example: testing"]):
        b.text(24, y + 46 + n * 22, t, BLACK, 13)
    b.button(20, y + 200, 80, 26, "Back"); b.button(220, y + 200, 80, 26, "OK", default=True)
    return [("About box", a, None), ("Credits page", b, None)]


@xw("6.7")
def find_bar():
    def bar(c, text, count, replace=False):
        c.rect(0, 0, c.w, c.h, fill=PANEL)
        c.rect(8, 8, c.w - 16, 70, fill=WHITE)
        lines = ["let total = items.len();", "for item in items {", "    total += item.price;"]
        for n, l in enumerate(lines):
            c.text(14, 10 + n * 20, l, BLACK, 12)
        if text == "item":
            c.rect(76, 30, 30, 18, fill=BLACK, outline=None); c.text(76, 30, "item", WHITE, 12)
        y = 86
        c.text(10, y + 2, "Find:", BLACK, 12); c.field(60, y, 160, text, caret=len(text), focused=True)
        c.glyph(224, y + 2, 18, "up"); c.glyph(244, y + 2, 18, "down"); c.text(270, y + 2, count, DARK, 12)
        c.checkbox(330, y, "Aa"); c.checkbox(390, y, "Word"); c.checkbox(460, y, ".*")
        c.ctext(c.w - 30, y, 20, 22, "×", DARK, 14)
        if replace:
            c.text(10, y + 32, "Replace:", BLACK, 12); c.field(60, y + 30, 160, "entry")
            c.button(224, y + 30, 70, 22, "Replace"); c.button(300, y + 30, 90, 22, "Replace All")
    a = C(540, 120); bar(a, "item", "2 of 3")
    b = C(540, 150); bar(b, "item", "2 of 3", replace=True)
    return [("Ctrl+F: find bar, match count; Return goes next", a, "SearchChanged(3)"), ("Ctrl+H: replace row", b, "Replaced(n)")]


@xw("6.8")
def shortcuts_editor():
    c = C(480, 230)
    c.field(12, 12, 220, "save", caret=4)
    cols = [("Category", 110), ("Action", 160), ("Shortcut", 140)]
    c.rect(12, 42, 410, 22, fill=WHITE); cx = 12
    for t, w in cols:
        c.text(cx + 6, 44, t, BLACK, 12); cx += w
    c.rect(12, 64, 410, 66, fill=WHITE)
    rows = [("File", "Save", "Ctrl+S"), ("File", "Save As…", "Ctrl+Shift+S"), ("File", "Save All", "")]
    for n, r in enumerate(rows):
        ry = 64 + n * 22
        if n == 2:
            c.rect(13, ry, 408, 22, fill=BLACK, outline=None)
        cx = 12
        for v, (t, w) in zip(r, cols):
            c.text(cx + 6, ry + 2, v, WHITE if n == 2 else BLACK, 12); cx += w
    c.text(12, 144, "Shortcut for Save All:", BLACK, 13); c.field(170, 142, 150, "Ctrl+Shift+S", focused=True)
    c.text(170, 170, "Used by Save As…", DARK, 11); c.button(326, 140, 96, 24, "Reassign")
    c.button(12, 196, 80, 26, "Reset"); c.button(100, 196, 90, 26, "Reset All")
    return [("Filtered table; shortcut field reports a conflict", c, "ShortcutsChanged on Reassign")]


# ============================================================================
# Second pass: popular in modern toolkits
# ============================================================================
def _dragval(c, x, y, w, label, val, hot=False, edit=False):
    if edit:
        c.field(x, y, w, val, caret=len(val), focused=True, h=24); return
    c.rect(x, y, w, 24, fill=BLACK if hot else WHITE)
    c.text(x + 6, y + 2, label, MID if not hot else GRAY, 13); c.text(x + w - 8 - c.tw(val, 13), y + 2, val, WHITE if hot else BLACK, 13)


def _hresize(c, x, y):
    c.line(x - 8, y, x + 8, y, BLACK, 2); c.tri(x - 12, y - 4, 8, "left"); c.tri(x + 5, y - 4, 8, "right")


@xw("2.9")
def drag_value():
    a = C(230, 70); _dragval(a, 14, 14, 90, "X", "120"); _dragval(a, 112, 14, 90, "Y", "48")
    b = C(230, 70); _dragval(b, 14, 14, 90, "X", "137", hot=True); _dragval(b, 112, 14, 90, "Y", "48"); _hresize(b, 80, 50)
    d = C(230, 70); _dragval(d, 14, 14, 90, "X", "137"); _dragval(d, 112, 14, 90, "Y", "48")
    e = C(230, 70); _dragval(e, 14, 14, 90, "X", "200", edit=True); _dragval(e, 112, 14, 90, "Y", "48")
    f = C(270, 70); _dragval(f, 14, 14, 116, "Opacity", "50 %"); _dragval(f, 138, 14, 110, "Angle", "90°")
    return [("1. Idle", a, None), ("2. Dragging right: the value follows", b, "ValueChanged (continuous)"), ("3. Released", d, "EditingFinished"),
            ("4. Click without dragging: type a value", e, "Return commits, Escape cancels"), ("Prefix and suffix", f, None)]


def _range(c, x, y, w, lo, hi, hot=None, labels=True):
    c.line(x, y + 10, x + w, y + 10, BLACK, 2)
    lx, hx = x + int(w * lo), x + int(w * hi)
    c.rect(lx, y + 6, hx - lx, 9, fill=BLACK, outline=None)
    for n, kx in enumerate((lx, hx)):
        c.rect(kx - 6, y + 1, 12, 18, fill=DARK if hot == n else WHITE)
    if labels: c.text(x + w + 12, y, f"{int(lo * 100)} to {int(hi * 100)}", BLACK, 13)


@xw("2.10")
def range_slider():
    a = C(300, 56); _range(a, 16, 16, 180, 0.2, 0.7)
    b = C(300, 56); _range(b, 16, 16, 180, 0.2, 0.55, hot=1); b.pointer(118, 30)
    d = C(300, 56); _range(d, 16, 16, 180, 0.4, 0.75); d.pointer(120, 30)
    e = C(300, 56); _range(e, 16, 16, 180, 0.5, 0.55, hot=0); e.pointer(108, 30)
    return [("1. Low 20, high 70", a, None), ("2. Dragging the upper thumb", b, "RangeChanged(20, 55)"), ("3. Dragging the span moves both", d, "RangeChanged(40, 75)"),
            ("Thumbs cannot cross (min_gap)", e, None)]


def _tokens(c, x, y, w, toks, typing="", sel=None, h=28):
    c.rect(x, y, w, h, fill=WHITE); cx, cy = x + 4, y + 3
    for n, t in enumerate(toks):
        tw = int(c.tw(t, 13)) + 26
        if cx + tw > x + w - 4: cx = x + 4; cy += 26
        c.rect(cx, cy, tw, 22, fill=BLACK if n == sel else PANEL); col = WHITE if n == sel else BLACK
        c.text(cx + 5, cy + 1, t, col, 13); c.line(cx + tw - 14, cy + 7, cx + tw - 7, cy + 14, col); c.line(cx + tw - 7, cy + 7, cx + tw - 14, cy + 14, col)
        cx += tw + 4
    if typing is not None:
        c.text(cx + 2, cy + 1, typing, BLACK, 13); tx = cx + 2 + c.tw(typing, 13); c.line(tx, cy + 3, tx, cy + 19)
    return cx, cy


@xw("3.10")
def token_field():
    a = C(330, 110); a.text(12, 16, "Tags:", BLACK, 13); _tokens(a, 60, 12, 250, ["rust", "gui"], "sd")
    b = C(330, 110); b.text(12, 16, "Tags:", BLACK, 13); cx, cy = _tokens(b, 60, 12, 250, ["rust", "gui"], "sd"); b.listbox(cx, 42, 110, ["sdl2", "sdl3"], selected={0}, scroll=False)
    d = C(330, 110); d.text(12, 16, "Tags:", BLACK, 13); _tokens(d, 60, 12, 250, ["rust", "gui", "sdl2"], "")
    e = C(330, 110); e.text(12, 16, "Tags:", BLACK, 13); _tokens(e, 60, 12, 250, ["rust", "gui", "sdl2"], None, sel=2)
    f = C(330, 110); f.text(12, 16, "Tags:", BLACK, 13); _tokens(f, 60, 12, 250, ["rust", "gui", "sdl2", "widgets", "desktop"], "", h=54)
    return [("1. Typing after two tokens", a, None), ("2. Suggestions while typing", b, None), ("3. Return or comma: a new token", d, "TokensChanged"),
            ("4. Backspace selects the last token; again removes it", e, None), ("Wraps onto a second line", f, None)]


LOG = [("", "   Compiling contact-dialog v0.1.0"), ("w", "warning: unused variable `count`"), ("", "  --> src/forms/main.rs:14:9"), ("e", "error: mismatched types"), ("", "  --> src/forms/main.rs:22:18"), ("", "error: could not compile `contact-dialog`")]


def _log(c, x, y, w, lines, sel=None, jump=False, pos=1.0):
    h = 20 * 5 + 2; c.rect(x, y, w, h, fill=WHITE)
    for n, (lvl, t) in enumerate(lines[-5:]):
        ry = y + 1 + n * 20
        if n == sel: c.rect(x + 1, ry, w - 18, 20, fill=BLACK, outline=None)
        col = WHITE if n == sel else BLACK
        if lvl == "w": c.poly([(x + 5, ry + 15), (x + 15, ry + 15), (x + 10, ry + 5)], fill=None, outline=col)
        if lvl == "e": c.rect(x + 5, ry + 5, 10, 10, fill=col, outline=None)
        c.text(x + 22, ry, t, col, 12)
        if lvl: c.text(x + 22.5, ry, t, col, 12)
    c.scrollbar(x + w - 16, y, h, True, pos, 0.3)
    if jump: c.glyph(x + w - 44, y + h - 26, 22, "down")


@xw("4.13")
def log_view():
    a = C(420, 126); _log(a, 12, 12, 396, LOG[:5])
    b = C(420, 126); _log(b, 12, 12, 396, LOG)
    d = C(420, 126); _log(d, 12, 12, 396, LOG[:5], jump=True, pos=0.3); d.pointer(396, 50)
    e = C(420, 126); _log(e, 12, 12, 396, LOG, sel=3); e.pointer(120, 84)
    return [("1. Lines appended; warnings and errors marked", a, None), ("2. New line: the view follows the tail", b, None),
            ("3. Scrolled up: stops following, Jump to end appears", d, None), ("4. Double-click a line", e, "Activated (jump to main.rs:22)")]


def _canvas(c, x, y, w, h, items, sel=(), band=None, grid=True, links=(), zoom=1.0):
    c.rect(x, y, w, h, fill=WHITE)
    if grid:
        step = int(20 * zoom)
        for gy in range(y + step, y + h, step):
            for gx in range(x + step, x + w, step): c.rect(gx, gy, 1, 1, fill=MID, outline=None)
    pos = {}
    for n, (ix, iy, t) in enumerate(items):
        bw, bh = int(84 * zoom), int(34 * zoom); px, py = x + int(ix * zoom), y + int(iy * zoom); pos[n] = (px, py, bw, bh)
    for a, b in links:
        ax, ay, aw, ah = pos[a]; bx, by, bw, bh = pos[b]; mx = (ax + aw + bx) // 2
        c.line(ax + aw, ay + ah // 2, mx, ay + ah // 2); c.line(mx, ay + ah // 2, mx, by + bh // 2); c.line(mx, by + bh // 2, bx, by + bh // 2)
    for n, (ix, iy, t) in enumerate(items):
        px, py, bw, bh = pos[n]; c.rect(px, py, bw, bh, fill=PANEL); c.ctext(px, py, bw, bh, t, BLACK, int(12 * zoom))
        if n in sel:
            for hx, hy in [(px, py), (px + bw, py), (px, py + bh), (px + bw, py + bh)]: c.rect(hx - 3, hy - 3, 6, 6, fill=BLACK)
    if band: c.dotted(*band)


ITEMS = [(20, 20, "Load"), (150, 20, "Filter"), (150, 90, "Sort"), (290, 56, "Save")]


@xw("4.14")
def canvas_view():
    a = C(420, 170); _canvas(a, 10, 10, 400, 150, ITEMS, links=[(0, 1), (0, 2), (1, 3), (2, 3)])
    b = C(420, 170); _canvas(b, 10, 10, 400, 150, ITEMS, sel={1, 2}, band=(150, 20, 110, 130), links=[(0, 1), (0, 2), (1, 3), (2, 3)]); b.pointer(258, 148)
    it = list(ITEMS); it[1] = (170, 10, "Filter"); it[2] = (170, 80, "Sort")
    d = C(420, 170); _canvas(d, 10, 10, 400, 150, it, sel={1, 2}, links=[(0, 1), (0, 2), (1, 3), (2, 3)]); d.pointer(230, 40)
    e = C(420, 170); _canvas(e, 10, 10, 400, 150, [(10, 10, "Load"), (140, 10, "Filter"), (140, 80, "Sort")], zoom=1.6, links=[(0, 1), (0, 2)])
    e.rect(10, 10, 400, 150, fill=None); e.rect(410, 0, 10, 170, fill=PANEL, outline=None); e.rect(0, 160, 420, 10, fill=PANEL, outline=None); e.rect(10, 10, 400, 150, fill=None); e.pointer(200, 80)
    return [("1. Items on a grid, joined by connectors", a, None), ("2. Rubber band selects two", b, "SelectionChanged"),
            ("3. Dragging the selection: snaps to the grid", d, "ItemsMoved"), ("4. Ctrl+wheel zooms around the pointer", e, "ViewChanged(zoom 1.6)")]


@xw("4.15")
def rich_text_view():
    c = C(420, 250); c.rect(10, 10, 400, 230, fill=WHITE); x = 22
    c.text(x, 16, "Release notes", BLACK, 19); c.text(x + 0.6, 16, "Release notes", BLACK, 19)
    c.text(x, 50, "Version 1.2 adds", BLACK, 13); bx = x + c.tw("Version 1.2 adds ", 13); c.text(bx, 50, "wrapped labels", BLACK, 13); c.text(bx + 0.6, 50, "wrapped labels", BLACK, 13)
    c.text(bx + c.tw("wrapped labels ", 13), 50, "and fixes:", BLACK, 13)
    for n, t in enumerate(["Text no longer overflows buttons", "Faster list scrolling"]):
        c.ellipse(x + 6, 82 + n * 22, 5, 5, fill=BLACK, outline=None); c.text(x + 20, 74 + n * 22, t, BLACK, 13)
    c.rect(x, 126, 376, 46, fill=PANEL, outline=GRAY); c.text(x + 8, 130, "[dependencies]", BLACK, 12); c.text(x + 8, 148, "pushrod = \"1.2\"", BLACK, 12)
    c.text(x, 184, "See the", BLACK, 13); lx = x + c.tw("See the ", 13); lw = c.tw("upgrade guide", 13)
    c.text(lx, 184, "upgrade guide", (50, 80, 160), 13); c.line(lx, 202, lx + lw, 202, (50, 80, 160)); c.text(lx + lw, 184, " for details.", BLACK, 13); c.pointer(int(lx + 40), 192)
    c.scrollbar(394, 10, 230, True, 0.0, 0.7)
    return [("Markdown rendered flat: heading, bold, list, code block, link", c, "LinkActivated(url)")]


def _palette_panel(c, text, rows, sel=0):
    c.rect(0, 0, c.w, c.h, fill=PANEL); c.rect(0, 0, c.w, 22, fill=WHITE)
    for n, m in enumerate(["File", "Edit", "View", "Run"]): c.text(10 + n * 48, 2, m, BLACK, 13)
    c.rect(20, 34, c.w - 40, c.h - 46, fill=WHITE); c.ctext(20, 34, c.w - 40, c.h - 46, "Work area", MID, 13)
    px, pw = (c.w - 380) // 2, 380
    c.rect(px, 22, pw, 40 + 24 * len(rows), fill=WHITE, width=2)
    c.field(px + 8, 30, pw - 16, text, caret=len(text), focused=True)
    for n, (cat, name, bold, sc, dis) in enumerate(rows):
        ry = 60 + n * 24
        if n == sel: c.rect(px + 2, ry, pw - 4, 24, fill=BLACK, outline=None)
        col = WHITE if n == sel else (MID if dis else BLACK)
        c.text(px + 12, ry + 2, cat, col if n == sel else MID, 12); tx = px + 70
        for ch_i, ch in enumerate(name):
            c.text(tx, ry + 2, ch, col, 13)
            if ch_i in bold: c.text(tx + 0.6, ry + 2, ch, col, 13); c.line(tx, ry + 20, tx + c.tw(ch, 13), ry + 20, col)
            tx += c.tw(ch, 13)
        if sc: c.text(px + pw - 12 - c.tw(sc, 12), ry + 3, sc, col, 12)


@xw("6.9")
def command_palette():
    a = C(520, 220); _palette_panel(a, "", [("File", "Save All", (), "Ctrl+Shift+S", False), ("Run", "Build and Run", (), "F5", False), ("View", "Toggle Inspector", (), "F4", False), ("Edit", "Bring to Front", (), "", True)])
    b = C(520, 220); _palette_panel(b, "sa", [("File", "Save All", (0, 1), "Ctrl+Shift+S", False), ("File", "Save As…", (0, 1), "", False), ("Edit", "Select All", (0, 7), "Ctrl+A", False)])
    d = C(520, 220); _palette_panel(d, "sa", [("File", "Save All", (0, 1), "Ctrl+Shift+S", False), ("File", "Save As…", (0, 1), "", False), ("Edit", "Select All", (0, 7), "Ctrl+A", False)], sel=1)
    return [("1. Ctrl+Shift+P: recent commands first; disabled ones dimmed", a, None), ("2. Typing 'sa': fuzzy matches, matched letters marked", b, None),
            ("3. Down, then Return runs Save As… and closes", d, "CommandRun(action)")]


@xw("6.10")
def recent_files_menu():
    a = C(430, 190); a.rect(0, 0, 430, 22, fill=WHITE)
    for n, m in enumerate(["File", "Edit", "View"]):
        if n == 0: a.rect(4, 0, 40, 22, fill=BLACK, outline=None)
        a.text(10 + n * 48, 2, m, WHITE if n == 0 else BLACK, 13)
    a.menu(4, 22, 150, [("New", "Ctrl+N", ""), ("Open…", "Ctrl+O", ""), ("Open Recent", "", "sub"), ("", "", "sep"), ("Save", "Ctrl+S", "")], hover=2)
    items = [("1  contacts.prsc", "", ""), ("2  " + _fit(a, "/home/user/projects/…/settings.prsc", 190, 13, "middle"), "", ""), ("3  old-demo.prsc", "", "disabled"), ("", "", "sep"), ("Clear Menu", "", "")]
    a.menu(153, 66, 250, items, hover=0)
    return [("Open Recent: numbered files, long paths shortened in the middle, a missing file dimmed, Clear Menu", a, "RecentChosen(path)")]


# ============================================================================
# Polish additions: charts, sparkline, dock layout, toasts, pagination, rating
# ============================================================================
from generate import S as _S
import math as _m

def _axes(c, x, y, w, h, ymax, step, labels):
    for k in range(0, ymax + 1, step):
        yy = y + h - int(h * k / ymax); c.line(x, yy, x + w, yy, GRAY); c.text(x - 8 - c.tw(str(k), 11), yy - 8, str(k), DARK, 11)
    c.line(x, y, x, y + h); c.line(x, y + h, x + w, y + h)
    for n, l in enumerate(labels):
        lx = x + int((n + 0.5) * w / len(labels)); c.text(lx - c.tw(l, 11) / 2, y + h + 4, l, DARK, 11)

@xw("4.16")
def charts():
    data = [12, 18, 15, 24, 30, 27]; data2 = [8, 10, 14, 13, 19, 22]; mon = ["Jun", "Jul", "Aug", "Sep", "Oct", "Nov"]
    a = C(330, 210, bg=WHITE); a.rect(0, 0, 330, 210, fill=WHITE); _axes(a, 40, 20, 270, 150, 30, 10, mon)
    for series, col, dash in ((data, BLACK, False), (data2, DARK, True)):
        pts = [(40 + int((n + 0.5) * 270 / 6), 20 + 150 - int(150 * v / 30)) for n, v in enumerate(series)]
        for (x1, y1), (x2, y2) in zip(pts, pts[1:]): a.line(x1, y1, x2, y2, col, 2)
        for px, py in pts:
            if dash: a.rect(px - 3, py - 3, 6, 6, fill=WHITE, outline=col)
            else: a.ellipse(px - 3, py - 3, 6, 6, fill=col, outline=col)
    a.tooltip(195, 26, "Oct: 30 orders")
    b = C(330, 210, bg=WHITE); b.rect(0, 0, 330, 210, fill=WHITE); _axes(b, 40, 20, 270, 150, 30, 10, mon)
    for n, v in enumerate(data):
        bx = 40 + int(n * 270 / 6) + 10; bh = int(150 * v / 30); b.rect(bx, 170 - bh, 25, bh, fill=DARK, outline=BLACK)
        vh = int(150 * data2[n] / 30); b.rect(bx + 25, 170 - vh, 10, vh, fill=WHITE, outline=BLACK)
    d = C(330, 210, bg=WHITE); d.rect(0, 0, 330, 210, fill=WHITE)
    parts = [(45, BLACK, "Hardware"), (30, DARK, "Software"), (25, GRAY, "Support")]; ang = -90
    for v, col, lab in parts:
        a2 = ang + 360 * v / 100
        d.d.pieslice([(20 * _S, 20 * _S), (190 * _S, 190 * _S)], ang, a2, fill=col, outline=WHITE, width=2 * _S); ang = a2
    d.ellipse(65, 65, 80, 80, fill=WHITE, outline=WHITE)
    for n, (v, col, lab) in enumerate(parts): d.rect(205, 60 + n * 26, 14, 14, fill=col); d.text(226, 57 + n * 26, f"{lab} {v}%", BLACK, 12)
    return [("Line chart: two series, markers, hover value", a, "PointHovered(series, index)"), ("Bar chart: grouped bars", b, None),
            ("Donut chart with legend (flat fills, no gradients)", d, "SliceClicked(index)")]

@xw("2.11")
def sparkline():
    a = C(380, 140, bg=WHITE); a.rect(0, 0, 380, 140, fill=WHITE)
    rows = [("Orders", [3, 5, 4, 6, 8, 7, 9, 12], "12"), ("Returns", [4, 3, 3, 2, 3, 2, 1, 1], "1"), ("Signups", [2, 2, 5, 3, 6, 4, 7, 6], "6")]
    for n, (lab, vals, last) in enumerate(rows):
        y = 16 + n * 38; a.text(12, y, lab, BLACK, 13); a.text(320, y, last, BLACK, 13)
        pts = [(120 + k * 24, y + 22 - int(vals[k] * 22 / 12)) for k in range(len(vals))]
        for (x1, y1), (x2, y2) in zip(pts, pts[1:]): a.line(x1, y1, x2, y2, BLACK, 1)
        a.ellipse(pts[-1][0] - 2, pts[-1][1] - 2, 4, 4, fill=BLACK)
        a.line(12, y + 30, 368, y + 30, GRAY)
    return [("Sparklines in table rows: trend only, no axes; the last point marked", a, None)]

@xw("5.5")
def dock_layout():
    def frame(c, drop=None, floating=False):
        c.rect(0, 0, 460, 260, fill=PANEL)
        c.rect(6, 6, 130, 248, fill=WHITE); c.rect(6, 6, 65, 22, fill=PANEL); c.text(12, 8, "Project", BLACK, 12); c.text(78, 8, "Outline", DARK, 12)
        c.rect(142, 6, 312, 170, fill=WHITE); c.rect(142, 6, 90, 22, fill=PANEL); c.text(148, 8, "main.rs  ×", BLACK, 12)
        if not floating:
            c.rect(142, 182, 312, 72, fill=WHITE); c.rect(142, 182, 60, 22, fill=PANEL); c.text(148, 184, "Output", BLACK, 12)
        if drop:
            dx, dy, dw, dh = drop; c.dither(dx, dy, dw, dh, MID); c.rect(dx, dy, dw, dh, outline=BLACK, width=2)
    a = C(460, 260); frame(a)
    b = C(460, 260); frame(b, drop=(330, 28, 124, 148))
    for (gx, gy) in ((298, 76), (270, 76), (326, 76), (298, 48), (298, 104)): b.rect(gx, gy, 22, 22, fill=WHITE)
    b.rect(332, 210, 70, 22, fill=PANEL); b.text(338, 212, "Output", BLACK, 12); b.pointer(380, 224)
    d = C(460, 260); frame(d, floating=True); d.rect(250, 120, 190, 110, fill=PANEL); d.rect(250, 120, 190, 22, fill=WHITE); d.text(256, 122, "Output", BLACK, 12)
    d.rect(256, 148, 178, 76, fill=WHITE)
    return [("Docked panes, tabbed together", a, None), ("Dragging a tab: drop guides; the target area is dithered", b, "DockPreview(right)"),
            ("Pulled out into its own window", d, "PaneFloated")]

@xw("6.11")
def toasts():
    def toast(c, x, y, w, text, action=None, kind=None):
        c.rect(x, y, w, 40, fill=WHITE); c.rect(x, y, 4, 40, fill=BLACK if kind != "warn" else (204, 160, 0), outline=None)
        c.text(x + 14, y + 10, text, BLACK, 13)
        if action: c.text(x + w - 70, y + 10, action, BLACK, 13, underline_index=0)
        c.text(x + w - 18, y + 9, "×", DARK, 14)
    a = C(420, 220, bg=WHITE); a.rect(0, 0, 420, 220, fill=WHITE); a.text(12, 12, "(application window)", MID, 12)
    toast(a, 120, 160, 290, "Contact deleted", "Undo")
    b = C(420, 220, bg=WHITE); b.rect(0, 0, 420, 220, fill=WHITE); b.text(12, 12, "(application window)", MID, 12)
    toast(b, 120, 66, 290, "Saved contacts.prsc"); toast(b, 120, 112, 290, "Disk almost full", kind="warn"); toast(b, 120, 160, 290, "Contact deleted", "Undo")
    d = C(420, 220, bg=WHITE); d.rect(0, 0, 420, 220, fill=WHITE); d.text(12, 12, "(application window)", MID, 12)
    toast(d, 120, 112, 290, "Disk almost full", kind="warn"); toast(d, 120, 160, 290, "Contact deleted", "Undo"); d.pointer(300, 176)
    return [("A toast in the corner; Undo is an action", a, "ToastShown"), ("Several stack; the newest at the bottom", b, None),
            ("Hovering pauses the timer; the oldest has gone", d, "ToastClosed(timeout)")]

@xw("2.12")
def pagination():
    def pg(c, cur, y=20):
        x = 12; items = ["‹", "1", "…", "4", "5", "6", "…", "20", "›"] if cur == 5 else ["‹", "1", "2", "3", "4", "5", "…", "20", "›"]
        for it in items:
            w = 28
            sel = it == str(cur)
            c.rect(x, y, w, 26, fill=BLACK if sel else WHITE, outline=None if it == "…" else BLACK) if it != "…" else None
            c.ctext(x, y, w, 26, it, WHITE if sel else BLACK, 13); x += w + 4
        c.text(x + 12, y + 3, "Rows per page:", DARK, 12); c.field(x + 110, y + 2, 44, "25")
    a = C(520, 70); pg(a, 1)
    b = C(520, 70); pg(b, 5)
    return [("First page", a, None), ("Page 5 of 20: neighbors, first and last, gaps shown as …", b, "PageChanged(5)")]

def _star(c, cx, cy, r, filled):
    pts = []
    for k in range(10):
        rr = r if k % 2 == 0 else r * 0.45; ang = -_m.pi / 2 + k * _m.pi / 5
        pts.append((cx + rr * _m.cos(ang), cy + rr * _m.sin(ang)))
    c.poly(pts, fill=BLACK if filled else WHITE, outline=BLACK)
    c.d.line([(px * _S, py * _S) for px, py in pts + [pts[0]]], fill=BLACK, width=_S)

@xw("2.13")
def rating():
    a = C(220, 60); [_star(a, 24 + k * 30, 30, 12, k < 3) for k in range(5)]
    b = C(220, 60); [_star(b, 24 + k * 30, 30, 12, k < 4) for k in range(5)]; b.pointer(112, 34)
    d = C(220, 60); [_star(d, 24 + k * 30, 30, 12, k < 4) for k in range(5)]; d.dotted(6, 12, 152, 36)
    return [("3 of 5", a, None), ("Hover previews 4", b, None), ("Clicked, or Right arrow with focus", d, "RatingChanged(4)")]


# ---- Application widgets (Epic 7) ---------------------------------------------------------
import unicodedata

from generate import _cjk, mono

TERM_CW, TERM_CH = 8, 17     # a cell of the terminal view, in pixels (13 px monospace)
T_GREEN, T_AMBER, T_RED = (40, 110, 50), (150, 100, 0), (176, 0, 0)

def _clusters(text):
    """Splits text into (cluster, cells): a character with its combining marks, and how many cells it takes."""
    out = []
    for ch in text:
        if unicodedata.combining(ch) and out: out[-1] = (out[-1][0] + ch, out[-1][1])
        else: out.append((ch, 2 if unicodedata.east_asian_width(ch) in "WF" else 1))
    return out

def _term(c, x, y, cols, rows, lines, cursor=None, sel=None, pos=1.0, size=1.0, bar=True):
    """Draws a terminal view: its cells, cursor, selection and scroll bar (bar=False: a detail, cells only).

    lines: a row is a list of (text, fg, bg, attrs); attrs holds b (bold), u (underline), v (inverse), d (dim).
    cursor: (row, column, "block" | "bar" | "underline" | "hollow"); sel: ((row, column), (row, column)), both included."""
    w = cols * TERM_CW + (21 if bar else 6); h = rows * TERM_CH + 6
    c.rect(x, y, w, h, fill=WHITE, outline=BLACK if bar else None)
    for r, segs in enumerate(lines[:rows]):
        col = 0; cy = y + 3 + r * TERM_CH
        for text, fg, bg, at in segs:
            for cluster, n in _clusters(text):
                f, b = fg, bg or WHITE
                if "v" in at: f, b = b, f
                if "d" in at: f = tuple((p + q) // 2 for p, q in zip(f, b))
                picked = sel is not None and sel[0] <= (r, col) <= sel[1]
                if picked != (cursor is not None and cursor[:2] == (r, col) and cursor[2] == "block"): f, b = b, f
                cx = x + 3 + col * TERM_CW
                if b != WHITE: c.rect(cx, cy, n * TERM_CW, TERM_CH, fill=b, outline=None)
                face = _cjk(13) if n == 2 else mono(13)
                top = cy - 2 if n == 2 else cy + 1
                c.d.text((cx * _S, top * _S), cluster, fill=f, font=face)
                if "b" in at: c.d.text(((cx + 0.5) * _S, top * _S), cluster, fill=f, font=face)
                if "u" in at: c.rect(cx, cy + TERM_CH - 2, n * TERM_CW, 1, fill=f, outline=None)
                col += n
    if cursor is not None and cursor[2] != "block":
        cx = x + 3 + cursor[1] * TERM_CW; cy = y + 3 + cursor[0] * TERM_CH
        if cursor[2] == "bar": c.rect(cx, cy, 2, TERM_CH, fill=BLACK, outline=None)
        if cursor[2] == "underline": c.rect(cx, cy + TERM_CH - 2, TERM_CW, 2, fill=BLACK, outline=None)
        if cursor[2] == "hollow": c.rect(cx, cy, TERM_CW, TERM_CH, fill=None, outline=BLACK)
    if bar: c.scrollbar(x + w - 16, y, h, True, pos, size)

def _t(text, fg=BLACK, bg=None, at=""):
    return (text, fg, bg, at)

TERM = [[_t("$ cargo build")],
        [_t("   "), _t("Compiling", T_GREEN, at="b"), _t(" contact-dialog v0.1.0")],
        [_t("warning", T_AMBER, at="b"), _t(": unused variable `count`")],
        [_t("  --> src/forms/main.rs:14:9", at="d")],
        [_t(" error ", T_RED, at="bv"), _t(" mismatched types")],
        [_t("    "), _t("Finished", T_GREEN, at="b"), _t(" dev in "), _t("2.41s", at="u")],
        [_t("$  ")]]
TERM_WIDE = [[_t("$ cat notes.txt")],
             [_t("日本語のテキスト"), _t("  two cells each", at="d")],
             [_t("한국어 中文")],
             [_t("cafe\u0301 nai\u0308ve"), _t("  combining marks", at="d")],
             [_t("$ wc -l notes.txt")],
             [_t("3 notes.txt")],
             [_t("$  ")]]

@xw("7.1")
def terminal_view():
    cols, rows = 46, 7; w = cols * TERM_CW + 21 + 24; h = rows * TERM_CH + 6 + 24
    a = C(w, h); _term(a, 12, 12, cols, rows, TERM, cursor=(6, 2, "block"))
    b = C(250, 4 * 31 + 16)
    for n, (name, kind) in enumerate((("Block", "block"), ("Bar", "bar"), ("Underline", "underline"), ("No focus", "hollow"))):
        b.text(12, 14 + n * 31, name, BLACK, 12); _term(b, 90, 12 + n * 31, 14, 1, [[_t("$ ls  ")]], cursor=(0, 5, kind), bar=False)
    d = C(w, h); _term(d, 12, 12, cols, rows, TERM, cursor=(6, 2, "hollow"), sel=((1, 22), (2, 6))); d.pointer(12 + 3 + 7 * TERM_CW, 12 + 3 + 2 * TERM_CH + 6)
    e = C(w, h); _term(e, 12, 12, cols, rows, TERM, cursor=(6, 2, "block"), sel=((1, 13), (1, 26))); e.pointer(12 + 3 + 20 * TERM_CW, 12 + 3 + TERM_CH + 8)
    f = C(w, h); _term(f, 12, 12, cols, rows, TERM, cursor=(6, 2, "block"), sel=((4, 0), (4, cols - 1))); f.pointer(12 + 3 + 12 * TERM_CW, 12 + 3 + 4 * TERM_CH + 8)
    g = C(w, h); _term(g, 12, 12, cols, rows, TERM_WIDE, pos=0.4, size=0.3)
    return [("1. Cells with colors, bold, dim, inverse and underline; a block cursor", a, None),
            ("2. Cursor styles, in detail; each can blink", b, None),
            ("3. Dragging selects by character, across rows", d, "SelectionChanged"),
            ("4. A double-click selects a word; Ctrl+Shift+C copies", e, "TextCopied(\"contact-dialog\")"),
            ("5. A triple-click selects a line", f, "SelectionChanged"),
            ("6. Scrolled back: wide characters take two cells; marks sit on their letter", g, None)]


HEX_RED = (176, 0, 0)      # a byte changed since the data was set

def _hex_view(c, x, y, data, base=0, rows=8, bpr=16, cursor=None, low=False, sel=None, side="hex",
              focused=True, changed=(), pos=0.0, size=1.0):
    """Draws a hex view: a header, then offset, hex and text columns, with its scroll bar.

    data: the bytes shown, from offset `base`; cursor: an offset; low: the cursor is on the low digit
    (the high one was typed); sel: (first, last) offsets, both included; side: the column with the
    keyboard, "hex" or "text"; changed: offsets drawn in red."""
    cw, ch = TERM_CW, TERM_CH
    digits = 8; groups = (bpr - 1) // 8; hex_cells = 3 * bpr - 1 + groups
    cells = digits + 2 + hex_cells + 2 + bpr
    w = cells * cw + 21; h = (rows + 1) * ch + 1 + 6
    c.rect(x, y, w, h, fill=WHITE)
    left = x + 3; top = y + 3
    hex_x = left + (digits + 2) * cw; text_x = hex_x + (hex_cells + 2) * cw
    def put(px, py, s, color):
        c.d.text((px * _S, (py + 1) * _S), s, fill=color, font=mono(13))
    # The header: the column offsets of a row, under a one-pixel rule.
    put(left, top, "Offset", DARK)
    for i in range(bpr):
        put(hex_x + (3 * i + i // 8) * cw, top, f"{i:02X}", DARK)
    put(text_x, top, "Text", DARK)
    c.rect(x + 1, top + ch, w - 18, 1, fill=GRAY, outline=None)
    for rx in (hex_x - cw, text_x - cw):
        c.rect(rx, y + 1, 1, h - 2, fill=GRAY, outline=None)
    lo, hi = sel if sel else (None, None)
    for r in range(rows):
        ry = top + ch + 1 + r * ch; row = base + r * bpr
        put(left, ry, f"{row:08X}", DARK)
        for i in range(bpr):
            off = row + i
            if off - base >= len(data): break
            b = data[off - base]
            bx = hex_x + (3 * i + i // 8) * cw; tx = text_x + i * cw
            printable = 0x20 <= b < 0x7f
            ink = HEX_RED if off in changed else BLACK
            picked = sel is not None and lo <= off <= hi
            for column, cx, n, s, plain in (("hex", bx, 2, f"{b:02X}", ink), ("text", tx, 1, chr(b) if printable else ".", ink if printable else MID)):
                fg = plain
                if picked:
                    # The selection: inverted in the column with the keyboard, gray in the other.
                    last = off == hi or i == bpr - 1
                    span = n * cw + (cw if column == "hex" and not last else 0) + (cw if column == "hex" and not last and i % 8 == 7 else 0)
                    if column == side: c.rect(cx, ry, span, ch, fill=BLACK, outline=None); fg = WHITE
                    else: c.rect(cx, ry, span, ch, fill=GRAY, outline=None)
                if off == cursor:
                    cx2, n2 = (cx + cw, 1) if column == "hex" and low else (cx, n)
                    if focused and column == side:
                        c.rect(cx2, ry, n2 * cw, ch, fill=BLACK, outline=None)
                        if column == "hex" and low: put(cx, ry, s[0], fg); put(cx + cw, ry, s[1], WHITE); continue
                        fg = WHITE
                    else:
                        c.rect(cx, ry, n * cw, ch, fill=None, outline=BLACK)
                put(cx, ry, s, fg)
    c.scrollbar(x + w - 16, y, h, True, pos, size)
    return w, h

HEX_DATA = (b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR\x00\x00\x01\x00\x00\x00\x00\xc0\x08\x06\x00\x00\x00\x5c\x72\xa8"
            b"\x66\x00\x00\x00\x1ftEXtComment\x00Made with Pushrod\x9a\x3c\x51\x07\x00\x00\x00\x09pHYs\x00\x00"
            b"\x0e\xc4\x00\x00\x0e\xc4\x01\x95\x2b\x0e\x1b\x00\x00\x20\x00IDATx\x9c\xec\xbdy\x9c\x1d\x55\x99"
            b"\xf7\xff\x9c\xaa\xbb\xf4\x92\x84\x90\x40\x08\x10\x96\x80\x20\x9b\x0a\x82\x08\x8a\x22\x2e\xa0\xa2"
            b"\xa8\xe8\x8c\x8e\xe3\x3a\xa3\x8e\xce\xa8")

@xw("7.2")
def hex_view():
    w, h = _hex_view(C(1, 1), 0, 0, HEX_DATA)
    W, H = w + 24, h + 24
    a = C(W, H); _hex_view(a, 12, 12, HEX_DATA, cursor=0x10, size=0.4)
    b = C(W, H); _hex_view(b, 12, 12, HEX_DATA, cursor=0x0F, sel=(0x0C, 0x0F), size=0.4)
    b.pointer(12 + 3 + (10 + 3 * 15) * TERM_CW + 10, 12 + 3 + TERM_CH + 1 + 8)
    d = C(W, H); start = HEX_DATA.index(b"Pushrod")
    _hex_view(d, 12, 12, HEX_DATA, cursor=start + 6, sel=(start, start + 6), side="text", size=0.4)
    tail = bytes((n * 37 + 11) % 256 for n in range(128)); base = 0x40000000 - 128
    e = C(W, H); _hex_view(e, 12, 12, tail, base=base, cursor=base + 0x40, pos=1.0, size=0.02)
    typed = bytearray(HEX_DATA); typed[0x10:0x12] = b"\x41\x20"
    f = C(W, H); _hex_view(f, 12, 12, bytes(typed), cursor=0x11, low=True, changed={0x10, 0x11}, size=0.4)
    inserted = HEX_DATA[:0x10] + b"\xca\xfe" + HEX_DATA[0x10:]
    g = C(W, H); _hex_view(g, 12, 12, inserted, cursor=0x12, changed={0x10, 0x11}, size=0.4)
    return [("1. Offset, hex and text columns; the cursor on a byte", a, None),
            ("2. Dragging in the hex column selects; the text column follows", b, "SelectionChanged"),
            ("3. find(b\"Pushrod\") selects the match, here from the text column", d, "SelectionChanged"),
            ("4. go_to(0x3FFFFFC0) in a 1 GB file, read a page at a time", e, "SelectionChanged"),
            ("5. Overwrite: 4, 1, 2 typed; the cursor waits for the low digit; changes are red", f, "ValueChanged"),
            ("6. Insert: CA FE pushes the rest along; Ctrl+Z, Ctrl+Y", g, "ValueChanged")]


AL_W, AL_HEAD, AL_ROW = 440, 22, 52     # the activity list: width, a group header, a job row
AL_BTN_W, AL_BTN_H, AL_RULE = 56, 20, (200, 200, 200)

def _bold(c, x, y, s, color=BLACK, size=13):
    """Bold text, drawn as the widget's bold face: the text twice, half a pixel apart."""
    c.text(x, y, s, color, size); c.text(x + 0.5, y, s, color, size)

def _al_icon(c, x, y, kind, ink):
    """A 16-pixel line icon: an arrow up (upload), down (download), or a gear-like square (build)."""
    if kind == "up": c.tri(x + 2, y + 1, 12, "up", ink); c.rect(x + 6, y + 13, 4, 3, fill=ink, outline=None)
    elif kind == "down": c.rect(x + 6, y, 4, 4, fill=ink, outline=None); c.tri(x + 2, y + 4, 12, "down", ink)
    else: c.rect(x + 2, y + 2, 12, 12, fill=None, outline=ink); c.rect(x + 6, y + 6, 4, 4, fill=ink, outline=None)

def _al_header(c, x, y, title, clear=None):
    """A group header: a gray band, the bold title and count, and Clear on finished groups (clear: None, "up", "pressed")."""
    w = AL_W - 17
    c.rect(x, y, w, AL_HEAD, fill=PANEL, outline=None); c.line(x, y + AL_HEAD - 1, x + w, y + AL_HEAD - 1, BLACK)
    _bold(c, x + 8, y + 3, title, BLACK, 12)
    if clear is not None:
        p = clear == "pressed"; bx = x + w - 8 - 50
        c.rect(bx, y + 3, 50, 16, fill=BLACK if p else WHITE); c.ctext(bx, y + 3, 50, 16, "Clear", WHITE if p else BLACK, 11)
    return y + AL_HEAD

def _al_row(c, x, y, icon, title, detail, status="", frac=0.0, busy=None, buttons=(), pressed=None, reason=None, selected=False, focused=False):
    """A job row: icon, bold title, detail and status, then the bar (or the reason), and its buttons on the right."""
    w = AL_W - 17
    paper, ink = (BLACK, WHITE) if selected else (WHITE, BLACK)
    soft = (200, 200, 200) if selected else DARK
    c.rect(x, y, w, AL_ROW, fill=paper, outline=None); c.line(x, y + AL_ROW - 1, x + w, y + AL_ROW - 1, AL_RULE)
    _al_icon(c, x + 8, y + 6, icon, ink)
    right = x + w - 8 - len(buttons) * AL_BTN_W - max(0, len(buttons) - 1) * 6 - 10
    _bold(c, x + 32, y + 3, title, ink, 13)
    c.text(x + 32, y + 21, detail, soft, 11)
    if status: c.text(right - c.tw(status, 11), y + 21, status, soft, 11)
    if reason is not None:
        c.rect(x + 33, y + 38, 8, 8, fill=ink, outline=None); _bold(c, x + 46, y + 34, reason, ink, 11)
    elif frac is not None:
        bw = right - (x + 32); c.rect(x + 32, y + 37, bw, 10, fill=paper, outline=ink)
        if busy is not None: c.rect(x + 34 + int((bw - 4 - 40) * busy), y + 39, 40, 6, fill=ink, outline=None)
        elif frac: c.rect(x + 34, y + 39, int((bw - 4) * frac), 6, fill=ink, outline=None)
    bx = x + w - 8 - len(buttons) * AL_BTN_W - max(0, len(buttons) - 1) * 6
    for label in buttons:
        p = label == pressed
        c.rect(bx, y + 16, AL_BTN_W, AL_BTN_H, fill=BLACK if p else WHITE, outline=BLACK if not selected or p else WHITE)
        c.ctext(bx, y + 16, AL_BTN_W, AL_BTN_H, label, WHITE if p else BLACK, 11); bx += AL_BTN_W + 6
    if focused: c.dotted(x + 2, y + 2, w - 4, AL_ROW - 5, WHITE if selected else BLACK)
    return y + AL_ROW

def _al_frame(c, x, y, h, pos=0.0, size=1.0):
    """The list's one-pixel frame and its scroll bar along the right edge."""
    c.rect(x, y, AL_W, h, fill=None, outline=BLACK); c.scrollbar(x + AL_W - 16, y, h, True, pos, size)

UPLOAD = ("up", "report.pdf", "34 MB of 85 MB", "4.2 MB/s · 2 min left")
BUILD = ("box", "Build contact-dialog", "Compiling 12 of 40 crates", "")
PHOTOS = ("down", "photos.zip", "Waiting for a free slot", "Waiting")
BACKUP = ("up", "backup.tar", "1.2 GB of 4.0 GB", "")
NOTES = ("down", "notes.txt", "12 KB", "Done")

@xw("7.3")
def activity_list():
    h = 4 * AL_HEAD + 5 * AL_ROW + 2
    a = C(AL_W + 24, h + 24); x, y = 13, 13
    y = _al_header(a, x, y, "Running (2)")
    y = _al_row(a, x, y, *UPLOAD, frac=0.4, buttons=("Pause", "Cancel"))
    y = _al_row(a, x, y, *BUILD, busy=0.3, buttons=("Cancel",))
    y = _al_header(a, x, y, "Waiting (1)")
    y = _al_row(a, x, y, *PHOTOS, frac=0.0, buttons=("Cancel",))
    y = _al_header(a, x, y, "Done (1)", clear="up")
    y = _al_row(a, x, y, *NOTES, frac=None)
    y = _al_header(a, x, y, "Failed (1)", clear="up")
    y = _al_row(a, x, y, *BACKUP, frac=None, reason="Failed: Connection reset by peer", buttons=("Retry",))
    _al_frame(a, 12, 12, h)

    def one(row, **kw):
        c = C(AL_W + 24, AL_ROW + 26); _al_row(c, 13, 13, *row, **kw); _al_frame(c, 12, 12, AL_ROW + 2, 0.0, 1.0); return c

    b = one(UPLOAD, frac=0.4, buttons=("Pause", "Cancel"), pressed="Pause"); b.pointer(13 + AL_W - 17 - 8 - 2 * AL_BTN_W - 6 + 24, 13 + 28)
    d = one(UPLOAD[:3] + ("Paused",), frac=0.4, buttons=("Resume", "Cancel"))
    e = one(BACKUP, frac=None, reason="Failed: Connection reset by peer", buttons=("Retry",), pressed="Retry"); e.pointer(13 + AL_W - 17 - 8 - AL_BTN_W + 24, 13 + 28)
    f = C(AL_W + 24, AL_HEAD + AL_ROW + 26); fy = _al_header(f, 13, 13, "Done (1)", clear="pressed"); _al_row(f, 13, fy, *NOTES, frac=None)
    f.pointer(13 + AL_W - 17 - 8 - 25, 13 + 10); _al_frame(f, 12, 12, AL_HEAD + AL_ROW + 2)
    g = one(UPLOAD, frac=0.4, buttons=("Pause", "Cancel"), selected=True, focused=True)
    return [("1. Jobs grouped by state; each row offers the buttons its job allows", a, None),
            ("2. Pause clicked: the request reaches the app's model", b, "JobRequested(Pause)"),
            ("3. The app paused the job: Resume and Cancel", d, None),
            ("4. A failed job shows its reason and offers Retry", e, "JobRequested(Retry)"),
            ("5. Clear removes the finished rows of a group", f, "RowsCleared(Done)"),
            ("6. Selected with the keyboard: Space pauses, Delete cancels", g, None)]


DV_W, DV_HEAD, DV_ROW, DV_MAP = 640, 22, 18, 12   # the diff view: width, header, a row, the minimap
DV_SOFT, DV_FILL, DV_FILLER = (90, 90, 90), (226, 226, 226), (170, 170, 170)

DV_OLD = ["use pushrod::engine::Engine;", "", "fn main() {", "    let mut engine = Engine::new(size(400, 300), 30);",
          "    let total = price * 2;", "    log(total);", "    engine.run();", "}"]
DV_NEW = ["use pushrod::engine::{Engine, Ui};", "", "fn main() {", "    let mut engine = Engine::new(size(640, 480), 60);",
          "    let total = price * count;", "    engine.run();", "    save(total);", "}"]
# Side-by-side rows: (change, old line, new line, old changed words, new changed words), as the widget pairs them.
DV_ROWS = [("~", 0, 0, [], ["{", ", Ui}"]), ("", 1, 1, [], []), ("", 2, 2, [], []),
           ("~", 3, 3, ["400", "300", "30"], ["640", "480", "60"]), ("~", 4, 4, ["2"], ["count"]),
           ("-", 5, None, [], []), ("", 6, 5, [], []), ("+", None, 6, [], []), ("", 7, 7, [], [])]
DV_CHANGES = [(0, 1), (3, 6), (7, 8)]   # the rows of each change

def _dv_line(c, x, y, w, numbers, mark, text, words, changed, num_w=22):
    """One line in a column: its numbers, its mark, the text, and its changed words inverted."""
    if changed: c.rect(x, y, w, DV_ROW, fill=DV_FILL, outline=None)
    for n in numbers:
        if n is not None: s = str(n + 1); c.text(x + n_w(c, num_w, s), y + 2, s, DV_SOFT, 11)
        x += num_w
    if mark: _bold(c, x + 3, y + 1, mark, BLACK, 12)
    x += 14; c.text(x, y + 1, text, BLACK, 12)
    at = 0
    for word in words:
        i = text.index(word, at); at = i + len(word)
        wx = x + c.tw(text[:i], 12); ww = c.tw(word, 12)
        c.rect(wx, y + 1, ww, DV_ROW - 2, fill=BLACK, outline=None); c.text(wx, y + 1, word, WHITE, 12)

def n_w(c, width, s):
    """Where a right-aligned number starts in its column."""
    return width - 4 - c.tw(s, 11)

def _dv_filler(c, x, y, w):
    """The missing side of a removed or added line: dithered."""
    c.rect(x, y, w, DV_ROW, fill=DV_FILLER, outline=None); c.dither(x, y, w, DV_ROW, WHITE)

def _dv_frame(c, x, y, rows, titles, inline=False, current=None, changes=DV_CHANGES, total=None):
    """The frame, the header with the titles, the minimap of changes, and the scroll bar."""
    h = DV_HEAD + rows * DV_ROW + 2; body_w = DV_W - 1 - 16 - DV_MAP; total = total or rows
    c.rect(x + 1, y + 1, DV_W - 17, DV_HEAD, fill=(236, 236, 236), outline=None); c.line(x + 1, y + DV_HEAD, x + DV_W - 17, y + DV_HEAD)
    if inline:
        _bold(c, x + 6, y + 4, "- " + titles[0], BLACK, 12); _bold(c, x + 6 + body_w // 2, y + 4, "+ " + titles[1], BLACK, 12)
    else:
        half = body_w // 2
        _bold(c, x + 6, y + 4, titles[0], BLACK, 12); _bold(c, x + 6 + half + 1, y + 4, titles[1], BLACK, 12)
        c.line(x + 1 + half, y + 1, x + 1 + half, y + h - 2)
    mx = x + 1 + body_w; my = y + 1 + DV_HEAD; mh = rows * DV_ROW
    c.rect(mx, my, DV_MAP, mh, fill=WHITE, outline=None); c.line(mx, my, mx, my + mh)
    for n, (a, b) in enumerate(changes):
        top = my + a * mh // total; hh = max(2, (b - a) * mh // total)
        if n == current: c.rect(mx + 1, top, DV_MAP - 1, hh, fill=BLACK, outline=None)
        else: c.rect(mx + 3, top, DV_MAP - 5, hh, fill=BLACK, outline=None)
    c.rect(x, y, DV_W, h, fill=None, outline=BLACK); c.scrollbar(x + DV_W - 16, y, h, True, 0.0, 1.0)
    return h

def _dv_side_by_side(c, x, y, current=None):
    body_w = DV_W - 1 - 16 - DV_MAP; half = body_w // 2
    c.rect(x, y, DV_W, DV_HEAD + len(DV_ROWS) * DV_ROW + 2, fill=WHITE, outline=None)
    for n, (mark, o, nw, ow, nwd) in enumerate(DV_ROWS):
        ry = y + 1 + DV_HEAD + n * DV_ROW; changed = mark != ""
        for side, (cx, cw) in enumerate([(x + 1, half), (x + 2 + half, body_w - half - 1)]):
            idx, lines, words = (o, DV_OLD, ow) if side == 0 else (nw, DV_NEW, nwd)
            if idx is None: _dv_filler(c, cx, ry, cw); continue
            _dv_line(c, cx, ry, cw, [idx], mark, lines[idx], words, changed)
        if current is not None and DV_CHANGES[current][0] <= n < DV_CHANGES[current][1]:
            c.rect(x + 1, ry, 3, DV_ROW, fill=BLACK, outline=None); c.rect(x + 2 + half, ry, 3, DV_ROW, fill=BLACK, outline=None)
    return _dv_frame(c, x, y, len(DV_ROWS), ("main.rs (old)", "main.rs (new)"), current=current)

def _dv_inline(c, x, y):
    rows = []
    for mark, o, nw, ow, nwd in DV_ROWS:
        if mark == "": rows.append(([o, nw], "", DV_OLD[o], [], False))
        if mark in ("~", "-"): rows.append(([o, None], "-", DV_OLD[o], ow, True))
        if mark in ("~", "+"): rows.append(([None, nw], "+", DV_NEW[nw], nwd, True))
    body_w = DV_W - 1 - 16 - DV_MAP
    c.rect(x, y, DV_W, DV_HEAD + len(rows) * DV_ROW + 2, fill=WHITE, outline=None)
    for n, (numbers, mark, text, words, changed) in enumerate(rows):
        _dv_line(c, x + 1, y + 1 + DV_HEAD + n * DV_ROW, body_w, numbers, mark, text, words, changed)
    return _dv_frame(c, x, y, len(rows), ("main.rs (old)", "main.rs (new)"), inline=True,
                     changes=[(0, 2), (5, 10), (11, 12)], total=len(rows))

# The folder comparison: (path depth, name, folder, change) in tree order.
DV_TREE = [(0, "Cargo.toml", False, ""), (0, "README.md", False, "~"), (0, "assets", True, ""), (1, "icon.png", False, ""),
           (0, "docs", True, "-"), (1, "notes.txt", False, "-"), (0, "src", True, "~"), (1, "dialog.rs", False, "+"),
           (1, "form.rs", False, ""), (1, "main.rs", False, ""), (0, "tests", True, "+"), (1, "form.rs", False, "+")]
DV_TAGS = {"~": "changed", "-": "missing", "+": "new"}

def _dv_entry(c, x, y, w, depth, name, folder, mark, selected=False):
    """A folder entry: its mark, its indent and icon, its name, and a tag saying how it differs."""
    if mark: c.rect(x, y, w, DV_ROW, fill=DV_FILL, outline=None)
    if mark: _bold(c, x + 7, y + 1, mark, BLACK, 12)
    ix = x + 4 + 14 + depth * 16
    if folder: c.rect(ix, y + 4, 6, 2, fill=BLACK, outline=None); c.rect(ix, y + 6, 14, 9, fill=None, outline=BLACK)
    else: c.rect(ix + 2, y + 3, 10, 13, fill=None, outline=BLACK)
    c.text(ix + 20, y + 1, name, BLACK, 12)
    if mark: tag = DV_TAGS[mark]; c.text(x + w - 4 - c.tw(tag, 11), y + 2, tag, DV_SOFT, 11)

def _dv_folders(c, x, y, pointer_row=None):
    body_w = DV_W - 1 - 16 - DV_MAP; half = body_w // 2
    c.rect(x, y, DV_W, DV_HEAD + len(DV_TREE) * DV_ROW + 2, fill=WHITE, outline=None)
    for n, (depth, name, folder, mark) in enumerate(DV_TREE):
        ry = y + 1 + DV_HEAD + n * DV_ROW
        for side, (cx, cw) in enumerate([(x + 1, half), (x + 2 + half, body_w - half - 1)]):
            if (side == 0 and mark == "+") or (side == 1 and mark == "-"): _dv_filler(c, cx, ry, cw); continue
            _dv_entry(c, cx, ry, cw, depth, name, folder, mark)
        if pointer_row == n:
            c.rect(x + 1, ry, 3, DV_ROW, fill=BLACK, outline=None); c.rect(x + 2 + half, ry, 3, DV_ROW, fill=BLACK, outline=None)
    h = _dv_frame(c, x, y, len(DV_TREE), ("contact-dialog 1.0", "contact-dialog 1.1"),
                  current=2 if pointer_row == 7 else None, changes=[(1, 2), (4, 6), (7, 8), (10, 12)])
    if pointer_row is not None: c.pointer(x + half + 120, y + 1 + DV_HEAD + pointer_row * DV_ROW + 8)
    return h

@xw("7.4")
def diff_view():
    rows = len(DV_ROWS)
    a = C(DV_W + 24, DV_HEAD + rows * DV_ROW + 26); _dv_side_by_side(a, 12, 12)
    b = C(DV_W + 24, DV_HEAD + rows * DV_ROW + 26); _dv_side_by_side(b, 12, 12, current=1)
    d = C(DV_W + 24, DV_HEAD + 12 * DV_ROW + 26); _dv_inline(d, 12, 12)
    e = C(DV_W + 24, DV_HEAD + len(DV_TREE) * DV_ROW + 26); _dv_folders(e, 12, 12)
    f = C(DV_W + 24, DV_HEAD + len(DV_TREE) * DV_ROW + 26); _dv_folders(f, 12, 12, pointer_row=7)
    return [("1. Side by side: changed lines gray, changed words inverted, the missing side dithered", a, None),
            ("2. F7 (or Alt+Down) goes to the next change: a bar marks it, the minimap too", b, "ChangeReached(1 of 3)"),
            ("3. Inline: a changed line shows its old version, then its new one", d, None),
            ("4. Two folders: new, missing, and changed entries marked", e, None),
            ("5. Double-click an entry to open it", f, "EntryActivated(src/dialog.rs)")]


RN_W, RN_H, RN_GAP = 30, 26, 12     # the record navigator: a button's size, the gap between its two groups
RN_NAMES = ("first", "previous", "next", "last", "add", "delete", "save", "cancel")

def _rn_glyph(c, x, y, kind, ink):
    """A 10-pixel pictogram: bars and triangles to move, a plus, a minus, a check, and a cross."""
    if kind == "first": c.rect(x, y, 2, 10, fill=ink, outline=None); c.poly([(x + 9, y), (x + 9, y + 10), (x + 3, y + 5)], fill=ink)
    elif kind == "previous": c.poly([(x + 8, y), (x + 8, y + 10), (x + 2, y + 5)], fill=ink)
    elif kind == "next": c.poly([(x + 2, y), (x + 2, y + 10), (x + 8, y + 5)], fill=ink)
    elif kind == "last": c.poly([(x, y), (x, y + 10), (x + 6, y + 5)], fill=ink); c.rect(x + 8, y, 2, 10, fill=ink, outline=None)
    elif kind == "add": c.rect(x, y + 4, 10, 2, fill=ink, outline=None); c.rect(x + 4, y, 2, 10, fill=ink, outline=None)
    elif kind == "delete": c.rect(x, y + 4, 10, 2, fill=ink, outline=None)
    elif kind == "save": c.line(x, y + 5, x + 3, y + 9, ink, 2); c.line(x + 3, y + 9, x + 10, y + 1, ink, 2)
    else: c.line(x + 1, y + 1, x + 9, y + 9, ink, 2); c.line(x + 9, y + 1, x + 1, y + 9, ink, 2)

def _rn_x(kind):
    """The left edge of a button, from the bar's left edge: the groups share borders and sit RN_GAP apart."""
    n = RN_NAMES.index(kind)
    return (n % 4) * (RN_W - 1) + (RN_GAP + 4 * (RN_W - 1) + 1 if n >= 4 else 0)

def _rn_bar(c, x, y, off=(), pressed=None, focus=None):
    """The bar: four moving buttons and four editing buttons in two joined groups; `off` are disabled."""
    for kind in RN_NAMES:
        bx = x + _rn_x(kind); p = kind == pressed
        c.rect(bx, y, RN_W, RN_H, fill=BLACK if p else WHITE)
        _rn_glyph(c, bx + 10, y + 8, kind, WHITE if p else BLACK)
        if kind in off: c.dither(bx, y, RN_W, RN_H, PANEL)
        if kind == focus: c.dotted(bx + 2, y + 2, RN_W - 4, RN_H - 4, BLACK)

@xw("7.5")
def record_navigator():
    width = 2 * (4 * (RN_W - 1) + 1) + RN_GAP + 28
    def frame(off=(), pressed=None, focus=None, tip=None, tip_at=None):
        c = C(width, 66); _rn_bar(c, 14, 12, off, pressed, focus)
        if tip: bx = 14 + _rn_x(tip_at); c.pointer(bx + 18, 12 + 16); c.tooltip(bx - 4, 12 + RN_H + 4, tip)
        elif pressed: c.pointer(14 + _rn_x(pressed) + 18, 12 + 16)
        return c
    mid = ("save", "cancel")
    return [("1. In the middle of the records: Save and Cancel have nothing to act on", frame(mid), None),
            ("2. At the first record: First and Previous are disabled", frame(("first", "previous", "save", "cancel")), None),
            ("3. Next pressed: the model moves", frame(mid, pressed="next"), "RecordCommanded(Next)"),
            ("4. Resting on a button shows its name", frame(mid, tip="Add a record", tip_at="add"), None),
            ("5. Edits pending: Save and Cancel are enabled", frame(("add", "delete"), pressed="save"), "RecordCommanded(Save)"),
            ("6. With the keyboard: Left and Right move the outline, Space or Return presses", frame(mid, focus="next"), None)]


HV_W, HV_H = 580, 342              # the help view: its size,
HV_BAR, HV_TOC, HV_SB = 32, 150, 16  # the toolbar's height, the contents' width, the scroll bar's
HV_LINK = (50, 80, 160)
HV_TOC_ROWS = [(1, "Getting started"), (2, "Drawing a shape"), (2, "Saving your work"), (2, "Getting help")]


def _hv_bold(c, x, y, s, size, color=BLACK):
    c.text(x, y, s, color, size); c.text(x + 0.6, y, s, color, size)


def _hv_frame(c, title, toc, current, back=False, forward=False, find="", count="", pressed=None):
    """The help view at (10, 10): Back, Forward, the page's title, the match count, and the find
    field above; the contents at the left, the current section inverted; the scroll bar at the right."""
    x0, y0 = 10, 10
    c.rect(x0, y0, HV_W, HV_H, fill=WHITE)
    c.glyph(x0 + 6, y0 + 5, 22, "left", pressed == "back", not back)
    c.glyph(x0 + 32, y0 + 5, 22, "right", pressed == "forward", not forward)
    _hv_bold(c, x0 + 64, y0 + 7, title, 13)
    fx = x0 + HV_W - 7 - 150
    c.field(fx, y0 + 5, 150, find, caret=len(find) if find else None, placeholder="Find", focused=bool(find))
    if count: c.text(fx - 8 - c.tw(count, 12), y0 + 8, count, MID, 12)
    c.line(x0, y0 + HV_BAR - 1, x0 + HV_W - 1, y0 + HV_BAR - 1)
    c.rect(x0 + 1, y0 + HV_BAR, HV_TOC - 1, HV_H - HV_BAR - 1, fill=PANEL, outline=None)
    c.line(x0 + HV_TOC, y0 + HV_BAR, x0 + HV_TOC, y0 + HV_H - 1)
    c.text(x0 + 10, y0 + HV_BAR + 6, "Contents", MID, 12)
    for n, (level, name) in enumerate(toc):
        ry = y0 + HV_BAR + 26 + n * 20
        ink = BLACK
        if n == current: c.rect(x0 + 1, ry, HV_TOC - 1, 20, fill=BLACK, outline=None); ink = WHITE
        c.text(x0 + 10 + 12 * (level - 1), ry + 2, name, ink, 12)
    c.scrollbar(x0 + HV_W - HV_SB, y0 + HV_BAR - 1, HV_H - HV_BAR + 1, True, 0.0, 0.6)
    return x0 + HV_TOC + 13, y0 + HV_BAR + 12          # where the page's text starts


def _hv_marked(c, x, y, s, size, marks, current=None, color=BLACK):
    """Text with find matches marked: gray behind each match, the current one inverted."""
    for n, (a, b) in enumerate(marks):
        sx = x + c.tw(s[:a], size); sw = c.tw(s[a:b], size)
        c.rect(int(sx), y, int(sw) + 1, 21, fill=BLACK if n == current else GRAY, outline=None)
    c.text(x, y + 2, s, color, size)
    for n, (a, b) in enumerate(marks):
        if n == current: c.text(x + c.tw(s[:a], size), y + 2, s[a:b], WHITE, size)


def _hv_link_line(c, x, y, before, link, after, size=13):
    c.text(x, y, before, BLACK, size); lx = x + c.tw(before, size); lw = c.tw(link, size)
    c.text(lx, y, link, HV_LINK, size); c.line(lx, y + 18, lx + lw, y + 18, HV_LINK); c.text(lx + lw, y, after, BLACK, size)
    return lx, lw


def _hv_table(c, x, y, widths, rows, marks=None):
    """A table: the header row bold on the code fill, the grid in light gray."""
    for r, row in enumerate(rows):
        cx = x
        for col, (w, cell) in enumerate(zip(widths, row)):
            c.rect(cx, y, w + 1, 23, fill=PANEL if r == 0 else WHITE, outline=GRAY)
            if r == 0: _hv_bold(c, cx + 6, y + 3, cell, 12)
            elif marks and (r, col) in marks: _hv_marked(c, cx + 6, y + 1, cell, 12, [marks[(r, col)][0]], marks[(r, col)][1])
            else: c.text(cx + 6, y + 3, cell, BLACK, 12)
            cx += w
        y += 22
    return y


def _hv_picture(c, x, y):
    """The guide's picture: a small tool palette, framed."""
    c.rect(x, y, 128, 40, fill=WHITE)
    for n, kind in enumerate(["arrow", "pencil", "line", "rect"]):
        tool_icon(c, x + 4 + n * 30, y + 5, 30, kind)


@xw("7.6")
def help_view():
    W, H = HV_W + 20, HV_H + 20

    def guide_top():
        c = C(W, H); x, y = _hv_frame(c, "Getting started", HV_TOC_ROWS, 0)
        _hv_bold(c, x, y, "Getting started", 19); y += 34
        c.text(x, y, "Welcome to Sketchpad. This guide covers the basics;", BLACK, 13); y += 21
        lx, lw = _hv_link_line(c, x, y, "see ", "Keyboard shortcuts", " for every key."); y += 30
        _hv_bold(c, x, y, "Drawing a shape", 16); y += 28
        for n, t in enumerate(["Choose a tool from the palette.", "Drag on the canvas.", "Press Escape to stop."]):
            c.text(x + 4, y, f"{n + 1}.", BLACK, 13); c.text(x + 22, y, t, BLACK, 13); y += 23
        y += 6; _hv_picture(c, x, y)
        return c, (int(lx + lw / 2), 10 + HV_BAR + 12 + 34 + 21 + 8)

    def guide_saving(find="", count="", marks=None, current=None, forward=False):
        c = C(W, H); x, y = _hv_frame(c, "Getting started", HV_TOC_ROWS, 2, forward=forward, find=find, count=count)
        _hv_bold(c, x, y, "Saving your work", 16); y += 28
        if marks:
            _hv_marked(c, x, y - 2, "Save often: Sketchpad keeps nothing on its own.", 13, [marks[0]], 0 if current == 0 else None); y += 29
        else:
            c.text(x, y, "Save often: Sketchpad keeps nothing on its own.", BLACK, 13); y += 29
        cell_marks = {}
        if marks:
            cell_marks = {(1, 0): ((0, 4), 0 if current == 1 else None), (2, 0): ((0, 4), 0 if current == 2 else None)}
        y = _hv_table(c, x, y, [96, 110, 170], [("Command", "Keys", "What it writes"), ("Save", "Ctrl+S", "The open drawing"),
                                                 ("Save All", "Ctrl+Shift+S", "Every open drawing")], cell_marks) + 14
        c.rect(x, y, HV_W - HV_TOC - HV_SB - 26, 36, fill=PANEL, outline=GRAY)
        c.text(x + 8, y + 9, "sketchpad --open drawing.sketch", BLACK, 12); y += 50
        _hv_bold(c, x, y, "Getting help", 16)
        return c

    def shortcuts(pressed=None):
        c = C(W, H); x, y = _hv_frame(c, "Keyboard shortcuts", [(1, "Keyboard shortcuts"), (2, "Drawing"), (2, "Files")], 0,
                                      back=True, pressed=pressed)
        _hv_bold(c, x, y, "Keyboard shortcuts", 19); y += 34
        _hv_bold(c, x, y, "Drawing", 16); y += 28
        y = _hv_table(c, x, y, [120, 220], [("Keys", "What it does"), ("Escape", "Stops drawing"), ("Shift+drag", "Keeps the shape square")]) + 14
        _hv_bold(c, x, y, "Files", 16); y += 28
        _hv_link_line(c, x, y, "Back to ", "Getting started", ".")
        return c

    first, link_at = guide_top(); first.pointer(*link_at)
    back = shortcuts(pressed="back"); back.pointer(10 + 6 + 11, 10 + 5 + 11)
    toc = guide_saving(forward=True); toc.pointer(10 + 60, 10 + HV_BAR + 26 + 2 * 20 + 8)
    found = guide_saving("save", "2 of 3", marks=[(0, 4)], current=1, forward=True)
    return [("1. A guide: contents at the left; headings, a list, and a picture", first, None),
            ("2. The link opened its page; Back goes back", back, "HelpPageOpened(shortcuts)"),
            ("3. Back again: a contents entry scrolls to its heading, and is inverted", toc, "HelpPageOpened(index)"),
            ("4. Find: every match marked, the current one inverted, Return goes to the next", found, None)]


RTE_LINK = (50, 80, 160)
RTE_BAR = ("Bold", "Italic", "Underline", "Heading", "Bullets", "Numbers", "Link", "Undo", "Redo")

def _rte_bar(c, x, y, pressed=None):
    """The application's own buttons above the editor: the editor has no toolbar of its own."""
    for n, name in enumerate(RTE_BAR):
        w = 64; bx = x + (n % 5) * (w + 4); by = y + (n // 5) * 28; p = name == pressed
        c.rect(bx, by, w, 24, fill=BLACK if p else WHITE); c.ctext(bx, by, w, 24, name, WHITE if p else BLACK, 12)
        if p: c.pointer(bx + 40, by + 14)

def _rte(c, x, y, w, h, paragraphs, caret=None):
    """The editor: a white frame of paragraphs. A paragraph is (kind, pieces), kind one of "h", "p",
    "*", or a number; a piece is (text, marks), marks a string of b (bold), u (underline), l (link),
    and s (selected). `caret` is (paragraph, characters before it)."""
    c.rect(x, y, w, h, fill=WHITE); ty = y + 8
    for n, (kind, pieces) in enumerate(paragraphs):
        size = 19 if kind == "h" else 13; row = 30 if kind == "h" else 22; tx = x + 10
        if kind == "*": c.ellipse(tx + 6, ty + 8, 5, 5, fill=BLACK, outline=None); tx += 20
        elif isinstance(kind, int): c.text(tx + 2, ty, f"{kind}.", BLACK, 13); tx += 20
        left = tx; plain = "".join(t for t, _ in pieces)
        for text, marks in pieces:
            tw = c.tw(text, size); ink = RTE_LINK if "l" in marks else BLACK
            if "s" in marks: c.rect(int(tx), ty, int(tw) + 1, row - 4, fill=BLACK, outline=None); ink = WHITE
            c.text(tx, ty, text, ink, size)
            if "b" in marks or kind == "h": c.text(tx + 0.6, ty, text, ink, size)
            if "u" in marks or "l" in marks: c.line(tx, ty + size + 5, tx + tw, ty + size + 5, ink)
            tx += tw
        if caret and caret[0] == n: cx = left + c.tw(plain[:caret[1]], size); c.line(cx, ty + 1, cx, ty + row - 5)
        ty += row
    c.scrollbar(x + w - 16, y, h, True, 0.0, 1.0)

RTE_NOTES = [("h", [("Meeting notes", "")]),
             ("p", [("Bring the ", ""), ("signed forms", ""), (" and the ", ""), ("slides", "l"), (".", "")]),
             ("p", [("Agenda", "")]), ("p", [("Budget", "")])]

def _rte_with(changes):
    """The notes, with some paragraphs replaced."""
    return [changes.get(n, paragraph) for n, paragraph in enumerate(RTE_NOTES)]

@xw("7.7")
def rich_text_editor():
    def frame(paragraphs, pressed=None, caret=None):
        c = C(356, 196); _rte_bar(c, 10, 10, pressed); _rte(c, 10, 68, 336, 118, paragraphs, caret); return c
    def forms(marks):
        return ("p", [("Bring the ", ""), ("signed forms", marks), (" and the ", ""), ("slides", "l"), (".", "")])
    items = {2: ("*", [("Agenda", "s")]), 3: ("*", [("Budget", "s")])}
    plain = {2: ("p", [("Agenda", "s")]), 3: ("p", [("Budget", "s")])}
    two = C(356, 196)
    _rte(two, 10, 10, 336, 62, [forms("sb")]); two.text(12, 76, "Ctrl+C above, Ctrl+V below", DARK, 12)
    _rte(two, 10, 98, 336, 88, [("p", [("Do not forget the ", ""), ("signed forms", "b")])], caret=(0, 30))
    return [("1. Formatted text with a caret; the buttons above are the application's own", frame(RTE_NOTES, caret=(3, 6)), None),
            ("2. Drag selects; Bold (or Ctrl+B) formats the selection", frame(_rte_with({1: forms("sb")}), "Bold"), "TextChanged"),
            ("3. Bullets makes list items of the paragraphs selected", frame(_rte_with({1: forms("b"), **items}), "Bullets"), "TextChanged"),
            ("4. Undo (or Ctrl+Z) takes the last change back", frame(_rte_with({1: forms("b"), **plain}), "Undo"), "TextChanged"),
            ("5. Typing replaces the selection, in the style at the caret", frame(_rte_with({1: forms("b"), 2: ("p", [("Agenda and bud", "")]), 3: ("p", [("", "")])})[:3], caret=(2, 14)), "TextChanged"),
            ("6. Copy and paste between two editors keeps the formatting", two, "TextChanged")]


SC_W, SC_H = 540, 420                 # the scheduler: its size,
SC_BAR, SC_GUT, SC_HEAD, SC_SB = 30, 48, 22, 16   # the toolbar, the hours' gutter, the day headings, the scroll bar,
SC_HOUR, SC_CHIP, SC_MONTH_HEAD = 40, 15, 20      # an hour's height, a chip's pitch, the month's weekday headings
SC_DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
# The week of November 22, 2026: (day of the month, start and end in minutes, title).
SC_EVENTS = [(23, 540, 570, "Standup"), (23, 600, 690, "Design review"), (24, 540, 630, "Budget"), (24, 570, 660, "Interviews"),
             (24, 720, 780, "Lunch"), (25, 540, 570, "Standup"), (25, 840, 900, "Dentist"), (26, 780, 900, "Planning"),
             (27, 660, 720, "Demo")]
SC_ALL_DAY = [(23, 24, "Conference")]   # (first day, last day, title)


def _sc_clock(m, period=True):
    """A time on the 12-hour clock: `9 AM`, `9:30 AM`, or without the period."""
    h, mi = divmod(m % 1440, 60); text = str(h % 12 or 12) + (f":{mi:02}" if mi else "")
    return text + ((" AM" if h < 12 else " PM") if period else "")


def _sc_range(a, b):
    """A span of time: `9 – 9:30 AM`, or `11 AM – 1 PM` across noon."""
    return f"{_sc_clock(a, (a < 720) != (b % 1440 < 720))} \u2013 {_sc_clock(b)}"


def _sc_columns(spans):
    """Lays overlapping spans side by side: for each, its column and how many columns its group has."""
    order = sorted(range(len(spans)), key=lambda n: (spans[n][0], -spans[n][1]))
    out, group, ends, reach = [None] * len(spans), [], [], None
    def close():
        for n in group: out[n] = (out[n], len(ends))
    for n in order:
        a, b = spans[n]
        if reach is not None and a >= reach: close(); group, ends, reach = [], [], None
        col = next((k for k, e in enumerate(ends) if e <= a), len(ends))
        if col == len(ends): ends.append(b)
        else: ends[col] = b
        out[n] = col; group.append(n); reach = b if reach is None else max(reach, b)
    close()
    return out


def _sc_frame(c, title, view, pressed=None):
    """The scheduler at (10, 10): Previous, Next, Today, the bold title, and Day, Week, Month, the view shown inverted."""
    x0, y0 = 10, 10
    c.rect(x0, y0, SC_W, SC_H, fill=WHITE)
    c.glyph(x0 + 6, y0 + 4, 22, "left", pressed == "previous"); c.glyph(x0 + 27, y0 + 4, 22, "right", pressed == "next")
    c.rect(x0 + 55, y0 + 4, 52, 22, fill=WHITE); c.ctext(x0 + 55, y0 + 4, 52, 22, "Today", BLACK, 12)
    _hv_bold(c, x0 + 116, y0 + 6, title, 13)
    for n, name in enumerate(["Day", "Week", "Month"]):
        bx = x0 + SC_W - 6 - 142 + n * 47; on = name == view
        c.rect(bx, y0 + 4, 48, 22, fill=BLACK if on else WHITE); c.ctext(bx, y0 + 4, 48, 22, name, WHITE if on else BLACK, 12)
    c.line(x0, y0 + SC_BAR, x0 + SC_W - 1, y0 + SC_BAR)
    return x0, y0 + SC_BAR + 1


def _sc_block(c, x, y, w, h, title, sub=None, selected=False, ghost=False):
    """An event: a gray box with a black bar at its start; inverted when selected, dithered while dragged."""
    fill, ink, soft = (BLACK, WHITE, GRAY) if selected else (PANEL, BLACK, DARK)
    c.rect(x, y, w, h, fill=WHITE if ghost else fill)
    if ghost: c.dither(x + 1, y + 1, w - 2, h - 2, GRAY)
    elif not selected: c.rect(x + 1, y + 1, 3, h - 2, fill=BLACK, outline=None)
    if w > 14: _hv_bold(c, x + 7, y + 1, _fit(c, title, w - 10, 11), 11, ink)
    if sub and h >= 30: c.text(x + 7, y + 15, _fit(c, sub, w - 10, 10), soft, 10)


def _sc_grid(c, title, view, days, top=480, today=25, now=620, sel=None, ghost=None, faded=None, extra=()):
    """The day or week view: day headings, the all-day row, and the hours with events side by side where they overlap.

    `ghost` is (day, start, end, title), drawn dithered; `faded` is the event being dragged; `sel` the one selected."""
    x0, y = _sc_frame(c, title, view)
    left, right = x0 + SC_GUT, x0 + SC_W - SC_SB
    edge = lambda n: left + n * (right - left) // len(days)
    for n, day in enumerate(days):
        text = f"{SC_DAYS[(day - 22) % 7]} {day}"
        if day == today: c.rect(edge(n) + 1, y + 1, edge(n + 1) - edge(n) - 1, SC_HEAD - 3, fill=BLACK, outline=None)
        c.ctext(edge(n), y - 1, edge(n + 1) - edge(n), SC_HEAD, text, WHITE if day == today else DARK, 12)
    y += SC_HEAD; c.line(x0 + 1, y - 1, x0 + SC_W - 2, y - 1, GRAY)
    c.text(left - 6 - c.tw("all-day", 10), y + 4, "all-day", DARK, 10)
    for n in range(len(days)): c.line(edge(n), y, edge(n), 10 + SC_H - 2, GRAY)
    for first, last, name in SC_ALL_DAY:
        cols = [n for n, day in enumerate(days) if first <= day <= last]
        if cols: _sc_block(c, edge(cols[0]) + 2, y + 3, edge(cols[-1] + 1) - edge(cols[0]) - 3, 16, name)
    y += 22; c.line(x0, y - 1, x0 + SC_W - 1, y - 1)
    bottom = 10 + SC_H - 1
    px = lambda m: y + (m - top) * SC_HOUR // 60
    for hour in range(24):
        ly = px(hour * 60)
        if y < ly < bottom:
            c.line(left, ly, right - 1, ly, GRAY)
            c.text(left - 6 - c.tw(_sc_clock(hour * 60), 10), ly - 7, _sc_clock(hour * 60), DARK, 10)
    for n, day in enumerate(days):
        mine = [e for e in list(SC_EVENTS) + list(extra) if e[0] == day]
        spots = _sc_columns([(e[1], e[2]) for e in mine])
        room = edge(n + 1) - edge(n) - 3
        for e, (col, of) in zip(mine, spots):
            bx = edge(n) + 2 + col * room // of; bw = (col + 1) * room // of - col * room // of - 1
            by, bh = px(e[1]), px(e[2]) - px(e[1])
            _sc_block(c, bx, by, bw, bh, e[3], _sc_range(e[1], e[2]), selected=e == sel)
            if e == faded: c.dither(bx, by, bw, bh, WHITE)
        if ghost and ghost[0] == day:
            _sc_block(c, edge(n) + 2, px(ghost[1]), room - 1, px(ghost[2]) - px(ghost[1]), ghost[3] or _sc_range(ghost[1], ghost[2]),
                      _sc_range(ghost[1], ghost[2]) if ghost[3] else None, ghost=True)
        if day == today:
            c.rect(edge(n) + 1, px(now) - 1, edge(n + 1) - edge(n) - 1, 2, fill=BLACK, outline=None)
            c.rect(edge(n) + 1, px(now) - 3, 5, 6, fill=BLACK, outline=None)
    c.scrollbar(right, y - 1, bottom - y + 2, True, top / (1440 - (bottom - y) * 60 / SC_HOUR), (bottom - y) / (24 * SC_HOUR))
    return (lambda n: edge(n)), px


def _sc_month(c, sel=None, today=25):
    """The month view: November 2026, with all-day events as bars, timed events as chips, and `+2 more` where they don't fit."""
    x0, y = _sc_frame(c, "November 2026", "Month")
    edge = lambda n: x0 + n * SC_W // 7
    for n, name in enumerate(SC_DAYS): c.ctext(edge(n), y - 1, edge(n + 1) - edge(n), SC_MONTH_HEAD, name, DARK, 12)
    y += SC_MONTH_HEAD; c.line(x0 + 1, y - 1, x0 + SC_W - 2, y - 1, GRAY)
    rows = 10 + SC_H - 1 - y; top = lambda r: y + r * rows // 6
    for r in range(6):
        if r: c.line(x0 + 1, top(r) - 1, x0 + SC_W - 2, top(r) - 1, GRAY)
        fit = (top(r + 1) - top(r) - 16) // SC_CHIP
        for n in range(7):
            if n: c.line(edge(n), top(r), edge(n), top(r + 1) - 2, GRAY)
            day = r * 7 + n + 1; shown = day if day <= 30 else day - 30
            if day == today:
                c.rect(edge(n) + 3, top(r) + 1, 20, 15, fill=BLACK, outline=None); c.ctext(edge(n) + 3, top(r), 20, 15, str(shown), WHITE, 11)
            else: c.ctext(edge(n) + 3, top(r), 20, 15, str(shown), BLACK if day <= 30 else MID, 11)
            bars = [b for b in SC_ALL_DAY if b[0] <= day <= b[1]]; timed = sorted(e for e in SC_EVENTS if e[0] == day)
            total = len(bars) + len(timed); room = fit if total <= fit else fit - 1
            for k, e in enumerate(timed[:max(0, room - len(bars))]):
                cy = top(r) + 16 + (len(bars) + k) * SC_CHIP; cw = edge(n + 1) - edge(n) - 3; on = e == sel
                if on: c.rect(edge(n) + 2, cy, cw, 14, fill=BLACK, outline=None)
                c.rect(edge(n) + 5, cy + 5, 5, 5, fill=WHITE if on else BLACK, outline=None)
                c.text(edge(n) + 13, cy, _fit(c, f"{_sc_clock(e[1])} {e[3]}", cw - 13, 10), WHITE if on else BLACK, 10)
            if total > room: c.text(edge(n) + 5, top(r) + 16 + room * SC_CHIP, f"+{total - room} more", DARK, 10)
        for first, last, name in SC_ALL_DAY:
            cols = [n for n in range(7) if first <= r * 7 + n + 1 <= last]
            if cols: _sc_block(c, edge(cols[0]) + 2, top(r) + 16, edge(cols[-1] + 1) - edge(cols[0]) - 3, 14, name)
    return edge, top


@xw("7.8")
def scheduler():
    W, H = SC_W + 20, SC_H + 20
    week = list(range(22, 29)); title = "11/22/2026 \u2013 11/28/2026"

    a = C(W, H); _sc_grid(a, title, "Week", week)
    b = C(W, H); edge, px = _sc_grid(b, title, "Week", week, ghost=(26, 540, 630, None)); b.pointer(edge(4) + 30, px(630) - 4)
    demo = SC_EVENTS[8]
    d = C(W, H); edge, px = _sc_grid(d, title, "Week", week, faded=demo, ghost=(26, 600, 660, "Demo")); d.pointer(edge(4) + 30, px(630))
    dentist = SC_EVENTS[6]
    e = C(W, H); edge, px = _sc_grid(e, title, "Week", week, faded=dentist, ghost=(25, 840, 930, "Dentist")); e.pointer(edge(3) + 30, px(930) - 3)
    f = C(W, H); _sc_month(f, sel=SC_EVENTS[2])
    g = C(W, H); _sc_grid(g, "Tuesday, 11/24/2026", "Day", [24], sel=SC_EVENTS[2])
    return [("1. A week: timed events in the hours, an all-day event above, overlaps side by side", a, None),
            ("2. Dragging over empty hours creates an event, snapped to 30 minutes", b, "ScheduleChanged(Created)"),
            ("3. Dragging an event moves it, to another day too", d, "ScheduleChanged(Moved)"),
            ("4. Dragging its top or bottom edge resizes it", e, "ScheduleChanged(Resized)"),
            ("5. The month shows the same events as chips, and what doesn't fit as a count", f, None),
            ("6. The day shows them at full width; the selected event is inverted", g, None)]

TL_W, TL_H = 600, 300                 # the timeline: its size,
TL_LIST, TL_BAND, TL_ROW, TL_BAR = 150, 18, 26, 14   # the list of names, a band of the axis, a row, a bar's height
TL_MPP = {"Hours": 60 / 48, "Days": 1440 / 28, "Weeks": 144, "Months": 480, "Years": 365 * 1440 / 120}  # minutes a pixel
TL_UNITS = {"Days": ("month", "day"), "Weeks": ("month", "week"), "Months": ("year", "month")}
# The plan: (number, name, first day, day after the last, progress, waits for), November 2026 unless a tuple; a
# milestone has no end.  It is 10:00 on Friday, November 13.
TL_ITEMS = [(1, "Research", 2, 7, 1.0, ()), (2, "Design", 9, 18, 0.6, (1,)), (3, "Build", 16, 28, 0.25, (2,)),
            (4, "Docs", 23, (12, 2), 0.0, (2,)), (5, "Review", 30, None, 0, (3,)), (6, "Release", (12, 4), None, 0, (4, 5))]
TL_NOW = (13, 600)


def _tl_minute(day, minute=0):
    """Minutes from November 1, 2026 to a day of November, or a (month, day) of December."""
    import datetime
    month, d = (day if isinstance(day, tuple) else (11, day))
    return (datetime.date(2026, month, d) - datetime.date(2026, 11, 1)).days * 1440 + minute


def _tl_units(kind, start, end):
    """The starts of the units of a kind (`day`, `week` from Sunday, `month`, `year`) from the one holding `start`
    to `end`, with their short and long labels, as minutes from November 1, 2026."""
    import datetime
    origin = datetime.date(2026, 11, 1)
    day = origin + datetime.timedelta(days=start // 1440)
    if kind == "week": day -= datetime.timedelta(days=(day.weekday() + 1) % 7)
    if kind == "month": day = day.replace(day=1)
    if kind == "year": day = day.replace(month=1, day=1)
    out = []
    while (day - origin).days * 1440 < end:
        nxt = (day + datetime.timedelta(days=1 if kind == "day" else 7) if kind in ("day", "week") else
               (day.replace(year=day.year + 1, month=1) if kind == "year" or day.month == 12 else day.replace(month=day.month + 1)))
        if kind == "month" and day.month == 12: nxt = day.replace(year=day.year + 1, month=1)
        short = {"day": str(day.day), "week": str(day.day), "month": day.strftime("%b"), "year": str(day.year)}[kind]
        long = day.strftime("%B %Y") if kind == "month" else str(day.year)
        out.append(((day - origin).days * 1440, (nxt - origin).days * 1440, short, long))
        day = nxt
    return out


def _tl_diamond(c, cx, cy, half, color):
    """A milestone's diamond: a square on its point."""
    for dy in range(-half, half + 1):
        across = half - abs(dy); c.rect(cx - across, cy + dy, 2 * across + 1, 1, fill=color, outline=None)


def _tl(c, zoom="Weeks", left=None, sel=None, ghost=None, held=None, items=None):
    """The timeline at (10, 10): the names at the left, the axis's two bands, and the plan, with arrows from each item
    to those that wait for it.  `ghost` is an item drawn dithered where a drag would leave it; `held` the one dragged."""
    x0, y0 = 10, 10
    items = items or TL_ITEMS
    mpp = TL_MPP[zoom]
    cx, cy, cw, ch = x0 + TL_LIST + 1, y0 + 2 * TL_BAND + 1, TL_W - 16 - TL_LIST - 1, TL_H - 16 - 2 * TL_BAND - 1
    if left is None: left = _tl_minute(2) - round(40 * mpp)
    X = lambda m: cx + round((m - left) / mpp)
    c.rect(x0, y0, TL_W, TL_H, fill=WHITE)
    upper, lower = TL_UNITS[zoom]
    for a, b, short, _ in _tl_units(lower, left, left + cw * mpp):
        xa, xb = X(a), X(b)
        if xa >= cx: c.line(xa, y0 + TL_BAND, xa, cy + ch - 1, GRAY)
        lo, hi = max(xa + 1, cx), min(xb, cx + cw)
        if hi - lo > c.tw(short, 10): c.ctext(xa + 1, y0 + TL_BAND, xb - xa - 1, TL_BAND, short, DARK, 10)
    for a, b, _, long in _tl_units(upper, left, left + cw * mpp):
        xa, xb = X(a), min(X(b), cx + cw)
        if xa >= cx: c.line(xa, y0, xa, y0 + TL_BAND - 1, DARK); c.line(xa, y0 + 2 * TL_BAND, xa, cy + ch - 1, DARK)
        sx = max(xa, cx)
        if xb - sx > 20: _hv_bold(c, sx + 4, y0 + 2, _fit(c, long, xb - sx - 6, 11), 11)
    c.line(cx, y0 + TL_BAND, cx + cw - 1, y0 + TL_BAND, GRAY)
    def area(n, it):
        top = cy + n * TL_ROW
        if it[3] is None: m = X(_tl_minute(it[2])); return (m - 6, top + 7, 13, 13)
        a = X(_tl_minute(it[2])); b = max(X(_tl_minute(it[3])), a + 3); return (a, top + 6, b - a, TL_BAR)
    def item(n, it, tone):
        x, y, w, h = area(n, it); top = cy + n * TL_ROW
        if it[3] is None:
            _tl_diamond(c, x + 6, y + 6, 6, DARK if tone == "ghost" else BLACK)
            if tone != "plain": _tl_diamond(c, x + 6, y + 6, 3, PANEL if tone == "ghost" else WHITE)
            month, d = it[2] if isinstance(it[2], tuple) else (11, it[2])
            c.text(x + 19, top + 6, f"{month}/{d}/2026", DARK, 10)
            return
        done = round((w - 2) * it[4])
        if tone == "ghost": c.rect(x, y, w, h, fill=WHITE); c.dither(x + 1, y + 1, w - 2, h - 2, GRAY)
        else:
            c.rect(x, y, w, h, fill=BLACK if tone == "selected" else PANEL)
            if done: c.rect(x + 1, y + 1, done, h - 2, fill=GRAY if tone == "selected" else BLACK, outline=None)
        c.rect(x, y, w, h, fill=None)
        if tone != "ghost": c.text(x + w + 6, top + 6, f"{round(it[4] * 100)}%", DARK, 10)
    for n, it in enumerate(items):
        top = cy + n * TL_ROW
        c.line(cx, top + TL_ROW - 1, cx + cw - 1, top + TL_ROW - 1, GRAY)
    now = X(_tl_minute(*TL_NOW))
    if cx <= now < cx + cw: c.rect(now - 1, cy, 2, ch, fill=BLACK, outline=None); c.rect(now - 3, y0 + 2 * TL_BAND - 6, 6, 6, fill=BLACK, outline=None)
    for n, it in enumerate(items):
        item(n, it, "selected" if it[0] == sel else "plain")
        if held == it[0]: x, y, w, h = area(n, it); c.dither(x, y, w, h, WHITE)
    index = {it[0]: n for n, it in enumerate(items)}
    for n, it in enumerate(items):
        for before in it[5]:
            m = index[before]; sa, ta = area(m, items[m]), area(n, it)
            sx, sy = sa[0] + sa[2], cy + m * TL_ROW + 13; ex, ey = ta[0], cy + n * TL_ROW + 13
            out = sx + 6
            if out <= ex - 6: pts = [(sx, sy), (out, sy), (out, ey), (ex, ey)]
            else:
                between = cy + m * TL_ROW + (TL_ROW - 1 if ey > sy else 0)
                pts = [(sx, sy), (out, sy), (out, between), (ex - 6, between), (ex - 6, ey), (ex, ey)]
            for (ax, ay), (bx, by) in zip(pts, pts[1:]):
                c.rect(min(ax, bx), min(ay, by), abs(bx - ax) + 1, abs(by - ay) + 1, fill=BLACK, outline=None)
            for k in range(4): c.rect(ex - 1 - k, ey - k, 1, 2 * k + 1, fill=BLACK, outline=None)
    if ghost:
        n = index[ghost[0]]; item(n, ghost, "ghost")
    # The chart is clipped: what runs past it is covered by the list, the scroll bars, and the page.
    c.rect(0, 0, x0, c.h, fill=PANEL, outline=None); c.rect(x0 + TL_W, 0, c.w - x0 - TL_W, c.h, fill=PANEL, outline=None)
    c.rect(x0 + 1, y0 + 1, TL_LIST - 1, TL_H - 2, fill=WHITE, outline=None)
    _hv_bold(c, x0 + 6, y0 + TL_BAND + 2, "Task", 11)
    for n, it in enumerate(items):
        top = cy + n * TL_ROW
        on = it[0] == sel
        if on: c.rect(x0 + 1, top, TL_LIST - 1, TL_ROW - 1, fill=BLACK, outline=None)
        c.line(x0 + 1, top + TL_ROW - 1, x0 + TL_LIST - 1, top + TL_ROW - 1, GRAY)
        c.text(x0 + 6, top + 4, it[1], WHITE if on else BLACK, 13)
    c.rect(cx + cw, cy + ch, 16, 16, fill=WHITE, outline=None)
    c.line(x0, y0 + 2 * TL_BAND, x0 + TL_W - 1, y0 + 2 * TL_BAND)
    c.line(x0 + TL_LIST, y0, x0 + TL_LIST, y0 + TL_H - 1)
    c.scrollbar(cx + cw, y0 + 2 * TL_BAND, ch + 1, True, 0.0, 1.0)
    c.scrollbar(x0 + TL_LIST, cy + ch, cw + 1, False, 0.0, 0.85)
    c.rect(x0, y0, TL_W, TL_H, fill=None)
    return X, area


@xw("7.9")
def timeline():
    W, H = TL_W + 20, TL_H + 20
    a = C(W, H); _tl(a)
    design = TL_ITEMS[1]
    b = C(W, H); X, area = _tl(b, held=2, ghost=(2, "Design", 11, 20, 0.6, (1,)), sel=2)
    x, y, w, h = area(1, design); b.pointer(x + w // 2 + 20, y + 7)
    docs = TL_ITEMS[3]
    d = C(W, H); X, area = _tl(d, held=4, ghost=(4, "Docs", 23, (12, 4), 0.0, (2,)), sel=4)
    x, y, w, h = area(3, docs); d.pointer(x + w + 18, y + 4)
    e = C(W, H); _tl(e, zoom="Days", left=_tl_minute(8), sel=3)
    f = C(W, H); _tl(f, zoom="Months", left=_tl_minute(2) - round(40 * TL_MPP["Months"]) - 30 * 1440)
    return [("1. A plan: bars fill as work is done, milestones are diamonds, arrows run to what waits", a, None),
            ("2. Dragging a bar moves it by whole days, where the dithered bar shows", b, "TimelineChanged(Moved)"),
            ("3. Dragging a bar's right or left edge changes when it ends or starts", d, "TimelineChanged(Resized)"),
            ("4. Zoomed in to days (Ctrl+wheel or +): the selected row is inverted", e, None),
            ("5. Zoomed out to months (Ctrl+wheel or -): the same bars, arrows, and diamonds", f, None)]


WF_W, WF_H, WF_RULER, WF_BAR, WF_TRANSPORT = 600, 240, 20, 16, 30   # the waveform, its ruler, scroll bar, transport
WF_RATE, WF_SECONDS = 11025, 20                                     # the Showcase's melody
WF_NOTES = [262, 330, 392, 523, 392, 330, 294, 349, 440, 349, 294, 247]
_WF_CACHE = {}


def _wf_melody():
    """The Showcase's twenty seconds of a stereo melody: plucked notes, each half a second, drifting from left to right."""
    if "melody" not in _WF_CACHE:
        left, right = [], []
        for frame in range(WF_RATE * WF_SECONDS):
            t = frame / WF_RATE; note = int(t * 2); into = t - note / 2; pitch = WF_NOTES[note % len(WF_NOTES)]
            tone = math.sin(2 * math.pi * pitch * t) * 0.6 + math.sin(2 * math.pi * pitch * 2 * t) * 0.2
            sample = tone * math.exp(-into * 6); pan = 0.5 + 0.4 * math.sin(t * 0.6)
            left.append(sample * (1 - pan) * 1.6); right.append(sample * pan * 1.6)
        _WF_CACHE["melody"] = (left, right)
    return _WF_CACHE["melody"]


def _wf_clock(seconds, decimals=3):
    """A time as M:SS with its decimals."""
    ticks = round(seconds * 10 ** decimals); whole, part = divmod(ticks, 10 ** decimals)
    text = f"{whole // 60}:{whole % 60:02d}"
    return text + (f".{part:0{decimals}d}" if decimals else "")


def _wf(c, fpp=None, left=0.0, sel=None, playhead=0.0, markers=(), playing=False, looping=False, pressed=None):
    """The waveform at (10, 10): the ruler with its times, flags and playhead mark; a lane for each channel; the scroll
    bar; and the transport bar.  Times are seconds; `fpp` is frames a pixel, the whole melody when None."""
    x0, y0 = 10, 10
    chans = _wf_melody(); frames = len(chans[0])
    lx, lw, ly = x0 + 1, WF_W - 2, y0 + WF_RULER + 1
    lh = WF_H - WF_TRANSPORT - WF_BAR - WF_RULER - 1
    fpp = fpp or frames / lw
    first = left * WF_RATE
    X = lambda sec: lx + math.floor((sec * WF_RATE - first) / fpp)
    c.rect(x0, y0, WF_W, WF_H, fill=WHITE)
    sx = (X(sel[0]), max(X(sel[1]), X(sel[0]) + 1)) if sel else None
    inside = lambda x: sx is not None and sx[0] <= x < sx[1]
    tone = lambda x: WHITE if inside(x) else BLACK
    lane_h = lh // len(chans)
    for n in range(len(chans)):
        top = ly + n * lane_h
        c.rect(lx, top + lane_h // 2, lw, 1, fill=GRAY, outline=None)
        if n: c.rect(lx, top, lw, 1, fill=BLACK, outline=None)
    if sx: c.rect(max(sx[0], lx), ly, min(sx[1], lx + lw) - max(sx[0], lx), lh, fill=BLACK, outline=None)
    for n, ch in enumerate(chans):
        top = ly + n * lane_h; mid = top + lane_h // 2; half = lane_h // 2 - 2
        Y = lambda v: mid - round(max(-1.0, min(1.0, v)) * half)
        if fpp >= 1:
            for col in range(lw):
                a = int(first + col * fpp); b = max(int(first + (col + 1) * fpp), a + 1)
                part = ch[a:b]
                if not part: break
                t, bt = Y(max(part)), Y(min(part))
                c.rect(lx + col, t, 1, bt - t + 1, fill=tone(lx + col), outline=None)
        else:
            spacing = 1 / fpp
            a = int(first); b = min(int(first + lw * fpp) + 2, frames)
            pts = [(lx + math.floor((f - first) / fpp) + int(spacing / 2), Y(ch[f])) for f in range(a, b)]
            for (ax, ay), (bx, by) in zip(pts, pts[1:]):
                c.line(ax, ay, bx, by, tone((ax + bx) // 2))
            if spacing >= 6:
                for px, py in pts:
                    if lx <= px < lx + lw: c.rect(px - 1, py - 1, 3, 3, fill=tone(px), outline=None)
        if len(chans) == 2: _hv_bold(c, lx + 4, top + 2, "LR"[n], 10, DARK)
    for m in markers:
        mx = X(m)
        if lx <= mx < lx + lw:
            for yy in range(ly, ly + lh, 2): c.rect(mx, yy, 1, 1, fill=GRAY if inside(mx) else DARK, outline=None)
    px = X(playhead)
    if lx <= px < lx + lw: c.rect(px, ly, 1, lh, fill=tone(px), outline=None)
    # The waveform is clipped to the lanes: cover what runs past them.
    c.rect(0, 0, x0, c.h, fill=PANEL, outline=None); c.rect(x0 + WF_W, 0, c.w - x0 - WF_W, c.h, fill=PANEL, outline=None)
    c.rect(x0 + 1, y0 + 1, WF_W - 2, WF_RULER, fill=WHITE, outline=None)
    # The ruler: a label every so many seconds, at least 80 pixels apart.
    spp = fpp / WF_RATE
    step = next(s for s in (0.001, 0.002, 0.005, 0.01, 0.02, 0.05, 0.1, 0.2, 0.5, 1, 2, 5, 10, 15, 30, 60) if s / spp >= 80)
    decimals = 0 if step >= 1 else 1 if step >= 0.1 else 2 if step >= 0.01 else 3
    k = math.floor(left / step)
    while k * step <= left + lw * spp:
        tx = X(k * step)
        if lx <= tx < lx + lw:
            c.rect(tx, y0 + WF_RULER - 5, 1, 5, fill=BLACK, outline=None)
            c.text(tx + 3, y0 + 3, _wf_clock(k * step, decimals), DARK, 10)
        k += 1
    for n, m in enumerate(markers):
        mx = X(m)
        if lx <= mx < lx + lw:
            fw = 7 * len(str(n + 1)) + 6
            c.rect(mx, y0 + 2, fw, 12, fill=BLACK, outline=None); c.rect(mx, y0 + 2, 1, WF_RULER - 2, fill=BLACK, outline=None)
            c.ctext(mx, y0 + 1, fw, 12, str(n + 1), WHITE, 9)
    if lx <= px < lx + lw:
        for r in range(5): c.rect(px - 4 + r, y0 + WF_RULER - 5 + r, 9 - 2 * r, 1, fill=BLACK, outline=None)
    c.line(x0, y0 + WF_RULER, x0 + WF_W - 1, y0 + WF_RULER)
    shown = lw * fpp / frames
    c.scrollbar(x0, y0 + WF_H - WF_TRANSPORT - WF_BAR, WF_W, False, 0.0 if shown >= 1 else first / (frames - lw * fpp), min(1.0, shown))
    # The transport: Play (Pause while playing), Stop, and Loop, sharing borders; then the times.
    ty = y0 + WF_H - WF_TRANSPORT
    c.line(x0, ty, x0 + WF_W - 1, ty)
    for n, name in enumerate(("play", "stop", "loop")):
        bx, by = x0 + 6 + n * 29, ty + 4
        on = pressed == name or (name == "loop" and looping)
        fg = WHITE if on else BLACK
        c.rect(bx, by, 30, 22, fill=BLACK if on else WHITE)
        gx, gy = bx + 10, by + 6
        if name == "play" and playing:
            c.rect(gx + 1, gy, 3, 10, fill=fg, outline=None); c.rect(gx + 6, gy, 3, 10, fill=fg, outline=None)
        elif name == "play":
            for col in range(9):
                rows = 10 - col // 2 * 2; c.rect(gx + 1 + col, gy + (10 - rows) // 2, 1, rows, fill=fg, outline=None)
        elif name == "stop":
            c.rect(gx + 1, gy + 1, 8, 8, fill=fg, outline=None)
        else:
            for rx, ry, rw, rh in ((0, 2, 10, 1), (0, 2, 1, 7), (0, 8, 10, 1), (9, 5, 1, 4)):
                c.rect(gx + rx, gy + ry, rw, rh, fill=fg, outline=None)
            for r in range(3): c.rect(gx + 5 + r, gy + r, 1, 5 - 2 * r, fill=fg, outline=None)
        c.rect(bx, by, 30, 22, fill=None)
    _hv_bold(c, x0 + 106, ty + 7, f"{_wf_clock(playhead)} / {_wf_clock(WF_SECONDS)}", 12)
    if sel:
        note = f"Selection {_wf_clock(sel[0])} to {_wf_clock(sel[1])}"
        c.text(x0 + WF_W - 8 - c.tw(note, 11), ty + 8, note, DARK, 11)
    c.rect(x0, y0, WF_W, WF_H, fill=None)
    return X


@xw("7.11")
def waveform():
    W, H = WF_W + 20, WF_H + 20
    a = C(W, H); _wf(a, sel=(6, 9), playhead=6, markers=(4, 12))
    b = C(W, H); X = _wf(b, sel=(6, 9), playhead=6, markers=(4, 12)); b.pointer(X(9), 10 + 60)
    d = C(W, H); _wf(d, sel=(6, 9), playhead=7.25, markers=(4, 12), playing=True)
    e = C(W, H); _wf(e, sel=(6, 9), playhead=8.5, markers=(4, 12), playing=True, looping=True)
    f = C(W, H); X = _wf(f, sel=(6, 9), playhead=10.5, markers=(4, 12, 10.5)); f.pointer(X(10.5) + 4, 10 + 8)
    g = C(W, H); _wf(g, fpp=1 / 12, left=6.0, sel=(6.001, 6.003), playhead=6.001, markers=())
    return [("1. Twenty seconds of a stereo melody: two markers, and 6 to 9 seconds selected (inverted)", a, None),
            ("2. Dragging across the lanes selects; the playhead goes to the selection's start", b, "WaveformChanged(Selected)"),
            ("3. Play (or Space) moves the playhead through the selection; Play shows Pause", d, "TransportChanged(Play)"),
            ("4. Loop (or L) is pressed: playing goes around the selection", e, "TransportChanged(LoopOn)"),
            ("5. M adds a marker at the playhead; dragging a flag moves it", f, "WaveformChanged(MarkerAdded)"),
            ("6. Zoomed in past the samples (Ctrl+wheel or +): lines between samples, a dot on each", g, None)]


# ---- 7.10 node graph editor -------------------------------------------------
NG_W, NG_H = 600, 300      # the viewport
NG_SCALE = 0.06            # the minimap: 2000 by 1500 of content in 120 by 90
# number: (title, x, y, inputs, outputs); a port is (name, type)
NG_NODES = {1: ("Number", 40, 40, [], [("Value", "number")]),
            2: ("Text", 40, 140, [], [("Value", "text")]),
            3: ("Add", 240, 40, [("A", "number"), ("B", "number")], [("Sum", "number")]),
            4: ("Format", 240, 160, [("Value", "number"), ("Label", "text")], [("Text", "text")]),
            5: ("Print", 440, 100, [("Text", "text")], [])}
NG_WIRES = [(1, 0, 3, 0), (3, 0, 4, 0), (2, 0, 4, 1), (4, 0, 5, 0)]   # (from node, output, to node, input)


def _ng_port(nodes, n, side, i, zoom=1.0):
    """The center of a port: on the node's left edge for an input, its right edge for an output."""
    _, x, y, _, _ = nodes[n]
    return 10 + (x + (140 if side == "out" else 0)) * zoom, 10 + (y + 32 + 20 * i) * zoom


def _ng_wire(c, a, b, zoom=1.0):
    """A wire: a curve that leaves an output to the right and reaches an input from the left."""
    (x0, y0), (x3, y3) = a, b
    reach = max(abs(x3 - x0) / 2, 30 * zoom); pts = []
    for k in range(25):
        t = k / 24; u = 1 - t
        pts.append((u ** 3 * x0 + 3 * u * u * t * (x0 + reach) + 3 * u * t * t * (x3 - reach) + t ** 3 * x3,
                    (u ** 3 + 3 * u * u * t) * y0 + (3 * u * t * t + t ** 3) * y3))
    for p, q in zip(pts, pts[1:]): c.line(p[0], p[1], q[0], q[1])


def _ng(c, nodes=NG_NODES, wires=NG_WIRES, sel=(), drag=None, band=None, zoom=1.0):
    """The node graph at (10, 10): a dotted grid, wires, nodes, and the minimap in the corner.

    `drag` is (node, output, (x, y)): a wire dragged from that output to that point, which dithers every port
    it cannot go to. `sel` holds the selected nodes, whose title bars are inverted; `band` is the rubber band."""
    x0, y0 = 10, 10
    c.rect(x0, y0, NG_W, NG_H, fill=WHITE)
    step = int(20 * zoom)
    for gy in range(y0 + step, y0 + NG_H, step):
        for gx in range(x0 + step, x0 + NG_W, step): c.rect(gx, gy, 1, 1, fill=MID, outline=None)
    for a, o, b, i in wires: _ng_wire(c, _ng_port(nodes, a, "out", o, zoom), _ng_port(nodes, b, "in", i, zoom), zoom)
    wired = {(a, "out", o) for a, o, _, _ in wires} | {(b, "in", i) for _, _, b, i in wires}
    shut = set()
    if drag:
        src, out, _ = drag; kind = nodes[src][4][out][1]; wired.add((src, "out", out))
        for n, (_, _, _, ins, outs) in nodes.items():
            shut |= {(n, "out", k) for k in range(len(outs)) if (n, k) != (src, out)}
            shut |= {(n, "in", k) for k, (_, t) in enumerate(ins) if n == src or t != kind or (src, out, n, k) in wires}
    size = int(round(12 * zoom)); small = int(round(11 * zoom)); s = int(round(9 * zoom))
    for n, (title, nx, ny, ins, outs) in nodes.items():
        x, y, w, th = x0 + int(nx * zoom), y0 + int(ny * zoom), int(140 * zoom), int(22 * zoom)
        h = int((26 + 20 * max(1, len(ins), len(outs))) * zoom)
        c.rect(x, y, w, h, fill=WHITE); c.rect(x, y, w, th, fill=BLACK if n in sel else PANEL)
        c.ctext(x, y, w, th, title, WHITE if n in sel else BLACK, size)
        for side, ports in (("in", ins), ("out", outs)):
            for k, (name, _) in enumerate(ports):
                px, py = _ng_port(nodes, n, side, k, zoom); px, py = int(px), int(py)
                c.rect(px - s // 2, py - s // 2, s, s, fill=BLACK if (n, side, k) in wired else WHITE)
                if (n, side, k) in shut: c.dither(px - s // 2, py - s // 2, s, s, WHITE)
                tx = px + s // 2 + int(5 * zoom) if side == "in" else px - s // 2 - int(5 * zoom) - c.tw(name, small)
                c.text(tx, py - int(8 * zoom), name, BLACK, small)
    if drag:
        src, out, to = drag; _ng_wire(c, _ng_port(nodes, src, "out", out, zoom), to, zoom)
    if band: c.dotted(*band)
    # What is outside the viewport is not drawn.
    c.rect(x0 + NG_W, 0, 10, NG_H + 20, fill=PANEL, outline=None); c.rect(0, y0 + NG_H, NG_W + 20, 10, fill=PANEL, outline=None)
    mx, my = x0 + NG_W - 126, y0 + NG_H - 96
    c.rect(mx, my, 120, 90, fill=WHITE)
    for n, (_, nx, ny, ins, outs) in nodes.items():
        c.rect(mx + round(nx * NG_SCALE), my + round(ny * NG_SCALE), 8, 3 if max(len(ins), len(outs)) < 2 else 4,
               fill=BLACK if n in sel else MID, outline=None)
    c.rect(mx, my, round(NG_W / zoom * NG_SCALE), round(NG_H / zoom * NG_SCALE), fill=None)
    c.rect(x0, y0, NG_W, NG_H, fill=None)


@xw("7.10")
def node_graph():
    W, H = NG_W + 20, NG_H + 20
    a = C(W, H); _ng(a)
    b = C(W, H); _ng(b, drag=(1, 0, (228, 108))); b.pointer(228, 108)
    more = NG_WIRES + [(1, 0, 3, 1)]
    d = C(W, H); _ng(d, wires=more); d.pointer(252, 104)
    e = C(W, H); _ng(e, wires=more, sel={3, 4}, band=(232, 34, 176, 216)); e.pointer(406, 248)
    left = {n: v for n, v in NG_NODES.items() if n not in (3, 4)}
    f = C(W, H); _ng(f, nodes=left, wires=[])
    g = C(W, H); _ng(g, wires=more, zoom=1.6); g.pointer(300, 150)
    return [("1. Nodes with typed ports, joined by curved wires; the minimap shows the whole graph", a, None),
            ("2. Dragging a wire from a port: the ports it cannot go to are dithered", b, None),
            ("3. Dropped on a compatible port, it connects", d, "GraphEdited(WireAdded)"),
            ("4. A rubber band selects nodes: their title bars are inverted", e, "SelectionChanged"),
            ("5. Delete removes them with their wires; Ctrl+Z brings them back", f, "GraphEdited(NodesRemoved)"),
            ("6. Ctrl+wheel zooms around the pointer; the minimap outlines the part in view", g, "ViewChanged(zoom 1.6)")]


OSK_UNIT, OSK_ROW, OSK_MARGIN, OSK_SPACING = 48, 46, 4, 4        # a key width, a row, the margin, the space between keys
OSK_TRAY = (200, 200, 200)
OSK_PAGES = {   # the US English layout and the numeric keypad: rows of (key, width); "{...}" keys are special
    "letters": [[(k, 1) for k in "qwertyuiop"] + [("{backspace}", 1.5)],
                [("{gap}", 0.5)] + [(k, 1) for k in "asdfghjkl"] + [("{return}", 2)],
                [("{shift}", 1.25)] + [(k, 1) for k in "zxcvbnm,."] + [("{shift}", 1.25)],
                [("{symbols}", 1.5), ("{tab}", 1.5), ("{space}", 7), ("{symbols}", 1.5)]],
    "shift": [[(k, 1) for k in "QWERTYUIOP"] + [("{backspace}", 1.5)],
              [("{gap}", 0.5)] + [(k, 1) for k in "ASDFGHJKL"] + [("{return}", 2)],
              [("{shift}", 1.25)] + [(k, 1) for k in "ZXCVBNM!?"] + [("{shift}", 1.25)],
              [("{symbols}", 1.5), ("{tab}", 1.5), ("{space}", 7), ("{symbols}", 1.5)]],
    "symbols": [[(k, 1) for k in "1234567890"] + [("{backspace}", 1.5)],
                [("{gap}", 0.5)] + [(k, 1) for k in "@#$%&-+()"] + [("{return}", 2)],
                [("{gap}", 0.75)] + [(k, 1) for k in "!\"':;/?*=_"] + [("{gap}", 0.75)],
                [("{symbols}", 1.5), ("{tab}", 1.5), ("{space}", 7), ("{symbols}", 1.5)]],
    "digits": [[("7", 1), ("8", 1), ("9", 1), ("{backspace}", 1)],
               [("4", 1), ("5", 1), ("6", 1), ("-", 1)],
               [("1", 1), ("2", 1), ("3", 1), ("{tab}", 1)],
               [("0", 2), (".", 1), ("{return}", 1)]],
}


def _osk(c, x, y, page="letters", shift="off", held=None):
    """An on-screen keyboard at (x, y), of its default size: the tray, white keys with black borders and labels, the
    key `held` (its label) inverted, and Shift inverted while on, with a bar under its label while locked.
    Returns a function giving the center of a key by its label."""
    rows = OSK_PAGES[page]
    units = max(sum(w for _, w in r) for r in rows)
    w = round(units * OSK_UNIT) + 2 * OSK_MARGIN - OSK_SPACING
    h = len(rows) * OSK_ROW + 2 * OSK_MARGIN - OSK_SPACING
    c.rect(x, y, w, h, fill=OSK_TRAY)
    names = {"{shift}": "Shift", "{backspace}": "Back", "{return}": "Return", "{tab}": "Tab", "{space}": "",
             "{symbols}": "ABC" if page == "symbols" else "?123"}
    centers = {}
    for r, row in enumerate(rows):
        u = (units - sum(kw for _, kw in row)) / 2
        for key, kw in row:
            left = x + OSK_MARGIN + round(u * OSK_UNIT); right = x + OSK_MARGIN + round((u + kw) * OSK_UNIT) - OSK_SPACING
            u += kw
            if key == "{gap}":
                continue
            top = y + OSK_MARGIN + r * OSK_ROW; kh = OSK_ROW - OSK_SPACING
            label = names.get(key, key)
            on = (held is not None and held == label) or (key == "{shift}" and shift != "off")
            fg = WHITE if on else BLACK
            c.rect(left, top, right - left, kh, fill=BLACK if on else WHITE)
            c.ctext(left, top, right - left, kh, label, fg, 16 if len(label) == 1 else 12)
            if key == "{shift}" and shift == "locked":
                bw = min(20, right - left); c.rect(left + (right - left - bw) // 2, top + kh - 7, bw, 2, fill=fg, outline=None)
            centers.setdefault(label, ((left + right) // 2, top + kh // 2))
    c.rect(x, y, w, h, fill=None)
    return lambda label: centers[label]


def _osk_form(c, name="", focus="name", follow=True):
    """The Showcase page's Name field and its label at the top of a frame, focused or not."""
    c.text(10, 12, "Name")
    c.field(70, 10, 240, name, caret=len(name) if focus == "name" else None, placeholder="Jane Doe", focused=focus == "name")


@xw("7.12")
def onscreen_keyboard():
    W, H = 576, 254
    a = C(W, H); _osk_form(a); _osk(a, 10, 50)
    b = C(W, H); _osk_form(b); key = _osk(b, 10, 50, "shift", "once"); b.pointer(*key("Shift"))
    d = C(W, H); _osk_form(d, "J"); key = _osk(d, 10, 50, held="a"); d.pointer(*key("a"))
    e = C(W, H); _osk_form(e, "Ja"); key = _osk(e, 10, 50, "symbols"); e.pointer(*key("ABC"))
    f = C(W, H); f.text(10, 12, "Amount"); f.field(70, 10, 120, "70.5", caret=4, focused=True)
    key = _osk(f, 10, 50, "digits", held="5"); f.pointer(*key("5"))
    g = C(W, H); _osk_form(g, "Ja", focus=None); g.checkbox(10, 50, "Show the keyboard with the focus", "on", focused=True)
    return [("1. A text field takes the focus: the keyboard (following the focus) shows itself", a, None),
            ("2. Shift shows capitals for one key, inverted while on; tapped again, it locks", b, None),
            ("3. Released over J, it typed J into the field as a key would, and Shift went off; a is held", d, "KeyTapped(J)"),
            ("4. ?123 shows digits and punctuation; ABC comes back to the letters", e, None),
            ("5. The numeric keypad types into the Amount field", f, "KeyTapped(5)"),
            ("6. The focus moves to a check box: the keyboard hides itself", g, None)]


def _gauge(c, x, y, value, needle=None, lo=0, hi=100, warning=70, danger=90, label="", unit="", disabled=False):
    """A gauge at (x, y), of its default size: a round face with range bands (normal thin and green, warning thicker
    and amber, danger thickest and red), labelled ticks, a needle, the label and the value below the hub."""
    size = 172
    cx, cy = x + size // 2, y + size // 2
    r = (size - 1) // 2 - 4
    c.ellipse(cx - r, cy - r, 2 * r + 1, 2 * r + 1, fill=WHITE)

    def at(v, d):
        a = math.radians(-135 + 270 * (v - lo) / (hi - lo))
        return cx + d * math.sin(a), cy - d * math.cos(a)

    def band(a, b, width, color):
        if b <= a:
            return
        outer = r - 3
        start, end = (-225 + 270 * (v - lo) / (hi - lo) for v in (a, b))
        c.d.arc([(cx - outer) * S, (cy - outer) * S, (cx + outer + 1) * S - 1, (cy + outer + 1) * S - 1],
                start, end, fill=color, width=width * S)

    if warning is not None or danger is not None:
        first = warning if warning is not None else danger
        band(lo, first, 4, (46, 140, 70))
        if warning is not None:
            band(warning, danger if danger is not None else hi, 7, (214, 150, 0))
        if danger is not None:
            band(danger, hi, 10, (200, 40, 40))
    for n in range(26):
        v = lo + (hi - lo) * n / 25
        major = n % 5 == 0
        c.line(*at(v, r - 3), *at(v, r - (13 if major else 8)), BLACK if major else DARK)
        if major:
            tx, ty = at(v, r - 23)
            c.ctext(tx - 20, ty - 7, 40, 14, f"{v:g}", DARK, 10)
    if label:
        c.ctext(cx - 40, cy + 18, 80, 16, label, DARK, 11)
    c.ctext(cx - 40, cy + r - 34, 80, 18, f"{value:g} {unit}".strip(), BLACK, 13)
    c.line(cx, cy, *at(value if needle is None else needle, r - 32), BLACK, 3)
    c.ellipse(cx - 5, cy - 5, 11, 11, fill=BLACK)
    if disabled:
        c.dither(x + 4, y + 4, size - 8, size - 8, PANEL)


@xw("7.13")
def gauge():
    out = []
    for lab, value, kw, note in [
            ("1. Normal: a thin green range", 45, dict(label="Speed", unit="km/h"), None),
            ("2. Past the warning: the amber range", 78, dict(label="Speed", unit="km/h"), None),
            ("3. Past danger: the thick red range", 95, dict(label="Speed", unit="km/h"), None),
            ("4. Smoothing: the needle glides to 80", 80, dict(label="Speed", unit="km/h", needle=52), None),
            ("5. No ranges", 3.5, dict(lo=0, hi=10, warning=None, danger=None, label="Pressure", unit="bar"), None),
            ("6. Disabled", 45, dict(label="Speed", unit="km/h", disabled=True), None)]:
        c = C(200, 188); _gauge(c, 14, 8, value, **kw); out.append((lab, c, note))
    return out


def main():
    for key, fn in XW.items():
        storyboard(fn(), os.path.join(HERE, f"xw-{key}-1.png"))
        print("wrote", f"xw-{key}-1.png")


if __name__ == "__main__":
    main()
