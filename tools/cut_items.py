#!/usr/bin/env python3
"""Turn the generated item icon sheet into the game's item sprite sheet.

The input is art/items-source.jpeg: pixel-art icons in a grid of 6 columns, on flat
magenta (#FF00FF), each art pixel drawn as a solid BLOCK x BLOCK square. The tool reads
one color from the middle of each block (averaged, to wash out JPEG noise), makes the
magenta transparent, trims each icon, doubles it (one art pixel becomes 2x2 game pixels)
and centers it in a 32x32 cell. The output is one row of cells, in the input's order,
which is the order of the items in game_config.toml.

    python3 tools/cut_items.py art/items-source.jpeg assets/item_icons.png
"""
import argparse

from PIL import Image


def is_magenta(r, g, b):
    return r > 170 and b > 170 and min(r, b) - g > 60


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('src')
    ap.add_argument('out')
    ap.add_argument('--count', type=int, default=17, help='icons in the sheet')
    ap.add_argument('--columns', type=int, default=6, help='icons per row in the input')
    ap.add_argument('--block', type=int, default=24, help='size of one art pixel in the input')
    ap.add_argument('--scale', type=int, default=2, help='game pixels per art pixel')
    ap.add_argument('--size', type=int, default=32, help='output cell size')
    args = ap.parse_args()

    im = Image.open(args.src).convert('RGB')
    b, m = args.block, args.block // 4
    art = Image.new('RGBA', (im.width // b, im.height // b))
    px = art.load()
    for gy in range(art.height):
        for gx in range(art.width):
            middle = im.crop((gx * b + m, gy * b + m, (gx + 1) * b - m, (gy + 1) * b - m))
            r, g, bl = middle.resize((1, 1), Image.BOX).getpixel((0, 0))
            px[gx, gy] = (0, 0, 0, 0) if is_magenta(r, g, bl) else (r, g, bl, 255)

    cell = art.width // args.columns
    sheet = Image.new('RGBA', (args.size * args.count, args.size), (0, 0, 0, 0))
    for i in range(args.count):
        col, row = i % args.columns, i // args.columns
        icon = art.crop((col * cell, row * cell, (col + 1) * cell, (row + 1) * cell))
        icon = icon.crop(icon.getbbox())
        w, h = icon.width * args.scale, icon.height * args.scale
        if w > args.size or h > args.size:
            k = min(args.size / w, args.size / h)
            w, h = int(w * k), int(h * k)
        icon = icon.resize((w, h), Image.NEAREST)
        sheet.paste(icon, (i * args.size + (args.size - w) // 2, (args.size - h) // 2), icon)
    sheet.save(args.out)


if __name__ == '__main__':
    main()
