#!/usr/bin/env python3
"""Build art/style-reference.png, the picture attached to every art request so Gemini can
see our style instead of only reading about it.

It lays out our own sprites in the current style (SHEETS: add each sheet once it is redrawn), enlarged
8x on flat magenta and snapped to the palette, and under them a strip of the palette (art/palette.txt) in its order.
Only sheets git tracks go in: the 32rogues pack must never be sent to an image model.

    python3 tools/style_reference.py
"""
from pathlib import Path

from PIL import Image

import palette

ROOT = Path(__file__).resolve().parent.parent
SHEETS = ['dwarves.png', 'orcs.png', 'dungeon.png', 'objects.png', 'flames.png', 'item_icons.png', 'shop.png', 'beasts.png']
CELL, SCALE, GAP, COLUMNS = 32, 8, 16, 8
MAGENTA = (255, 0, 255, 255)


def cells(sheet):
    im = Image.open(ROOT / 'assets' / sheet).convert('RGBA')
    return [im.crop((x, 0, x + CELL, CELL)) for x in range(0, im.width, CELL)]


def main():
    sprites = [palette.snap(c) for sheet in SHEETS for c in cells(sheet) if c.getbbox()]
    colors = palette.load()
    step = CELL * SCALE + GAP
    rows = -(-len(sprites) // COLUMNS)
    width = COLUMNS * step + GAP
    swatch = (width - 2 * GAP) // len(colors)
    out = Image.new('RGBA', (width, rows * step + swatch + 2 * GAP), MAGENTA)
    for i, sprite in enumerate(sprites):
        big = sprite.resize((CELL * SCALE, CELL * SCALE), Image.NEAREST)
        out.alpha_composite(big, (GAP + i % COLUMNS * step, GAP + i // COLUMNS * step))
    top = rows * step + GAP
    for i, rgb in enumerate(colors):
        out.paste(rgb + (255,), (GAP + i * swatch, top, GAP + (i + 1) * swatch, top + swatch))
    out.convert('RGB').save(ROOT / 'art' / 'style-reference.png')


if __name__ == '__main__':
    main()
