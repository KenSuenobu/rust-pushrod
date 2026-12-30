#!/usr/bin/env python3
"""
Generates the widget mockups used by the roadmap issues (docs/mockups/*.png).

The mockups imitate how Pushrod draws today: flat fills, 1 px black borders,
Open Sans text, inverted colors when pressed/selected, and a 50% dither for
disabled widgets. Each image is a storyboard: numbered frames showing one
interaction step each, with the event emitted (if any) underneath.

Usage:  python3 docs/mockups/generate.py           (writes PNGs next to this file)
Needs:  Pillow  (pip install pillow)

To change a mockup, edit the frame functions below and re-run; keep frames
simple so they stay faithful to what Pushrod can draw.

Sample data must be fictional: no real names, e-mail addresses, places,
paths, or other personal information. Use placeholders such as "Jane Doe",
"jane.doe@example.com", "Anytown", and "/home/user" (see CONTRIBUTING.md).
"""
import os
from PIL import Image, ImageDraw, ImageFont

HERE = os.path.dirname(os.path.abspath(__file__))
FONT_PATH = os.path.join(HERE, "..", "..", "assets", "OpenSans-Regular.ttf")
S = 2                       # render scale (2x for crisp images)
BG = (255, 255, 255)        # window background
PANEL = (236, 236, 236)     # frame background (neutral gray)
BLACK, WHITE = (0, 0, 0), (255, 255, 255)
GRAY, MID, DARK = (200, 200, 200), (150, 150, 150), (90, 90, 90)
NOTE = (40, 90, 160)        # event annotations

_fonts = {}
def font(size=14):
    if size not in _fonts:
        _fonts[size] = ImageFont.truetype(FONT_PATH, size * S)
    return _fonts[size]


class C:
    """A frame canvas in logical pixels."""
    def __init__(self, w, h, bg=PANEL):
        self.w, self.h = w, h
        self.img = Image.new("RGB", (w * S, h * S), bg)
        self.d = ImageDraw.Draw(self.img)

    # ---- primitives -----------------------------------------------------
    def rect(self, x, y, w, h, fill=None, outline=BLACK, width=1):
        self.d.rectangle([x * S, y * S, (x + w) * S - 1, (y + h) * S - 1], fill=fill,
                         outline=outline, width=width * S if outline else 0)

    def line(self, x1, y1, x2, y2, color=BLACK, width=1):
        self.d.line([x1 * S, y1 * S, x2 * S, y2 * S], fill=color, width=width * S)

    def poly(self, pts, fill=BLACK, outline=None):
        self.d.polygon([(x * S, y * S) for x, y in pts], fill=fill, outline=outline)

    def ellipse(self, x, y, w, h, fill=None, outline=BLACK, width=1):
        self.d.ellipse([x * S, y * S, (x + w) * S - 1, (y + h) * S - 1], fill=fill, outline=outline, width=width * S)

    def tw(self, s, size=14):
        return self.d.textlength(s, font=font(size)) / S

    def text(self, x, y, s, color=BLACK, size=14, underline_index=None):
        self.d.text((x * S, y * S), s, fill=color, font=font(size))
        if underline_index is not None:
            pre = self.tw(s[:underline_index], size)
            cw = self.tw(s[underline_index], size)
            uy = y + size + 3
            self.line(pre + x, uy, x + pre + cw, uy, color)

    def ctext(self, x, y, w, h, s, color=BLACK, size=14, underline_index=None):
        tx = x + (w - self.tw(s, size)) / 2
        ty = y + (h - size * 1.36) / 2
        self.text(tx, ty, s, color, size, underline_index)

    def dither(self, x, y, w, h, color=(255, 255, 255)):
        for yy in range(y, y + h):
            for xx in range(x + (yy % 2), x + w, 2):
                self.d.rectangle([xx * S, yy * S, xx * S + S - 1, yy * S + S - 1], fill=color)

    def dotted(self, x, y, w, h, color=BLACK):
        for xx in range(x, x + w, 2):
            self.rect(xx, y, 1, 1, fill=color, outline=None); self.rect(xx, y + h - 1, 1, 1, fill=color, outline=None)
        for yy in range(y, y + h, 2):
            self.rect(x, yy, 1, 1, fill=color, outline=None); self.rect(x + w - 1, yy, 1, 1, fill=color, outline=None)

    def pointer(self, x, y):
        pts = [(x, y), (x, y + 16), (x + 4, y + 12), (x + 7, y + 19), (x + 9, y + 18), (x + 6, y + 11), (x + 11, y + 11)]
        self.poly(pts, fill=WHITE, outline=BLACK)
        self.d.line([(px * S, py * S) for px, py in pts + [pts[0]]], fill=BLACK, width=S)

    def ibeam(self, x, y):
        self.line(x, y, x, y + 16); self.line(x - 3, y, x + 3, y); self.line(x - 3, y + 16, x + 3, y + 16)

    def tri(self, x, y, size, direction, color=BLACK):
        s = size
        if direction == "up": pts = [(x, y + s), (x + s, y + s), (x + s / 2, y)]
        elif direction == "down": pts = [(x, y), (x + s, y), (x + s / 2, y + s)]
        elif direction == "left": pts = [(x + s, y), (x + s, y + s), (x, y + s / 2)]
        else: pts = [(x, y), (x, y + s), (x + s, y + s / 2)]
        self.poly(pts, fill=color)

    # ---- widgets (all drawn the way Pushrod paints) ----------------------
    def button(self, x, y, w, h, label, pressed=False, default=False, disabled=False, focused=False, mn=None):
        if default:
            self.rect(x - 3, y - 3, w + 6, h + 6, fill=None, outline=BLACK, width=2)
        bg, fg = (BLACK, WHITE) if pressed else (WHITE, BLACK)
        self.rect(x, y, w, h, fill=bg)
        self.ctext(x, y, w, h, label, fg, underline_index=mn)
        if focused: self.dotted(x + 2, y + 2, w - 4, h - 4, WHITE if pressed else BLACK)
        if disabled: self.dither(x, y, w, h, PANEL)

    def glyph(self, x, y, s, direction, pressed=False, disabled=False):
        self.rect(x, y, s, s, fill=BLACK if pressed else WHITE)
        self.tri(x + s * 0.3, y + s * 0.3, s * 0.4, direction, WHITE if pressed else BLACK)
        if disabled: self.dither(x, y, s, s, PANEL)

    def checkbox(self, x, y, label, state="off", pressed=False, disabled=False, focused=False, mn=None):
        self.rect(x, y + 3, 14, 14, fill=BLACK if pressed else WHITE)
        c = WHITE if pressed else BLACK
        if state == "on":
            self.line(x + 3, y + 10, x + 6, y + 13, c, 2); self.line(x + 6, y + 13, x + 11, y + 6, c, 2)
        elif state == "mixed":
            self.line(x + 3, y + 10, x + 11, y + 10, c, 2)
        self.text(x + 21, y, label, underline_index=mn)
        if focused: self.dotted(x + 18, y, int(self.tw(label)) + 6, 21)
        if disabled: self.dither(x, y, int(self.tw(label)) + 24, 21, PANEL)

    def radio(self, x, y, label, on=False, pressed=False, disabled=False):
        self.ellipse(x, y + 3, 14, 14, fill=BLACK if pressed else WHITE)
        if on: self.ellipse(x + 4, y + 7, 6, 6, fill=WHITE if pressed else BLACK, outline=None)
        self.text(x + 21, y, label)
        if disabled: self.dither(x, y, int(self.tw(label)) + 24, 21, PANEL)

    def field(self, x, y, w, text="", caret=None, sel=None, placeholder="", disabled=False, focused=False, h=22):
        self.rect(x, y, w, h, fill=WHITE)
        tx = x + 4
        if sel:
            a, b = sel
            sx = tx + self.tw(text[:a]); sw = self.tw(text[a:b])
            self.rect(int(sx), y + 3, int(sw) + 1, h - 6, fill=BLACK, outline=None)
            self.text(tx, y + 1, text[:a]); self.text(sx, y + 1, text[a:b], WHITE); self.text(sx + sw, y + 1, text[b:])
        elif text:
            self.text(tx, y + 1, text)
        elif placeholder:
            self.text(tx, y + 1, placeholder, MID)
        if caret is not None:
            cx = tx + self.tw(text[:caret]); self.line(cx, y + 4, cx, y + h - 4)
        if focused: self.rect(x - 2, y - 2, w + 4, h + 4, outline=BLACK, width=1)
        if disabled: self.dither(x, y, w, h, PANEL)

    def labeled(self, x, y, label, lw=60):
        self.text(x, y + 1, label)
        return x + lw

    def scrollbar(self, x, y, length, vertical=True, pos=0.0, size=0.3, pressed=None, thick=16):
        if vertical:
            self.rect(x, y, thick, length, fill=WHITE)
            self.glyph(x, y, thick, "up", pressed == "up"); self.glyph(x, y + length - thick, thick, "down", pressed == "down")
            track = length - 2 * thick; th = max(10, int(track * size)); ty = y + thick + int((track - th) * pos)
            self.rect(x + 2, ty, thick - 4, th, fill=GRAY if pressed != "thumb" else DARK)
        else:
            self.rect(x, y, length, thick, fill=WHITE)
            self.glyph(x, y, thick, "left", pressed == "left"); self.glyph(x + length - thick, y, thick, "right", pressed == "right")
            track = length - 2 * thick; tw = max(10, int(track * size)); tx = x + thick + int((track - tw) * pos)
            self.rect(tx, y + 2, tw, thick - 4, fill=GRAY)

    def slider(self, x, y, w, frac, ticks=0, disabled=False, value=None, focused=False):
        self.line(x, y + 10, x + w, y + 10, BLACK, 2)
        if ticks:
            for t in range(ticks + 1):
                tx = x + w * t / ticks; self.line(tx, y + 15, tx, y + 19)
        kx = x + int(w * frac) - 6
        self.rect(kx, y + 1, 12, 18, fill=WHITE)
        if value is not None: self.text(x + w + 10, y, str(value))
        if focused: self.dotted(x - 4, y - 3, w + 8, 26)
        if disabled: self.dither(x - 6, y, w + 50, 22, PANEL)

    def progress(self, x, y, w, frac=None, busy_at=None, h=16):
        self.rect(x, y, w, h, fill=WHITE)
        if frac: self.rect(x + 2, y + 2, int((w - 4) * frac), h - 4, fill=BLACK, outline=None)
        if busy_at is not None: self.rect(x + 2 + int((w - 44) * busy_at), y + 2, 40, h - 4, fill=BLACK, outline=None)

    def listbox(self, x, y, w, rows, selected=(), row_h=20, scroll=True, focus_row=None):
        h = row_h * len(rows) + 2
        self.rect(x, y, w, h, fill=WHITE)
        inner = w - (16 if scroll else 0)
        for n, r in enumerate(rows):
            ry = y + 1 + n * row_h
            if n in selected:
                self.rect(x + 1, ry, inner - 2, row_h, fill=BLACK, outline=None); self.text(x + 6, ry, r, WHITE)
            else:
                self.text(x + 6, ry, r)
            if focus_row == n: self.dotted(x + 2, ry + 1, inner - 4, row_h - 2, WHITE if n in selected else BLACK)
        if scroll: self.scrollbar(x + w - 16, y, h, True, 0.0, 0.5)
        return h

    def menu(self, x, y, w, items, hover=None):
        """items: list of (label, shortcut, flags) flags in {'sep','disabled','sub','check'}"""
        h = sum(9 if "sep" in f else 22 for _, _, f in items) + 4
        self.rect(x, y, w, h, fill=WHITE)
        cy = y + 2
        for n, (label, sc, f) in enumerate(items):
            if "sep" in f:
                self.line(x + 4, cy + 4, x + w - 5, cy + 4, MID); cy += 9; continue
            hot = n == hover
            if hot: self.rect(x + 1, cy, w - 2, 22, fill=BLACK, outline=None)
            col = WHITE if hot else (MID if "disabled" in f else BLACK)
            if "check" in f: self.text(x + 6, cy + 1, "✓", col)
            self.text(x + 22, cy + 1, label, col)
            if sc: self.text(x + w - 8 - self.tw(sc), cy + 1, sc, col)
            if "sub" in f: self.tri(x + w - 14, cy + 7, 8, "right", col)
            cy += 22
        return h

    def group(self, x, y, w, h, title):
        self.rect(x, y + 9, w, h - 9, fill=None)
        tw = self.tw(title)
        self.rect(x + 8, y, int(tw) + 8, 19, fill=PANEL, outline=None)
        self.text(x + 12, y, title)

    def tooltip(self, x, y, s):
        w = int(self.tw(s, 12)) + 12
        self.rect(x, y, w, 20, fill=(255, 255, 225)); self.text(x + 6, y + 2, s, size=12)

    def window(self, x, y, w, h, title=None):
        self.rect(x, y, w, h, fill=PANEL)
        if title:
            self.rect(x, y, w, 24, fill=WHITE); self.ctext(x, y, w, 24, title)


# ---- storyboard composition ------------------------------------------------
def storyboard(frames, path, cols=None, max_w=1180):
    """frames: list of (label, canvas, note). Lays frames left-to-right, wrapping."""
    pad, label_h, note_h = 14, 24, 22
    has_note = any(f[2] for f in frames)
    probe = ImageDraw.Draw(Image.new("RGB", (1, 1)))
    def colw(f):
        lw = probe.textlength(f[0], font=font(13)) / S
        nw = probe.textlength("\u2192 " + f[2], font=font(12)) / S if f[2] else 0
        return int(max(f[1].w, lw, nw)) + 2
    rows, row, row_w = [], [], pad
    for f in frames:
        fw = colw(f) + pad
        if row and ((cols and len(row) >= cols) or (not cols and row_w + fw > max_w)):
            rows.append(row); row, row_w = [], pad
        row.append(f); row_w += fw
    if row: rows.append(row)
    W = max(sum(colw(f) + pad for f in r) + pad for r in rows)
    H = pad + sum(label_h + max(f[1].h for f in r) + (note_h if has_note else 0) + pad for r in rows)
    out = Image.new("RGB", (W * S, H * S), BG)
    d = ImageDraw.Draw(out)
    y = pad
    for r in rows:
        x = pad; rh = max(f[1].h for f in r)
        for label, cv, note in r:
            d.text((x * S, y * S), label, fill=DARK, font=font(13))
            out.paste(cv.img, (x * S, (y + label_h) * S))
            d.rectangle([x * S - 1, (y + label_h) * S - 1, (x + cv.w) * S, (y + label_h + cv.h) * S], outline=GRAY, width=S)
            if note:
                d.text((x * S, (y + label_h + cv.h + 4) * S), "→ " + note, fill=NOTE, font=font(12))
            x += colw((label, cv, note)) + pad
        y += label_h + rh + (note_h if has_note else 0) + pad
    out.save(path, optimize=True)


# ============================================================================
# Storyboards, keyed by roadmap issue (e.g. "2.4") and step-set index.
# ============================================================================
SB = {}
def sb(key, n=1):
    def deco(fn):
        SB[f"{key}-{n}"] = fn
        return fn
    return deco


@sb("1.1")
def states():
    out = []
    for label, kw in [("Normal", {}), ("Pressed", dict(pressed=True)), ("Disabled", dict(disabled=True)),
                      ("Focused", dict(focused=True)), ("Hovered", {})]:
        c = C(120, 56); c.button(20, 16, 80, 24, "OK", **kw)
        if label == "Hovered": c.pointer(84, 28)
        out.append((label, c, None))
    c = C(150, 56); c.checkbox(14, 18, "Mixed", "mixed"); out.append(("Indeterminate", c, None))
    return out


@sb("1.12")
def mnemonics():
    c = C(330, 70); c.button(14, 14, 90, 26, "Save", mn=0); c.button(116, 14, 90, 26, "Cancel", mn=0)
    c2 = C(330, 70); c2.text(14, 22, "Name:", underline_index=0); c2.field(70, 20, 200)
    c3 = C(330, 70); c3.text(14, 22, "Name:", underline_index=0); c3.field(70, 20, 200, "", caret=0, focused=True)
    return [("Buttons with mnemonics", c, "Alt+S clicks Save, Alt+C clicks Cancel"),
            ("Label with mnemonic", c2, None), ("Alt+N pressed", c3, "FocusGained on the field")]


@sb("2.1")
def boxed_label():
    out = []
    for lab, dis in [("Normal", False), ("Disabled", True)]:
        c = C(230, 60); c.rect(20, 16, 190, 28, fill=WHITE); c.ctext(20, 16, 190, 28, "Boxed caption")
        if dis: c.dither(20, 16, 190, 28, PANEL)
        out.append((lab, c, None))
    return out


@sb("2.2")
def glyph_buttons():
    out = []
    for lab, kw, note in [("1. Idle", {}, None), ("2. Pressed", dict(pressed=True), "Clicked (fires on press)"),
                          ("3. Held", dict(pressed=True), "Clicked repeats every 100 ms"), ("4. Released", {}, None),
                          ("5. Disabled", dict(disabled=True), None)]:
        c = C(90, 60); c.glyph(33, 18, 24, "up", **kw)
        if lab != "5. Disabled": c.pointer(52, 36)
        out.append((lab, c, note))
    return out


@sb("2.3", 1)
def push_button():
    out = []
    for lab, pressed, px, note in [("1. Idle", False, 104, None), ("2. Pressed", True, 104, None),
                                   ("3. Dragged out", False, 150, "released early: no click"), ("4. Released inside", False, 104, "Clicked")]:
        c = C(170, 60); c.button(20, 18, 100, 26, "Cancel", pressed=pressed); c.pointer(px, 30); out.append((lab, c, note))
    return out

@sb("2.3", 2)
def default_button():
    c = C(250, 64); c.button(22, 20, 96, 26, "OK", default=True); c.button(134, 20, 96, 26, "Cancel")
    return [("Default button (Return) and cancel button (Escape)", c, None)]

@sb("2.3", 3)
def toggle_button():
    out = []
    for lab, p, note in [("1. Off", False, None), ("2. Clicked: stays pressed", True, "Toggled(true)"), ("3. Clicked again", False, "Toggled(false)")]:
        c = C(170, 60); c.button(35, 18, 100, 26, "Bold", pressed=p); out.append((lab, c, note))
    return out


@sb("2.4")
def checkbox():
    frames = [("1. Unchecked", dict(state="off"), None), ("2. Pressed", dict(state="off", pressed=True), None),
              ("3. Checked", dict(state="on"), "Toggled(true)"), ("4. Indeterminate", dict(state="mixed"), None),
              ("5. Focused", dict(state="on", focused=True), None), ("6. Disabled", dict(state="on", disabled=True), None)]
    out = []
    for lab, kw, note in frames:
        c = C(160, 50); c.checkbox(14, 14, "Send email", **kw); out.append((lab, c, note))
    return out


@sb("2.5")
def radios():
    out = []
    for lab, on, pressed, note in [("1. Medium checked", 1, None, None), ("2. Pressing Large", 1, 2, None),
                                   ("3. Released", 2, None, "Toggled: Large on, Medium off")]:
        c = C(170, 96)
        for n, t in enumerate(["Small", "Medium", "Large"]):
            c.radio(16, 12 + n * 26, t, on=(n == on), pressed=(n == pressed))
        out.append((lab, c, note))
    return out


@sb("2.6", 1)
def text_field():
    steps = [("1. Empty", dict(text="", placeholder="Your name"), None),
             ("2. Focused", dict(text="", caret=0, focused=True), None),
             ("3. Typing", dict(text="Jane", caret=4, focused=True), "TextChanged"),
             ("4. Selection", dict(text="Jane", sel=(1, 4), focused=True), None),
             ("5. Invalid key rejected", dict(text="Jane", caret=4, focused=True), "no change"),
             ("6. Disabled", dict(text="Jane", disabled=True), None)]
    out = []
    for lab, kw, note in steps:
        c = C(250, 56); x = c.labeled(12, 17, "Name:", 54); c.field(x, 17, 170, **kw); out.append((lab, c, note))
    return out

@sb("2.6", 2)
def masked_field():
    a = C(250, 56); x = a.labeled(12, 17, "Date:", 48); a.field(x, 17, 120, "__/__/____", caret=0, focused=True)
    b = C(250, 56); x = b.labeled(12, 17, "Date:", 48); b.field(x, 17, 120, "11/24/____", caret=5, focused=True)
    return [("Mask 99/99/9999", a, None), ("After typing 1 1 2 4", b, "TextChanged")]


def _picture(c, x, y, w, h):
    c.rect(x, y, w, h, fill=(120, 160, 200), outline=None)
    c.poly([(x, y + h), (x + w * 0.4, y + h * 0.45), (x + w * 0.7, y + h), ], fill=(70, 120, 70))
    c.ellipse(x + w * 0.65, y + h * 0.15, w * 0.18, w * 0.18, fill=(240, 210, 90), outline=None)

@sb("2.7")
def images():
    out = []
    for lab in ["Center", "Stretch", "Fit (keep aspect)", "Tile", "Missing file"]:
        c = C(150, 110); c.rect(15, 15, 120, 80, fill=WHITE)
        if lab == "Center": _picture(c, 50, 35, 50, 40)
        elif lab == "Stretch": _picture(c, 16, 16, 118, 78)
        elif lab.startswith("Fit"): _picture(c, 25, 16, 100, 78)
        elif lab == "Tile":
            for ty in range(16, 94, 26):
                for tx in range(16, 134, 30): _picture(c, tx, ty, min(29, 134 - tx), min(25, 94 - ty))
        else:
            c.line(15, 15, 134, 94); c.line(134, 15, 15, 94)
        out.append((lab, c, None))
    return out


def _icon(c, x, y, caption, selected):
    c.rect(x + 14, y, 40, 30, fill=WHITE); c.rect(x + 20, y + 6, 28, 12, fill=GRAY)
    tw = c.tw(caption)
    if selected: c.rect(int(x + 34 - tw / 2 - 3), y + 34, int(tw) + 6, 20, fill=BLACK, outline=None)
    c.text(x + 34 - tw / 2, y + 34, caption, WHITE if selected else BLACK)

@sb("2.8")
def icons():
    out = []
    for lab, sel, note in [("1. Idle", False, None), ("2. Selected", True, "Clicked"), ("3. Double-clicked", True, "Activated")]:
        c = C(120, 80); _icon(c, 26, 10, "Disk A", sel); out.append((lab, c, note))
    return out


@sb("2.9", 1)
def alert():
    from PIL import ImageFilter
    c = C(440, 190, bg=WHITE)
    # the window behind the dialog: menu bar, a list, and a form
    c.rect(0, 0, 440, 22, fill=WHITE); c.text(8, 2, "File   Edit   View", BLACK, 13)
    c.listbox(10, 32, 150, ["report.txt", "notes.md", "budget.csv", "photo.png", "todo.txt"], selected=(0,))
    c.text(176, 36, "Name:", BLACK, 13); c.field(226, 34, 200, "report.txt")
    c.text(176, 70, "Size:", BLACK, 13); c.field(226, 68, 200, "12 KB")
    c.button(336, 150, 90, 26, "Open")
    # darkened and softened once, on the GPU, when the dialog opens (ModalStyle default: shade 64, blur 2)
    from generate import S as _S
    c.img = c.img.filter(ImageFilter.GaussianBlur(2 * _S))
    shade = Image.new("RGB", c.img.size, (0, 0, 0)); c.img = Image.blend(c.img, shade, 64 / 255); c.d = ImageDraw.Draw(c.img)
    # the dialog, with GEM's outlined frame: border, 2-pixel white gap, outline
    x, y, w, h = 40, 24, 360, 140
    c.rect(x - 4, y - 4, w + 8, h + 8, fill=None, outline=BLACK); c.rect(x - 3, y - 3, w + 6, h + 6, fill=None, outline=WHITE, width=2)
    c.window(x, y, w, h)
    c.poly([(70, 74), (94, 74), (82, 52)], fill=(250, 200, 0), outline=BLACK); c.text(79, 56, "!", BLACK, 13)
    c.text(110, 46, "Delete \"report.txt\"?"); c.text(110, 68, "This cannot be undone.", DARK, 13)
    c.button(196, 122, 90, 26, "Delete", default=True); c.button(298, 122, 90, 26, "Cancel")
    return [("Alert open: the window behind is darkened and softened; the dialog has GEM's outlined frame", c, "Return = Delete (default), Escape = Cancel")]


@sb("2.10")
def custom_paint():
    c = C(240, 110); c.rect(15, 15, 210, 80, fill=WHITE)
    for n, v in enumerate([30, 55, 20, 65, 45, 70, 35]):
        c.rect(28 + n * 27, 90 - v, 18, v, fill=BLACK, outline=None)
    return [("Drawn entirely by the application's closure", c, None)]


def _menubar(c, x, y, w, open_title=None):
    c.rect(x, y, w, 24, fill=WHITE)
    tx = x + 8
    for t in ["File", "Edit", "View"]:
        tw = c.tw(t)
        if t == open_title: c.rect(int(tx - 5), y + 1, int(tw) + 10, 22, fill=BLACK, outline=None)
        c.text(tx, y + 2, t, WHITE if t == open_title else BLACK); tx += tw + 20

MENU_ITEMS = [("New", "Ctrl+N", ""), ("Open...", "Ctrl+O", ""), ("", "", "sep"), ("Save", "Ctrl+S", ""),
              ("Revert", "", "disabled"), ("Recent", "", "sub"), ("", "", "sep"), ("Quit", "Ctrl+Q", "")]

@sb("2.11")
def menus():
    a = C(300, 70); _menubar(a, 10, 14, 280)
    b = C(300, 240); _menubar(b, 10, 14, 280, "File"); b.menu(13, 38, 170, MENU_ITEMS)
    d = C(300, 240); _menubar(d, 10, 14, 280, "File"); d.menu(13, 38, 170, MENU_ITEMS, hover=3); d.pointer(90, 112)
    return [("1. Menu bar", a, None), ("2. File opened", b, None), ("3. Hovering Save", d, "release: Triggered(save)")]


@sb("2.12")
def file_chooser():
    c = C(470, 330); c.window(10, 10, 450, 310, "Open")
    x = c.labeled(26, 46, "Folder:", 62); c.field(x, 44, 360, "/home/user/projects")
    x = c.labeled(26, 76, "Filter:", 62); c.field(x, 74, 120, "*.rs")
    c.listbox(26, 108, 418, ["..", "src/", "main.rs", "lib.rs", "build.rs", "README.md"], selected={2})
    x = c.labeled(26, 240, "Name:", 62); c.field(x, 238, 360, "main.rs")
    c.button(250, 280, 90, 26, "Open", default=True); c.button(354, 280, 90, 26, "Cancel")
    return [("Pushrod-drawn file chooser (never the OS dialog)", c, None)]


@sb("2.13")
def tooltips():
    a = C(220, 90); a.button(20, 20, 70, 26, "Save"); a.pointer(78, 34)
    b = C(220, 90); b.button(20, 20, 70, 26, "Save"); b.pointer(78, 34); b.tooltip(60, 58, "Save the current file")
    d = C(220, 90); d.button(20, 20, 70, 26, "Save"); d.pointer(140, 40)
    return [("1. Pointer rests", a, None), ("2. After 600 ms", b, None), ("3. Pointer moves", d, "tooltip hidden")]


@sb("2.14")
def separators():
    c = C(300, 110)
    x = c.labeled(14, 14, "Name:", 70); c.field(x, 12, 140)
    c.line(14, 50, 230, 50, MID); c.line(14, 51, 230, 51, WHITE)
    x = c.labeled(14, 66, "Address:", 70); c.field(x, 64, 140)
    c.line(260, 12, 260, 90, MID); c.line(261, 12, 261, 90, WHITE)
    return [("Horizontal and vertical separators", c, None)]


def _toolbar(c, x, y):
    c.rect(x, y, 420, 36, fill=WHITE)
    bx = x + 6
    for lab, kw in [("New", {}), ("Open", {}), ("Save", {}), ("|", {}), ("B", dict(pressed=True)), ("I", {}), ("|", {}), ("Paste", dict(disabled=True))]:
        if lab == "|": c.line(bx + 2, y + 6, bx + 2, y + 30, MID); bx += 8; continue
        w = int(c.tw(lab)) + 18
        c.button(bx, y + 5, w, 26, lab, **kw); bx += w + 6

