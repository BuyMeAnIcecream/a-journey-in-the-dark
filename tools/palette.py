"""The game's one palette, art/palette.txt, and snapping art onto it.

Gemini never draws exactly the colors it is asked for, and each request drifts a little
differently, so sprites from separate requests look like they come from different games.
The cut tools snap every visible pixel to the nearest palette color, which makes the
same steel or leather the same color on every sprite, whichever request it came from.
"""
from functools import lru_cache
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


def distance(a, b):
    """How different two colors look ("redmean": weights red and blue by how light the red
    is, a cheap stand-in for how eyes judge distance)."""
    mean = (a[0] + b[0]) / 2
    dr, dg, db = a[0] - b[0], a[1] - b[1], a[2] - b[2]
    return (2 + mean / 256) * dr * dr + 4 * dg * dg + (2 + (255 - mean) / 256) * db * db


def nearest(rgb, colors):
    """The palette color that looks closest."""
    return min(colors, key=lambda c: distance(rgb, c))


MAGENTA = (255, 0, 255)


@lru_cache(maxsize=None)
def nearer_magenta(rgb):
    """True when a color looks more like the magenta background than like any palette
    color. The pinks of the second glow are magenta-ish too; this keeps them in the sprite."""
    return distance(rgb, MAGENTA) < distance(rgb, nearest(rgb, load()))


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
