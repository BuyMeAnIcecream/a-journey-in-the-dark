"""Draw the training dummy, and lay in the icons of the skills it teaches, into assets/training.png.

    (0,0)  the training dummy: a straw sack on a post, a crude target painted on its chest,
           straw poking out where it has been slammed once too often
    (1,0)  Toss's icon: a dwarf shooting off the top of a stretched spring, from Gemini's
           art/toss-32-source.png at 32 art pixels a square (prompt in art/toss-source.prompt.txt)
    (2,0)  Shoulder slam's icon: a steel shoulder plate dashing left to right, Gemini's up-res
           at 32 art pixels a square of its own 16-pixel icon (art/skills-16-source.png), the
           first of the bottom row of art/menu-32-source.png (prompt in
           art/menu-32-source.prompt.txt)

Flat colours, no outlines, very few pixels (docs/art/style-guide.md). The dummy stands on the
map, so it is 16 art pixels a square, each shown as a 2x2 block; the icons only show in the
menus, which draw at 32 (the style guide's one exception). Every colour is a palette key
(tools/pixel_art.py). Run from anywhere:
    python3 tools/draw_training.py
"""
from pathlib import Path

from PIL import Image

from pixel_art import Square, write_sheet

ROOT = Path(__file__).resolve().parent.parent
SHEET = ROOT / "assets" / "training.png"
TOSS_SOURCE = ROOT / "art" / "toss-32-source.png"  # Gemini's launch ideas, read back at 32 a square
SLAM_SOURCE = ROOT / "art" / "menu-32-source.png"  # Gemini's up-res of the dwarf and the slam icon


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
    # Gemini's steel shoulder plate dashing left to right, its afterimage trailing behind it
    return Image.open(SLAM_SOURCE).convert('RGBA').crop((0, 32, 32, 64))


def main():
    write_sheet(SHEET, [[dummy(), Square(), Square()]])
    sheet = Image.open(SHEET).convert('RGBA')
    sheet.alpha_composite(toss_icon(), (32, 0))
    sheet.alpha_composite(slam_icon(), (64, 0))
    sheet.save(SHEET)


if __name__ == '__main__':
    main()
