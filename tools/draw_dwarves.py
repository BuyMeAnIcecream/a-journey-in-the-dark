"""Draws the four player dwarves into assets/dwarves.png, at 16 art pixels a square.

Each dwarf is the same figure in a different cloak: orange, crimson, azure and violet, in that
order, so every player in a game wears their own colour (game_config.toml picks a free one).
A big helmet, a bigger beard, a belt, a cloak and an axe: few pixels, and the beard does the
talking.

Run from anywhere: python3 tools/draw_dwarves.py
"""
from pathlib import Path

from pixel_art import Square, write_sheet

SHEET = Path(__file__).resolve().parent.parent / "assets" / "dwarves.png"

CLOAKS = ['O', 'C', 'A', 'v']  # orange, crimson, azure, violet

# 'z' is the cloak; the rest are palette keys from pixel_art.py
DWARF = [
    "....5443....1.xb",
    "...544443...1xxb",
    "...4kkkk3...1xxb",
    "...bb33bb...1.xb",
    "..bbbbbbb4..1",
    ".zbbbbbbb4z.1",
    "zzzbbbbbb4z33",
    "zzzzbbbb4zzz1",
    "zzzzzbb4zzzz1",
    "z11111o1111z1",
    ".zzzzzzzzzz.1",
    ".zzzzzzzzzz",
    "..11...11",
    "..11...11",
]


def dwarf(cloak):
    square = Square()
    square.stamp([row.replace('z', cloak) for row in DWARF], 0, 16 - len(DWARF))
    return square


def main():
    write_sheet(SHEET, [[dwarf(c) for c in CLOAKS]])


if __name__ == '__main__':
    main()