@sb("2.15")
def toolbar():
    c = C(450, 60); _toolbar(c, 14, 12)
    return [("Toolbar: Bold toggled on, Paste disabled", c, "Triggered(action) on click")]


@sb("2.16")
def statusbar():
    c = C(480, 50); c.rect(10, 14, 460, 24, fill=WHITE); c.text(18, 16, "Saved report.txt")
    c.line(360, 14, 360, 37); c.text(372, 16, "Ln 12, Col 4")
    return [("Status bar: message area and a permanent field", c, None)]


def _switch(c, x, y, on, disabled=False):
    c.rect(x, y, 50, 22, fill=BLACK if on else WHITE)
    kx = x + 28 if on else x + 2
    c.rect(kx, y + 2, 20, 18, fill=WHITE)
    if disabled: c.dither(x, y, 50, 22, PANEL)

@sb("2.17")
def switch():
    out = []
    for lab, on, dis, note in [("Off", False, False, None), ("On", True, False, "Toggled(true)"), ("Disabled", True, True, None)]:
        c = C(150, 50); c.text(12, 14, "Wi-Fi"); _switch(c, 70, 14, on, dis); out.append((lab, c, note))
    return out


@sb("2.18")
def text_area():
    c = C(360, 120); c.rect(14, 12, 320, 96, fill=WHITE); c.scrollbar(334, 12, 96, True, 0.0, 0.4)
    c.text(20, 16, "Dear Customer,"); c.text(20, 36, "Thanks for the ")
    sx = 20 + c.tw("Thanks for the "); sel = "quick update"
    c.rect(int(sx), 39, int(c.tw(sel)) + 1, 17, fill=BLACK, outline=None); c.text(sx, 36, sel, WHITE)
    c.text(20, 56, "on the release."); c.line(20 + c.tw("on the release."), 59, 20 + c.tw("on the release."), 74)
    return [("Editing with a selection", c, "TextChanged on each edit")]


@sb("2.19")
def context_menu():
    c = C(300, 190)
    c.listbox(14, 12, 170, ["Apples", "Bananas", "Cherries", "Dates"], selected={2}, scroll=False)
    c.menu(110, 66, 130, [("Cut", "", ""), ("Copy", "", ""), ("", "", "sep"), ("Delete", "", "")], hover=1)
    c.pointer(104, 58)
    return [("Right-click on a list row", c, "ContextMenuRequested; then Triggered(copy)")]


@sb("2.20")
def message_bar():
    c = C(560, 60); c.rect(10, 14, 540, 32, fill=(255, 245, 200))
    c.ellipse(20, 21, 18, 18, fill=WHITE); c.ctext(20, 21, 18, 18, "i", size=12)
    c.text(48, 19, "Connection lost. Retrying in 5 s.")
    c.button(390, 18, 100, 24, "Retry now"); c.button(500, 18, 40, 24, "x")
    return [("Message bar with an action", c, "Clicked on Retry now or the close box")]


@sb("3.1", 1)
def scrollbar_v():
    out = []
    for lab, pos, pressed, note in [("1. Idle", 0.0, None, None), ("2. Track clicked below", 0.45, None, "ValueChanged (page down)"),
                                    ("3. Thumb dragged", 0.7, "thumb", "ValueChanged"), ("4. Down arrow held", 0.85, "down", "ValueChanged (repeating)")]:
        c = C(110, 190); c.scrollbar(46, 12, 166, True, pos, 0.3, pressed); out.append((lab, c, note))
    return out

@sb("3.1", 2)
def scrollbar_h():
    c = C(320, 44); c.scrollbar(14, 14, 290, False, 0.1, 0.3)
    return [("Horizontal", c, None)]


@sb("3.2")
def sliders():
    out = []
    for lab, f, v, t, dis, foc, note in [("1. Idle", 0.4, 40, 0, False, False, None), ("2. Dragging", 0.75, 75, 0, False, False, "ValueChanged (continuous)"),
                                         ("3. Ticks with snap", 0.5, 50, 6, False, False, None), ("4. Focused", 0.5, 50, 0, False, True, "arrow keys adjust"),
                                         ("5. Disabled", 0.4, 40, 0, True, False, None)]:
        c = C(270, 50); c.text(12, 14, "Volume"); c.slider(80, 14, 140, f, t, dis, v, foc); out.append((lab, c, note))
    return out


@sb("3.3")
def group_box():
    c = C(220, 130); c.group(12, 10, 190, 110, "Size")
    for n, t in enumerate(["Small", "Medium", "Large"]): c.radio(28, 36 + n * 26, t, on=(n == 1))
    return [("Group box", c, None)]


def _choice(c, x, y, w, text, cycle=False):
    c.rect(x, y, w, 24, fill=WHITE); c.rect(x + 2, y + 2, w - 4, 20, outline=GRAY)
    if cycle:
        c.ellipse(x + 8, y + 6, 12, 12); c.text(x + 28, y + 2, text)
    else:
        c.text(x + 8, y + 2, text); c.tri(x + w - 18, y + 9, 9, "down")

@sb("3.6", 1)
def choice_popup():
    a = C(230, 130); a.text(12, 16, "Size:"); _choice(a, 60, 14, 140, "Medium")
    b = C(230, 130); b.text(12, 16, "Size:"); b.menu(60, -8 + 14, 140, [("Small", "", ""), ("Medium", "", ""), ("Large", "", "")], hover=1); b.pointer(120, 32)
    d = C(230, 130); d.text(12, 16, "Size:"); _choice(d, 60, 14, 140, "Large")
    return [("1. Closed", a, None), ("2. Open: current item under the pointer", b, None), ("3. Large chosen", d, "SelectionChanged")]

@sb("3.6", 2)
def choice_cycle():
    out = []
    for n, t in enumerate(["Left", "Center", "Right", "Left"]):
        c = C(190, 50); c.text(12, 14, "Align:"); _choice(c, 64, 12, 110, t, cycle=True)
        out.append((f"{n + 1}. " + ("Start" if n == 0 else "Click"), c, None if n == 0 else "SelectionChanged"))
    return out


@sb("3.10")
def expander():
    a = C(260, 110); a.tri(14, 16, 9, "right"); a.text(30, 10, "Advanced options")
    b = C(260, 110); b.tri(13, 17, 10, "down"); b.text(30, 10, "Advanced options")
    b.checkbox(30, 40, "Verbose logging", "on"); x = b.labeled(30, 72, "Retries:", 64); b.field(x, 70, 50, "3")
    return [("Collapsed", a, None), ("Expanded", b, "Toggled(true)")]


# Moved to pushrod-extra-widgets (generate_extra_widgets.py)
def date_picker():
    c = C(280, 250); x = c.labeled(12, 14, "Due:", 40); c.field(x, 12, 120, "11/24/2026"); c.glyph(x + 122, 12, 22, "down", pressed=True)
    c.rect(52, 40, 214, 196, fill=WHITE); c.tri(62, 50, 9, "left"); c.ctext(52, 42, 214, 22, "November 2026"); c.tri(246, 50, 9, "right")
    for n, d in enumerate(["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"]): c.text(60 + n * 29, 68, d, DARK, 12)
    day = 1
    for row in range(5):
        for col in range(7):
            if day > 30: break
            dx, dy = 60 + col * 29, 90 + row * 28
            if day == 24: c.rect(dx - 4, dy - 2, 26, 24, fill=BLACK, outline=None); c.text(dx, dy, str(day), WHITE, 13)
            else: c.text(dx, dy, str(day), BLACK, 13)
            day += 1
    return [("Calendar open, 24 highlighted", c, "ValueChanged when a day is chosen")]


@sb("4.1")
def progress():
    out = []
    for lab, kw in [("0%", dict(frac=0)), ("40%", dict(frac=0.4)), ("Busy (moving block)", dict(busy_at=0.2)), ("Busy, later", dict(busy_at=0.7))]:
        c = C(240, 46); c.progress(14, 15, 210, **kw); out.append((lab, c, None))
    return out


def _spin(c, x, y, value, up=False, disabled=False):
    c.field(x, y, 60, str(value).rjust(4)); c.glyph(x + 60, y - 1, 12 + 0, "up", up); c.glyph(x + 60, y + 11, 12, "down")
    if disabled: c.dither(x, y - 1, 74, 24, PANEL)

@sb("4.2")
def spin_box():
    out = []
    for lab, v, up, dis, note in [("1. Idle", 3, False, False, None), ("2. Up arrow held", 7, True, False, "ValueChanged (repeating)"),
                                  ("3. Typed 99 (max 50)", 99, False, False, None), ("4. After Return", 50, False, False, "clamped; ValueChanged"),
                                  ("5. Disabled", 3, False, True, None)]:
        c = C(180, 50); x = c.labeled(12, 14, "Copies:", 62); _spin(c, x, 13, v, up, dis); out.append((lab, c, note))
    return out


def _tabs(c, x, y, w, h, tabs, active):
    tx = x
    for n, t in enumerate(tabs):
        tw = int(c.tw(t)) + 20
        c.rect(tx, y + (0 if n == active else 3), tw, 24 - (0 if n == active else 3), fill=PANEL if n == active else GRAY)
        c.ctext(tx, y, tw, 24, t)
        if n == active: ax, aw = tx, tw
        tx += tw - 1
    c.rect(x, y + 23, w, h - 23, fill=PANEL)
    c.line(ax + 1, y + 23, ax + aw - 2, y + 23, PANEL)

@sb("4.4")
def tab_view():
    a = C(330, 140); _tabs(a, 12, 10, 300, 120, ["General", "Advanced", "Network"], 0)
    x = a.labeled(26, 48, "Name:", 56); a.field(x, 46, 180); a.checkbox(26, 80, "Start at login", "on")
    b = C(330, 140); _tabs(b, 12, 10, 300, 120, ["General", "Advanced", "Network"], 1)
    b.text(26, 50, "Cache:"); b.slider(90, 50, 140, 0.5, value="128 MB")
    return [("1. General", a, None), ("2. Advanced clicked", b, "SelectionChanged")]


FRUIT = ["Apples", "Bananas", "Cherries", "Dates", "Elderberries"]

@sb("4.5")
def list_view():
    out = []
    for lab, sel, note in [("1. Idle", set(), None), ("2. Click selects", {1}, "SelectionChanged"),
                           ("3. Shift-click extends", {1, 2, 3}, "SelectionChanged"), ("4. Double-click", {2}, "Activated")]:
        c = C(200, 130); c.listbox(14, 12, 170, FRUIT, selected=sel); out.append((lab, c, note))
    return out


@sb("4.6")
def combo_box():
    a = C(250, 110); x = a.labeled(12, 14, "Font:", 46); a.field(x, 12, 150, "Helvetica"); a.glyph(x + 150, 12, 22, "down")
    b = C(250, 110); x = b.labeled(12, 14, "Font:", 46); b.field(x, 12, 150, "Co", caret=2, focused=True); b.glyph(x + 150, 12, 22, "down", True)
    b.listbox(x, 36, 172, ["Courier", "Courier New"], selected={0}, scroll=False)
    d = C(250, 110); x = d.labeled(12, 14, "Font:", 46); d.field(x, 12, 150, "Courier"); d.glyph(x + 150, 12, 22, "down")
    return [("1. Idle", a, None), ("2. Typing filters", b, "TextChanged"), ("3. Chosen", d, "SelectionChanged")]


@sb("4.9")
def table_view():
    c = C(460, 120); x0, y0 = 14, 12
    cols = [("Name", 190), ("Size", 90), ("Modified", 130)]
    c.rect(x0, y0, 430, 24, fill=WHITE); cx = x0
    for n, (t, w) in enumerate(cols):
        c.text(cx + 6, y0 + 2, t)
        if n == 1: c.tri(cx + w - 16, y0 + 9, 8, "down")
        c.line(cx + w, y0, cx + w, y0 + 88); cx += w
    rows = [("report.txt", "12 KB", "11/24/2026"), ("notes.md", "4 KB", "11/20/2026"), ("plan.pdf", "2 KB", "11/02/2026")]
    c.rect(x0, y0 + 24, 430, 64, fill=WHITE)
    for r, vals in enumerate(rows):
        ry = y0 + 25 + r * 21
        if r == 0: c.rect(x0 + 1, ry, 410, 21, fill=BLACK, outline=None)
        cx = x0
        for (t, w), v in zip(cols, vals):
            c.text(cx + 6, ry, v, WHITE if r == 0 else BLACK); cx += w
    c.scrollbar(x0 + 414, y0, 88, True, 0, 0.6)
    return [("Sorted by Size (descending)", c, "SortChanged when a header is clicked")]


CONTENT_ITEMS = [("Name:", 20, 20), ("Email:", 20, 60), ("Phone:", 20, 100), ("Address:", 20, 140), ("City:", 20, 180), ("Notes:", 20, 220)]

def _content(c, ox, oy, clip, scale=1.0):
    """Draw the fixed-size content (360 x 260, its own 0,0) at ox, oy, clipped to clip=(x, y, w, h)."""
    cx, cy, cw, ch = clip
    layer = C(360, 260, bg=WHITE)
    for label, x, y in CONTENT_ITEMS:
        layer.text(x, y + 2, label); layer.field(x + 80, y, 220, "")
    layer.text(6, 242, "0,0 is the content's own origin", MID, 11)
    crop = layer.img.crop(((cx - ox) * S, (cy - oy) * S, (cx - ox + cw) * S, (cy - oy + ch) * S))
    c.img.paste(crop, (cx * S, cy * S))
    c.rect(cx, cy, cw, ch, fill=None)

def _container(c, x, y, w, h, off_x, off_y):
    """A container at x, y with a w x h frame, showing content from offset (off_x, off_y)."""
    vw, vh = w - 16, h - 16
    _content(c, x - off_x, y - off_y, (x, y, vw, vh))
    c.scrollbar(x + vw, y, vh, True, off_y / max(1, 260 - vh), vh / 260)
    c.scrollbar(x, y + vh, vw, False, off_x / max(1, 360 - vw), vw / 360)
    c.rect(x + vw, y + vh, 16, 16, fill=GRAY)

@sb("5.3", 1)
def container_pan():
    a = C(270, 170); _container(a, 15, 15, 240, 140, 0, 0)
    b = C(270, 170); _container(b, 15, 15, 240, 140, 0, 110)
    d = C(270, 170); _container(d, 15, 15, 240, 140, 120, 110)
    return [("1. Viewport at the content's 0,0", a, None), ("2. Scrolled down", b, "ViewportChanged { offset: (0, 110) }"),
            ("3. Scrolled right", d, "ViewportChanged { offset: (120, 110) }")]

@sb("5.3", 2)
def container_resize_move():
    a = C(400, 300); _container(a, 15, 15, 240, 140, 0, 0)
    b = C(400, 300); _container(b, 15, 15, 376, 276, 0, 0)
    d = C(400, 300); _container(d, 145, 140, 240, 140, 0, 0)
    return [("1. Container 240 x 140", a, None), ("2. Resized to 376 x 276: more content visible, same content size", b, "ViewportChanged"),
            ("3. Moved: content positions unchanged", d, None)]


@sb("9.8")
def drag_drop():
    def base(c, highlight=False, dropped=False):
        c.listbox(14, 12, 130, ["Apples", "Bananas", "Cherries"], selected=set(), scroll=False)
        c.rect(200, 12, 140, 90, fill=WHITE, outline=BLACK, width=2 if highlight else 1)
        c.text(208, 16, "Basket", DARK)
        if dropped: c.text(214, 40, "Bananas")
    a = C(360, 120); base(a); a.rect(15, 33, 128, 20, fill=BLACK, outline=None); a.text(20, 32, "Bananas", WHITE); a.pointer(70, 40)
    b = C(360, 120); base(b, highlight=True); b.rect(230, 52, 80, 20, fill=WHITE, outline=MID); b.text(236, 51, "Bananas", DARK); b.pointer(270, 60)
    d = C(360, 120); base(d, dropped=True)
    return [("1. Drag starts", a, None), ("2. Over an accepting target", b, "target highlighted"), ("3. Dropped", d, "Dropped { payload }")]



def _alert_custom(c):
    c.rect(0, 0, 480, 170, fill=GRAY, outline=None); c.dither(0, 0, 480, 170, MID)
    c.window(30, 14, 420, 140)
    c.poly([(60, 64), (84, 64), (72, 42)], fill=(250, 200, 0), outline=BLACK); c.text(69, 46, "!", BLACK, 13)
    c.text(100, 34, "Delete \"report.txt\"?", (190, 0, 0), 16); c.text(100, 60, "This cannot be undone.", DARK, 13)
    c.button(52, 108, 80, 26, "Help")
    c.button(246, 108, 90, 26, "Delete", default=True); c.button(350, 108, 90, 26, "Cancel")

@sb("2.9", 3)
def alert_custom():
    c = C(480, 170); _alert_custom(c)
    return [("message part: red, larger font;  alert.add_button(\"Help\")", c, "Clicked on the Help part -> on_click(help_id)")]

@sb("5.2")
def composite_parts():
    c = C(480, 170); _alert_custom(c)
    for (x, y, w, h, name) in [(96, 32, 200, 24, "message"), (50, 106, 84, 30, "button:2"), (56, 38, 32, 30, "icon")]:
        c.dotted(x - 2, y - 2, w + 4, h + 4, (200, 0, 0))
    c.text(300, 36, "<- part \"message\"", (200, 0, 0), 12)
    c.text(140, 112, "<- part \"button:2\"", (200, 0, 0), 12)
    return [("Parts are real widgets: fetched by name, restyled, added", c, "parts(), part(\"message\"), add_button(..)")]


TREE = {(): ["Applications", "Library", "System", "Users"],
        ("Users",): ["user", "guest", "shared"],
        ("Users", "user"): ["Desktop", "Documents", "Music", "Projects"],
        ("Users", "user", "Projects"): ["notes-app", "pushrod", "sample-game"],
        ("Users", "user", "Projects", "pushrod"): ["Cargo.toml", "README.md", "src", "examples"]}
LEAVES = {"Cargo.toml", "README.md"}

def _browser(c, x, y, path, ncols_visible=3, colw=140, rows=5, offset=0):
    cols = [()] + [tuple(path[:n + 1]) for n in range(len(path))]
    cols = [p for p in cols if p in TREE]
    shown = cols[offset:offset + ncols_visible]
    total_w = colw * ncols_visible
    c.rect(x, y, total_w + 2, rows * 20 + 4, fill=WHITE)
    for n, p in enumerate(shown):
        cx = x + 1 + n * colw
        items = TREE[p]
        sel = path[len(p)] if len(p) < len(path) else None
        for r, it in enumerate(items[:rows]):
            ry = y + 2 + r * 20
            hot = it == sel
            if hot: c.rect(cx, ry, colw - 2, 20, fill=BLACK, outline=None)
            col = WHITE if hot else BLACK
            c.text(cx + 6, ry, it, col, 13)
            branch = tuple(list(p) + [it]) in TREE or (it not in LEAVES and it not in ("Desktop", "Music", "guest", "shared", "Library", "System", "Applications", "notes-app", "sample-game", "src", "examples"))
            if branch: c.tri(cx + colw - 14, ry + 6, 7, "right", col)
        if n < ncols_visible - 1: c.line(cx + colw - 1, y, cx + colw - 1, y + rows * 20 + 4, MID)
    return total_w

# Moved to pushrod-extra-widgets (generate_extra_widgets.py)
def browser_steps():
    out = []
    for lab, path, note in [("1. Root column", [], None),
                            ("2. 'Users' selected: column 1 appears", ["Users"], "SelectionChanged (path /Users)"),
                            ("3. 'user' selected: column 2 appears", ["Users", "user"], "SelectionChanged (path /Users/user)")]:
        c = C(450, 130); _browser(c, 14, 14, path); out.append((lab, c, note))
    return out

# Moved to pushrod-extra-widgets (generate_extra_widgets.py)
def browser_scroll():
    c = C(450, 150); _browser(c, 14, 14, ["Users", "user", "Projects", "pushrod"], offset=2)
    c.scrollbar(14, 122, 422, False, 1.0, 0.6)
    c2 = C(450, 150); _browser(c2, 14, 14, ["Users", "user", "Projects", "pushrod", "Cargo.toml"], offset=2)
    c2.scrollbar(14, 122, 422, False, 1.0, 0.6)
    return [("Deep path: scrolled to keep the newest column visible", c, None),
            ("Leaf 'Cargo.toml' selected (double-click or Return activates)", c2, "Activated")]


BLUE, DBLUE = (70, 130, 200), (30, 70, 140)

@sb("1.17", 1)
def state_styles():
    out = []
    for lab, bg, fg, ptr, note in [("Normal", WHITE, BLACK, None, None), ("Hovered (style: blue)", BLUE, WHITE, (116, 36), "PointerEntered -> on_hover(true)"),
                                   ("Pressed (style: dark blue)", DBLUE, WHITE, (116, 36), "PointerPressed -> on_press"),
                                   ("Released inside", BLUE, WHITE, (116, 36), "Clicked -> on_click"),
                                   ("Pointer left", WHITE, BLACK, (150, 50), "PointerExited -> on_hover(false)")]:
        c = C(170, 70); c.rect(30, 20, 100, 28, fill=bg); c.ctext(30, 20, 100, 28, "Save", fg)
        if ptr: c.pointer(*ptr)
        out.append((lab, c, note))
    return out

@sb("1.17", 2)
def drag_over_style():
    a = C(300, 110); a.rect(150, 20, 130, 70, fill=WHITE); a.text(158, 24, "Drop here", DARK)
    a.rect(20, 40, 80, 22, fill=WHITE); a.text(26, 40, "Bananas"); a.pointer(70, 50)
    b = C(300, 110); b.rect(150, 20, 130, 70, fill=(230, 240, 255), outline=BLUE, width=2); b.text(158, 24, "Drop here", DBLUE)
    b.rect(180, 50, 80, 22, fill=WHITE, outline=MID); b.text(186, 50, "Bananas", DARK); b.pointer(220, 60)
    return [("Normal", a, None), ("Drag over (style: light blue, blue border)", b, "DRAG_OVER state while a drag hovers")]


def _panel(c, x, y, title="Panel"):
    c.rect(x, y, 150, 90, fill=WHITE); c.rect(x, y, 150, 22, fill=GRAY); c.text(x + 8, y + 1, title)
    c.checkbox(x + 10, y + 32, "Option A", "on"); c.checkbox(x + 10, y + 58, "Option B")

@sb("10.1", 1)
def live_mode():
    out = []
    for n, (x, note) in enumerate([(20, None), (120, "repaint"), (220, "repaint")], 1):
        c = C(400, 130); _panel(c, x, 20); c.pointer(x + 70, 30); out.append((f"{n}. " + ("Drag starts" if n == 1 else "Dragging"), c, note))
    return out

@sb("10.1", 2)
def outline_mode():
    a = C(400, 130); _panel(a, 20, 20); a.pointer(90, 30)
    b = C(400, 130); _panel(b, 20, 20); b.dotted(150, 20, 150, 90); b.dotted(151, 21, 148, 88); b.pointer(220, 30)
    d = C(400, 130); _panel(d, 220, 20); d.pointer(290, 30)
    return [("1. Drag starts", a, None), ("2. Dragging: only the outline moves", b, "no content repaint"), ("3. Released: one repaint", d, "Moved")]


CJK_FONT = "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"   # any CJK-capable font works

def _cjk(size=14):
    key = ("cjk", size)
    if key not in _fonts:
        try:
            _fonts[key] = ImageFont.truetype(CJK_FONT, size * S)
        except OSError:
            _fonts[key] = font(size)
    return _fonts[key]

def _ime_field(c, x, y, committed, composing, sel=None, candidates=None, hot=0):
    c.rect(x, y, 230, 26, fill=WHITE); c.rect(x - 2, y - 2, 234, 30, outline=BLACK)
    tx = x + 4
    f = _cjk(14)
    c.d.text((tx * S, (y + 2) * S), committed, fill=BLACK, font=f)
    tx += c.d.textlength(committed, font=f) / S
    if composing:
        w = c.d.textlength(composing, font=f) / S
        if sel:
            a, b = sel
            sx = tx + c.d.textlength(composing[:a], font=f) / S; sw = c.d.textlength(composing[a:b], font=f) / S
            c.line(sx, y + 22, sx + sw, y + 22, BLACK, 2)
        c.d.text((tx * S, (y + 2) * S), composing, fill=BLACK, font=f)
        c.line(tx, y + 23, tx + w, y + 23, BLACK, 1)
        caret = tx + w
    else:
        caret = tx
    c.line(caret, y + 5, caret, y + 21)
    if candidates:
        cx0 = x + 4 + c.d.textlength(committed, font=f) / S
        c.rect(int(cx0), y + 32, 120, 22 * len(candidates) + 4, fill=WHITE)
        for n, cand in enumerate(candidates):
            cy = y + 34 + n * 22
            if n == hot: c.rect(int(cx0) + 1, cy, 118, 22, fill=BLACK, outline=None)
            c.d.text(((cx0 + 6) * S, (cy + 1) * S), f"{n + 1}  {cand}", fill=WHITE if n == hot else BLACK, font=_cjk(13))

@sb("1.19")
def ime():
    out = []
    a = C(312, 120); a.text(12, 18, "Name:"); _ime_field(a, 62, 16, "", "にほんご"); out.append(("1. Composing (underlined, not yet in the text)", a, "CompositionUpdated"))
    b = C(312, 150); b.text(12, 18, "Name:"); _ime_field(b, 62, 16, "", "日本語", sel=(0, 3), candidates=["日本語", "にほんご", "ニホンゴ"]); out.append(("2. Converting: candidates at the caret", b, None))
    d = C(312, 120); d.text(12, 18, "Name:"); _ime_field(d, 62, 16, "日本語", ""); out.append(("3. Committed", d, "TextEntered, TextChanged"))
    return out


def _guide(c, x, y, w, h):
    c.dotted(x, y, w, h, (60, 120, 200))

@sb("5.6")
def row_column():
    out = []
    for lab, W in [("Window 360 px wide", 360), ("Window 520 px wide (fields stretch, buttons stay right)", 520)]:
        c = C(W, 190); c.window(0, 0, W, 190, "Connect")
        fw = W - 40
        c.text(20, 36, "Server"); c.field(20, 58, fw, "pushrod.example.com")
        c.text(20, 88, "Port"); c.field(20, 110, fw, "8080")
        _guide(c, 14, 32, W - 28, 104)
        c.button(W - 196, 150, 84, 26, "Cancel"); c.button(W - 100, 150, 84, 26, "Connect", default=True)
        _guide(c, 14, 144, W - 28, 38); c.text(24, 156, "<- spacer ->", (60, 120, 200), 12)
        out.append((lab, c, None))
    return out

@sb("5.7")
def form_layout():
    rows = [("Name:", "Jane Doe"), ("Email address:", "jane.doe@example.com"), ("City:", "Anytown")]
    a = C(460, 170); a.window(0, 0, 460, 170, "Profile")
    lw = max(a.tw(r[0]) for r in rows)
    for n, (l, v) in enumerate(rows):
        y = 40 + n * 38
        a.text(20 + lw - a.tw(l), y + 2, l); a.field(int(32 + lw), y, int(460 - 52 - lw), v)
    a.line(int(26 + lw), 36, int(26 + lw), 150, (60, 120, 200))
    b = C(250, 250); b.window(0, 0, 250, 250, "Profile")
    for n, (l, v) in enumerate(rows):
        y = 34 + n * 66
        b.text(20, y, l); b.field(20, y + 24, 210, v)
    return [("Wide: labels right-aligned to the widest label", a, None), ("Narrow: labels move above fields", b, "LayoutChanged")]

@sb("5.8")
def grid_layout():
    out = []
    keys = [["7", "8", "9", "/"], ["4", "5", "6", "*"], ["1", "2", "3", "-"], ["0", None, ".", "+"]]
    for lab, W in [("Grid, 220 px", 220), ("Grid, 320 px (cells stretch)", 320)]:
        c = C(W, 230); c.field(12, 12, W - 24, "         42", h=28)
        cw = (W - 24 - 3 * 6) / 4
        for r, row in enumerate(keys):
            for col, k in enumerate(row):
                if k is None: continue
                x = 12 + col * (cw + 6); y = 52 + r * 42
                w = cw * 2 + 6 if k == "0" else cw
                c.button(int(x), y, int(w), 36, k)
        out.append((lab, c, None))
    return out

