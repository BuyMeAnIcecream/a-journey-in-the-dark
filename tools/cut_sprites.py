#!/usr/bin/env python3
"""Turn a generated character lineup into a game sprite sheet.

The input is one image with characters in a row on a flat magenta (#FF00FF) background,
like the art in art/. Each character is cut out, the magenta is made transparent (pixels
half-blended with it become the outline color), and all of them are scaled the same
amount into square cells with their feet on the bottom edge. Last, every pixel is snapped
to the game's palette (art/palette.txt), which gives the flat bands of color pixel art has
instead of the in-between shades that shrinking leaves, and the same colors every other
sprite uses. The output is one row of SIZE x SIZE cells, in the same order as the input.

    python3 tools/cut_sprites.py art/dwarves-source.jpeg assets/dwarves.png --grid 160x40
    python3 tools/cut_sprites.py art/dwarves-source.jpeg /tmp/dwarves.png --grid 160x40 --no-palette  # Gemini's colors
    python3 tools/cut_sprites.py art/painted-lineup.png /tmp/lineup-64.png --size 64

If the input is already pixel art drawn on a grid and scaled up (each art pixel a solid
block), pass the grid with --grid COLSxROWS. The tool then reads the middle of each block,
snaps it to the palette and keeps those pixels as drawn, never blending them. Gemini often
draws a figure a few pixels too wide for its cell; then the columns (or rows) most like
their neighbours are dropped until it fits, which a reader can't spot and keeps it sharp:

    python3 tools/cut_sprites.py art/dwarves-source.jpeg assets/dwarves.png --grid 160x40

When the figures are meant to differ in size (a small orc squire next to a warrior), add
--same-scale so every figure loses the same share of its lines:

    python3 tools/cut_sprites.py art/orcs-source.jpeg assets/orcs.png --grid 288x48 --same-scale

One figure Gemini drew too big for the others (the potion, as tall as a dwarf) gets its own
size with --fit INDEX:WxH, counting from 0:

    python3 tools/cut_sprites.py art/objects-source.jpeg assets/objects.png --grid 288x48 --same-scale --fit 0:13x20

Art in the new look is 16 art pixels a square (docs/art/style-guide.md), each shown as a 2x2
block in the game's 32-pixel cells. --scale 2 fits every figure into 16 art pixels, then draws
each art pixel as a 2x2 block:

    python3 tools/cut_sprites.py art/orcs-16-source.png assets/orcs.png --grid 96x16 --same-scale --scale 2

Figures that touch, with no empty column between them, are cut into equal columns with
--cells N instead:

    python3 tools/cut_sprites.py art/beasts-16-source.png assets/beasts.png --grid 32x16 --scale 2 --cells 2
"""
import argparse

from PIL import Image

import palette

OUTLINE = (34, 32, 52)


def magentaness(r, g, b):
    return min(r, b) - g


def key_out_magenta(im, exact=False):
    """Make the magenta background transparent. exact: pixel art has no edges blended into
    the background, so only colors close to pure magenta go (purple cloth stays)."""
    px = im.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, _ = px[x, y]
            m = magentaness(r, g, b)
            # magenta, or an edge block that is part magenta (it would snap to a red or
            # purple fringe), unless it is nearer a palette color: the pink glow is as
            # magenta-ish as the background by this measure alone.
            if m > 70 and palette.nearer_magenta((r, g, b)):
                px[x, y] = (0, 0, 0, 0)
            elif not exact and 65 < m <= 70 and r > 90 and b > 90:
                # above violet (the players' cloak is 57), with a gap for a violet Gemini
                # drew a little off, so a cloak isn't taken for a fringe
                px[x, y] = OUTLINE + (255,)


def find_figures(im, min_width):
    """Column ranges holding a figure, split by fully transparent columns."""
    alpha = im.getchannel('A')
    cols = [alpha.crop((x, 0, x + 1, im.height)).getbbox() is not None for x in range(im.width)]
    runs, start = [], None
    for x, filled in enumerate(cols + [False]):
        if filled and start is None:
            start = x
        if not filled and start is not None:
            if x - start >= min_width:
                runs.append((start, x))
            start = None
    return runs


def sample_grid(im, cols, rows):
    """Undo a pixel-art upscale: the average of the middle half of each of cols x rows
    blocks, which washes out JPEG noise without reaching into the next block."""
    small = Image.new(im.mode, (cols, rows))
    dst = small.load()
    bw, bh = im.width / cols, im.height / rows
    for j in range(rows):
        for i in range(cols):
            box = (round((i + .25) * bw), round((j + .25) * bh), round((i + .75) * bw), round((j + .75) * bh))
            dst[i, j] = im.crop(box).resize((1, 1), Image.BOX).getpixel((0, 0))
    return small


