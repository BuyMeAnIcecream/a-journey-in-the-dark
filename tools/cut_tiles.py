#!/usr/bin/env python3
"""Turn a generated row of map tiles into the game's tile sheet.

The input is one image with square tiles in a row, each filled edge to edge, with flat
magenta (#FF00FF) between them, like art/tiles-source.jpeg. Gemini draws them at whatever
pixel size it likes, so each tile is found by its own edges and read on a SIZE x SIZE grid
laid over it (the color in the middle of each grid square), which makes every tile fill
its cell exactly: a wall meets the next wall and floors meet without a seam. Then every
pixel is snapped to the game's palette (art/palette.txt), and the floors are lifted one
step (see LIFT). The output is one row of SIZE x SIZE cells, in the input's order.
tools/draw_walls.py then draws the wall pieces over the first cell and into a second row.

    python3 tools/cut_tiles.py art/tiles-source.jpeg assets/dungeon.png
    python3 tools/draw_walls.py
"""
import argparse

from PIL import Image

import palette
from cut_items import is_magenta


def tile_spans(im, y, min_width):
    """(start, end) of each run of non-magenta pixels along row y."""
    spans, start = [], None
    for x in range(im.width + 1):
        tile = x < im.width and not is_magenta(*im.getpixel((x, y)))
        if tile and start is None:
            start = x
        if not tile and start is not None:
            if x - start >= min_width:
                spans.append((start, x))
            start = None
    return spans


def read_tile(im, box, size):
    """The tile in box, read as size x size pixels: the middle half of each grid square,
    averaged, so JPEG noise and the magenta halo at the edges don't get in."""
    x0, y0, x1, y1 = box
    bw, bh = (x1 - x0) / size, (y1 - y0) / size
    tile = Image.new('RGB', (size, size))
    for j in range(size):
        for i in range(size):
            square = (round(x0 + (i + .25) * bw), round(y0 + (j + .25) * bh),
                      round(x0 + (i + .75) * bw), round(y0 + (j + .75) * bh))
            tile.putpixel((i, j), im.crop(square).resize((1, 1), Image.BOX).getpixel((0, 0)))
    return tile


# Floors one palette step lighter than they were asked for: on the darkest color a wall's
# shadow can't show, and the black of solid rock wouldn't stand apart from the rooms
LIFT = {(14, 12, 18): (26, 22, 32), (26, 22, 32): (38, 33, 45), (38, 33, 45): (54, 44, 58)}


def lift_floors(sheet, size):
    """Lift the floors (every tile between the first, the wall, and the last, the stairs).
    The stairs only get the floor around their opening lifted, so the hole stays dark."""
    sheet = sheet.convert('RGBA')
    px = sheet.load()
    floors = sheet.width // size - 1
    for x in range(size, floors * size):
        for y in range(size):
            r, g, b, a = px[x, y]
            px[x, y] = LIFT.get((r, g, b), (r, g, b)) + (a,)
    void, x0 = (14, 12, 18), floors * size
    todo = [(x, y) for x in range(size) for y in (0, size - 1)] + \
           [(x, y) for y in range(size) for x in (0, size - 1)]
    while todo:
        x, y = todo.pop()
        if 0 <= x < size and 0 <= y < size and px[x0 + x, y][:3] == void:
            px[x0 + x, y] = LIFT[void] + (255,)
            todo += [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]
    return sheet


def main():
    ap = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    ap.add_argument('src')
    ap.add_argument('out')
    ap.add_argument('--size', type=int, default=32, help='output cell size')
    ap.add_argument('--no-palette', action='store_true',
                    help="keep Gemini's colors instead of snapping to art/palette.txt")
    args = ap.parse_args()

    im = Image.open(args.src).convert('RGB')
    spans = tile_spans(im, im.height // 2, im.width // 100)
    if not spans:
        raise SystemExit('No tiles found. Is the background flat magenta?')
    sheet = Image.new('RGBA', (args.size * len(spans), args.size))
    for i, (x0, x1) in enumerate(spans):
        column = [is_magenta(*im.getpixel(((x0 + x1) // 2, y))) for y in range(im.height)]
        y0, y1 = column.index(False), im.height - column[::-1].index(False)
        sheet.paste(read_tile(im, (x0, y0, x1, y1), args.size), (i * args.size, 0))
    if not args.no_palette:
        sheet = lift_floors(palette.snap(sheet), args.size)
    sheet.save(args.out)
    print(f'{len(spans)} tiles, {args.size}x{args.size} each -> {args.out}')


if __name__ == '__main__':
    main()