@sb("5.10")
def flow_layout():
    tags = ["rust", "gui", "sdl2", "atari", "retro", "widgets", "layout", "gpu"]
    out = []
    for lab, W in [("Wide", 420), ("Narrow (wraps)", 220)]:
        c = C(W, 120); x, y = 12, 14
        for t in tags:
            w = int(c.tw(t)) + 20
            if x + w > W - 12: x = 12; y += 32
            c.rect(x, y, w, 24, fill=WHITE); c.ctext(x, y, w, 24, t); x += w + 8
        out.append((lab, c, None))
    return out


import math

def _magnifier(c, x, y, color=DARK):
    c.ellipse(x, y, 10, 10, outline=color, width=1); c.line(x + 9, y + 9, x + 13, y + 13, color, 2)

def _clear_x(c, x, y, color=DARK):
    c.ellipse(x, y, 14, 14, fill=GRAY, outline=None)
    c.line(x + 4, y + 4, x + 10, y + 10, WHITE, 2); c.line(x + 10, y + 4, x + 4, y + 10, WHITE, 2)

def _eye(c, x, y, open_=True):
    c.ellipse(x, y + 2, 16, 10, outline=DARK)
    c.ellipse(x + 5, y + 4, 6, 6, fill=DARK if open_ else None, outline=DARK)
    if not open_: c.line(x, y + 12, x + 16, y, DARK, 1)

@sb("2.6", 3)
def field_accessories():
    a = C(300, 56); a.field(14, 16, 260, "", placeholder="      Search"); _magnifier(a, 20, 21)
    b = C(300, 56); b.field(14, 16, 260, "      widgets", caret=13, focused=True); _magnifier(b, 20, 21); _clear_x(b, 252, 20)
    d = C(300, 56); d.field(14, 16, 260, "", focused=True, placeholder="       Search"); _magnifier(d, 20, 21); d.line(40, 20, 40, 34)
    e = C(300, 56); x = e.labeled(10, 17, "Password:", 78); e.field(x, 16, 190, "•••••••"); _eye(e, x + 166, 21)
    f = C(300, 56); x = f.labeled(10, 17, "Password:", 78); f.field(x, 16, 190, "sample-pass"); _eye(f, x + 166, 21, open_=False)
    return [("1. Search field, empty", a, None), ("2. Typing: clear (×) appears", b, "TextChanged"),
            ("3. × clicked: text cleared", d, "TextChanged"), ("4. Password with reveal", e, None),
            ("5. Reveal clicked", f, "masking toggled")]


@sb("3.9")
def split_view():
    def frame(div, outline=None):
        c = C(470, 170); c.rect(14, 14, 442, 142, fill=WHITE)
        c.listbox(15, 15, div - 15, ["Inbox", "Drafts", "Sent", "Archive"], selected={0}, scroll=False)
        c.rect(div, 15, 6, 140, fill=GRAY, outline=None)
        for yy in (78, 84, 90): c.rect(div + 2, yy, 2, 2, fill=DARK, outline=None)
        c.text(div + 16, 22, "Subject: Weekly report", BLACK, 13); c.text(div + 16, 44, "From: jane.doe@example.com", DARK, 11)
        if outline: c.rect(outline, 15, 2, 140, fill=None, outline=BLACK); c.dotted(outline - 1, 15, 4, 140)
        return c
    a = frame(140); b = frame(140, outline=220); b.pointer(222, 80); d = frame(220)
    return [("1. Divider at 140 px", a, None), ("2. Dragging (outline mode shows a line)", b, None), ("3. Released at 220 px", d, "ValueChanged")]


def _img_icon(c, x, y, s=20, color=(70, 120, 180)):
    c.rect(x, y, s, s, fill=color, outline=None); c.poly([(x + 3, y + s - 3), (x + s / 2, y + 5), (x + s - 3, y + s - 3)], fill=WHITE)

@sb("2.21")
def image_button():
    out = []
    for lab, kind, kw in [("Image only", "only", {}), ("Image left", "left", {}), ("Image above", "above", {}),
                          ("Pressed", "left", dict(pressed=True)), ("Toggled", "only", dict(pressed=True)), ("Disabled", "left", dict(disabled=True))]:
        c = C(130, 80)
        if kind == "only":
            c.button(47, 22, 36, 36, "", pressed=kw.get("pressed", False)); _img_icon(c, 55, 30, 20, WHITE if kw.get("pressed") else (70, 120, 180))
        elif kind == "left":
            c.button(15, 25, 100, 30, "", **kw); _img_icon(c, 22, 30, 20, WHITE if kw.get("pressed") else (70, 120, 180))
            c.text(48, 29, "Upload", WHITE if kw.get("pressed") else BLACK)
            if kw.get("disabled"): c.dither(15, 25, 100, 30, PANEL)
        else:
            c.button(30, 10, 70, 60, ""); _img_icon(c, 55, 18, 20); c.ctext(30, 42, 70, 22, "Upload")
        out.append((lab, c, "Clicked" if lab == "Pressed" else ("Toggled(true)" if lab == "Toggled" else None)))
    return out


LINK = (30, 80, 170)
@sb("2.22")
def link_label():
    out = []
    for lab, color, ptr, focus, note in [("Normal", LINK, False, False, None), ("Hovered", LINK, True, False, None),
                                         ("Focused", LINK, False, True, "Return or Space activates"), ("Visited", (110, 60, 150), False, False, "Activated (opened)")]:
        c = C(190, 50); c.text(14, 14, "Learn more about Pushrod", color, 13)
        w = c.tw("Learn more about Pushrod", 13); c.line(14, 32, 14 + w, 32, color)
        if ptr:
            px, py = 70, 22; c.poly([(px + 4, py), (px + 7, py), (px + 7, py + 7), (px + 13, py + 7), (px + 13, py + 16), (px + 2, py + 16), (px, py + 10), (px + 4, py + 10)], fill=WHITE, outline=BLACK)
        if focus: c.dotted(10, 12, int(w) + 9, 24)
        out.append((lab, c, note))
    return out


def _dial(c, cx, cy, r, frac, disabled=False, focused=False, value=None, notches=11):
    c.ellipse(cx - r, cy - r, 2 * r, 2 * r, fill=WHITE)
    for n in range(notches):
        a = math.radians(225 - 270 * n / (notches - 1))
        c.line(cx + (r + 3) * math.cos(a), cy - (r + 3) * math.sin(a), cx + (r + 7) * math.cos(a), cy - (r + 7) * math.sin(a), DARK)
    a = math.radians(225 - 270 * frac)
    c.line(cx, cy, cx + (r - 5) * math.cos(a), cy - (r - 5) * math.sin(a), BLACK, 3)
    if value is not None: c.ctext(cx - 40, cy + r + 10, 80, 18, str(value), DARK, 12)
    if focused: c.dotted(cx - r - 10, cy - r - 10, 2 * r + 21, 2 * r + 21)
    if disabled: c.dither(cx - r - 8, cy - r - 8, 2 * r + 17, 2 * r + 17, PANEL)

# Moved to pushrod-extra-widgets (generate_extra_widgets.py)
def dial():
    out = []
    for lab, f, kw, ptr, note in [("Idle", 0.3, {}, None, None), ("Dragging up", 0.65, {}, (120, 30), "ValueChanged (continuous)"),
                                  ("Focused (arrows step)", 0.65, dict(focused=True), None, None), ("Disabled", 0.3, dict(disabled=True), None, None)]:
        c = C(150, 130); _dial(c, 75, 58, 34, f, value=f"Volume {int(f * 100)}", **kw)
        if ptr: c.pointer(*ptr)
        out.append((lab, c, note))
    return out


def _spinner(c, cx, cy, r, hot, static=False):
    if static:
        c.poly([(cx - 8, cy - 11), (cx + 8, cy - 11), (cx, cy)], fill=DARK); c.poly([(cx - 8, cy + 11), (cx + 8, cy + 11), (cx, cy)], fill=DARK)
        c.line(cx - 10, cy - 11, cx + 10, cy - 11, BLACK, 2); c.line(cx - 10, cy + 11, cx + 10, cy + 11, BLACK, 2); return
    for n in range(8):
        a = math.radians(90 - n * 45)
        col = BLACK if n == hot else (DARK if (n - hot) % 8 == 7 else GRAY)
        c.line(cx + r * 0.45 * math.cos(a), cy - r * 0.45 * math.sin(a), cx + r * math.cos(a), cy - r * math.sin(a), col, 3)

@sb("4.10")
def spinner():
    out = []
    for n, hot in enumerate([0, 1, 2]):
        c = C(190, 50); _spinner(c, 26, 25, 11, hot); c.text(46, 15, "Connecting…"); out.append((f"Running, frame {n + 1}", c, None))
    c = C(190, 50); c.text(46, 15, "Connected"); out.append(("Stopped (hidden)", c, None))
    c = C(190, 50); _spinner(c, 26, 25, 11, 0, static=True); c.text(46, 15, "Connecting…"); out.append(("Outline mode / vintage: static", c, None))
    return out


# ---- Chassis code editor (Epic 11) -------------------------------------------------------
_MONO = [os.path.join(HERE, "..", "..", "assets", "DejaVuSansMono.ttf"),
         "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
         "/usr/share/fonts/truetype/freefont/FreeMono.ttf"]
def mono(size=13):
    key = ("mono", size)
    if key not in _fonts:
        path = next((p for p in _MONO if os.path.exists(p)), FONT_PATH)
        _fonts[key] = ImageFont.truetype(path, size * S)
    return _fonts[key]

KW, STR, COM, NUM, FN_ = (30, 60, 140), (40, 110, 50), (120, 120, 120), (150, 60, 40), (90, 50, 120)
CODE = [
    [("// Generated by Chassis. Edit inside the function body only.", COM)],
    [("fn ", KW), ("on_save_clicked", FN_), ("(state: &", BLACK), ("mut ", KW), ("AppState, ui: &", BLACK), ("mut ", KW), ("Ui) {", BLACK)],
    [("    ", BLACK), ("let ", KW), ("name = ui.text(ids::NAME_FIELD);", BLACK)],
    [("    ", BLACK), ("if ", KW), ("name.is_empty() {", BLACK)],
    [("        ui.alert(", BLACK), ("\"Please enter a name.\"", STR), (");", BLACK)],
    [("        ", BLACK), ("return", KW), (";", BLACK)],
    [("    }", BLACK)],
    [("    state.retries = ", BLACK), ("0", NUM), (";", BLACK)],
    [("    state.save(name);", BLACK)],
    [("}", BLACK)],
]
LH, CW = 18, 7.8   # line height and character width (13 px DejaVu Sans Mono)

def _code(c, x, y, w, h, lines=CODE, first=1, current=None, caret=None, sel=None, colors=True,
          marks=(), boxes=(), guarded=(), focused=True):
    """Draws an editor: gutter with line numbers, code, current-line band, selection, caret."""
    gw = max(34, len(str(first + len(lines) - 1)) * 7 + 14)
    c.rect(x, y, w, h, fill=WHITE)
    c.rect(x + 1, y + 1, gw, h - 2, fill=PANEL, outline=None)
    c.line(x + gw + 1, y + 1, x + gw + 1, y + h - 2, GRAY)
    tx = x + gw + 8
    for n, toks in enumerate(lines):
        ly = y + 4 + n * LH
        if ly + LH > y + h: break
        ln = first + n
        if ln in guarded:
            c.rect(x + gw + 2, ly, w - gw - 3, LH, fill=(226, 226, 226), outline=None)
        if current == ln:
            c.rect(x + gw + 2, ly, w - gw - 3, LH, fill=(244, 244, 244), outline=None)
        for (sx, sw) in [m for (l, *m) in marks if l == ln]:
            c.rect(tx + sx * CW - 1, ly + 1, sw * CW + 2, LH - 2, fill=None, outline=DARK)
        for (bl, bc) in boxes:
            if bl == ln: c.rect(tx + bc * CW - 1, ly + 1, CW + 2, LH - 2, fill=None, outline=BLACK)
        num = str(ln)
        c.d.text(((x + gw - 4) * S - c.d.textlength(num, font=mono(11)), (ly + 3) * S), num,
                 fill=BLACK if current == ln else MID, font=mono(11))
        col = 0
        text = "".join(t for t, _ in toks)
        sel_range = None
        if sel:
            (l1, c1), (l2, c2) = sel
            if l1 <= ln <= l2:
                a = c1 if ln == l1 else 0
                b = c2 if ln == l2 else len(text) + 1
                sel_range = (a, b)
        if sel_range and sel_range[1] > sel_range[0]:
            a, b = sel_range
            c.rect(tx + a * CW, ly, (b - a) * CW, LH, fill=BLACK, outline=None)
        for t, color in toks:
            for ch in t:
                inside = sel_range and sel_range[0] <= col < sel_range[1]
                fg = WHITE if inside else (color if colors else BLACK)
                c.d.text(((tx + col * CW) * S, (ly + 1) * S), ch, fill=fg, font=mono(13))
                col += 1
    if caret and focused:
        cl, cc = caret
        ly = y + 4 + (cl - first) * LH
        inv = sel and sel[0][0] <= cl <= sel[1][0]
        c.rect(tx + cc * CW - 1, ly + 1, 2, LH - 2, fill=WHITE if inv and cc < len("".join(t for t, _ in lines[cl - first])) else BLACK, outline=None)
    if focused:
        c.rect(x, y, w, h, fill=None, outline=BLACK, width=2)

W_ED, H_ED = 560, 4 + len(CODE) * LH + 6

@sb("11.2")
def code_editor_view():
    a = C(W_ED + 28, H_ED + 28); _code(a, 14, 14, W_ED, H_ED, current=3, caret=(3, 35))
    b = C(W_ED + 28, H_ED + 28)
    big = [[(f"    let row_{i} = table.row(", BLACK), (str(i), NUM), (");", BLACK)] for i in range(4096, 4106)]
    _code(b, 14, 14, W_ED - 16, H_ED, lines=big, first=4096, current=4100, caret=(4100, 4))
    b.scrollbar(14 + W_ED - 16, 14, H_ED, True, 0.82, 0.04)
    return [("1. Gutter with line numbers, flat syntax colors, current line, caret", a, None),
            ("2. Line 4,096 of a 5,000-line file: only visible lines are laid out and drawn", b, None)]

@sb("11.3")
def code_editor_editing():
    a = C(W_ED + 28, H_ED + 28); _code(a, 14, 14, W_ED, H_ED, current=3, caret=(3, 8), sel=((3, 8), (3, 12)))
    a.ibeam(14 + 42 + 10 * CW, 14 + 4 + 2 * LH)
    b = C(W_ED + 28, H_ED + 28); _code(b, 14, 14, W_ED, H_ED, current=9, caret=(9, 0), sel=((7, 4), (9, 0)))
    lines = [list(l) for l in CODE]
    lines[2] = [("    ", BLACK), ("let ", KW), ("user = ui.text(ids::NAME_FIELD);", BLACK)]
    d = C(W_ED + 28, H_ED + 28); _code(d, 14, 14, W_ED, H_ED, lines=lines, current=3, caret=(3, 12))
    return [("1. Double-click selects a word", a, "SelectionChanged"),
            ("2. Drag (or Shift+arrows) selects across lines", b, "SelectionChanged"),
            ("3. Typing replaces the selection", d, "TextChanged { range }")]

@sb("11.5")
def code_editor_highlighting():
    a = C(W_ED + 28, H_ED + 28); _code(a, 14, 14, W_ED, H_ED, colors=False, focused=False)
    b = C(W_ED + 28, H_ED + 28); _code(b, 14, 14, W_ED, H_ED, focused=False)
    return [("Before: plain text", a, None), ("After: tree-sitter highlighting (keywords, strings, numbers, comments)", b, None)]

@sb("11.6")
def code_editor_find():
    a = C(W_ED + 28, H_ED + 28)
    texts = ["".join(t for t, _ in l) for l in CODE]
    hits = [(n + 1, i) for n, t in enumerate(texts) if n > 1 for i in range(len(t)) if t.startswith("name", i) and not t[i - 1].isalnum() and t[i - 1] != "_"]
    first_hit = hits[0]
    _code(a, 14, 14, W_ED, H_ED, current=first_hit[0], marks=[(l, i, 4) for l, i in hits[1:]],
          sel=((first_hit[0], first_hit[1]), (first_hit[0], first_hit[1] + 4)))
    fx, fy = 14 + W_ED - 262, 14 + 6
    a.rect(fx, fy, 254, 30, fill=PANEL)
    a.field(fx + 6, fy + 4, 140, "name", caret=4, focused=True)
    a.text(fx + 152, fy + 7, f"1 of {len(hits)}", DARK, 12)
    a.glyph(fx + 196, fy + 6, 18, "up"); a.glyph(fx + 214, fy + 6, 18, "down")
    a.button(fx + 232, fy + 6, 18, 18, "×")
    return [("Ctrl+F: find bar inside the editor; matches outlined, current match selected", a, "FindChanged")]

@sb("11.7")
def code_editor_indent():
    pre = [list(l) for l in CODE[:4]] + [[("", BLACK)]]
    brace = len("".join(t for t, _ in CODE[3])) - 1
    a = C(W_ED + 28, 4 + 5 * LH + 34); _code(a, 14, 14, W_ED, 4 + 5 * LH + 6, lines=pre, current=4, caret=(4, brace + 1))
    post = [list(l) for l in CODE[:4]] + [[("", BLACK)]]
    b = C(W_ED + 28, 4 + 5 * LH + 34); _code(b, 14, 14, W_ED, 4 + 5 * LH + 6, lines=post, current=5, caret=(5, 8))
    c3 = C(W_ED + 28, H_ED + 28); _code(c3, 14, 14, W_ED, H_ED, current=7, caret=(7, 5), boxes=[(4, brace), (7, 4)])
    return [("1. Caret after '{'", a, None), ("2. Return: new line indented one level", b, "TextChanged"),
            ("3. Caret next to '}': its matching '{' is boxed", c3, None)]

@sb("11.8")
def code_editor_chassis():
    a = C(300, H_ED + 28)
    a.window(14, 14, 272, 150, "Contact")
    x = a.labeled(28, 58, "Name:", 50); a.field(x, 56, 170, "")
    a.button(200, 120, 70, 24, "Save", default=True); a.pointer(236, 132)
    b = C(W_ED + 28, H_ED + 28); _code(b, 14, 14, W_ED, H_ED, current=3, caret=(3, 4), guarded=(1, 2, 10))
    b.text(14 + W_ED - 190, 14 + H_ED - 22, "shaded lines are read-only", DARK, 11)
    return [("1. Chassis: double-click the Save button", a, "designer asks the editor for its handler"),
            ("2. Editor: stub inserted (or found), caret placed in the body; generated lines read-only", b, "insert_function / reveal_range")]


# ---- Chassis application (docs/ROADMAP_CHASSIS.md) ---------------------------------------
CW_W, CW_H = 1200, 760
LEFT_W, RIGHT_W = 250, 280
TOP = 58                     # menu bar (24) + toolbar (34)
STATUS_H = 24

def _ch_menubar(c):
    c.rect(0, 0, CW_W, 24, fill=WHITE, outline=None); c.line(0, 23, CW_W, 23, GRAY)
    x = 10
    for t in ["File", "Edit", "View", "Form", "Project", "Run", "Help"]:
        c.text(x, 3, t, BLACK, 13); x += c.tw(t, 13) + 22

def _ch_toolbar(c):
    c.rect(0, 24, CW_W, 34, fill=PANEL, outline=None); c.line(0, 57, CW_W, 57, GRAY)
    x = 8
    for group in [["New", "Open", "Save"], ["Undo", "Redo"], ["Run   "]]:
        for t in group:
            if t.startswith("Run"):
                w = int(c.tw("Run", 12)) + 36
                c.button(x, 29, w, 24, ""); c.text(x + 9, 32, "Run", BLACK, 12); c.tri(x + w - 18, 36, 9, "right")
            else:
                w = int(c.tw(t, 12)) + 18
                c.button(x, 29, w, 24, ""); c.ctext(x, 29, w, 24, t, BLACK, 12)
            x += w + 4
        c.line(x + 3, 30, x + 3, 52, GRAY); x += 10

def _ch_section(c, x, y, w, title, open_=True, count=None):
    c.tri(x + 8, y + 7, 8, "down" if open_ else "right", DARK)
    c.text(x + 22, y + 1, title + (f"  ({count})" if count is not None else ""), BLACK, 13)
    return y + 22

def _ch_row(c, x, y, w, label, selected=False, icon=None, indent=22):
    if selected: c.rect(x + 1, y, w - 2, 20, fill=BLACK, outline=None)
    fg = WHITE if selected else BLACK
    tx = x + indent
    if icon: icon(c, tx, y + 3, fg); tx += 20
    c.text(tx, y + 1, label, fg, 13)
    return y + 20

def _ico_form(c, x, y, fg):
    c.rect(x, y, 14, 13, fill=None, outline=fg); c.line(x, y + 4, x + 13, y + 4, fg)
def _ico_image(c, x, y, fg):
    c.rect(x, y, 14, 13, fill=None, outline=fg); c.poly([(x + 2, y + 11), (x + 6, y + 5), (x + 10, y + 11)], fill=fg)
def _ico_btn(c, x, y, fg):
    c.rect(x, y + 2, 14, 9, fill=None, outline=fg)
def _ico_lbl(c, x, y, fg):
    c.text(x + 1, y - 3, "A", fg, 13)
def _ico_chk(c, x, y, fg):
    c.rect(x + 1, y + 1, 11, 11, fill=None, outline=fg); c.line(x + 3, y + 6, x + 6, y + 9, fg); c.line(x + 6, y + 9, x + 11, y + 2, fg)
def _ico_rad(c, x, y, fg):
    c.ellipse(x + 1, y + 1, 11, 11, outline=fg); c.ellipse(x + 4, y + 4, 5, 5, fill=fg, outline=None)
def _ico_fld(c, x, y, fg):
    c.rect(x, y + 2, 14, 9, fill=None, outline=fg); c.line(x + 3, y + 4, x + 3, y + 9, fg)
def _ico_sep(c, x, y, fg):
    c.line(x, y + 6, x + 14, y + 6, fg)
def _ico_link(c, x, y, fg):
    c.text(x, y - 3, "a", fg, 13); c.line(x, y + 12, x + 12, y + 12, fg)

PALETTE = [("Label", _ico_lbl), ("Boxed Label", _ico_btn), ("Button", _ico_btn), ("Image Button", _ico_image),
           ("Link Label", _ico_link), ("Check Box", _ico_chk), ("Radio Button", _ico_rad), ("Text Field", _ico_fld),
           ("Separator", _ico_sep)]

