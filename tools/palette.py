"""The game's one palette, art/palette.txt, and snapping art onto it.

Gemini never draws exactly the colors it is asked for, and each request drifts a little
differently, so sprites from separate requests look like they come from different games.
The cut tools snap every visible pixel to the nearest palette color, which makes the
same steel or leather the same color on every sprite, whichever request it came from.
"""
from pathlib import Path

from PIL import Image

PALETTE_FILE = Path(__file__).resolve().parent.parent / 'art' / 'palette.txt'


def load():
    """[(r, g, b), ...] in the file's order."""
    colors = []
    for line in PALETTE_FILE.read_text().splitlines():
        if line.startswith('#'):
            hex_ = line.split()[0][1:]
            colors.append(tuple(int(hex_[i:i + 2], 16) for i in (0, 2, 4)))
    return colors


def nearest(rgb, colors):
    """The palette color that looks closest ("redmean": weights red and blue by how light
    the red is, a cheap stand-in for how eyes judge distance)."""
    r, g, b = rgb

    def distance(c):
        mean = (r + c[0]) / 2
        dr, dg, db = r - c[0], g - c[1], b - c[2]
        return (2 + mean / 256) * dr * dr + 4 * dg * dg + (2 + (255 - mean) / 256) * db * db

    return min(colors, key=distance)


def snap(im):
    """A copy of an RGBA image with every visible pixel moved to its nearest palette color."""
    colors = load()
    out = im.convert('RGBA').copy()
    px = out.load()
    cache = {}
    for y in range(out.height):
        for x in range(out.width):
            r, g, b, a = px[x, y]
            if a:
                if (r, g, b) not in cache:
                    cache[r, g, b] = nearest((r, g, b), colors)
                px[x, y] = cache[r, g, b] + (255,)
    return out
