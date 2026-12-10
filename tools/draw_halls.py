"""Draw the halls' floor and the glowing fungus, pixel by pixel, into assets/halls.png.

This is the first art in the new look (docs/art/style-guide.md): 16 art pixels per square,
each shown as a 2x2 block, flat colours, no outline, and very few pixels.

    (0..7,0)  the floor, in eight looks: big navy slabs with a dark joint along the top and
              left, some lighter, one cracked, two split in half, one chipped, one with
              pebbles, one with moss creeping in. The map picks one at random per square.
    (0..3,1)  fungus growing on that floor, in four clusters. A square of fungus gives teal
              light (`light_color` on the fungus in game_config.toml).

The colours are the new palette's, from the style guide:
    python3 tools/draw_halls.py
"""
from pathlib import Path

from PIL import Image

SHEET = Path(__file__).resolve().parent.parent / "assets" / "halls.png"
ART = 16    # art pixels per square
SCALE = 2   # game pixels per art pixel

PALETTE = {
    'd': '#0C1220',  # deep shadow: chips, holes
    'h': '#132036',  # shadow: joints and cracks
    'f': '#1B2C46',  # floor
    'F': '#243A57',  # floor light: a lighter slab, pebbles
    'M': '#0E3A3A',  # moss dark
    'm': '#17605A',  # moss: fungus stems
    'g': '#2FC4B2',  # glow: fungus caps
    'G': '#6FF2DF',  # glow bright: the tops of the caps
    'c': '#D4FFF8',  # glow core: one bright pixel a cap
}


def colour(key):
    h = PALETTE[key]
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5)) + (255,)


class Square:
    """One square of art, 16 by 16, drawn on with palette keys"""

    def __init__(self, base='f'):
        self.px = [[base] * ART for _ in range(ART)]
        self.line(0, 0, ART, 1, 'h')  # the joint along the top
        self.line(0, 0, 1, ART, 'h')  # and down the left

    def put(self, x, y, key):
        if 0 <= x < ART and 0 <= y < ART:
            self.px[y][x] = key

    def line(self, x, y, w, h, key):
        for j in range(h):
            for i in range(w):
                self.put(x + i, y + j, key)

    def dots(self, points, key):
        for x, y in points:
            self.put(x, y, key)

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
    plain = Square()
    lighter = Square('F')
    cracked = Square()
    cracked.dots([(5, 3), (5, 4), (6, 5), (6, 6), (7, 7), (8, 8), (8, 9), (9, 10), (10, 11)], 'h')
    split_across = Square()
    split_across.line(1, 8, ART - 1, 1, 'h')
    split_across.line(1, 9, ART - 1, ART - 9, 'F')
    split_down = Square('F')
    split_down.line(8, 1, 1, ART - 1, 'h')
    split_down.line(9, 1, ART - 9, ART - 1, 'f')
    chipped = Square()
    chipped.line(12, 12, 3, 2, 'd')
    chipped.line(13, 11, 2, 1, 'd')
    pebbles = Square()
    pebbles.dots([(4, 11), (5, 11), (11, 5), (12, 13)], 'F')
    mossy = Square()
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
        square = Square()
        square.line(1, 13, ART - 2, 2, 'M')  # moss the fungus grows from
        for x, y, big in caps:
            square.cap(x, y, big)
        looks.append(square)
    return looks


def main():
    rows = [floors(), fungus()]
    cell = ART * SCALE
    sheet = Image.new('RGBA', (cell * max(len(r) for r in rows), cell * len(rows)), (0, 0, 0, 0))
    for row, squares in enumerate(rows):
        for col, square in enumerate(squares):
            for y in range(ART):
                for x in range(ART):
                    block = Image.new('RGBA', (SCALE, SCALE), colour(square.px[y][x]))
                    sheet.paste(block, (col * cell + x * SCALE, row * cell + y * SCALE))
    sheet.save(SHEET)
    print(f"Wrote {SHEET}")


if __name__ == '__main__':
    main()