def _ch_left(c, palette_pressed=None):
    c.rect(0, TOP, LEFT_W, CW_H - TOP - STATUS_H, fill=WHITE, outline=None)
    c.line(LEFT_W, TOP, LEFT_W, CW_H - STATUS_H, GRAY)
    y = TOP + 8
    c.text(10, y, "PROJECT", DARK, 11); c.text(LEFT_W - 96, y, "contacts.prsc", MID, 11); y += 20
    y = _ch_section(c, 6, y, LEFT_W, "Forms", True, 2)
    y = _ch_row(c, 0, y, LEFT_W, "MainForm", icon=_ico_form, indent=28)
    y = _ch_row(c, 0, y, LEFT_W, "ContactDialog", selected=True, icon=_ico_form, indent=28)
    y = _ch_section(c, 6, y + 2, LEFT_W, "Menus", False, 1)
    y = _ch_section(c, 6, y, LEFT_W, "Strings", False, 12)
    y = _ch_section(c, 6, y, LEFT_W, "Images", True, 1)
    y = _ch_row(c, 0, y, LEFT_W, "logo.png", icon=_ico_image, indent=28)
    y = _ch_section(c, 6, y + 2, LEFT_W, "Icons", False, 4)
    # splitter
    sy = y + 8
    c.rect(0, sy, LEFT_W, 6, fill=PANEL, outline=None)
    for xx in (LEFT_W // 2 - 6, LEFT_W // 2, LEFT_W // 2 + 6): c.rect(xx, sy + 2, 2, 2, fill=DARK, outline=None)
    y = sy + 14
    c.text(10, y, "PALETTE", DARK, 11); y += 18
    c.field(8, y, LEFT_W - 16, "", placeholder="Search widgets"); y += 30
    y = _ch_section(c, 6, y, LEFT_W, "Basic", True)
    for name, ico in PALETTE:
        y = _ch_row(c, 0, y, LEFT_W, name, selected=(name == palette_pressed), icon=ico, indent=28)
    for sec in ["Values", "Containers", "Lists"]:
        y = _ch_section(c, 6, y + 2, LEFT_W, sec, False)

def _ch_tabs(c, active="Designer", title="ContactDialog"):
    x0 = LEFT_W + 1; w = CW_W - LEFT_W - RIGHT_W - 2
    c.rect(x0, TOP, w, 30, fill=PANEL, outline=None); c.line(x0, TOP + 29, x0 + w, TOP + 29, BLACK)
    x = x0 + 10
    for t in ["Designer", "Code"]:
        tw = int(c.tw(t, 13)) + 28
        if t == active:
            c.rect(x, TOP + 4, tw, 26, fill=WHITE, outline=BLACK); c.line(x + 1, TOP + 29, x + tw - 1, TOP + 29, WHITE)
        else:
            c.rect(x, TOP + 6, tw, 23, fill=PANEL, outline=MID)
        c.ctext(x, TOP + 5, tw, 24, t, BLACK if t == active else DARK, 13)
        x += tw + 4
    c.text(x0 + w - c.tw(title + "   F12 switches", 12) - 10, TOP + 9, title + "   F12 switches", MID, 12)
    return x0, TOP + 30, w, CW_H - STATUS_H - TOP - 30

FORM_X, FORM_Y, FORM_W, FORM_H = 330, 140, 440, 300
def _ch_grid(c, x, y, w, h):
    c.rect(x, y, w, h, fill=(226, 226, 226), outline=None)
    for gy in range(y + 8, y + h, 16):
        for gx in range(x + 8, x + w, 16): c.rect(gx, gy, 1, 1, fill=MID, outline=None)

def _ch_form(c, selected="OK", has_code=("OK",), extra=None):
    fx, fy = FORM_X, FORM_Y
    c.rect(fx, fy, FORM_W, FORM_H, fill=PANEL)
    c.rect(fx, fy, FORM_W, 26, fill=WHITE); c.ctext(fx, fy, FORM_W, 26, "Contact", BLACK, 13)
    for i in range(0, FORM_H - 30, 16):
        for j in range(8, FORM_W, 16): c.rect(fx + j, fy + 34 + i, 1, 1, fill=GRAY, outline=None)
    rows = [("Name:", "Jane Doe"), ("E-mail:", "jane.doe@example.com"), ("Phone:", "555-0100")]
    for n, (lab, val) in enumerate(rows):
        yy = fy + 48 + n * 36
        c.text(fx + 24, yy + 3, lab, BLACK, 13); c.field(fx + 100, yy, 300, val)
    c.checkbox(fx + 100, fy + 158, "Send me product updates", state="on")
    c.line(fx + 16, fy + 200, fx + FORM_W - 16, fy + 200, GRAY)
    widgets = {"Cancel": (fx + FORM_W - 210, fy + 230, 90, 28), "OK": (fx + FORM_W - 110, fy + 230, 90, 28)}
    c.button(*widgets["Cancel"], "Cancel")
    c.button(*widgets["OK"], "OK", default=True)
    for name in has_code:
        x, y, w, h = widgets[name]
        c.poly([(x + w - 9, y), (x + w, y), (x + w, y + 9)], fill=BLACK)
    if selected:
        x, y, w, h = widgets[selected]
        c.rect(x - 3, y - 3, w + 6, h + 6, fill=None, outline=BLACK)
        for hx in (x - 6, x + w / 2 - 3, x + w):
            for hy in (y - 6, y + h / 2 - 3, y + h):
                if hx == x + w / 2 - 3 and hy == y + h / 2 - 3: continue
                c.rect(int(hx), int(hy), 6, 6, fill=BLACK, outline=None)
    return widgets

def _prop(c, x, y, w, label, value=None, kind="field", vw=None):
    c.text(x + 10, y + 3, label, DARK, 12)
    vx = x + 98; vw = vw or (w - 108)
    if kind == "field": c.field(vx, y, vw, value, h=22)
    elif kind == "check":
        cx = vx
        for lab, on in value:
            c.checkbox(cx, y + 1, lab, state="on" if on else "off"); cx += int(c.tw(lab)) + 34
    elif kind == "choice":
        c.rect(vx, y, vw, 22, fill=WHITE); c.text(vx + 6, y + 3, value, BLACK, 13); c.tri(vx + vw - 16, y + 8, 8, "down")
    elif kind == "color":
        c.rect(vx, y + 2, 18, 18, fill=value[1]); c.field(vx + 24, y, vw - 24, value[0], h=22)
    return y + 28

def _ch_head(c, x, y, w, t):
    c.rect(x, y, w, 20, fill=PANEL, outline=None); c.text(x + 10, y + 2, t, DARK, 11)
    return y + 26

def _ch_right(c, tab="Properties", events=None):
    x = CW_W - RIGHT_W
    c.rect(x, TOP, RIGHT_W, CW_H - TOP - STATUS_H, fill=WHITE, outline=None)
    c.line(x, TOP, x, CW_H - STATUS_H, GRAY)
    y = TOP + 8
    c.text(x + 10, y, "INSPECTOR", DARK, 11); c.text(x + RIGHT_W - 22, y - 3, "×", DARK, 15); y += 20
    c.text(x + 10, y, "OkButton", BLACK, 17); y += 26
    c.text(x + 10, y, "Button  ·  ID 7  ·  pushrod.button", MID, 12); y += 24
    tx = x + 10
    for t in ["Properties", "Events (2)" if events else "Events (1)"]:
        tw = int(c.tw(t, 13)) + 24
        act = t.startswith(tab)
        c.rect(tx, y, tw, 24, fill=WHITE if act else PANEL, outline=BLACK if act else MID)
        if act: c.line(tx + 1, y + 23, tx + tw - 1, y + 23, WHITE)
        c.ctext(tx, y, tw, 24, t, BLACK if act else DARK, 13); tx += tw + 4
    c.line(x + 1, y + 23, x + RIGHT_W - 1, y + 23, BLACK); c.line(x + 10, y + 23, tx - 4, y + 23, BLACK)
    if tab == "Properties":
        act = [(x + 10, )]
    y += 32
    if tab == "Properties":
        y = _ch_head(c, x, y, RIGHT_W, "IDENTITY")
        y = _prop(c, x, y, RIGHT_W, "Name", "OkButton")
        y = _prop(c, x, y, RIGHT_W, "Text", "OK")
        y = _ch_head(c, x, y + 2, RIGHT_W, "LAYOUT")
        c.text(x + 10, y + 3, "Position", DARK, 12); c.field(x + 98, y, 64, "320"); c.field(x + 168, y, 64, "230"); y += 28
        c.text(x + 10, y + 3, "Size", DARK, 12); c.field(x + 98, y, 64, "90"); c.field(x + 168, y, 64, "28"); y += 28
        y = _ch_head(c, x, y + 2, RIGHT_W, "BEHAVIOR")
        c.checkbox(x + 98, y + 1, "Default", state="on"); c.checkbox(x + 180, y + 1, "Cancel"); y += 24
        c.checkbox(x + 98, y + 1, "Toggle"); c.checkbox(x + 180, y + 1, "Disabled"); y += 24
        c.checkbox(x + 98, y + 1, "Hidden"); y += 30
        y = _ch_head(c, x, y, RIGHT_W, "APPEARANCE")
        y = _prop(c, x, y, RIGHT_W, "Font", "Body (14)", kind="choice")
        y = _prop(c, x, y, RIGHT_W, "Text color", ("#000000", BLACK), kind="color")
        y = _prop(c, x, y, RIGHT_W, "Tooltip", "Save the contact")
    else:
        y = _ch_head(c, x, y, RIGHT_W, "EVENTS   (dot = has code)")
        for ev, handler in events:
            if handler:
                c.ellipse(x + 12, y + 6, 8, 8, fill=BLACK, outline=None)
                c.text(x + 28, y + 2, ev, BLACK, 13); c.text(x + 132, y + 3, handler, DARK, 12)
            else:
                c.text(x + 28, y + 2, ev, DARK, 13); c.text(x + 132, y + 3, "add…", MID, 12)
            c.line(x + 10, y + 24, x + RIGHT_W - 10, y + 24, (230, 230, 230))
            y += 26

def _ch_status(c, text):
    y = CW_H - STATUS_H
    c.rect(0, y, CW_W, STATUS_H, fill=PANEL, outline=None); c.line(0, y, CW_W, y, GRAY)
    x = 10
    for part in text:
        c.text(x, y + 4, part, DARK, 12); x += c.tw(part, 12) + 14
        c.line(x - 7, y + 4, x - 7, y + 20, GRAY)

def _chassis_window(tab="Designer", palette_pressed=None, right_tab="Properties", events=None, status=None):
    c = C(CW_W, CW_H, bg=WHITE)
    _ch_menubar(c); _ch_toolbar(c); _ch_left(c, palette_pressed)
    x0, y0, w, h = _ch_tabs(c, tab)
    _ch_right(c, right_tab, events)
    _ch_status(c, status or ["contacts.prsc", "ContactDialog · 9 widgets", "OkButton (Button)  x 320  y 230  90 × 28", "Grid 8 px"])
    return c, (x0, y0, w, h)

EVENTS_OK = [("Clicked", "on_ok_clicked"), ("FocusGained", None), ("FocusLost", None),
             ("PointerEntered", None), ("PointerExited", None), ("KeyPressed", None)]

@sb("chassis", 1)
def chassis_designer():
    c, (x0, y0, w, h) = _chassis_window()
    _ch_grid(c, x0, y0, w, h); _ch_form(c)
    return [("Designer: OK button selected; its properties in the inspector on the right", c, None)]

@sb("chassis", 2)
def chassis_drag():
    c, (x0, y0, w, h) = _chassis_window(palette_pressed="Text Field",
        status=["contacts.prsc", "ContactDialog · 9 widgets", "Dragging Text Field  x 100  y 194", "Snaps to grid and to neighbors"])
    _ch_grid(c, x0, y0, w, h); _ch_form(c, selected=None)
    dx, dy = FORM_X + 100, FORM_Y + 194
    c.dotted(dx, dy, 300, 22)
    c.dotted(dx, FORM_Y + 40, 1, 180)
    c.pointer(dx + 140, dy + 10)
    return [("Drag from the palette: outline shows where it lands; dotted guide aligns with the fields above", c, "drop adds the widget and selects it")]

@sb("chassis", 3)
def chassis_events_menu():
    c, (x0, y0, w, h) = _chassis_window()
    _ch_grid(c, x0, y0, w, h); wid = _ch_form(c)
    x, y, ww, hh = wid["OK"]
    mx, my = x + 40, y + 16
    items = [("EVENTS", "", {"header"}), ("     Clicked", "on_ok_clicked", {"code"}), ("     FocusGained", "", set()),
             ("     FocusLost", "", set()), ("     PointerEntered", "", set()), ("     PointerExited", "", set()),
             ("     KeyPressed", "", set()), ("", "", {"sep"}), ("Cut", "Ctrl+X", set()), ("Copy", "Ctrl+C", set()),
             ("Delete", "Del", set()), ("", "", {"sep"}), ("Bring to Front", "", set()), ("Send to Back", "", set()),
             ("", "", {"sep"}), ("Inspector", "F4", set())]
    mw = 250
    mh = sum(9 if "sep" in f else 22 for _, _, f in items) + 4
    c.rect(mx, my, mw, mh, fill=WHITE)
    cy = my + 2
    for n, (label, sc, f) in enumerate(items):
        if "sep" in f: c.line(mx + 4, cy + 4, mx + mw - 5, cy + 4, MID); cy += 9; continue
        if "header" in f: c.text(mx + 10, cy + 4, label, MID, 11); cy += 22; continue
        hot = label.strip() == "FocusGained"
        if hot: c.rect(mx + 1, cy, mw - 2, 22, fill=BLACK, outline=None)
        col = WHITE if hot else BLACK
        c.text(mx + 10, cy + 1, label, col, 13)
        if "code" in f: c.ellipse(mx + 12, cy + 7, 8, 8, fill=col, outline=None)
        if sc: c.text(mx + mw - 10 - c.tw(sc, 12), cy + 3, sc, DARK if not hot else WHITE, 12)
        cy += 22
    c.pointer(mx + 120, my + 2 + 22 + 22 + 10)
    return [("Right-click: the widget's events (a dot marks events with code); choosing one opens its handler", c, "choosing FocusGained creates on_ok_focus_gained")]

@sb("chassis", 4)
def chassis_code():
    ev = [("Clicked", "on_ok_clicked"), ("FocusGained", "on_ok_focus_gained"), ("FocusLost", None),
          ("PointerEntered", None), ("PointerExited", None), ("KeyPressed", None)]
    c, (x0, y0, w, h) = _chassis_window(tab="Code", right_tab="Events", events=ev,
        status=["contacts.prsc", "contact_dialog.rs", "Ln 9, Col 5", "Rust", "Generated lines are read-only"])
    lines = [
        [("// ContactDialog event handlers. Chassis generates the signatures;", COM)],
        [("// write code inside the function bodies.", COM)],
        [("fn ", KW), ("on_ok_clicked", FN_), ("(state: &", BLACK), ("mut ", KW), ("AppState, ui: &", BLACK), ("mut ", KW), ("Ui) {", BLACK)],
        [("    state.save(ui.text(ids::NAME_FIELD));", BLACK)],
        [("    ui.close_form();", BLACK)],
        [("}", BLACK)],
        [("", BLACK)],
        [("fn ", KW), ("on_ok_focus_gained", FN_), ("(state: &", BLACK), ("mut ", KW), ("AppState, ui: &", BLACK), ("mut ", KW), ("Ui) {", BLACK)],
        [("    ", BLACK)],
        [("}", BLACK)],
    ]
    c.rect(x0, y0, w, h, fill=WHITE, outline=None)
    _code(c, x0 + 1, y0 + 1, w - 2, h - 2, lines=lines, current=9, caret=(9, 4), guarded=(1, 2, 3, 6, 8, 10))
    return [("Code tab: the new handler is inserted and the caret placed in its body; the inspector lists the events", c, None)]


# ---- Chassis: designing with layout managers ---------------------------------------------
LW, LH_ = 1000, 600          # frame: editor (left) + inspector (right)
ED_W = LW - RIGHT_W

def _lay_tag(c, x, y, w, h, name, selected=False):
    """Designer overlay for a layout: dotted bounds and a small name tag."""
    c.dotted(x, y, w, h, BLACK if selected else DARK)
    tw = int(c.tw(name, 10)) + 8
    c.rect(x, y - 13, tw, 13, fill=BLACK if selected else WHITE, outline=DARK)
    c.text(x + 4, y - 13, name, WHITE if selected else DARK, 10)

def _ins_bar(c, x, y, w, vertical=False):
    """Insertion bar: where a dragged widget will be placed in a layout."""
    if vertical:
        c.rect(x - 1, y, 3, w, fill=BLACK, outline=None); c.rect(x - 4, y, 9, 2, fill=BLACK, outline=None); c.rect(x - 4, y + w - 2, 9, 2, fill=BLACK, outline=None)
    else:
        c.rect(x, y - 1, w, 3, fill=BLACK, outline=None); c.rect(x, y - 4, 2, 9, fill=BLACK, outline=None); c.rect(x + w - 2, y - 4, 2, 9, fill=BLACK, outline=None)

def _ghost(c, x, y, label):
    w = int(c.tw(label, 12)) + 16
    c.dotted(x, y, w, 22); c.text(x + 8, y + 3, label, DARK, 12)

def _spring(c, x, y, w):
    """Spacer, drawn only in the designer: a zigzag spring."""
    pts, n = [], max(4, w // 10)
    for i in range(n + 1):
        pts.append((x + i * w / n, y + (0 if i % 2 == 0 else 8)))
    c.d.line([(px * S, (py + 6) * S) for px, py in pts], fill=DARK, width=S)

def _layout_frame(crumbs, inspector):
    c = C(LW, LH_, bg=WHITE)
    # tabs
    c.rect(0, 0, ED_W, 30, fill=PANEL, outline=None); c.line(0, 29, ED_W, 29, BLACK)
    x = 10
    for t, act in [("Designer", True), ("Code", False)]:
        tw = int(c.tw(t, 13)) + 28
        if act: c.rect(x, 4, tw, 26, fill=WHITE, outline=BLACK); c.line(x + 1, 29, x + tw - 1, 29, WHITE)
        else: c.rect(x, 6, tw, 23, fill=PANEL, outline=MID)
        c.ctext(x, 5, tw, 24, t, BLACK if act else DARK, 13); x += tw + 4
    # breadcrumb: the path from the form to the selection (Esc selects the parent)
    c.rect(0, 30, ED_W, 26, fill=WHITE, outline=None); c.line(0, 55, ED_W, 55, GRAY)
    x = 10
    for n, part in enumerate(crumbs):
        last = n == len(crumbs) - 1
        c.text(x, 34, part, BLACK if last else DARK, 12); x += c.tw(part, 12) + 6
        if not last: c.tri(x, 40, 7, "right", MID); x += 14
    c.text(ED_W - c.tw("Esc selects the parent", 11) - 10, 36, "Esc selects the parent", MID, 11)
    _ch_grid(c, 0, 56, ED_W, LH_ - 56)
    c.line(ED_W, 0, ED_W, LH_, GRAY)
    # inspector
    ix = ED_W
    c.rect(ix + 1, 0, RIGHT_W - 1, LH_, fill=WHITE, outline=None)
    y = 10
    c.text(ix + 10, y, "INSPECTOR", DARK, 11); y += 20
    title, sub, sections = inspector
    c.text(ix + 10, y, title, BLACK, 17); y += 26
    c.text(ix + 10, y, sub, MID, 12); y += 26
    for head, rows in sections:
        y = _ch_head(c, ix, y, RIGHT_W, head)
        for label, value, kind in rows:
            y = _prop(c, ix, y, RIGHT_W, label, value, kind=kind)
        y += 4
    return c

FX, FY = 70, 96   # form origin in the frame

def _form_box(c, w, h, title="Contact"):
    c.rect(FX, FY, w, h, fill=PANEL)
    c.rect(FX, FY, w, 26, fill=WHITE); c.ctext(FX, FY, w, 26, title, BLACK, 13)

FORM_PROPS = lambda layout: ("ContactDialog", "Form  ·  root", [
    ("IDENTITY", [("Name", "ContactDialog", "field"), ("Title", "Contact", "field")]),
    ("LAYOUT", [("Layout", layout, "choice"), ("Spacing", "8", "field"), ("Margins", "12", "field"), ("Min size", "320 × 200", "field")])])

@sb("chassis-layout", 1)
def layout_column_empty():
    c = _layout_frame(["ContactDialog"], FORM_PROPS("Column"))
    W, H = 520, 300
    _form_box(c, W, H)
    lx, ly, lw, lh = FX + 12, FY + 26 + 12, W - 24, H - 26 - 24
    _lay_tag(c, lx, ly, lw, lh, "Column", selected=True)
    c.ctext(lx, ly, lw, lh, "Drop widgets here: they stack top to bottom", MID, 13)
    return [("1. Choose a layout for the form (inspector: Layout = Column). The form becomes a column", c, None)]

@sb("chassis-layout", 2)
def layout_insert_form():
    c = _layout_frame(["ContactDialog", "Column"], ("Column", "Layout of ContactDialog", [
        ("COLUMN", [("Spacing", "8", "field"), ("Margins", "12", "field"), ("Align", "Stretch", "choice")]),
        ("CHILDREN", [("Count", "1", "field")])]))
    W, H = 520, 300
    _form_box(c, W, H)
    lx, ly, lw = FX + 12, FY + 26 + 12, W - 24
    _lay_tag(c, lx, ly, lw, H - 26 - 24, "Column", selected=True)
    c.text(lx + 4, ly + 6, "Contact details", BLACK, 16)
    _ins_bar(c, lx + 4, ly + 40, lw - 8)
    _ghost(c, lx + 150, ly + 50, "Form layout"); c.pointer(lx + 210, ly + 60)
    return [("2. A label is in. Dragging a Form layout: the bar shows it will go below the label", c, "drop inserts at the bar; no x/y to set")]

def _contact_rows(c, x, y, w, rows, label_w=70, wrap=False):
    """Form-layout rows: right-aligned labels in one column, stretched fields."""
    for n, (lab, val) in enumerate(rows):
        if wrap:
            c.text(x + 4, y, lab, BLACK, 13); c.field(x + 4, y + 20, w - 8, val); y += 50
        else:
            c.text(x + label_w - c.tw(lab, 13), y + 3, lab, BLACK, 13)
            c.field(x + label_w + 8, y, w - label_w - 12, val); y += 32
    return y

@sb("chassis-layout", 3)
def layout_form_rows():
    c = _layout_frame(["ContactDialog", "Column", "Form"], ("Form", "Form layout in Column", [
        ("FORM LAYOUT", [("Label align", "Right", "choice"), ("Row spacing", "8", "field"), ("Wrap below", "280 px", "field")]),
        ("IN COLUMN", [("Stretch", "0", "field")])]))
    W, H = 520, 300
    _form_box(c, W, H)
    lx, ly, lw = FX + 12, FY + 26 + 12, W - 24
    _lay_tag(c, lx, ly, lw, H - 26 - 24, "Column")
    c.text(lx + 4, ly + 6, "Contact details", BLACK, 16)
    fx, fy, fw = lx + 6, ly + 44, lw - 12
    y = _contact_rows(c, fx, fy, fw, [("Name:", "Jane Doe"), ("E-mail:", "jane.doe@example.com")])
    _lay_tag(c, fx, fy - 6, fw, y - fy + 40, "Form", selected=True)
    c.dotted(fx + 4, y, 70, 22); c.text(fx + 12, y + 3, "Label:", MID, 13)
    c.dotted(fx + 86, y, fw - 90, 22)
    _ghost(c, fx + 200, y + 34, "Text Field"); c.pointer(fx + 250, y + 42)
    return [("3. Dropping a Text Field into the Form layout adds a row: label and field, aligned with the rows above", c, "new row: Label3 + TextField3")]

def _full_dialog(c, W, x0, y0, wrap=False, selected_spacer=True, tags=True):
    c.rect(x0, y0, W, 26, fill=WHITE); c.ctext(x0, y0, W, 26, "Contact", BLACK, 13)
    lx, ly, lw = x0 + 12, y0 + 26 + 12, W - 24
    y = ly
    c.text(lx + 4, y + 6, "Contact details", BLACK, 16); y += 44
    fy = y
    y = _contact_rows(c, lx + 6, y, lw - 12, [("Name:", "Jane Doe"), ("E-mail:", "jane.doe@example.com"), ("Phone:", "555-0100")], wrap=wrap)
    c.checkbox(lx + (10 if wrap else 84), y + 2, "Send me product updates", state="on"); y += 30
    if tags: _lay_tag(c, lx + 6, fy - 6, lw - 12, y - fy + 6, "Form")
    c.line(lx + 4, y + 6, lx + lw - 4, y + 6, GRAY); y += 18
    ry = y
    bw = 90
    sx, sw = lx + 10, lw - 20 - 2 * bw - 16
    if tags:
        _spring(c, sx, ry + 6, sw)
        if selected_spacer: c.rect(sx - 2, ry + 2, sw + 4, 24, fill=None, outline=BLACK)
    c.button(lx + lw - 10 - 2 * bw - 8, ry, bw, 28, "Cancel"); c.button(lx + lw - 10 - bw, ry, bw, 28, "OK", default=True)
    if tags: _lay_tag(c, lx + 6, ry - 4, lw - 12, 36, "Row")
    y = ry + 40
    if tags: _lay_tag(c, lx, ly, lw, y - ly, "Column")
    return y + 6

@sb("chassis-layout", 4)
def layout_row_spacer():
    c = _layout_frame(["ContactDialog", "Column", "Row", "Spacer1"], ("Spacer1", "Spacer in Row", [
        ("SPACER", [("Min width", "0", "field")]),
        ("IN ROW", [("Stretch", "1", "field"), ("Align", "Center", "choice"), ("Margin", "0", "field")])]))
    W = 520
    probe = C(LW, LH_); h = _full_dialog(probe, W, FX, FY) - FY
    c.rect(FX, FY, W, h, fill=PANEL)
    _full_dialog(c, W, FX, FY)
    return [("4. A Row holds a Spacer, Cancel, and OK: the Spacer (stretch 1) takes the extra width, so the buttons stay right", c, None)]

@sb("chassis-layout", 5)
def layout_resize():
    def sized(w, wrap):
        probe = C(800, 600); h = _full_dialog(probe, w, 14, 14, wrap=wrap, selected_spacer=False) - 14
        return h
    hn, hw = sized(300, True), sized(560, False)
    H = max(hn, hw) + 60
    a = C(330, H, bg=(226, 226, 226))
    a.rect(14, 14, 300, hn, fill=PANEL); _full_dialog(a, 300, 14, 14, wrap=True, selected_spacer=False)
    a.text(14, H - 28, "Narrow (300 px): labels wrap above fields", DARK, 12)
    b = C(590, H, bg=(226, 226, 226))
    b.rect(14, 14, 560, hw, fill=PANEL); _full_dialog(b, 560, 14, 14, selected_spacer=False)
    b.text(14, H - 28, "Wide (560 px): fields stretch, the Spacer grows, buttons stay right", DARK, 12)
    return [("5. Before: narrow", a, None), ("After: drag the form's edge wider; layouts re-arrange live", b, None)]

@sb("chassis-layout", 6)
def layout_grid():
    c = _layout_frame(["ContactDialog", "Grid", "NotesArea"], ("NotesArea", "Text Area in Grid", [
        ("IN GRID", [("Row", "1", "field"), ("Column", "0", "field"), ("Row span", "1", "field"), ("Column span", "3", "field"), ("Align", "Fill", "choice")]),
        ("GRID", [("Columns", "1 · 1 · 1", "field"), ("Rows", "0 · 1 · 0", "field")])]))
    W, H = 560, 330
    _form_box(c, W, H, "Notes")
    gx, gy, gw, gh = FX + 30, FY + 26 + 30, W - 44, H - 26 - 44
    cols = [gw // 3, gw // 3, gw - 2 * (gw // 3)]; rows = [36, gh - 36 - 40, 40]
    # header strips: column and row numbers with stretch, for resizing tracks
    x = gx
    for i, cw in enumerate(cols):
        c.rect(x, gy - 18, cw, 16, fill=WHITE, outline=GRAY); c.ctext(x, gy - 18, cw, 16, f"{i}  ·  stretch 1", DARK, 10); x += cw
    y = gy
    for i, rh in enumerate(rows):
        c.rect(gx - 24, y, 22, rh, fill=WHITE, outline=GRAY); c.ctext(gx - 24, y, 22, rh, str(i), DARK, 10); y += rh
    # cell lines
    x = gx
    for cw in cols[:-1]:
        x += cw; c.dotted(x, gy, 1, gh)
    y = gy
    for rh in rows[:-1]:
        y += rh; c.dotted(gx, y, gw, 1)
    c.dotted(gx, gy, gw, gh)
    c.text(gx + 8, gy + 9, "Subject:", BLACK, 13); c.field(gx + cols[0] + 6, gy + 7, cols[1] + cols[2] - 12, "Weekly report")
    ty = gy + rows[0] + 6; th = rows[1] - 12
    c.rect(gx + 6, ty, gw - 12, th, fill=WHITE)
    c.text(gx + 12, ty + 6, "Notes for the team meeting.", BLACK, 13)
    c.rect(gx + 3, ty - 3, gw - 6, th + 6, fill=None, outline=BLACK)
    for hx, hy in [(gx + 2, ty - 4), (gx + gw - 8, ty - 4), (gx + 2, ty + th - 2), (gx + gw - 8, ty + th - 2)]:
        c.rect(hx, hy, 6, 6, fill=BLACK, outline=None)
    by = gy + rows[0] + rows[1] + 6
    c.button(gx + cols[0] + cols[1] + cols[2] - 96, by, 90, 28, "Close", default=True)
    _lay_tag(c, gx, gy - 20 - 2, 0, 0, "Grid") if False else None
    return [("6. Grid (after the MVP): drop into a cell; drag a selected widget's edge across cells to span them", c, "NotesArea spans columns 0 to 2")]


# ---- Chassis example projects (docs/ROADMAP_CHASSIS.md, Epic 8) -------------------------
def _ex_window(w, h, title):
    c = C(w + 28, h + 28, bg=(226, 226, 226))
    c.window(14, 14, w, h, title)
    return c, 14, 14 + 24

@sb("chassis-example-hello")
def example_hello():
    c, x, y = _ex_window(320, 150, "Hello, Chassis")
    c.ctext(x, y + 16, 320, 30, "Hello from Chassis!", BLACK, 16)
    c.ctext(x, y + 46, 320, 22, "Clicked 3 times", DARK, 13)
    c.button(x + 110, y + 82, 100, 28, "Click Me", default=True)
    return [("Hello, Chassis: one label, one button, one handler", c, "on_click_me_clicked")]

@sb("chassis-example-temperature")
def example_temperature():
    c, x, y = _ex_window(380, 190, "Temperature")
    c.text(x + 30, y + 22, "Celsius:", BLACK, 13); c.field(x + 120, y + 19, 220, "21.5")
    c.text(x + 30, y + 58, "Fahrenheit:", BLACK, 13); c.field(x + 120, y + 55, 220, "70.7")
    c.slider(x + 120, y + 96, 220, (21.5 + 40) / 140)
    c.text(x + 120, y + 124, "-40", MID, 11); c.text(x + 318, y + 124, "100", MID, 11)
    return [("Temperature converter: type in either field or drag the slider", c, "TextChanged / ValueChanged keep all three in step")]

@sb("chassis-example-tip-calculator")
def example_tip():
    c, x, y = _ex_window(400, 300, "Tip Calculator")
    c.text(x + 24, y + 20, "Bill:", BLACK, 13); c.field(x + 100, y + 17, 120, "48.60")
    c.group(x + 20, y + 54, 170, 130, "Tip")
    for n, t in enumerate(["10%", "15%", "20%", "Custom"]): c.radio(x + 34, y + 78 + n * 24, t, on=(n == 2))
    c.group(x + 206, y + 54, 174, 130, "Split")
    c.text(x + 220, y + 80, "People: 3", BLACK, 13); c.slider(x + 220, y + 106, 140, 0.25)
    c.line(x + 20, y + 198, x + 380, y + 198, GRAY)
    for n, (lab, val) in enumerate([("Tip:", "9.72"), ("Total:", "58.32"), ("Each:", "19.44")]):
        c.text(x + 24 + n * 124, y + 214, lab, DARK, 13); c.text(x + 72 + n * 124, y + 214, val, BLACK, 13)
    return [("Tip calculator: radio group, sliders, group boxes, results", c, None)]

@sb("chassis-example-settings-dialog")
def example_settings():
    c, x, y = _ex_window(420, 300, "Settings")
    c.group(x + 16, y + 14, 388, 88, "General")
    c.checkbox(x + 30, y + 38, "Open the last file at startup", state="on", mn=0)
    c.checkbox(x + 30, y + 64, "Check for sample updates", state="mixed")
    c.group(x + 16, y + 114, 388, 110, "Appearance")
    for n, t in enumerate(["Small", "Medium", "Large"]): c.radio(x + 30, y + 138 + n * 24, t, on=(n == 1))
    c.text(x + 200, y + 140, "Line spacing", BLACK, 13); c.slider(x + 200, y + 166, 180, 0.4)
    c.button(x + 112, y + 240, 90, 28, "Apply"); c.button(x + 210, y + 240, 90, 28, "Cancel"); c.button(x + 308, y + 240, 90, 28, "OK", default=True)
    return [("Settings dialog: modal, OK / Cancel / Apply, grouped options", c, "OK and Apply copy values to the application state")]

@sb("chassis-example-image-viewer")
def example_image_viewer():
    c, x, y = _ex_window(440, 300, "Image Viewer")
    c.button(x + 12, y + 10, 90, 26, "Previous"); c.button(x + 108, y + 10, 70, 26, "Next")
    c.text(x + 194, y + 14, "Hills at sunrise  (1 of 3)", BLACK, 13)
    c.rect(x + 12, y + 46, 416, 210, fill=WHITE)
    _picture(c, x + 13, y + 47, 398, 208)
    c.scrollbar(x + 412, y + 46, 210, True, 0.1, 0.6)
    return [("Image viewer: pictures from the resource file by ID, in a scrollable container", c, None)]

@sb("chassis-example-stopwatch")
def example_stopwatch():
    c, x, y = _ex_window(340, 260, "Stopwatch")
    c.ctext(x, y + 12, 340, 50, "02:41.37", BLACK, 36)
    c.progress(x + 30, y + 72, 280, frac=41.37 / 60)
    c.button(x + 30, y + 102, 88, 28, "Stop", default=True); c.button(x + 126, y + 102, 88, 28, "Lap"); c.button(x + 222, y + 102, 88, 28, "Reset", disabled=True)
    for n, lap in enumerate(["Lap 3   00:52.10", "Lap 2   00:49.88", "Lap 1   00:59.39"]):
        c.text(x + 30, y + 146 + n * 22, lap, DARK, 13)
    return [("Stopwatch: timer ticks, progress for the current minute, buttons enabled by state", c, None)]

@sb("chassis-example-quiz")
def example_quiz():
    c, x, y = _ex_window(420, 260, "Quiz")
    c.text(x + 20, y + 16, "Question 4 of 10", DARK, 12); c.progress(x + 160, y + 18, 240, frac=0.4)
    c.text(x + 20, y + 46, "Which planet has the most moons?", BLACK, 15)
    for n, t in enumerate(["Mars", "Saturn", "Venus", "Mercury"]): c.radio(x + 30, y + 82 + n * 26, t, on=(n == 1))
    c.button(x + 310, y + 200, 90, 28, "Next", default=True)
    return [("Quiz: questions loaded from a file resource by ID; radio answers; score alert at the end", c, None)]

def _die(c, x, y, n, s=44):
    c.rect(x, y, s, s, fill=WHITE)
    pos = {1: [(2, 2)], 2: [(1, 1), (3, 3)], 3: [(1, 1), (2, 2), (3, 3)], 4: [(1, 1), (3, 1), (1, 3), (3, 3)],
           5: [(1, 1), (3, 1), (2, 2), (1, 3), (3, 3)], 6: [(1, 1), (3, 1), (1, 2), (3, 2), (1, 3), (3, 3)]}[n]
    for px, py in pos:
        c.ellipse(x + px * s / 4 - 4, y + py * s / 4 - 4, 8, 8, fill=BLACK, outline=None)

@sb("chassis-example-dice")
def example_dice():
    c, x, y = _ex_window(380, 220, "Dice")
    c.text(x + 20, y + 18, "Dice: 3", BLACK, 13); c.slider(x + 90, y + 20, 160, 2 / 3)
    c.button(x + 270, y + 12, 90, 28, "Roll", default=True)
    for n, face in enumerate([5, 2, 6]): _die(c, x + 40 + n * 64, y + 70, face)
    c.text(x + 40, y + 140, "Total: 13", BLACK, 16)
    return [("Dice roller: die faces are icon resources; the row grows with the dice count", c, None)]


# ---- Text truncation and wrapping, small behaviors (1.26, 1.27, 2.23, 2.24, 4.11, 4.12) ----
def _fit(c, text, w, size=14, mode="end"):
    """Returns `text` shortened with an ellipsis so it fits `w` logical pixels."""
    if c.tw(text, size) <= w: return text
    for n in range(len(text), 0, -1):
        if mode == "end": t = text[:n].rstrip() + "…"
        elif mode == "start": t = "…" + text[-n:].lstrip()
        else: t = text[:(n + 1) // 2].rstrip() + "…" + text[-(n // 2):] if n > 1 else "…"
        if c.tw(t, size) <= w: return t
    return "…"

def _wrap(c, text, w, size=14):
    lines, cur = [], ""
    for word in text.split():
        t = (cur + " " + word).strip()
        if c.tw(t, size) <= w: cur = t
        else: lines.append(cur); cur = word
    return lines + [cur]

@sb("1.26")
def truncation():
    out = []; text = "Quarterly report draft.txt"
    for lab, mode in [("Today: clipped mid-letter", None), ("End", "end"), ("Start", "start"), ("Middle (paths, file names)", "middle")]:
        c = C(190, 60); c.rect(14, 16, 150, 26, fill=WHITE)
        if mode is None:
            c.text(20, 18, text); c.rect(164, 10, 26, 40, fill=PANEL, outline=None); c.line(163, 16, 163, 41)
        else: c.text(20, 18, _fit(c, text, 138, mode=mode))
        out.append((lab, c, None))
    c = C(230, 60); c.button(14, 16, 110, 26, _fit(c, "Save and close all", 98)); c.tooltip(70, 40, "Save and close all"); c.pointer(60, 30)
    out.append(("Button truncated; tooltip shows the full text", c, "is_truncated() is true"))
    return out

PARA = "The file could not be saved because the disk is full. Free some space and try again."

@sb("1.27")
def wrapped_text():
    out = []
    for lab, w, maxl, clip in [("Today: one clipped line", 250, 1, True), ("Wrapped at word boundaries", 250, None, False),
                               ("Narrower: reflowed, taller", 160, None, False), ("max_lines = 2: last line truncated", 160, 2, False)]:
        c = C(w + 40, 130); lines = _wrap(c, PARA, w - 12, 13)
        if clip:
            c.rect(14, 12, w, 24, fill=WHITE); c.text(20, 14, PARA, BLACK, 13); c.rect(14 + w, 8, 60, 34, fill=PANEL, outline=None); c.line(13 + w, 12, 13 + w, 35)
        else:
            if maxl and len(lines) > maxl: lines = lines[:maxl - 1] + [_fit(c, " ".join(lines[maxl - 1:]), w - 12, 13)]
            c.rect(14, 12, w, 20 * len(lines) + 8, fill=WHITE)
            for n, l in enumerate(lines): c.text(20, 15 + n * 20, l, BLACK, 13)
        out.append((lab, c, None))
    return out

@sb("2.23")
def selectable_label():
    t = "Error 1042: connection timed out"
    a = C(300, 60); a.text(14, 18, t)
    b = C(300, 60); sx = 14 + b.tw("Error "); sw = b.tw("1042")
    b.text(14, 18, "Error "); b.rect(int(sx), 18, int(sw) + 1, 22, fill=BLACK, outline=None); b.text(sx, 18, "1042", WHITE); b.text(sx + sw, 18, ": connection timed out"); b.ibeam(int(sx + sw) + 2, 20)
    d = C(300, 60); d.text(14, 18, t); d.rect(14, 18, int(d.tw(t)) + 1, 22, fill=BLACK, outline=None); d.text(14, 18, t, WHITE)
    return [("1. A selectable label", a, None), ("2. Double-click selects a word", b, "SelectionChanged"), ("3. Ctrl+A, then Ctrl+C", d, "text copied to the clipboard")]

def _badge(c, x, y, text):
    w = max(16, int(c.tw(text, 11)) + 8); c.rect(x, y, w, 16, fill=BLACK); c.ctext(x, y, w, 16, text, WHITE, 11)

@sb("2.24")
def badges():
    a = C(150, 80); a.rect(30, 24, 40, 34, fill=WHITE); a.rect(40, 34, 20, 4, fill=BLACK, outline=None); a.rect(40, 42, 20, 4, fill=BLACK, outline=None); _badge(a, 60, 16, "3")
    a.rect(90, 24, 40, 34, fill=WHITE); a.ellipse(102, 33, 16, 16); _badge(a, 118, 16, "99+")
    b = C(260, 80); _tabs(b, 12, 14, 236, 56, ["Inbox", "Drafts", "Sent"], 0); b.rect(113, 18, 7, 7, fill=BLACK)
    d = C(210, 80); d.listbox(12, 8, 186, ["Inbox", "Updates", "Archive"], selected={1}, scroll=False); _badge(d, 168, 10, "12"); d.rect(168, 30, 24, 16, fill=WHITE); d.ctext(168, 30, 24, 16, "3", BLACK, 11)
    return [("Counts on image buttons (capped at 99+)", a, None), ("A dot on a tab", b, None), ("Counts on list rows", d, None)]

@sb("4.11")
def empty_state():
    a = C(220, 130); a.listbox(14, 12, 190, ["report.txt", "notes.md", "plan.pdf"], scroll=False)
    b = C(220, 130); b.rect(14, 12, 190, 104, fill=WHITE); b.ctext(14, 12, 190, 104, "No files yet", MID, 13)
    d = C(300, 130); d.rect(14, 12, 270, 24, fill=WHITE)
    for n, (t, x) in enumerate([("Name", 20), ("Size", 150), ("Modified", 200)]): d.text(x, 14, t, BLACK, 13)
    d.rect(14, 35, 270, 81, fill=WHITE); d.ctext(14, 35, 270, 81, "No matches", MID, 13)
    return [("A list with rows", a, None), ("Empty: the placeholder text", b, None), ("Empty table: headers stay", d, None)]

@sb("4.12")
def arithmetic():
    a = C(200, 56); x = a.labeled(12, 16, "Width:", 56); a.field(x, 14, 90, "730/2", caret=5, focused=True)
    b = C(200, 56); x = b.labeled(12, 16, "Width:", 56); b.field(x, 14, 90, "365")
    d = C(200, 56); x = d.labeled(12, 16, "Width:", 56); d.field(x, 14, 90, "730/", focused=True); d.rect(x - 1, 13, 92, 24, fill=None, width=2)
    return [("1. Type a calculation", a, None), ("2. Return: replaced by the result", b, "ValueChanged (365)"), ("Invalid: marked, not applied", d, None)]


# ---- Pushrod Showcase (Epic 12) ----
SHOW_PAGES = [("h", "CORE"), ("i", "Text"), ("i", "Layouts"), ("h", "STANDARD WIDGETS"), ("i", "Button"), ("i", "Check Box"), ("i", "Slider"), ("i", "Text Field"), ("h", "EXTRA WIDGETS"), ("i", "Tree View")]

def _showcase(w, h, sel, search="", pages=None, log=None, props=None):
    c = C(w, h); c.rect(0, 0, w, 24, fill=WHITE); c.ctext(0, 0, w, 24, "Pushrod Showcase", BLACK, 13)
    c.rect(0, 23, 170, h - 23, fill=WHITE)
    c.field(8, 32, 154, search, caret=len(search) if search else None, placeholder="Search widgets")
    y = 62
    for kind, t in (pages or SHOW_PAGES):
        if kind == "h": c.text(10, y + 3, t, DARK, 10); y += 20; continue
        if t == sel: c.rect(1, y, 168, 21, fill=BLACK, outline=None)
        c.text(18, y, t, WHITE if t == sel else BLACK, 13); y += 21
    bottom = h - (86 if log else 0); right = w - (190 if props else 0)
    c.text(186, 34, sel, BLACK, 17)
    if props:
        c.rect(right, 23, 190, bottom - 23, fill=WHITE); c.text(right + 8, 30, "Properties", BLACK, 13)
        for n, (k, v) in enumerate(props):
            ry = 56 + n * 26; c.text(right + 8, ry, k, BLACK, 12)
            if isinstance(v, bool): c.checkbox(right + 84, ry - 2, "", "on" if v else "off")
            else: c.field(right + 84, ry - 2, 96, v, h=20)
        c.button(right + 8, bottom - 34, 70, 24, "Reset")
    if log:
        c.rect(170, bottom, w - 170, 86, fill=WHITE); c.rect(170, bottom, w - 170, 20, fill=GRAY); c.text(178, bottom + 1, "Events", BLACK, 12)
        c.text(w - 130, bottom + 1, "Clear    Pause", BLACK, 12)
        for n, l in enumerate(log): c.text(178, bottom + 22 + n * 19, l, BLACK if n == len(log) - 1 else DARK, 12)
    return c

@sb("12.1", 1)
def showcase_shell():
    c = _showcase(640, 320, "Button"); c.text(186, 62, "A push button that runs an action when clicked.", DARK, 12)
    c.button(190, 96, 90, 26, "Normal"); c.button(292, 96, 90, 26, "Default", default=True); c.button(394, 96, 90, 26, "Disabled", disabled=True)
    c.button(190, 140, 90, 26, "Toggle", pressed=True); c.text(292, 144, "Clicked 3 times", BLACK, 13)
    c.button(540, 30, 80, 24, "Source")
    return [("One window: every widget and feature in the list, the selected page live on the right", c, None)]

@sb("12.1", 2)
def showcase_search():
    c = _showcase(640, 250, "Slider", search="sl", pages=[("h", "STANDARD WIDGETS"), ("i", "Slider"), ("h", "EXTRA WIDGETS"), ("i", "Range Slider")])
    c.slider(196, 90, 220, 0.4, ticks=10, value=40); c.slider(196, 140, 220, 0.7, disabled=True)
    return [("Typing 'sl' filters the page list across all groups", c, None)]

@sb("12.2")
def showcase_page():
    c = _showcase(640, 300, "Check Box"); c.text(186, 62, "Box with a check mark and label; optional mixed state.", DARK, 12)
    for n, (lab, kw) in enumerate([("Unchecked", {}), ("Checked", dict(state="on")), ("Mixed", dict(state="mixed")), ("Focused", dict(state="on", focused=True)), ("Disabled", dict(state="on", disabled=True))]):
        c.checkbox(196, 96 + n * 30, lab, **kw)
    c.group(380, 90, 230, 110, "Try it"); c.checkbox(396, 118, "Send me the newsletter", "on"); c.checkbox(396, 146, "Remember this choice")
    return [("The Check Box page: every state side by side, all live", c, "a test fails if a registered widget has no page")]

@sb("12.3")
def showcase_props():
    c = _showcase(700, 300, "Button", props=[("text", "Save all"), ("disabled", False), ("default", True), ("toggle", False), ("width", "110")])
    c.button(230, 110, 110, 28, "Save all", default=True); c.dotted(220, 100, 130, 48); c.pointer(300, 130)
    return [("Click a widget to select it; edit its properties and it updates at once", c, "properties come from introspection: no per-widget code")]

@sb("12.4")
def showcase_events():
    c = _showcase(640, 330, "Check Box", log=["12:01:07  Toggled { id: 14, checked: true }", "12:01:08  FocusChanged { id: 15, focused: true }", "12:01:09  Clicked { id: 21 }"])
    c.checkbox(196, 80, "Send me the newsletter", "on"); c.checkbox(196, 110, "Remember this choice", focused=True); c.button(196, 150, 90, 26, "Apply", pressed=True); c.pointer(250, 164)
    return [("Every event the page's widgets emit appears in the log, newest last", c, "engine events can be switched on")]

@sb("12.5")
def showcase_source():
    c = _showcase(640, 300, "Button"); c.button(540, 30, 80, 24, "Source", pressed=True); c.button(540, 60, 80, 24, "Copy")
    c.rect(186, 92, 436, 190, fill=WHITE)
    for n, l in enumerate(["fn build(ui: &mut Ui) -> WidgetId {", "    let save = ui.add(Button::new(\"Save\").default(true));", "    ui.on_click(save, |state, ui, _| {", "        state.clicks += 1;", "    });", "    save", "}"]):
        c.text(196, 100 + n * 22, l, BLACK, 12)
    return [("Source shows the page's real build function, embedded at compile time", c, None)]

@sb("12.6")
def showcase_layouts():
    def form(c, x, y, w):
        for n, (lab, val) in enumerate([("Name:", "Jane Doe"), ("E-mail:", "jane.doe@example.com"), ("Phone:", "555-0100")]):
            c.text(x, y + n * 32 + 2, lab, BLACK, 13); c.field(x + 62, y + n * 32, w - 62, val)
        c.button(x + w - 90, y + 104, 90, 26, "OK", default=True)
    a = _showcase(600, 270, "Layouts"); form(a, 196, 80, 380)
    b = _showcase(470, 270, "Layouts"); form(b, 196, 80, 250)
    return [("Form layout page", a, None), ("Window narrowed: the fields shrink, the labels stay aligned", b, None)]

# ---- Chassis assistant (Chassis Epic 9) ----
def _assist_panel(c, title, draw):
    """Replaces the inspector with an Assistant panel; `draw(c, x, y, w)` fills it."""
    x = CW_W - RIGHT_W
    c.rect(x, TOP, RIGHT_W, CW_H - TOP - STATUS_H, fill=WHITE, outline=None); c.line(x, TOP, x, CW_H - STATUS_H, GRAY)
    c.text(x + 10, TOP + 8, "ASSISTANT", DARK, 11); c.text(x + RIGHT_W - 22, TOP + 5, "×", DARK, 15)
    c.text(x + 10, TOP + 28, title, BLACK, 15)
    draw(c, x, TOP + 60, RIGHT_W)

def _phone_row(c, pending=False):
    """The widget an assistant adds to the Contact form: a Help button at the bottom left."""
    x, y = FORM_X + 24, FORM_Y + 230
    if pending:
        c.dotted(x - 3, y - 3, 96, 34); c.ctext(x, y, 90, 28, "Help", MID, 14)
    else:
        c.button(x, y, 90, 28, "Help")

def _tool_lines(c, x, y, w, lines):
    for kind, t in lines:
        if kind == "turn":
            c.rect(x, y, w, 22, fill=PANEL, outline=None); c.text(x + 10, y + 2, t, BLACK, 12); c.text(x + w - 44, y + 2, "Undo", (50, 80, 160), 12); y += 26
        else:
            c.text(x + 18, y, t, DARK, 12); y += 20
    return y

@sb("chassis-assistant", 1)
def chassis_assistant_activity():
    c, (x0, y0, w, h) = _chassis_window(status=["contacts.prsc", "ContactDialog · 10 widgets", "● Assistant connected: Claude Code", "Grid 8 px"])
    _ch_grid(c, x0, y0, w, h); _ch_form(c, selected=None); _phone_row(c)
    def draw(c, x, y, w):
        y = _tool_lines(c, x, y, w, [("turn", "Add a Help button at the bottom left"), ("", "get_form  ContactDialog"), ("", "describe_widget_type  button"),
                                     ("", "add_widget  Button  HelpButton"), ("", "set_properties  HelpButton  text"), ("", "render_form"),
                                     ("turn", "Make OK the default button"), ("", "set_properties  OkButton  default")])
        c.checkbox(x + 10, CW_H - STATUS_H - 70, "Review changes before applying"); c.button(x + 10, CW_H - STATUS_H - 38, 70, 26, "Stop", disabled=True)
    _assist_panel(c, "Claude Code", draw)
    return [("An assistant connected through MCP: the status bar says so, the form shows its edits, and the panel lists each turn's tool calls with Undo", c, None)]

@sb("chassis-assistant", 2)
def chassis_assistant_connect():
    c = C(620, 400); c.rect(0, 0, 620, 400, fill=PANEL); c.rect(0, 0, 620, 26, fill=WHITE); c.ctext(0, 0, 620, 26, "Connect an Assistant", BLACK, 13)
    c.checkbox(20, 42, "Allow assistants on this computer to connect to Chassis", "on")
    c.text(20, 80, "Address:", BLACK, 13); c.field(100, 78, 330, "http://127.0.0.1:47821/mcp"); c.button(440, 78, 70, 24, "Copy")
    c.text(20, 114, "Token:", BLACK, 13); c.field(100, 112, 330, "••••••••••••••••••••"); c.button(440, 112, 70, 24, "Copy"); c.button(518, 112, 90, 24, "Regenerate")
    _tabs(c, 20, 152, 580, 150, ["Claude Code", "Claude desktop app", "Other MCP client"], 0)
    c.text(36, 190, "Run this once in your project folder:", BLACK, 13)
    c.rect(36, 216, 470, 50, fill=WHITE); c.text(44, 220, "claude mcp add --transport http chassis \\", BLACK, 12); c.text(44, 240, "  http://127.0.0.1:47821/mcp --header \"Authorization: Bearer …\"", BLACK, 12)
    c.button(516, 216, 70, 24, "Copy")
    c.text(20, 316, "The assistant can read and change this project only. What is sent to a model is", DARK, 12); c.text(20, 334, "decided by your own client; Chassis sends nothing anywhere.", DARK, 12)
    c.text(20, 366, "Status: waiting for a client", BLACK, 13); c.button(430, 360, 80, 26, "Test"); c.button(520, 360, 80, 26, "Done", default=True)
    return [("Tools > Assistant > Connect: local address, token, and ready-to-paste setup; off until the box is checked", c, None)]

@sb("chassis-assistant", 3)
def chassis_assistant_review():
    c, (x0, y0, w, h) = _chassis_window(status=["contacts.prsc", "ContactDialog · 9 widgets", "● Assistant connected: Claude Code", "1 change waiting for review"])
    _ch_grid(c, x0, y0, w, h); _ch_form(c, selected=None); _phone_row(c, pending=True)
    c.rect(x0, y0, w, 34, fill=WHITE); c.line(x0, y0 + 34, x0 + w, y0 + 34, BLACK)
    c.text(x0 + 12, y0 + 6, "The assistant proposes 1 change to ContactDialog.", BLACK, 13)
    c.button(x0 + w - 190, y0 + 4, 80, 26, "Apply", default=True); c.button(x0 + w - 100, y0 + 4, 80, 26, "Discard")
    def draw(c, x, y, w):
        y = _tool_lines(c, x, y, w, [("turn", "Add a Help button at the bottom left")])
        c.text(x + 10, y, "Waiting for review:", BLACK, 12); y += 22
        for t in ["+ Button  HelpButton  \"Help\""]:
            c.checkbox(x + 14, y - 2, t, "on"); y += 24
        c.checkbox(x + 10, CW_H - STATUS_H - 70, "Review changes before applying", "on"); c.button(x + 10, CW_H - STATUS_H - 38, 70, 26, "Stop")
    _assist_panel(c, "Claude Code", draw)
    return [("Review mode: a proposed widget is a dotted outline until Apply; Discard drops it; each change can be unticked", c, "Apply commits one undo step")]

@sb("chassis-assistant", 4)
def chassis_assistant_chat():
    c, (x0, y0, w, h) = _chassis_window(status=["contacts.prsc", "ContactDialog · 10 widgets", "● Assistant: built in", "Grid 8 px"])
    _ch_grid(c, x0, y0, w, h); _ch_form(c, selected=None); _phone_row(c)
    def draw(c, x, y, w):
        def bubble(y, who, lines, mine):
            hh = 22 + 18 * len(lines); c.rect(x + 10, y, w - 20, hh, fill=PANEL if mine else WHITE)
            c.text(x + 18, y + 2, who, DARK, 11)
            for n, l in enumerate(lines): c.text(x + 18, y + 20 + n * 18, l, BLACK, 12)
            return y + hh + 8
        y = bubble(y, "You", ["Add a Help button at the bottom left"], True)
        y = bubble(y, "Assistant", ["Added a button named HelpButton", "at the bottom left, aligned with", "Cancel and OK."], False)
        c.button(x + 10, y, 70, 24, "Undo"); c.text(x + 90, y + 3, "1 change applied", DARK, 12); y += 36
        y = bubble(y, "You", ["When OK is clicked, check that", "the e-mail contains an @"], True)
        y = bubble(y, "Assistant", ["Writing on_ok_clicked…"], False)
        by = CW_H - STATUS_H - 96
        c.text(x + 10, by - 20, "Context: ContactDialog, OkButton", MID, 11)
        c.rect(x + 10, by, w - 20, 54, fill=WHITE); c.text(x + 16, by + 4, "Ask for a change…", MID, 13)
        c.button(x + w - 80, by + 60, 70, 26, "Send", default=True); c.button(x + 10, by + 60, 70, 26, "Stop")
    _assist_panel(c, "Chat", draw)
    return [("Optional chat drawer: the same tools, in one window, with your own API key", c, None)]

@sb("chassis-assistant", 5)
def chassis_assistant_settings():
    c = C(760, 560); c.rect(0, 0, 760, 560, fill=PANEL); c.rect(0, 0, 760, 26, fill=WHITE); c.ctext(0, 0, 760, 26, "Settings", BLACK, 13)
    c.listbox(10, 36, 150, ["General", "Designer", "Code", "Build", "Assistant"], selected={4}, scroll=False)
    x = 180; c.text(x, 34, "Assistant", BLACK, 17)
    rows = [("Allow assistants to connect", "check", True, False), ("Review changes before applying", "choice", "On", False),
            ("Confirm destructive actions", "choice", "Always", False), ("Group each turn as one undo step", "check", True, False),
            ("Validate against the widget registry", "choice", "Strict", False), ("Folders the tools can reach", "choice", "Project folder", False),
            ("Commands the build tool may run", "choice", "The project's build", False), ("Listen on", "choice", "This computer only", False),
            ("Require the token", "check", True, False), ("Show the connected indicator", "check", True, False), ("Keep the activity log", "choice", "This session", False)]
    y = 70
    for label, kind, val, _ in rows:
        c.text(x, y + 2, label, BLACK, 13)
        if kind == "check": c.checkbox(x + 290, y, "", "on" if val else "off")
        else: _choice(c, x + 290, y - 1, 200, val)
        y += 30
    c.text(x, y + 4, "Tools offered", BLACK, 13)
    for n, (t, on) in enumerate([("Read", True), ("Edit forms", True), ("Edit resources", True), ("Edit code", False), ("Build", True), ("Picture", True)]):
        c.checkbox(x + 290 + (n % 2) * 130, y + 2 + (n // 2) * 24, t, "on" if on else "off")
    y += 84
    c.line(x, y, 740, y, GRAY)
    c.text(x, y + 8, "A project's own settings can tighten these, never loosen them.", DARK, 12)
    c.button(x, 518, 140, 26, "Restore Defaults"); c.button(570, 518, 80, 26, "Cancel"); c.button(660, 518, 80, 26, "OK", default=True)
    d = C(470, 190); d.rect(0, 0, 470, 190, fill=PANEL); d.rect(0, 0, 470, 26, fill=WHITE); d.ctext(0, 0, 470, 26, "Chassis", BLACK, 13)
    d.ellipse(18, 42, 32, 32); d.ctext(18, 42, 32, 32, "!", BLACK, 18)
    d.text(64, 40, "Turn off review?", BLACK, 16)
    for n, l in enumerate(["The assistant's changes will be applied to your forms", "and code as they arrive. You can still undo each turn."]): d.text(64, 70 + n * 20, l, DARK, 12)
    d.button(270, 146, 90, 26, "Cancel", default=True); d.button(368, 146, 90, 26, "Turn Off")
    return [("Every check is a setting, with safe defaults", c, None), ("Lowering a protection asks once and says what changes", d, None)]

# ---- text input audit: password editing, paste, input methods, clipboard ----
def _pw(c, x, y, w, n, caret=None, sel=None, focused=True, label="Password:", lw=78):
    """A password field showing `n` bullets; caret/sel count bullets."""
    fx = c.labeled(x, y + 1, label, lw) if label else x
    c.field(fx, y, w, "•" * n, caret=caret, sel=sel, focused=focused)
    return fx

@sb("2.6", 4)
def password_editing():
    out = []
    for lab, kw, note in [
        ("1. Typed: a password with a space and a dash", dict(caret=14), None),
        ("2. Ctrl+Left (Option+Left on macOS)", dict(caret=0), "caret to the start: no word stops"),
        ("3. Shift+Ctrl+Right", dict(sel=(0, 14)), "selects to the end"),
        ("4. Double-click", dict(sel=(0, 14)), "selects everything"),
        ("5. Ctrl+Backspace at the end", dict(n=0, caret=0), "TextChanged; deletes to the start"),
        ("6. Ctrl+C or Ctrl+X", dict(sel=(0, 14)), "nothing copied, nothing cut"),
    ]:
        n = kw.pop("n", 14)
        c = C(300, 56); _pw(c, 10, 16, 190, n, **kw); out.append((lab, c, note))
    return out

@sb("2.6", 5)
def paste_one_edit():
    def clip(c, x, y, lines):
        h = 8 + 18 * len(lines); c.rect(x, y, 150, h, fill=(255, 255, 225))
        for n, l in enumerate(lines): c.text(x + 6, y + 3 + n * 18, l, DARK, 12)
    a = C(330, 96); x = a.labeled(10, 17, "Ship to:", 62); a.field(x, 16, 240, "", caret=0, focused=True)
    a.text(10, 52, "Clipboard:", DARK, 12); clip(a, 80, 50, ["Anytown", "Suite 4"])
    b = C(330, 96); x = b.labeled(10, 17, "Ship to:", 62); b.field(x, 16, 240, "Anytown Suite 4", caret=15, focused=True)
    d = C(330, 96); x = d.labeled(10, 17, "Ship to:", 62); d.field(x, 16, 240, "", caret=0, focused=True)
    e = C(330, 96); x = e.labeled(10, 17, "Date:", 62); e.field(x, 16, 120, "11/24/2026", caret=10, focused=True)
    e.text(10, 52, "Mask 99/99/9999, pasted 11/24/2026", DARK, 12)
    f = C(330, 96); x = f.labeled(10, 17, "ZIP:", 62); f.field(x, 16, 120, "12345", caret=5, focused=True)
    f.text(10, 52, "Max length 5, pasted 1234567", DARK, 12)
    return [("1. Before pasting two lines", a, None),
            ("2. Ctrl+V", b, "one TextChanged; line break becomes a space"),
            ("3. Ctrl+Z", d, "the whole paste is one undo step"),
            ("4. Paste into a mask", e, "checked as a whole, one TextChanged"),
            ("5. Paste longer than the limit", f, "truncated to fit (or rejected, if set)")]

@sb("1.19", 2)
def ime_password():
    a = C(330, 110); _pw(a, 10, 16, 200, 4, caret=4)
    a.rect(236, 70, 80, 22, fill=WHITE); a.d.text((244 * S, 73 * S), "あ → A", fill=DARK, font=_cjk(12))
    b = C(330, 110); _pw(b, 10, 16, 200, 7, caret=7)
    d = C(330, 110); d.text(12, 18, "Name:"); _ime_field(d, 62, 16, "", "にほんご")
    return [("1. Japanese input method on; password field focused", a, "input method off: no composition, no candidates"),
            ("2. Typing", b, "TextEntered for each key; nothing shown but bullets"),
            ("3. Focus moves to a normal field", d, "input method back on; CompositionUpdated")]

def _caps(c, x, y):
    c.tri(x + 2, y, 10, "up", DARK); c.rect(x + 4, y + 7, 6, 4, fill=DARK, outline=None); c.rect(x + 2, y + 13, 10, 2, fill=DARK, outline=None)

@sb("2.25")
def caps_lock_indicator():
    a = C(320, 90); _pw(a, 10, 16, 200, 5, caret=5)
    b = C(320, 90); fx = _pw(b, 10, 16, 200, 5, caret=5); _caps(b, fx + 180, 20); b.tooltip(fx + 92, 46, "Caps Lock is on")
    d = C(320, 90); _pw(d, 10, 16, 200, 5, focused=False)
    return [("1. Focused, Caps Lock off", a, None),
            ("2. Caps Lock on", b, "indicator inside the field; tooltip on hover"),
            ("3. Focus leaves", d, "indicator hidden")]

@sb("2.26")
def text_field_context_menu():
    a = C(330, 200); x = a.labeled(10, 17, "Name:", 54); a.field(x, 16, 220, "Jane Doe", sel=(5, 8), focused=True)
    a.menu(150, 44, 150, [("Cut", "Ctrl+X", ""), ("Copy", "Ctrl+C", ""), ("Paste", "Ctrl+V", ""), ("Delete", "", ""),
                          ("", "", "sep"), ("Select All", "Ctrl+A", "")], hover=1); a.pointer(146, 34)
    b = C(330, 200); _pw(b, 10, 16, 220, 8, sel=(0, 8))
    b.menu(150, 44, 150, [("Cut", "Ctrl+X", "disabled"), ("Copy", "Ctrl+C", "disabled"), ("Paste", "Ctrl+V", ""), ("Delete", "", ""),
                          ("", "", "sep"), ("Select All", "Ctrl+A", "")], hover=2); b.pointer(146, 34)
    return [("1. Right-click on a selection", a, "ContextMenuRequested; then Triggered(copy)"),
            ("2. In a password field", b, "Cut and Copy disabled while masked")]

@sb("1.29")
def primary_selection():
    a = C(330, 90); x = a.labeled(10, 13, "From:", 54); a.field(x, 12, 220, "Anytown", sel=(0, 7), focused=True)
    x = a.labeled(10, 53, "To:", 54); a.field(x, 52, 220, "")
    b = C(330, 90); x = b.labeled(10, 13, "From:", 54); b.field(x, 12, 220, "Anytown", sel=(0, 7))
    x = b.labeled(10, 53, "To:", 54); b.field(x, 52, 220, "Anytown", caret=7, focused=True); b.pointer(x + 80, 60)
    d = C(330, 90); _pw(d, 10, 30, 200, 6, sel=(0, 6))
    return [("1. Select text (X11 and Wayland)", a, "the selection becomes the primary selection"),
            ("2. Middle-click another field", b, "pasted there; TextChanged"),
            ("3. Selecting in a password field", d, "never offered as the primary selection")]

@sb("1.28")
def key_bindings():
    rows = [("Action", "Windows and Linux", "macOS"),
            ("Move by word", "Ctrl+Left / Ctrl+Right", "Option+Left / Option+Right"),
            ("Start / end of line", "Home / End", "Cmd+Left / Cmd+Right, Home / End"),
            ("Delete word", "Ctrl+Backspace / Ctrl+Delete", "Option+Delete / Fn+Option+Delete"),
            ("Delete to start of line", "(none)", "Cmd+Delete"),
            ("Select all", "Ctrl+A", "Cmd+A"),
            ("Copy / cut / paste", "Ctrl+C / X / V", "Cmd+C / X / V"),
            ("... and the older keys", "Ctrl+Insert, Shift+Delete, Shift+Insert", "(none)"),
            ("Undo / redo", "Ctrl+Z / Ctrl+Y or Ctrl+Shift+Z", "Cmd+Z / Cmd+Shift+Z"),
            ("Emacs keys", "(none)", "Ctrl+A / Ctrl+E / Ctrl+K")]
    cw = [190, 300, 290]; c = C(sum(cw) + 20, 26 * len(rows) + 20)
    for r, row in enumerate(rows):
        y = 10 + r * 26; x = 10
        for k, cell in enumerate(row):
            c.rect(x, y, cw[k], 26, fill=PANEL if r == 0 else WHITE)
            c.text(x + 6, y + 4, cell, BLACK, 13); x += cw[k]
    return [("Default bindings by platform (an application can replace any of them)", c, None)]


# ---- polish: pointer shapes, focus ring, validation, locale, motion, preferences, RTL, gestures ----
ERR = (176, 0, 0)

def cursor(c, x, y, kind):
    """Pushrod's own pointer artwork (flat, black with a white outline), drawn in a 20x20 cell at (x, y)."""
    def dbl(x1, y1, x2, y2):
        import math
        c.line(x1, y1, x2, y2, BLACK, 2)
        for (ax, ay, bx, by) in ((x1, y1, x2, y2), (x2, y2, x1, y1)):
            ang = math.atan2(ay - by, ax - bx)
            pts = [(ax, ay), (ax - 6 * math.cos(ang - 0.5), ay - 6 * math.sin(ang - 0.5)), (ax - 6 * math.cos(ang + 0.5), ay - 6 * math.sin(ang + 0.5))]
            c.poly(pts, fill=BLACK)
    cx, cy = x + 10, y + 10
    if kind == "arrow": c.pointer(x + 4, y + 1)
    elif kind == "text": c.ibeam(cx, y + 2)
    elif kind == "pointer":
        pts = [(x + 7, y + 1), (x + 10, y + 1), (x + 10, y + 8), (x + 17, y + 9), (x + 17, y + 15), (x + 14, y + 19),
               (x + 7, y + 19), (x + 3, y + 13), (x + 3, y + 10), (x + 7, y + 12)]
        c.poly(pts, fill=WHITE, outline=BLACK); c.d.line([(px * S, py * S) for px, py in pts + [pts[0]]], fill=BLACK, width=S)
        for fx in (12, 14): c.line(x + fx, y + 9, x + fx, y + 12)
    elif kind in ("wait", "progress"):
        ox = x + (6 if kind == "progress" else 0)
        if kind == "progress": c.pointer(x, y + 1)
        c.poly([(ox + 5, y + 3), (ox + 15, y + 3), (ox + 10, y + 10)], fill=WHITE, outline=BLACK)
        c.poly([(ox + 10, y + 10), (ox + 5, y + 17), (ox + 15, y + 17)], fill=BLACK)
        c.line(ox + 4, y + 3, ox + 16, y + 3); c.line(ox + 4, y + 17, ox + 16, y + 17)
    elif kind == "crosshair": c.line(cx, y + 1, cx, y + 19); c.line(x + 1, cy, x + 19, cy)
    elif kind == "move": dbl(cx, y + 1, cx, y + 19); dbl(x + 1, cy, x + 19, cy)
    elif kind == "ew": dbl(x + 1, cy, x + 19, cy)
    elif kind == "ns": dbl(cx, y + 1, cx, y + 19)
    elif kind == "nwse": dbl(x + 3, y + 3, x + 17, y + 17)
    elif kind == "nesw": dbl(x + 17, y + 3, x + 3, y + 17)
    elif kind == "col":
        c.line(cx - 1, y + 3, cx - 1, y + 17, BLACK, 2); c.line(cx + 2, y + 3, cx + 2, y + 17, BLACK, 2)
        c.poly([(x + 1, cy), (x + 6, cy - 4), (x + 6, cy + 4)], fill=BLACK); c.poly([(x + 20, cy), (x + 15, cy - 4), (x + 15, cy + 4)], fill=BLACK)
    elif kind == "row":
        c.line(x + 3, cy - 1, x + 17, cy - 1, BLACK, 2); c.line(x + 3, cy + 2, x + 17, cy + 2, BLACK, 2)
        c.poly([(cx, y + 1), (cx - 4, y + 6), (cx + 4, y + 6)], fill=BLACK); c.poly([(cx, y + 20), (cx - 4, y + 15), (cx + 4, y + 15)], fill=BLACK)
    elif kind in ("no", "nodrop"):
        if kind == "nodrop": c.pointer(x, y)
        ox = x + (6 if kind == "nodrop" else 2); oy = y + (6 if kind == "nodrop" else 2)
        c.ellipse(ox, oy, 14, 14, fill=WHITE, outline=BLACK, width=2); c.line(ox + 3, oy + 11, ox + 11, oy + 3, BLACK, 2)
    elif kind in ("grab", "grabbing"):
        if kind == "grab":
            pts = [(x + 4, y + 9), (x + 4, y + 4), (x + 7, y + 4), (x + 7, y + 8), (x + 7, y + 2), (x + 10, y + 2), (x + 10, y + 8),
                   (x + 10, y + 3), (x + 13, y + 3), (x + 13, y + 8), (x + 13, y + 5), (x + 16, y + 5), (x + 16, y + 15), (x + 13, y + 19),
                   (x + 7, y + 19), (x + 2, y + 13), (x + 2, y + 10)]
        else:
            pts = [(x + 4, y + 9), (x + 16, y + 9), (x + 16, y + 15), (x + 13, y + 19), (x + 7, y + 19), (x + 3, y + 14)]
        c.poly(pts, fill=WHITE, outline=BLACK); c.d.line([(px * S, py * S) for px, py in pts + [pts[0]]], fill=BLACK, width=S)
        if kind == "grabbing":
            for fx in (7, 10, 13): c.line(x + fx, y + 9, x + fx, y + 12)
    elif kind == "copy":
        c.pointer(x, y); c.rect(x + 11, y + 10, 9, 9, fill=WHITE); c.line(x + 15, y + 12, x + 15, y + 17); c.line(x + 13, y + 14, x + 18, y + 14)
    elif kind in ("zoomin", "zoomout"):
        c.ellipse(x + 2, y + 2, 12, 12, fill=WHITE, outline=BLACK, width=2); c.line(x + 12, y + 12, x + 18, y + 18, BLACK, 3)
        c.line(x + 5, y + 8, x + 11, y + 8)
        if kind == "zoomin": c.line(x + 8, y + 5, x + 8, y + 11)
    elif kind == "help": c.pointer(x, y); c.text(x + 11, y + 5, "?", BLACK, 13)
    elif kind == "cell": c.rect(cx - 2, y + 2, 4, 16, fill=WHITE); c.rect(x + 2, cy - 2, 16, 4, fill=WHITE); c.rect(cx - 2, cy - 2, 4, 4, fill=WHITE, outline=None)

@sb("9.9")
def pointer_shapes():
    kinds = [("arrow", "Arrow"), ("text", "Text"), ("pointer", "Link"), ("wait", "Wait"), ("progress", "Progress"), ("crosshair", "Crosshair"),
             ("move", "Move"), ("ew", "Resize E-W"), ("ns", "Resize N-S"), ("nwse", "Resize NW-SE"), ("nesw", "Resize NE-SW"), ("col", "Column"),
             ("row", "Row"), ("no", "Not allowed"), ("nodrop", "No drop"), ("copy", "Copy"), ("grab", "Grab"), ("grabbing", "Grabbing"),
             ("zoomin", "Zoom in"), ("zoomout", "Zoom out"), ("help", "Help"), ("cell", "Cell")]
    a = C(560, 4 * 56 + 10, bg=WHITE)
    for n, (k, lab) in enumerate(kinds):
        x = 10 + (n % 6) * 92; y = 8 + (n // 6) * 56
        a.rect(x + 30, y, 28, 28, fill=PANEL, outline=GRAY); cursor(a, x + 34, y + 4, k); a.ctext(x, y + 30, 88, 18, lab, DARK, 11)
    b = C(300, 150); b.rect(10, 10, 130, 130, fill=WHITE); b.rect(146, 10, 144, 130, fill=WHITE); b.rect(140, 10, 6, 130, fill=PANEL)
    cursor(b, 133, 60, "col"); b.text(20, 20, "Files", DARK, 12); b.text(156, 20, "Preview", DARK, 12)
    d = C(300, 150); cols = [("Name", 110), ("Size", 70), ("Kind", 100)]; x = 10
    for t, w in cols:
        d.rect(x, 20, w, 22, fill=WHITE); d.text(x + 6, 22, t, BLACK, 13); x += w
    for r in range(4): d.rect(10, 42 + r * 20, 280, 20, fill=WHITE)
    cursor(d, 110, 21, "col")
    e = C(300, 150); e.rect(10, 20, 120, 100, fill=WHITE); e.text(20, 26, "Trash", DARK, 12); e.rect(170, 20, 120, 100, fill=WHITE); e.dither(170, 20, 120, 100, GRAY)
    e.text(180, 26, "Read-only", DARK, 12); e.rect(60, 70, 60, 22, fill=PANEL); e.text(66, 72, "a.prsc", BLACK, 12); cursor(e, 214, 64, "nodrop")
    f = C(300, 150); f.field(20, 40, 220, "Jane Doe"); f.rect(222, 43, 16, 16, fill=WHITE, outline=None); f.text(225, 40, "×", DARK, 14)
    cursor(f, 80, 40, "text"); cursor(f, 226, 66, "arrow"); f.text(20, 80, "I-beam over the text, arrow over the clear button", DARK, 11)
    return [("Pushrod's own pointer set: the same artwork on every system", a, None),
            ("Split view: column-resize over the divider only", b, "PointerShapeChanged(col_resize)"),
            ("Table header edge: column resize", d, None),
            ("Dragging over a target that refuses", e, "DragOver(refused)"),
            ("Shape per region of one widget", f, None)]

@sb("1.31")
def keyboard_focus_ring():
    a = C(300, 90); a.button(20, 30, 90, 26, "Save", pressed=True); a.button(124, 30, 90, 26, "Cancel"); a.pointer(70, 46)
    b = C(300, 90); b.button(20, 30, 90, 26, "Save"); b.button(124, 30, 90, 26, "Cancel")
    d = C(300, 90); d.button(20, 30, 90, 26, "Save"); d.button(124, 30, 90, 26, "Cancel", focused=True)
    e = C(300, 90); e.button(20, 30, 90, 26, "Save"); e.button(124, 30, 90, 26, "Cancel", pressed=True); e.pointer(170, 46)
    return [("1. Click Save with the mouse", a, "Clicked"), ("2. After the click: no focus outline", b, "FocusChanged (outline hidden)"),
            ("3. Press Tab: the outline appears", d, "FocusChanged (outline shown)"), ("4. Click again: the outline hides", e, None)]

def _err_field(c, x, y, w, text, msg=None, focused=False):
    c.field(x, y, w, text, focused=focused)
    if msg:
        c.rect(x, y, w, 22, outline=ERR); c.rect(x + 1, y + 1, w - 2, 20, outline=ERR)
        c.text(x, y + 24, msg, ERR, 11)

@sb("6.14")
def form_validation():
    def form(c, name, email, name_msg=None, email_msg=None, summary=None, ok=True, focus=None):
        y0 = 10
        if summary:
            h = 20 + 18 * len(summary); c.rect(10, y0, 300, h, fill=WHITE, outline=ERR)
            c.text(18, y0 + 2, "Fix these before saving:", ERR, 12)
            for n, s in enumerate(summary): c.text(26, y0 + 20 + n * 18, "• " + s, BLACK, 12)
            y0 += h + 10
        c.text(14, y0 + 2, "Name:", BLACK, 13); _err_field(c, 70, y0, 230, name, name_msg, focus == "name")
        y1 = y0 + (44 if name_msg else 32)
        c.text(14, y1 + 2, "Email:", BLACK, 13); _err_field(c, 70, y1, 230, email, email_msg, focus == "email")
        y2 = y1 + (44 if email_msg else 32)
        c.button(210, y2 + 4, 90, 26, "OK", default=True, disabled=not ok)
    a = C(320, 200); form(a, "", "jo@", focus="email")
    b = C(320, 200); form(b, "", "jo@", email_msg="Enter a whole address, like jo@example.com", ok=False, focus=None)
    d = C(320, 260); form(d, "", "jo@", name_msg="Name is required", email_msg="Enter a whole address, like jo@example.com",
                          summary=["Name is required", "Email is not a whole address"], ok=False)
    e = C(320, 200); form(e, "Jo Example", "jo@example.com", ok=True)
    return [("1. Typing: no errors yet", a, None), ("2. Leaving an invalid field: mark and message", b, "ValidationChanged(email: invalid)"),
            ("3. Save pressed: summary; OK stays off", d, "ValidationFailed(2)"), ("4. All fixed: OK on", e, "ValidationChanged(valid)")]

@sb("1.33")
def locale_formatting():
    def panel(c, amount, date, opn, cancel, first):
        c.text(12, 12, "Amount:", BLACK, 13); c.field(90, 10, 120, amount)
        c.text(12, 44, "Due:", BLACK, 13); c.field(90, 42, 120, date)
        days = ["M", "T", "W", "T", "F", "S", "S"] if first == "mon" else ["S", "M", "T", "W", "T", "F", "S"]
        for n, dname in enumerate(days): c.ctext(12 + n * 26, 76, 26, 18, dname, DARK, 11)
        c.button(12, 108, 90, 24, opn); c.button(110, 108, 90, 24, cancel)
    a = C(230, 145); panel(a, "1,234.56", "11/24/2026", "Open", "Cancel", "sun")
    b = C(230, 145); panel(b, "1.234,56", "24.11.2026", "Öffnen", "Abbrechen", "mon")
    d = C(230, 145); panel(d, "1 234,56", "24/11/2026", "Ouvrir", "Annuler", "mon")
    return [("English (United States)", a, None), ("German (Germany)", b, None), ("French (France)", d, "LocaleChanged")]

@sb("1.34")
def animation():
    out = []
    for n, (ms, w) in enumerate([(0, 0), (60, 70), (120, 130), (180, 160)]):
        c = C(250, 120, bg=WHITE); c.rect(0, 0, 250, 120, fill=WHITE)
        if w: c.rect(0, 0, w, 120, fill=PANEL); c.text(8, 8, "Project"[: max(0, w // 12)], DARK, 12)
        c.text(w + 10, 50, "Editor", MID, 12)
        out.append((f"{ms} ms", c, "eased (ease-out)" if n == 1 else None))
    r = C(250, 120, bg=WHITE); r.rect(0, 0, 160, 120, fill=PANEL); r.text(8, 8, "Project", DARK, 12); r.text(170, 50, "Editor", MID, 12)
    out.append(("Reduced motion: opens at once", r, "no animation"))
    return out

@sb("8.3")
def system_preferences():
    a = C(260, 110); a.text(12, 14, "Name:", BLACK, 13); a.field(70, 12, 170, "Jane Doe"); a.checkbox(12, 46, "Subscribe", "on"); a.button(150, 74, 90, 26, "OK", default=True)
    b = C(260, 110, bg=WHITE); b.rect(0, 0, 260, 110, fill=WHITE)
    b.text(12, 14, "Name:", BLACK, 13); b.rect(70, 12, 170, 22, fill=WHITE, outline=BLACK, width=2); b.text(74, 13, "Jane Doe")
    b.rect(12, 46, 16, 16, fill=WHITE, outline=BLACK, width=2); b.rect(16, 50, 8, 8, fill=BLACK, outline=None); b.text(34, 44, "Subscribe")
    b.rect(150, 74, 90, 26, fill=WHITE, outline=BLACK, width=3); b.ctext(150, 74, 90, 26, "OK")
    d = C(260, 110, bg=(48, 48, 48)); d.rect(0, 0, 260, 110, fill=(48, 48, 48), outline=None)
    d.text(12, 14, "Name:", (230, 230, 230), 13); d.rect(70, 12, 170, 22, fill=(30, 30, 30), outline=(150, 150, 150)); d.text(74, 13, "Jane Doe", (230, 230, 230))
    d.rect(150, 74, 90, 26, fill=(70, 70, 70), outline=(200, 200, 200)); d.ctext(150, 74, 90, 26, "OK", (230, 230, 230))
    return [("Default", a, None), ("System high contrast: thicker borders, pure black and white", b, "PreferencesChanged(high_contrast)"),
            ("System dark mode (once theming exists)", d, "PreferencesChanged(dark)")]

@sb("5.11")
def right_to_left():
    a = C(320, 150); a.rect(0, 0, 320, 22, fill=WHITE); a.text(8, 2, "File   Edit", BLACK, 13)
    a.text(12, 36, "Name:", BLACK, 13); a.field(70, 34, 200, "Jane Doe"); a.scrollbar(296, 30, 110)
    a.button(150, 112, 70, 24, "OK", default=True); a.button(226, 112, 60, 24, "Cancel")
    b = C(320, 150); b.rect(0, 0, 320, 22, fill=WHITE); t = "Edit   File"; b.text(312 - b.tw(t, 13), 2, t, BLACK, 13)
    b.text(320 - 12 - b.tw("Name:", 13), 36, "Name:", BLACK, 13); b.field(50, 34, 200, ""); b.text(246 - b.tw("(text runs right to left)", 12), 36, "(text runs right to left)", DARK, 12)
    b.scrollbar(8, 30, 110); b.button(100, 112, 70, 24, "OK", default=True); b.button(34, 112, 60, 24, "Cancel")
    return [("Left to right", a, None), ("Right to left: rows, labels, scroll bar, menus, and button order mirror", b, "LayoutDirection(rtl)")]

@sb("9.12")
def gestures():
    def img(c, x, y, w, h, scale=1.0):
        c.rect(x, y, w, h, fill=WHITE)
        s2 = int(40 * scale); c.rect(x + w // 2 - s2 // 2, y + h // 2 - s2 // 2, s2, s2, fill=GRAY); c.ellipse(x + w // 2 - s2 // 4, y + h // 2 - s2 // 4, s2 // 2, s2 // 2, fill=MID)
    a = C(240, 150); img(a, 10, 10, 220, 130); a.ellipse(80, 60, 12, 12, fill=BLACK); a.ellipse(150, 90, 12, 12, fill=BLACK)
    a.line(70, 50, 84, 64); a.line(170, 110, 156, 96)
    b = C(240, 150); img(b, 10, 10, 220, 130, 2.0)
    d = C(240, 150); d.listbox(10, 10, 200, ["Row 31", "Row 32", "Row 33", "Row 34", "Row 35", "Row 36"], scroll=True)
    for k in range(3): d.line(224, 30 + k * 30, 224, 50 + k * 30, MID)
    return [("Pinch with two fingers", a, "Pinch(scale)"), ("Zoomed in", b, None), ("Flick: the list keeps scrolling, then slows", d, "Scrolled (kinetic)")]

@sb("10.7")
def tray_icon():
    def taskbar(c, y, w):
        c.rect(0, y, w, 28, fill=(60, 60, 60), outline=None); c.text(w - 60, y + 5, "4:12 PM", (230, 230, 230), 12)
        for k, x in enumerate((w - 150, w - 124)): c.rect(x, y + 7, 14, 14, fill=(150, 150, 150), outline=None)
        c.rect(w - 98, y + 4, 22, 20, fill=(90, 90, 90), outline=None)
        c.rect(w - 94, y + 7, 14, 14, fill=WHITE); c.rect(w - 91, y + 10, 8, 8, fill=BLACK, outline=None)
    a = C(360, 200, bg=(120, 140, 160)); a.rect(0, 0, 360, 200, fill=(120, 140, 160), outline=None); taskbar(a, 172, 360)
    a.text(12, 12, "(desktop; the application's window is hidden)", WHITE, 12)
    b = C(360, 200, bg=(120, 140, 160)); b.rect(0, 0, 360, 200, fill=(120, 140, 160), outline=None); taskbar(b, 172, 360)
    b.menu(150, 50, 170, [("Open Sync Tool", "", ""), ("Pause syncing", "", ""), ("", "", "sep"), ("Settings…", "", ""), ("Quit", "", "")], hover=1)
    b.pointer(268, 182)
    return [("Tray icon: Pushrod's own artwork", a, None),
            ("Left-click: a menu drawn by Pushrod (the OS menu where the platform can't)", b, "TrayClicked; then Triggered(pause)")]

@sb("10.8")
def system_notifications():
    a = C(330, 180, bg=WHITE); a.rect(0, 0, 330, 180, fill=WHITE); a.text(12, 12, "(application window, visible)", MID, 12)
    a.rect(120, 124, 200, 40, fill=WHITE); a.rect(120, 124, 4, 40, fill=BLACK, outline=None); a.text(134, 134, "Sync finished", BLACK, 13)
    b = C(330, 180, bg=(120, 140, 160)); b.rect(0, 0, 330, 180, fill=(120, 140, 160), outline=None)
    b.text(12, 12, "(window hidden or minimized)", WHITE, 12); b.rect(100, 40, 220, 64, fill=(245, 245, 245), outline=GRAY)
    b.text(112, 50, "Sync Tool", DARK, 12); b.text(112, 70, "Sync finished", BLACK, 13); b.text(112, 108, "drawn by the operating system", WHITE, 11)
    return [("Window visible: ui.notify() shows a toast", a, "ToastShown"), ("Window hidden: the same call uses the system's notification", b, "NotificationSent")]

@sb("10.10")
def sdl_canvas():
    import math
    def wave(c, x, y, w, h, cycles, phase):
        c.rect(x, y, w, h, fill=WHITE)
        mid = y + h / 2; amp = h / 2 - 8
        c.line(x + 1, mid, x + w - 2, mid, MID)
        pts = [(x + 1 + i, mid - math.sin(((i / (w - 2)) * cycles + phase) * 2 * math.pi) * amp) for i in range(w - 2)]
        c.d.line([(px * S, py * S) for px, py in pts], fill=BLACK, width=S)
    a = C(240, 120); wave(a, 15, 15, 210, 90, 2, 0.0)
    b = C(240, 120); wave(b, 15, 15, 210, 90, 2, 0.25)
    d = C(240, 120); wave(d, 15, 15, 210, 90, 3, 0.0); d.dotted(17, 17, 206, 86)
    e = C(240, 120); e.rect(15, 15, 210, 90, fill=WHITE); e.ctext(15, 15, 210, 90, "SDL canvas")
    return [("1. The closure draws with the SDL2 or SDL3 renderer, inside the widget", a, None),
            ("2. Continuous: drawn again on every frame", b, "Tick"),
            ("3. Tab gives it the focus; keys reach its event closure", d, "KeyPressed(Up)"),
            ("4. Headless backend: a labelled placeholder", e, None)]

def checkered_cube(c, x, y, w, h, turn):
    """A 3D canvas: cleared to gray, with a checkered cube in perspective (10.12 and 10.13)."""
    import math
    c.rect(x, y, w, h, fill=(230, 230, 230), outline=None)
    sn, cs = math.sin(turn * 2 * math.pi), math.cos(turn * 2 * math.pi)
    ts, tc = math.sin(0.5), math.cos(0.5)
    focal = 1 / math.tan(math.pi / 8)
    def place(p):
        px, py, pz = p
        px, pz = cs * px + sn * pz, -sn * px + cs * pz
        py, pz = tc * py - ts * pz, ts * py + tc * pz
        pz -= 3
        return (x + w / 2 + focal * px / -pz * h / 2, y + h / 2 - focal * py / -pz * h / 2, pz)
    faces = [((0, 0, 1), (1, 0, 0), (0, 1, 0)), ((0, 0, -1), (-1, 0, 0), (0, 1, 0)),
             ((1, 0, 0), (0, 0, -1), (0, 1, 0)), ((-1, 0, 0), (0, 0, 1), (0, 1, 0)),
             ((0, 1, 0), (1, 0, 0), (0, 0, -1)), ((0, -1, 0), (1, 0, 0), (0, 0, 1))]
    def corner(out, right, up, u, v):
        return place(tuple(out[i] * 0.5 + right[i] * (u - 0.5) + up[i] * (0.5 - v) for i in range(3)))
    # Far faces first, as the depth buffer would leave them.
    for out, right, up in sorted(faces, key=lambda f: corner(f[0], f[1], f[2], 0.5, 0.5)[2]):
        for i in range(4):
            for j in range(4):
                quad = [corner(out, right, up, (i + di) / 4, (j + dj) / 4) for di, dj in [(0, 0), (1, 0), (1, 1), (0, 1)]]
                c.poly([(q[0], q[1]) for q in quad], fill=WHITE if (i + j) % 2 == 0 else BLACK)

@sb("10.11")
def egui_widget():
    RAIL, FILL, TITLE = (224, 224, 224), (180, 180, 180), (232, 232, 232)
    def slider(c, x, y, value):
        c.rect(x, y + 5, 100, 8, fill=RAIL, outline=None); c.rect(x, y + 5, value * 10, 8, fill=FILL, outline=None)
        c.rect(x + value * 10 - 4, y + 1, 8, 16, fill=WHITE)
    def panel(c, x, y, name="Ada", level=6, caret=False, selected=False, w=220, h=176):
        """The egui panel: flat, square, black on white, in Pushrod's font."""
        c.rect(x, y, w, h, fill=WHITE)
        c.text(x + 10, y + 8, "egui panel", BLACK, 16)
        c.text(x + 10, y + 38, "Name", BLACK, 13); c.rect(x + 56, y + 36, 120, 22, fill=WHITE)
        if selected: c.rect(x + 60, y + 39, c.tw(name, 13) + 2, 16, fill=FILL, outline=None)
        c.text(x + 61, y + 38, name, BLACK, 13)
        if caret: c.line(x + 63 + c.tw(name, 13), y + 40, x + 63 + c.tw(name, 13), y + 54)
        c.rect(x + 10, y + 66, 14, 14, fill=RAIL); c.line(x + 13, y + 73, x + 16, y + 76); c.line(x + 16, y + 76, x + 21, y + 69)
        c.text(x + 30, y + 65, "Wide", BLACK, 13)
        slider(c, x + 10, y + 90, level); c.rect(x + 120, y + 88, 34, 22, fill=WHITE); c.ctext(x + 120, y + 88, 34, 22, f"{level}.0")
        c.line(x + 10, y + 120, x + w - 10, y + 120)
        c.rect(x + 10, y + 130, 60, 24, fill=WHITE); c.ctext(x + 10, y + 130, 60, 24, "Reset")
    a = C(420, 208)
    a.text(15, 20, "Pushrod text field:", BLACK, 13); a.field(15, 40, 150, "Ada"); a.button(15, 74, 90, 26, "Send")
    a.text(15, 116, "egui says: Ada, 6.0", BLACK, 13); panel(a, 185, 15)
    b = C(250, 208); panel(b, 15, 15, "Ada Lo", caret=True)
    d = C(250, 208); panel(d, 15, 15, "Ada", selected=True)
    e = C(250, 208); panel(e, 15, 15)
    e.rect(105, 85, 116, 92, fill=WHITE); e.rect(105, 85, 116, 28, fill=TITLE)
    e.poly([(112, 95), (122, 95), (117, 103)], fill=BLACK); e.text(140, 90, "Window", BLACK, 14)
    e.text(113, 119, "Over the panel", BLACK, 13); e.rect(113, 143, 58, 24, fill=WHITE); e.ctext(113, 143, 58, 24, "Button"); e.pointer(180, 97)
    f = C(250, 208); f.rect(15, 15, 220, 176, fill=WHITE); f.ctext(15, 15, 220, 176, "egui")
    return [("1. An egui panel beside Pushrod widgets: flat, square, in Pushrod's font", a, "ValueChanged"),
            ("2. Click a field and type; Tab goes on to egui's next widget, then leaves the panel", b, "ValueChanged"),
            ("3. Copy, cut and paste use the system clipboard", d, None),
            ("4. An egui window: drag its title bar inside the panel", e, None),
            ("5. A painter that draws no meshes: a labelled placeholder", f, None)]

@sb("10.12")
def gpu_canvas():
    cube = checkered_cube
    a = C(240, 150); cube(a, 15, 15, 210, 120, 0.1)
    b = C(240, 150); cube(b, 15, 15, 210, 120, 0.2)
    d = C(240, 150); cube(d, 15, 15, 210, 120, 0.1)
    d.rect(21, 21, 64, 22, fill=WHITE, outline=None); d.checkbox(25, 24, "Spin", state="on")
    e = C(240, 150); e.rect(15, 15, 210, 120, fill=WHITE); e.ctext(15, 15, 210, 120, "GPU canvas")
    return [("1. The closure renders 3D with SDL3's GPU API, depth-tested, inside the widget", a, None),
            ("2. Continuous: rendered again on every frame", b, "Tick"),
            ("3. Other widgets draw over and around it", d, "Toggled"),
            ("4. No GPU device, or the headless backend: a labelled placeholder", e, None)]

@sb("10.13")
def gl_canvas():
    cube = checkered_cube
    a = C(240, 170); cube(a, 15, 15, 210, 120, 0.1)
    b = C(240, 170); cube(b, 15, 15, 210, 120, 0.2)
    b.text(15, 143, "Render 0.29 ms, copy 0.28 ms", size=12)
    d = C(240, 170); cube(d, 15, 15, 210, 120, 0.1)
    d.rect(21, 21, 64, 22, fill=WHITE, outline=None); d.checkbox(25, 24, "Spin", state="on")
    e = C(240, 170); e.rect(15, 15, 210, 120, fill=WHITE); e.ctext(15, 15, 210, 120, "GL canvas")
    return [("1. The closure draws with OpenGL into an offscreen framebuffer, in a context of its own", a, None),
            ("2. Each frame is read back and copied into the widget; frame_time() says what it cost", b, "Tick"),
            ("3. Other widgets draw over and around it, on any SDL2 renderer", d, "Toggled"),
            ("4. No OpenGL 3.2, or the headless backend: a labelled placeholder", e, None)]

# ---- Chassis 22.7: handler recipes in the Code tab ------------------------------------------
def _recipes_button(c, x0):
    """The Recipes… button on the tab strip, after the Designer and Code tabs."""
    x = x0 + 10
    for t in ["Designer", "Code"]:
        x += int(c.tw(t, 13)) + 28 + 4
    c.rect(x + 10, TOP + 3, 84, 22, fill=PANEL, outline=BLACK)
    c.ctext(x + 10, TOP + 3, 84, 22, "Recipes\u2026", BLACK, 13)
    return x + 10

RECIPE_LINES = [
    [("if ", KW), ("let ", KW), ("Some(label) = widget_named(ui.widgets(), ", BLACK), ("\"StatusLabel\"", STR), (")", BLACK)],
    [("    .and_then(|id| ui.get_mut::<Text>(id))", BLACK)],
    [("{", BLACK)],
    [("    label.set_text(", BLACK), ("\"Ready\"", STR), (".to_string());", BLACK)],
    [("}", BLACK)],
]

def _clip_code(lines, n):
    """Cuts each line of code to n characters, as an editor scrolled to its left edge shows it."""
    out = []
    for toks in lines:
        row, left = [], n
        for t, color in toks:
            if left <= 0: break
            row.append((t[:left], color)); left -= len(t)
        out.append(row or [("", BLACK)])
    return out

def _recipes_dialog(c, x, y, query, rows, selected, title, summary, code, slots, message, insert=True):
    """The Recipes dialog, 720 x 460, at x, y."""
    W, H = 720, 460
    c.rect(x - 3, y - 3, W + 6, H + 6, fill=None, outline=BLACK, width=1)
    c.rect(x, y, W, H, fill=WHITE)
    c.text(x + 16, y + 12, title, BLACK, 13)
    c.field(x + 16, y + 40, 250, "      " + query, caret=len(query) + 6 if query else None, focused=True, h=24)
    _magnifier(c, x + 22, y + 46)
    if query: _clear_x(c, x + 250, y + 46)
    c.rect(x + 16, y + 74, 250, 312, fill=WHITE)
    for n, r in enumerate(rows):
        ry = y + 75 + n * 20
        if n == selected:
            c.rect(x + 17, ry, 248, 20, fill=BLACK, outline=None); c.text(x + 22, ry, r, WHITE, 13)
        else:
            c.text(x + 22, ry, r, BLACK, 13)
    dx, dw = x + 282, 422
    if selected is not None:
        c.text(dx, y + 40, rows[selected], BLACK, 16)
        for n, line in enumerate(summary): c.text(dx, y + 66 + n * 20, line, BLACK, 13)
        _code(c, dx, y + 110, dw, 196, lines=_clip_code(code, 46), guarded=tuple(range(1, len(code) + 1)), focused=False)
        c.rect(dx, y + 110, dw, 196, fill=None, outline=BLACK)
        for n, (label, value) in enumerate(slots):
            sy = y + 316 + n * 32
            c.text(dx, sy + 2, label, BLACK, 13); _choice(c, dx + 80, sy, 300, value)
    c.text(x + 16, y + H - 74, message, BLACK, 13)
    c.button(x + W - 16 - 84 - 8 - 84, y + H - 44, 84, 28, "Insert", default=True, disabled=not insert)
    c.button(x + W - 16 - 84, y + H - 44, 84, 28, "Cancel")

@sb("22.7", 1)
def chassis_recipes_button():
    ev = [("Clicked", "on_ok_button_clicked"), ("FocusGained", None), ("FocusLost", None),
          ("PointerEntered", None), ("PointerExited", None), ("KeyPressed", None)]
    c, (x0, y0, w, h) = _chassis_window(tab="Code", right_tab="Events", events=ev,
        status=["contacts.prsc", "contact_dialog.rs", "Ln 7, Col 5", "Rust", "Generated lines are read-only"])
    lines = [
        [("//! The handlers of the `ContactDialog` form.  Chassis adds a", COM)],
        [("//! function here for each event you handle.", COM)],
        [("", BLACK)],
        [("use ", KW), ("crate::AppState;", BLACK)],
        [("use ", KW), ("pushrod::engine::Ui;", BLACK)],
        [("", BLACK)],
        [("pub fn ", KW), ("on_ok_button_clicked", FN_), ("(state: &", BLACK), ("mut ", KW), ("AppState, ui: &", BLACK), ("mut ", KW), ("Ui<'_, AppState>) {", BLACK)],
        [("    ", BLACK)],
        [("}", BLACK)],
    ]
    c.rect(x0, y0, w, h, fill=WHITE, outline=None)
    _recipes_button(c, x0)
    _code(c, x0 + 1, y0 + 1, w - 2, h - 2, lines=lines, current=8, caret=(8, 4), guarded=(1, 2, 7, 9))
    return [("Code tab: Recipes\u2026 follows the tabs (and is Form > Recipes\u2026); it shows only with the Code tab", c, "Command::Recipes")]

@sb("22.7", 2)
def chassis_recipes_dialog():
    all_rows = ["Ask a yes or no question", "Check the fields before OK", "Clear the fields", "Close the window",
                "Confirm before closing", "Copy to the clipboard", "Enable a button when a field is filled",
                "Enable a widget with a check box", "Fill a list from a Vec", "Fill a table from a Vec",
                "Open a URL", "Open a file into a text area", "Put the cursor in a field"]
    a = C(752, 492, bg=MID)
    _recipes_dialog(a, 16, 16, "", all_rows, 3, "Recipes for ContactDialog",
                    ["Closes the window at once and ends the application, as a Quit button", "does."],
                    [[("ui.quit();", BLACK)]], [], "Insert puts the code in the handler at the caret.")
    b = C(752, 492, bg=MID)
    _recipes_dialog(b, 16, 16, "label", ["Ask a yes or no question", "Show text in a label", "Use the selected row of a list",
                    "Use what was typed in a field"], 1, "Recipes for ContactDialog",
                    ["Changes what a label says."], RECIPE_LINES, [("Label", "StatusLabel")],
                    "Insert puts the code in the handler at the caret.")
    d = C(752, 492, bg=MID)
    _recipes_dialog(d, 16, 16, "text area", ["Open a file into a text area", "Save a text area to a file"], 0,
                    "Recipes for ContactDialog",
                    ["Asks for a text file, then loads its text into a text area to read or", "edit."],
                    [[("ui.file_chooser(FileChooserMode::Open, ", BLACK), ("\".\"", STR), (", ", BLACK), ("\"*.txt\"", STR), (", |_state, ui, path| {", BLACK)],
                     [("    ", BLACK), ("let ", KW), ("Some(path) = path ", BLACK), ("else ", KW), ("{", BLACK)],
                     [("        ", BLACK), ("return", KW), (";", BLACK)],
                     [("    };", BLACK)]],
                    [("Area", "NotesArea (not on this form)")], "Insert puts the code in the handler at the caret.")
    e = C(752, 492, bg=MID)
    _recipes_dialog(e, 16, 16, "", all_rows, 0, "Recipes for ContactDialog",
                    ["Asks a question with Yes and No buttons, and shows the answer in a", "label."],
                    [[("ui.alert(", BLACK)], [("    AlertKind::Question,", BLACK)]], [("Label", "StatusLabel")],
                    "Put the caret inside a handler, then insert the recipe", insert=False)
    return [("1. Opened: every recipe by title; the search field has the keyboard", a, None),
            ("2. Search \"label\": title and summary words; the form's labels offered", b, "TextChanged \u2192 search"),
            ("3. No text area on the form: the fallback name is used", d, None),
            ("4. Caret outside every function: Insert is off, and the dialog says why", e, None)]

@sb("22.7", 3)
def chassis_recipes_inserted():
    lines = [
        [("use ", KW), ("crate::AppState;", BLACK)],
        [("use ", KW), ("pushrod::engine::Ui;", BLACK)],
        [("use ", KW), ("pushrod_widgets::text::Text;", BLACK)],
        [("use ", KW), ("pushrod::cache::WidgetCache;", BLACK)],
        [("", BLACK)],
        [("pub fn ", KW), ("on_ok_button_clicked", FN_), ("(state: &", BLACK), ("mut ", KW), ("AppState, ui: &", BLACK), ("mut ", KW), ("Ui<'_, AppState>) {", BLACK)],
    ] + [[("    ", BLACK)] + l for l in RECIPE_LINES] + [
        [("}", BLACK)],
        [("", BLACK)],
        [("/// Finds a widget of the window by its name: the name the form gives it, such as `OkButton`.", COM)],
        [("fn ", KW), ("widget_named", FN_), ("(widgets: &WidgetCache, name: &str) -> Option<WidgetId> {", BLACK)],
    ]
    a = C(860, 4 + len(lines) * LH + 6 + 28)
    _code(a, 14, 14, 832, 4 + len(lines) * LH + 6, lines=lines, first=4, current=10, caret=(10, 4), guarded=(9, 15))
    return [("Insert: the code at the caret, its use lines at the top, and the helper it calls once at the end; one undo step", a, "insert_recipe")]

@sb("chassis-icon-picker", 1)
def chassis_icon_picker():
    """The inspector's icon picker (#623): search, a flat grid of icons, names on hover."""
    def mark(c, x, y, i):
        # Stand-ins for the icons: one-weight lines and plain fills.
        fx, fy = x + 12, y + 12
        kind = i % 6
        if kind == 0: c.rect(fx, fy, 16, 16, fill=None)
        elif kind == 1: c.line(fx + 8, fy, fx + 8, fy + 16, width=2); c.line(fx, fy + 8, fx + 16, fy + 8, width=2)
        elif kind == 2: c.tri(fx, fy, 16, "right")
        elif kind == 3: c.ellipse(fx, fy, 16, 16, outline=BLACK, width=2)
        elif kind == 4: c.line(fx, fy + 4, fx + 16, fy + 4, width=2); c.line(fx, fy + 12, fx + 16, fy + 12, width=2)
        else: c.tri(fx, fy, 16, "down")

    def dialog(search="", count=22, hover=None, tip=None, page="1 / 1"):
        c = C(384, 352, bg=WHITE)
        c.rect(0, 0, 384, 352, fill=WHITE)
        c.text(16, 10, "Choose an icon for SaveButton")
        c.field(16, 40, 352, search, placeholder="Search icons", h=26, focused=True)
        for i in range(count):
            x, y = 16 + (i % 8) * 44, 76 + (i // 8) * 44
            c.rect(x, y, 40, 40, fill=WHITE)
            mark(c, x, y, i)
        if count == 0:
            c.text(16, 80, "No icon matches", DARK, 13)
        c.button(16, 308, 64, 28, "None")
        c.button(108, 308, 32, 28, "<", disabled=page == "1 / 1")
        c.ctext(144, 308, 64, 28, page, DARK, 13)
        c.button(212, 308, 32, 28, ">", disabled=page == "1 / 1")
        c.button(304, 308, 64, 28, "Cancel")
        if hover is not None:
            x, y = 16 + (hover % 8) * 44 + 24, 76 + (hover // 8) * 44 + 28
            c.pointer(x, y)
            w = int(c.tw(tip, 12)) + 12
            c.rect(x + 8, y + 20, w, 20, fill=WHITE)
            c.text(x + 14, y + 21, tip, BLACK, 12)
        return c

    return [("The picker: the bundled set and the project's lists", dialog(count=24, page="1 / 1"), None),
            ("Hover shows a name", dialog(count=24, hover=2, tip="save (bundled)"), None),
            ("Search narrows the grid", dialog(search="arrow", count=4), "a click sets the property")]

@sb("chassis-sample-data", 1)
def chassis_sample_data():
    """Sample data at design time (#628): a table filled from a file, set in the inspector."""
    rows = [("Jane Doe", "Springfield", "jane.doe@example.com"),
            ("John Doe", "Anytown", "john.doe@example.com"),
            ("Customer 3", "Springfield", "customer3@example.com"),
            ("Customer 4", "Anytown", "customer4@example.com")]

    def frame(filled, ship):
        c = C(640, 300, bg=WHITE)
        c.rect(0, 0, 369, 300, fill=(226, 226, 226), outline=None)
        c.rect(14, 20, 342, 168, fill=PANEL)
        c.rect(14, 20, 342, 24, fill=WHITE); c.ctext(14, 20, 342, 24, "Contacts", BLACK, 13)
        c.rect(24, 56, 322, 122, fill=WHITE)
        for i, title in enumerate(["Name", "City", "Email"]):
            x = 25 + i * 100
            c.text(x + 6, 60, title, BLACK, 12); c.line(x + 100, 57, x + 100, 80, BLACK)
        c.line(24, 80, 345, 80, BLACK)
        if filled:
            for n, row in enumerate(rows):
                for i, cell in enumerate(row):
                    text = cell if i < 2 else cell[:12] + "..."
                    c.text(31 + i * 100, 85 + n * 20, text, BLACK, 12)
        c.rect(21, 53, 328, 128, fill=None, outline=BLACK)

        c.line(369, 0, 369, 300, GRAY)
        x = 370
        c.text(x + 10, 8, "TableView1", BLACK, 17)
        y = _ch_head(c, x, 38, 270, "TABLE VIEW")
        y = _prop(c, x, y, 270, "columns", "Name, City, Email")
        y = _prop(c, x, y, 270, "row_height", "20")
        y = _prop(c, x, y, 270, "header_height", "24")
        y = _ch_head(c, x, y + 2, 270, "SAMPLE DATA")
        y = _prop(c, x, y, 270, "Sample file", "sample-data/table.csv" if filled else "")
        c.text(x + 10, y + 3, "Ship with app", DARK, 12)
        c.checkbox(x + 98, y + 1, "", state="on" if ship else "off"); y += 28
        c.text(x + 10, y + 3, "Data", DARK, 12)
        c.rect(x + 98, y, 162, 22, fill=WHITE); c.text(x + 104, y + 3, "Generate sample...", BLACK, 13)
        return c

    return [("No sample file: the table is empty, as when designed before", frame(False, False), None),
            ("Generate: a fictional file is written and shown; not shipped", frame(True, False), None),
            ("Ship with app: the rows are also saved into the form", frame(True, True), None)]

def _from_struct_dialog(c, x, y, rows, selected, preview, message, ready=True):
    """The New Form from Struct dialog, 720 x 400, at x, y."""
    W, H = 720, 400
    c.rect(x - 3, y - 3, W + 6, H + 6, fill=None, outline=BLACK, width=1)
    c.rect(x, y, W, H, fill=WHITE)
    c.text(x + 16, y + 12, "New form from struct", BLACK, 13)
    for lx, lw, items, hot in ((16, 250, rows, selected), (282, 422, preview, None)):
        c.rect(x + lx, y + 40, lw, 272, fill=WHITE)
        for n, r in enumerate(items):
            ry = y + 41 + n * 20
            if n == hot:
                c.rect(x + lx + 1, ry, lw - 2, 20, fill=BLACK, outline=None); c.text(x + lx + 6, ry, r, WHITE, 13)
            else:
                c.text(x + lx + 6, ry, r, BLACK, 13)
    c.text(x + 16, y + 320, message, BLACK, 13)
    c.button(x + W - 16 - 84 - 8 - 84, y + H - 44, 84, 28, "Create", default=True, disabled=not ready)
    c.button(x + W - 16 - 84, y + H - 44, 84, 28, "Cancel")

@sb("22.6", 1)
def chassis_from_struct():
    """New form from a struct (#626): File, then the dialog listing the project's structs."""
    rows = ["Member (crate::model::Member)", "Order (crate::shop::Order)"]
    a = C(752, 432, bg=MID)
    _from_struct_dialog(a, 16, 16, rows, 0,
                        ["Name: text field", "Age: whole number field", "Newsletter: check box",
                         "Skipped tags (Vec<String>): no form field for this type"],
                        "Create adds a form bound to crate::model::Member.")
    b = C(752, 432, bg=MID)
    _from_struct_dialog(b, 16, 16, ["Secret (crate::model::Secret)"], 0,
                        ["Skipped key (u8): the struct is private; make it pub"],
                        "This struct has no member a form can edit.", ready=False)
    d = C(392, 224, bg=MID)
    d.rect(16, 16, 360, 192, fill=WHITE)
    for n, (label, value) in enumerate([("Name", "Sample Person"), ("Age", "30")]):
        y = 28 + n * 34
        d.text(28, y + 4, label, BLACK, 13); d.field(104, y, 260, value, h=26)
    d.checkbox(104, 100, "Newsletter")
    d.button(180, 166, 90, 26, "Cancel")
    d.button(274, 166, 90, 26, "OK", default=True)
    return [("1. File > New Form from Struct...: the structs, the fields and the members skipped", a, "Command::NewFormFromStruct"),
            ("2. A struct with no editable member: Create is off", b, None),
            ("3. Create or Return: an ordinary form in a Form layout, opened in the designer", d, "one undo step")]

# ---- Chassis 22.4: common actions chosen in the Events tab ----------------------------------
def _events_list(c, x, y, w, rows):
    """The Events tab of the inspector: a dot, the event, the handler or add..., and the note."""
    c.rect(x, y, w, 30 + len(rows) * 26, fill=WHITE)
    c.text(x + 10, y + 8, "EVENTS   (dot = has code)", DARK, 11)
    y += 30
    for ev, handler, note in rows:
        if handler:
            c.ellipse(x + 12, y + 6, 8, 8, fill=BLACK, outline=None)
            c.text(x + 28, y + 2, ev, BLACK, 13); c.text(x + 132, y + 3, handler, DARK, 12)
            if note: c.text(x + 330, y + 3, note, DARK, 12)
        else:
            c.text(x + 28, y + 2, ev, DARK, 13); c.text(x + 132, y + 3, "add\u2026", MID, 12)
        c.line(x + 10, y + 24, x + w - 10, y + 24, (230, 230, 230))
        y += 26

def _action_dialog(c, x, y, title, kind, slots, preview, message="", ready=True):
    """The Action dialog, 560 x 340, at x, y: the Action choice, up to four slots, the preview."""
    W, H = 560, 340
    c.rect(x - 3, y - 3, W + 6, H + 6, fill=None, outline=BLACK, width=1)
    c.rect(x, y, W, H, fill=WHITE)
    c.text(x + 16, y + 12, title, BLACK, 13)
    rows = [("Action", kind, "choice")] + slots
    for n, (label, value, how) in enumerate(rows):
        ry = y + 44 + n * 34
        c.text(x + 16, ry + 3, label, BLACK, 13)
        if how == "choice":
            _choice(c, x + 116, ry, 428, value)
        else:
            c.field(x + 116, ry, 428, value, h=26)
    c.text(x + 16, y + 44 + 5 * 34, preview, DARK, 12)
    c.text(x + 16, y + H - 74, message, BLACK, 13)
    c.button(x + 16, y + H - 44, 96, 28, "Show Code", disabled=not ready)
    c.button(x + W - 16 - 96 - 8 - 96, y + H - 44, 96, 28, "OK", default=True, disabled=not ready)
    c.button(x + W - 16 - 96, y + H - 44, 96, 28, "Cancel")

@sb("22.4", 1)
def chassis_common_actions():
    """Common actions chosen in the inspector, written as Rust (#624)."""
    a = C(592, 244)
    _events_list(a, 16, 16, 560, [("Clicked", None, None), ("FocusGained", None, None),
                                  ("FocusLost", None, None), ("PointerEntered", None, None),
                                  ("PointerExited", None, None), ("KeyPressed", None, None)])
    b = C(592, 372, bg=MID)
    _action_dialog(b, 16, 16, "Clicked of OpenButton: on_open_button_clicked", "Show a form",
                   [("Form", "Settings", "choice"), ("Shown", "modal", "choice")],
                   "common_actions::show_form(ui, ids::forms::SETTINGS, true);")
    d = C(592, 372, bg=MID)
    _action_dialog(d, 16, 16, "Clicked of FillButton: on_fill_button_clicked", "Set a property",
                   [("Widget", "OkButton", "choice"), ("Property", "enabled", "choice"),
                    ("To", "a value", "choice"), ("Value", "yes", "field")],
                   "", "Type true or false.", ready=False)
    lines = [
        [("pub fn ", KW), ("on_open_button_clicked", FN_), ("(state: &", BLACK), ("mut ", KW), ("AppState, ui: &", BLACK), ("mut ", KW), ("Ui<'_, AppState>) {", BLACK)],
        [("    // Chassis action: show form Settings, modal", COM)],
        [("    // Chassis wrote this from the Events tab.  Change it, and it is yours.", COM)],
        [("    use ", KW), ("crate::generated::{common_actions, ids};", BLACK)],
        [("", BLACK)],
        [("    // Open the Settings form in a window of its own.  `true` makes it modal.", COM)],
        [("    common_actions::show_form(ui, ids::forms::SETTINGS, ", BLACK), ("true", KW), (");", BLACK)],
        [("}", BLACK)],
    ]
    e = C(592, 4 + len(lines) * LH + 6 + 28)
    _code(e, 14, 14, 564, 4 + len(lines) * LH + 6, lines=_clip_code(lines, 78), guarded=(1, 8))
    f = C(592, 192)
    _events_list(f, 16, 16, 560, [("Clicked", "on_open_button_clicked", "show form Settings, modal"),
                                  ("FocusGained", None, None),
                                  ("KeyPressed", "on_open_button_key_pressed", "edited in code"),
                                  ("PointerEntered", None, None)])
    return [("1. Events tab: a click on an event with no code opens the Action dialog", a, None),
            ("2. Show a form: the form, modal or not, and the Rust OK writes", b, None),
            ("3. Set a property: a value or another widget's property; OK waits for a value of the right kind", d, None),
            ("4. OK: short, commented Rust in the form's handler file; the form file is unchanged", e, "one undo step"),
            ("5. The tab tells Chassis's actions from handlers changed in code, which are never overwritten", f, None)]

# ---- Chassis in the browser (docs/ROADMAP_CHASSIS_WEB.md) --------------------------------
def _web_toolbar(c, hot=False):
    """The toolbar in a browser: Try It where the desktop has Run."""
    c.rect(162, 25, 300, 32, fill=PANEL, outline=None)
    x = 164
    for t in ["Undo", "Redo", "Try It", "SDL2", "SDL3"]:
        run = t == "Try It"
        w = int(c.tw(t, 12)) + (36 if run else 18)
        pressed = t == "SDL2" or (run and hot)
        c.button(x, 29, w, 24, "", pressed=pressed)
        fg = WHITE if pressed else BLACK
        c.text(x + 9, 32, t, fg, 12)
        if run: c.tri(x + w - 18, 36, 9, "right", fg)
        x += w + (10 if t in ("Redo", "Try It") else 4)

@sb("chassis-web", 1)
def chassis_web_reasons():
    """What a browser can't do is disabled, and its tooltip says why (#958)."""
    c, (x0, y0, w, h) = _chassis_window()
    _web_toolbar(c)
    _ch_grid(c, x0, y0, w, h); _ch_form(c)
    c.rect(258, 1, 38, 22, fill=BLACK, outline=None); c.text(264, 3, "Run", WHITE, 13)
    c.menu(258, 24, 220, [("Try It", "F5", ""), ("Stop", "Shift+F5", "disabled"), ("", "", "sep"),
                          ("SDL2", "", "check"), ("SDL3", "", "")], hover=1)
    c.rect(259, 48, 218, 22, fill=WHITE, outline=None); c.text(280, 49, "Stop", MID); c.text(416, 49, "Shift+F5", MID)
    c.line(264, 91, 267, 94, BLACK, 2); c.line(267, 94, 273, 86, BLACK, 2)
    c.pointer(330, 58)
    c.tooltip(342, 82, "Not in a browser: it has no Rust compiler, so no program runs here to stop")
    return [("In a page: Run is Try It; a command that needs a compiler or another program is disabled, never missing, and says why", c, None)]

@sb("chassis-web", 2)
def chassis_web_try_it():
    """Try It: the open form, live, in a dialog over the designer (#958)."""
    c, (x0, y0, w, h) = _chassis_window()
    _web_toolbar(c)
    _ch_grid(c, x0, y0, w, h); _ch_form(c, selected=None, has_code=())
    W, H = 442, 366
    x, y = (CW_W - W) // 2, (CW_H - H) // 2
    c.rect(x, y, W, H, fill=PANEL)
    c.rect(x, y, W, 26, fill=WHITE); c.ctext(x, y, W, 26, "Try It: ContactDialog", BLACK, 13)
    fx, fy = x + 1, y + 26
    for n, (lab, val) in enumerate([("Name:", "Jane Doe"), ("E-mail:", "jane.doe@example.com"), ("Phone:", "555-0100")]):
        yy = fy + 24 + n * 36
        c.text(fx + 24, yy + 3, lab, BLACK, 13); c.field(fx + 100, yy, 300, val, caret=8 if n == 0 else None)
    c.checkbox(fx + 100, fy + 134, "Send me product updates", state="on")
    c.line(fx + 16, fy + 176, fx + 424, fy + 176, GRAY)
    c.button(fx + 230, fy + 206, 90, 28, "Cancel"); c.button(fx + 330, fy + 206, 90, 28, "OK", default=True)
    c.line(x, y + H - 40, x + W, y + H - 40, BLACK)
    c.text(x + 8, y + H - 30, "Handlers run once the project is built", DARK, 12)
    c.button(x + W - 88, y + H - 33, 80, 26, "Close")
    return [("Try It, F5, or Preview: the form with live widgets in the page; Close or Escape puts the designer back", c, None)]

def _kept_window(state="Kept in this browser", name="contacts.prsc"):
    """Chassis in a page that keeps projects: Download Project after Save, and where the project is."""
    c, (x0, y0, w, h) = _chassis_window(status=[
        name, "ContactDialog · 9 widgets", "OkButton (Button)  x 320  y 230  90 × 28", "Grid 8 px", state])
    c.rect(152, 25, 500, 32, fill=PANEL, outline=None)
    x = 152
    for t in ["Download Project", None, "Undo", "Redo", None, "Try It", "SDL2", "SDL3"]:
        if t is None:
            c.line(x + 3, 30, x + 3, 52, GRAY); x += 10; continue
        run, on = t == "Try It", t == "SDL2"
        w0 = int(c.tw(t, 12)) + (36 if run else 18)
        c.button(x, 29, w0, 24, "", pressed=on); c.text(x + 9, 32, t, WHITE if on else BLACK, 12)
        if run: c.tri(x + w0 - 18, 36, 9, "right")
        x += w0 + 4
    _ch_grid(c, x0, y0, w, h); _ch_form(c)
    return c

@sb("chassis-web", 3)
def chassis_web_projects():
    """Projects kept in the browser: the recent projects, and Open and Download Project (#959)."""
    a = _kept_window()
    a.rect(1, 1, 42, 22, fill=BLACK, outline=None); a.text(10, 3, "File", WHITE, 13)
    a.menu(1, 24, 240, [("New", "Ctrl+N", ""), ("New from Template…", "", ""), ("Open", "Ctrl+O", ""),
                        ("Open Recent", "", "sub"), ("New Form from Struct…", "", ""), ("Import Form…", "", ""),
                        ("Save", "Ctrl+S", ""), ("Download Project", "", ""), ("", "", "sep"),
                        ("Quit", "Ctrl+Q", "disabled")], hover=3)
    a.menu(240, 91, 160, [("contacts", "", ""), ("hello", "", ""), ("tip-calculator", "", "")], hover=0)
    b = _kept_window(name="contacts.prsc *")
    x, y, w, h = 330, 250, 360, 140
    b.rect(x - 4, y - 4, w + 8, h + 8, fill=None, outline=BLACK); b.rect(x - 3, y - 3, w + 6, h + 6, fill=None, outline=WHITE, width=2)
    b.window(x, y, w, h)
    b.poly([(x + 16, y + 44), (x + 40, y + 44), (x + 28, y + 22)], fill=(250, 200, 0), outline=BLACK); b.text(x + 25, y + 26, "!", BLACK, 13)
    b.text(x + 56, y + 14, "Download contacts?")
    b.text(x + 56, y + 38, "The browser may clear its latest", DARK, 13)
    b.text(x + 56, y + 56, "changes. Download a copy to keep.", DARK, 13)
    b.button(x + w - 190, y + h - 40, 90, 26, "Download", default=True); b.button(x + w - 84, y + h - 40, 70, 26, "Later")
    d = C(760, 74, bg=WHITE)
    d.text(10, 8, "Projects are kept in this browser, on this computer. Nothing is uploaded.", BLACK, 13)
    d.text(10, 28, "The browser may clear them, and a private window always does: use Download Project for a copy of your own.", BLACK, 13)
    d.text(10, 50, "Running. Click Chassis to type into it.", DARK, 13)
    e = C(760, 26)
    ex = 10
    for part in ["contacts.prsc *", "ContactDialog · 9 widgets", "Grid 8 px", "Not kept: use Download Project"]:
        e.text(ex, 4, part, DARK, 12); ex += e.tw(part, 12) + 14; e.line(ex - 7, 4, ex - 7, 20, GRAY)
    return [("1. Open takes a zip from the computer (or drop one on the page); Open Recent lists the projects kept here", a, "Command::DownloadProject saves a zip"),
            ("2. After half an hour of changes with no download, a reminder", b, "Later asks again in half an hour"),
            ("3. Above the window, the page says where projects are", d, None),
            ("4. When the browser can't keep the project, the status bar says so", e, None)]

@sb("chassis-web", 4)
def chassis_web_manners():
    """Browser manners: other keys in the menus, and what the page says about its limits (#960)."""
    a = _kept_window()
    a.rect(1, 1, 42, 22, fill=BLACK, outline=None); a.text(10, 3, "File", WHITE, 13)
    a.menu(1, 24, 260, [("New", "Alt+Shift+N", ""), ("New from Template…", "", ""), ("Open", "Ctrl+O", ""),
                        ("Open Recent", "", "sub"), ("New Form from Struct…", "", ""), ("Import Form…", "", ""),
                        ("Save", "Ctrl+S", ""), ("Download Project", "", ""), ("", "", "sep"),
                        ("Quit", "Ctrl+Q", "disabled")], hover=0)
    b = _kept_window()
    b.rect(258, 1, 38, 22, fill=BLACK, outline=None); b.text(264, 3, "Run", WHITE, 13)
    b.menu(258, 24, 220, [("Try It", "Alt+Shift+R", ""), ("Stop", "Shift+F5", "disabled"), ("", "", "sep"),
                          ("SDL2", "", "check"), ("SDL3", "", "")], hover=0)
    for c in (a, b):
        hint = "ContactDialog   Alt+Shift+S switches"
        c.rect(690, 66, 225, 18, fill=PANEL, outline=None)
        c.text(910 - c.tw(hint, 12), 67, hint, MID, 12)
    d = C(760, 96, bg=WHITE)
    d.text(10, 8, "Chassis is drawn as a picture, so a screen reader can't read it. The desktop", BLACK, 13)
    d.text(10, 28, "version works with one:", BLACK, 13)
    d.text(10 + d.tw("version works with one: ", 13), 28, "get desktop Chassis", NOTE, 13)
    d.text(10, 52, "Keys: the browser keeps some, so New is Alt+Shift+N, Try It Alt+Shift+R, …", DARK, 13)
    d.text(10, 72, "Touch: a tablet is fine for looking and trying; designing is meant for a mouse.", DARK, 13)
    return [("1. New has other keys: the browser keeps Ctrl+N", a, None),
            ("2. So does Try It: F5 reloads a page", b, None),
            ("3. The page says what doesn't work, above and below the window", d, None)]

def _try_header(c, w):
    """The top of Try Chassis, always in sight: the name, the mark, and Install Chassis."""
    c.text(10, 10, "Try Chassis", BLACK, 18)
    c.rect(118, 12, 92, 20, fill=None, outline=NOTE); c.ctext(118, 12, 92, 20, "Experimental", NOTE, 12)
    # A narrow page wraps the button to a line of its own.
    c.button(w - 134, 8 if w >= 400 else 40, 124, 28, "Install Chassis")

@sb("chassis-web", 5)
def chassis_web_try_page():
    """Try Chassis: the hint, the loading bar with the size, and what a phone gets (#962)."""
    hint = [("1. Drop a button", "drag Button onto the form."), ("2. Change its text", "in the inspector."),
            ("3. See the code", "double-click the button.")]
    def top():
        c = C(760, 270)
        _try_header(c, 760)
        x = 10
        for head, rest in hint:
            c.text(x, 46, head, BLACK, 12); c.text(x, 62, rest, DARK, 12); x += 250
        return c
    a = top()
    a.text(10, 90, "Loading Chassis: 3.1 of 6.0 MB", DARK, 12)
    a.progress(10, 110, 740, frac=0.52, h=12)
    a.rect(10, 130, 740, 130, fill=WHITE, outline=GRAY)
    b = top()
    b.rect(10, 90, 740, 170, fill=WHITE, outline=GRAY)
    b.rect(10, 90, 740, 18, fill=PANEL); b.text(16, 91, "File   Edit   View   Form   Project   Run   Tools   Help", BLACK, 11)
    b.rect(10, 108, 150, 152, fill=PANEL); b.text(16, 114, "PALETTE", DARK, 11)
    for n, t in enumerate(["Label", "Button", "Check Box", "Text Field"]):
        b.text(28, 136 + n * 22, t, BLACK, 12)
    b.rect(180, 120, 420, 128, fill=PANEL); b.rect(180, 120, 420, 20, fill=WHITE); b.ctext(180, 120, 420, 20, "MainWindow", BLACK, 12)
    b.text(192, 148, "Drag a Button from the palette onto this form.", BLACK, 12)
    b.button(250, 190, 90, 26, "Button"); b.pointer(318, 205)
    b.rect(620, 108, 130, 152, fill=PANEL); b.text(626, 114, "INSPECTOR", DARK, 11); b.text(626, 136, "text  Button", BLACK, 12)
    p = C(300, 420)
    _try_header(p, 300)
    p.text(10, 74, "Chassis needs a larger screen and a mouse", BLACK, 13)
    p.text(10, 92, "or trackpad. This is what it looks like:", BLACK, 13)
    p.rect(10, 116, 280, 186, fill=WHITE); p.rect(10, 116, 280, 14, fill=PANEL)
    p.rect(10, 130, 62, 172, fill=PANEL); p.rect(92, 146, 150, 130, fill=PANEL); p.rect(228, 130, 62, 172, fill=PANEL)
    p.button(10, 318, 130, 28, "Load it anyway")
    return [("1. While it loads: the size, and a three-step hint", a, "Install Chassis stays in sight as the page scrolls"),
            ("2. The sample project, ready: drop a button", b, None),
            ("3. On a phone: a picture, and nothing big is sent", p, None)]

# ---- Chassis 27.1: import a form from another tool ------------------------------------------
def _sign_in_form(c, x, y):
    """The form of the 27.1 mockup, 320 x 200, at x, y."""
    c.rect(x, y, 320, 200, fill=WHITE, outline=None)
    c.text(x + 16, y + 20, "User name", BLACK, 13); c.field(x + 104, y + 16, 192, "Jane Doe", h=26)
    c.checkbox(x + 104, y + 52, "Remember me")
    c.group(x + 16, y + 84, 280, 48, "clock: Clock1")
    c.button(x + 212, y + 152, 84, 28, "Sign in")

def _import_dialog(c, x, y, message, rows, selected=None, form=_sign_in_form):
    """The Import Form dialog, 860 x 480, at x, y: the preview of a form, and the report beside it."""
    W, H = 860, 480
    c.rect(x - 3, y - 3, W + 6, H + 6, fill=None, outline=BLACK, width=1)
    c.rect(x, y, W, H, fill=WHITE)
    c.text(x + 16, y + 12, "Import form", BLACK, 13)
    c.rect(x + 16, y + 40, 420, 352, fill=PANEL)
    form(c, x + 17, y + 41)
    c.rect(x + 452, y + 40, 392, 352, fill=WHITE)
    for n, r in enumerate(rows):
        ry = y + 41 + n * 20
        if n == selected:
            c.rect(x + 453, ry, 390, 20, fill=BLACK, outline=None); c.text(x + 458, ry, r, WHITE, 13)
        else:
            c.text(x + 458, ry, r, BLACK, 13)
    c.text(x + 16, y + 400, message, BLACK, 13)
    c.button(x + W - 16 - 84 - 8 - 84, y + H - 44, 84, 28, "Import", default=True)
    c.button(x + W - 16 - 84, y + H - 44, 84, 28, "Cancel")

@sb("27.1", 1)
def chassis_import_form():
    """Import a form (#927): File, then the preview with the report; then Suggest a Layout."""
    rows = ["Brought across (5)", "    Login: the form", "    UserLabel: label is a text, with text",
            "    UserName: textfield is a text field, with text", "    Remember: checkbox is a check box, with text",
            "    SignIn: button is a button, with text",
            "Changed (1)", "    SignIn: named \"Sign In\" in the original",
            "Not supported (2)", "    Clock1: clock has no match in Pushrod; a labelled...",
            "    Clock1: interval = 500"]
    a = C(892, 512, bg=MID)
    _import_dialog(a, 16, 16, "login.form.json: 5 brought across, 1 changed, 2 not supported", rows)
    b = C(892, 512, bg=MID)
    _import_dialog(b, 16, 16, "Clock1: clock has no match in Pushrod; a labelled placeholder is in its place", rows, selected=9)
    d = C(432, 160, bg=MID)
    d.rect(13, 13, 406, 134, fill=None); d.rect(16, 16, 400, 128, fill=WHITE)
    d.text(32, 32, "The form could not be imported", BLACK, 13)
    d.text(32, 60, "login.form.json: it is damaged: EOF while parsing", BLACK, 13)
    d.button(316, 100, 84, 28, "OK", default=True)
    e = C(352, 232, bg=MID)
    e.rect(16, 16, 320, 200, fill=WHITE)
    for ry, rh in ((36, 26), (72, 20), (104, 48), (172, 28)):
        e.dotted(28, ry - 4, 296, rh + 8)
    e.text(32, 40, "User name", BLACK, 13); e.field(120, 36, 192, "Jane Doe", h=26)
    e.checkbox(120, 72, "Remember me")
    e.group(32, 104, 280, 48, "clock: Clock1")
    e.button(228, 172, 84, 28, "Sign in")
    return [("1. File > Import Form...: the form as it will be, and what came across", a, "Command::ImportForm"),
            ("2. A line of the report is shown in full below", b, None),
            ("3. A damaged file: a message, and nothing changes", d, None),
            ("4. Form > Suggest a Layout: rows in a column, on request", e, "one undo step")]

# ---- Chassis 27.2: import Visual Basic forms -------------------------------------------------
def _vb_form(c, x, y):
    """The form of the 27.2 mockup, 400 x 230, at x, y: a control array, a group, and a placeholder."""
    c.rect(x, y, 400, 230, fill=PANEL, outline=None)
    c.group(x + 12, y + 8, 180, 168, "Keypad")
    for n in range(9):
        c.button(x + 24 + n % 3 * 54, y + 36 + n // 3 * 44, 46, 36, str(n + 1))
    c.text(x + 208, y + 16, "Total", BLACK, 13); c.field(x + 208, y + 36, 176, "0", h=26)
    c.checkbox(x + 208, y + 72, "Round")
    c.group(x + 208, y + 98, 204, 78, "MSComctlLib.Slider: Slider1")
    c.button(x + 300, y + 190, 84, 28, "OK", mn=0)

@sb("27.2", 1)
def chassis_import_visual_basic():
    """Import a Visual Basic form (#928): the dialog of 27.1, a missing .frx, a binary file, the code."""
    rows = ["Brought across (14)", "    Form1: the form", "    Digit_1: CommandButton is a button, with C...",
            "    Digit_2: CommandButton is a button, with C...",
            "Changed (2)", "    Digit_1: named \"Digit(1)\" in the original",
            "    Round: its height of 13 is now 20, which its...",
            "Not supported (3)", "    Slider1: MSComctlLib.Slider has no match in...",
            "    Timer1: a Timer is nothing to see, so it is not...",
            "    Logo: its Picture is in Calc.frx: it is not besi..."]
    a = C(892, 512, bg=MID)
    _import_dialog(a, 16, 16, "Calc.frm: 14 brought across, 2 changed, 3 not supported", rows, form=_vb_form)
    b = C(892, 512, bg=MID)
    _import_dialog(b, 16, 16, "Logo: its Picture is in Calc.frx: it is not beside the form", rows, selected=10, form=_vb_form)
    d = C(562, 180, bg=MID)
    d.rect(13, 13, 536, 154, fill=None); d.rect(16, 16, 530, 148, fill=WHITE)
    d.text(32, 32, "The form could not be imported", BLACK, 13)
    d.text(32, 60, "OLD.FRM: it is in the binary format of early versions; open it in Visual Basic,", BLACK, 13)
    d.text(32, 80, "save it with Save As Text chosen, then import it again", BLACK, 13)
    d.button(446, 120, 84, 28, "OK", default=True)
    e = C(562, 250, bg=WHITE)
    for n, line in enumerate(["// Imported from Digit_Click", "//     Private Sub Digit_Click(Index As Integer)",
                              "//         Total.Text = Total.Text & Digit(Index).Caption", "//     End Sub",
                              "pub fn digit_click(state: &mut AppState, ui: &mut Ui<'_, AppState>, index: usize) {", "}", "",
                              "pub fn on_digit_1_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {",
                              "    digit_click(state, ui, 1);", "}"]):
        e.text(12, 12 + n * 22, line, DARK if line.startswith("//") else BLACK, 12)
    return [("1. File > Import Form...: a .frm file, in the dialog every format uses", a, "Command::ImportForm"),
            ("2. The .frx file is missing: reported, and the rest still comes", b, None),
            ("3. The binary format of early versions: how to save it as text", d, None),
            ("4. The code: Basic as comments; a control array shares one function", e, None)]

# ---- Chassis 27.3: import Delphi and Lazarus forms -------------------------------------------
def _delphi_form(c, x, y, w=400, h=230):
    """The form of the 27.3 mockup, w x h, at x, y: panels aligned to its edges, and a list between them."""
    c.rect(x, y, w, h, fill=PANEL, outline=None)
    c.button(x + 8, y + 8, 72, 28, "New", mn=0); c.button(x + 88, y + 8, 72, 28, "Save", mn=0)
    c.rect(x, y + 44, 120, h - 88, fill=WHITE)
    for n, t in enumerate(["Orders", "Customers", "Articles"]):
        c.text(x + 8, y + 50 + n * 20, t, BLACK, 13)
    c.rect(x + 120, y + 44, w - 120, h - 88, fill=WHITE)
    c.rect(x + 120, y + 44, w - 120, 22, fill=PANEL); c.text(x + 128, y + 45, "Number", BLACK, 13); c.text(x + 208, y + 45, "Customer", BLACK, 13)
    for n, (a, b) in enumerate([("1001", "Jane Doe"), ("1002", "John Smith")]):
        c.text(x + 128, y + 70 + n * 20, a, BLACK, 13); c.text(x + 208, y + 70 + n * 20, b, BLACK, 13)
    c.button(x + w - 92, y + h - 36, 84, 28, "Close")

@sb("27.3", 1)
def chassis_import_delphi():
    """Import a Delphi or Lazarus form (#929): the dialog of 27.1, its layouts resized, a missing .pas, the code."""
    rows = ["Brought across (9)", "    OrdersForm: the form", "    ToolPanel: TPanel is a panel",
            "    SaveButton: TButton is a button, with Cap...", "    OrderGrid: TStringGrid is a table view, with...",
            "Changed (2)", "    OrdersForm: a column layout arranges what...",
            "    actSave: an action; the program registers...",
            "Not supported (2)", "    OrdersForm: the code of its events is in its...",
            "    OpenDialog1: a TOpenDialog is nothing to..."]
    a = C(892, 512, bg=MID)
    _import_dialog(a, 16, 16, "Orders.dfm: 9 brought across, 2 changed, 2 not supported", rows, form=_delphi_form)
    b = C(892, 512, bg=MID)
    _import_dialog(b, 16, 16, "OrdersForm: the code of its events is in its .pas file: it is not beside the form", rows, selected=9,
                   form=_delphi_form)
    d = C(592, 332, bg=MID)
    d.rect(15, 15, 562, 302, fill=None); _delphi_form(d, 16, 16, 560, 300)
    e = C(562, 206, bg=WHITE)
    for n, line in enumerate(["object SaveButton: TButton", "  OnClick = SaveClick", "",
                              "// Imported from SaveClick", "//     procedure TOrdersForm.SaveClick(Sender: TObject);",
                              "//     begin", "//       Orders.Post;", "//     end;",
                              "pub fn save_click(state: &mut AppState, ui: &mut Ui<'_, AppState>) {}"]):
        e.text(12, 12 + n * 20, line, BLACK if line.startswith("pub") else DARK, 12)
    return [("1. File > Import Form...: a .dfm or .lfm file, in the dialog every format uses", a, "Command::ImportForm"),
            ("2. The .pas file is missing: reported, and the rest still comes", b, None),
            ("3. The imported form made larger: Align became layouts, so the panels follow", d, "alTop, alLeft, alClient, alBottom"),
            ("4. The code: the event names its handler, with the Pascal as a comment", e, None)]

# ---- Chassis 27.5: import GEM resource files -------------------------------------------------
def _gem_form(c, x, y, w=360, h=240):
    """The dialog of the 27.5 mockup at x, y: two radio groups, a field, an icon, and two buttons."""
    c.rect(x, y, w, h, fill=WHITE, outline=None)
    c.text(x + 18, y + 22, "Preferences", BLACK, 13)
    c.rect(x + 306, y + 6, 24, 20); c.rect(x + 310, y + 18, 16, 6, fill=BLACK); c.text(x + 304, y + 30, "Disk", BLACK, 12)
    for row, (label, names, on) in enumerate([("Size:", ["Small", "Medium", "Large"], 1), ("Sound:", ["On", "Off"], 0)]):
        top = y + 62 + row * 40
        c.text(x + 18, top, label, BLACK, 13)
        for n, name in enumerate(names):
            left = x + 90 + n * 90
            c.radio(left, top, name, on=(n == on))
    c.text(x + 18, y + 142, "Name:", BLACK, 13); c.rect(x + 72, y + 138, 135, 24); c.text(x + 80, y + 141, "Jane Doe", BLACK, 13)
    c.button(x + 162, y + 180, 81, 24, "Cancel"); c.button(x + 261, y + 180, 81, 24, "OK", default=True)

@sb("27.5", 1)
def chassis_import_gem():
    """Import a GEM resource file (#931): the dialog of 27.1, a missing header, the menu, the code."""
    rows = ["Brought across (29)", "    PREFS: the form", "    SMALL: a radio button, with Caption",
            "    OK: a button; a handler for Click", "    OK: the default button", "    SURE: an alert",
            "Changed (3)", "    MENU: its menu bar is the menu MENUMenu",
            "    the places for desk accessories are left out",
            "Not supported (1)", "    CANCEL: ExtendedType = 18"]
    a = C(892, 512, bg=MID)
    _import_dialog(a, 16, 16, "PREFS.RSC: 29 brought across, 3 changed, 1 not supported", rows, form=_gem_form)
    b = C(892, 512, bg=MID)
    _import_dialog(b, 16, 16, "Dialog_1: no .hrd, .rsd, or .h file beside it could be read", rows, selected=10,
                   form=_gem_form)
    d = C(392, 260, bg=MID)
    d.rect(15, 9, 362, 242, fill=None); _gem_form(d, 16, 10)
    e = C(562, 166, bg=WHITE)
    for n, line in enumerate(["#define OK 10  /* BUTTON in tree PREFS */", "",
                              "// Imported from OK Click",
                              "pub fn on_ok_clicked(state: &mut AppState, ui: &mut Ui<'_, AppState>) {", "}"]):
        e.text(12, 12 + n * 24, line, BLACK if line.startswith(("pub", "}")) else DARK, 12)
    return [("1. File > Import Form...: a .rsc file, in the dialog every format uses", a, "Command::ImportForm"),
            ("2. No header file beside it: the names are made up, and the report says so", b, None),
            ("3. The imported dialog: radio groups from the flags, OK as the default button", d, "RBUTTON, DEFAULT, EXIT"),
            ("4. The code: the header file names the object, and an exit object gets a handler", e, None)]

def main():
    for key, fn in SB.items():
        storyboard(fn(), os.path.join(HERE, f"{key}.png"))
        print("wrote", f"{key}.png")


if __name__ == "__main__":
    main()
