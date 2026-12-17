#!/usr/bin/env python3
"""Turn Gemini's sheet of menu icons into assets/menu_icons.png: one row of 24x24 cells.

The menus show items and skills with a finer drawing than the game's (24 art pixels a square,
shown at exactly 2x). The source is a screen capture of Gemini's picture, so its art pixels
are a fractional number of image pixels with soft edges. Averaging a block drags the magenta
in at every edge, so this reads one sample from the middle of each art pixel instead, after
finding where the grid starts. Magenta becomes see-through, every pixel snaps to the palette,
and the pink fringe that survives along an icon's edge is dropped, except in the cells listed
with --keep-pink (the shoulder slam's afterimages are meant to be pink). --spade redraws the
spade on the ace of spades in that cell: Gemini's lost its point and read as a blob.

    python3 tools/cut_menu_icons.py art/menu-icons-source.png assets/menu_icons.png --keep-pink 18 --spade 12
"""
import argparse

from PIL import Image

import palette

CELL = 24
PINKS = {(0xFF, 0x6F, 0xCF), (0xC2, 0x3A, 0x9E), (0xFF, 0xD6, 0xF2), (0x5A, 0x1E, 0x5C)}


def grid_offset(px, size, block):
    """Where the art grid starts, in image pixels: the shift at which the middle of each art
    pixel matches the points a third of a pixel either side of it best"""
    w, h = size
    cols, rows = round(w / block[0]), round(h / block[1])

    def at(x, y):
        return px[min(w - 1, max(0, int(x))), min(h - 1, max(0, int(y)))]

    def mismatch(ox, oy):
        total = 0
        for j in range(0, rows, 2):
            for i in range(0, cols, 2):
                cx, cy = ox + (i + .5) * block[0], oy + (j + .5) * block[1]
                a = at(cx, cy)
                for dx, dy in ((-1, 0), (1, 0), (0, -1), (0, 1)):
                    b = at(cx + dx * block[0] / 3, cy + dy * block[1] / 3)
                    total += sum(abs(p - q) for p, q in zip(a, b))
        return total

    # up to half an art pixel either way, in quarter image pixels: a whole pixel further would
    # move every icon over by one
    half = int(max(block) * 2)
    shifts = [s / 4 for s in range(-half, half + 1)]
    _, ox, oy = min((mismatch(ox, oy), ox, oy) for ox in shifts for oy in shifts)
    return ox, oy


def drop_pink_fringe(sheet, keep):
    """Pink pixels touching the background are magenta blurred into the icon's edge. Says how
    many it took from each cell, so a real pink edge that got eaten shows up."""
    px = sheet.load()
    w, h = sheet.size
    taken = {}
    while True:
        fringe = []
        for x in range(w):
            if x // CELL in keep:
                continue
            for y in range(h):
                r, g, b, a = px[x, y]
                if not a or (r, g, b) not in PINKS:
                    continue
                around = [px[x + dx, y + dy][3] if 0 <= x + dx < w and 0 <= y + dy < h else 0
                          for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1))]
                if 0 in around:
                    fringe.append((x, y))
        if not fringe:
            if taken:
                print('Pink fringe dropped (cell: pixels):', ', '.join(f'{c}: {n}' for c, n in sorted(taken.items())))
            return
        for p in fringe:
            px[p] = (0, 0, 0, 0)
            taken[p[0] // CELL] = taken.get(p[0] // CELL, 0) + 1


SPADE = ['..#..', '.###.', '#####', '#####', '..#..', '.###.']


def redraw_spade(sheet, cell):
    """The ace's spade, drawn by hand in the card's ink, in place of the dark blob in its middle"""
    px = sheet.load()
    left = cell * CELL
    card = px[left + 12, 9]
    ink = px[left + 8, 6]  # the A's pip in the top left corner
    for y in range(9, 16):
        for x in range(8, 16):
            if px[left + x, y] == ink:
                px[left + x, y] = card
    for j, row in enumerate(SPADE):
        for i, ch in enumerate(row):
            if ch == '#':
                px[left + 9 + i, 9 + j] = ink


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('src')
    ap.add_argument('out')
    ap.add_argument('--count', type=int, default=19)
    ap.add_argument('--columns', type=int, default=7)
    ap.add_argument('--rows', type=int, default=3)
    ap.add_argument('--keep-pink', type=int, nargs='*', default=[], help='cells whose pink is art')
    ap.add_argument('--spade', type=int, help="the ace of spades' cell, to redraw its spade")
    args = ap.parse_args()

    im = Image.open(args.src).convert('RGB')
    px = im.load()
    block = (im.width / (args.columns * CELL), im.height / (args.rows * CELL))
    ox, oy = grid_offset(px, im.size, block)
    print(f'Art pixels are {block[0]:.3f} x {block[1]:.3f} image pixels, grid starts at ({ox}, {oy})')

    sheet = Image.new('RGBA', (args.count * CELL, CELL), (0, 0, 0, 0))
    out = sheet.load()
    for n in range(args.count):
        col, row = n % args.columns, n // args.columns
        for y in range(CELL):
            for x in range(CELL):
                sx = ox + (col * CELL + x + .5) * block[0]
                sy = oy + (row * CELL + y + .5) * block[1]
                rgb = px[min(im.width - 1, int(sx)), min(im.height - 1, int(sy))]
                if not palette.nearer_magenta(rgb):
                    out[n * CELL + x, y] = rgb + (255,)
    sheet = palette.snap(sheet)
    drop_pink_fringe(sheet, set(args.keep_pink))
    if args.spade is not None:
        redraw_spade(sheet, args.spade)
    sheet.save(args.out)
    print(f'Wrote {args.out}: {sheet.width}x{sheet.height}')


if __name__ == '__main__':
    main()
