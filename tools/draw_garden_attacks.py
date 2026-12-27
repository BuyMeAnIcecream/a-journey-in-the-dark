"""Draw what the King's Garden's monsters put on the floor into assets/garden_attacks.png.

    row 0  the mark on a square the corrupt tree is about to hit: cracks in the paving with
           something green under them, in four frames that swell and fade
    row 1  the spiky flower's brambles: three looks, then the same three wilting, then two frames
           of them coming up

In the colours of docs/art/style-guide.md: bark for the canes, and blight, the green only enemies
have, for the cracks and thorns. No outlines.

Run from anywhere:
    python3 tools/draw_garden_attacks.py
"""
import math
import random
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SHEET = ROOT / 'assets' / 'garden_attacks.png'

ART = 16    # art pixels a square
SCALE = 2   # each shows as a 2x2 block
BLIGHT_DARK, BLIGHT, BLIGHT_CORE = '#5E8A2A', '#A8E04A', '#E4FF9A'
BARK_DARK, BARK, BARK_LIT = '#2A1430', '#4A2238', '#6A3A58'
DEAD, DEAD_LIT = '#6E3E1E', '#A8682A'   # a wilted cane is the brown of a dead hedge
SHADE = (0x24, 0x12, 0x2A, 150)

# The cracks run from the middle of the square to its sides, as lists of corners
CRACKS = [
    [(8, 8), (6, 6), (6, 4), (4, 2), (4, 1)],
    [(8, 8), (10, 7), (12, 7), (14, 5)],
    [(8, 8), (9, 10), (8, 12), (9, 14)],
    [(8, 8), (5, 9), (4, 11), (1, 12)],
    [(10, 7), (11, 4), (10, 2)],
    [(9, 10), (12, 11), (13, 13)],
]


def rgba(colour):
    return colour if isinstance(colour, tuple) else tuple(int(colour[i:i + 2], 16) for i in (1, 3, 5)) + (255,)


def line(a, b):
    n = max(abs(b[0] - a[0]), abs(b[1] - a[1]), 1)
    return [(round(a[0] + (b[0] - a[0]) * i / n), round(a[1] + (b[1] - a[1]) * i / n)) for i in range(n + 1)]


def mark(frame):
    """How far the green has got along the cracks goes with the frame; the square's corners, which
    say exactly which square it is, never fade"""
    swell = [0.35, 0.7, 1.0, 0.7][frame]
    px = {}
    for crack in CRACKS:
        path = [p for a, b in zip(crack, crack[1:]) for p in line(a, b)]
        for i, p in enumerate(path):
            along = i / len(path)
            px[p] = BLIGHT_CORE if along < swell - 0.6 else BLIGHT if along < swell else BLIGHT_DARK
    # A square inside the square, so two marks side by side still count as two
    for i in range(1, 15):
        colour = BLIGHT if min(i, 15 - i) < 5 else BLIGHT_DARK if i % 2 else None
        for p in ((i, 1), (i, 14), (1, i), (14, i)):
            if colour:
                px[p] = colour
    return px


def brambles(look, grown=1.0, wilted=False):
    """A tangle from one side of the square to the other: a dark thicket, canes looping through it,
    and thorns standing out of the top and here and there inside"""
    rng = random.Random(70 + look)
    tall = 9 * grown * (0.6 if wilted else 1)
    top = [14 - max(1, round(tall * (0.8 + 0.2 * math.sin(x * 1.1 + look * 2) + rng.uniform(-0.12, 0.08)))) for x in range(ART)]
    px = {(x, 15): SHADE for x in range(ART)}
    deep, under, over = (BARK, DEAD, DEAD_LIT) if wilted else (BARK_DARK, BARK, BARK_LIT)
    for x in range(ART):
        for y in range(top[x] + 1, 15):
            if rng.random() < 0.86:
                px[x, y] = deep
    for n in range(4):
        start, waves = rng.uniform(0, 6), rng.uniform(1.1, 1.7)
        middle, reach = 14 - tall * (0.3 + 0.16 * n), tall * 0.34
        for s in range(ART * 3):
            x = s / 3
            y = round(middle + math.sin(start + x / ART * 2 * math.pi * waves) * reach)
            x = int(x)
            if top[x] <= y < 15:
                px[x, y] = over
                if y + 1 < 15:
                    px[x, y + 1] = under
    if grown == 1.0:
        for x in range(look % 2 + 1, ART - 1, 3):
            green = BLIGHT_DARK if wilted or x % 2 else BLIGHT
            px[x, top[x]] = px[x + rng.choice((-1, 1)), top[x] - 1] = green
            px[x, rng.randint(top[x] + 3, 13) if top[x] < 10 else 13] = BLIGHT_DARK
    return px


def main():
    rows = [
        [mark(f) for f in range(4)],
        [brambles(i) for i in range(3)] + [brambles(i, wilted=True) for i in range(3)] + [brambles(0, 0.3), brambles(0, 0.7)],
    ]
    sheet = Image.new('RGBA', (max(map(len, rows)) * ART, len(rows) * ART))
    for r, row in enumerate(rows):
        for c, picture in enumerate(row):
            for (x, y), colour in picture.items():
                sheet.putpixel((c * ART + x, r * ART + y), rgba(colour))
    sheet.resize((sheet.width * SCALE, sheet.height * SCALE), Image.NEAREST).save(SHEET, optimize=True)
    print(f'Wrote {SHEET.relative_to(ROOT)}: {sheet.width * SCALE}x{sheet.height * SCALE}')


if __name__ == '__main__':
    main()
