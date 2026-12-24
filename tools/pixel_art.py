"""What draw_halls.py draws with, for the new look: the palette
by one-letter keys, a 16 by 16 square to draw on, and writing squares into a sheet.

The art is 16 art pixels a square (docs/art/style-guide.md), and each art pixel becomes a 2x2
block in the game's 32-pixel cells. The colours are the style guide's palette.
"""
from PIL import Image

ART = 16    # art pixels per square
SCALE = 2   # game pixels per art pixel

PALETTE = {
    'k': '#1C1433',  # void: the gap under a helmet
    'd': '#2A1F4E',  # deep shadow: chips, holes
    'h': '#382F63',  # shadow: joints and cracks
    'f': '#36608A',  # floor
    'F': '#4C6D8C',  # floor light
    'H': '#5A82A6',  # floor high: lit edges of flagstones
    '1': '#78445E',  # stone dark: boots, handles
    '2': '#A6667E',  # stone
    '3': '#D28E9E',  # stone lit
    '4': '#E6BDB4',  # stone light: dwarf helmets
    '5': '#FBE6DA',  # stone edge
    'M': '#0E3A3A',  # moss dark
    'm': '#17605A',  # moss: fungus stems
    'n': '#23857A',  # moss light
    'g': '#2FC4B2',  # glow: fungus caps
    'G': '#6FF2DF',  # glow bright
    'c': '#D4FFF8',  # glow core
    'u': '#5A1E5C',  # pink dark
    'p': '#C23A9E',  # pink glow
    'P': '#FF6FCF',  # pink bright
    'w': '#FFD6F2',  # pink core
    'B': '#3348C8',  # stem blue: alien plant stems
    'e': '#7A2E1C',  # ember
    't': '#D2642A',  # torch
    'a': '#FFB54A',  # amber
    'y': '#FFE7A6',  # flame core
    'b': '#F2EEE2',  # bone: beards
    'o': '#E8C547',  # gold
    'O': '#E8762E',  # orange: a player's cloak
    'C': '#E5483A',  # crimson: a player's cloak
    'A': '#4FA3FF',  # azure: a player's cloak
    'v': '#B57CFF',  # violet: a player's cloak
    'r': '#8E2A2E',  # blood
    'q': '#8FA845',  # orc skin
    'Q': '#5C6E30',  # orc shade
    's': '#382F63',  # orc armour: the dungeon's shadow
    'S': '#5E5788',  # steel
    'x': '#9A93C4',  # steel edge
    'i': '#9E1E10',  # hot iron
    'R': '#FF4A1C',  # red-hot
}
CLEAR = '.'

# See-through shade, laid over whatever is under it: the shadow at the foot of a wall
SHADES = {
    ':': ('#1C1433', 150),  # deep shade
    ';': ('#1C1433', 80),   # light shade
}


def colour(key, palette=PALETTE, shades=SHADES):
    if key == CLEAR:
        return (0, 0, 0, 0)
    h, alpha = shades.get(key, (palette.get(key), 255))
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5)) + (alpha,)


class Square:
    """One square of art, 16 by 16, drawn on with palette keys; see-through where nothing is"""

    def __init__(self, base=CLEAR):
        self.px = [[base] * ART for _ in range(ART)]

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

    def stamp(self, rows, x, y):
        """Draw a picture given as rows of keys, its top left at (x, y); '.' leaves what's there"""
        for j, row in enumerate(rows):
            for i, key in enumerate(row):
                if key != CLEAR:
                    self.put(x + i, y + j, key)


def write_sheet(path, rows, palette=PALETTE, shades=SHADES):
    """Write rows of squares into one sheet, each art pixel a SCALE by SCALE block. A location
    with colours of its own passes them in; the halls' are the default."""
    cell = ART * SCALE
    sheet = Image.new('RGBA', (cell * max(len(r) for r in rows), cell * len(rows)), (0, 0, 0, 0))
    for row, squares in enumerate(rows):
        for col, square in enumerate(squares):
            for y in range(ART):
                for x in range(ART):
                    key = square.px[y][x]
                    if key != CLEAR:
                        block = Image.new('RGBA', (SCALE, SCALE), colour(key, palette, shades))
                        sheet.paste(block, (col * cell + x * SCALE, row * cell + y * SCALE))
    sheet.save(path)
    print(f"Wrote {path}")
