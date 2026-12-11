"""Ferret visual design v1: the 8 wireframe screens in full colour, as one Figma-importable SVG.

Run:  python design.py  ->  ferret-design.svg next to this file.

Palette: soft sage-grey base, white cards, deep pine sidebar and primary buttons,
one lime accent for progress and selection. Colour in content comes from the file icons.
"""
from pathlib import Path
from xml.sax.saxutils import escape

W, H = 1280, 800
GAP_X, GAP_Y = 140, 170
PAD = 120
COLS = 3

# ---- tokens ----
BOARD = "#ECEFEA"
BASE = "#F8F9F6"      # window background
CARD = "#FFFFFF"
SOFT = "#F2F4EF"      # wells, hover, inputs
LINE = "#E8EBE5"
INK = "#2A332D"       # softened, never near-black
INK2 = "#5D6961"
MUTED = "#939C94"
PINE = "#3D6B58"      # primary buttons, brand mark (muted pine)
PINE2 = "#E6EEE2"     # neutral green tint
PINE_INK = "#E9F2EC"  # text on pine
LIME = "#D6EFA0"      # accent, softened
LIME_SOFT = "#F2F8E8" # selected rows
LIME_LINE = "#E1EFCB"
SIDE = "#F1F4EE"      # sidebar
SHADOW = "url(#sh)"
FONT = "Inter, Segoe UI Variable Display, Segoe UI, sans-serif"

KIND = {"pdf": "#E5484D", "docx": "#2F6FE4", "xlsx": "#1E9E5A", "pptx": "#E8772E", "zip": "#B8892B",
        "mp4": "#8E4EC6", "md": "#5B6770", "py": "#3572A5", "json": "#7A8590", "png": None, "jpg": None}

out = []


def rect(x, y, w, h, r=0, fill=CARD, stroke=None, sw=1, dash=None, shadow=False, opacity=None):
    s = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
    d = f' stroke-dasharray="{dash}"' if dash else ""
    f = f' filter="{SHADOW}"' if shadow else ""
    o = f' opacity="{opacity}"' if opacity is not None else ""
    out.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}"{s}{d}{f}{o}/>')


def text(x, y, s, size=14, weight=400, fill=INK, anchor="start", ls=None):
    l = f' letter-spacing="{ls}"' if ls else ""
    out.append(f'<text x="{x}" y="{y}" font-family="{FONT}" font-size="{size}" font-weight="{weight}" '
               f'fill="{fill}" text-anchor="{anchor}"{l}>{escape(s)}</text>')


