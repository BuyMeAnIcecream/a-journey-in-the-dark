#!/usr/bin/env python3
"""Turn a generated character lineup into a game sprite sheet.

The input is one image with characters in a row on a flat magenta (#FF00FF) background,
like the art in art/. Each character is cut out, the magenta is made transparent (pixels
half-blended with it become the outline color), and all of them are scaled the same
amount into square cells with their feet on the bottom edge. The output is one row of
SIZE x SIZE cells, in the same order as the input.

    python3 tools/cut_sprites.py art/dwarves-source.webp assets/dwarves.png
    python3 tools/cut_sprites.py art/dwarves-source.webp /tmp/dwarves-64.png --size 64
"""
import argparse

from PIL import Image

OUTLINE = (34, 32, 52)


def magentaness(r, g, b):
    return min(r, b) - g


def key_out_magenta(im):
    px = im.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, _ = px[x, y]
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
    args = parser.parse_args()

    im = Image.open(args.input).convert('RGBA')
    key_out_magenta(im)
    runs = find_figures(im, args.min_width)
    if not runs:
        raise SystemExit('No figures found. Is the background flat magenta?')

    figures = [im.crop((x0, 0, x1, im.height)) for x0, x1 in runs]
    figures = [f.crop(f.getbbox()) for f in figures]
    side = max(max(f.width, f.height) for f in figures)  # one scale for all of them

    sheet = Image.new('RGBA', (args.size * len(figures), args.size), (0, 0, 0, 0))
    for i, f in enumerate(figures):
        cell = Image.new('RGBA', (side, side), (0, 0, 0, 0))
        cell.paste(f, ((side - f.width) // 2, side - f.height))
        sheet.alpha_composite(shrink(cell, args.size), (i * args.size, 0))
    sheet.save(args.output)
    print(f'{len(figures)} sprites, {args.size}x{args.size} each -> {args.output}')


if __name__ == '__main__':
    main()
