"""Draw the training dummy and the skills it teaches, pixel by pixel, into assets/training.png.

    (0,0)  the training dummy: a straw sack on a post, a crude target painted on its chest,
           straw poking out where it has been slammed once too often
    (1,0)  Toss's icon: a dwarf sailing along an arc
    (2,0)  Shoulder slam's icon: a charge, an arrow hitting a wall

Flat colours, no outlines, very few pixels (docs/art/style-guide.md), 16 art pixels a square,
each shown as a 2x2 block. Every colour is a palette key (tools/pixel_art.py). Run from anywhere:
    python3 tools/draw_training.py
"""
from pathlib import Path

from pixel_art import Square, write_sheet

SHEET = Path(__file__).resolve().parent.parent / "assets" / "training.png"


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
    s = Square()
    # The arc the dwarf flies along, fading behind them
    s.dots([(1, 13), (2, 11), (3, 9), (5, 7), (7, 6)], 'h')
    s.stamp([
        ".xx..",
        "xxxx.",
        "bbbA.",
        ".bAAA",
        "..AA.",
    ], 9, 2)
    s.stamp([
        "y.y",
        ".y.",
    ], 13, 12)
    s.line(10, 14, 6, 1, '1')
    return s


def slam_icon():
    s = Square()
    # A block arrow charging right into a wall, with the knock where it lands
    s.stamp([
        ".......o......",
        ".......oo.....",
        "ooooooooao....",
        "ooooooooaao...",
        "ooooooooao....",
        ".......oo.....",
        ".......o......",
    ], 0, 5)
    s.line(13, 2, 3, 13, '2')
    s.line(13, 2, 1, 13, '3')
    s.dots([(11, 3), (12, 13), (10, 12)], 'y')
    return s


def main():
    write_sheet(SHEET, [[dummy(), toss_icon(), slam_icon()]])


if __name__ == '__main__':
    main()
