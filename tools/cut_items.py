#!/usr/bin/env python3
"""Turn a generated sheet of item icons into the game's item sprite sheet.

The input is a sheet like art/items-source.jpeg: pixel-art icons in a grid (6 columns by
default), on flat magenta (#FF00FF), each art pixel drawn as a solid square block. The tool
finds the size of those blocks and where their grid starts, reads one color from the middle
of each block's quarters (averaged, to wash out JPEG noise), so each art pixel becomes 2x2
game pixels, makes the magenta transparent, trims each icon and centers it in a 32x32 cell.
Reading quarters also keeps any detail Gemini drew at half the pixel size crisp.
The output is one row of cells in the input's order, left to right, top to bottom, which is
the order of the items in game_config.toml.

    python3 tools/cut_items.py art/items-source.jpeg assets/item_icons.png

If it finds the wrong block size, pass the right one with --block (in image pixels; it may
be fractional, e.g. --block 21.33).
"""
import argparse
import math

from PIL import Image


def is_magenta(r, g, b):
    return r > 170 and b > 170 and min(r, b) - g > 60


def find_grid(im):
    """(block, x0, y0): the art pixel size in image pixels, and where the grid starts.

    Collects the positions where the color changes along rows and columns, then picks the
    period that lines the most of them up. Halves and thirds of the real block line them up
    just as well, so it takes the largest period that scores close to the best.
    """
    px = im.load()
    w, h = im.size

    def edges(along_x):
        pos = []
        n, m = (w, h) if along_x else (h, w)
        for j in range(0, m, max(1, m // 60)):
            last = None
            for i in range(n):
                p = px[i, j] if along_x else px[j, i]
                if last is not None and sum(abs(a - b) for a, b in zip(p, last)) > 90:
                    pos.append(i)
                last = p
        return pos

    ex, ey = edges(True), edges(False)
    every = ex + ey
    if not every:
        raise SystemExit('no edges found: is the sheet blank?')

    def fit(b, pos):
        c = sum(math.cos(2 * math.pi * x / b) for x in pos)
        s = sum(math.sin(2 * math.pi * x / b) for x in pos)
        return math.hypot(c, s) / len(pos), math.atan2(s, c)

    scores = [(b / 20, fit(b / 20, every)[0]) for b in range(80, 1281)]  # 4.0 to 64.0 pixels
    best = max(s for _, s in scores)
    block = max(b for b, s in scores if s >= 0.85 * best)
    block = max((block + d / 100 for d in range(-10, 11)), key=lambda b: fit(b, every)[0])

    def offset(pos):
        o = (fit(block, pos)[1] / (2 * math.pi) * block) % block
        return o - block if o > block - 0.5 else o

    return block, offset(ex), offset(ey)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('src')
    ap.add_argument('out')
    ap.add_argument('--count', type=int, default=17, help='icons in the sheet')
    ap.add_argument('--columns', type=int, default=6, help='icons per row in the input')
    ap.add_argument('--rows', type=int, help='rows in the input (default: as many as count needs)')
    ap.add_argument('--block', type=float, help='size of one art pixel in the input (default: found)')
    ap.add_argument('--scale', type=int, default=2, help='game pixels per art pixel')
    ap.add_argument('--size', type=int, default=32, help='output cell size')
    args = ap.parse_args()
    rows = args.rows or math.ceil(args.count / args.columns)

    im = Image.open(args.src).convert('RGB')
    if args.block:
        b, x0, y0 = args.block, 0.0, 0.0
    else:
        b, x0, y0 = find_grid(im)
        print(f'art pixels are {b:.2f} image pixels, grid starts at ({x0:.1f}, {y0:.1f})')
    x0, y0 = max(x0, 0.0), max(y0, 0.0)
    # Read the sheet one game pixel at a time (an art pixel is scale x scale game pixels).
    # Art on the grid comes out exactly as if each art pixel were read and enlarged, and
    # detail Gemini drew at a finer size (half-size pixels, say) stays crisp instead of
    # being averaged into a grey smudge.
    s = b / args.scale

    def sample(left, top, size):
        m = size / 4
        middle = im.crop((round(left + m), round(top + m), round(left + size - m), round(top + size - m)))
        return middle.resize((1, 1), Image.BOX).getpixel((0, 0))

    def pixel(rgb):
        return (0, 0, 0, 0) if is_magenta(*rgb) else rgb + (255,)

    art_w, art_h = int((im.width - x0) / b), int((im.height - y0) / b)
    game = Image.new('RGBA', (art_w * args.scale, art_h * args.scale))
    px = game.load()
    for ay in range(art_h):
        for ax in range(art_w):
            left, top = x0 + ax * b, y0 + ay * b
            whole = sample(left, top, b)
            parts = {(dx, dy): sample(left + dx * s, top + dy * s, s)
                     for dy in range(args.scale) for dx in range(args.scale)}
            # one flat color unless the parts really differ (finer detail, not JPEG noise)
            split = any(max(abs(a - c) for a, c in zip(rgb, whole)) > 48 for rgb in parts.values())
            for (dx, dy), rgb in parts.items():
                px[ax * args.scale + dx, ay * args.scale + dy] = pixel(rgb if split else whole)

    cw, ch = game.width / args.columns, game.height / rows
    sheet = Image.new('RGBA', (args.size * args.count, args.size), (0, 0, 0, 0))
    for i in range(args.count):
        col, row = i % args.columns, i // args.columns
        icon = game.crop((round(col * cw), round(row * ch), round((col + 1) * cw), round((row + 1) * ch)))
        box = icon.getbbox()
        if not box:
            print(f'cell {i} is empty')
            continue
        icon = icon.crop(box)
        w, h = icon.size
        if w > args.size or h > args.size:
            k = min(args.size / w, args.size / h)
            w, h = max(1, int(w * k)), max(1, int(h * k))
            icon = icon.resize((w, h), Image.NEAREST)
            print(f'cell {i} is too big for {args.size}px and was shrunk')
        sheet.paste(icon, (i * args.size + (args.size - w) // 2, (args.size - h) // 2), icon)
    sheet.save(args.out)


if __name__ == '__main__':
    main()
