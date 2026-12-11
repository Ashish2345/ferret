"""Builds the Ferret wireframe board as one SVG (drag into Figma: every frame is an editable group).

Run:  python build.py   ->  ferret-wireframes.svg next to this file.
Greyscale on purpose: this is layout and flow only, no colour or styling decisions.
"""
from pathlib import Path
from xml.sax.saxutils import escape

W, H = 1280, 800          # one desktop frame
GAP_X, GAP_Y = 140, 170   # space between frames (room for the caption)
PAD = 120
COLS = 3

# Greys
BG, FRAME, BLOCK, MID, DARK, INK, MUTED, LINE, SOFT = (
    "#EFEFEF", "#FFFFFF", "#E8E8E8", "#CFCFCF", "#262626", "#1E1E1E", "#8C8C8C", "#E3E3E3", "#F6F6F6")
FONT = "Inter, Segoe UI, sans-serif"

out = []


def rect(x, y, w, h, r=0, fill=BLOCK, stroke=None, sw=1, dash=None):
    s = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
    d = f' stroke-dasharray="{dash}"' if dash else ""
    out.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}"{s}{d}/>')


def text(x, y, s, size=14, weight=400, fill=INK, anchor="start"):
    out.append(f'<text x="{x}" y="{y}" font-family="{FONT}" font-size="{size}" font-weight="{weight}" '
               f'fill="{fill}" text-anchor="{anchor}">{escape(s)}</text>')