def line(x1, y1, x2, y2, stroke=LINE, sw=1):
    out.append(f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" stroke="{stroke}" stroke-width="{sw}"/>')


def circle(cx, cy, r, fill=SOFT, stroke=None, sw=1):
    s = f' stroke="{stroke}" stroke-width="{sw}"' if stroke else ""
    out.append(f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="{fill}"{s}/>')


def path(d, fill="none", stroke=None, sw=1.5, cap="round", extra=""):
    s = f' stroke="{stroke}" stroke-width="{sw}" stroke-linecap="{cap}" stroke-linejoin="round"' if stroke else ""
    out.append(f'<path d="{d}" fill="{fill}"{s}{extra}/>')


# ---- icons (16px line icons drawn at x,y) ----
def ic(name, x, y, color=INK2, s=1.0, sw=1.5):
    t = f'transform="translate({x} {y}) scale({s})"'
    paths = {
        "home": "M2 7.5 8 2.5l6 5V14H10v-4H6v4H2z",
        "search": "M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10zM10.6 10.6 14.5 14.5",
        "folder": "M1.5 4.5v8.5h13V6h-6.5L6.5 3.5h-5z",
        "drive": "M1.5 5h13v6.5h-13zM11.5 8.25h.01",
        "text": "M3 3.5h10M3 6.5h10M3 9.5h7M3 12.5h5",
        "inbox": "M1.5 9h4l1 2h3l1-2h4M2.5 3.5h11l1 5.5v4.5h-13V9z",
        "pie": "M8 2v6h6A6 6 0 1 1 8 2zM10 1.5a5 5 0 0 1 4.5 4.5H10z",
        "bolt": "M9 1.5 3 9h4.5L7 14.5 13 7H8.5z",
        "plus": "M8 3v10M3 8h10",
        "refresh": "M13.5 8A5.5 5.5 0 1 1 11.8 4M13.5 2v3.5H10",
        "arrow": "M3 8h10M9 4l4 4-4 4",
        "lock": "M4 7.5h8v6H4zM5.5 7.5V5a2.5 2.5 0 0 1 5 0v2.5",
        "clock": "M8 14.5A6.5 6.5 0 1 0 8 1.5a6.5 6.5 0 0 0 0 13zM8 4.5V8l2.5 1.5",
        "copy": "M5.5 5.5h8v8h-8zM10.5 5.5v-3h-8v8h3",
        "check": "M3 8.5 6.5 12 13 4.5",
        "spark": "M8 1.5 9.4 6.6 14.5 8 9.4 9.4 8 14.5 6.6 9.4 1.5 8 6.6 6.6z",
        "x": "M4 4l8 8M12 4l-8 8",
        "eye": "M1.5 8S4 3.5 8 3.5 14.5 8 14.5 8 12 12.5 8 12.5 1.5 8 1.5 8zM8 10a2 2 0 1 0 0-4 2 2 0 0 0 0 4z",
    }
    out.append(f'<path {t} d="{paths[name]}" fill="none" stroke="{color}" stroke-width="{sw / s}" '
               f'stroke-linecap="round" stroke-linejoin="round"/>')


def file_icon(x, y, kind, s=28):
    """Windows-style file icon: white page, folded corner, coloured label. Pictures get a photo tile."""
    k = s / 28
    if KIND.get(kind, "#7A8590") is None:  # picture: photo thumbnail
        gid = f"ph{len(out)}"
        out.append(f'<defs><linearGradient id="{gid}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#9CC3E6"/>'
                   f'<stop offset="0.6" stop-color="#E7EEF3"/><stop offset="1" stop-color="#7C9A82"/></linearGradient></defs>')
        rect(x, y + 2 * k, s, s - 4 * k, 5 * k, f"url(#{gid})")
        path(f"M{x} {y + s - 8 * k} l{8 * k} {-7 * k} l{6 * k} {5 * k} l{6 * k} {-6 * k} l{8 * k} {8 * k} v{4 * k} h{-s} z",
             "#5E7F66")
        return
    c = KIND.get(kind, "#7A8590")
    px, pw = x + 4 * k, 20 * k
    path(f"M{px} {y + 1 * k} h{13 * k} l{7 * k} {7 * k} v{19 * k} a1 1 0 0 1 -1 1 h{-18 * k} a1 1 0 0 1 -1 -1 z",
         "#FFFFFF", "#D5DAD3", 1)
    path(f"M{px + 13 * k} {y + 1 * k} v{6 * k} h{7 * k}", "#EEF1EC", "#D5DAD3", 1)
    rect(x, y + 13 * k, 19 * k, 10 * k, 2 * k, c)
    text(x + 9.5 * k, y + 20.6 * k, kind.upper()[:4], 6.2 * k, 700, "#FFFFFF", "middle")


def check(x, y, on=True, s=20):
    if on:
        rect(x, y, s, s, 6, PINE)
        ic("check", x + 2, y + 2, LIME, (s - 4) / 16, 2)
    else:
        rect(x, y, s, s, 6, CARD, "#C9D1C6", 1.5)


def button(x, y, w, label, kind="primary", h=42, icon=None):
    fill, ink, stroke = {"primary": (PINE, "#FFFFFF", None), "lime": (LIME, PINE, None),
                         "ghost": (CARD, INK, LINE)}[kind]
    rect(x, y, w, h, h / 2, fill, stroke)
    tx = x + w / 2 - (10 if icon else 0)
    text(tx, y + h / 2 + 5, label, 14, 600, ink, "middle")
    if icon:
        ic(icon, tx + 7.2 * len(label) / 2 + 6, y + h / 2 - 8, ink, 1, 1.8)


def keycap(x, y, label, w=None, h=26, size=12, dark=False):
    w = w or max(28, 8.5 * len(label) + 16)
    rect(x, y + 2, w, h, 7, "#0F2620" if dark else "#D3DAD0")
    rect(x, y, w, h, 7, PINE2 if dark else CARD, None if dark else LINE)
    text(x + w / 2, y + h / 2 + 4, label, size, 600, PINE_INK if dark else INK2, "middle")
    return w


def chip(x, y, k, v):
    w = 7.2 * (len(k) + len(v)) + 52
    rect(x, y, w, 30, 15, LIME_SOFT, LIME_LINE)
    text(x + 12, y + 20, k, 12, 500, "#6E8752")
    text(x + 16 + 7.2 * len(k), y + 20, v, 12, 700, PINE)
    ic("x", x + w - 22, y + 9, "#6E8752", 0.75, 1.6)
    return w


def stepper(cx, y, labels, current):
    n = len(labels)
    gap = 150
    x0 = cx - gap * (n - 1) / 2
    line(x0, y, x0 + gap * (n - 1), y, LINE, 3)
    line(x0, y, x0 + gap * (current - 1), y, PINE, 3)
    for i, lab in enumerate(labels):
        x = x0 + gap * i
        if i < current - 1:
            circle(x, y, 11, PINE)
            ic("check", x - 6, y - 6, LIME, 0.75, 2.2)
        elif i == current - 1:
            circle(x, y, 11, LIME, PINE, 2.5)
        else:
            circle(x, y, 9, CARD, "#C9D1C6", 2)
        text(x, y + 32, lab, 12, 600 if i == current - 1 else 500, INK if i < current else MUTED, "middle")


def logo(x, y, s=24, on_dark=False):
    rect(x, y, s, s, s * 0.3, LIME if on_dark else PINE)
    k = s / 24
    for i, (w_, o) in enumerate([(13, 1), (10, 0.8), (7, 0.6)]):
        rect(x + 5.5 * k, y + (6.5 + i * 4.2) * k, w_ * k, 2.6 * k, 1.3 * k, PINE if on_dark else LIME, opacity=o)


def window_controls(fx, fy, color=MUTED):
    for i, d in enumerate(["M0 0h10", None, "M0 -5l10 10M10 -5L0 5"]):
        cx = fx + W - 120 + i * 40
        if d is None:
            rect(cx - 5, fy + 19, 10, 10, 2, "none", color, 1.2)
        else:
            path(f"M{cx - 5} {fy + 24} " + d.replace("M0 0", "m0 0").replace("M0 -5", "m0 -5").replace("M10 -5", "m10 0"),
                 "none", color, 1.2) if False else None
    # simple glyphs
    line(fx + W - 125, fy + 24, fx + W - 115, fy + 24, color, 1.2)
    path(f"M{fx + W - 45} {fy + 19} l10 10 M{fx + W - 35} {fy + 19} l-10 10", "none", color, 1.2)


def titlebar(fx, fy, title=True, search=None, on_dark_left=0):
    if title:
        logo(fx + 20, fy + 12, 24)
        text(fx + 54, fy + 29, "Ferret", 15, 700, INK)
    if search is not None:
        sx = fx + 232 + (W - 232) / 2 - 300
        rect(sx, fy + 10, 600, 38, 19, CARD, LINE)
        ic("search", sx + 16, fy + 21, MUTED, 1, 1.6)
        text(sx + 42, fy + 34, search or "Search files, like “pdf invoice last month”", 13.5, 500 if search else 400,
             INK if search else MUTED)
        keycap(sx + 600 - 66, fy + 16, "Ctrl F", 54, 24, 11)
    window_controls(fx, fy)


def sidebar(fx, fy, active):
    x, y = fx, fy
    out.append(f'<clipPath id="sb{fx}{fy}"><rect x="{x}" y="{y}" width="{W}" height="{H}" rx="16"/></clipPath>')
    out.append(f'<g clip-path="url(#sb{fx}{fy})">')
    rect(x, y, 232, H, 0, SIDE)
    out.append("</g>")
    line(x + 232, y, x + 232, y + H)
    logo(x + 22, y + 22, 28)
    text(x + 60, y + 41, "Ferret", 17, 700, INK)
    items = [("Home", "home"), ("Search", "search"), ("Places", "folder")]
    for i, (label, ico) in enumerate(items):
        iy = y + 84 + i * 44
        on = label.lower() == active
        if on:
            rect(x + 14, iy, 204, 38, 12, CARD, LINE, shadow=True)
            rect(x + 14, iy + 11, 3, 16, 1.5, PINE)
        ic(ico, x + 30, iy + 11, PINE if on else INK2, 1, 1.6)
        text(x + 58, iy + 24, label, 14, 600 if on else 500, INK if on else INK2)
        if label == "Places":
            rect(x + 184, iy + 10, 24, 18, 9, PINE2)
            text(x + 196, iy + 23, "4", 11, 700, PINE, "middle")
    text(x + 28, y + 252, "Coming next", 12, 600, MUTED)
    for i, (label, ico) in enumerate([("Text inside files", "text"), ("Downloads sorting", "inbox"), ("Space finder", "pie")]):
        iy = y + 268 + i * 36
        ic(ico, x + 30, iy + 6, MUTED, 1, 1.4)
        text(x + 58, iy + 19, label, 13, 400, MUTED)
        rect(x + 176, iy + 5, 40, 18, 9, CARD, LINE)
        text(x + 196, iy + 18, "Soon", 9.5, 600, MUTED, "middle")
    cy = y + H - 206
    rect(x + 14, cy, 204, 188, 16, CARD, LINE)
    text(x + 30, cy + 30, "Index", 12, 600, MUTED)
    text(x + 30, cy + 64, "24,891", 28, 700, INK, ls="-0.5")
    text(x + 30, cy + 86, "files · updated 2 min ago", 12, 400, MUTED)
    rect(x + 30, cy + 102, 172, 6, 3, SOFT)
    rect(x + 30, cy + 102, 128, 6, 3, "#9CC27A")
    text(x + 30, cy + 136, "Quick search", 12, 500, MUTED)
    kx = x + 30
    for k in ["Ctrl", "Alt", "Space"]:
        kx += keycap(kx, cy + 148, k, None, 24, 10.5) + 5


def frame(i, number, title, note):
    col, row = i % COLS, i // COLS
    fx = PAD + col * (W + GAP_X)
    fy = PAD + 120 + row * (H + GAP_Y)
    out.append(f'<g id="{number:02d} {escape(title)}">')
    rect(fx, fy, W, H, 16, BASE, shadow=True)
    rect(fx, fy, W, H, 16, BASE, "#D6DDD3")
    circle(fx + 16, fy + H + 44, 16, PINE)
    text(fx + 16, fy + H + 49, str(number), 14, 700, LIME, "middle")
    text(fx + 46, fy + H + 50, title, 20, 700)
    text(fx + 46, fy + H + 76, note, 14, 400, MUTED)
    return fx, fy


def end():
    out.append("</g>")


def card(x, y, w, h, r=18, fill=CARD, shadow=True):
    rect(x, y, w, h, r, fill, LINE, shadow=shadow)


# =========== 1. Welcome ===========
def welcome(fx, fy):
    # right: pine hero with illustration
    hx = fx + 600
    out.append(f'<clipPath id="wc"><rect x="{fx}" y="{fy}" width="{W}" height="{H}" rx="16"/></clipPath><g clip-path="url(#wc)">')
    rect(hx, fy, W - 600, H, 0, "url(#heroBg)")
    out.append('<defs><linearGradient id="heroBg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#E6EFE1"/>'
               '<stop offset="1" stop-color="#D5E5CF"/></linearGradient>'
               '<radialGradient id="glow" cx="0.5" cy="0.4" r="0.55"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0.8"/>'
               '<stop offset="1" stop-color="#FFFFFF" stop-opacity="0"/></radialGradient>'
               '<linearGradient id="hill" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#C3DBBB"/>'
               '<stop offset="1" stop-color="#B4D0AC"/></linearGradient>'
               '<linearGradient id="fold" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#FFFFFF"/>'
               '<stop offset="1" stop-color="#E4F3C9"/></linearGradient>'
               '<linearGradient id="fold2" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#C9E0C3"/>'
               '<stop offset="1" stop-color="#A8C9A3"/></linearGradient></defs>')
    rect(hx, fy, W - 600, H, 0, "url(#glow)")
    path(f"M{hx} {fy + 620} C{hx + 200} {fy + 540} {hx + 380} {fy + 660} {hx + 680} {fy + 560} V{fy + H} H{hx} Z", "url(#hill)")
    # folder stack
    cx, cy = hx + 340, fy + 300
    for dx, dy, g, op in [(60, -40, "fold2", 0.55), (30, -20, "fold2", 0.8)]:
        path(f"M{cx - 150 + dx} {cy - 90 + dy} h90 l20 22 h150 a14 14 0 0 1 14 14 v170 a14 14 0 0 1 -14 14 h-260 "
             f"a14 14 0 0 1 -14 -14 v-192 a14 14 0 0 1 14 -14z", f"url(#{g})", extra=f' opacity="{op}"')
    path(f"M{cx - 150} {cy - 90} h90 l20 22 h150 a14 14 0 0 1 14 14 v170 a14 14 0 0 1 -14 14 h-260 "
         f"a14 14 0 0 1 -14 -14 v-192 a14 14 0 0 1 14 -14z", "url(#fold)")
    circle(cx - 10, cy + 20, 38, "none", PINE, 9)
    line(cx + 18, cy + 48, cx + 52, cy + 82, PINE, 11)
    ic("spark", cx + 76, cy - 40, PINE, 1.6, 2)
    # floating quick-search card
    qx, qy = hx + 120, fy + 500
    card(qx, qy, 440, 196, 18)
    rect(qx + 14, qy + 14, 412, 40, 12, SOFT)
    ic("search", qx + 28, qy + 26, MUTED, 1, 1.6)
    text(qx + 54, qy + 39, "inv", 15, 600)
    line(qx + 80, qy + 24, qx + 80, qy + 44, PINE, 1.6)
    for j, (n, k, d) in enumerate([("Invoice_INV-4471.pdf", "pdf", "Today"), ("Invoices_2026.xlsx", "xlsx", "Nov 12"),
                                    ("invoice-template.docx", "docx", "Oct 3")]):
        ry = qy + 64 + j * 42
        if j == 0:
            rect(qx + 8, ry, 424, 40, 10, LIME_SOFT)
        file_icon(qx + 20, ry + 6, k, 28)
        text(qx + 60, ry + 25, n, 13.5, 600 if j == 0 else 500)
        text(qx + 420, ry + 25, d, 12, 400, MUTED, "end")
    out.append("</g>")
    window_controls(fx, fy, MUTED)
    logo(fx + 56, fy + 52, 30)
    text(fx + 96, fy + 73, "Ferret", 18, 700)
    # left copy
    rect(fx + 56, fy + 172, 226, 30, 15, LIME_SOFT, LIME_LINE)
    ic("bolt", fx + 68, fy + 179, PINE, 1, 1.5)
    text(fx + 92, fy + 192, "Instant file search for Windows", 12, 600, PINE)
    text(fx + 56, fy + 272, "Find any file", 54, 700, INK, ls="-1.5")
    text(fx + 56, fy + 334, "in a blink.", 54, 700, PINE, ls="-1.5")
    text(fx + 56, fy + 384, "Type a few letters, a kind or a date. Ferret finds", 17, 400, INK2)
    text(fx + 56, fy + 410, "it before you finish typing, from anywhere in Windows.", 17, 400, INK2)
    button(fx + 56, fy + 448, 178, "Get started", "lime", 50, "arrow")
    text(fx + 254, fy + 478, "Takes about a minute", 13, 500, MUTED)
    feats = [("search", "Name, kind, date", "“pdf invoice last month”"), ("bolt", "From anywhere", "Ctrl + Alt + Space"),
             ("lock", "Private", "Stays on this PC")]
    for i, (ico, t, s) in enumerate(feats):
        x = fx + 56 + i * 172
        rect(x, fy + 580, 40, 40, 12, LIME_SOFT)
        ic(ico, x + 12, fy + 592, PINE, 1, 1.6)
        text(x, fy + 646, t, 14, 700)
        text(x, fy + 668, s, 12.5, 400, MUTED)


# =========== 2. Choose places ===========
STEPS = ["Places", "Indexing", "Shortcut"]


def setup_frame(fx, fy, step):
    titlebar(fx, fy)
    stepper(fx + W / 2, fy + 86, STEPS, step)


def footer(fx, fy, note, note_icon=None):
    line(fx, fy + H - 84, fx + W, fy + H - 84)
    tx = fx + 44
    if note_icon:
        ic(note_icon, tx, fy + H - 50, "#6E8752", 1, 1.5)
        tx += 26
    text(tx, fy + H - 37, note, 13, 500, INK2)


def places_step(fx, fy):
    setup_frame(fx, fy, 1)
    text(fx + W / 2, fy + 176, "Where should Ferret look?", 34, 700, INK, "middle", "-0.8")
    text(fx + W / 2, fy + 206, "Pick the places where your files live. You can change this any time.", 15, 400, INK2, "middle")
    cx, w = fx + W / 2 - 340, 680
    rows = [("folder", "Your folders", "Downloads, Desktop, Documents, Pictures", True, None),
            ("folder", "Videos and Music", "Large media folders", False, None),
            ("drive", "Local disk (C:)", "360 GB of 476 GB · Windows lives here, system folders are skipped", False, 0.76),
            ("drive", "New Volume (E:)", "887 GB of 932 GB", False, 0.95)]
    for i, (ico, t, s, on, bar) in enumerate(rows):
        y = fy + 240 + i * 82
        rect(cx, y, w, 70, 16, LIME_SOFT if on else CARD, LIME_LINE if on else LINE, 1.5 if on else 1, shadow=not on)
        rect(cx + 16, y + 15, 40, 40, 12, CARD if on else SOFT)
        ic(ico, cx + 28, y + 27, PINE, 1, 1.6)
        text(cx + 72, y + 31, t, 15, 700)
        text(cx + 72, y + 51, s, 12.5, 400, INK2 if on else MUTED)
        if bar:
            rect(cx + 470, y + 42, 140, 6, 3, SOFT)
            rect(cx + 470, y + 42, 140 * bar, 6, 3, "#8FB09F" if bar < 0.9 else "#E8772E")
        check(cx + w - 46, y + 25, on, 22)
    y = fy + 240 + 4 * 82
    rect(cx, y, w, 54, 16, "none", "#B8C3B4", 1.5, "6 6")
    ic("plus", cx + w / 2 - 62, y + 19, PINE, 1, 1.8)
    text(cx + w / 2 - 38, y + 32, "Add a folder", 14, 600, PINE)
    footer(fx, fy, "Ferret only reads names and dates. Nothing is moved or changed.", "lock")
    text(fx + W - 236, fy + H - 37, "Back", 14, 600, INK2)
    button(fx + W - 184, fy + H - 63, 144, "Continue", "primary", 44, "arrow")


# =========== 3. Indexing ===========
def indexing(fx, fy):
    setup_frame(fx, fy, 2)
    text(fx + W / 2, fy + 176, "Getting to know your files", 34, 700, INK, "middle", "-0.8")
    text(fx + W / 2, fy + 206, "Names and dates first. Usually under a minute.", 15, 400, INK2, "middle")
    cx, cy = fx + 430, fy + 410
    card(cx - 170, cy - 160, 340, 320, 28)
    circle(cx, cy, 112, "none", SOFT, 16)
    out.append(f'<path d="M{cx} {cy - 112} A112 112 0 1 1 {cx - 107} {cy + 33}" fill="none" stroke="{PINE}" '
               f'stroke-width="16" stroke-linecap="round"/>')
    circle(cx - 107, cy + 33, 6, LIME)
    text(cx, cy - 2, "24,891", 40, 700, INK, "middle", "-1")
    text(cx, cy + 24, "files found", 14, 500, INK2, "middle")
    text(cx, cy + 46, "1,204 folders · 31 s", 12, 400, MUTED, "middle")
    card(fx + 650, fy + 250, 400, 320, 24)
    steps = [("Reading file names", "done", "24,891 names"), ("Reading dates and sizes", "done", "All files"),
             ("Building the search index", "now", "Almost there"), ("Preparing thumbnails", "todo", "Pictures and videos")]
    for i, (t, st, sub) in enumerate(steps):
        y = fy + 284 + i * 64
        x = fx + 676
        if st == "done":
            circle(x + 13, y + 13, 13, PINE)
            ic("check", x + 6, y + 6, LIME, 0.9, 2.2)
        elif st == "now":
            circle(x + 13, y + 13, 12, "none", SOFT, 3)
            out.append(f'<path d="M{x + 13} {y + 1} A12 12 0 0 1 {x + 25} {y + 13}" fill="none" stroke="{PINE}" '
                       f'stroke-width="3" stroke-linecap="round"/>')
        else:
            circle(x + 13, y + 13, 12, "none", "#C9D1C6", 2)
        text(x + 42, y + 12, t, 15, 700 if st != "todo" else 500, INK if st != "todo" else MUTED)
        text(x + 42, y + 31, sub, 12.5, 400, MUTED)
    rect(fx + 676, fy + 528, 348, 28, 14, SOFT)
    ic("folder", fx + 688, fy + 534, MUTED, 1, 1.3)
    text(fx + 712, fy + 547, "Looking in  Documents › Bills › 2026", 12, 500, INK2)
    footer(fx, fy, "Everything stays on this PC.", "lock")
    rect(fx + W - 184, fy + H - 63, 144, 44, 22, SOFT)
    text(fx + W - 112, fy + H - 36, "Continue", 14, 600, MUTED, "middle")


# =========== 4. All set ===========
def all_set(fx, fy):
    setup_frame(fx, fy, 3)
    out.append('<defs><radialGradient id="ok" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#EAF6D3"/>'
               '<stop offset="1" stop-color="#EAF6D3" stop-opacity="0"/></radialGradient></defs>')
    circle(fx + W / 2, fy + 196, 80, "url(#ok)")
    circle(fx + W / 2, fy + 196, 40, LIME)
    ic("check", fx + W / 2 - 18, fy + 178, PINE, 2.25, 3.4)
    for dx, dy, s in [(-120, -30, 1.1), (110, -46, 0.9), (130, 20, 0.7), (-96, 36, 0.6)]:
        ic("spark", fx + W / 2 + dx, fy + 196 + dy, "#9DC86A", s, 1.6)
    text(fx + W / 2, fy + 290, "All set. Try it now.", 38, 700, INK, "middle", "-1")
    text(fx + W / 2, fy + 320, "Press this anywhere in Windows, type a few letters, press Enter.", 15, 400, INK2, "middle")
    kx = fx + W / 2 - 236
    for k, w in [("Ctrl", 112), ("Alt", 112), ("Space", 216)]:
        rect(kx, fy + 352 + 6, w, 76, 16, "#C9D3C5")
        rect(kx, fy + 352, w, 76, 16, CARD, LINE)
        text(kx + 18, fy + 412, k, 18, 700, INK2)
        kx += w + 16
    stats = [("folder", "24,891", "files found"), ("inbox", "1,204", "folders"), ("clock", "38 s", "to index"),
             ("drive", "4", "places")]
    sw = 168
    sx = fx + W / 2 - (sw * 4 + 16 * 3) / 2
    for i, (ico, n, l) in enumerate(stats):
        x = sx + i * (sw + 16)
        card(x, fy + 476, sw, 96, 18)
        rect(x + 16, fy + 492, 30, 30, 9, LIME_SOFT)
        ic(ico, x + 23, fy + 499, PINE, 1, 1.5)
        text(x + 56, fy + 513, l, 12, 500, MUTED)
        text(x + 16, fy + 554, n, 24, 700, INK, ls="-0.5")
    button(fx + W / 2 - 104, fy + 612, 208, "Open Ferret", "primary", 50, "arrow")
    text(fx + W / 2, fy + 694, "Closing the window keeps Ferret in the tray, so the shortcut keeps working.", 12.5, 400,
         MUTED, "middle")


# =========== 5. Home ===========
def app_frame(fx, fy, active, query=None):
    sidebar(fx, fy, active)
    titlebar(fx, fy, title=False, search=query)


def home(fx, fy):
    app_frame(fx, fy, "home", "")
    x0, y0 = fx + 268, fy + 64
    cw_total = W - 268 - 36
    # greeting banner with soft hills
    out.append('<defs><linearGradient id="ban" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#FFFFFF"/>'
               '<stop offset="1" stop-color="#E5F2DA"/></linearGradient>'
               '<linearGradient id="h1" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#BFDDA6"/>'
               '<stop offset="1" stop-color="#E5F2DA" stop-opacity="0"/></linearGradient>'
               '<linearGradient id="h2" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#8FBF8F"/>'
               '<stop offset="1" stop-color="#CFE6C3" stop-opacity="0"/></linearGradient></defs>')
    out.append(f'<clipPath id="bc"><rect x="{x0}" y="{y0 + 8}" width="{cw_total}" height="128" rx="22"/></clipPath>')
    rect(x0, y0 + 8, cw_total, 128, 22, "url(#ban)", LINE, shadow=True)
    out.append('<g clip-path="url(#bc)">')
    bx = x0 + cw_total
    path(f"M{bx - 420} {y0 + 136} C{bx - 330} {y0 + 70} {bx - 230} {y0 + 110} {bx - 150} {y0 + 70} "
         f"C{bx - 90} {y0 + 40} {bx - 40} {y0 + 60} {bx} {y0 + 50} V{y0 + 136}Z", "url(#h1)")
    path(f"M{bx - 300} {y0 + 136} C{bx - 220} {y0 + 96} {bx - 150} {y0 + 120} {bx - 80} {y0 + 92} "
         f"C{bx - 40} {y0 + 78} {bx - 10} {y0 + 90} {bx} {y0 + 86} V{y0 + 136}Z", "url(#h2)")
    for tx_, ty_, s in [(bx - 210, y0 + 84, 1), (bx - 186, y0 + 92, 0.8), (bx - 120, y0 + 66, 1.2)]:
        path(f"M{tx_} {ty_} l{6 * s} {-18 * s} l{6 * s} {18 * s}z", "#6F9F78")
    out.append("</g>")
    text(x0 + 30, y0 + 64, "Good evening", 30, 700, INK, ls="-0.8")
    text(x0 + 30, y0 + 94, "24,891 files ready to find across 4 places.", 15, 400, INK2)
    rect(x0 + 30, y0 + 106, 210, 1, 0, "none")
    # stats
    stats = [("folder", "24,891", "Files indexed", "+312 today"), ("drive", "4", "Places", "2 folders, 2 drives"),
             ("clock", "2 min ago", "Last update", "Updates on its own"), ("bolt", "0.3 ms", "Search speed", "Average today")]
    cw = (cw_total - 3 * 16) / 4
    for i, (ico, n, l, sub) in enumerate(stats):
        x = x0 + i * (cw + 16)
        card(x, y0 + 156, cw, 116, 20)
        rect(x + 18, y0 + 174, 34, 34, 10, LIME_SOFT)
        ic(ico, x + 27, y0 + 183, PINE, 1, 1.5)
        text(x + 62, y0 + 196, l, 12.5, 600, INK2)
        text(x + 18, y0 + 238, n, 26, 700, INK, ls="-0.6")
        text(x + 18, y0 + 258, sub, 11.5, 400, MUTED)
    text(x0, y0 + 312, "Quick actions", 17, 700)
    acts = [("search", "Quick search", "Ctrl + Alt + Space", True), ("plus", "Add a folder", "Search more places", False),
            ("refresh", "Update now", "Pick up new files", False)]
    aw = (cw_total - 2 * 16) / 3
    for i, (ico, t, s, hero) in enumerate(acts):
        x = x0 + i * (aw + 16)
        card(x, y0 + 328, aw, 76, 20, LIME_SOFT if hero else CARD)
        rect(x + 16, y0 + 344, 44, 44, 13, LIME if hero else LIME_SOFT)
        ic(ico, x + 30, y0 + 358, PINE, 1, 1.7)
        text(x + 74, y0 + 362, t, 15, 700, INK)
        text(x + 74, y0 + 382, s, 12.5, 400, INK2 if hero else MUTED)
        ic("arrow", x + aw - 36, y0 + 358, PINE if hero else MUTED, 1, 1.6)
    text(x0, y0 + 444, "Recently changed", 17, 700)
    text(x0 + cw_total, y0 + 444, "See all", 13, 600, PINE, "end")
    card(x0, y0 + 460, cw_total, 268, 20)
    rows = [("Invoice_INV-4471.pdf", "pdf", "Documents › Bills", "182 KB", "Today, 10:42"),
            ("Trek_budget_2026.xlsx", "xlsx", "Documents › Travel", "48 KB", "Today, 09:15"),
            ("Everest_basecamp.jpg", "jpg", "Pictures › Treks", "4.1 MB", "Yesterday"),
            ("Packing_list.docx", "docx", "Documents › Travel", "22 KB", "Dec 8"),
            ("Day3_drone.mp4", "mp4", "Videos › Treks", "1.1 GB", "Dec 6")]
    for j, (n, k, w_, sz, d) in enumerate(rows):
        ry = y0 + 470 + j * 51
        if j:
            line(x0 + 20, ry, x0 + cw_total - 20, ry)
        file_icon(x0 + 22, ry + 11, k, 30)
        text(x0 + 66, ry + 23, n, 14, 600)
        text(x0 + 66, ry + 41, w_, 12, 400, MUTED)
        text(x0 + cw_total - 200, ry + 32, sz, 12.5, 500, INK2, "end")
        text(x0 + cw_total - 22, ry + 32, d, 12.5, 500, INK2, "end")


# =========== 6. Search ===========
def search(fx, fy):
    app_frame(fx, fy, "search", "pdf invoice last month")
    x0, y0 = fx + 256, fy + 60
    dx = fx + W - 352
    card(dx, y0 + 4, 336, H - 80, 22)
    text(x0 + 12, y0 + 38, "Understood as", 12.5, 500, MUTED)
    cxp = x0 + 112
    for k, v in [("Kind", "PDF"), ("Changed", "Last month")]:
        cxp += chip(cxp, y0 + 18, k, v) + 8
    text(cxp + 4, y0 + 38, "+ name has “invoice”", 12.5, 500, INK2)
    text(x0 + 12, y0 + 92, "38 files", 28, 700, INK, ls="-0.8")
    rect(dx - 118, y0 + 70, 102, 26, 13, LIME_SOFT)
    ic("bolt", dx - 108, y0 + 75, PINE, 1, 1.4)
    text(dx - 88, y0 + 88, "0.3 ms", 12, 700, PINE)
    card(x0, y0 + 112, dx - x0 - 16, H - 60 - 160, 20)
    hy = y0 + 140
    for label, x, anchor in [("Name", x0 + 62, "start"), ("Where", x0 + 392, "start"), ("Size", dx - 136, "end"),
                             ("Changed", dx - 36, "end")]:
        text(x, hy, label, 12, 600, MUTED, anchor)
    line(x0 + 14, hy + 12, dx - 30, hy + 12)
    for j in range(9):
        ry = hy + 20 + j * 50
        if j == 0:
            rect(x0 + 8, ry, dx - x0 - 32, 46, 12, LIME_SOFT, LIME_LINE)
        file_icon(x0 + 22, ry + 9, "pdf", 28)
        text(x0 + 62, ry + 28, f"Invoice_INV-44{71 - j}.pdf", 14, 700 if j == 0 else 500)
        text(x0 + 392, ry + 28, "Documents › Bills", 12.5, 400, INK2)
        text(dx - 136, ry + 28, f"{182 - j * 7} KB", 12.5, 400, MUTED, "end")
        text(dx - 36, ry + 28, f"Nov {28 - j * 3}", 12.5, 400, MUTED, "end")
    ky = fy + H - 22
    kx = x0 + 12
    for k, l in [("↑ ↓", "move"), ("Enter", "open"), ("Ctrl Enter", "show in folder")]:
        kx += keycap(kx, ky - 18, k, None, 24, 10.5) + 6
        text(kx, ky, l, 12.5, 500, MUTED)
        kx += 8 * len(l) + 20
    # details
    px = dx + 20
    rect(px, y0 + 24, 296, 214, 16, SOFT)
    rect(px + 98, y0 + 46, 100, 132, 6, CARD, LINE, shadow=True)
    rect(px + 112, y0 + 64, 44, 8, 4, "#E5484D")
    for i, w_ in enumerate([72, 64, 70, 50, 66, 40]):
        rect(px + 112, y0 + 84 + i * 13, w_, 5, 2.5, "#E6EAE4")
    text(px, y0 + 270, "Invoice_INV-4471.pdf", 18, 700, INK, ls="-0.3")
    text(px, y0 + 292, "PDF document · 182 KB", 13, 400, MUTED)
    button(px, y0 + 310, 140, "Open", "primary", 42)
    button(px + 150, y0 + 310, 146, "Show in folder", "ghost", 42)
    facts = [("Where", "Documents › Bills"), ("Changed", "Nov 28, 2026, 10:42"), ("Created", "Nov 28, 2026, 10:41"),
             ("Size", "182 KB"), ("Found by", "Name starts with “invoice”")]
    for i, (k, v) in enumerate(facts):
        y = y0 + 392 + i * 32
        if i:
            line(px, y - 20, px + 296, y - 20)
        text(px, y, k, 12.5, 500, MUTED)
        text(px + 296, y, v, 12.5, 600, INK, "end")
    rect(px, y0 + 566, 118, 34, 17, SOFT)
    ic("copy", px + 14, y0 + 575, INK2, 1, 1.4)
    text(px + 38, y0 + 588, "Copy path", 12.5, 600, INK2)


# =========== 7. Quick search ===========
def quick(fx, fy):
    out.append('<defs><linearGradient id="wall" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#DCE8E0"/>'
               '<stop offset="0.55" stop-color="#C2D7C8"/><stop offset="1" stop-color="#A9C4B1"/></linearGradient></defs>')
    out.append(f'<clipPath id="qc"><rect x="{fx}" y="{fy}" width="{W}" height="{H}" rx="16"/></clipPath><g clip-path="url(#qc)">')
    rect(fx, fy, W, H, 0, "url(#wall)")
    path(f"M{fx} {fy + 520} C{fx + 300} {fy + 420} {fx + 640} {fy + 560} {fx + W} {fy + 450} V{fy + H} H{fx} Z", "#9DBBA6",
         extra=' opacity="0.7"')
    # blurred app windows behind
    rect(fx + 70, fy + 80, 360, 240, 14, "#FFFFFF", opacity=0.45)
    rect(fx + 880, fy + 140, 320, 300, 14, "#FFFFFF", opacity=0.4)
    rect(fx, fy + H - 48, W, 48, 0, "#FFFFFF", opacity=0.7)
    for i in range(7):
        rect(fx + W / 2 - 150 + i * 44, fy + H - 38, 28, 28, 7, "#C9D6CC", opacity=1 if i != 3 else 1)
    pw, ph = 760, 486
    px, py = fx + (W - pw) / 2, fy + 112
    rect(px, py, pw, ph, 20, "#FBFCFA", LINE, 1, shadow=True)
    logo(px + 20, py + 19, 28)
    text(px + 62, py + 41, "inv", 21, 600)
    line(px + 98, py + 22, px + 98, py + 46, PINE, 2)
    keycap(px + pw - 62, py + 20, "Esc", 42, 26, 11)
    line(px, py + 66, px + pw, py + 66)
    text(px + 24, py + 94, "Best matches", 12, 600, MUTED)
    rows = [("Invoice_INV-4471.pdf", "pdf", "Documents › Bills", "Nov 28"), ("Invoice_INV-4470.pdf", "pdf", "Documents › Bills", "Nov 21"),
            ("invoice-template.docx", "docx", "Documents › Templates", "Oct 3"), ("Invoice_scan_hotel.jpg", "jpg", "Pictures › Receipts", "Sep 30"),
            ("Invoices_2026.xlsx", "xlsx", "Documents › Finance", "Sep 12"), ("Old_invoices.zip", "zip", "Backups", "Aug 2"),
            ("Inventory_Q4.pptx", "pptx", "Work › Ops", "Jul 9")]
    for j, (n, k, w_, d) in enumerate(rows):
        ry = py + 104 + j * 46
        if j == 0:
            rect(px + 10, ry, pw - 20, 44, 12, LIME_SOFT, LIME_LINE)
        file_icon(px + 24, ry + 8, k, 28)
        text(px + 66, ry + 20, n, 14, 700 if j == 0 else 500)
        text(px + 66, ry + 36, w_, 11.5, 400, MUTED)
        text(px + pw - 26, ry + 27, d, 12, 500, MUTED, "end")
    fy2 = py + ph - 46
    out.append(f'<path d="M{px} {fy2} h{pw} v26 a20 20 0 0 1 -20 20 h{-(pw - 40)} a20 20 0 0 1 -20 -20z" fill="{SOFT}"/>')
    line(px, fy2, px + pw, fy2)
    ic("bolt", px + 22, fy2 + 15, "#6E8752", 1, 1.4)
    text(px + 44, fy2 + 28, "7 of 24,891 files · 0.2 ms", 12, 500, INK2)
    kx = px + pw - 478
    for l, ks in [("Open in Ferret", ["Tab"]), ("Show in folder", ["Ctrl", "↵"]), ("Open", ["↵"])]:
        text(kx, fy2 + 28, l, 12.5, 700 if l == "Open" else 500, INK if l == "Open" else INK2)
        kx += 7.4 * len(l) + 8
        for k in ks:
            kx += keycap(kx, fy2 + 10, k, None, 24, 10.5) + 4
        kx += 12
    out.append("</g>")


# =========== 8. Places ===========
def places(fx, fy):
    app_frame(fx, fy, "places", "")
    x0, y0 = fx + 268, fy + 64
    cw_total = W - 268 - 36
    text(x0, y0 + 46, "Places", 30, 700, INK, ls="-0.8")
    text(x0, y0 + 74, "Ferret searches these. Removing one only takes it out of search; files are not touched.", 14, 400, INK2)
    button(x0 + cw_total - 324, y0 + 22, 140, "Update now", "ghost", 42)
    button(x0 + cw_total - 172, y0 + 22, 172, "Add a folder", "primary", 42)
    rows = [("folder", "Downloads", "C:\\Users\\you\\Downloads", "3,120 files", 0.35),
            ("folder", "Documents", "C:\\Users\\you\\Documents", "9,412 files", 0.9),
            ("folder", "Pictures", "C:\\Users\\you\\Pictures", "11,840 files", 1.0),
            ("drive", "New Volume (E:)", "Whole drive", "519 files", 0.08)]
    card(x0, y0 + 104, cw_total, len(rows) * 84, 20)
    for i, (ico, t, p, n, share) in enumerate(rows):
        ry = y0 + 104 + i * 84
        if i:
            line(x0 + 20, ry, x0 + cw_total - 20, ry)
        rect(x0 + 20, ry + 20, 44, 44, 13, LIME_SOFT)
        ic(ico, x0 + 34, ry + 34, PINE, 1, 1.6)
        text(x0 + 80, ry + 38, t, 15, 700)
        text(x0 + 80, ry + 58, f"{p} · updated 2 min ago", 12.5, 400, MUTED)
        text(x0 + cw_total - 330, ry + 38, n, 13, 700, INK, "end")
        rect(x0 + cw_total - 430, ry + 50, 100, 5, 2.5, SOFT)
        rect(x0 + cw_total - 430, ry + 50, 100 * share, 5, 2.5, "#8FB09F")
        rect(x0 + cw_total - 120, ry + 25, 100, 34, 17, CARD, LINE)
        text(x0 + cw_total - 70, ry + 47, "Remove", 12.5, 600, INK2, "middle")
    by = y0 + 104 + len(rows) * 84 + 24
    rect(x0, by, cw_total, 118, 20, LIME_SOFT, LIME_LINE)
    rect(x0 + 22, by + 24, 40, 40, 12, CARD)
    ic("eye", x0 + 34, by + 36, PINE, 1, 1.5)
    text(x0 + 78, by + 42, "Skipped automatically", 15, 700, PINE)
    text(x0 + 78, by + 64, "Windows and program folders, node_modules, .git, AppData and the Recycle Bin.", 13, 400, "#5E7350")
    text(x0 + 78, by + 88, "Last update: 24,891 files, 1,204 folders in 38 s.", 13, 400, "#5E7350")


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

# Palette swatches in the free ninth slot
sx, sy = PAD + 2 * (W + GAP_X), PAD + 120 + 2 * (H + GAP_Y)
out.append('<g id="Palette and type">')
rect(sx, sy, W, H, 16, BASE, "#D6DDD3")
text(sx + 48, sy + 70, "Palette", 24, 800)
sw_ = [("Pine", PINE), ("Sidebar", SIDE), ("Lime", LIME), ("Lime soft", LIME_SOFT), ("Base", BASE), ("Soft", SOFT),
       ("Ink", INK), ("Muted", MUTED)]
for i, (n, c) in enumerate(sw_):
    x = sx + 48 + (i % 4) * 292
    y = sy + 100 + (i // 4) * 170
    rect(x, y, 272, 110, 18, c, LINE)
    text(x, y + 136, n, 14, 700)
    text(x + 272, y + 136, c, 13, 500, MUTED, "end")
text(sx + 48, sy + 470, "Type", 24, 800)
text(sx + 48, sy + 540, "Find any file", 48, 700, INK, ls="-1.4")
text(sx + 48, sy + 580, "Display · Inter / Segoe UI Variable Display · Bold 700 · tight tracking", 14, 400, MUTED)
text(sx + 48, sy + 630, "Body text in lists and panels, 14 / 13 px, regular and semibold.", 16, 400, INK2)
text(sx + 48, sy + 660, "Numbers use tabular figures: 24,891 · 0.3 ms · 182 KB", 16, 600, INK)
fi = 0
for k in ["pdf", "docx", "xlsx", "pptx", "zip", "mp4", "jpg", "py"]:
    file_icon(sx + 48 + fi * 56, sy + 700, k, 36)
    fi += 1
text(sx + 48 + 8 * 56 + 8, sy + 724, "File icons: Windows' own in the app (shown here as stand-ins)", 13, 400, MUTED)
out.append("</g>")

rows = (len(screens) + COLS) // COLS
BW = PAD * 2 + COLS * W + (COLS - 1) * GAP_X
BH = PAD + 120 + rows * (H + GAP_Y) + PAD - 40
head = [
    '<defs><filter id="sh" x="-10%" y="-10%" width="120%" height="130%">'
    '<feDropShadow dx="0" dy="6" stdDeviation="10" flood-color="#1B3A2E" flood-opacity="0.05"/></filter></defs>',
    f'<rect width="{BW}" height="{BH}" fill="{BOARD}"/>',
    f'<text x="{PAD}" y="{PAD + 10}" font-family="{FONT}" font-size="44" font-weight="700" fill="{INK}" letter-spacing="-1">Ferret · Visual design v2</text>',
    f'<text x="{PAD}" y="{PAD + 50}" font-family="{FONT}" font-size="18" fill="{MUTED}">Softer v2: light sidebar, muted pine for actions only, pale lime for selection, softer ink and shadows.</text>',
]
svg = (f'<svg xmlns="http://www.w3.org/2000/svg" width="{BW}" height="{BH}" viewBox="0 0 {BW} {BH}">'
       + "".join(head) + "".join(o for o in out if o) + "</svg>")
dest = Path(__file__).with_name("ferret-design-v2.svg")
dest.write_text(svg, encoding="utf-8")
print(dest, BW, "x", BH)
