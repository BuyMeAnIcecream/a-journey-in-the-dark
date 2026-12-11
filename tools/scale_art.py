"""Turn art drawn at its true size (one image pixel per art pixel, on flat magenta) into a sheet.

Gemini sometimes draws exactly the size it is asked for, like the monuments (144 by 80 art
pixels for three things three squares wide). Then there is nothing to measure or cut: each
pixel is snapped to the palette, magenta becomes see-through, and every art pixel is doubled
into the 2x2 block it shows as in the game.

    python3 tools/scale_art.py art/monuments-source.png assets/monuments.png
"""
import sys

from PIL import Image

import palette

MAGENTA_MIN = 190  # red and blue at least this, green at most 255 - this, is the background


def main(source, out):
    im = Image.open(source).convert('RGBA')
    px = im.load()
    for y in range(im.height):
        for x in range(im.width):
            r, g, b, _ = px[x, y]
            if r >= MAGENTA_MIN and b >= MAGENTA_MIN and g <= 255 - MAGENTA_MIN:
                px[x, y] = (0, 0, 0, 0)
    sheet = palette.snap(im).resize((im.width * 2, im.height * 2), Image.NEAREST)
    sheet.save(out)
    print(f'Wrote {out}: {sheet.width}x{sheet.height}')


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2])
