"""Draw the halls' floor and the glowing fungus, pixel by pixel, into assets/halls.png.

This is the first art in the new look (docs/art/style-guide.md): 16 art pixels per square,
each shown as a 2x2 block, flat colours, no outline, and very few pixels.

    (0..7,0)  the floor, in eight looks: big navy slabs with a dark joint along the top and
              left, some lighter, one cracked, two split in half, one chipped, one with
              pebbles, one with moss creeping in. The map picks one at random per square.
    (0..3,1)  fungus growing on that floor, in four clusters. A square of fungus gives teal
              light (`light_color` on the fungus in game_config.toml).

The colours are the new palette's (tools/pixel_art.py):
    python3 tools/draw_halls.py
"""
from pathlib import Path

from pixel_art import ART, Square, write_sheet

SHEET = Path(__file__).resolve().parent.parent / "assets" / "halls.png"


class Slab(Square):
    """A square of floor: one slab with a dark joint along its top and down its left"""

    def __init__(self, base='f'):
        super().__init__(base)
        self.line(0, 0, ART, 1, 'h')
        self.line(0, 0, 1, ART, 'h')

    def cap(self, x, y, big=True):
        """One fungus: a teal dome on a short stem, brightest on top. (x, y) is the dome's
        bottom-left corner."""
        if big:
            self.line(x + 2, y + 1, 2, 2, 'm')
            self.line(x, y, 6, 1, 'g')
            self.line(x + 1, y - 1, 4, 1, 'g')
            self.line(x + 2, y - 1, 2, 1, 'G')
            self.line(x + 2, y - 2, 2, 1, 'G')
            self.put(x + 2, y - 2, 'c')
        else:
            self.line(x + 1, y + 1, 1, 1, 'm')
            self.line(x, y, 4, 1, 'g')
            self.line(x + 1, y - 1, 2, 1, 'G')
            self.put(x + 1, y - 1, 'c')


def floors():
    plain = Slab()
    lighter = Slab('F')
    cracked = Slab()
    cracked.dots([(5, 3), (5, 4), (6, 5), (6, 6), (7, 7), (8, 8), (8, 9), (9, 10), (10, 11)], 'h')
    split_across = Slab()
    split_across.line(1, 8, ART - 1, 1, 'h')
    split_across.line(1, 9, ART - 1, ART - 9, 'F')
    split_down = Slab('F')
    split_down.line(8, 1, 1, ART - 1, 'h')
    split_down.line(9, 1, ART - 9, ART - 1, 'f')
    chipped = Slab()
    chipped.line(12, 12, 3, 2, 'd')
    chipped.line(13, 11, 2, 1, 'd')
    pebbles = Slab()
    pebbles.dots([(4, 11), (5, 11), (11, 5), (12, 13)], 'F')
    mossy = Slab()
    mossy.line(1, 12, 4, 3, 'M')
    mossy.line(1, 10, 2, 2, 'M')
    mossy.line(5, 14, 2, 1, 'M')
    return [plain, lighter, cracked, split_across, split_down, chipped, pebbles, mossy]


def fungus():
    # Each cap: x, y, and whether it's a big one
    clusters = [
        [(2, 9, True), (8, 6, True), (9, 11, False), (6, 11, False)],
        [(4, 10, True), (10, 8, False), (2, 6, False)],
        [(3, 6, True), (9, 10, True), (5, 12, False), (11, 4, False)],
        [(6, 8, True), (3, 11, False)],
    ]
    looks = []
    for caps in clusters:
        square = Slab()
        square.line(1, 13, ART - 2, 2, 'M')  # moss the fungus grows from
        for x, y, big in caps:
            square.cap(x, y, big)
        looks.append(square)
    return looks


def main():
    write_sheet(SHEET, [floors(), fungus()])


if __name__ == '__main__':
    main()
