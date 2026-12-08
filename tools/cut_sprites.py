#!/usr/bin/env python3
"""Turn a generated character lineup into a game sprite sheet.

The input is one image with characters in a row on a flat magenta (#FF00FF) background,
like the art in art/. Each character is cut out, the magenta is made transparent (pixels
half-blended with it become the outline color), and all of them are scaled the same
amount into square cells with their feet on the bottom edge. Last, every sprite is
redrawn with one small shared palette (COLORS colors), which gives the flat bands of
color pixel art has instead of the in-between shades that shrinking leaves. The output
is one row of SIZE x SIZE cells, in the same order as the input.

    python3 tools/cut_sprites.py art/dwarves-source.webp assets/dwarves.png
    python3 tools/cut_sprites.py art/dwarves-source.webp /tmp/dwarves.png --colors 0  # keep every shade
    python3 tools/cut_sprites.py art/dwarves-source.webp /tmp/dwarves-64.png --size 64

If the input is already pixel art drawn on a grid and scaled up (each art pixel a solid
block), pass the grid with --grid COLSxROWS. The tool then reads one color from the middle
of each block and keeps those pixels as drawn, with no shrinking, as long as a figure fits
in a cell:

    python3 tools/cut_sprites.py art/dwarves-source.webp assets/dwarves.png --grid 128x32
"""
import argparse

from PIL import Image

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
            if exact:
                # pure magenta, or a light edge pixel compression blended into it
                if r > 180 and b > 180 and min(r, b) - g > 60:
                    px[x, y] = (0, 0, 0, 0)
                continue
            m = magentaness(r, g, b)
            if m > 70:
                px[x, y] = (0, 0, 0, 0)
            elif m > 25 and r > 90 and b > 90:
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
    """Undo a pixel-art upscale: one color from the middle of each of cols x rows blocks."""
    src = im.load()
    small = Image.new(im.mode, (cols, rows))
    dst = small.load()
    for j in range(rows):
        for i in range(cols):
            dst[i, j] = src[int((i + .5) * im.width / cols), int((j + .5) * im.height / rows)]
    return small


def shrink(cell, size):
    """Average down to size x size, then make every pixel fully opaque or fully clear."""
    small = cell.resize((size, size), Image.BOX)
    px = small.load()
    for y in range(size):
        for x in range(size):
            r, g, b, a = px[x, y]
            px[x, y] = (r, g, b, 255) if a >= 110 else (0, 0, 0, 0)
    return small


def reduce_colors(sheet, colors):
    """Redraw the visible pixels with one palette of at most `colors` colors, no dithering.

    The palette is picked from every sprite at once, so the same leather or steel gets the
    same colors on each figure."""
    alpha = sheet.getchannel('A')
    visible = [p[:3] for p, a in zip(sheet.getdata(), alpha.getdata()) if a]
    sample = Image.new('RGB', (len(visible), 1))
    sample.putdata(visible)
    palette = sample.quantize(colors, method=Image.Quantize.MEDIANCUT, kmeans=4)
    flat = sheet.convert('RGB').quantize(palette=palette, dither=Image.Dither.NONE)
    out = flat.convert('RGBA')
    out.putalpha(alpha)
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    parser.add_argument('input')
    parser.add_argument('output')
    parser.add_argument('--size', type=int, default=32, help='cell size in pixels (default 32)')
    parser.add_argument('--min-width', type=int, default=40,
                        help='narrower column runs are treated as specks, not figures')
    parser.add_argument('--colors', type=int, default=16,
                        help='size of the shared palette (default 16; 0 keeps every shade)')
    parser.add_argument('--grid', metavar='COLSxROWS',
                        help='the input is pixel art on this grid, scaled up: keep its pixels')
    args = parser.parse_args()

    im = Image.open(args.input).convert('RGBA')
    min_width = args.min_width
    if args.grid:
        cols, rows = (int(n) for n in args.grid.lower().split('x'))
        min_width = max(1, round(args.min_width * cols / im.width))
        im = sample_grid(im, cols, rows)
    key_out_magenta(im, exact=bool(args.grid))
    runs = find_figures(im, min_width)
    if not runs:
        raise SystemExit('No figures found. Is the background flat magenta?')

    figures = [im.crop((x0, 0, x1, im.height)) for x0, x1 in runs]
    figures = [f.crop(f.getbbox()) for f in figures]
    side = max(max(f.width, f.height) for f in figures)  # one scale for all of them
    keep_pixels = args.grid and side <= args.size

    sheet = Image.new('RGBA', (args.size * len(figures), args.size), (0, 0, 0, 0))
    for i, f in enumerate(figures):
        if keep_pixels:
            # Already the right size: place it as drawn, feet on the bottom edge
            sheet.alpha_composite(f, (i * args.size + (args.size - f.width) // 2, args.size - f.height))
            continue
        cell = Image.new('RGBA', (side, side), (0, 0, 0, 0))
        cell.paste(f, ((side - f.width) // 2, side - f.height))
        sheet.alpha_composite(shrink(cell, args.size), (i * args.size, 0))
    if args.colors:
        sheet = reduce_colors(sheet, args.colors)
    sheet.save(args.output)
    palette = f', {args.colors} colors' if args.colors else ''
    print(f'{len(figures)} sprites, {args.size}x{args.size} each{palette} -> {args.output}')


if __name__ == '__main__':
    main()
