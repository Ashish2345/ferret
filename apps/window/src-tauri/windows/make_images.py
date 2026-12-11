"""Draws the installer's side and header pictures (NSIS wants 24-bit BMP). Run: python make_images.py"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

here = Path(__file__).parent
icon = Image.open(here.parent / "icons" / "icon.png").convert("RGBA")
semi = "C:/Windows/Fonts/seguisb.ttf"
reg = "C:/Windows/Fonts/segoeui.ttf"
INK, MUTE = (23, 23, 23), (115, 115, 115)

# Welcome and finish pages: 164 x 314, shown on the left.
side = Image.new("RGB", (164, 314), INK)
d = ImageDraw.Draw(side)
mark = icon.resize((56, 56), Image.LANCZOS)
side.paste(mark, (24, 34), mark)
d.text((24, 104), "ferret", font=ImageFont.truetype(semi, 26), fill=(255, 255, 255))
f = ImageFont.truetype(reg, 12)
for i, line in enumerate(["Find any file in a", "few letters. Keep the", "rest tidy for you."]):
    d.text((24, 146 + i * 17), line, font=f, fill=(190, 190, 190))
d.line((24, 270, 140, 270), fill=(64, 64, 64))
d.text((24, 278), "Alt + Shift + Space", font=ImageFont.truetype(semi, 11), fill=(230, 230, 230))
side.save(here / "sidebar.bmp")

# Other pages: 150 x 57, top right.
head = Image.new("RGB", (150, 57), (255, 255, 255))
d = ImageDraw.Draw(head)
m = icon.resize((30, 30), Image.LANCZOS)
head.paste(m, (110, 13), m)
head.save(here / "header.bmp")
print("ok")