def line(x1, y1, x2, y2, stroke=LINE, sw=1):
    out.append(f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{stroke}" stroke-width="{sw}"/>')


def circle(cx, cy, r, fill=BLOCK, stroke=None, sw=1):
    s = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
    out.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="{fill}"{s}/>')


def image(x, y, w, h, r=10, label=None):
    """Image / illustration placeholder: grey box with a cross."""
    rect(x, y, w, h, r, BLOCK)
    out.append(f'<path d="M{x+r} {y+r} L{x+w-r} {y+h-r} M{x+w-r} {y+r} L{x+r} {y+h-r}" stroke="{MID}" stroke-width="1"/>')
    if label:
        rect(x + w / 2 - 70, y + h / 2 - 14, 140, 28, 14, FRAME)
        text(x + w / 2, y + h / 2 + 5, label, 12, 500, MUTED, "middle")


def icon(x, y, s=20, fill=MID, r=5):
    rect(x, y, s, s, r, fill)


def check(x, y, on=True, s=20):
    if on:
        rect(x, y, s, s, 5, DARK)
        out.append(f'<path d="M{x+5} {y+s/2} l{s*0.22} {s*0.22} l{s*0.38} -{s*0.42}" fill="none" stroke="#fff" stroke-width="2"/>')
    else:
        rect(x, y, s, s, 5, FRAME, MID, 1.5)


def button(x, y, w, label, primary=True, h=40):
    rect(x, y, w, h, 10, DARK if primary else FRAME, None if primary else MID)
    text(x + w / 2, y + h / 2 + 5, label, 14, 600, "#fff" if primary else INK, "middle")


def keycap(x, y, label, w=None, h=26, size=12):
    w = w or max(28, 9 * len(label) + 16)
    rect(x, y + 2, w, h, 6, MID)
    rect(x, y, w, h, 6, SOFT, LINE)
    text(x + w / 2, y + h / 2 + 4, label, size, 600, INK, "middle")
    return w


def chip(x, y, label, closable=True):
    w = 8 * len(label) + (44 if closable else 24)
    rect(x, y, w, 28, 14, BLOCK)
    text(x + 12, y + 19, label, 12, 500)
    if closable:
        text(x + w - 16, y + 19, "×", 14, 400, MUTED, "middle")
    return w


def stepper(cx, y, n, current):
    gap = 56
    x0 = cx - gap * (n - 1) / 2
    line(x0, y, x0 + gap * (n - 1), y, MID, 2)
    line(x0, y, x0 + gap * (current - 1), y, DARK, 2)
    for i in range(n):
        circle(x0 + gap * i, y, 6, DARK if i < current else FRAME, None if i < current else MID, 2)


def titlebar(fx, fy, show_search=False, query=""):
    rect(fx, fy, W, 48, 0, FRAME)
    icon(fx + 20, fy + 14, 20, DARK, 6)
    text(fx + 50, fy + 29, "Ferret", 15, 600)
    for i, ch in enumerate(["–", "□", "×"]):
        text(fx + W - 110 + i * 40, fy + 30, ch, 14, 400, MUTED, "middle")
    if show_search:
        sx = fx + W / 2 - 280
        rect(sx, fy + 8, 560, 34, 10, SOFT, LINE)
        circle(sx + 22, fy + 25, 6, FRAME, MUTED, 1.5)
        text(sx + 40, fy + 30, query or "Search files, like “pdf invoice last month”", 13, 400 if not query else 500,
             MUTED if not query else INK)
        keycap(sx + 560 - 64, fy + 13, "Ctrl F", 56, 22, 11)
    line(fx, fy + 48, fx + W, fy + 48)


def sidebar(fx, fy, active):
    x, y = fx, fy + 48
    rect(x, y, 232, H - 48, 0, SOFT)
    line(x + 232, y, x + 232, fy + H)
    items = [("Home", "home"), ("Search", "search"), ("Places", "places")]
    for i, (label, key) in enumerate(items):
        iy = y + 20 + i * 42
        if key == active:
            rect(x + 12, iy, 208, 36, 9, FRAME, LINE)
        icon(x + 26, iy + 9, 18, DARK if key == active else MID, 4)
        text(x + 56, iy + 23, label, 14, 600 if key == active else 400, INK if key == active else MUTED)
        if key == "places":
            text(x + 204, iy + 23, "4", 12, 500, MUTED, "end")
    text(x + 24, y + 182, "Coming next", 12, 600, MUTED)
    for i, label in enumerate(["Text inside files", "Downloads sorting", "Space finder"]):
        icon(x + 26, y + 200 + i * 32, 16, BLOCK, 4)
        text(x + 52, y + 213 + i * 32, label, 13, 400, MUTED)
        rect(x + 180, y + 202 + i * 32, 36, 16, 8, BLOCK)
        text(x + 198, y + 214 + i * 32, "Soon", 9, 600, MUTED, "middle")
    # index card
    cy = fy + H - 190
    rect(x + 12, cy, 208, 172, 12, FRAME, LINE)
    text(x + 28, cy + 30, "Index", 12, 600, MUTED)
    text(x + 28, cy + 62, "24,891", 24, 700)
    text(x + 28, cy + 82, "files · updated 2 min ago", 12, 400, MUTED)
    rect(x + 28, cy + 96, 176, 6, 3, BLOCK)
    rect(x + 28, cy + 96, 120, 6, 3, DARK)
    text(x + 28, cy + 128, "Quick search", 12, 400, MUTED)
    kx = x + 28
    for k in ["Ctrl", "Alt", "Space"]:
        kx += keycap(kx, cy + 138, k, None, 22, 10) + 4


def frame(i, number, title, note):
    col, row = i % COLS, i // COLS
    fx = PAD + col * (W + GAP_X)
    fy = PAD + 120 + row * (H + GAP_Y)
    out.append(f'<g id="{number:02d} {escape(title)}">')
    rect(fx - 1, fy - 1, W + 2, H + 2, 14, "none", MID)
    rect(fx, fy, W, H, 14, FRAME)
    circle(fx + 16, fy + H + 44, 16, DARK)
    text(fx + 16, fy + H + 49, str(number), 14, 700, "#fff", "middle")
    text(fx + 46, fy + H + 50, title, 20, 600)
    text(fx + 46, fy + H + 76, note, 14, 400, MUTED)
    return fx, fy


def end():
    out.append("</g>")


# ---------- 1. Welcome ----------
def welcome(fx, fy):
    titlebar(fx, fy)
    rect(fx + W / 2, fy + 49, W / 2, H - 49, 0, SOFT)
    rect(fx + W / 2 + W / 2 - 14, fy + H - 14, 14, 14, 0, SOFT)
    rect(fx + 80, fy + 170, 170, 28, 14, BLOCK)
    text(fx + 165, fy + 189, "File finder for Windows", 12, 500, MUTED, "middle")
    text(fx + 80, fy + 262, "Find any file", 48, 700)
    text(fx + 80, fy + 318, "in a blink.", 48, 700)
    text(fx + 80, fy + 368, "Type a few letters, a kind or a date. Ferret finds it", 16, 400, MUTED)
    text(fx + 80, fy + 392, "before you finish typing, from anywhere in Windows.", 16, 400, MUTED)
    button(fx + 80, fy + 428, 160, "Get started  →")
    text(fx + 260, fy + 453, "Takes about a minute", 13, 400, MUTED)
    line(fx + 80, fy + 540, fx + 560, fy + 540)
    feats = [("Name, kind, date", "“pdf invoice last month”"), ("From anywhere", "Ctrl + Alt + Space"),
             ("Private", "Stays on this PC")]
    for i, (t, s) in enumerate(feats):
        x = fx + 80 + i * 170
        icon(x, fy + 572, 28, BLOCK, 8)
        text(x, fy + 626, t, 14, 600)
        text(x, fy + 648, s, 12, 400, MUTED)
    # right: illustration with a mini quick-search mock
    image(fx + W / 2 + 60, fy + 110, W / 2 - 120, 290, 16, "Illustration")
    px, py = fx + W / 2 + 100, fy + 360
    rect(px, py, W / 2 - 200, 250, 14, FRAME, LINE)
    rect(px + 16, py + 16, W / 2 - 232, 36, 9, SOFT)
    text(px + 32, py + 39, "inv", 14, 500)
    for j in range(4):
        ry = py + 70 + j * 42
        if j == 0:
            rect(px + 10, ry - 6, W / 2 - 220, 40, 8, BLOCK)
        icon(px + 22, ry + 2, 24, MID, 6)
        rect(px + 58, ry + 4, 150 - j * 14, 9, 4, MID if j == 0 else BLOCK)
        rect(px + 58, ry + 19, 90, 7, 3, BLOCK)


# ---------- 2. Choose places ----------
def places_step(fx, fy):
    titlebar(fx, fy)
    stepper(fx + W / 2, fy + 92, 3, 1)
    text(fx + W / 2, fy + 158, "Where should Ferret look?", 32, 700, INK, "middle")
    text(fx + W / 2, fy + 188, "Pick the places where your files live. You can change this any time.", 15, 400, MUTED, "middle")
    cx, w = fx + W / 2 - 330, 660
    rows = [
        ("Your folders", "Downloads, Desktop, Documents, Pictures", True, None),
        ("Videos and Music", "Large media folders", False, None),
        ("Local disk (C:)", "360 GB of 476 GB · Windows lives here, system folders are skipped", False, 0.76),
        ("New Volume (E:)", "887 GB of 932 GB", False, 0.95),
    ]
    for i, (t, s, on, bar) in enumerate(rows):
        y = fy + 226 + i * 84
        rect(cx, y, w, 72, 14, SOFT if on else FRAME, DARK if on else LINE, 1.5 if on else 1)
        icon(cx + 20, y + 20, 32, BLOCK if not on else MID, 8)
        text(cx + 70, y + 32, t, 15, 600)
        text(cx + 70, y + 52, s, 12, 400, MUTED)
        if bar:
            rect(cx + 440, y + 44, 150, 5, 3, BLOCK)
            rect(cx + 440, y + 44, 150 * bar, 5, 3, MUTED)
        check(cx + w - 44, y + 26, on)
    y = fy + 226 + 4 * 84
    rect(cx, y, w, 56, 14, FRAME, MID, 1.5, "6 5")
    text(cx + w / 2, y + 33, "+  Add a folder", 14, 600, MUTED, "middle")
    line(fx, fy + H - 76, fx + W, fy + H - 76)
    text(fx + 40, fy + H - 33, "Ferret only reads names and dates. Nothing is moved or changed.", 13, 400, MUTED)
    text(fx + W - 260, fy + H - 33, "← Back", 14, 500, MUTED)
    button(fx + W - 180, fy + H - 58, 140, "Continue  →")


# ---------- 3. Indexing ----------
def indexing(fx, fy):
    titlebar(fx, fy)
    stepper(fx + W / 2, fy + 92, 3, 2)
    text(fx + W / 2, fy + 158, "Getting to know your files", 32, 700, INK, "middle")
    text(fx + W / 2, fy + 188, "Names and dates first. Usually under a minute.", 15, 400, MUTED, "middle")
    cx, cy = fx + 420, fy + 410
    circle(cx, cy, 130, "none", BLOCK, 18)
    out.append(f'<path d="M{cx} {cy-130} A130 130 0 1 1 {cx-124} {cy+40}" fill="none" stroke="{DARK}" stroke-width="18" stroke-linecap="round"/>')
    text(cx, cy - 6, "24,891", 40, 700, INK, "middle")
    text(cx, cy + 22, "files found", 14, 400, MUTED, "middle")
    text(cx, cy + 44, "1,204 folders", 12, 400, MUTED, "middle")
    steps = [("Reading file names", "done"), ("Reading dates and sizes", "done"),
             ("Building the search index", "now"), ("Preparing thumbnails", "todo")]
    for i, (t, st) in enumerate(steps):
        y = fy + 300 + i * 52
        x = fx + 680
        if st == "done":
            check(x, y - 15, True, 22)
        elif st == "now":
            circle(x + 11, y - 4, 10, "none", MID, 2.5)
            out.append(f'<path d="M{x+11} {y-14} A10 10 0 0 1 {x+21} {y-4}" fill="none" stroke="{DARK}" stroke-width="2.5"/>')
        else:
            circle(x + 11, y - 4, 10, "none", MID, 1.5)
        text(x + 40, y + 1, t, 16, 500 if st != "todo" else 400, INK if st != "todo" else MUTED)
    rect(fx + 680, fy + 520, 380, 40, 10, SOFT)
    text(fx + 696, fy + 545, "Looking in  Documents › Bills › 2026", 12, 400, MUTED)
    line(fx, fy + H - 76, fx + W, fy + H - 76)
    icon(fx + 40, fy + H - 46, 16, MID, 4)
    text(fx + 64, fy + H - 33, "Everything stays on this PC.", 13, 400, MUTED)
    rect(fx + W - 180, fy + H - 58, 140, 40, 10, BLOCK)
    text(fx + W - 110, fy + H - 33, "Continue", 14, 600, MUTED, "middle")


# ---------- 4. All set ----------
def all_set(fx, fy):
    titlebar(fx, fy)
    stepper(fx + W / 2, fy + 92, 3, 3)
    circle(fx + W / 2, fy + 186, 44, SOFT, DARK, 2)
    out.append(f'<path d="M{fx+W/2-18} {fy+186} l12 12 l24 -26" fill="none" stroke="{DARK}" stroke-width="4" stroke-linecap="round"/>')
    text(fx + W / 2, fy + 286, "All set. Try it now.", 36, 700, INK, "middle")
    text(fx + W / 2, fy + 318, "Press this anywhere in Windows, type a few letters, press Enter.", 15, 400, MUTED, "middle")
    kx = fx + W / 2 - 230
    for k, w in [("Ctrl", 110), ("Alt", 110), ("Space", 210)]:
        rect(kx, fy + 356 + 5, w, 74, 14, MID)
        rect(kx, fy + 356, w, 74, 14, SOFT, MID)
        text(kx + 18, fy + 410, k, 18, 600)
        kx += w + 16
    stats = [("24,891", "files found"), ("1,204", "folders"), ("38 s", "to index"), ("4", "places")]
    sw = 170
    sx = fx + W / 2 - (sw * 4 + 16 * 3) / 2
    for i, (n, l) in enumerate(stats):
        x = sx + i * (sw + 16)
        rect(x, fy + 480, sw, 90, 14, FRAME, LINE)
        icon(x + 18, fy + 496, 20, BLOCK, 5)
        text(x + 18, fy + 544, n, 22, 700)
        text(x + 18, fy + 562, l, 12, 400, MUTED)
    button(fx + W / 2 - 100, fy + 618, 200, "Open Ferret  →", True, 44)
    text(fx + W / 2, fy + 694, "Closing the window keeps Ferret in the tray so the shortcut keeps working.", 12, 400, MUTED, "middle")


# ---------- 5. Home ----------
def home(fx, fy):
    titlebar(fx, fy, True)
    sidebar(fx, fy, "home")
    x0, y0 = fx + 272, fy + 48
    text(x0, y0 + 64, "Good evening", 30, 700)
    text(x0, y0 + 92, "24,891 files ready to find across 4 places.", 15, 400, MUTED)
    image(fx + W - 330, y0 + 26, 290, 84, 12, "Header art")
    stats = [("24,891", "Files indexed"), ("4", "Places"), ("2 min ago", "Last update"), ("0.3 ms", "Search speed")]
    cw = (W - 272 - 40 - 3 * 16) / 4
    for i, (n, l) in enumerate(stats):
        x = x0 + i * (cw + 16)
        rect(x, y0 + 130, cw, 104, 14, FRAME, LINE)
        icon(x + 18, y0 + 148, 22, BLOCK, 6)
        text(x + 18, y0 + 200, n, 24, 700)
        text(x + 18, y0 + 220, l, 12, 400, MUTED)
    text(x0, y0 + 278, "Quick actions", 16, 600)
    acts = [("Quick search", "Ctrl + Alt + Space"), ("Add a folder", "Search more places"), ("Update now", "Pick up new files")]
    aw = (W - 272 - 40 - 2 * 16) / 3
    for i, (t, s) in enumerate(acts):
        x = x0 + i * (aw + 16)
        rect(x, y0 + 296, aw, 72, 14, FRAME, LINE)
        icon(x + 18, y0 + 318, 28, BLOCK, 8)
        text(x + 60, y0 + 329, t, 14, 600)
        text(x + 60, y0 + 349, s, 12, 400, MUTED)
        text(x + aw - 24, y0 + 338, "→", 16, 400, MUTED, "middle")
    text(x0, y0 + 412, "Recently changed", 16, 600)
    text(fx + W - 40, y0 + 412, "See all", 13, 500, MUTED, "end")
    rect(x0, y0 + 428, W - 272 - 40, 300, 14, FRAME, LINE)
    names = ["Invoice_INV-4471.pdf", "Trek_budget_2026.xlsx", "Screenshot 2026-12-10.png", "Packing_list.docx", "Day3_drone.mp4"]
    for j, n in enumerate(names):
        ry = y0 + 440 + j * 56
        if j:
            line(x0 + 16, ry - 6, fx + W - 56, ry - 6)
        icon(x0 + 18, ry + 6, 32, BLOCK if j % 2 else MID, 8)
        text(x0 + 66, ry + 21, n, 14, 500)
        text(x0 + 66, ry + 39, "Documents › Bills", 12, 400, MUTED)
        text(fx + W - 260, ry + 28, "182 KB", 12, 400, MUTED, "end")
        text(fx + W - 72, ry + 28, "Today, 10:42", 12, 400, MUTED, "end")


# ---------- 6. Search ----------
def search(fx, fy):
    titlebar(fx, fy, True, "pdf invoice last month")
    sidebar(fx, fy, "search")
    x0, y0 = fx + 264, fy + 48
    dx = fx + W - 340
    line(dx, y0, dx, fy + H)
    text(x0 + 8, y0 + 46, "Understood as", 12, 400, MUTED)
    cxp = x0 + 104
    for c in ["Kind: PDF", "Changed: last month"]:
        cxp += chip(cxp, y0 + 28, c) + 8
    text(cxp + 4, y0 + 46, "and the name has “invoice”", 12, 400, MUTED)
    text(x0 + 8, y0 + 104, "38 files", 26, 700)
    text(dx - 24, y0 + 102, "0.3 ms", 12, 400, MUTED, "end")
    hy = y0 + 132
    for label, x, anchor in [("Name", x0 + 56, "start"), ("Where", x0 + 410, "start"), ("Size", dx - 120, "end"), ("Changed", dx - 24, "end")]:
        text(x, hy + 4, label, 12, 500, MUTED, anchor)
    line(x0 + 8, hy + 16, dx - 16, hy + 16)
    for j in range(9):
        ry = hy + 26 + j * 52
        if j == 0:
            rect(x0 + 8, ry, dx - x0 - 24, 46, 10, BLOCK)
        icon(x0 + 20, ry + 10, 26, MID, 6)
        text(x0 + 56, ry + 28, f"Invoice_INV-44{71 - j}.pdf", 14, 600 if j == 0 else 500)
        text(x0 + 410, ry + 28, "Documents › Bills", 12, 400, MUTED)
        text(dx - 120, ry + 28, f"{182 - j * 7} KB", 12, 400, MUTED, "end")
        text(dx - 24, ry + 28, f"Nov {28 - j * 3}", 12, 400, MUTED, "end")
    ky = fy + H - 26
    kx = x0 + 8
    for k, l in [("↑ ↓", "move"), ("Enter", "open"), ("Ctrl Enter", "show in folder")]:
        kx += keycap(kx, ky - 17, k, None, 22, 10) + 6
        text(kx, ky, l, 12, 400, MUTED)
        kx += 9 * len(l) + 18
    # details
    px = dx + 24
    image(px, y0 + 24, 292, 220, 14, "Preview")
    text(px, y0 + 280, "Invoice_INV-4471.pdf", 17, 700)
    text(px, y0 + 302, "PDF document · 182 KB", 13, 400, MUTED)
    button(px, y0 + 322, 140, "Open")
    button(px + 150, y0 + 322, 142, "Show in folder", False)
    facts = [("Where", "Documents › Bills"), ("Changed", "Nov 28, 2026, 10:42"), ("Created", "Nov 28, 2026, 10:41"),
             ("Size", "182 KB"), ("Found by", "Name starts with “invoice”")]
    for i, (k, v) in enumerate(facts):
        y = y0 + 396 + i * 30
        text(px, y, k, 12, 400, MUTED)
        text(px + 84, y, v, 12, 500)
    rect(px, y0 + 556, 120, 30, 8, FRAME, LINE)
    text(px + 60, y0 + 576, "Copy path", 12, 500, INK, "middle")


# ---------- 7. Quick search ----------
def quick(fx, fy):
    image(fx, fy, W, H, 14, None)
    rect(fx + 24, fy + H - 52, W - 48, 36, 10, MID)  # taskbar
    text(fx + W / 2, fy + 70, "Your desktop, blurred behind the pop-up", 13, 500, MUTED, "middle")
    pw, ph = 760, 480
    px, py = fx + (W - pw) / 2, fy + 120
    rect(px + 6, py + 12, pw, ph, 16, MID)
    rect(px, py, pw, ph, 16, FRAME, LINE)
    icon(px + 18, py + 17, 24, DARK, 7)
    text(px + 56, py + 37, "inv", 20, 500)
    out.append(f'<line x1="{px+90}" y1="{py+18}" x2="{px+90}" y2="{py+42}" stroke="{INK}" stroke-width="1.5"/>')
    keycap(px + pw - 58, py + 17, "Esc", 40, 24, 11)
    line(px, py + 58, px + pw, py + 58)
    text(px + 24, py + 86, "Best matches", 12, 500, MUTED)
    names = ["Invoice_INV-4471.pdf", "Invoice_INV-4470.pdf", "invoice-template.docx", "Invoice_scan_hotel.jpg",
             "Invoices_2026.xlsx", "Old_invoices.zip", "Inventory_Q4.pdf"]
    for j, n in enumerate(names):
        ry = py + 98 + j * 46
        if j == 0:
            rect(px + 8, ry, pw - 16, 44, 10, BLOCK)
        icon(px + 22, ry + 8, 28, MID, 7)
        text(px + 64, ry + 21, n, 14, 600 if j == 0 else 500)
        text(px + 64, ry + 37, "Documents › Bills", 11, 400, MUTED)
        text(px + pw - 24, ry + 28, ["Nov 28", "Nov 21", "Oct 3", "Sep 30", "Sep 12", "Aug 2", "Jul 9"][j], 12, 400, MUTED, "end")
    fy2 = py + ph - 42
    rect(px + 1, fy2, pw - 2, 41, 0, SOFT)
    line(px, fy2, px + pw, fy2)
    text(px + 24, fy2 + 26, "7 of 24,891 files · 0.2 ms", 12, 400, MUTED)
    kx = px + pw - 448
    for l, ks in [("Open in Ferret", ["Tab"]), ("Show in folder", ["Ctrl", "↵"]), ("Open", ["↵"])]:
        text(kx, fy2 + 26, l, 12, 600 if l == "Open" else 400, INK)
        kx += 7.2 * len(l) + 8
        for k in ks:
            kx += keycap(kx, fy2 + 9, k, None, 22, 10) + 4
        kx += 14


# ---------- 8. Places ----------
def places(fx, fy):
    titlebar(fx, fy, True)
    sidebar(fx, fy, "places")
    x0, y0 = fx + 272, fy + 48
    text(x0, y0 + 64, "Places", 30, 700)
    text(x0, y0 + 92, "Ferret searches these. Removing one only takes it out of search; files are not touched.", 14, 400, MUTED)
    button(fx + W - 330, y0 + 44, 130, "Update now", False)
    button(fx + W - 190, y0 + 44, 150, "+  Add a folder")
    rows = [("Downloads", "C:\\Users\\you\\Downloads", "3,120 files"), ("Documents", "C:\\Users\\you\\Documents", "9,412 files"),
            ("Pictures", "C:\\Users\\you\\Pictures", "11,840 files"), ("New Volume (E:)", "Whole drive", "519 files")]
    rect(x0, y0 + 126, W - 272 - 40, len(rows) * 76, 14, FRAME, LINE)
    for i, (t, p, n) in enumerate(rows):
        ry = y0 + 126 + i * 76
        if i:
            line(x0 + 16, ry, fx + W - 56, ry)
        icon(x0 + 20, ry + 20, 36, BLOCK, 9)
        text(x0 + 72, ry + 34, t, 15, 600)
        text(x0 + 72, ry + 54, f"{p} · {n} · updated 2 min ago", 12, 400, MUTED)
        rect(fx + W - 150, ry + 22, 86, 32, 8, FRAME, LINE)
        text(fx + W - 107, ry + 43, "Remove", 12, 500, INK, "middle")
    rect(x0, y0 + 460, W - 272 - 40, 110, 14, SOFT)
    text(x0 + 24, y0 + 498, "Skipped automatically", 14, 600)
    text(x0 + 24, y0 + 522, "Windows and program folders, node_modules, .git, AppData and the Recycle Bin.", 13, 400, MUTED)
    text(x0 + 24, y0 + 546, "Last update: 24,891 files, 1,204 folders in 38 s.", 13, 400, MUTED)


screens = [
    (welcome, "Welcome", "First launch. What Ferret does, one button."),
    (places_step, "Choose places", "Setup 1 of 3. Folders and whole drives."),
    (indexing, "Indexing", "Setup 2 of 3. Live count and what is happening."),
    (all_set, "All set", "Setup 3 of 3. Teach the shortcut, then open the app."),
    (home, "Home", "Overview: index, quick actions, recent files."),
    (search, "Search", "Results, understood-as chips, details panel."),
    (quick, "Quick search", "Ctrl + Alt + Space pop-up over any app."),
    (places, "Places", "Manage folders and drives that are searched."),
]

for i, (fn, title, note) in enumerate(screens):
    fx, fy = frame(i, i + 1, title, note)
    fn(fx, fy)
    end()

rows = (len(screens) + COLS - 1) // COLS
BW = PAD * 2 + COLS * W + (COLS - 1) * GAP_X
BH = PAD + 120 + rows * (H + GAP_Y) + PAD - 40
head = [f'<rect width="{BW}" height="{BH}" fill="{BG}"/>']
head.append(f'<text x="{PAD}" y="{PAD + 10}" font-family="{FONT}" font-size="44" font-weight="700" fill="{INK}">Ferret · Wireframes v1</text>')
head.append(f'<text x="{PAD}" y="{PAD + 50}" font-family="{FONT}" font-size="18" fill="{MUTED}">Layout and flow only, in greyscale. First launch (1–4), then the app (5–8).</text>')
svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{BW}" height="{BH}" viewBox="0 0 {BW} {BH}">'
       + "".join(head) + "".join(out) + "</svg>")
dest = Path(__file__).with_name("ferret-wireframes.svg")
dest.write_text(svg, encoding="utf-8")
print(dest, BW, "x", BH)
