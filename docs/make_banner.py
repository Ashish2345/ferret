"""Draws docs/banner.png (README hero and GitHub social preview, 1280x640 at 2x). Run: python make_banner.py"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageFilter

here = Path(__file__).parent
S = 2
W, H = 1280 * S, 640 * S
F = lambda name, size: ImageFont.truetype(f"C:/Windows/Fonts/{name}", size * S)
semi, reg, bold = "seguisb.ttf", "segoeui.ttf", "segoeuib.ttf"
INK, BG = (23, 23, 23), (12, 12, 12)

img = Image.new("RGB", (W, H), BG)
d = ImageDraw.Draw(img)
# soft light behind the card
glow = Image.new("L", (W, H), 0)
ImageDraw.Draw(glow).ellipse((W * 0.5, -H * 0.2, W * 1.15, H * 1.1), fill=60)
img.paste((40, 40, 40), (0, 0), glow.filter(ImageFilter.GaussianBlur(160 * S)))
d = ImageDraw.Draw(img)

icon = Image.open(here.parent / "apps/window/src-tauri/icons/icon.png").convert("RGBA").resize((84 * S, 84 * S), Image.LANCZOS)
img.paste(icon, (88 * S, 150 * S), icon)
d.text((88 * S, 254 * S), "ferret", font=F(bold, 64), fill=(255, 255, 255))
d.text((90 * S, 344 * S), "Find any file in a few letters.", font=F(semi, 26), fill=(230, 230, 230))
d.text((90 * S, 382 * S), "Then let it tidy the rest.", font=F(reg, 26), fill=(150, 150, 150))
# shortcut chips
x = 90 * S
for i, k in enumerate(["Alt", "Shift", "Space"]):
    w = d.textlength(k, font=F(semi, 15)) + 26 * S
    d.rounded_rectangle((x, 448 * S, x + w, 482 * S), 8 * S, fill=(32, 32, 32), outline=(60, 60, 60), width=S)
    d.text((x + 13 * S, 455 * S), k, font=F(semi, 15), fill=(235, 235, 235))
    x += w + 10 * S
d.text((x + 6 * S, 456 * S), "from any app", font=F(reg, 15), fill=(130, 130, 130))
d.text((90 * S, 560 * S), "Windows 11  ·  Private by design  ·  Built with Rust", font=F(reg, 15), fill=(110, 110, 110))

# quick search card
cx, cy, cw, ch = 640 * S, 120 * S, 560 * S, 400 * S
shadow = Image.new("L", (W, H), 0)
ImageDraw.Draw(shadow).rounded_rectangle((cx, cy + 20 * S, cx + cw, cy + ch + 20 * S), 22 * S, fill=170)
img.paste((0, 0, 0), (0, 0), shadow.filter(ImageFilter.GaussianBlur(28 * S)))
d = ImageDraw.Draw(img)
d.rounded_rectangle((cx, cy, cx + cw, cy + ch), 20 * S, fill=(255, 255, 255))
# search field
d.ellipse((cx + 28 * S, cy + 30 * S, cx + 44 * S, cy + 46 * S), outline=(120, 120, 120), width=2 * S)
d.line((cx + 42 * S, cy + 44 * S, cx + 49 * S, cy + 51 * S), fill=(120, 120, 120), width=2 * S)
d.text((cx + 62 * S, cy + 24 * S), "invoice march", font=F(reg, 22), fill=INK)
tw = d.textlength("invoice march", font=F(reg, 22))
d.line((cx + 64 * S + tw, cy + 28 * S, cx + 64 * S + tw, cy + 54 * S), fill=INK, width=2 * S)
d.line((cx, cy + 78 * S, cx + cw, cy + 78 * S), fill=(236, 236, 236), width=S)
d.text((cx + 28 * S, cy + 94 * S), "Best match", font=F(semi, 13), fill=(120, 120, 120))
rows = [
    ("PDF", "Invoice-2026-03-Northwind.pdf", "Documents › Invoices · Mar 14", True),
    ("XLSX", "march-expenses.xlsx", "Downloads · Mar 31", False),
    ("PDF", "invoice_studio_rent_march.pdf", "Desktop · Mar 2", False),
    ("JPG", "receipt-march-cafe.jpg", "Pictures › Receipts · Mar 9", False),
]
y = cy + 120 * S
for ext, name, where, sel in rows:
    if sel:
        d.rounded_rectangle((cx + 14 * S, y - 6 * S, cx + cw - 14 * S, y + 52 * S), 12 * S, fill=(242, 242, 242))
    d.rounded_rectangle((cx + 28 * S, y + 2 * S, cx + 70 * S, y + 44 * S), 9 * S, fill=INK if sel else (240, 240, 240))
    ef = F(bold, 11)
    d.text((cx + 49 * S - d.textlength(ext, font=ef) / 2, y + 16 * S), ext, font=ef, fill=(255, 255, 255) if sel else (90, 90, 90))
    d.text((cx + 86 * S, y + 2 * S), name, font=F(semi, 17), fill=INK)
    d.text((cx + 86 * S, y + 26 * S), where, font=F(reg, 14), fill=(120, 120, 120))
    if sel:
        d.text((cx + cw - 70 * S, y + 14 * S), "Enter", font=F(semi, 13), fill=(120, 120, 120))
    y += 64 * S
d.text((cx + 28 * S, cy + ch - 34 * S), "4 of 9,412 files  ·  12 ms", font=F(reg, 13), fill=(140, 140, 140))

img.resize((1280, 640), Image.LANCZOS).save(here / "banner.png", optimize=True)
print("ok")