def fit_by_dropping(figure, width, height):
    """Make a pixel-art figure width x height without blending: while it is too wide, drop
    the column that differs least from the one left of it (then the same for rows). Those
    are the stretches where a line or a shape just goes on, so the figure keeps every
    feature and every pixel stays as drawn."""
    def drop(lines, keep):
        while len(lines) > keep:
            cost = [sum(p != q for p, q in zip(lines[k], lines[k - 1])) for k in range(1, len(lines))]
            del lines[1 + cost.index(min(cost))]
        return lines

    px = figure.load()
    columns = [[px[x, y] for y in range(figure.height)] for x in range(figure.width)]
    columns = drop(columns, width)
    rows = drop([list(r) for r in zip(*columns)], height)
    out = Image.new('RGBA', (len(rows[0]), len(rows)))
    for y, row in enumerate(rows):
        for x, p in enumerate(row):
            out.putpixel((x, y), p)
    return out


def shrink(cell, size):
    """Average down to size x size, then make every pixel fully opaque or fully clear."""
    small = cell.resize((size, size), Image.BOX)
    px = small.load()
    for y in range(size):
        for x in range(size):
            r, g, b, a = px[x, y]
            px[x, y] = (r, g, b, 255) if a >= 110 else (0, 0, 0, 0)
    return small


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('input')
    parser.add_argument('output')
    parser.add_argument('--size', type=int, default=32, help='cell size in pixels (default 32)')
    parser.add_argument('--min-width', type=int, default=40,
                        help='narrower column runs are treated as specks, not figures')
    parser.add_argument('--no-palette', action='store_true',
                        help="keep Gemini's colors instead of snapping to art/palette.txt")
    parser.add_argument('--grid', metavar='COLSxROWS',
                        help='the input is pixel art on this grid, scaled up: keep its pixels')
    parser.add_argument('--same-scale', action='store_true',
                        help='with --grid: shrink every figure as much as the biggest, so a '
                             'small one stays smaller than a big one')
    parser.add_argument('--cells', type=int,
                        help='cut the picture into this many equal columns, for figures that '
                             'touch (a tail under the next one\'s club) instead of finding gaps')
    parser.add_argument('--scale', type=int, default=1,
                        help='game pixels per art pixel: 2 fits each figure into size/2 art '
                             'pixels and draws each as a 2x2 block (the new 16-pixel look)')
    parser.add_argument('--fit', metavar='INDEX:WxH', action='append', default=[],
                        help='with --grid: drop lines until figure INDEX (from 0) is WxH, for '
                             'one Gemini drew too big for the rest; repeat for more')
    args = parser.parse_args()

    cell = args.size // args.scale  # art pixels a cell
    fits = {int(i): tuple(int(n) for n in wh.lower().split('x'))
            for i, wh in (f.split(':') for f in args.fit)}

    im = Image.open(args.input).convert('RGBA')
    min_width = args.min_width
    if args.grid:
        cols, rows = (int(n) for n in args.grid.lower().split('x'))
        min_width = max(1, round(args.min_width * cols / im.width))
        im = sample_grid(im, cols, rows)
    key_out_magenta(im, exact=bool(args.grid))
    if args.cells:
        runs = [(round(i * im.width / args.cells), round((i + 1) * im.width / args.cells))
                for i in range(args.cells)]
    else:
        runs = find_figures(im, min_width)
    if not runs:
        raise SystemExit('No figures found. Is the background flat magenta?')

    figures = [im.crop((x0, 0, x1, im.height)) for x0, x1 in runs]
    figures = [f.crop(f.getbbox()) for f in figures]
    side = max(max(f.width, f.height) for f in figures)  # one scale for all of them

    sheet = Image.new('RGBA', (cell * len(figures), cell), (0, 0, 0, 0))
    for i, f in enumerate(figures):
        if args.grid:
            if not args.no_palette:
                f = palette.snap(f)
            scale = min(1, cell / (side if args.same_scale else max(f.size)))
            w, h = fits.get(i, (round(f.width * scale), round(f.height * scale)))
            if (w, h) != f.size:
                print(f'sprite {i} is {f.width}x{f.height}: dropped lines to {w}x{h}')
                f = fit_by_dropping(f, w, h)
            # feet on the bottom edge
            sheet.alpha_composite(f, (i * cell + (cell - f.width) // 2, cell - f.height))
            continue
        box = Image.new('RGBA', (side, side), (0, 0, 0, 0))
        box.paste(f, ((side - f.width) // 2, side - f.height))
        sheet.alpha_composite(shrink(box, cell), (i * cell, 0))
    if not args.no_palette:
        sheet = palette.snap(sheet)
    sheet = sheet.resize((sheet.width * args.scale, sheet.height * args.scale), Image.NEAREST)
    sheet.save(args.output)
    print(f'{len(figures)} sprites, {args.size}x{args.size} each -> {args.output}')


if __name__ == '__main__':
    main()
