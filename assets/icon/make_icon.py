# Run: python3 assets/icon/make_icon.py assets/icon (needs Pillow). Our own drawing.
# Draws Schreiber's icon: an index card with a red rule on a warm tile, and a pen.
import sys
from PIL import Image, ImageDraw, ImageFilter
out = sys.argv[1]
S = 2048  # supersampled 512 * 4
k = S / 512
def sc(v): return v * k
img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
# Tile with a vertical gradient #E0913A -> #B5512C.
grad = Image.new("RGBA", (S, S))
gd = ImageDraw.Draw(grad)
for y in range(S):
    t = y / (S - 1)
    c = tuple(int(a + (b - a) * t) for a, b in zip((0xE0, 0x91, 0x3A), (0xB5, 0x51, 0x2C))) + (255,)
    gd.line([(0, y), (S, y)], fill=c)
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle([sc(24), sc(24), sc(488), sc(488)], radius=sc(104), fill=255)
img.paste(grad, (0, 0), mask)
# The card, tilted a little, with its shadow.
card = Image.new("RGBA", (S, S), (0, 0, 0, 0))
cd = ImageDraw.Draw(card)
x0, y0, x1, y1 = sc(112), sc(150), sc(400), sc(362)
cd.rounded_rectangle([x0, y0, x1, y1], radius=sc(10), fill=(255, 253, 246, 255))
cd.line([(x0 + sc(4), sc(196)), (x1 - sc(4), sc(196))], fill=(214, 74, 66, 255), width=int(sc(7)))
for y in (238, 276, 314):
    cd.line([(x0 + sc(4), sc(y)), (x1 - sc(4), sc(y))], fill=(170, 200, 232, 255), width=int(sc(5)))
cd.rounded_rectangle([sc(138), sc(166), sc(300), sc(180)], radius=sc(7), fill=(70, 62, 56, 255))
shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(shadow).rounded_rectangle([x0 + sc(6), y0 + sc(12), x1 + sc(6), y1 + sc(12)], radius=sc(10), fill=(60, 20, 0, 110))
shadow = shadow.filter(ImageFilter.GaussianBlur(sc(10)))
shadow = shadow.rotate(-6, resample=Image.BICUBIC, center=(S / 2, S / 2))
card = card.rotate(-6, resample=Image.BICUBIC, center=(S / 2, S / 2))
tile = Image.new("RGBA", (S, S), (0, 0, 0, 0))
tile.paste(shadow, (0, 0), shadow)
tile.paste(card, (0, 0), card)
clipped = Image.new("RGBA", (S, S), (0, 0, 0, 0))
clipped.paste(tile, (0, 0), mask)
img = Image.alpha_composite(img, clipped)
# The pen, across the card's corner.
pen = Image.new("RGBA", (S, S), (0, 0, 0, 0))
pd = ImageDraw.Draw(pen)
cx, cy = S * 0.66, S * 0.62
body = [(cx - sc(18), cy - sc(150)), (cx + sc(18), cy - sc(150)), (cx + sc(18), cy + sc(70)), (cx - sc(18), cy + sc(70))]
pd.polygon(body, fill=(40, 44, 58, 255))
pd.polygon([(cx - sc(18), cy + sc(70)), (cx + sc(18), cy + sc(70)), (cx, cy + sc(120))], fill=(236, 200, 120, 255))
pd.polygon([(cx - sc(5), cy + sc(104)), (cx + sc(5), cy + sc(104)), (cx, cy + sc(120))], fill=(40, 44, 58, 255))
pd.rectangle([cx - sc(18), cy - sc(150), cx + sc(18), cy - sc(122)], fill=(214, 74, 66, 255))
pd.line([(cx - sc(6), cy - sc(110)), (cx - sc(6), cy + sc(56))], fill=(255, 255, 255, 60), width=int(sc(6)))
pen = pen.rotate(-35, resample=Image.BICUBIC, center=(cx, cy))
img = Image.alpha_composite(img, pen)
big = img.resize((1024, 1024), Image.LANCZOS)
for size in (16, 24, 32, 48, 64, 128, 256, 512, 1024):
    big.resize((size, size), Image.LANCZOS).save(f"{out}/schreiber-{size}.png")
big.save(f"{out}/schreiber.ico", sizes=[(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
big.save(f"{out}/schreiber.icns")
