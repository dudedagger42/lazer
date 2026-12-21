"""Generate assets/lazer.ico: three slanted green bars on a dark rounded tile.

Run from the repo root: python tools/icon/make_icon.py [preview.png]
Each size is drawn at 8x and downsampled so small sizes stay crisp.
"""
import sys
from PIL import Image, ImageDraw

ACCENT = (0x65, 0xEB, 0x97, 255)
TILE = (0x14, 0x16, 0x18, 255)
SIZES = [16, 24, 32, 48, 64, 256]


def draw(size):
    ss = 8
    n = size * ss
    im = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle([0, 0, n - 1, n - 1], radius=int(n * 0.22), fill=TILE)
    # Three parallel bars leaning right ("///").
    bar_w = n * 0.15
    gap = n * 0.11
    top, bot = n * 0.2, n * 0.8
    slant = n * 0.16
    total = 3 * bar_w + 2 * gap + slant
    x0 = (n - total) / 2
    for i in range(3):
        bx = x0 + i * (bar_w + gap)
        poly = [
            (bx + slant, top),
            (bx + slant + bar_w, top),
            (bx + bar_w, bot),
            (bx, bot),
        ]
        d.polygon(poly, fill=ACCENT)
        # Rounded ends.
        r = bar_w / 2
        for cx, cy in ((bx + slant + r, top), (bx + r, bot)):
            d.ellipse([cx - r * 0.98, cy - r * 0.6, cx + r * 0.98, cy + r * 0.6], fill=ACCENT)
    return im.resize((size, size), Image.LANCZOS)


def main():
    imgs = [draw(s) for s in SIZES]
    big = imgs[-1]
    big.save("assets/lazer.ico", sizes=[(s, s) for s in SIZES], append_images=imgs[:-1])
    if len(sys.argv) > 1:
        big.save(sys.argv[1])
        strip = Image.new("RGBA", (sum(SIZES) + 10 * len(SIZES), 256), (240, 240, 240, 255))
        x = 0
        for im in imgs:
            strip.paste(im, (x, 0), im)
            x += im.width + 10
        strip.save(sys.argv[1].replace(".png", "-sizes.png"))


main()
