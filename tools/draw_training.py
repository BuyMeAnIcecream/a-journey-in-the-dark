"""Draw the training dummy, and lay in the icons of the skills it teaches, into assets/training.png.

    (0,0)  the training dummy: a straw sack on a post, a crude target painted on its chest,
           straw poking out where it has been slammed once too often
    (1,0)  Toss's icon: a dwarf shooting off the top of a stretched spring, from Gemini's
           art/toss-32-source.png at 32 art pixels a square (prompt in art/toss-source.prompt.txt)
    (2,0)  Shoulder slam's icon: a steel shoulder plate dashing left to right, from Gemini's
           art/skills-16-source.png (prompt in art/skills-source.prompt.txt)

Flat colours, no outlines, very few pixels (docs/art/style-guide.md), 16 art pixels a square
(the Toss icon excepted), each shown as a 2x2 block. Every colour is a palette key
(tools/pixel_art.py). Run from anywhere:
    python3 tools/draw_training.py
"""
from pathlib import Path

from PIL import Image

from pixel_art import ART, PALETTE, Square, write_sheet

ROOT = Path(__file__).resolve().parent.parent
SHEET = ROOT / "assets" / "training.png"
SOURCE = ROOT / "art" / "skills-16-source.png"  # Gemini's icons, read back at 16 art pixels a square
TOSS_SOURCE = ROOT / "art" / "toss-32-source.png"  # Gemini's launch ideas, read back at 32 a square
KEY_OF = {}
for key, hex_ in PALETTE.items():
    KEY_OF.setdefault(hex_, key)


def from_source(col, row, mirror=False):
    """One square of SOURCE as palette keys, flipped left to right if asked"""
    im = Image.open(SOURCE).convert('RGBA')
    s = Square()
    for y in range(ART):
        for x in range(ART):
            r, g, b, a = im.getpixel((col * ART + x, row * ART + y))
            if a:
                s.put(ART - 1 - x if mirror else x, y, KEY_OF['#%02X%02X%02X' % (r, g, b)])
    return s


def dummy():
    s = Square()
    s.stamp([
        "................",
        "................",
        "......yaay......",
        ".....aooooa.....",
        ".....oooooa.....",
        ".....aoooaa.....",
        ".y...e1111e...y.",
        "yay111aoooa111ay",
        ".y...oCCCoa...y.",
        ".....oCbCoa.....",
        ".....oCCCoa.....",
        ".....aoooaa.....",
        "......ya.y......",
        ".......11.......",
        ".......11.......",
        ".....111111.....",
    ], 0, 0)
    return s


def toss_icon():
    # Gemini's stretched spring, a dwarf shooting off its top (the first in TOSS_SOURCE). Gemini
    # drew it at 32 art pixels a square, twice as fine as the rest; merged down to 16 the coils
    # melt into a blob, and the coils are the whole idea, so it goes in at its own size
    return Image.open(TOSS_SOURCE).convert('RGBA').crop((0, 0, 32, 32))


def slam_icon():
    # Gemini's steel shoulder plate dashing, its afterimage trailing behind it (the first of
    # the second row in art/skills-16-source.png), turned round so the charge runs left to right
    return from_source(0, 1, mirror=True)


def main():
    write_sheet(SHEET, [[dummy(), Square(), slam_icon()]])
    sheet = Image.open(SHEET).convert('RGBA')
    sheet.alpha_composite(toss_icon(), (32, 0))
    sheet.save(SHEET)


if __name__ == '__main__':
    main()
